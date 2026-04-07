# Falcon Evaluation Parameter Reference

This document describes the evaluation parameters used by the Falcon engine. These parameters are used to score different board states during search.

## Parameters

### Height and Shape

- **height**: Penalty/reward for the maximum height of the board.
- **upper_half_height**: Penalty/reward for board height exceeding the middle row.
- **upper_quarter_height**: Penalty/reward for board height exceeding the top quarter.
- **center_height**: Penalty/reward for board height in the central 4 columns.
- **unevenness**: Penalty/reward for height differences between adjacent columns.

### Holes and Structure

- **holes**: Penalty/reward for each hole (empty cell with at least one filled cell above it in the same column).
- **covered_holes**: Penalty/reward for holes that are "covered" (filled cells on left and right columns).
- **overstacked_holes**: Penalty/reward for holes with many filled cells above them.
- **extra_wells**: Penalty/reward for wells (empty spaces at least 3 cells deep).

### Game State and Clears

- **clear_none**: Reward for a move that clears no lines.
- **clear_mini**: Reward for a mini spin clear.
- **clear_normal**: Reward for a normal line clear or T-spin.
- **sent**: Reward for each line of garbage sent to the opponent.
- **b2b**: Reward for maintaining a Back-to-Back chain (logarithmic scale).
- **combo**: Reward for each combo step.

## Weights

Weights are multiplied by `1000` (GENERAL_MULTIPLIER) before being added to the score.

### Handtuned Preset

The default `WEIGHTS_HANDTUNED` preset:

| Parameter | Value |
|-----------|-------|
| height | -50 |
| upper_half_height | -150 |
| upper_quarter_height | -300 |
| center_height | -100 |
| extra_wells | -100 |
| clear_none | -70 |
| clear_mini | 70 |
| clear_normal | 140 |
| sent | 0 |
| b2b | 80 |
| combo | 30 |
| holes | -15 |
| covered_holes | -60 |
| overstacked_holes | -40 |
| unevenness | -30 |

### 4W (Four Wide) Preset

The `WEIGHTS_4W` preset is optimized for building and executing a 4-wide combo structure:

| Parameter | Value |
|-----------|-------|
| combo | 10000 |
| clear_none | 70 |
| clear_mini | 140 |
| clear_normal | 140 |
| holes | 0 |
| ... | ... |
