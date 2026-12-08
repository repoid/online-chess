# Prompt: Implement Chess Game Status and Draw Conditions

## Objective
Implement game status evaluation and history-dependent draw rules in `chess-core`.

## Position-based status
Determine:
- whether either king is in check
- checkmate
- stalemate
- whether legal moves remain

Checkmate occurs when the side to move is in check and has no legal moves. Stalemate occurs when the side to move is not in check and has no legal moves.

## Draw conditions
Implement and distinguish:
- insufficient material
- threefold repetition claim
- fivefold repetition automatic draw
- 50-move rule claim
- 75-move rule automatic draw
- draw by agreement or resignation as game-level outcomes, if supported

Do not confuse a claimable draw with an automatic draw. Represent claim availability separately from a completed game result.

## History
Some draw conditions require game history. Keep history-dependent logic explicit and avoid pretending a single FEN position contains enough information to determine repetition.

Position identity for repetition must account for piece placement, side to move, castling rights, and en passant availability according to the applicable chess rules.

## Insufficient material
Implement the rules carefully and document the exact supported cases. Do not use simplistic material-count shortcuts that incorrectly declare a draw.

## API
Expose typed status/result values. Keep game-level outcomes such as resignation and timeout distinct from board-derived outcomes such as checkmate and stalemate.

## Tests
Test check, checkmate, stalemate, insufficient material cases, repetition counts, halfmove thresholds, claimable versus automatic draws, and terminal-state behavior.

## Acceptance criteria
Status evaluation is deterministic, correctly distinguishes claims from automatic results, and uses game history where required.
