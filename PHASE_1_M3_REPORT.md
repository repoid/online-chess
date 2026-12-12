# Phase 1 Milestone 3 Report — Game Termination and Draw Rules

**Date:** 2026-12-12 · **Milestone:** 3 of 5 (Phase 1) ·
**Base:** `93a0135` (M2, accepted) · **Status:** implemented, committed and pushed pending owner review. M4/M5 not started.

## 1. Scope delivered

M3 only, per owner authorization after M2 acceptance at `93a0135`:

- Threefold repetition claims (current-position and intended-move modes).
- Fivefold repetition automatic draw.
- Fifty-move rule claims (current-position and intended-move modes).
- Seventy-five-move automatic draw.
- Dead-position detection for the four approved cases only.
- Checkmate and stalemate precedence; pure position status vs game status separation.
- Pure draw-claim evaluation plus mutating `apply_draw_claim`.
- Domain-level terminal game status (`ChessGameStatus`).
- No clocks or clock penalties (penalty is a beneficiary signal only).
- No SAN/PGN, no `ChessGame` aggregate (M5), no backend/frontend/persistence/multiplayer/AI/platform work, no new dependencies.

## 2. Changed files

New:

- `crates/chess-core/src/draw.rs` — draw-claim types, pure evaluation, mutating claim transition, `GameHistory` termination methods (`game_status`, `claimable_draws`, `evaluate_draw_claim`, `apply_draw_claim`, `claimed_draw`), terminal-state latching.
- `crates/chess-core/tests/status_and_draws.rs` — 30 public-API integration tests for all M3 semantics.
- `PHASE_1_M3_REPORT.md` (this report).

Modified:

- `crates/chess-core/src/status.rs` — `PositionStatus::DeadPosition`; new `DrawReason` and `ChessGameStatus` with documented precedence.
- `crates/chess-core/src/board.rs` — `ChessBoard::is_dead_position()` (four approved cases); `position_status()` reports `DeadPosition` (after mate/stalemate, before check).
- `crates/chess-core/src/history.rs` — `claimed_draw: Option<ClaimedDraw>` latched field; `apply_move` rejects moves on terminal histories (`GameAlreadyOver`); `validate()` verifies latched claims (ply, claimer, rule condition at target). Internal seeded playouts stop at terminal statuses; one internal FEN changed 149→148 to stay within the new 150 termination.
- `crates/chess-core/src/lib.rs` — exports for `ChessGameStatus`, `DrawReason`, `DrawClaimRule`, `DrawClaimEvaluation`, `ClaimInadmissibleReason`, `ClaimedDraw`, `PenaltyDue`; draw-rules capability matrix updated to implemented reality.
- `crates/chess-core/src/error.rs` — `GameAlreadyOver` documentation extended to all terminal conditions.
- `crates/chess-core/tests/facade_boundary.rs` — type-identity/Debug/API audit extended to every new M3 public type and method (amendment C).
- `crates/chess-core/tests/history_repetition.rs` — two M2 tests updated to M3 termination semantics (see §7 deviations); seeded playout stops at terminal statuses.
- `crates/chess-core/AGENTS.md` — §7 updated to implemented M3 reality (precedence, limited dead scope, claim semantics).

No changes to `crates/chess-core/Cargo.toml` (sole dependency remains `cozy-chess = "0.3.4"`), no workspace/platform changes.

## 3. Public API semantics

### Status types (`status.rs`)

- `PositionStatus` — single-position facts only: `Ongoing | Check | Checkmate { winner } | Stalemate | DeadPosition`. Computed by `ChessBoard::position_status()`. Never includes repetition counts, halfmove thresholds, or claims.
- `DrawReason` — `DeadPosition | FivefoldRepetition | SeventyFiveMove` (automatic) and `ThreefoldRepetitionClaim | FiftyMoveClaim` (by successful claim only).
- `ChessGameStatus` — game-level: `Ongoing | Check | Checkmate { winner } | Stalemate | Draw { reason }`, with `is_terminal()`, `winner()`, `draw_reason()` helpers. Claimable conditions are **not** represented here.

### History queries and claims (`draw.rs`, methods on `GameHistory`)

