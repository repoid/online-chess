# Prompt 01 — Discovery, feasibility and architecture

> **Historical requirement input — partially superseded (2026-12-13).**
> This prompt predates the Phase 2 architecture consolidation. Where it
> conflicts with [multiplayer.md](../docs/architecture/multiplayer.md) rev. 3
> (authoritative server contract), the [ADRs](../docs/architecture/decisions/),
> or the [implementation roadmap](../docs/architecture/implementation-roadmap.md),
> those documents win. **Superseded here:** Redis clients and use cases
> (§2, §6) — Redis is excluded from the initial release (multiplayer.md
> §13). Authoritative clock strategy (§5) — clocks are excluded (§13).
> Spectator synchronization (§5) — spectators are excluded (§13). "Move
> sequence/version" with replay semantics — superseded by a single per-game
> `version: u64` + snapshot resync from the client watermark (multiplayer.md
> §6.1–§6.2). Multi-server coordination (§4, §5) — initial deployment is a
> single instance (§11.1); scaling seams are documented only (§11.2).
> Deliverable paths (§8): the actual documents are
> `docs/architecture/overview.md` (as listed),
> `docs/architecture/platform-support.md` (not `platform-support-matrix.md`),
> `docs/architecture/decisions/` (not `docs/adr/`), and
> `docs/architecture/implementation-roadmap.md` (not `docs/roadmap.md`);
> `protocol.md` and `storage.md` were folded into multiplayer.md rev. 3
> (§4 protocol, §7 persistence). Requirements that do not conflict remain
> valid guidance; nothing below was deleted.

Before substantial implementation, perform a technical discovery and architecture phase for this project.

## 1. Inspect the repository

- Identify existing code, tooling, conventions, CI, tests and documentation.
- Do not overwrite or restructure existing work without explaining why.
- If the repository is empty, propose the initial workspace layout.

## 2. Verify the technology choices

Research current official documentation and maintained project repositories for:
- Rust toolchain.
- Dioxus and its supported renderers/platforms.
- Bevy and WGPU target support.
- Axum and Tokio.
- WebSocket implementation options.
- Chess rules libraries and variant coverage.
- Stockfish integration/UCI.
- PostgreSQL and Redis clients.
- Android and iOS build requirements.
- WebAssembly constraints.

For every major dependency, record version, license, maintenance signals, target support, known limitations and source links. Prefer official documentation and repositories.

## 3. Resolve the critical rendering question

Create a small feasibility spike that tests the proposed Dioxus + 3D renderer integration on:
- Web/WASM.
- One desktop target.
- Android or iOS if feasible in the available environment.

Determine whether the renderer should be embedded, hosted in a dedicated native view, or exposed through another boundary. Document input handling, lifecycle, resize, GPU context, asset loading and fallback behavior.

Do not claim universal cross-platform support based on a desktop-only prototype.

## 4. Define architecture

Produce:
- System context diagram.
- Container/component diagram.
- Rust workspace and crate responsibilities.
- Dependency direction rules.
- Client/server protocol design.
- Domain model.
- Storage repository interfaces.
- Authentication and authorization boundaries.
- Asset pipeline.
- Observability strategy.
- Deployment topology for single-node and horizontally scaled environments.

Keep chess domain logic independent from UI, rendering, network transport and persistence.

## 5. Define protocol and consistency

Specify:
- Message envelope and protocol versioning.
- Game ID and player identity.
- Move sequence/version.
- Idempotency key or duplicate detection.
- Authoritative clock strategy.
- Reconnect/resume flow.
- Spectator synchronization.
- Error and rejection messages.
- Compatibility policy for old clients.

Explain how multiple server instances coordinate game ownership and message delivery. Do not rely on sticky sessions as the only correctness mechanism.

## 6. Define persistence

Design provider-neutral repository interfaces and document:
- Which data is durable.
- Which data is ephemeral.
- Transaction boundaries.
- Redis use cases and durability assumptions.
- File-storage concurrency and corruption handling.
- PostgreSQL schema and migration approach.
- Backup/restore and provider migration strategy.

## 7. Security and privacy

Create a threat model covering:
- Authentication/session theft.
- Unauthorized game actions.
- Replayed or reordered messages.
- Cheating and client tampering.
- Malicious SVG and 3D assets.
- Resource exhaustion.
- Chat abuse and rate limits.
- Secret management.
- User data deletion/export where applicable.

## 8. Deliverables and decision gate

Create:
- `docs/architecture/overview.md`
- `docs/architecture/platform-support-matrix.md`
- `docs/architecture/protocol.md`
- `docs/architecture/storage.md`
- `docs/security/threat-model.md`
- `docs/adr/` with one ADR per consequential decision.
- `docs/roadmap.md`

Finish with a concise recommendation: proceed, proceed with conditions, or change the stack. List unresolved risks.

Do not begin broad feature implementation until the rendering feasibility and platform strategy are documented. A small spike is allowed and encouraged.
