# Phase 1 Milestone 1 Report — Chess Core Facade Hardening

**Project:** Online Chess · **Date:** 2026-12-12 · **Milestone:** M1 (of M1–M5)
**Base implementation:** commit `702d0af` (pushed). This verification round was
added before requesting final M1 approval, at owner request, and is committed
and pushed with this report.
**Status:** M1 complete pending owner approval. **M2 has not been started.**
No backend, frontend, multiplayer, persistence, AI, or platform work has been
introduced; the only crate changed is `crates/chess-core`.

Plan: `PHASE_1_PLAN.md` (approved 2026-12-12, decisions D4–D9, amendments A–D).

## 1. What M1 implemented (summary)

- Project-owned facade over `cozy-chess 0.3.4`; all cozy types removed from the
  public API (amendment C); conversions are crate-private (`convert.rs`).
- Correct checkmate winner for both colors, correct en-passant square for both
  sides to move, per-color castling rights, promotion restricted to
  Knight/Bishop/Rook/Queen by type.
- Board-owned uncapped halfmove clock (amendment A): FEN values >100
  round-trip; internal engine copy clamped to 100 for move generation only.
- Project-owned `is_in_check(color)` attack scan, correct for either color
  (amendment B).
- `ChessBoard` query/apply API and rules-only `GameState` cursor (no identity,
  D5a). Standard chess only; Chess960/Shredder-FEN castling rejected
  (amendment D). Dead `serde` feature/`criterion` removed (D6);
  `shared-state-spike` removed (D7).

## 2. Verification added in this round

### 2.1 Differential `is_in_check` tests (unit, `board.rs` tests)

A helper (`assert_check`) parses each FEN through the public facade, asserts
hand-computed expectations for **both** colors, and differentially compares
the side-to-move result against the internal engine's `checkers()` bitboard.
New tests:

| Test | Coverage |
|---|---|
| `is_in_check_pawn_attacks_both_colors` | Black pawn d2→e1 (W), white pawn d7→e8 (B), pawns one rank short (false both ways), pawns of each color as side to move |
| `is_in_check_knight_attacks_both_colors` | Nf3→e1, Nf6→e8, near-miss knights d2/e6 (false) |
| `is_in_check_king_attacks` | Kings distance ≥2 (false); adjacent kings both reported in check (see §5.3) |
| `is_in_check_sliding_pieces_both_colors` | Rook file checks (both colors), bishop diagonals (both), queen file + diagonal (both), wrong-ray/wrong-line non-checks |
| `is_in_check_blockers_stop_sliding_attacks` | Attacker's own pawn blocks rook; defender's pawn blocks rook and bishop; white pawn on the queen's diagonal; piece behind the king irrelevant |
| `is_in_check_pinned_enemy_piece_still_attacks` | Black bishop d6 pinned to Kh6 by Ra6 still attacks e5 (white king in check); controls without rook and with king off-diagonal; pinned bishop has zero legal moves when Black to move |
| `is_in_check_lone_kings_no_check` | Bare kings: no check either color, either side to move |

Both colors and both side-to-move configurations are covered for every
attacker type. The non-side-to-move king in check is unreachable in legal
play (and rejected by FEN validation for piece attacks), so the differential
comparison is against the side to move, with the other color asserted by hand.

### 2.2 Halfmove/FEN boundary tests (integration, `tests/m1_verification.rs`)

For each halfmove value in **99, 100, 149, 150, 151** (fullmove 77 in FEN):

- `halfmove_boundaries_round_trip_and_clone`: exact FEN round-trip,
  reparse structural equality, `clone()` preservation (counter, fullmove,
  FEN), quiet White move increments with fullmove preserved at 77, quiet
  Black move increments again with fullmove advancing to 78, original board
  unchanged by immutable `apply`.
- `halfmove_resets_on_pawn_move_capture_and_en_passant_at_boundaries`:
  pawn move (e2e4), ordinary capture (e4×d5), and en-passant capture
  (e5×d6 e.p., captured pawn removed, ep target cleared) each reset the
  counter to 0 at every boundary value; fullmove preserved on White's move.
- `halfmove_100_is_not_a_cap_in_the_public_api`: 100→101→102 across two
  quiet moves with correct FEN/fullmove.

### 2.3 Castling through the public API (integration)

`all_four_castling_moves_end_to_end` verifies each of `e1g1`, `e1c1`,
`e8g8`, `e8c8` for: UCI parse + format round-trip (`to_uci_string`), presence
in `legal_moves()`, `is_legal_move`, application result (king and rook final
squares, vacated squares empty), castling rights after (mover cleared,
opponent retained, `castling_rights_for(mover)` all-false), side to move,
halfmove=1, and exact expected FEN serialization
(`…R4RK1 b kq - 1 1`, `…2KR3R b kq - 1 1`, `r4rk1… w KQ - 1 2`,
`2kr3r… w KQ - 1 2`), each re-parsing to an equal board.
`engine_castling_encoding_is_not_accepted_as_public_move` asserts the
engine's `e1h1`/`e1a1` forms are not legal public moves (see defect §5.1).

