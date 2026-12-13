# Prompt 00 — Project brief

> **Historical requirement input — partially superseded (2026-12-13).**
> This prompt predates the Phase 2 architecture consolidation. Where it
> conflicts with [multiplayer.md](../docs/architecture/multiplayer.md) rev. 3
> (authoritative server contract), the [ADRs](../docs/architecture/decisions/),
> or the [implementation roadmap](../docs/architecture/implementation-roadmap.md),
> those documents win. **Superseded here:** Redis as an initial persistence
> option (objective; storage providers item 3) — Redis is excluded from the
> initial release in any role (multiplayer.md §13); its only documented
> future role is the scaling seam (§11.2, roadmap P9). Clocks and time
> controls in initial product scope — excluded (§13; roadmap P9 backlog).
> Matchmaking, spectators, friends, presence, and chat in the initial
> release — excluded (§13); initial discovery is private creation +
> invite/join (§4.3). "Evaluate Protobuf … do not choose binary encoding
> merely for fashion" / JSON-first protocol — the Phase 2 protocol is
> binary Protobuf (ADR-0006 rev. 3, multiplayer.md §4), a documented
> decision, not a fashion choice. Event-replay/multi-version scheme —
> superseded by a single per-game `version: u64` + snapshot resync
> (multiplayer.md §6). PGN in initial chess scope — PGN import/export is
> roadmap P9 backlog (§13). Horizontal scaling — initial deployment is a
> single instance (§11.1). Requirements that do not conflict remain valid
> guidance; nothing below was deleted.

Act as the lead Rust architect and implementation agent for a cross-platform 3D multiplayer chess platform.

## Objective

Build a polished chess application with:
- Rust as the primary implementation language.
- Dioxus for application UI and navigation.
- A dedicated 3D renderer, evaluating Bevy/WGPU and other viable Rust options.
- An authoritative Rust backend using Axum and Tokio, subject to current compatibility research.
- Configurable persistence using local files, PostgreSQL or Redis.
- Multiplayer across web, Linux, Windows, Android and iOS.
- A distinctive, customizable 3D chess experience.

Do not assume every technology named here is automatically compatible. Validate the stack and propose alternatives where necessary.

## Product experience

### Visual identity and backgrounds
- Let users choose an animated SVG background during first-run setup and later in settings.
- Include selectable themes: abstract, geometric, classical, royal, fantasy, cyberpunk, space, nature, minimalist and animated gradients.
- Support light/dark palettes, intensity/opacity controls, reduced motion and custom SVG import with sanitization.
- Keep backgrounds independent of the chessboard renderer.

### 3D board
- Realistic board geometry, materials, lighting, shadows and piece animation.
- Camera presets: perspective, orthographic, top-down, side, elevated diagonal, floating, cinematic orbit and free camera.
- Pan, zoom, rotate, reset and save camera presets.
- Provide a circular/radial presentation as a visual mode; if it changes board topology or rules, treat it as a separately specified variant.
- Support mouse, keyboard, touch and mobile gestures.
- Provide a 2D fallback.

### Piece collections
- Classic Staunton, wood, marble, metal, crystal, minimalist, geometric, abstract, holographic, fantasy, historical-inspired, robot and character collections.
- Optional tasteful adult-oriented cosmetic packs, age-gated and disabled by default. Keep them separate from default assets and comply with app-store, platform and legal restrictions.
- Per-side and per-piece selection, preview, materials and colors.
- Support optimized GLB/glTF assets, downloadable packs and user imports.
- Validate imported files, sizes, materials and resource consumption.

### Chess
- Complete standard chess rules, clocks, move history, SAN, FEN, PGN, replay, annotations, analysis mode and draw/resignation flows.
- Time controls: bullet, blitz, rapid, classical, correspondence and custom.
- Stockfish integration through UCI, with asynchronous analysis and configurable local/server execution.
- Add variants only after standard chess is reliable: Chess960, Crazyhouse, King of the Hill, Three-check, Atomic, Antichess, Horde, Racing Kings, Bughouse and four-player chess. Confirm rules-library coverage before implementation.

### Multiplayer
- Guest and registered accounts, matchmaking, private rooms, invitations, friends, presence, spectators, chat, rematches and game history.
- Server-authoritative moves, clocks, results and permissions.
- Robust reconnect, duplicate-message and out-of-order-message handling.
- Versioned protocol. Evaluate Protobuf, MessagePack and JSON using measured complexity and performance; do not choose binary encoding merely for fashion.
- Horizontal scaling with shared coordination where required.

### Platform targets
- Web via WebAssembly.
- Linux and Windows native desktop.
- Android APK/AAB.
- iOS application packaging.
- Maintain a real support matrix and document platform-specific limitations. Do not claim a target is complete without a reproducible build and runtime test.

## Storage providers

Expose a common repository/domain interface and configurable provider:
1. Local file storage for development and standalone use.
2. PostgreSQL for durable production data.
3. Redis for cache, presence, matchmaking and ephemeral coordination; optionally support a deliberately configured Redis-backed persistence mode if its durability guarantees are documented.

Storage selection must not require changing domain or application business logic. Never silently migrate, overwrite or discard data when switching providers.

## Inspired product features

Research current public feature sets of Lichess, Chess.com and other reputable chess products. Use them as feature inspiration, not as permission to copy source code, branding, proprietary artwork or protected designs.

Consider puzzles, puzzle streaks, lessons, opening explorer, game analysis, clubs, teams, tournaments, leaderboards, achievements, player statistics and shareable studies. Prioritize a coherent MVP over feature breadth.

## Required deliverables

- Architecture and ADRs.
- Rust workspace and crate boundaries.
- Working MVP.
- Automated tests.
- Build and packaging scripts.
- CI pipeline.
- Configuration examples without real secrets.
- Database migrations.
- Deployment and operations documentation.
- Platform support matrix.
- Security and threat-model notes.
- Roadmap with completed, in-progress and deferred work.

## Operating instruction

Do not generate the entire application in one response. First inspect the repository and complete the architecture/discovery prompt. Then implement one phase at a time, keeping the project buildable. Be explicit about uncertainty and technical limitations.
