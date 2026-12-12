# Phase 1 Milestone 2 Report — RepetitionKey and GameHistory

**Project:** Online Chess · **Date:** 2026-12-12 · **Milestone:** M2 (of M1–M5)
**Base:** commit `4c06a41` (accepted M1). Plan: `PHASE_1_PLAN.md` §4 (M2), §6.
**Status:** M2 complete pending owner approval. **M3 has not been started.**
Only `crates/chess-core` changed; no backend, frontend, persistence,
multiplayer, or platform code was touched, and no dependencies were added.

## 1. Changed files

| File | Change |
|---|---|
| `crates/chess-core/src/history.rs` *(new)* | `RepetitionKey`, `GameHistory`, effective-en-passant computation, 9 unit tests (validation tampering, crafted differential, seeded differential vs the engine) |
| `crates/chess-core/tests/history_repetition.rs` *(new)* | 19 public-API integration tests (identity rules, cycles, reconstruction, FEN boundary, illegal-move atomicity, seeded playout invariants) |
| `crates/chess-core/src/board.rs` | `ChessBoard::repetition_key()`; `same_position` reimplemented project-side via `RepetitionKey` (no longer delegates to the engine); `ChessCastleRights` gains `Hash`; test-only engine oracle helper (`#[cfg(test)] pub(crate)`) |
| `crates/chess-core/src/error.rs` | New variants `IllegalMoveAtPly { ply, mv }` and `HistoryMismatch { ply, reason }` |
| `crates/chess-core/src/lib.rs` | `mod history`; re-export `GameHistory`, `RepetitionKey`; draw-rules capability matrix updated |
| `crates/chess-core/tests/facade_boundary.rs` | Boundary audit extended to both new types and all their method returns |

## 2. Public API documentation

New public surface (all project-owned; amendment C preserved — see §5 audit):

- `RepetitionKey` — `from_board(&ChessBoard)`, `piece_at(ChessSquare)`,
  `placement() -> &[Option<(ChessColor, ChessPiece)>; 64]`,
  `side_to_move()`, `castling_rights()`, `effective_en_passant()`.
  Derives `Debug, Clone, Copy, PartialEq, Eq, Hash`. Fields are private;
  keys are created only from a board, so a key always matches its source
  position.
- `ChessBoard::repetition_key() -> RepetitionKey`; `ChessBoard::same_position`
  is now defined as repetition-key equality.
- `GameHistory` — `new(initial)`, `from_fen(fen)`, `reconstruct(initial, moves)`,
  `reconstruct_from_fen(fen, moves)`, `apply_move(mv)`, `validate()`,
  `initial_position()`, `current_position()`, `positions()`, `position_at(ply)`,
  `moves()`, `ply()`, `position_count()`, `repetition_keys()`, `key_at(ply)`,
  `current_key()`, `count_of(&key)`, `repetitions_of_current()`;
  `Default` = standard start position. Derives `Debug, Clone, PartialEq`.
- `ChessError::IllegalMoveAtPly { ply, mv }`,
  `ChessError::HistoryMismatch { ply, reason }`.

**FEN history boundary (documented on the type and constructors):** a
history initialized from a FEN starts a *new known history at that supplied
position* — the FEN position is ply 0 with occurrence count 1, and
repetitions before the supplied FEN are never invented or inferred. A
dedicated test (`fen_history_starts_a_new_known_history_at_the_supplied_position`)
supplies a start-position FEN with halfmove 4 (as if a shuttle had already
occurred) and verifies the return after one cycle is the **second** known
occurrence, not the third.

## 3. Repetition identity design

A `RepetitionKey` contains exactly: piece placement (64 squares,
`rank * 8 + file`), side to move, castling rights for both colors
(project-owned booleans), and the **effective** en-passant square.
Halfmove/fullmove counters are excluded, and identity is not a FEN string.

Effective en-passant is decided from legal move generation in public move
space: the raw target counts only if a legal move by a side-to-move pawn
lands diagonally on it. Consequences, each covered by tests:

- raw target with no adjacent pawn → ignored (keys equal to the `-` form);
- legal en-passant captures → distinguish identity (both colors tested,
  including a position reached by legal play);
