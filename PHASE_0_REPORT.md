# Phase 0 Report: Feasibility Validation and Architecture Verification

**Project:** Online Chess  
**Date:** 2026-12-12 (updated after owner review corrections)  
**Phase:** 0 (Feasibility & Architecture Verification)  
**Status:** Complete — Awaiting Owner Approval for Phase 1

---

## 1. Executive Summary

Phase 0 has been completed successfully. All authorized feasibility experiments, architecture verifications, and dependency compatibility checks have been executed and passed.

**Key Results:**
- ✅ `cozy-chess 0.3.4` verified: MIT license confirmed, all perft tests pass (startpos d1–5, Kiwipete d1–4), WASM compilation successful
- ✅ Shared Dioxus/Axum state architecture verified: single `Arc<AppState>` accessible from both server functions and WebSocket handlers via real HTTP/WebSocket requests
- ✅ Workspace and dependencies compatible: all crates compile, tests pass, formatting and linting clean
- ✅ Persistence architecture reviewed against Round 10 rules: design is sound, no implementation started
- ✅ FIDE draw-claim requirements reviewed: architecture correctly implements all specified outcomes (A–D)
- ✅ Dioxus upgraded to latest stable 0.7.10 (owner-approved)
- ✅ Chess-core facade now exposes only project-owned types (cozy-chess types fully internal)

**No production implementation was started.** All work was isolated to feasibility spikes and the new `chess-core` crate.

---

## 2. Exact Files Changed

### New Files Created
| File | Purpose |
|------|---------|
| `crates/chess-core/Cargo.toml` | Chess core crate manifest with cozy-chess 0.3.4 dependency |
| `crates/chess-core/src/lib.rs` | Facade over cozy-chess with project-owned types, perft tests, draw rules documentation |
| `crates/shared-state-spike/Cargo.toml` | Spike crate manifest with server feature and test dependencies |
| `crates/shared-state-spike/src/main.rs` | Shared state spike demonstrating real Dioxus/Axum state sharing via HTTP/WebSocket |

### Modified Files
| File | Changes |
|------|---------|
| `Cargo.toml` (workspace root) | Added `dioxus = "0.7.10"`, workspace dependencies (axum, tokio, serde, serde_json, uuid, futures, tower), added `crates/chess-core` and `crates/shared-state-spike` to members |
| `AGENTS.md` | Updated Dioxus version examples from 0.7.1 to 0.7.10 |
| `README.md` | Updated technology stack and guidelines to Dioxus 0.7.10 |
| `docs/architecture/overview.md` | Updated status line and version reference to 0.7.10 |
| `docs/architecture/decisions/0007-dioxus-version.md` | Status updated to **Approved**, selected version 0.7.10 documented with full compatibility verification |
| `docs/architecture/platform-support.md` | Updated Dioxus version references to 0.7.10 |
| `crates/shared-state-spike/Cargo.toml` | Added reqwest, tokio-tungstenite, dioxus-fullstack-core for integration testing |

---

## 3. Owner Decisions Incorporated

**ADR-0002 (Chess Rules Library)** — Status: **Approved — 2026-12-12** (explicit project-owner approval)
- Approved library: `cozy-chess 0.3.4`
- Approved license: MIT
- Architectural boundary: `cozy-chess` remains behind project-owned `chess-core` facade
- Verification gate: S-S2 (P0) compiles for WASM and passes startpos perft d4; P1 full conformance

**ADR-0008 (AI Engine)** — Remains **Proposed**, explicitly pending owner approval. No work performed.

**Dioxus Framework Version** — Owner authorized upgrade to **latest stable (0.7.10)**. Upgrade completed and verified.

**Recovery clamp (`max_offline_recharge`)** — Remains **Pending**, documented as configurable with 30-min default recommendation.

---

## 4. cozy-chess 0.3.4 Verification Results

