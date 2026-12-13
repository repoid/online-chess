# Phase 1 Report — Chess Core and Game Domain (M1–M5)

**Base:** commit `9843b90` (M4 fix, accepted) · **Status:** M5 implemented, validated, committed and pushed as a single commit on `main` on top of `9843b90`. The M5 commit hash is recorded in the owner handoff message (a commit cannot contain its own hash; prior milestone reports follow the same convention). Phase 1 is complete. Phase 2 is **not** started.

---

## 1. Scope delivered

Phase 1 delivered the framework-independent chess rules/domain crate `crates/chess-core` plus the `ChessGame` domain aggregate, per the owner-approved `PHASE_1_PLAN.md` (decisions D4–D9, amendments A–D):

- **M1** — `ChessBoard` facade hardening: differential move-generation checks, halfmove-clock and castling coverage, public API audit.
- **M2** — `RepetitionKey` and `GameHistory`: position snapshots, repetition keys/counts, halfmove clock tracking, history reconstruction.
- **M3** — Game termination and draw rules: checkmate/stalemate precedence, automatic fivefold and 75-move draws, claimable-draw evaluation, intended-move and current-position claim outcomes with typed penalty-due signals.
- **M4** — Chess notation and position interchange: SAN generation/parsing (disambiguation, promotion, check/mate suffixes), UCI conversion, FEN interchange. Follow-up fix `9843b90` made SAN parsing UTF-8 safe.
- **M5** — `ChessGame` aggregate integrating board + history + status + draw rules into one coherent public API; removal of the obsolete `GameState`; documentation close-out; this report.

## 2. Milestones and commits

| Milestone | Commit | Diffstat | Summary |
|---|---|---|---|
| Phase 1 start | `5e559aa` | plan only | Added `PHASE_1_PLAN.md` |
| Plan approval | `702d0af` | — | Owner approval with decisions D4–D9, amendments A–D; M1 base implementation |
| M1 verification | `4c06a41` | 4 files, +945/−13 | Differential checks, halfmove/castling coverage, API audit, M1 report |
| M2 | `93a0135` | 7 files, +1888/−11 | `RepetitionKey`, `GameHistory`, reconstruction, M2 report |
| M3 | `60d1c0f` | 11 files, +2158/−34 | Termination, automatic draws, draw claims, M3 report |
| M4 | `ed93f59` | 6 files, +1027/−1 | SAN + UCI + FEN interchange (`san.rs` +436, tests +534) |
| M4 fix | `9843b90` | 2 files, +101/−35 | UTF-8-safe SAN parsing |
| M5 | on top of `9843b90` | 12 files | `ChessGame` aggregate, `GameState` removal, castling-translation defect fix, docs close-out, this report |

Report files: `PHASE_1_M1_REPORT.md`, `PHASE_1_M2_REPORT.md`, `PHASE_1_M3_REPORT.md` exist. **There is no `PHASE_1_M4_REPORT.md`**; M4 evidence lives in commit messages `ed93f59`/`9843b90`, the M4 sections of `crates/chess-core/AGENTS.md`, and `crates/chess-core/tests/san.rs`. This is noted here for transparency.

## 3. Changed files (M5)

Implementation:
- `crates/chess-core/src/game.rs` — new `ChessGame` aggregate (owns a single `GameHistory`; current position is always the last snapshot; `move_count()` derived from history ply).
- `crates/chess-core/src/lib.rs` — exports `ChessGame`; `GameState` removed.
- `crates/chess-core/src/convert.rs` — castling translation is now piece-aware (defect fix, §6).
- `crates/chess-core/src/board.rs` — `legal_moves`/`apply` forward the moving piece to the converter.

Tests:
- `crates/chess-core/tests/game_model.rs` — new, 27 tests (construction, move application, terminal games, all five draw-claim outcomes, reconstruction equivalence incl. non-standard FEN, seeded playout invariants).
- `crates/chess-core/tests/m1_verification.rs` — regression test for the castling-translation defect.
- `crates/chess-core/tests/facade_boundary.rs` — updated from `GameState` to `ChessGame`.

