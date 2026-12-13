# Development Prompts

This directory contains reusable AI development prompts for the Online Chess project.

Prompts are organized by architectural area and development task.

## Status of these prompts (2026-12-13 reconciliation)

These prompts are **historical requirement inputs**, not normative
specifications. Where a prompt conflicts with the architecture documents
below, those documents win:

- [docs/architecture/multiplayer.md](../docs/architecture/multiplayer.md)
  rev. 3 — authoritative server contract for the Phase 2 multiplayer work.
- [docs/architecture/decisions/](../docs/architecture/decisions/) — ADRs,
  each with its own status (Approved / Proposed); a proposed ADR is not a
  decision until the owner approves it.
- [docs/architecture/implementation-roadmap.md](../docs/architecture/implementation-roadmap.md)
  — canonical phase/milestone sequence (P0–P9); no competing roadmap exists.
- [docs/architecture/overview.md](../docs/architecture/overview.md) —
  architecture entry point and the document-status convention.

Superseded items are **preserved, not deleted**: each affected file carries
a notice at the top listing what is superseded and what remains valid. The
full reconciliation record is in
[docs/architecture/review-notes.md](../docs/architecture/review-notes.md)
(round 13).

## Structure

- `architecture/`: System architecture and design decisions.
- `frontend/`: Dioxus UI and chessboard implementation.
- `chess-core/`: Chess rules, move generation, and notation.
- `backend/`: Game management, matchmaking, and communication.
- `testing/`: Functional, integration, and correctness testing.

## Guidelines

1. Follow the root `AGENTS.md` before executing any development prompt.
2. Follow the relevant module-level `AGENTS.md` when modifying that module.
3. Respect existing project architecture and dependencies.
4. Inspect existing source code before creating or modifying files.
5. Do not duplicate existing functionality.
6. Implement changes incrementally.
7. Include appropriate tests.
8. Run formatting, tests, and linting after implementation.
9. Update documentation when behavior or architecture changes.
10. Do not silently introduce architectural changes that conflict with established project decisions.

## Prompt Format

Each prompt should describe:

- Objective
- Existing context
- Requirements
- Constraints
- Expected implementation
- Acceptance criteria
- Required tests

Prompts are task specifications, not substitutes for project documentation or architectural instructions.