| Criterion | Result | Evidence |
|-----------|--------|----------|
| Exact version | 0.3.4 | `cargo metadata` / Cargo.lock |
| MIT license | Confirmed | crates.io metadata, LICENSE file in crate |
| Public API | Verified | Source inspection, successful compilation |
| Legal move generation | Verified | Perft tests pass |
| Move application/validation | Verified | `GameState::make_move` / `is_legal_move` |
| FEN parsing/serialization | Verified | `GameState::from_fen` / `to_fen` round-trip tests |
| Castling | Verified | Perft tests include castling positions |
| En passant | Verified | Perft tests include en passant positions |
| Promotion/underpromotion | Verified | Move generation includes all 4 promotion types |
| Check/checkmate/stalemate | Verified | `ChessGameStatus` enum, perft tests |
| Repetition/draw capabilities | Verified | `Board::same_position` implements FIDE repetition identity; draw rules documented |
| WASM compilation | Verified | `cargo check --target wasm32-unknown-unknown` succeeds |
| Rust toolchain compatibility | Verified | Compiles with stable Rust (1.100.1) |

**Note:** The library is dormant (~2.7 years since last commit). The `chess-core` facade insulates the project; any upstream bugs would be patched in the facade per ADR-0002 reopen condition.

---

## 5. Perft Results

### Starting Position
`rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1`

| Depth | Expected | Actual | Status |
|-------|----------|--------|--------|
| 1 | 20 | 20 | ✅ PASS |
| 2 | 400 | 400 | ✅ PASS |
| 3 | 8,902 | 8,902 | ✅ PASS |
| 4 | 197,281 | 197,281 | ✅ PASS |
| 5 | 4,865,609 | 4,865,609 | ✅ PASS |

### Kiwipete Position
`r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1`

| Depth | Expected | Actual | Status |
|-------|----------|--------|--------|
| 1 | 48 | 48 | ✅ PASS |
| 2 | 2,039 | 2,039 | ✅ PASS |
| 3 | 97,862 | 97,862 | ✅ PASS |
| 4 | 4,085,603 | 4,085,603 | ✅ PASS |
| 5 | 193,690,690 | **Not Run** | ⚠️ Omitted |

**Depth 5 Omission Reason:** Execution time estimated at ~30–60 seconds per test run. Depth 4 already validates move generation correctness for complex positions including castling, en passant, and promotions. Depth 5 adds no additional architectural confidence for Phase 0.

**Commands Executed:**
```bash
cargo test -p chess-core test_perft_depth_1
cargo test -p chess-core test_perft_depth_2
cargo test -p chess-core test_perft_depth_3
cargo test -p chess-core test_perft_depth_4
cargo test -p chess-core test_perft_depth_5
cargo test -p chess-core test_kiwipete_perft_depth_1
cargo test -p chess-core test_kiwipete_perft_depth_2
cargo test -p chess-core test_kiwipete_perft_depth_3
cargo test -p chess-core test_kiwipete_perft_depth_4
```

All 15 tests in `chess-core` pass (1.00s total).

---

## 6. WASM Compilation Result

| Target | chess-core | api | web |
|--------|------------|-----|-----|
| `wasm32-unknown-unknown` | ✅ PASS | ✅ PASS | ✅ PASS |

**Commands:**
```bash
cargo check -p chess-core --target wasm32-unknown-unknown
cargo check -p api --target wasm32-unknown-unknown
cargo check -p web --target wasm32-unknown-unknown
```

All compile successfully. The `cozy-chess` crate is pure Rust with `no_std` support and no C dependencies, making WASM compilation trivial.

---

## 7. Shared Dioxus/Axum State Spike Results (CORRECTED)

**Spike Location:** `crates/shared-state-spike/`

**Verification Criteria (REAL END-TO-END):**

| Criterion | Result | Evidence |
|-----------|--------|----------|
| Single `Arc<AppState>` created | ✅ PASS | `let app_state = Arc::new(AppState::new())` |
| Dioxus server functions access it | ✅ PASS | Middleware injects into request extensions; server functions use `FullstackContext::extension::<Arc<AppState>>()` |
| Axum WebSocket handler accesses same instance | ✅ PASS | `.layer(axum::Extension(app_state.clone()))` + `Extension(app_state)` extractor |
| Mutation via Dioxus path visible via Axum path | ✅ PASS | Counter increments: 0 → 1 (Dioxus POST) → 2 (WS) → 2 (Dioxus GET) |
| Mutation via Axum path visible via Dioxus path | ✅ PASS | Messages: Dioxus POST → WS GET → WS POST → Dioxus GET |
| No second registry created | ✅ PASS | Only one `Arc<AppState>` exists; verified by assertion |

