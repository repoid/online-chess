# Chess Core Guidelines

## 1. Purpose

`chess-core` is the platform-independent chess rules and game-state library.

It must be independent of:

- Dioxus
- WebAssembly UI
- HTTP
- WebSockets
- Database implementations
- Authentication
- Frontend state management
- Specific server frameworks

The same chess-core implementation must be usable by the backend and, where appropriate, frontend applications.

The chess-core library is responsible for determining whether a move is legal and calculating the resulting position.

## 2. Architecture Principles

- Implement chess rules in pure Rust.
- Keep domain logic independent of infrastructure.
- Prefer deterministic functions.
- Use explicit domain types.
- Avoid global mutable state.
- Avoid unnecessary dependencies.
- Do not put network or database operations in chess-core.
- Do not trust the frontend to validate moves.
- The server must use chess-core to validate every submitted move.

## 3. Core Domain Types

Use strongly typed representations for chess concepts.

Implemented reality (Phase 1 M1–M5): the public API uses these
project-owned type names —

- `ChessColor`
- `ChessPiece` (+ `PromotionPiece`)
- `ChessSquare`
- `ChessBoard`
- `ChessMove`
- `ChessGame` (the authoritative rules-level game aggregate, M5)
- `GameHistory` + `RepetitionKey`
- `PositionStatus`, `ChessGameStatus`, `DrawReason`
- draw-claim types: `DrawClaimRule`, `DrawClaimEvaluation`,
  `ClaimInadmissibleReason`, `ClaimedDraw`, `PenaltyDue`
- `ChessError` / `ChessResult`

Avoid using arbitrary strings or integers throughout the public API when a domain type is more appropriate.

Use explicit conversion methods for formats such as UCI, SAN, and FEN.

## 4. Board and Position

The board must represent all 64 squares and the pieces occupying them.

A position must contain enough information to determine legal moves and game status, including:

- Piece placement
- Side to move
- Castling rights
- En passant target square
- Halfmove clock
- Fullmove number

Do not store only the piece arrangement. Two positions with identical piece placement can have different legal moves because of castling rights or en passant availability.

Keep position state consistent after every accepted move.

## 5. Move Generation and Validation

Implement complete legal chess move generation.

The implementation must account for:

- Pawn single-square advances
- Pawn initial double-square advances
- Pawn captures
- En passant
- Pawn promotion
- Knight movement
- Bishop movement
- Rook movement
- Queen movement
- King movement
- Kingside castling
- Queenside castling
- Check restrictions
- Pins
- Discovered attacks
- Check evasion
- Checkmate
- Stalemate

A move is legal only if it leaves the moving player's king safe.

Never implement legality as only checking whether a piece can geometrically reach a square.

### Special Rules

**Castling**

- Check the relevant castling rights.
- Check that the required squares are empty.
- Check that the king is not currently in check.
- Check that the king does not pass through an attacked square.
- Check that the king does not land on an attacked square.
- Update castling rights after the move.

The engine encodes castling as "king captures rook" (`e1h1`/`e1a1`);
the public UCI form is the king's destination (`e1g1`/`e1c1`). The
conversion in `src/convert.rs` must be **piece-aware**: only a *king*
moving between those back-rank squares is castling. A non-king piece
on e1/e8 (e.g. a promoted queen) that reaches a1/h1/g1/c1 has an
ordinary move and must pass through untranslated. (A pre-M5 bug
translated every such square pair as castling, duplicating/losing
moves; fixed in M5 with a regression test in
`tests/m1_verification.rs`.)

**En passant**

- Validate the en passant target square.
- Remove the captured pawn from its actual square.
- Ensure the move does not expose the moving player's king to check.
- Clear the en passant target after the move unless a new double pawn advance creates one.

**Promotion**

- Support promotion to queen, rook, bishop, and knight.
- Never allow promotion to a king or pawn.
- Require a valid promotion choice when the pawn reaches the final rank.
- Support promotion captures.
- Update the resulting position correctly.

## 6. Move Application

Move application must update all relevant state consistently:

- Source and destination squares
- Captured pieces
- En passant captures
- Castling rook movement
- Promotion piece
- Side to move
- Castling rights
- En passant target
- Halfmove clock
- Fullmove number

