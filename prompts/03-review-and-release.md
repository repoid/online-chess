# Prompt 03 — Code review, verification and release readiness

> **Historical requirement input — partially superseded (2026-12-13).**
> This prompt predates the Phase 2 architecture consolidation. Where it
> conflicts with [multiplayer.md](../docs/architecture/multiplayer.md) rev. 3
> (authoritative server contract), the [ADRs](../docs/architecture/decisions/),
> or the [implementation roadmap](../docs/architecture/implementation-roadmap.md),
> those documents win. **Superseded here:** clock behavior checks (§1) —
> clocks are excluded from the initial release (multiplayer.md §13). Redis
> usage and failure-behavior checks (§5) — Redis is excluded (§13). All
> other review guidance (correctness, security, Rust quality, platform
> validation, performance, release readiness, output classification)
> remains valid; nothing below was deleted.

Review the current implementation as a strict senior Rust engineer, security reviewer and release engineer.

Do not make broad changes before reporting findings. Inspect the repository and run checks where possible.

## 1. Correctness

- Verify standard chess rules and edge cases.
- Check game-state transitions and clock behavior.
- Check server authority and authorization.
- Check protocol versioning, duplicate handling and reconnect logic.
- Check persistence consistency and recovery.
- Check UI state synchronization with the renderer.

## 2. Security

Review authentication, sessions, permissions, WebSocket handling, rate limits, input validation, imported SVG/GLB/glTF assets, file access, secrets, logs and dependency risks.

## 3. Rust quality

Run applicable commands, adapting to the workspace:
- `cargo fmt --check`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `cargo test --workspace`
- Target-specific `cargo check` or build commands.

Do not claim a command passed if it was not executed. If a command cannot run, state why.

## 4. Platform verification

For each target, report separately:
- Compile/build status.
- Package generation status.
- Runtime smoke-test status.
- Rendering and input status.
- Known platform-specific limitations.

Targets: Web/WASM, Linux, Windows, Android and iOS.

A successful compile is not proof of a working runtime experience.

## 5. Performance

Identify measurable bottlenecks in:
- 3D frame time and memory.
- Asset loading.
- Mobile GPU usage.
- Network message volume and latency.
- Server concurrency.
- Database query patterns.
- Redis usage and failure behavior.

Recommend benchmarks and run them when the environment permits. Do not invent performance numbers.

## 6. Release readiness

Check:
- Versioning.
- Configuration examples.
- Migration procedure.
- Backup/restore documentation.
- Logging, metrics and health checks.
- CI pipeline.
- License notices and third-party asset licenses.
- Accessibility and reduced-motion behavior.
- User data and privacy documentation.
- Rollback strategy.

## 7. Output

Classify findings as:
- Blocker.
- Critical.
- Major.
- Minor.
- Informational.

For each finding include evidence, impact, affected files/components and a recommended fix.

Finish with one verdict:
- Not ready.
- Ready for internal testing.
- Ready for beta.
- Ready for production.

Do not label the product production-ready while critical functionality, platform verification, security controls or recovery procedures remain unverified.