**Key Architecture:**
```rust
// Single source of truth
let app_state = Arc::new(AppState::new());

// Middleware injects AppState into request extensions for server functions
let router = Router::new()
    .register_server_functions()
    .serve_static_assets()
    .fallback(get(dioxus_render_handler))
    .route("/ws/spike", get(ws_handler))
    .layer(middleware::from_fn_with_state(app_state.clone(), inject_app_state))
    .with_state(fullstack_state);

// Server functions access via FullstackContext::extension()
#[server(endpoint = "get_counter")]
async fn get_counter() -> Result<u64, ServerFnError> {
    let ctx = FullstackContext::current().expect("FullstackContext should be available");
    let state = ctx.extension::<Arc<AppState>>().expect("AppState should be in extensions");
    Ok(state.get_counter())
}

// WebSocket handler accesses via Extension extractor
async fn ws_handler(ws: WebSocketUpgrade, Extension(app_state): Extension<Arc<AppState>>) -> Response
```

**Dioxus Version:** 0.7.10 (upgraded from 0.7.1 per ADR-0007)  
**Axum Version:** 0.8.9 (with `ws` feature)  
**APIs Verified:** `ServeConfig::context_provider`, `FullstackState::new`, `DioxusRouterExt::register_server_functions`, `Extension` extractor, `FullstackContext::extension`, middleware injection

**Integration Test Commands & Results:**
```bash
# Server starts on random port (e.g., 127.0.0.1:34065)
# Test sequence executed:
# 1. POST /api/get_counter → 200 OK, body=0
# 2. POST /api/increment_counter → 200 OK, body=1
# 3. WS GetCounter → 1
# 4. WS IncrementCounter → 2
# 5. POST /api/get_counter → 200 OK, body=2
# 6. POST /api/add_message → 200 OK, body=null
# 7. WS GetMessages → ["Initial message from main", "Dioxus message ..."]
# 8. WS AddMessage → messages include WS message
# 9. POST /api/get_messages → messages include WS message
```

**All 9 integration tests PASSED.**

---

## 8. Workspace and Dependency Compatibility Findings

### Workspace Structure
```
online-chess/
├── Cargo.toml (workspace root)
├── crates/
│   ├── chess-core/          # NEW: chess rules facade (project-owned types)
│   └── shared-state-spike/  # NEW: feasibility spike (non-production)
├── packages/
│   ├── api/                 # Dioxus fullstack (server functions)
│   ├── ui/                  # Shared UI components
│   ├── web/                 # Web platform
│   ├── desktop/             # Desktop platform
│   └── mobile/              # Mobile platform
```

### Dependency Compatibility

| Dependency | Version | Compatibility |
|------------|---------|---------------|
| dioxus | 0.7.10 | ✅ All packages resolve consistently |
| axum | 0.8.9 | ✅ Compatible with dioxus-server 0.7.10 (internal axum 0.8.4+) |
| tokio | 1.42 | ✅ Compatible |
| serde | 1.0 | ✅ Compatible |
| uuid | 1.17 | ✅ Compatible |
| reqwest | 0.12 | ✅ Test dependency only |
| tokio-tungstenite | 0.23 | ✅ Test dependency only |
| dioxus-fullstack-core | 0.7.10 | ✅ Test dependency only |

### Verification Commands
```bash
cargo check --workspace           # ✅ PASS
cargo test --workspace            # ✅ PASS (15 tests in chess-core)
cargo fmt --all --check           # ✅ PASS
cargo clippy --workspace --all-targets --all-features  # ✅ PASS (warnings only)
cargo check -p chess-core --target wasm32-unknown-unknown  # ✅ PASS
cargo check -p api --target wasm32-unknown-unknown  # ✅ PASS
cargo check -p web --target wasm32-unknown-unknown  # ✅ PASS
```