Do not mutate the original position when an operation fails.

Prefer a validated move application API that prevents callers from accidentally applying illegal moves.

## 7. Game Status and Draw Rules

Determine the following game states:

- Normal play
- Check
- Checkmate
- Stalemate
- Draw by insufficient material
- Draw by threefold repetition claim
- Draw by fivefold repetition
- Draw by 50-move rule claim
- Draw by 75-move rule
- Draw by agreement, if supported by the application layer

Distinguish between:

- Automatic draw conditions
- Draw conditions that a player must claim

Implemented reality (Phase 1 M3): `ChessBoard::position_status()` is
single-position only (ongoing/check/checkmate/stalemate/dead
position); `GameHistory::game_status()` layers history-dependent
outcomes with precedence checkmate > stalemate/dead > automatic
fivefold and 75-move draws > recorded granted claim.
`claimable_draws()` reports threefold/fifty-move availability
separately — claimable conditions are never terminal status by
themselves. Dead-position detection covers only K–K, K+B–K, K+N–K,
and K+B–K+B with bishops on the same square color; it is explicitly
not complete FIDE dead-position detection. Draw claims are pure
evaluation plus a mutating `apply_draw_claim`; a granted
intended-move claim ends the game without playing the intended
move, and a failed claim reports only a `PenaltyDue` beneficiary
signal (clock amounts stay outside chess-core).

Implemented reality (Phase 1 M5): `ChessGame` (`src/game.rs`) is the
authoritative rules-level game aggregate. It owns a single
`GameHistory`; the current position is always the last history
snapshot (no duplicate mutable board state). `move_count()` is
derived from the history ply — there is no stored protocol/version
counter. Terminal games reject further moves (`ChessError::GameAlreadyOver`)
and further draw claims (`DrawClaimEvaluation::Inadmissible` with
`GameAlreadyOver`). `status()` returns the game-level
`ChessGameStatus`; `result()` is `None` while ongoing and
`Some(status)` when terminal. `reconstruct` / `reconstruct_from_fen`
replay a move sequence over the approved `GameHistory` reconstruction
and produce a history indistinguishable from one built move by move.
Identity, seats, clocks, timestamps, `server_seq`, `game_version`,
`pos_version`, and penalty ledgers are excluded (owner decision D5a).

Implement repetition detection using a position identity that accounts for relevant chess state, not merely the board arrangement.

For repetition identity, account for:

- Piece placement
- Side to move
- Castling rights
- En passant availability when a legal en passant capture exists

Keep game-history-dependent rules separate from rules that can be determined from a single position.

## 8. Chess Notation and Position Formats

Support FEN parsing and serialization.

FEN must preserve:

- Piece placement
- Side to move
- Castling availability
- En passant target
- Halfmove clock
- Fullmove number

Support UCI move parsing and serialization.

Support SAN move notation, including:

- Piece notation
- Pawn moves
- Captures
- Disambiguation
- Castling
- Promotion
- Check
- Checkmate

Consider PGN parsing and export as a separate capability.

Implemented reality (Phase 1 M4): SAN generation and parsing live in
`src/san.rs` as `ChessBoard::to_san` / `ChessBoard::parse_san`, plus
`GameHistory::san_at` / `san_moves` helpers that generate SAN from each
move's pre-move position. Generation emits minimal disambiguation and
derives `+`/`#` from the resulting position's status (true mate only).
Parsing resolves the notation against legal moves (never string
manipulation alone): the `x` capture marker (en passant included) and
`=` promotion suffix must match, castling must be written `O-O`/`O-O-O`
(digit-zero spellings accepted on input), a supplied `+`/`#` must be
exactly right while an absent suffix is accepted, and one or two
trailing `!`/`?` annotation glyphs are accepted and ignored. PGN
remains deferred (decision D4c) and is located in the roadmap **P9
backlog** — the former "Phase 5" pointer is obsolete, since P5 is now the
auth-provider phase.

Invalid input must return descriptive errors rather than panic.

## 9. Public API

Expose a small, clear API.

