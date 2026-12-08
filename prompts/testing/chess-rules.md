# Prompt: Build a Comprehensive Chess Rules Test Suite

## Objective
Create a high-confidence test suite for `chess-core`, using unit tests, property tests where useful, and perft reference cases.

## Coverage
Test:
- initial position and piece placement
- legal movement for every piece
- illegal movement and self-check prevention
- check, checkmate, and stalemate
- castling rights and attacked transit squares
- en passant, including discovered-check edge cases
- all promotion choices and promotion captures
- halfmove/fullmove counters
- insufficient material
- repetition and move-count draw rules
- FEN parsing/serialization
- UCI and SAN conversion
- PGN import/export if implemented

## Test quality
- Prefer small tests that isolate one rule.
- Name tests by behavior and expected result.
- Include positive and negative cases.
- Use known reference positions and expected perft counts.
- Avoid tests that merely repeat implementation details.
- Use independent reference data where possible.
- Add regression tests for every discovered bug.

## Property and invariant testing
Where practical, verify invariants such as:
- a legal move never leaves the moving side's king in check
- applying a legal move produces a structurally valid position
- FEN round trips preserve position state
- generated moves are unique
- a move followed by its valid inverse in a test-specific setup restores the expected position

Do not assert properties that are not universally true; document assumptions for generated test positions.

## Tooling
Run formatting, unit tests, workspace tests, and clippy. Keep test-only dependencies scoped to development/test targets.

## Acceptance criteria
The suite covers special rules and edge cases, includes reference perft tests, and can be run reproducibly in CI.
