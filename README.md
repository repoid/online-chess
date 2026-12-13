# Online Chess

A cross-platform online chess application built with **Rust** and **Dioxus 0.7.10**.

The project uses a Cargo Workspace to organize platform-specific applications and shared libraries. Dioxus Fullstack provides server-side functionality, while Dioxus Router manages application navigation.

## Technology Stack

- **Language:** Rust
- **UI Framework:** Dioxus 0.7.10
- **Application Architecture:** Dioxus Fullstack
- **Navigation:** Dioxus Router
- **Real-time Communication:** WebSockets
- **Build System:** Cargo Workspace

## Project Structure

The workspace contains the platform applications, shared crates, the
implemented chess-core crate, and the architecture documentation.

```text
online-chess/
├── AGENTS.md                  # Root engineering guidelines
├── README.md
├── Cargo.toml                 # Workspace with an explicit member list
├── Cargo.lock                 # Committed; resolves the workspace
├── clippy.toml                # Dioxus template lint config
├── crates/
│   └── chess-core/            # Chess rules crate (implemented, Phase 1)
├── packages/
│   ├── api/                   # Shared fullstack server functions
│   ├── ui/                    # Shared Dioxus UI components
│   ├── web/                   # Web application
│   ├── desktop/               # Desktop application
│   └── mobile/                # Mobile application
├── docs/
│   └── architecture/          # Architecture docs, ADRs, roadmap, review record
└── prompts/                   # Historical development prompt suite
```

### Proposed crates (not yet implemented)

Per [ADR-0003](docs/architecture/decisions/0003-crate-layout.md) rev. 2 and
the [implementation roadmap](docs/architecture/implementation-roadmap.md),
the following crates are **proposed** and will be added to the workspace
explicitly, one per milestone:

```text
crates/
├── chess-models/              # Shared domain models and DTOs (P3-M1)
├── chess-protocol/            # Generated Protobuf wire types (P3-M1)
└── game-server/               # Authoritative game server (P3-M2)
```

These are architectural proposals pending owner approval, not part of the
workspace yet.

## Platform Applications

Each platform crate contains the entry point and platform-specific configuration, assets, and dependencies.

For example:

```text
desktop/
├── assets/
├── src/
│   ├── main.rs
│   └── views/
│       ├── mod.rs
│       ├── home.rs
│       ├── lobby.rs
│       ├── game.rs
│       └── profile.rs
└── Cargo.toml
```

The web and desktop applications can share most of their UI components while retaining independent entry points and platform-specific functionality.

Platform applications should avoid duplicating business logic.

## Shared UI Crate

The `ui` crate contains reusable Dioxus components shared across supported platforms.

Example:

```text
ui/
└── src/
    ├── lib.rs
    ├── components/
    │   ├── mod.rs
    │   ├── chessboard.rs
    │   ├── chess_piece.rs
    │   └── player_card.rs
    ├── layouts/
    │   ├── mod.rs
    │   └── main_layout.rs
    └── themes/
        ├── mod.rs
        └── chess_theme.rs
```

Responsibilities include:

- Chessboard rendering.
- Chess piece components.
- Reusable buttons, dialogs, and controls.
- Player and game information components.
- Shared layouts and visual themes.
- Client-side presentation logic.

Keep platform-specific APIs out of shared components unless properly isolated.

### Chessboard Interaction

The chessboard must support two complementary move-input methods:

1. **Drag and Drop:** Players can drag a chess piece from its source square and drop it onto a destination square.
2. **Click to Move:** Players can click a chess piece to select it, then click a destination square to complete the move.

Both interaction methods must be available simultaneously. Players should not need to switch between interaction modes.

#### Interaction Requirements