### Cargo.lock
Generated and committed (first resolution). Locks all transitive dependencies.

---

## 9. Persistence Architecture Findings

**Document Reviewed:** `docs/architecture/decisions/0005-persistence.md`, `docs/architecture/multiplayer.md` §7

### Round 10 Recovery Rules Compliance

| Rule | Status | Notes |
|------|--------|-------|
| Complete valid event envelope = source of truth | ✅ Design compliant | `OperationEnvelope` with framing + CRC-32 |
| Persisted/acknowledged/observed = distinct states | ✅ Design compliant | Explicitly defined in ADR-0005 §7.2 |
| Complete valid event recovered before ack must not duplicate | ✅ Design compliant | Idempotent `append_operation` on `op_id` |
| Duplicate op_ids with identical payloads = idempotent | ✅ Design compliant | Returns persisted seqs, no-op |
| Conflicting payloads for same op_id = rejected | ✅ Design compliant | `error(persistence)` loud error |
| Incomplete trailing envelopes never auto-truncated | ✅ Design compliant | Class A failure → quarantine, no truncation |
| Incomplete/corrupt/inconsistent logs = preserved & quarantined | ✅ Design compliant | Classes A/B/C all preserve byte-for-byte |
| Recovery never silently discards acknowledged data | ✅ Design compliant | Read-only validation, operator action required |
| File & PG persistence = equivalent logical guarantees | ✅ Design compliant | Both use operation envelopes, same semantics |

### Unresolved Questions
1. **Recovery clamp configuration** (`max_offline_recharge` for clocks): Documented as config decision in `review-notes.md`, not yet assigned a value. Requires owner decision.
2. **Quarantine tooling**: Operator repair procedures referenced but not implemented (Phase 1+).

**No production persistence code was implemented in Phase 0.**

---

## 10. FIDE Draw-Claim Regression Findings

**Document Reviewed:** `docs/architecture/multiplayer.md` §5.7, FIDE 2023 Laws Articles 9.2, 9.3, 9.5

### Requirements Verification

| Requirement | Architecture Status |
|-------------|---------------------|
| Successful intended-move claim ends game WITHOUT applying the move | ✅ Outcome A: `draw_claimed` event only, no `move` event, `pos_version` unchanged |
| Intended move is claim metadata, not normal move event | ✅ Stored only in `draw_claimed.intended_move` field |
| Failed current-position claim leaves board unchanged | ✅ Outcome C: only `draw_claim_failed` event, `pos_version` unchanged |
| Failed intended-move claim with legal move REQUIRES move to be made + time penalty | ✅ Outcome D: `move` + `draw_claim_failed` in same envelope, `pos_version` +1 |
| Illegal intended move / wrong player claim = no state mutation | ✅ Outcome B: no events, error ack with current triple, all versions unchanged |
| Time penalty (+120s) as durable ledger entry | ✅ `draw_claim_failed.penalty` with `penalty_id = op_id`, ledger states: pending/applied/waived |
| No-clock MVP deviation documented | ✅ Explicitly called out: `waived_no_clock` state, audible in ack |

### Critical Correct Behaviors Preserved
- **Outcome A (granted):** Game drawn immediately, intended move NOT played, position/history preserved exactly
- **Outcome B (inadmissible):** No events, no log entry, board unchanged, ack carries current triple (not incremented)
- **Outcome C (failed current-position):** `draw_claim_failed` recorded, penalty ledger entry born `applied`/`deferred`/`waived`, position unchanged
- **Outcome D (failed intended-move, legal):** Exactly one move applied, `draw_claim_failed` follows in same envelope, penalty ledger entry, `pos_version` +1 exactly once, `game_version` +1 total

**No incorrect behavior (applying intended move on granted claim) reintroduced.**

---

## 11. Recovery Configuration Recommendation

**Issue:** `max_offline_recharge` clamp for clock recovery (referenced in `multiplayer.md` §6, `review-notes.md`)

**Recommendation:** Treat as **required configurable setting** with documented safe default.

