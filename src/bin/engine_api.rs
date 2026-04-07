use axum::http::Method;
use axum::routing::{get, post};
use axum::{Json, Router};
use falcon_2::game::{
  BOARD_WIDTH, BOARD_HEIGHT, BOARD_BUFFER, Game, GameConfig,
  data::{Mino, Move, Spin, Spins, ComboTable, KickTable},
};
use falcon_2::search::{beam_search, eval::{Weights, WEIGHTS_HANDTUNED}};
use falcon_2::keyfinder::get_keys;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use tower_http::cors::{Any, CorsLayer};

#[derive(Serialize)]
struct HealthResponse {
  ok: bool,
  service: &'static str,
}

#[derive(Deserialize)]
struct SearchRequest {
  board_rows: Vec<u64>,
  current_piece: u8,
  queue: Option<Vec<u8>>,
  hold: Option<u8>,
  b2b: Option<i16>,
  combo: Option<i16>,
  pending_garbage: Option<u8>,
  search: Option<SearchOverrides>,
}

#[derive(Deserialize)]
struct SearchOverrides {
  depth: Option<u8>,
  beam_width: Option<usize>,
  weights: Option<WeightOverrides>,
}

#[derive(Deserialize)]
struct WeightOverrides {
  height: Option<i32>,
  upper_half_height: Option<i32>,
  upper_quarter_height: Option<i32>,
  center_height: Option<i32>,
  extra_wells: Option<i32>,
  clear_none: Option<i32>,
  clear_mini: Option<i32>,
  clear_normal: Option<i32>,
  sent: Option<i32>,
  b2b: Option<i32>,
  combo: Option<i32>,
  holes: Option<i32>,
  covered_holes: Option<i32>,
  overstacked_holes: Option<i32>,
  unevenness: Option<i32>,
}

#[derive(Serialize, Deserialize, Clone)]
struct MoveJson {
  piece: u8,
  rotation: u8,
  x: i8,
  y: i8,
  spin: u8,
  hold_used: Option<bool>,
}

#[derive(Serialize)]
struct SearchResponse {
  best_move: MoveJson,
  score: f32,
  hold_used: bool,
  pv: Vec<MoveJson>,
  input_sequence: Vec<String>,
}

#[derive(Serialize)]
struct ErrorResponse {
  error: String,
}

#[tokio::main]
async fn main() {
  let cors = CorsLayer::new()
    .allow_origin(Any)
    .allow_methods([Method::GET, Method::POST])
    .allow_headers(Any);

  let app = Router::new()
    .route("/health", get(health))
    .route("/v1/find_best_move", post(find_best_move_handler))
    .layer(cors);

  let addr = std::env::var("ENGINE_API_ADDR")
    .ok()
    .and_then(|s| s.parse::<SocketAddr>().ok())
    .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 8888)));

  let listener = tokio::net::TcpListener::bind(addr).await.unwrap();

  println!("falcon-2 engine_api listening on http://{}", addr);
  axum::serve(listener, app).await.unwrap();
}

async fn health() -> Json<HealthResponse> {
  Json(HealthResponse {
    ok: true,
    service: "falcon-2-engine-api",
  })
}

