# Phase 1 Plan — Chess Core and Game Domain

**Project:** Online Chess · **Date:** 2026-12-12 · **Phase:** 1 (Chess Core and Game Domain)
**Status:** APPROVED by owner 2026-12-12 with decisions D4–D9 and amendments A–D (§7, §9).
**Milestone 1 only is authorized.** M2–M5 must not start until the M1 report is reviewed.
This document was produced by read-only inspection plus re-executed
verification commands; the only file added originally was this plan.

Authoritative inputs read in full: root `AGENTS.md`, `README.md`, `prompts/README.md`,
`prompts/00`–`03`, all of `docs/architecture/` (`overview.md`, `multiplayer.md`,
`implementation-roadmap.md` P1 section, `platform-support.md`, `review-notes.md`),
ADRs 0001–0008 (especially 0002, 0003, 0004, 0005, 0006, 0007), `PHASE_0_REPORT.md`,
`crates/chess-core/AGENTS.md`, and the current `crates/chess-core/src/lib.rs` facade.
Where documents disagree, this plan trusts source files and Git history, per instructions.

---

## 1. Phase 0 housekeeping verification (executed 2026-12-12, clean tree at `fcb2405`)

Commands re-run this session: `git status/log/ls-files`, `cargo fmt --all -- --check`,
`cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace
--all-targets --all-features`, `cargo check -p chess-core/-p api/-p web --target
wasm32-unknown-unknown`, `cargo tree`, `timeout 90 cargo run -p shared-state-spike`,
plus source inspection of the vendored `cozy-chess 0.3.4` crate in the local registry.

| # | Check | Verdict |
|---|---|---|
| 1 | Dioxus = 0.7.10 | ✅ `[workspace.dependencies] dioxus = "0.7.10"`; lockfile resolves dioxus/dioxus-server/dioxus-fullstack all **0.7.10**; all platform crates use `dioxus = { workspace = true }`. Note: local `dx` CLI is **0.7.11** (CLI ≠ library; record, do not change). |
| 2 | Workspace members/deps match Phase 0 report | ✅ Explicit member list: 5 `packages/*` + `crates/chess-core` + `crates/shared-state-spike`, exactly as reported. `chess-models`/`game-server` (ADR-0003) do **not** exist yet — Phase 1 must not assume them. |
| 3 | `Cargo.lock` committed & consistent | ✅ Tracked (`git ls-files`), builds/tests resolve from it. Minor report imprecision: its compatibility table lists manifest *requirements*; resolved versions differ (tokio lock 1.54.2 vs req 1.42, uuid 1.29.3 vs 1.17, serde 1.0.230). Not a defect. |
| 4 | Spike test evidence documented | ✅ `PHASE_0_REPORT.md` §7 documents the mechanism and 9-step sequence. Evidence is **asserts in `main()` via `cargo run`**, not `cargo test` (0 tests run under test harness). Re-executed this session: **all 9 steps PASSED**, exit 0. |
| 5 | Spike isolated & removable | ⚠️ Isolation ✅: no production crate depends on it (`cargo tree -i` shows only itself; zero `chess-core` consumers in `packages/*` — `api` is still the template `echo`). Its extra deps (`reqwest`, `tokio-tungstenite`, `dioxus-fullstack-core`) are ordinary `[dependencies]` of the spike binary (report calls them "test only" — inaccurate in kind, isolation holds in effect). Removable ✅: evidence is in the report + Git history (`fcb2405`); deleting the crate loses no evidence. **Decision D7 (§8): when to remove.** |
| 6 | Clippy warnings accurately reported | ⚠️ Report says "PASS (warnings only) / Clean (warnings only)" — imprecise. Actual today: **chess-core 0 warnings**; `packages/ui` 1 (`redundant_closure`, template `echo.rs:8`); spike 4 (unused import, 2× useless conversion, non-snake-case `App`); workspace manifest 1 (unused workspace dep `chess-core`, because nothing consumes it yet). Production chess-core is clean; warnings are spike/template/manifest only. |
| 7 | No accidental Phase 1 work committed | ✅ HEAD `fcb2405` "Phase 0 — Review Corrections". `chess-core` contains only the facade + perft tests + doc-only `draw_rules` module (no `GameHistory`, claims, SAN/PGN). No implementation in this session beyond this plan file. |