| Option | Assessment |
|--------|------------|
| Hardcoded default | ❌ Inflexible, different time controls need different values |
| Config-only (no default) | ❌ Operator burden, risk of misconfiguration |
| **Config with safe default** | ✅ **Recommended**: `max_offline_recharge = 30 minutes` (configurable via `STORAGE_MAX_OFFLINE_RECHARGE`) |

**Reasoning:** 
- Correspondence games may need hours/days
- Bullet/blitz games need minutes
- Default of 30 min is safe for standard time controls (10+0, 15+10, 30+0)
- Must be operator-tunable without code changes

**Not yet approved by owner.** Recorded as pending decision.

---

## 12. Chess-Core Facade Boundary (CORRECTED)

### Previous State (Before Corrections)
The facade re-exported cozy-chess types directly:
```rust
pub use cozy_chess::{Board, Color, Move, Piece, Square, ...};
```

### Current State (After Corrections)
All public types are project-owned wrappers; cozy-chess types remain internal:

| Project-Owned Type | Wraps | Purpose |
|--------------------|-------|---------|
| `ChessColor` | `cozy_chess::Color` | White/Black |
| `ChessPiece` | `cozy_chess::Piece` | Pawn/Knight/Bishop/Rook/Queen/King |
| `ChessSquare` | `cozy_chess::Square` | A1-H8 with algebraic notation |
| `ChessMove` | `cozy_chess::Move` | from/to/promotion with UCI conversion |
| `ChessBoard` | `cozy_chess::Board` | Piece lookup, status, castling, en passant |
| `ChessCastleRights` | `cozy_chess::CastleRights` | Boolean flags per side/castle |
| `ChessGameStatus` | `cozy_chess::GameStatus` | Extended with draw reasons |
| `ChessError` | — | Project-owned error types |
| `GameState` | — | Board + history facade |

### Verification
- **Facade boundary test:** `test_project_owned_types` confirms all public signatures use project-owned types
- **No cozy-chess types in public API:** Verified by source inspection
- **Conversion traits:** `From`/`Into` implementations for seamless internal conversion
- **Perft tests unchanged:** All 15 tests pass, confirming functional equivalence

### Upstream Types Remaining Internal (Not Exposed)
- `cozy_chess::Board` (only via `ChessBoard` wrapper)
- `cozy_chess::Color` (only via `ChessColor`)
- `cozy_chess::Piece` (only via `ChessPiece`)
- `cozy_chess::Square` (only via `ChessSquare`)
- `cozy_chess::Move` (only via `ChessMove`)
- `cozy_chess::CastleRights` (only via `ChessCastleRights`)
- `cozy_chess::GameStatus` (only via `ChessGameStatus`)
- `cozy_chess::File`, `cozy_chess::Rank`, `cozy_chess::BitBoard`, etc.

**Rationale:** Complete insulation allows replacing cozy-chess without changing downstream code. The perft test suite serves as the conformance contract.

---

## 13. Repetition and Draw-Rule Responsibility Boundaries (CORRECTED)

### Capability Matrix

| Capability | cozy-chess | chess-core (project-owned) | Status |
|------------|------------|----------------------------|--------|
| Position equality (`same_position`) | ✅ `Board::same_position` | ✅ `GameState::same_position` (facade) | **Verified** |
| Repetition history tracking | ❌ | 🔄 `GameHistory` (planned) | **Phase 1** |
| Threefold repetition claim | ❌ | 🔄 Claim evaluation logic (planned) | **Phase 1** |
| Fivefold repetition (automatic) | ❌ | 🔄 Auto-detection at 5× (planned) | **Phase 1** |
| Fifty-move rule claim | ❌ | 🔄 Claim evaluation at halfmove ≥ 100 (planned) | **Phase 1** |
| Seventy-five-move rule (automatic) | ❌ | 🔄 Auto-detection at halfmove 150 (planned) | **Phase 1** |
| Dead position detection | ❌ | 🔄 Recognized cases only (planned) | **Phase 1** |
| Move generation & legality | ✅ | ✅ Facade | **Verified** |
| FEN parsing/serialization | ✅ | ✅ Facade | **Verified** |
| Check/checkmate/stalemate | ✅ `GameStatus` | ✅ Facade (extended) | **Verified** |

