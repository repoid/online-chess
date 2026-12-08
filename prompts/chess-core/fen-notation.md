# Prompt: Implement FEN Parsing and Serialization

## Objective
Implement robust Forsyth–Edwards Notation (FEN) parsing and serialization for chess positions.

## FEN fields
Support all six fields:
1. piece placement
2. active color
3. castling availability
4. en passant target square
5. halfmove clock
6. fullmove number

## Parsing requirements
- Validate the number and structure of fields.
- Validate exactly eight ranks and correct square counts per rank.
- Reject unknown piece symbols and invalid active-color values.
- Validate castling field syntax and duplicate/invalid rights.
- Validate en passant square syntax and consistency to the extent required by the core's validation policy.
- Parse counters without overflow.
- Return structured, descriptive errors; never panic on malformed input.

Do not silently normalize malformed input unless normalization is explicitly documented.

## Serialization requirements
- Produce canonical, stable FEN output.
- Preserve side to move, castling rights, en passant target, and counters.
- Ensure parsing then serializing a valid position produces an equivalent position.
- Document any canonicalization behavior.

## Position validity
Separate syntactic FEN validity from full chess-position legality. A syntactically valid FEN may still describe an impossible or unreachable position. Define and document which validation level the API performs.

## Tests
Cover the initial position, ordinary positions, castling rights, en passant, promotion positions, counters, malformed ranks, invalid symbols, missing/extra fields, and round-trip behavior.

## Acceptance criteria
Valid FEN positions round-trip without losing state, and malformed input returns typed errors rather than panicking.
