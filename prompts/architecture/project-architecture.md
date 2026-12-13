# Prompt: Define and Implement the Online Chess Project Architecture

> **Historical requirement input — partially superseded (2026-12-13).**
> This prompt predates the Phase 2 architecture consolidation. Where it
> conflicts with [multiplayer.md](../../docs/architecture/multiplayer.md)
> rev. 3 (authoritative server contract), the
> [ADRs](../../docs/architecture/decisions/), or the
> [implementation roadmap](../../docs/architecture/implementation-roadmap.md),
> those documents win. **Superseded here:** requirement 6 — configurable
> persistence adapters for local file, **Redis**, and PostgreSQL. Redis is
> excluded from the initial release in any role (multiplayer.md §13); the
> adapters are PostgreSQL (authoritative, ADR-0005 rev. 2) plus a file
> adapter for dev/test only (multiplayer.md §7.7). Requirements that do not
> conflict remain valid guidance; nothing below was deleted.

## Role
Act as a senior Rust architect experienced with Dioxus 0.7, full-stack Rust applications, real-time multiplayer systems, and maintainable workspace design.

## Objective
Inspect the existing repository and establish a coherent architecture for the Online Chess application. Do not assume the repository matches an example layout; inspect its actual files first.

## Context
The project uses Rust and Dioxus 0.7 and is intended to support web, desktop, and mobile clients. It includes shared UI, backend/API functionality, chess rules, persistent game data, and online multiplayer.

## Requirements
1. Preserve the generated Dioxus workspace structure unless a justified change is necessary.
2. Separate platform entry points, reusable UI, chess domain logic, API contracts, and server infrastructure.
3. Keep chess rules independent of Dioxus, networking, and persistence.
4. Define clear ownership for game state: the server is authoritative for online games.
5. Share serializable domain and protocol types only where doing so does not couple the chess engine to infrastructure.
6. Support configurable persistence adapters for local files, Redis, and PostgreSQL. Do not make all storage implementations mandatory at runtime.
7. Keep configuration external to source code and validate it at startup.
8. Define error handling, logging, tracing, and observability conventions.
9. Design for testability and future protocol or storage changes.
10. Avoid premature microservices. Prefer well-defined modules/crates and deployable boundaries justified by operational needs.

## Expected work
- Inspect Cargo workspace manifests, package boundaries, existing components, and current dependencies.
- Propose a target architecture and explain responsibilities and dependency direction.
- Identify which crates/packages already exist and which are proposed additions.
- Provide a dependency diagram in Mermaid.
- Implement only the architecture changes that are necessary and consistent with the repository.
- Update workspace manifests and documentation when changes are made.
- Do not create empty placeholder modules without a concrete purpose.

## Constraints
- Follow root and module-level `AGENTS.md` instructions.
- Use APIs compatible with the project's pinned Dioxus and Rust versions.
- Avoid circular dependencies.
- Do not put UI, database, or transport dependencies in `chess-core`.
- Do not silently replace the existing chess engine or persistence design.

## Acceptance criteria
- Each module has one clear responsibility.
- Dependency direction is documented and acyclic.
- Online game state is server-authoritative.
- Web, desktop, and mobile can reuse the shared UI and domain contracts.
- Storage and transport implementations can be changed without rewriting chess rules.
- `cargo fmt`, relevant tests, and `cargo clippy` pass.
- README and architecture documentation reflect the actual implementation.