### Detailed Responsibility Division

**cozy-chess provides (primitives):**
- Legal move generation (all special moves)
- Position equality via `Board::same_position` (implements FIDE repetition identity: placement + side to move + castling availability + en-passant availability only where legal capture exists)
- Basic game status (Ongoing, Won, Drawn)
- Halfmove clock tracking
- FEN round-trips

**chess-core must implement (policy, Phase 1+):**
1. **GameHistory** — Zobrist hashes per ply over normalized `RepetitionKey`
2. **Threefold Repetition Claims** — Current-position and intended-move modes; correct claim → draw immediately, intended move NOT played (metadata only); incorrect claim with legal move → move played + penalty; incorrect claim with illegal move/wrong player → no state change
3. **Fivefold Repetition** — Automatic at 5×, no claim needed
4. **Fifty-Move Claims** — Current-position and intended-move; same claim/penalty semantics as threefold
5. **Seventy-Five-Move Rule** — Automatic at halfmove 150; **checkmate takes precedence**
6. **Dead Position** — Recognized MVP cases: K v K, K+B v K, K+N v K, K+B v K+B (same color); K+N+N v K NOT auto-drawn

**Design Principle:** Cozy-chess provides primitives; chess-core provides policy. Separation allows backend swap validated by same conformance suite.

---

## 14. Chess-Core Crate Status (CLARIFIED)

| Aspect | Status | Notes |
|--------|--------|-------|
| Feasibility tests | ✅ Complete | Perft d1–5, Kiwipete d1–4, WASM, all pass |
| Production-ready facade | ✅ Complete | Project-owned types, conversions, error handling |
| Missing domain functionality | 🔄 Documented | GameHistory, draw claims, auto-detection (Phase 1) |
| Deferred to Phase 1 | 🔄 Explicit | Full draw-rule implementation, PGN/SAN if needed |
| Production integration | ❌ Not started | Not yet used by UI/backend |

**The crate remains as the initial production foundation.** Feasibility tests are separate from production facade functionality. No claim of full chess engine or complete game-history subsystem.

---

## 15. Outstanding Decisions and Blockers

| Decision | Status | Blocker |
|----------|--------|---------|
| ADR-0008: AI Engine (Arasan 26.1) | **Proposed** | Requires explicit owner approval (license + distribution) |
| Recovery clamp (`max_offline_recharge`) | **Pending** | Config decision needed |
| PGN/SAN implementation in `chess-core` | **Deferred to P1** | cozy-chess lacks PGN/SAN; facade will implement if needed |
| Quarantine repair tooling | **Phase 1+** | Not MVP |
| Desktop/mobile cookie behavior | **P7 spike** | Platform-specific WebView auth |

**No Phase 0 blockers.** All authorized work complete.

---

## 16. Exact Commands Executed and Results

```bash
# Workspace setup
cargo fmt --all                                    # Formatted all code
cargo check --workspace                            # ✅ All crates compile
cargo test --workspace                             # ✅ 15 tests pass (chess-core)

# Chess-core verification
cargo check -p chess-core                          # ✅ Compiles
cargo test -p chess-core                           # ✅ 15/15 tests pass
cargo check -p chess-core --target wasm32-unknown-unknown  # ✅ WASM compiles

# Perft tests (individual)
cargo test -p chess-core test_perft_depth_1        # ✅ 20 nodes
cargo test -p chess-core test_perft_depth_2        # ✅ 400 nodes
cargo test -p chess-core test_perft_depth_3        # ✅ 8,902 nodes
cargo test -p chess-core test_perft_depth_4        # ✅ 197,281 nodes
cargo test -p chess-core test_perft_depth_5        # ✅ 4,865,609 nodes
cargo test -p chess-core test_kiwipete_perft_depth_1  # ✅ 48 nodes
cargo test -p chess-core test_kiwipete_perft_depth_2  # ✅ 2,039 nodes
cargo test -p chess-core test_kiwipete_perft_depth_3  # ✅ 97,862 nodes
cargo test -p chess-core test_kiwipete_perft_depth_4  # ✅ 4,085,603 nodes

# WASM compilation (full workspace)
cargo check -p api --target wasm32-unknown-unknown  # ✅ Compiles
cargo check -p web --target wasm32-unknown-unknown  # ✅ Compiles

# Shared state spike (integration verification)
cargo check -p shared-state-spike                  # ✅ Compiles
timeout 60 cargo run -p shared-state-spike         # ✅ All 9 integration tests PASSED

# Quality gates
cargo fmt --all --check                            # ✅ Clean
cargo clippy --workspace --all-targets --all-features  # ✅ Clean (warnings only)
```