### 2.4 Public API audit tests (`tests/facade_boundary.rs`)

Pre-existing: `type_name` identity audit over all 10 public types and the
full public workflow. Added:
`every_public_constructor_return_and_trait_is_project_owned` — `type_name`
checks on values returned by every public constructor/method
(`from_fen`, `apply`, `make_move`, `legal_moves`, `castling_rights_for`,
`en_passant`, `piece_at`, `winner`, `from_char`, `ChessSquare::new`, history
slice, public fields of `ChessMove`/`ChessCastleRights`), `ChessResult<T>`
aliases, `Debug` output of `ChessBoard`/`GameState` contains no engine
identifiers, and `ChessError` is a plain `std::error::Error`.

### 2.5 Pre-existing M1 coverage retained

Perft: startpos d1–d5 (`20/400/8,902/197,281/4,865,609`), Kiwipete d1–d4
(`48/2,039/97,862/4,085,603`), Kiwipete d5 `193,690,690` as release-mode
ignored gate. Fool's mate (winner Black) and Scholar's mate (winner White),
stalemate, per-color castling rights and rights loss (king/rook/rook
capture), castling through check illegal, en-passant both colors and pinned
en-passant illegal, all four promotions + capture-promotion + invalid
promotions rejected by the type, halfmove 150 round-trip, invalid-FEN battery
(errors, no panics), illegal move leaves state unchanged, structural equality
vs `same_position`, `GameState` terminal/illegal/high-halfmove behavior.

Total chess-core tests now: **40 passed, 1 ignored** (31 unit + 3
facade-boundary + 6 m1-verification).

## 3. Commands run and actual results (2026-12-12, after final code changes)

| Command | Result |
|---|---|
| `cargo fmt --all` then `cargo fmt --all -- --check` | ✅ clean (`FMT_OK`) |
| `cargo check --workspace` | ✅ Finished (8 pre-existing unused-workspace-dependency manifest warnings, §6) |
| `cargo test --workspace` | ✅ chess-core unit 31 passed / 1 ignored; `facade_boundary` 3 passed; `m1_verification` 6 passed; all other workspace suites 0 tests, ok |
| `cargo test -p chess-core --release --lib -- --ignored` | ✅ 1 passed (`perft_kiwipete_depth_5_release` = 193,690,690, 1.30s) |
| `cargo clippy -p chess-core --all-targets --all-features` | ✅ 0 chess-core warnings (only the 8 workspace-manifest warnings) |
| `cargo clippy --workspace --all-targets --all-features` | ✅ no errors; chess-core clean; pre-existing `ui` template `redundant_closure` (1) + 8 manifest warnings (§6) |
| `cargo check -p chess-core --target wasm32-unknown-unknown` | ✅ |
| `cargo check -p api --target wasm32-unknown-unknown` | ✅ |
| `cargo check -p web --target wasm32-unknown-unknown` | ✅ |
| `cargo doc -p chess-core --no-deps` | ✅ generated |

## 4. Public API audit results

Source audit (this round, after fixes):

- `grep -rn cozy crates/chess-core/src/` → exactly 4 hits, all private:
  `board.rs:1` (`use cozy_chess::{Board, PieceMoves}` — private storage and
  the test-only perft helper), `board.rs:104` (private FEN error type in a
  `map_err` closure), `convert.rs:13` (crate-private conversion module),
  `convert.rs:88` (comment).
- `grep -rn "pub " src/` filtered for engine-type names → no public item
  names a cozy type (only hits are the project type `ChessCastleRights`).
- `grep "impl From/Into"` → none. No public conversion traits in either
  direction.
- Public re-exports (`lib.rs:27-34`) are exactly the 10 project types:
  `ChessBoard`, `ChessCastleRights`, `ChessMove`, `ChessColor`, `ChessError`,
  `ChessResult`, `GameState`, `ChessPiece`, `PromotionPiece`, `ChessSquare`,
  `PositionStatus`. Modules are private (`mod`, not `pub mod`, except the
  documentation-only `draw_rules`).
- Integration audit tests (§2.4) prove at compile time and at runtime that
  callers who only depend on `chess_core` can name every public type, and
  that returned values' concrete types are project-owned (`type_name`
  contains no `cozy`).
- `crates/chess-core/Cargo.toml` declares a single dependency,
  `cozy-chess = "0.3.4"`; it is not re-exported.

## 5. Defects found during verification (all fixed or documented)