- pinned en-passant captures → ignored: horizontal pin (both pawns leave
  the rank, exposing the king to a rook) and vertical/file pin both tested;
- castling rights are part of the identity even when castling is currently
  unplayable (rights held but O-O through check is still carried → equal to
  the same rights with different counters, unequal to no-rights);
- counter-only differences (including halfmove 150 vs 0) → equal keys and
  equal hashes, while boards remain structurally unequal.

`same_position` equivalence with the engine was source-verified first: the
engine compares placement, side to move, and castling-rights structures,
excludes counters, and treats en-passant as effective only where a legal
capture exists (pawn attacks on the target checked with `is_legal`). The
project key now implements that identity directly; the engine comparison is
retained only as a `#[cfg(test)]` differential oracle. In standard chess
(Chess960 rejected at the facade, amendment D) the engine's rook-file
castling encoding is fixed to a/h files, so boolean rights are equivalent
to its castling-structure equality on every board reachable through this
crate. **No divergence was found** (see §6); had one appeared, ADR-0002
would have needed reopening per the plan gate.

## 4. Reconstruction and validation behavior

- `GameHistory::new(initial)` records `initial` at ply 0, count 1.
- `apply_move` validates against the current snapshot *before* mutating;
  an illegal move returns `ChessError::IllegalMove` and leaves moves,
  snapshots, keys, and counts byte-for-byte unchanged (tested against
  pre-call clones). A successful move appends exactly one snapshot/key and
  increments that key's count.
- `reconstruct` / `reconstruct_from_fen` replay through the same validated
  path, so snapshot counters (including uncapped halfmove across 149→150→151
  and pawn resets) are preserved by construction. The first illegal move
  rejects the whole reconstruction with `IllegalMoveAtPly { ply, mv }`,
  where `ply` is the number of moves already successfully applied (illegal
  first move → ply 0; illegal third move → ply 2; move after mate → ply 4).
  No partial history is returned. Tested from the standard start, from FEN
  (including Kiwipete castling), and for invalid FEN (`InvalidFen`).
- `validate()` checks, in order: non-empty history; consistent lengths
  (`positions == keys == moves + 1`); every stored key equals the identity
  recomputed from its snapshot; replaying each stored move from the previous
  snapshot reproduces the next snapshot *exactly* (`ChessBoard` structural
  equality, so counter tampering is caught); stored counts equal a recount.
  First failure yields `HistoryMismatch { ply, reason }` with `ply` = index
  of the offending position. Because fields are private, corruption is
  unreachable through the public API; detection of each inconsistency class
  is proven by internal unit tests that tamper with copies of a valid
  history (key, snapshot-via-replay, snapshot counter, move sequence,
  counts, truncated key sequence).

## 5. Test commands and actual results (2026-12-12, after final changes)

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | ✅ clean |
| `cargo check --workspace` | ✅ (8 pre-existing unused-workspace-dependency manifest warnings) |
| `cargo test --workspace` | ✅ chess-core unit **40 passed / 1 ignored** (31 pre-existing + 9 new `history::tests`); `facade_boundary` 3 passed; `history_repetition` 19 passed; `m1_verification` 6 passed — **68 passed, 1 ignored** total for chess-core; all other suites 0 tests, ok |
| `cargo test -p chess-core --release --lib -- --ignored` | ✅ 1 passed (Kiwipete perft d5 = 193,690,690), 1.31s |
| `cargo clippy -p chess-core --all-targets --all-features` | ✅ 0 chess-core warnings (8 manifest warnings only) |
| `cargo clippy --workspace --all-targets --all-features` | ✅ no errors; only pre-existing `ui` template `redundant_closure` + manifest warnings |
| `cargo check -p chess-core/-p api/-p web --target wasm32-unknown-unknown` | ✅ all three |
| `cargo doc -p chess-core --no-deps` | ✅ generated (new intra-doc links resolve) |

Facade audit: `grep -rn cozy crates/chess-core/src/` still yields exactly
the same 4 private hits as M1 (`board.rs` storage/FEN-error, `convert.rs`);
`history.rs` contains no engine reference at all. `facade_boundary.rs` now
also type-asserts `RepetitionKey`/`GameHistory`, every new constructor and
method return, and their `Debug` output (the project-owned
`ChessCastleRights` legitimately appears inside a key's `Debug`, so that
audit checks `cozy`/`BitBoard`/`Zobrist`/`inner:` needles for the new types).