### Discrepancies found (trust source/Git over docs)

1. **Facade boundary claim is false.** `PHASE_0_REPORT` §12 claims cozy-chess types are
   "fully internal", verified by `test_project_owned_types`. In fact
   (`crates/chess-core/src/lib.rs`): `pub struct ChessSquare(pub Square)` (:77),
   `pub struct ChessBoard(pub Board)` (:249), public `From<ChessSquare> for Square`
   (:130), `From<ChessColor> for Color` (:29), `From<ChessPiece> for Piece` (:62),
   `From<ChessMove> for Move` (:216), `From<Board> for ChessBoard` (:290), and
   `pub fn perft(board: &Board, …)` (:474) all name cozy-chess types in the public API.
   The test (:653) only checks assignability of returned values, not absence of leaks.
   → Concrete defect; fixing it is Milestone 1 (allowed: architecture decision ADR-0002
   *requires* this boundary; the code deviates from it).
2. **Checkmate winner is hardcoded.** `ChessGameStatus::from(GameStatus::Won)` sets
   `winner: ChessColor::White // Placeholder` (:186-190). Black's mate is reported as a
   White win. Also `GameStatus::Drawn` is mapped unconditionally to
   `DrawReason::InsufficientMaterial` (:191-193), `Stalemate` is never produced, and
   there is no `Check` state — all contradicting report §12's "Extended with draw reasons".
3. **En-passant square is wrong half the time.** `en_passant()` (:267-271, :441-445)
   always uses `Rank::Third`. Correct rank depends on side to move
   (`Rank::Third.relative_to(!side_to_move)` in cozy-chess): after `…d7d5` with White to
   move the facade returns `d3` instead of `d6`.
4. **`castling_rights(color)` mirrors one color into both.** Cozy returns per-color
   rights; the conversion (:151-160) fills all four `white_*`/`black_*` fields from the
   queried color's rights, and checks rook files `== H/A` (wrong for Chess960 files).
5. **Upstream halfmove clock is capped at 100** (cozy-chess `play_unchecked` caps, FEN
   parse rejects >100, `set_halfmove_clock` asserts ≤100). The 75-move rule (150
   halfmoves) is therefore **undetectable from the board alone**; Phase 1 must own an
   uncapped counter (Milestone 3 design, §4). Cozy `status()` also conflates stalemate
   and 50-move into `Drawn` and explicitly does not detect insufficient material —
   the facade must compute status itself, not trust that enum (as overview §4 already says).
6. **Stale architecture text:** `overview.md` §1 still says "No `Cargo.lock`… no build…
   `crates/chess-core` guidelines ONLY, not a workspace member"; its §10 index still
   marks ADR-0007 "Proposed" (the ADR itself is Approved) and lists ADR-0008 twice.
   `review-notes.md` §4 "nothing has been compiled" is a pre-Phase-0 historical record.
   Docs cleanup is in Milestone 1/final docs (§9), no silent history rewrite.
7. Minor: ADR-0007 validation block says "12 tests"; actual (and Phase 0 report) is 15.
   Kiwipete perft d5 was omitted in Phase 0 (acknowledged there); Phase 1 must cover the
   mandated value 193,690,690 (release-mode/ignored gate, §6).
8. `chess-core` declares an optional `serde` feature with **zero** derives in source, and
   a `criterion` dev-dependency with no benches — dead declarations to resolve in M1 (D6).

Verified-good baseline to preserve: fmt ✅ · workspace check ✅ · `cargo test --workspace`
✅ (15 chess-core tests, 0 elsewhere) · wasm32 check for chess-core/api/web ✅ ·
perft startpos d1–5 and Kiwipete d1–4 pass · spike 9/9 (re-run) · cozy-chess 0.3.4/MIT
behind facade per ADR-0002 (Approved) · no consumers of the facade exist yet, so
correctness-driven breaking API fixes in M1 are safe.

---

## 2. Current implementation assessment (`crates/chess-core/src/lib.rs`, 707 lines, single file)