- Highlight the selected piece and its legal destination squares.
- Provide visual feedback while dragging a piece.
- Highlight valid destination squares when dragging over them.
- Reject illegal moves and restore the piece to its original square.
- Support capturing by dropping onto an opponent's occupied square.
- Support pawn promotion with a promotion-piece chooser.
- Support castling and en passant through both interaction methods.
- Prevent interaction with the opponent's pieces when it is not their turn.
- Ensure drag-and-drop works with mouse, touch, and stylus where supported.
- Preserve responsive behavior across web, desktop, and mobile platforms.
- Keep move validation in the shared chess-core implementation rather than duplicating rules in UI event handlers.

The drag-and-drop and click-to-move interactions must use the same move-validation and game-state update logic to ensure consistent behavior.

## Shared API Crate

The `api` crate contains API definitions and shared server functions.

Server functions are asynchronous functions that can be called from client code. Dioxus Fullstack handles exposing these functions through server endpoints.

Example responsibilities:

- User registration and authentication requests.
- Creating and joining games.
- Retrieving player profiles.
- Loading game history.
- Managing user settings.

Keep server functions focused on application operations. Chess rules, database implementations, and infrastructure concerns should remain in their respective modules or crates.

## Chess Core

The chess engine should be independent of Dioxus.

Its responsibilities include:

- Legal move generation and validation.
- Check, checkmate, and stalemate detection.
- Castling and en passant.
- Pawn promotion.
- FEN serialization and deserialization.
- PGN import and export (deferred — roadmap P9 backlog; not in the initial
  release).
- Game-state management.

The same chess-core implementation should be reusable by the frontend and backend.

The server must independently validate every submitted move rather than trusting the client.

## Backend and Multiplayer

The backend is responsible for authoritative game state and multiplayer coordination.

### Request/Response Operations

Use Dioxus server functions for ordinary application operations.

Examples:

- Authentication.
- Game creation.
- Game invitations (private creation and joining; public matchmaking is out
  of the initial release scope).
- Player profile management.
- Game history retrieval.

### Real-Time Multiplayer

Use WebSockets for real-time game communication.

The backend should:

- Maintain active multiplayer connections.
- Authenticate and authorize game participants.
- Validate incoming moves.
- Update authoritative game state.
- Broadcast validated moves to the appropriate players.
- Handle disconnections and reconnections.
- Prevent duplicate and out-of-order move processing.

Keep WebSocket transport implementation independent of chess-core.

## Development

### Prerequisites

Install:

- Rust toolchain.
- Cargo.
- Dioxus CLI.

Install Dioxus CLI:

```bash
cargo install dioxus-cli
```

Verify installation:

```bash
dx --version
rustc --version
cargo --version
```

### Running the Web Application

Navigate to the web platform crate:

```bash
cd packages/web
```

Start the development server:

```bash
dx serve
```

### Running the Desktop Application

Navigate to the desktop platform crate:

```bash
cd packages/desktop
```

Start the application:

```bash
dx serve
```

The actual supported platform targets and build configuration depend on the generated crate's Dioxus configuration.

### Workspace Commands

Run these commands from the workspace root.

Format the code:

```bash
cargo fmt --all
```

Run tests:

```bash
cargo test --workspace
```

Run Clippy:

```bash
cargo clippy --workspace --all-targets
```

## Development Guidelines

- Follow Dioxus 0.7.10 APIs and documentation.
- Keep shared logic independent of platform-specific dependencies.
- Keep chess rules independent of UI and transport layers.
- Treat the backend as the authoritative source of game state.
- Use server-side validation for all security-sensitive operations.
- Prefer reusable components and modular Rust code.
- Write unit tests for chess rules and integration tests for backend functionality.
- Avoid unnecessary dependencies and premature abstractions.

See [AGENTS.md](AGENTS.md) for detailed coding and architectural guidelines.

Architecture documentation: [docs/architecture/overview.md](docs/architecture/overview.md)
(entry point), [docs/architecture/multiplayer.md](docs/architecture/multiplayer.md)
(authoritative server contract, rev. 3), and
[docs/architecture/implementation-roadmap.md](docs/architecture/implementation-roadmap.md)
(canonical P0–P9 phase sequence).
