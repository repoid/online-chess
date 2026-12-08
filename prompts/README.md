# Development Prompts

This directory contains reusable AI development prompts for the Online Chess project.

Prompts are organized by architectural area and development task.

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