Existing public surface: `ChessColor`, `ChessPiece`, `ChessSquare`, `ChessMove`,
`ChessBoard`, `ChessCastleRights`, `ChessGameStatus`, `DrawReason`, `ChessError`/
`ChessResult`, `GameState` (board + `Vec<Move>`), free fns `parse_uci`/`move_to_uci`,
pub `perft`, doc-only `draw_rules` module. Tests: 15 (12 perft + initial/FEN/legal-moves
+ superficial type test). No other files in the crate.

| Area | Assessment |
|---|---|
| Move generation / legality / FEN / UCI | ✅ Works via cozy-chess; perft-verified for the two mandated positions (Kiwipete d5 outstanding). `make_move` validates then plays unchecked — correct; the double movegen pass is acceptable at game scale. |
| `GameState` history | ❌ Only a move list. **Initial position is not stored** (a FEN-started game cannot be replayed/reconstructed; `from_fen` history root is undocumented). No position history, no repetition counts → threefold/fivefold impossible today. |
| Status | ❌ Broken as in §1 items 2/5: wrong mate winner, stalemate mislabelled, no check detection surface, no dead-position, no claimable-vs-automatic distinction. |
| Repetition identity | ⚠️ `same_position` delegates to cozy (source-verified: placement + side + castling via hash/board equality + effective en-passant only where a *legal* capture exists — matches FIDE `RepetitionKey`). But this is asserted, not tested through the facade, and there is no key/count structure to build claims on. |
| Errors | ⚠️ Single string-payload enum; no variants for game-over/illegal-claim/SAN/PGN (when added). `piece_at` contains an `unwrap()` (:254). |
| Type safety | ⚠️ `ChessMove.promotion: Option<ChessPiece>` admits Pawn/King promotions (even printable as `k`/`p`). `ChessBoard` has no `PartialEq`. Public fields everywhere. |
| Notation | ⚠️ FEN + UCI only. No SAN, no PGN (cozy-chess has neither — grep-verified). |
| Game model | ❌ `GameState` is a rules cursor, not a game: no identity, seats, result persistence, version semantics, claim API. `proptest`-style coverage: none. |

---

## 3. Missing functionality vs Phase 1 scope

M1: leak removal, status/ep/castling/promotion fixes, private conversions, error
taxonomy, board-level query/apply API, special-move test breadth.
M2: `RepetitionKey` (project-owned, not FEN string), `GameHistory` (initial position,
per-ply keys + counts, move list, reconstruction/validation from initial + moves).
M3: uncapped halfmove counter owned by `ChessBoard` (amendment A); position status
(check/mate/stalemate/dead); automatic
draws (fivefold, 75-move, 4 recognized dead cases); claimable threefold/fifty with
current-position and intended-move modes and outcomes A–D *at domain level* (grant ≠
apply move; failed legal intended claim ⇒ move must be played by caller/`apply` path;
illegal/wrong-player ⇒ no mutation; penalty expressed as a typed `penalty_due`
signal only — no clock, no 120s mutation in chess-core).
M4: FEN hardening (incl. halfmove >100 import/export, §4), UCI on the type,
SAN format+parse (no new dependency). **PGN deferred entirely to Phase 5 (D4c)** —
no PGN import/export in Phase 1.
M5: rules-level game aggregate `ChessGame` + identity decision (**D5a: deferred** to
`chess-models` in Phase 3; `chess-core` stays independent of multiplayer identity)
with explicit
non-duplication of protocol versions (`server_seq`/`game_version`/penalty ledger stay
P3/`chess-models` per ADR-0003/0006; `pos_version` ≡ applied-move count is derivable).

---

## 4. Proposed API and type changes (for approval; breaking changes flagged ◆, no consumers exist)

Keep Phase-0 names (`Chess*` prefix) to avoid churn; fix semantics underneath.

**M1 — facade hardening**
- ◆ Make `ChessSquare`/`ChessBoard` storage private and project-owned at the boundary:
  `ChessSquare` becomes its own `u8` index newtype (file/rank/algebraic/parse);
  `ChessBoard { inner: Board }` private. Delete **all** public `From`/`Into` impls naming
  cozy types; replace with crate-private conversion fns in a `convert` module.
