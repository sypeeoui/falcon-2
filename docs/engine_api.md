# Falcon Engine API

The Falcon Engine API provides a subset of the functionality of the Fusion API, tailored for the Falcon engine's search parameters and internal representation.

## Base URL
Default: `http://127.0.0.1:8888`

### Configuring the Address and Port
You can change the bind address and port by setting the `ENGINE_API_ADDR` environment variable:

```bash
# Bind to 0.0.0.0:8787
ENGINE_API_ADDR=0.0.0.0:8787 cargo run --bin engine_api
```

## Endpoints

### `GET /health`
Returns the status of the service.

### `POST /v1/find_best_move`
Finds the best move for a given board state.

#### Request Body
```json
{
  "board_rows": [number],
  "current_piece": number,
  "queue": [number],
  "hold": number | null,
  "b2b": number,
  "combo": number,
  "search": {
    "depth": number,
    "beam_width": number,
    "weights": {
      "height": number,
      ...
    }
  }
}
```

#### Response Body
```json
{
  "best_move": {
    "piece": number,
    "rotation": number,
    "x": number,
    "y": number,
    "spin": number,
    "hold_used": boolean
  },
  "hold_used": boolean,
  "input_sequence": [string]
}
```
