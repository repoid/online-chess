# Prompt 02 — Implement the next project phase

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