- ◆ `ChessMove.promotion: Option<PromotionPiece>` where
  `enum PromotionPiece { Knight, Bishop, Rook, Queen }` — invalid promotions
  unrepresentable. `ChessMove::parse_uci(&str) -> Result<Self>`, `to_uci_string()`
  inherent methods (free fns removed).
- ◆ `ChessBoard::castle_rights() -> ChessCastleRights` (combined, correct per-color;
  kingside = `short.is_some()` regardless of rook file) + `castle_rights_for(color)`.
  **Amendment D (Chess960):** standard chess only. The API exposes only
  kingside/queenside booleans; it must not name rook files, imply Chess960/Shredder-FEN
  support, or accept Chess960 castling letters in FEN (rejected as `InvalidFen`).
  The boolean shape preserves a clean extension path if a variant is ever approved.
- Status split (the key design change):
  - `ChessBoard::position_status() -> PositionStatus` — single-position facts only:
    `Ongoing | Check | Checkmate { winner } | Stalemate | DeadPosition`.
    Computed project-side: legal-move existence + in-check (cozy `checkers()` is pub —
    cross-check with an own attack scan in tests) + mate winner = `!side_to_move`.
    Never from cozy `GameStatus` mapping.
  - `ChessGameStatus` retained as the *game-level* result type but now produced by
    `GameState`/`ChessGame` with history (M3): `Ongoing | Check | Checkmate{winner} |
    Stalemate | Draw{reason}` where `DrawReason` gains precise variants. Claimable
    conditions are **not** terminal status (see M3) — exposed via
    `claimable_draws()` query, not by ending the game.
- `ChessBoard` gains: `legal_moves()`, `is_legal_move()`, `apply(mv) -> Result<ChessBoard>`
  (validated, immutable style — the public-API perft path), `is_in_check(color)` —
  **amendment B: correct for either color, not only the side to move**, implemented
  with a project-owned attack scan (pawn/knight/king offsets + sliding rays) so the
  non-side-to-move king can be queried too; tests cover both colors and a
  non-side-to-move king in check. `side_to_move`, `piece_at` (no `unwrap`),
  `to_fen()`/`from_fen()` (see halfmove bullet below),
  `PartialEq` (structural board equality, distinct from repetition identity).
- `ChessError`: structured variants (`InvalidFen(String)`, `InvalidUci(String)`,
  `InvalidSan(String)` (M4), `IllegalMove(ChessMove)`,
  `GameAlreadyOver`, `HistoryMismatch{…}` M2),
  hand-written `Display`/`Error` (no `thiserror` dep).
- ◆ `pub perft(&Board)` removed from public API → `#[cfg(test)]` internal + public-API
  integration perft via `ChessBoard::apply` (release-mode for d5, §6).
- **Amendment A (halfmove counter & FEN):** `ChessBoard` owns an uncapped
  `halfmove_clock_uncapped: u32` field from M1 — not `GameHistory`-only. FEN import
  parses the halfmove field itself, clamps only the cozy-internal copy to ≤100 for
  movegen, and stores the true value; FEN export writes the true uncapped value, so
  values >100 round-trip despite cozy-chess's cap. `apply` resets on pawn moves and
  captures (incl. en-passant captures) and increments otherwise; history reconstruction
  (M2) replays through `apply`, so counters are preserved by construction.
- **Amendment C (public API boundary):** no cozy-chess type may appear in any public
  field, parameter, return type, constructor, conversion trait, or exported function —
  audited by grep over public signatures and by a strengthened facade-boundary test
  (§6) that asserts concrete project-owned type identities (`type_name` contains no
  `cozy_chess`) and exercises the full public workflow, not mere assignability.

**M2 — history & repetition identity**
- `RepetitionKey` (public, project-owned): `{ placement: [Option<(ChessColor,ChessPiece)>;64]-equivalent
  project bitboards or square array, side_to_move, castling: ChessCastleRights,
  effective_en_passant: Option<ChessSquare> }`, `Eq+Hash`. Effective ep = raw ep square
  **only if a legal en-passant capture exists** (decided from legal move generation:
  pawn move landing on the raw ep square). Halfmove/fullmove/clocks excluded; identity
  ≠ FEN (raw-ep-only and counter-only differences collapse to equal keys).
