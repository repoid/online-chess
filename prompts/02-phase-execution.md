# Prompt 02 — Implement the next project phase

> **Historical requirement input — partially superseded (2026-12-13).**
> This prompt predates the Phase 2 architecture consolidation. Where it
> conflicts with [multiplayer.md](../docs/architecture/multiplayer.md) rev. 3
> (authoritative server contract), the [ADRs](../docs/architecture/decisions/),
> or the [implementation roadmap](../docs/architecture/implementation-roadmap.md),
> those documents win. **Superseded here:** the phase ordering below
> (Phases 1–7) is replaced by the canonical roadmap P0–P9
> (`implementation-roadmap.md` rev. 3) — no competing roadmap exists.
> Phase 3 clocks, matchmaking, and spectators — excluded from the initial
> release (multiplayer.md §13; private create + invite/join only, §4.3).
> Phase 4 Redis adapter — Redis is excluded (§13). Phase 5 FEN/PGN import
> and export — FEN landed in P1; PGN is roadmap P9 backlog (§13).
> "Versioned protocol" — the Phase 2 protocol is binary Protobuf
> (ADR-0006 rev. 3, multiplayer.md §4). Requirements that do not conflict
> remain valid guidance; nothing below was deleted.

Use this prompt repeatedly. Work on exactly one phase or one clearly bounded milestone at a time.

## First: establish current state

1. Read `AGENTS.md`, the project brief, architecture documents, ADRs and roadmap.
2. Inspect the repository and current Git status.
3. Identify the highest-priority incomplete milestone and its acceptance criteria.
4. If the requested milestone is ambiguous, ask one focused clarification question rather than making a risky assumption.

## Phase order

### Phase 1 — Foundation
- Workspace and crate boundaries.
- Configuration and error handling.
- Chess domain model and standard rules adapter.
- Dioxus shell, navigation and responsive layout.
- Basic 2D board and local play.
- File persistence.
- Unit tests and CI.

### Phase 2 — 3D experience
- Renderer feasibility implementation.
- 3D board and pieces.
- Camera controls and presets.
- Piece movement/capture animations.
- Theme and material system.
- SVG background gallery and settings.
- 2D and reduced-performance fallbacks.

### Phase 3 — Server and multiplayer
- Axum service and health endpoints.
- Authentication and authorization.
- Versioned protocol.
- Authoritative game state and clocks.
- Private rooms and matchmaking.
- WebSocket synchronization.
- Reconnection, idempotency and spectator mode.

### Phase 4 — Storage
- Repository traits.
- File adapter.
- PostgreSQL adapter and migrations.
- Redis cache/presence/coordination adapter.
- Backup, restore and failure tests.

### Phase 5 — AI and analysis
- Stockfish UCI process integration.
- Async analysis jobs.
- Difficulty controls and hints.
- FEN/PGN import/export.
- Game review and annotations.

### Phase 6 — Community and variants
- Friends, clubs, chat and tournaments.
- Ratings, statistics and leaderboards.
- Puzzles and training.
- Variants, only after confirming rules correctness.

### Phase 7 — Platform hardening
- Web/WASM.
- Linux and Windows packaging.
- Android packaging.
- iOS packaging.
- Per-target build/test automation.
- Performance, accessibility, security and release checks.

## Implementation rules

- Do not implement multiple major phases simultaneously.
- Write acceptance criteria before coding.
- Prefer vertical slices that work end-to-end.
- Add tests for behavior, not just implementation details.
- Keep interfaces small and documented.
- Avoid unnecessary dependencies and premature distributed complexity.
- Use feature flags only when they provide a real platform or product boundary.
- Never put secrets in code or committed config.
- Never mark a feature complete because a screen or mock response exists.

## Required end-of-milestone report

Provide:
1. Milestone and acceptance criteria.
2. Implemented behavior.
3. Important design decisions.
4. Files and crates changed.
5. Commands executed and actual results.
6. Tests and target builds passed/failed/not run.
7. Known limitations.
8. Roadmap updates.
9. Exact next recommended milestone.

Stop after the milestone report. Wait for the next instruction before starting another major phase.
