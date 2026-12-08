# Platform Support

> Status: **Proposed** — distinguishes **verified** support (checked against
> crates.io/docs.rs/official docs or this repo on 2026-12-08) from
> **planned** support (not yet exercised here).

## Summary matrix

| Platform | Renderer | Transport | Status | Evidence |
|---|---|---|---|---|
| Web (desktop browsers) | 2D DOM now; 3D Bevy later (spike gate) | HTTPS + WSS | **Template-verified** for fullstack; chess features planned | `packages/web` template builds via `dx serve`; dioxus 0.7 learn docs list Web as primary target |
| Desktop (Linux, Windows; macOS planned) | 2D DOM; 3D Bevy later | HTTPS/WSS via ticket | Template-verified skeleton; app features planned | `packages/desktop` template exists; Dioxus 0.7 supports desktop targets; macOS bundle signing **verify** in Phase 5 |
| Android | 2D DOM; 3D later (gated) | HTTPS/WSS via ticket | Template-verified skeleton; app features planned | `packages/mobile` template exists; Dioxus 0.7 mobile guide documents `dx serve android`/bundle tooling |
| iOS | 2D DOM; 3D later (gated) | HTTPS/WSS via ticket | Template-verified skeleton; app features planned | same; requires macOS + Xcode toolchain to build — **verify** in Phase 5 |

Notes on "template-verified": the repo's platform crates are the stock
`dx new` output (Home/Blog demo views) with `{web,desktop,mobile}` features
wired per manifest. They have not been *built* in this repo yet (no
`Cargo.lock`, no CI) — Phase 0 does the first full build of every target.

## Platform details

### Web

- **Client:** wasm32-unknown-unknown via `dx serve` / `dx build --release`.
  Standard Dioxus web renderer (DOM). 2D board is pure DOM/CSS.
- **Server:** the same crate's `server` feature hosts the axum router
  (ADR-0001). WSS termination at the server (or reverse proxy: cert,
  `Upgrade` forwarding headers — document nginx/caddy snippets when deployed).
- Browsers: Chrome/Chromium, Firefox, Safari desktop+mobile. WebSocket,
  Pointer Events, CSS grid, `crypto.randomUUID` — all baseline; no exotic
  APIs. **(verify list recorded for Phase 6 manual matrix)**

### Desktop

- `dx serve desktop` / `dx bundle` (Dioxus 0.7 tooling). WebView-based
  desktop targets ship the same web client; networking is plain HTTPS/WSS
  from the WebView, so the WS ticket path (ADR-0006 D-3) applies if the
  WebView lacks shared cookie state — Phase 5 spike decides cookie vs ticket
  per platform.
- Bevy 3D on desktop uses native winit windows — lowest-risk 3D path.

### Mobile (Android / iOS)

- One shared `packages/mobile` crate; `dx serve android` / `dx bundle
  android` (APK/AAB via Android SDK + `adb`), `dx bundle ios` (requires
  macOS/Xcode, codesigning). Dioxus 0.7 documents mobile bundling; exact
  SDK versions are a Phase 0/5 environment setup task, not an assumption.
- Mobile WebView networking behaves like desktop WebView (ticket path).
- Performance tier: 2D renderer is the default; 3D opt-in per device class
  (ADR-0004 degradation rule).

### Platform-specific concerns tracked by the architecture

| Concern | Where handled |
|---|---|
| Cookie vs ticket auth per platform | ADR-0006 D-MP-1; decided by Phase 5 spike |
| WebSocket re-across WebView sleep/background | Client `GameConnection` state machine (multiplayer.md §4) |
| 3D embed in Dioxus component (web wasm) | ADR-0004 Phase 3 spike gate |
| Mobile asset loading (GLB/SVG) | overview.md §9; on-demand download with local cache |
| Offline/relaunch resume | `game_id` + `last_seq` persisted client-side (multiplayer.md §4) |

## Verified vs planned — explicit list

**Verified 2026-12-08 (metadata/docs level):**
- Dioxus 0.7 fullstack web + server-function + routing APIs (official docs).
- `DioxusRouterExt` custom-axum mounting incl. WS co-hosting
  (docs.rs/dioxus-server 0.7.10).
- axum 0.8 / tokio-tungstenite 0.28 / sqlx 0.9.1 / redis 1.8.4 / shakmaty
  0.30.3 / bevy 0.20.1 versions, licenses, and maintenance status
  (crates.io API).
- Workspace template layout and feature wiring (repo inspection).

**Planned / requires verification in-repo (roadmap phases noted):**
- First successful `cargo build` + `dx check` of all five packages (P0).
- Android SDK/iOS toolchain availability and bundling (P0 env, P5).
- Custom axum main + WS route under `dx serve` proxying (P0 spike, P2).
- Bevy 0.20 embedded in Dioxus web component on wasm32 (P3 gate).
- WebView cookie behavior per desktop/mobile platform (P5).