Documentation:
- `crates/chess-core/AGENTS.md`, `docs/architecture/overview.md`, `docs/architecture/implementation-roadmap.md`, `docs/architecture/review-notes.md` (new §15 entry; historical notes preserved), `PHASE_1_REPORT.md` (this file).

## 4. Public API decisions

- **`ChessGame` is the authoritative rules-level aggregate.** It owns one `GameHistory`; there is no duplicate mutable board/history state that can diverge. `current_position()` always equals the last history snapshot.
- **No redundant counters.** `move_count()` is derived from history ply; no stored `pos_version`, `server_seq`, or `game_version` (D5a).
- **Result representation reuses existing types.** `ChessGame::result()` returns `Option<ChessGameStatus>`: `None` while ongoing, `Some(status)` when terminal. No `GameResult` type was invented; position status (`ChessStatus`), game status, and result remain one non-contradictory chain documented in `AGENTS.md` §3.
- **Draw-claim API integrates M3 semantics unchanged.** `evaluate_draw_claim` is non-mutating; `apply_draw_claim` always returns `Ok` with the evaluation — inadmissible outcomes are `DrawClaimEvaluation::Inadmissible { reason }`, never `Err`. Only `apply_move` returns `Err(ChessError::GameAlreadyOver)` after termination.
- **`GameState` removed** with no compatibility alias: no approved downstream consumers required preservation, and `chess-core` has no other in-crate users of it.
- **Reconstruction wrappers.** `ChessGame::reconstruct` / `reconstruct_from_fen` delegate to `GameHistory::reconstruct*`; no second reconstruction implementation exists.
- **Identity/infrastructure exclusions held (D5a):** no `GameId`, `PlayerId`, seats, auth, timestamps/wall-clock, `server_seq`, `game_version`, stored `pos_version`, penalty ledgers, clocks, serde derives, or new dependencies. No `cozy_chess` types leak through the public API (enforced by `tests/facade_boundary.rs`).

## 5. Mandatory invariants (verified by tests)

- Current position == last `GameHistory` snapshot; applied-move count == history ply.
- Every successful move recorded exactly once; illegal moves do not mutate the game.
- Initial position retained, including FEN starts; no invented pre-FEN history or repetition occurrences.
- Terminal games reject further moves (`Err(GameAlreadyOver)`) and further claims (inadmissible).
- Precedence preserved: checkmate/stalemate before automatic draws; mate beats the 75-move rule on the same applied move (tested at halfmove 150).
- Claimable threefold/fifty-move conditions never terminate a game by themselves.
- All five approved draw-claim outcomes: granted current-position (drawn, no move), granted intended-move (drawn, intended move not applied even if it would mate), failed current-position (no mutation + penalty-due signal), failed intended-move with legal move (exactly that move applied once + penalty-due signal), illegal intended move / wrong player / terminal game (no mutation).
- Reconstruction from (initial position + move sequence) agrees with live play on position, history, repetition keys/counts, halfmove clocks, move sequence/count, status, claimable draws, and terminal result — for both the standard start and a non-standard FEN.

## 6. Defect found and fixed during M5

**M1 castling-translation bug (fixed in M5, regression-tested).** `convert.rs::translate_engine_castle` / `translate_public_castle` matched back-rank square pairs (`e1h1`/`e1a1` engine ↔ `e1g1`/`e1c1` public) for *any* piece. A non-king piece on e1/e8 (e.g. a promoted queen) had genuine `e1a1`/`e1h1` moves mistranslated into castling targets, causing duplicate `legal_moves()` entries, lost corner moves, false SAN "ambiguous" errors, and `apply` landing the piece on the wrong square. Fix: translation is now gated on the moving piece being a king (`Piece::King` / `ChessPiece::King`); `board.rs` forwards the piece. SAN castling detection (`san.rs`) was already piece-aware and needed no change. Verified engine-vs-wrapper move sets identical on the trigger position; regression test `tests/m1_verification.rs::non_king_back_rank_moves_are_not_translated_as_castling` covers white and black trigger FENs.