- `GameHistory`: initial `ChessBoard`, `Vec<ChessMove>`, per-ply `Vec<RepetitionKey>`
  (index = ply, initial at 0), `HashMap<RepetitionKey, usize>` counts built incrementally,
  `position_at(ply)` (snapshot boards stored — games are ≤ a few hundred plies, `Board`
  clone is tiny), `repetitions_of_current()`, `count_of(key)`,
  `GameHistory::reconstruct(initial, moves) -> Result<GameHistory>` (replays, rejects on
  first illegal move with ply context), `validate()` equivalence check.
  Counts span full history with the full key (castling-loss positions cannot match
  post-loss ones because the key carries castling — correctness over pruning).
  Cross-check in tests: key equality ⇔ cozy `same_position` over seeded playouts;
  any divergence reopens ADR-0002 per its condition (gate at end of M2).

**M3 — termination & draw claims (domain level only)**
- Own uncapped counters **in `ChessBoard`** (amendment A, implemented in M1; history
  snapshots are `ChessBoard`s so per-ply counters ride along): `halfmove_clock_uncapped: u32`
  seeded from FEN,
  incremented/reset exactly as FIDE (reset on pawn move/capture). Board's capped value
  is used only for cozy-internal movegen; FEN output uses the facade counter
  (project-side formatting), so >100 round-trips.
- `DeadPosition` recognized cases **exactly** (roadmap P1): K–K, K+B–K, K+N–K,
  K+B–K+B same bishop color. Explicitly not detected (game continues; backlog):
  K+N+N–K (mate possible), opposite-color K+B–K+B, multi-minor same-color bishops,
  K+B–K+N etc. No claim of complete FIDE 5.2.2 detection anywhere in docs/API.
- Precedence after every applied move (explicit test): ① checkmate/stalemate →
  ② automatic draws (fivefold, 75-move, dead) → ③ claimable flags set (threefold,
  fifty-move) — flags never end the game. Mate beats 75-move on the same move.
- Claim API (pure evaluation + explicit apply; server/clock concerns excluded):
  ```rust
  pub enum DrawClaimRule { ThreefoldRepetition, FiftyMove }
  pub enum DrawClaimEvaluation {
      Granted { rule, intended_move: Option<ChessMove> },          // A: move NOT played
      FailedCurrentPosition { rule, penalty_due: PenaltyDue },     // C: no move; penalty signal only
      FailedIntendedMoveLegal { rule, intended_move, penalty_due },// D: caller must play it (see below)
      Inadmissible { reason: NotToMove | IllegalIntendedMove | GameAlreadyOver }, // B: no mutation
  }
  pub fn evaluate_draw_claim(&self, claimer: ChessColor, rule: DrawClaimRule,
                             intended: Option<ChessMove>) -> DrawClaimEvaluation // &self, simulates on clone
  ```
  `evaluate_*` never mutates. A separate `apply_draw_claim(...) -> Result<DrawClaimEvaluation>`
  on the mutable game encodes the domain transitions: Granted ⇒ terminal Draw, board/history
  untouched; FailedCurrent ⇒ unchanged + `penalty_due` returned (beneficiary color only —
  the 120s ledger is P3 per multiplayer §5.7, not chess-core); FailedIntendedLegal ⇒ applies
  exactly that one move through the normal validated path (resulting mate/stalemate/auto-draw
  then wins via precedence) and returns the evaluation with post-move status.
  Edge semantics to lock by test: claim is judged on the *target* position (current, or
  after intended move on a copy); a granted intended-move claim draws even if that move
  would have mated (move is never played — FIDE §9.5.2); mate precedence applies to
  *applied* moves (75-move case), not to claim simulation.

**M4 — notation** (`src/notation/{fen,uci,san,pgn}.rs`, separate from movegen)
- FEN: `ChessBoard::from_fen/to_fen` hardened + round-trip suite (incl. ep/castling/
  counter variations; invalid FENs rejected, never panic).
- UCI: inherent parse/format + round-trip over all legal moves in seeded playouts.
- SAN format: castling, disambiguation (file→rank→both vs other legal same-piece moves),
  captures, promotion, `+`/`#` suffix computed from the resulting position. SAN parse:
  match against generated SAN of legal moves   (suffix-insensitive, documented); ambiguous/
  unknown ⇒ `InvalidSan`. No new dependency — generation-based matching is bounded and
  reuses the conformance-tested movegen. PGN deferred to Phase 5 (D4c).
