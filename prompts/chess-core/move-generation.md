# Prompt: Implement and Verify Legal Chess Move Generation

## Objective
Implement complete legal move generation in `chess-core`, or evaluate and wrap a suitable maintained Rust chess library if that is the better engineering choice.

## Preconditions
Inspect the existing core API, board representation, dependencies, and tests. Do not replace an existing implementation without comparing behavior and documenting the migration.

## Requirements
Generate pseudo-legal moves and filter them to legal moves that leave the moving side's king safe. Cover:
- pawn advances and captures
- knight moves
- bishop, rook, and queen sliding moves
- king moves
- castling
- en passant
- all promotion choices
- check restrictions, pins, discovered attacks, and check evasion

A piece's geometric movement alone does not make a move legal. Never permit a move that leaves the moving side's king in check.

## API expectations
Provide a clear API to enumerate legal moves for a position and to validate a requested move. Use typed `Color`, `Piece`, `Square`, `Position`, and `Move` representations where appropriate.

Keep move generation deterministic and independent of UI, transport, and persistence.

## Correctness strategy
1. Add unit tests for each piece and rule.
2. Add edge-case positions for pins, checks, double check, and discovered attacks.
3. Implement perft as a test utility.
4. Compare perft node counts against established reference positions.
5. Test both colors and a variety of positions, not only the initial position.

## Performance
Prioritize correctness. Avoid unnecessary allocations and repeated work, but do not introduce complex optimizations without profiling. Consider bitboards only when justified.

## Error handling
Invalid squares, malformed positions, and invalid move encodings must return descriptive errors rather than panic.

## Acceptance criteria
Legal move generation passes the project's unit tests and reference perft tests, does not permit self-check, and has no dependency on Dioxus or server infrastructure.