The public interface should allow callers to:

- Create the initial position.
- Parse a FEN position.
- Export a position as FEN.
- Generate legal moves.
- Validate a requested move.
- Apply a legal move.
- Determine check and game status.
- Convert moves to and from UCI.
- Convert moves to SAN.
- Inspect the board and pieces.

Use `Result` for operations that can fail.

Implemented reality (Phase 1 M5): the aggregate API on `ChessGame`
covers the full game workflow — `new` / `from_board` / `from_fen`
construction, `apply_move`, `legal_moves` / `is_legal_move`,
`status` / `is_terminal` / `result`, `claimable_draws`,
`evaluate_draw_claim` / `apply_draw_claim`, `moves` / `move_count`,
`positions` / `position_at`, `halfmove_clock`, and
`reconstruct` / `reconstruct_from_fen`. Position-level queries
(`side_to_move`, `piece_at`, `to_fen`, castling/ep views) delegate to
the current board. The obsolete `GameState` type was removed in M5;
there is no compatibility alias (no downstream consumers).

Do not expose internal board representations unless there is a clear reason.

## 10. Performance and Correctness

- Prefer correctness over premature optimization.
- Avoid unnecessary heap allocations in move generation.
- Avoid cloning the entire game history for ordinary move validation.
- Keep move generation deterministic.
- Consider bitboards or other optimized representations only when justified by profiling.
- Ensure the implementation works natively and on WebAssembly targets when required.
- Do not introduce unsafe Rust without a compelling, documented reason.

## 11. Testing

Chess-core correctness is critical.

Add unit tests for:

- Initial board setup.
- Legal moves from the initial position.
- Illegal moves.
- Moving into check.
- Check detection.
- Checkmate.
- Stalemate.
- Castling on both sides.
- Castling rights lost after king movement.
- Castling rights lost after rook movement.
- Castling rights lost when a rook is captured on its original square.
- En passant.
- En passant exposing the king to check.
- All four promotion choices.
- Promotion captures.
- Halfmove and fullmove counters.
- FEN round trips.
- UCI round trips.
- SAN notation.
- Threefold repetition.
- Fivefold repetition.
- 50-move claim.
- 75-move automatic draw.
- Insufficient material.

Use well-known chess test positions and perft tests to verify move generation.

### Perft

Implement perft (performance test) as a test utility.

Perft counts the number of legal move sequences up to a specified depth. Use known reference positions and expected node counts to detect move-generation errors.

Do not treat performance measurements alone as proof of correctness.

## 12. External Validation

Where practical, compare results against established chess implementations or published test suites.

Useful validation sources include:

- Perft reference positions
- Standard chess rule test positions
- FEN test positions
- SAN and UCI test cases

External libraries may be used as test-only references, but do not introduce runtime dependencies without evaluating their suitability.

## 13. Suggested Organization

```text
crates/chess-core/
├── Cargo.toml
├── AGENTS.md
└── src/
    ├── lib.rs
    ├── board.rs
    ├── piece.rs
    ├── square.rs
    ├── position.rs
    ├── chess_move.rs
    ├── movegen.rs
    ├── attack.rs
    ├── game.rs
    ├── status.rs
    ├── notation/
    │   ├── mod.rs
    │   ├── fen.rs
    │   ├── uci.rs
    │   └── san.rs
    └── tests/
        ├── move_generation.rs
        ├── special_moves.rs
        ├── game_status.rs
        └── perft.rs
```

This is a suggested structure, not a requirement to create every file immediately.

## 14. Dependency Policy

- Prefer the Rust standard library where practical.
- Evaluate existing chess libraries before implementing a complete rules engine from scratch.
- Do not add dependencies solely for convenience without reviewing maintenance, licensing, compatibility, and API stability.
- Keep serialization and protocol-specific dependencies outside the core domain unless essential.

## 15. General Rules

- Never weaken chess rules to simplify UI implementation.
- Never trust client-side move validation.
- Never allow an invalid position or illegal move to silently corrupt game state.
- Return meaningful errors.
- Keep chess-core deterministic and independently testable.
- Keep the library focused on chess rules rather than application-specific multiplayer behavior.