- PGN: **deferred entirely to Phase 5 (D4c, owner-approved).** Phase 1 implements
  FEN, UCI, and SAN only; no PGN types, parser, or exporter are added.

**M5 — domain game model** (`src/game.rs`, rules aggregate only)
- `ChessGame { history: GameHistory, /* current position derived from history */ status/result,
  claimable flags }` evolving today's `GameState` (kept name during transition? ◆ recommend
  rename `GameState` → `ChessGame` with `GameState` alias removed — no consumers).
  Methods: `new()`, `from_fen()`, `apply_move(mv)`, `legal_moves()`, `status()`,
  `claimable_draws()`, `evaluate/apply_draw_claim`, `moves()`, `position_at(ply)`,
  `halfmove_clock()`, `result() -> Option<GameResult>`.
- Identity/seats: **D5a approved — defer `GameId`, `PlayerId`, seats, and auth
  identity to `chess-models` in Phase 3** per ADR-0003; `chess-core` exposes a
  generic-free aggregate that P3 wraps: `ChessGame::new(initial)` + move-count
  (`pos_version` equivalent, derivable — not stored), terminal result, and claim
  evaluations. No identity types are added in Phase 1. Timestamps: excluded
  (no wall clock in core; persistence metadata belongs to P3). Protocol `server_seq`/
  `game_version`/penalty ledger: excluded by design (multiplayer §5.2 is server protocol).

---

## 5. File-by-file change plan

| File | Change |
|---|---|
| `crates/chess-core/Cargo.toml` | **D6 approved:** remove dead `criterion` dev-dep and unused `serde` feature in M1. No Serde derives without a concrete requirement. No new runtime deps; no `proptest` (D8). |
| `crates/chess-core/src/lib.rs` | Slim: crate docs (incl. dead-position scope + halfmove-cap note), module decls, re-exports. Type tests move to `tests/facade_boundary.rs`. |
| `src/color.rs`, `src/piece.rs`, `src/square.rs`, `src/chess_move.rs` *(new)* | Project-owned types with private storage; `PromotionPiece`; UCI inherent methods. |
| `src/board.rs` *(new)* | `ChessBoard` (private inner), FEN, legal moves, apply, check/position-status, castle rights fixed, ep rank fixed. |
| `src/status.rs` *(new)* | `PositionStatus`, `ChessGameStatus`, `DrawReason`, `GameResult`, dead-position material scan. |
| `src/error.rs` *(new)* | Structured `ChessError`. |
| `src/convert.rs` *(new, private)* | cozy ↔ project conversions (crate-private fns only). |
| `src/history.rs` *(new)* | `RepetitionKey`, `GameHistory`, reconstruction/validation. Uncapped halfmove lives in `ChessBoard` snapshots (amendment A), not here. |
| `src/draw.rs` *(new)* | Claim types + evaluation/apply logic, precedence evaluation. |
| `src/game.rs` *(new)* | `ChessGame` aggregate (M5); `GameState` removed/renamed per D5. |
| `src/notation/{mod,fen,uci,san}.rs` *(new)* | Notation separated from movegen (M4). No PGN module (D4c — Phase 5). |
| `src/perft.rs` *(new, cfg(test))* | Internal perft over private board for fast conformance. |
| `crates/chess-core/tests/{perft,special_moves,status_and_draws,history_repetition,notation,game_model,facade_boundary}.rs` *(new)* | Public-API integration suites (§6). Test-support seeded playout generator in `tests/support/mod.rs` (D8: deterministic seeded RNG, no `proptest`). |
| `crates/chess-core/AGENTS.md` | Update API/status/type sections to implemented reality (dead-position scope = 4 cases only, explicitly **not** complete FIDE dead-position detection; claim outcomes, PromotionPiece). |
| `docs/architecture/implementation-roadmap.md` (P1), `overview.md` §1/§10, `review-notes.md` (new round entry) | Mark P1 acceptance status per milestone; fix stale lockfile/member/ADR-status text (§1.6). No ADR changes except if D5/D4 force one (new ADR only for a genuine decision — candidates in §8). |
| `PHASE_1_REPORT.md` *(new, at end)* | Per-milestone evidence + final validation results (§9). |
| Spike `crates/shared-state-spike/` | **D7 approved: remove at M1 close-out** (workspace member line + lock refresh in same change). Evidence preserved in `PHASE_0_REPORT.md` and Git history. |