## 7. Test commands and actual results

All gates executed on 2026-12-13 against the final M5 working tree; results captured, not assumed.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | ✅ clean (no output) |
| `cargo test --workspace` | ✅ all passed — see counts below |
| `cargo clippy --workspace --all-targets --all-features` | ✅ exit 0; warnings listed in §8 |
| `cargo check -p chess-core --target wasm32-unknown-unknown` | ✅ finished (manifest warnings only) |
| `cargo doc -p chess-core --no-deps` | ✅ generated `target/doc/chess_core/index.html` |
| `cargo test --release -- --ignored` | ✅ `perft_kiwipete_depth_5_release ... ok` (1.29s) |

`cargo test --workspace` per-suite results (0 failures everywhere):

| Suite | Passed | Ignored |
|---|---|---|
| `chess-core` lib | 43 | 1 (release perft) |
| `tests/facade_boundary.rs` | 3 | 0 |
| `tests/game_model.rs` | 27 | 0 |
| `tests/history_repetition.rs` | 19 | 0 |
| `tests/m1_verification.rs` | 7 | 0 |
| `tests/san.rs` | 24 | 0 |
| `tests/status_and_draws.rs` | 30 | 0 |
| **Total** | **153** | **1** |

## 8. Warnings (reported separately, none introduced by M5)

Workspace/template warnings (pre-existing, out of M5 scope):
- 8 unused workspace dependencies in the root manifest: `axum`, `chess-core`, `futures`, `serde`, `serde_json`, `tokio`, `tower`, `uuid`.
- `packages/ui/src/echo.rs:8` — `clippy::redundant_closure` (template code).

`chess-core` warnings (pre-existing, out of M5 scope):
- `src/san.rs` — `clippy::manual_contains` (M4 code; left untouched in M5 to keep the diff scoped).

M5 introduced no new warnings.

## 9. Release perft evidence

`cargo test --release -- --ignored` → `board::tests::perft_kiwipete_depth_5_release ... ok` in 1.29s. The test asserts the Kiwipete depth-5 node count equals **193,690,690**, matching the M1 baseline. No regression from the M5 aggregate or the castling-translation fix (the fix only affects non-king back-rank moves, which do not occur in the perft positions' generated move sets in a way that changes counts; the release perft confirms this empirically).

## 10. Known limitations and deferred work

- **Dead-position detection recognizes only the four approved cases** (K vs K, K vs KN/KBB-equivalent per plan). This is *not* complete FIDE dead-position detection; the limitation is explicitly retained in `AGENTS.md` and the roadmap.
- **PGN import/export is deferred to Phase 5** (decision D4c); SAN/UCI/FEN interchange is complete.
- Draw by agreement, resignation, clocks/flags, and draw offers are application-layer concerns and are not represented in `chess-core`.
- Penalty *amounts* are out of scope by design: `PenaltyDue` carries only the beneficiary color; the server layer interprets the signal.
- No `PHASE_1_M4_REPORT.md` exists (see §2).
- The two pre-existing warning groups in §8 remain open for a future cleanup milestone.

## 11. Phase 1 exclusions — explicit statement

**Phase 1 implements no Phase 2, multiplayer, or backend work.** There is no `chess-models` crate, no `game-server`, no WebSocket/matchmaking/persistence code, no frontend changes (`packages/*` untouched), and no identity/infrastructure concerns in `chess-core`. The server remains to be built as the authoritative source of game state in a later phase, consuming `chess-core` as a library.

## 12. Handoff state

- M5 implementation, tests, and documentation complete; all gates in §7 executed with actual results captured.
- Final diff reviewed for scope: no changes outside M5 scope, no `cozy_chess` leakage, no duplicate/contradictory game state, no new dependencies, no changes to approved M1–M4 behavior (the single behavioral fix in §6 corrects an M1 defect and is regression-tested), and no remaining authoritative use of `GameState`.
- Committed and pushed as a single M5 commit on `main`, on top of `9843b90`; hash recorded in the owner handoff message.
- **Phase 1 complete. Stopping for owner review. Phase 2 not started.**