1. **`is_legal_move` accepted the engine castling encoding (fixed).**
   Validation converted the caller's move to engine form and searched
   engine-generated moves, so a hand-built `e1h1` (king-captures-rook,
   the engine's O-O encoding) matched the generated castling move and
   would have been accepted — and `apply` would have castled. The public
   translation is one-way (generation emits `e1g1`), so `is_legal_move`
   now compares in public move space against `legal_moves()`. Regression
   test: `engine_castling_encoding_is_not_accepted_as_public_move`.
2. **Derived `Debug` leaked engine internals (fixed).** `ChessBoard`
   derived `Debug` printed `Board { inner: ZobristBoard { … } }`,
   exposing engine representation through a public trait. Replaced with a
   manual project-owned `Debug` (FEN + uncapped halfmove). `GameState`'s
   derived `Debug` now renders only project types. Regression assertions
   in `facade_boundary.rs`.
3. **Engine FEN validator ignores king adjacency (documented, no code
   change).** Cozy's `calculate_checkers_and_pins` does not count king
   attacks, so an adjacent-kings FEN is accepted by parsing (verified by
   test). Such a position is unreachable in legal play; our scan correctly
   reports both kings in check. Noted here so M2+ does not rely on the
   engine validator for king-adjacency rejection.

### `is_in_check` review summary (task 5)

Reviewed `board.rs::is_in_check/is_square_attacked/ray_attacked` and
documented assumptions on the method: geometric (FIDE 3.1.2) attack
semantics — pinned pieces still attack; rays stop at the first piece of
either color; correct pawn direction per attacker color; exactly-one-king
invariant from engine-validated boards (first king found wins); non-side-
to-move queries answered symmetrically; missing king → `false` (defensive,
unreachable through validated constructors); O(64) king lookup acceptable
at game scale. No correctness defects found; the differential battery
(§2.1) passes against the engine's checker calculation for the side to
move, and hand assertions cover the other color.

## 6. Known limitations

- **By-design M1 scope:** no `GameHistory`/`RepetitionKey`, draw claims or
  automatic draws, SAN, PGN, or `ChessGame` aggregate yet (M2–M5; PGN is
  Phase 5 per D4c). `same_position` still delegates to the engine (M2
  cross-check tripwire pending).
- `PositionStatus` has no dead-position variant yet; the approved 4-case
  dead-position detection lands in M3, not M1.
- Missing-king `false` branch in `is_in_check` is defensive only:
  engine-validated boards always contain exactly one king per color, so
  it cannot be exercised through any public constructor (see §2.1 note).
- Adjacent-kings FEN is accepted by the engine validator (§5.3); legal
  play can never produce it.
- Kiwipete perft d5 (193,690,690) runs only as the release-mode ignored
  gate, per plan §6; debug suites stay ≤ d4 there (startpos d5 included).
- Pre-existing workspace warnings untouched (out of M1 scope):
  8 unused workspace-dependency manifest warnings (`axum`, `chess-core`,
  `futures`, `serde`, `serde_json`, `tokio`, `tower`, `uuid`) and the
  `packages/ui` template `redundant_closure` clippy warning.
- `is_legal_move` now generates the public move list (O(moves)) instead of
  a streaming engine search; negligible at game scale, and it buys the
  single-source-of-truth public-space comparison (§5.1).

## 7. Deviations from `PHASE_1_PLAN.md`

1. **Naming:** plan §4 wrote `castle_rights()`/`castle_rights_for(color)`;
   the implemented API is `castling_rights()`/`castling_rights_for(color)`
   (consistent with `ChessCastleRights`). Semantics match the plan.
2. **`DeadPosition` status:** plan §4 listed it among single-position
   statuses for the facade; M1 ships `PositionStatus` without it because
   dead-position detection requires the M3 material rules. Deferred, not
   dropped.
3. **`ChessGameStatus`/`DrawReason`:** plan §4 said the type is "retained
   but produced in M3". M1 instead removed it from the public API entirely
   until M3 introduces the game-level status with history; `GameState::
   status()` currently returns the position-level `PositionStatus`.
   (Breaking change is safe: no consumers existed.)
4. **`InvalidSan` variant** exists in `ChessError` but is unused until M4
   implements SAN. Harmless forward declaration, noted for completeness.
5. No other deviations known: D4(c) (no PGN), D5(a) (no identity in core),
   D6 (serde/criterion removed), D7 (spike removed), D8 (no `proptest`
   added), D9 (no claim API yet — M3), amendments A–D implemented as
   specified, including uncapped halfmove ownership in `ChessBoard`,
   either-color `is_in_check`, no cozy types in the public API, and
   standard-chess-only castling.

## 8. Handoff state

- Working tree committed and pushed for owner review of M1.
- **M2 not started.** Next step after approval: M2 (`RepetitionKey`,
  `GameHistory`) per `PHASE_1_PLAN.md` §4–§6.
