#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;
use crate::game::{Game, GameConfig, BOARD_WIDTH, data::{Mino, Spin, Spins, ComboTable, KickTable}};
use crate::search::{beam_search, eval::{Weights, WEIGHTS_HANDTUNED, eval}};
use crate::keyfinder::get_keys;
use serde::{Deserialize, Serialize};

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

#[derive(Serialize, Deserialize)]
pub struct WasmMove {
    pub piece: u8,
    pub rotation: u8,
    pub x: i8,
    pub y: i8,
    pub spin: u8,
    pub hold_used: bool,
}

#[derive(Serialize, Deserialize)]
pub struct WasmSearchResponse {
    pub best_move: WasmMove,
    pub score: f32,
    pub hold_used: bool,
    pub pv: Vec<WasmMove>,
    pub input_sequence: Vec<String>,
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn find_best_move(
    board_rows: &[u64],
    current_piece: u8,
    queue_slice: &[u8],
    hold_piece: Option<u8>,
    b2b: i16,
    combo: i16,
    depth: u8,
    beam_width: usize,
    weights_json: JsValue,
) -> JsValue {
    let mut weights = WEIGHTS_HANDTUNED;
    if !weights_json.is_undefined() && !weights_json.is_null() {
        if let Ok(overrides) = serde_wasm_bindgen::from_value::<Weights>(weights_json) {
            weights = overrides;
        }
    }

    let current_mino = match piece_from_external(current_piece) {
        Some(m) => m,
        None => return JsValue::NULL,
    };

    let mut queue = [Mino::I; 32];
    for (i, &p) in queue_slice.iter().enumerate().take(32) {
        if let Some(m) = piece_from_external(p) {
            queue[i] = m;
        }
    }

    let mut game = Game::new(current_mino, queue);
    
    // Set board
    for (y, &row) in board_rows.iter().enumerate().take(crate::game::BOARD_HEIGHT) {
        for x in 0..BOARD_WIDTH {
            if (row & (1 << x)) != 0 {
                game.board.set(x, y);
            }
        }
    }

    game.b2b = b2b;
    game.combo = combo;
    game.hold = hold_piece.and_then(piece_from_external);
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

    let res = match beam_search(game.clone(), &config, depth, &weights, beam_width) {
        Some(r) => r,
        None => return JsValue::NULL,
    };

    let ((x, y, rot, hold_used, spin), final_game) = res;

    let played_mino = if hold_used {
        game.hold.unwrap_or(queue[0])
    } else {
        current_mino
    };

    let (fusion_x, fusion_y) = match played_mino {
        Mino::I => (x as i8 - 2, y as i8 - 1),
        _ => (x as i8 - 1, y as i8 - 1),
    };

    let mut path_game = game.clone();
    if hold_used {
        path_game.hold();
        path_game.regen_collision_map();
    }
    let keys = get_keys(path_game, &config, (x, y, rot, spin));
    let input_sequence = keys.iter().map(|k| k.triangle_key().to_string()).collect();

    let score = eval(&weights, &final_game, 0, Vec::new()) as f32;

    let best_move = WasmMove {
        piece: piece_to_external(played_mino),
        rotation: rot,
        x: fusion_x,
        y: fusion_y,
        spin: spin_to_external(spin),
        hold_used,
    };

    let response = WasmSearchResponse {
        best_move: best_move,
        score,
        hold_used,
        pv: Vec::new(), // PV not fully implemented in beam_search result yet
        input_sequence,
    };

    serde_wasm_bindgen::to_value(&response).unwrap_or(JsValue::NULL)
}

fn piece_from_external(v: u8) -> Option<Mino> {
    match v {
        0 => Some(Mino::I),
        1 => Some(Mino::O),
        2 => Some(Mino::T),
        3 => Some(Mino::S),
        4 => Some(Mino::Z),
        5 => Some(Mino::J),
        6 => Some(Mino::L),
        _ => None,
    }
}

fn piece_to_external(m: Mino) -> u8 {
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