- `game_status() -> ChessGameStatus` — pure computation from the recorded history (claimed-draw latch, current position status, repetition counts, uncapped halfmove snapshots).
- `claimable_draws() -> Vec<DrawClaimRule>` — rules claimable by the side to move **on the current position**, deterministic order (threefold, fifty-move). Empty on terminal histories. Intended-move availability is obtained only through `evaluate_draw_claim(..., Some(mv))`.
- `evaluate_draw_claim(claimer, rule, intended: Option<ChessMove>) -> DrawClaimEvaluation` — pure, `&self`, never mutates in any outcome.
- `apply_draw_claim(claimer, rule, intended) -> ChessResult<DrawClaimEvaluation>` — evaluates, then performs exactly the domain transition for that outcome (§4).
- `claimed_draw() -> Option<ClaimedDraw>` — latched claim metadata: `reason()`, `claimer()`, `intended_move()`, `ply()`.

### Claim outcome types

- `DrawClaimRule::{ThreefoldRepetition, FiftyMove}` with `reason()`.
- `DrawClaimEvaluation::Granted { rule, intended_move }` — a distinct outcome type from any played move (§4).
- `DrawClaimEvaluation::FailedCurrentPosition { rule, penalty_due }`.
- `DrawClaimEvaluation::FailedIntendedMoveLegal { rule, intended_move, penalty_due, status_after_intended_move }`.
- `DrawClaimEvaluation::Inadmissible { reason }`, `ClaimInadmissibleReason::{NotToMove, IllegalIntendedMove, GameAlreadyOver}`.
- `PenaltyDue { beneficiary }` — signal only. Chess-core records that a penalty is due to the claimer's opponent; the amount/application belongs to the future server clock layer. No seconds, no clock state anywhere in this crate.

### Terminal enforcement

`GameHistory::apply_move` returns `Err(GameAlreadyOver)` — leaving moves, snapshots, keys, and counts unchanged — whenever `game_status()` is terminal (mate, stalemate, dead position, fivefold, 75-move, or a latched granted claim). `GameHistory::reconstruct` maps rejections past a terminal point to `IllegalMoveAtPly` at the failing ply, as before.

### FEN boundaries (unchanged from M2, now claim-relevant)

- Repetitions: a FEN-initialized history counts the supplied position once at ply 0. Occurrences before the FEN are unknown and never counted, so no threefold/fivefold credit is invented. Locked by tests in both directions (live third occurrence → FEN restart counts 1 → claim fails; one in-history cycle → 2 → still fails).
- Halfmove clock: part of the supplied FEN state, preserved uncapped by board snapshots. A FEN at 100 is immediately fifty-move claimable; 149 + one quiet move reaches the automatic 75-move draw inside a fresh history.

## 4. Intended-move claim behavior (concrete examples)

Evaluation always simulates an intended move on a temporary copy. Pure evaluation mutates nothing in every outcome.

**Granted intended claim — the move is not played.** Two knight cycles minus the last move (ply 7, Black to move): Black declares `...Ng8` claiming threefold. The simulated target is the start position's third occurrence, so the claim is granted. After `apply_draw_claim`: `ply()` is still 7, the move list is exactly the seven played moves (last is `f3g1`), the knight is still on f6, and the board FEN is unchanged. The intended move exists only as `claimed_draw().intended_move() == Some(f6g8)` metadata, and `game_status()` is `Draw { ThreefoldRepetitionClaim }`.

**Granted intended claim that would have mated — still a draw, move not played.** Fool's-mate position at halfmove 99, Black to move: Black declares `...Qh4#` claiming fifty-move. The quiet mating move would reach halfmove 100, so the claim is granted; the board still shows the pre-move position (`position_status() == Ongoing`, not mate), `ply()` is 0, and the status is `Draw { FiftyMoveClaim }`. Mate precedence never applies here because the move is never played (plan edge semantics, FIDE-style claim-before-playing).

**Failed intended claim with a legal move — the move is played.** Same Fool's-mate position, Black instead claims threefold with `...Qh4`: the target is a first occurrence, so the claim fails with penalty due to White, `apply_draw_claim` plays exactly `d8h4` through the normal validated path, and the resulting status is `Checkmate { winner: Black }` (reported in the evaluation's `status_after_intended_move` and in `game_status()`).

