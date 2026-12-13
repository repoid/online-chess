# Prompt: Implement PGN Import and Export

> **Historical requirement input — unscheduled (2026-12-13).**
> PGN import/export is **not scheduled**: it is roadmap P9 backlog
> ([implementation-roadmap.md](../../docs/architecture/implementation-roadmap.md)
> rev. 3) and excluded from the initial release
> ([multiplayer.md](../../docs/architecture/multiplayer.md) §13). The
> former "deferred to Phase 5 (decision D4c)" pointer is obsolete — P5 is
> now the authentication-provider phase. This prompt remains valid as
> future guidance when PGN is promoted; it does not authorize
> implementation now. Nothing below was deleted.

## Objective
Add Portable Game Notation (PGN) support as a well-isolated notation feature in `chess-core` or a dedicated notation crate.

## Scope
Support standard PGN headers, movetext, move numbers, SAN moves, game termination markers, and comments/variations according to the agreed feature scope.

## Import requirements
- Parse tag pairs and preserve supported metadata.
- Parse SAN in the context of the current position.
- Validate every imported move using the legal move generator.
- Reject illegal or ambiguous moves with useful location/context in the error.
- Handle comments and variations if included in the chosen scope.
- Support games that begin from a non-standard starting position using the appropriate setup/FEN tags.
- Preserve result markers and distinguish them from board-derived results.

## Export requirements
- Emit valid headers and movetext.
- Generate SAN from the position before each move.
- Include move numbers and result markers correctly.
- Preserve relevant metadata and starting-position information.
- Ensure output can be parsed again.

## Architecture
Do not make PGN parsing responsible for chess legality. It should use the existing position, legal-move, and SAN APIs.

Avoid coupling PGN to Dioxus, network protocols, or database persistence.

## Testing
Test standard games, custom FEN starts, captures, disambiguation, castling, promotion, check/checkmate suffixes, comments/variations if supported, malformed input, illegal moves, and import-export round trips.

## Acceptance criteria
PGN import rejects illegal games, export produces valid notation, and the supported PGN subset is documented clearly.