async fn find_best_move_handler(
  Json(req): Json<SearchRequest>,
) -> Result<Json<SearchResponse>, Json<ErrorResponse>> {
  let board_cols = board_cols_from_rows(&req.board_rows);
  let current_mino = mino_from_external(req.current_piece)?;
  
  let mut queue_vec = Vec::new();
  if let Some(q) = req.queue {
    for p in q {
      queue_vec.push(mino_from_external(p)?);
    }
  }
  
  // Falcon expects [Mino; 32]
  let mut queue = [Mino::I; 32];
  for (i, m) in queue_vec.iter().enumerate().take(32) {
    queue[i] = *m;
  }

  let mut game = Game::new(current_mino, queue);
  game.board.cols = board_cols;
  game.b2b = req.b2b.unwrap_or(-1);
  game.combo = req.combo.unwrap_or(-1);
  game.hold = req.hold.map(|h| mino_from_external(h)).transpose()?;
  game.regen_collision_map();

  let config = GameConfig {
    kicks: KickTable::SRSX,
    spins: Spins::Handheld,
    b2b_chaining: false,
    b2b_charging: true,
    b2b_charge_at: 0,
    b2b_charge_base: 0,
    pc_b2b: 1,
    pc_send: 5,
    combo_table: ComboTable::Multiplier,
    garbage_multiplier: 1.0,
    garbage_special_bonus: true,
  };

  let (depth, beam_width, weights) = apply_search_overrides(req.search.as_ref());

  let res = beam_search(game.clone(), &config, depth, &weights, beam_width).ok_or_else(|| {
    Json(ErrorResponse {
      error: "no legal move found".to_string(),
    })
  })?;

  let ((x, y, rot, hold_used, spin), final_game) = res;

  let played_mino = if hold_used {
    req.hold.map(|h| mino_from_external(h)).transpose()?.unwrap_or(queue[0])
  } else {
    current_mino
  };

  // Harmonize coordinates for zztetris (Fusion-style)
  // Falcon x/y -> Fusion x/y
  let (fusion_x, fusion_y) = match played_mino {
    Mino::I => (x as i8 - 2, y as i8 - 1),
    _ => (x as i8 - 1, y as i8 - 1),
  };

  // Pathfind to get input sequence
  let mut path_game = game.clone();
  if hold_used {
      path_game.hold();
      path_game.regen_collision_map();
  }
  
  let keys = get_keys(path_game, &config, (x, y, rot, spin));
  let input_sequence = keys.iter().map(|k| k.triangle_key().to_string()).collect();

  // Evaluate final state for score
  let score = falcon_2::search::eval::eval(&weights, &final_game, 0, Vec::new()) as f32;

  let best_move_json = MoveJson {
    piece: mino_to_external(played_mino),
    rotation: rot,
    x: fusion_x,
    y: fusion_y,
    spin: spin_to_external(spin),
    hold_used: Some(hold_used),
  };

  let response = SearchResponse {
    best_move: best_move_json.clone(),
    score,
    hold_used,
    pv: vec![best_move_json],
    input_sequence,
  };

  Ok(Json(response))
}

fn board_cols_from_rows(rows: &[u64]) -> [u64; BOARD_WIDTH] {
  let mut cols = [0u64; BOARD_WIDTH];
  for (y, row) in rows.iter().enumerate() {
    for x in 0..BOARD_WIDTH {
      if (row & (1 << x)) != 0 {
        cols[x] |= 1 << y;
      }
    }
  }
  cols
}

fn mino_from_external(v: u8) -> Result<Mino, Json<ErrorResponse>> {
  // Mapping zztetris/fusion IDs to Falcon
  match v {
    0 => Ok(Mino::I),
    1 => Ok(Mino::O),
    2 => Ok(Mino::T),
    3 => Ok(Mino::S),
    4 => Ok(Mino::Z),
    5 => Ok(Mino::J),
    6 => Ok(Mino::L),
    _ => Err(Json(ErrorResponse {
      error: format!("invalid piece id: {}", v),
    })),
  }
}

fn mino_to_external(m: Mino) -> u8 {
  match m {
    Mino::I => 0,
    Mino::O => 1,
    Mino::T => 2,
    Mino::S => 3,
    Mino::Z => 4,
    Mino::J => 5,
    Mino::L => 6,
  }
}

fn spin_to_external(s: Spin) -> u8 {
  match s {
    Spin::None => 0,
    Spin::Mini => 1,
    Spin::Normal => 2,
  }
}

fn apply_search_overrides(overrides: Option<&SearchOverrides>) -> (u8, usize, Weights) {
  let mut depth = 10;
  let mut beam_width = 2000;
  let mut weights = WEIGHTS_HANDTUNED;

  if let Some(o) = overrides {
    if let Some(d) = o.depth {
      depth = d;
    }
    if let Some(bw) = o.beam_width {
      beam_width = bw;
    }
    if let Some(wo) = &o.weights {
      if let Some(v) = wo.height { weights.height = v; }
      if let Some(v) = wo.upper_half_height { weights.upper_half_height = v; }
      if let Some(v) = wo.upper_quarter_height { weights.upper_quarter_height = v; }
      if let Some(v) = wo.center_height { weights.center_height = v; }
      if let Some(v) = wo.extra_wells { weights.extra_wells = v; }
      if let Some(v) = wo.clear_none { weights.clear_none = v; }
      if let Some(v) = wo.clear_mini { weights.clear_mini = v; }
      if let Some(v) = wo.clear_normal { weights.clear_normal = v; }
      if let Some(v) = wo.sent { weights.sent = v; }
      if let Some(v) = wo.b2b { weights.b2b = v; }
      if let Some(v) = wo.combo { weights.combo = v; }
      if let Some(v) = wo.holes { weights.holes = v; }
      if let Some(v) = wo.covered_holes { weights.covered_holes = v; }
      if let Some(v) = wo.overstacked_holes { weights.overstacked_holes = v; }
      if let Some(v) = wo.unevenness { weights.unevenness = v; }
    }
  }

  (depth, beam_width, weights)
}