No changes to `packages/*`, no `chess-models`/`game-server` creation, no Dioxus/axum
version changes, ADR-0002/0003/0005/0006/0007 intact.

---

## 6. Test strategy (per milestone; exact mandated values, never edited silently)

Perft (must): startpos d1–5 = 20/400/8,902/197,281/4,865,609; Kiwipete
`r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1` d1–5 =
48/2,039/97,862/4,085,603/**193,690,690**. d5 Kiwipete runs as an `#[ignore]`d
release-mode test (`cargo test --release -- --ignored`), executed and reported at
M1 and at phase end; PR-debug suite stays ≤ d4/d5-startpos for time.

- **M1:** existing 15 (migrated) + castling (both sides, rights lost by king/rook/
  rook-capture, through-check illegal; per-color independence regression for the
  mirroring bug; Chess960 FEN castling letters rejected),
  en passant (incl. pinned/discovered-check illegal; both-color ep square),
  promotion all 4 + capture-promotions + invalid promotion rejected,
  check detection for **both colors** incl. non-side-to-move king (amendment B),
  check/checkmate
  (Black mate winner regression)/stalemate, pins & discovered attacks, illegal-move
  rejection leaves state unchanged, FEN invalid-input battery (no panics),
  halfmove >100 FEN import/export round-trip and counter preservation across
  pawn/capture/quiet moves (amendment A), facade-boundary test strengthened per
  amendment C (`type_name` audit + full public workflow using only `chess_core`
  imports; grep gate for `cozy_chess` outside private modules).
- **M2:** roadmap repetition-identity suite verbatim — castling-availability difference
  (rook shuttle out-and-back ⇒ not repetition), rights-held-but-unplayable ⇒ equal;
  en-passant: no capturing pawn ⇒ ignored, legal capture ⇒ distinguishes, pseudo-legal-
  but-illegal (pinned pawn) ⇒ ignored; side-to-move distinguishes; halfmove/fullmove-only
  ⇒ equal. Plus: initial-position counting, threefold/fivefold counts over shuttle
  sequences, `reconstruct` valid + corrupted-sequence rejection, `position_at` replay-eq.
- **M3:** threefold claim (current + intended; granted ⇒ board/history unchanged, intended
  move not in history), fivefold auto-draw at 5th occurrence; fifty-move claim at
  halfmove 100 (current + intended crossing), seventy-five auto at 150 **with mate-on-150
  ⇒ mate wins** test, stalemate/dead precedence, dead-position battery (4 cases positive;
  K+N+N–K and opposite-color bishops negative), failed current claim (no mutation,
  `penalty_due` signaled), failed intended legal claim (exactly one move applied, penalty
  signaled, terminal-by-mate sub-case), inadmissible (illegal intended, wrong player,
  game over ⇒ no mutation). Long-sequence tests use quiet knight/rook shuttles from
  near-threshold FENs (facade counter) to stay fast and deterministic.
- **M4:** FEN round-trips (startpos, Kiwipete, ep/castling/counter variants, halfmove>100
  import), UCI round-trip for every legal move over seeded playouts, SAN format battery
  (disambiguation file/rank/both, castling, promotion, `+`/`#`), SAN parse round-trip.
  No PGN (D4c).
- **M5:** aggregate invariants — move count == applied moves, terminal states reject
  further moves/claims, claim outcomes integrate with history, reconstruction from
  initial+FEN+moves equals live game (positions, keys, counters, status).
- **Property-style coverage (D8 approved):** seeded xorshift playout generator (no new
  deps, no `proptest`):
  random legal games asserting per-move invariants (FEN round-trip, key ⇔ cozy
  `same_position` in internal tests, SAN/UCI round-trip, repetition counts vs brute-force
  recount, counters vs independent recount).

Gates per milestone: `cargo fmt --all -- --check`, `cargo check --workspace`,
`cargo test --workspace` (plus release perft at M1/final),
`cargo clippy --workspace --all-targets --all-features` (report chess-core vs
spike/template warnings separately), `cargo check -p chess-core --target
wasm32-unknown-unknown`. Report actual results only.

---

## 7. Risks and unresolved decisions

Risks: cozy-chess dormancy (ADR-0002 reopen condition — M2 cross-check is the tripwire);
cozy halfmove cap (mitigated §4); cozy `same_position` subtle mismatch (mitigated by
own key + equivalence tests); SAN disambiguation/`#` edge bugs (generated-SAN matching);
75-move/mate test-position construction (needs a verified mate-in-1 at halfmove 149 —
budgeted in M3); perft d5 time (release/ignored gate).

Decisions **resolved by owner 2026-12-12**:
- **D4 PGN scope: (c)** — defer all PGN import/export to Phase 5. Phase 1: FEN, UCI, SAN.
- **D5 Game identity: (a)** — defer GameId/PlayerId/seats/auth identity to
  `chess-models` in Phase 3. `chess-core` independent of multiplayer identity.
- **D6 Dead declarations: remove** the unused optional `serde` feature and the
  `criterion` dev-dependency in M1. No Serde derives without a concrete requirement.
- **D7 Spike: remove** `shared-state-spike` at M1 close-out. Evidence preserved in
  `PHASE_0_REPORT.md` and Git history.
- **D8 Property testing: deterministic seeded-RNG** property-style tests. No `proptest`.
- **D9 Claim-apply ownership: (approved)** pure draw-claim evaluation plus mutating
  `apply_draw_claim` in chess-core (§4 M3). Chess-core owns chess-domain transitions;
  clock penalties and their actual application remain outside chess-core.
- Dead-position scope (4 recognized cases) **approved as a documented limitation**:
  it is explicitly not complete detection of all FIDE dead positions, and this must
  be clearly documented wherever the API/docs describe it.
- Amendments A–D (§4) are incorporated requirements for M1: board-owned uncapped
  halfmove with FEN >100 support; `is_in_check` for either color; zero cozy types in
  the public API with a strengthened boundary test; standard chess only, no
  Chess960 behavior or implication.

## 8. Milestone sequence and effort (focused engineering days, excl. review waits)

| Milestone | Content | Estimate | Gate |
|---|---|---|---|
| M1 | Facade hardening: leak removal, status/ep/castle/promotion fixes, errors, board API, special-move tests, perft incl. Kiwipete d5 (release) | 1.5–2.5 d | Report + approval |
| M2 | `RepetitionKey` + `GameHistory` + reconstruction + identity suite + cozy equivalence tripwire | 1.5–2 d | Report + approval |
| M3 | Termination/draws: precedence, dead positions, fivefold/75 (uncapped counter, mate precedence), claim evaluation/apply A–D domain outcomes | 2–3 d | Report + approval |
| M4 | Notation: FEN/UCI hardening + SAN fmt/parse. PGN deferred to Phase 5 (D4c) | 1.5–2 d | Report + approval |
| M5 | `ChessGame` domain aggregate (identity deferred per D5a) + docs (`chess-core/AGENTS.md`, roadmap, overview fixes) + `PHASE_1_REPORT.md` + final full validation (§6 gates) | 1–1.5 d | Report + approval |
| **Total** | | **≈ 8–11 d** (no PGN in Phase 1) | |

Phase 2 (local play/UI) and all multiplayer/persistence/auth/AI work remain out of scope
and unstarted until explicit owner approval after Phase 1.

## 9. Approval record

Owner approved this plan on 2026-12-12 with decisions D4(c), D5(a), D6 (remove),
D7 (remove spike at M1 close-out), D8 (seeded RNG), D9 (pure evaluate + mutating
apply in chess-core), the approved 4-case dead-position limitation, and amendments
A–D (§4). **Authorized: Milestone 1 only.** After M1, produce a detailed milestone
report (changed files, implementation decisions, actual test commands and results,
remaining limitations) and stop for owner review before M2. No backend, frontend,
multiplayer, persistence, AI, or platform features are authorized by this approval.