**Failed current-position claim — nothing played, penalty signaled.** At the second occurrence of the start position, White's current-position threefold claim returns `FailedCurrentPosition` with `PenaltyDue { beneficiary: Black }`; history is byte-identical afterwards and play continues (one more shuttle cycle makes the same claim succeed — tested).

**Inadmissible — no mutation in any case.** Wrong player (claimant ≠ side to move, checked before intended-move legality), illegal intended move, or any claim on an already-terminal game (including a second claim after a granted claim) returns `Inadmissible` with board/history unchanged. Order note: the terminal check runs first, so on a finished game the reason is always `GameAlreadyOver`.

Boundary precision is tested: fifty-move current claim fails at 99 and grants at 100 (both colors); an intended quiet move crossing 98→99 fails and is played, while 99→100 grants without playing; pawn moves and captures reset the clock instead of reaching 150.

## 5. Terminal-state precedence (documented policy)

Implemented in `GameHistory::game_status()` and documented on `ChessGameStatus`:

1. **Checkmate** — including mate delivered on the 150th halfmove, which beats the seventy-five-move draw (tested for both colors: `...Qh4#` by Black and `Ra8#` back-rank by White at halfmove 150).
2. **Stalemate, then dead position** — single-position terminal facts.
3. **Automatic draws** — fivefold repetition, then the seventy-five-move rule (150 halfmoves without pawn move/capture; scan skips snapshots that were themselves checkmate).
4. **Recorded granted claim** — in code this latch is consulted first, which is equivalent in reachable histories because `apply_move` prevents any moves after a granted claim, so no condition can arise beyond it.
5. **Claimable availability** — query only (`claimable_draws()`); never a terminal status by itself. A position occurring three times or reaching 100 halfmoves is still `Ongoing`/`Check` until claimed.
6. **Ongoing / check.**

Position-only vs game-level distinction is explicit and tested: a bare board at halfmove 150 is `PositionStatus::Ongoing` while a history starting there is `Draw { SeventyFiveMove }`; a thrice-repeated board is ongoing as a position but claimable as a game.

## 6. Test commands and actual results

All commands run 2026-12-12 on the M3 tree:

| Command | Result |
|---|---|
| `cargo fmt --all` then `cargo fmt --all -- --check` | clean (`FMT_OK`) |
| `cargo test --workspace` | **pass**: chess-core unit 41 passed / 1 ignored (release perft gate); `facade_boundary` 3 passed; `history_repetition` 19 passed; `m1_verification` 6 passed; `status_and_draws` 30 passed; all other suites 0 tests, ok |
| `cargo test -p chess-core --test status_and_draws` | 30 passed, 0 failed |
| `cargo clippy -p chess-core --all-targets --all-features` | 0 chess-core warnings |
| `cargo clippy --workspace --all-targets --all-features` | only pre-existing warnings: `packages/ui` template `redundant_closure` (1) and 8 unused workspace-dependency manifest warnings |
| `cargo check --workspace` | pass |
| `cargo check -p chess-core --target wasm32-unknown-unknown` | pass |
| `cargo check -p api --target wasm32-unknown-unknown` | pass |
| `cargo check -p web --target wasm32-unknown-unknown` | pass |
| `cargo doc -p chess-core --no-deps` | generated |
| `cargo test -p chess-core --release --lib -- --ignored` | Kiwipete perft d5 = 193,690,690 ok (1 passed, 1.31s) |
| `grep -rn cozy crates/chess-core/src/` | exactly the same 4 private hits as M1/M2 (`convert.rs:13`, `convert.rs:88` comment, `board.rs:1`, `board.rs:105`); `draw.rs`, `history.rs`, `status.rs` have none |

M3 test coverage (`tests/status_and_draws.rs`, 30 tests; plus 1 unit test in `draw.rs` and facade-boundary additions):