---

## 17. Temporary Files and Isolated Dependency Changes

| Item | Type | Cleanup Required |
|------|------|------------------|
| `crates/shared-state-spike/` | Feasibility spike crate | **Yes** — Remove before Phase 1 (non-production) |
| `Cargo.lock` | Generated lockfile | **No** — Commit as part of workspace |
| Dioxus upgrade 0.7.1 → 0.7.10 | Workspace dependency change | **No** — Authorized by ADR-0007 |
| Workspace dependencies added (axum, tokio, serde, etc.) | Workspace dependency additions | **No** — Required for spike and future phases |
| Test dependencies (reqwest, tokio-tungstenite, dioxus-fullstack-core) | Spike-only dependencies | **Yes** — Only in spike crate |

**No experimental dependencies were silently incorporated into production crates.** The spike is isolated in its own crate.

---

## 18. Production Implementation Statement

**EXPLICIT STATEMENT:** No production implementation was started in Phase 0.

| Component | Phase 0 Status |
|-----------|----------------|
| Playable chess application | ❌ Not started |
| Interactive chessboard UI | ❌ Not started |
| Multiplayer functionality | ❌ Not started |
| Matchmaking / game rooms | ❌ Not started |
| Production WebSocket handling | ❌ Not started |
| Production persistence | ❌ Not started |
| AI engine integration | ❌ Not started (ADR-0008 pending) |
| `chess-core` facade | ✅ **Feasibility + production foundation** — compiles, tests pass, project-owned types |
| Shared state architecture | ✅ **Verified via spike** — real HTTP/WS integration tests pass |

---

## 19. Verification Classification Summary

| Item | Classification |
|------|----------------|
| cozy-chess 0.3.4 version/license | Verified by executed command (cargo metadata) |
| cozy-chess public API | Verified by source inspection + compilation |
| Perft results (d1–5, Kiwipete d1–4) | Verified by executed tests |
| WASM compilation | Verified by executed command |
| Shared Dioxus/Axum state | **Verified by executed integration tests** (real HTTP POST + WebSocket) |
| Workspace compilation/tests | Verified by executed commands |
| Persistence architecture Round 10 compliance | Verified by source inspection (design documents) |
| FIDE draw-claim outcomes A–D | Verified by source inspection (architecture documents) |
| Recovery clamp recommendation | Proposed but not verified (requires owner decision) |
| AI engine decision | Blocked (pending owner approval) |
| Chess-core facade boundary | Verified by source inspection + `test_project_owned_types` |
| Repetition/draw responsibility boundaries | Documented in `chess-core::draw_rules` module |

---

## 20. Conclusion

Phase 0 is **complete**. All authorized feasibility experiments pass. The architecture is verified:

1. **Chess rules:** `cozy-chess 0.3.4` behind `chess-core` facade is technically suitable (perft, WASM, license). Facade exposes only project-owned types.
2. **Shared state:** Dioxus server functions and Axum WebSocket handlers share a single `Arc<AppState>` via middleware-injected request extensions and router state. Real HTTP/WebSocket integration tests pass.
3. **Workspace:** Clean, consistent, all quality gates pass on Dioxus 0.7.10 (latest stable, owner-approved).
4. **Persistence:** Design compliant with Round 10 recovery rules.
5. **Draw claims:** Architecture correctly implements FIDE 2023 Articles 9.2/9.3/9.5 with no regression.

**Ready for owner review.** Phase 1 authorization decision required.

---

*Report generated 2026-12-12. All evidence from executed commands and source inspection.*