## 6. Seeded differential-test results

Deterministic xorshift64* playouts (no new dependency, D8), run as
`cargo test -p chess-core --lib history:: -- --nocapture`:

- **17 playouts, 2,005 positions, 141,727 pairwise comparisons, 78 equal
  pairs, 83 positions with a raw en-passant target, 10 positions with a
  legal en-passant capture.** For every pair, project-key equality ==
  engine `same_position` (zero divergences), and stored counts ==
  brute-force recounts after every position.
- Sources: uniform random legal playouts from the standard start (seeds
  1, 2, 3, 42, 12345, 987654321, ≤160 plies), from Kiwipete (seeds 101–404,
  ≤160 plies), from a reached legal-en-passant position (seeds 7, 77, 777,
  ≤120 plies), plus shuttle-biased playouts (seeded knight cycles then
  random moves) guaranteeing genuine repetitions in the equal branch.
- A crafted-pair differential table (counters, side to move, castling
  loss, rights-held-unplayable, legal en-passant both colors, both pinned
  orientations) also asserts key == engine on every pair.
- Public-API seeded playouts (`history_repetition.rs`, 7 games from start,
  Kiwipete, and the en-passant position) assert per-move length/count/key
  consistency against brute force, periodic `validate()`, and FEN
  round-trips of every snapshot.

## 7. Known limitations

- **FEN boundary (by design, documented):** counts only include positions
  since the supplied initial/FEN position; pre-FEN repetitions are unknown.
- **By-design M2 scope:** no draw claims/automatic draws (M3), no SAN/PGN
  (M4/Phase 5), no `ChessGame` aggregate (M5). The rules-only `GameState`
  cursor from M1 is unchanged and does not yet delegate to `GameHistory`;
  that integration is M5 work. No consumer exists yet, so this is safe.
- Counts span the full history with the full key (castling-loss positions
  can never match post-loss ones because rights are in the key) —
  correctness over pruning, per plan. Games are a few hundred
  plies; snapshot storage and `validate()` replay are O(plies × movegen),
  negligible at game scale.
- Seeded random play produced 10 positions with a legal en-passant
  capture; en-passant identity is additionally pinned by the crafted
  both-colors and both-pin-orientation cases above.
- Pre-existing workspace warnings untouched: 8 unused-workspace-dependency
  manifest warnings and the `packages/ui` template `redundant_closure`.

## 8. Architecture / plan deviations

1. **`same_position` ownership:** the plan (§4 M2) required an own key plus
   an equivalence tripwire; M2 additionally reimplements
   `ChessBoard::same_position` in terms of the project key instead of
   delegating to the engine, keeping the engine only as a test oracle.
   Semantics unchanged (proven in §6); this strengthens amendment C.
2. **Error `ply` conventions defined here** (the plan did not fix them):
   `IllegalMoveAtPly.ply` = moves already applied when the illegal move was
   attempted; `HistoryMismatch.ply` = index of the first inconsistent
   position. Both are documented on the variants and locked by tests.
3. **`RepetitionKey` fields are private** with accessor methods, rather
   than the public-field sketch in the plan; keys can then only be created
   from a board (`from_board`), so an inconsistent key is unconstructible.
4. **Convenience constructors added:** `GameHistory::from_fen` /
   `reconstruct_from_fen` (the plan's minimum was `new(initial)` +
   `reconstruct`); both document the FEN boundary.
5. **`ChessCastleRights` gained a `Hash` derive** (additive; required for
   `RepetitionKey: Hash`).
6. No other deviations: D4(c) (no PGN), D5(a) (no identity in core), D6/D7
   (unchanged from M1), D8 (seeded RNG, no `proptest`), D9 (no claim API
   yet — M3), amendments A–D preserved, including board-owned uncapped
   halfmove in every snapshot.

## 9. Handoff state

- Working tree committed and pushed for owner review of M2.
- **M3 not started.** Next step after approval: M3 (termination/draws:
  dead positions, fivefold/75-move, claim evaluation/apply) per
  `PHASE_1_PLAN.md` §4–§6.
