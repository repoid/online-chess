# Platform Support

> Status: **Proposed** — distinguishes **verified** support (checked against
> crates.io/docs.rs/official docs or this repo on 2026-12-08) from
> **planned** support (not yet exercised here).

## Summary matrix

| Platform | Renderer | Transport | Status | Evidence |
|---|---|---|---|---|
| Web (desktop browsers) | 2D DOM now; 3D Bevy later (spike gate) | HTTPS + WSS | **Template-verified** for fullstack; chess features planned | `packages/web` template builds via `dx serve`; dioxus 0.7.10 docs list Web as primary target |
| Desktop (Linux, Windows; macOS planned) | 2D DOM; 3D Bevy later | HTTPS/WSS via ticket | Template-verified skeleton; app features planned | `packages/desktop` template exists; Dioxus 0.7.10 supports desktop targets; macOS bundle signing **verify** in P7 |
| Android | 2D DOM; 3D later (gated) | HTTPS/WSS via ticket | Template-verified skeleton; app features planned | `packages/mobile` template exists; Dioxus 0.7.10 mobile guide documents `dx serve android`/bundle tooling |
| iOS | 2D DOM; 3D later (gated) | HTTPS/WSS via ticket | Template-verified skeleton; app features planned | same; requires macOS + Xcode toolchain to build — **verify** in P7 |

Notes on "template-verified": the repo's platform crates are the stock
`dx new` output (Home/Blog demo views) with `{web,desktop,mobile}` features
wired per manifest. Phase 0 ran the first workspace-wide
`cargo check`/`test`/`clippy` and committed `Cargo.lock`
(`PHASE_0_REPORT.md`); platform-specific bundling and WebView behavior
remain planned (P0 env setup, P7 matrix).

## Platform details

### Web

- **Client:** wasm32-unknown-unknown via `dx serve` / `dx build --release`.
  Standard Dioxus web renderer (DOM). 2D board is pure DOM/CSS.
- **Server:** the same crate's `server` feature hosts the axum router
  (ADR-0001). WSS termination at the server (or reverse proxy: cert,
  `Upgrade` forwarding headers — document nginx/caddy snippets when deployed).
- Browsers: Chrome/Chromium, Firefox, Safari desktop+mobile. WebSocket,
  Pointer Events, CSS grid, `crypto.randomUUID` — all baseline; no exotic
  APIs. **(verify list recorded for the P4/P7 manual matrix)**

### Desktop

- `dx serve desktop` / `dx bundle` (Dioxus 0.7 tooling). WebView-based
  desktop targets ship the same web client; networking is plain HTTPS/WSS
  from the WebView, so the WS ticket path (ADR-0006 rev. 4 D-3;
  multiplayer.md §9.2.2) applies if the
  WebView lacks shared cookie state — P7 spike decides cookie vs ticket
  per platform.
- Bevy 3D on desktop uses native winit windows — lowest-risk 3D path.

### Mobile (Android / iOS)

- One shared `packages/mobile` crate; `dx serve android` / `dx bundle
  android` (APK/AAB via Android SDK + `adb`), `dx bundle ios` (requires
  macOS/Xcode, codesigning). Dioxus 0.7 documents mobile bundling; exact
  SDK versions are a P0/P7 environment setup task, not an assumption.
- Mobile WebView networking behaves like desktop WebView (ticket path).
- Performance tier: 2D renderer is the default; 3D opt-in per device class
  (ADR-0004 degradation rule).

### Platform-specific concerns tracked by the architecture

| Concern | Where handled |
|---|---|
| Cookie vs ticket auth per platform | ADR-0006 rev. 4 D-3 / ADR-0009; decided by P7 spike |
| WebSocket re-across WebView sleep/background | Client `GameConnection` state machine (multiplayer.md §6.6) |
| 3D embed in Dioxus component (web wasm) | ADR-0004 / roadmap P8 gate spike |
| Mobile asset loading (GLB/SVG) | overview.md §9; on-demand download with local cache |
| Offline/relaunch resume | `game_id` + `last_applied_version` persisted client-side (multiplayer.md §6.2, §6.6) |

## Verified vs planned — explicit list

**Verified 2026-12-08 (metadata/docs level):**
- Dioxus 0.7.10 fullstack web + server-function + routing APIs (official docs).
- `DioxusRouterExt` custom-axum mounting incl. WS co-hosting
  (docs.rs/dioxus-server 0.7.10 + dioxus-server 0.7.1 crate source).
- axum 0.8 / tokio-tungstenite 0.28 / sqlx 0.9.1 / redis 1.8.4 /
  shakmaty 0.30.3 / **cozy-chess 0.3.4 (MIT)** / bevy 0.20.1 versions,
  licenses, and maintenance status (crates.io API). The `redis` entry is
  metadata completeness only: Redis is **excluded from the initial
  implementation in any role** (multiplayer.md §13; ADR-0005 rev. 5); its
  only documented future role is the P9 scaling seam (multiplayer.md
  §11.2).
- **Arasan 26.1** release assets and LICENSE scope (arasanchess.org,
  github.com/jdart1/arasan-chess) — metadata-level only; binary-level
  verification is a P6 task.
- Workspace template layout and feature wiring (repo inspection).

**Planned / requires verification in-repo (roadmap phases noted):**
- First successful `cargo build` + `dx check` of all five packages (P0).
- cozy-chess compiles for wasm32 + startpos perft through the facade
  (P0 spike S-S2, P1 gate).
- Android SDK/iOS toolchain availability and bundling (P0 env, P7).
- Custom axum main + WS route under `dx serve` proxying (P0 spike S-S1, P3).
- Bevy 0.20 embedded in Dioxus web component on wasm32 (P8 gate).
- WebView cookie behavior per desktop/mobile platform (P7).