- Position-only vs game status; check non-terminal.
- All four dead cases positive (both colors/sides where applicable: K–K, K+B–K, K+N–K, K+B–K+B same-color), including a dead position arising after a capture; near-misses negative: opposite-color bishops, K+N+N–K, two same-color bishops on one side, K+B–K+N, K+R–K, pawn/queen material.
- Mate (both winners), stalemate terminal at game level.
- Threefold: current granted at 3rd occurrence; unavailable at 2nd (penalty signal, no mutation, later success after continuing); intended granted without playing (White-cycle/Black-intended at ply 7); failed intended legal move played + penalty + predicted status; granted intended mating move draws without playing; failed intended mating move played → mate.
- Fivefold automatic at 5th occurrence (no claim); fourfold still only claimable.
- Fifty-move: exact threshold both colors (99 fails / 100 grants, current); intended crossing 99→100 grants unplayed; intended stopping at 99 fails and plays; threefold+fifty simultaneously claimable; pawn/capture resets.
- Seventy-five: automatic at 150 (by move and by FEN); mate-on-150 precedence both colors.
- Inadmissible: wrong player (current and intended, incl. at a real fifty-move position) and illegal intended moves — all without mutation.
- FEN boundaries: repetitions before a FEN not counted (live-3rd → restart-1 → claim fails; +1 cycle → 2); FEN halfmove clock claimable/terminal as supplied.
- Terminal/repeated operations: moves rejected after mate, stalemate, dead, fivefold, 75-move, and granted claims; second claims after a granted claim are `Inadmissible(GameAlreadyOver)` and idempotent; claims after automatic draws inadmissible; evaluation helper semantics (`is_granted`, `penalty_due`, `intended_move`).

## 7. Limitations and plan deviations

1. **Dead positions — approved limited scope only.** Detected: K–K, K+B–K, K+N–K, K+B–K+B (same square color). Explicitly **not** detected (game continues, documented in API docs and locked by negative tests): opposite-color K+B–K+B, multiple same-color bishops on one side, K+B–K+N, and any other FIDE-dead material outside the four cases. No claim of complete FIDE dead-position detection is made anywhere.
2. **M2 test updates (intentional semantics change, not a regression).** `snapshots_preserve_uncapped_halfmove_while_keys_ignore_it` and `reconstruction_from_fen_position` previously played quiet moves to halfmove 151. Under M3 the game ends automatically at 150, so those tests now assert termination at 150 (`GameAlreadyOver` / `IllegalMoveAtPly { ply: 2 }`) and use a 148-start reconstruction for the counter-preservation assertions. Counter preservation itself is unchanged and still covered.
3. **Legacy `GameState` cursor unchanged.** `GameState::make_move` still gates only on `position_status().is_terminal()` (which now includes `DeadPosition` automatically) and therefore does not, by itself, enforce fivefold/75-move termination or claims. It is the pre-M2 rules cursor scheduled for replacement by the `ChessGame` aggregate in M5; all M3 termination/claim semantics live on `GameHistory`, which is the authoritative history type. Its existing halfmove test (playing past 150 through the legacy cursor) is preserved deliberately and noted here.
4. **Claim API placement.** The plan sketched claim methods on the future game aggregate; since the `ChessGame` aggregate is M5 and out of scope here, the methods are implemented on `GameHistory` (the M2 history type that records positions/moves/counts), with claim types in the new `draw.rs`. M5 can re-expose them on `ChessGame` without changing semantics.
5. **Penalty amount is out of scope by design.** `PenaltyDue` carries only the beneficiary color. No 120-second (or any) deduction, clock, or flag-fall logic exists in chess-core; the server layer will interpret the signal.
6. **Claimant must be side to move.** Both current-position and intended-move claims require `claimer == side_to_move`; terminal check precedes it. A claim by the non-mover is `Inadmissible(NotToMove)` with no penalty signal (penalties attach only to failed *admissible* claims).
7. **`apply_draw_claim` returns `ChessResult` per plan signature**, but currently every path is represented in the returned evaluation (`Ok(...)`); `Err` is reserved for future fallibility and currently unused. No error variant was added for claims.
8. **Draw by agreement, resignation, clocks/flags, and draw offers** are application-layer concerns and are not represented (plan/M5+ scope).
9. **Automatic-draw scans are history-wide latches.** `game_status()` detects fivefold/75-move conditions from any recorded snapshot. In histories built through `apply_move` play stops at the first terminal snapshot, so latching is exact; histories cannot be extended past a terminal status through the public API anymore.

## 8. Handoff state

- M3 implementation complete; all gates above executed with actual results shown.
- No M4 (SAN) or M5 (`ChessGame`) work started.
- Committed and pushed as a single M3 commit on `main`, on top of M2 `93a0135`.
- Stopping for owner review of this report and the M3 diff before M4.
