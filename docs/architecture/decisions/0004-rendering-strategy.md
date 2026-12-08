# ADR-0004 — Rendering Strategy: 2D First, Bevy 3D Phased Behind a Renderer Seam

- **Status:** Proposed
- **Date:** 2026-12-08

## Context

Requirements: 2D and 3D chessboard renderers, both supporting drag-and-drop
and click-to-move, shareable across web/desktop/mobile, with a shared
interaction/game-state interface. `packages/ui/AGENTS.md` already specifies
a CSS-grid 2D board driven by pointer events.

Verified facts:

- **Bevy 0.20.1** (crates.io, 2026-10-28): MIT OR Apache-2.0, MSRV =
  current stable Rust. Web (wasm32), Android, and iOS are supported targets
  with first-party feature sets; desktop via winit. Bevy embeds in an
  existing app via `bevy::app::App` + plugin composition, rendering into a
  canvas/window handle.
- **Dioxus 0.7** web renderer is WGPU-based for some paths but the standard
  web renderer is DOM; embedding a Bevy canvas means managing a raw
  `web-sys` canvas + Bevy render loop **inside** a Dioxus component tree —
  no first-party integration exists in either framework. **(spike: verify on
  wasm32 with a minimal `dx serve` app)**
- Dioxus fullstack + Bevy share the same wasm toolchain (wasm-bindgen), so
  coexistence is plausible but unproven in this repo — flagged as a Phase 3
  spike gate.

## Options

**A. 2D DOM renderer now; Bevy 3D later behind a renderer seam.**

**B. Bevy for both 2D and 3D from day one.**

**C. Raw wgpu for both.**

## Decision

**Option A.**

- **Phase 1–2 (MVP):** the DOM 2D renderer per `packages/ui/AGENTS.md`
  (CSS grid, pointer events, no HTML5 drag-and-drop). Ships everywhere Dioxus
  ships — web, desktop, mobile — with zero new platform risk, and is
  accessible, themeable, and testable.
- **Phase 3 (3D):** Bevy 0.20 behind the renderer seam. The 3D renderer is a
  canvas component embedded in `packages/ui` under a `renderer-3d` feature;
  input (drag/click) is translated into the same `MoveSource` intents; board
  state syncs in via a signal bridge. The DOM 2D renderer **stays** as the
  fallback for low-end mobile and any platform where Bevy embeds fail.
- Option B rejected: doubles the risk surface of the entire MVP (wasm canvas,
  input plumbing, asset pipeline, bundle size) before a single game is
  playable; also throws away the interaction design already specified in
  ui/AGENTS.md.
- Option C rejected: far more engineering (render graph, picking, text,
  input) than Bevy for the same visual outcome.

### Renderer seam contract (both renderers implement)

```text
BoardRenderer:
  state  : ReadOnlySignal<BoardViewState>   // squares, pieces, highlights, orientation
  events : MoveSource stream out            // Click | DragDrop (+ promotion choice)
  input  : legal-destination hints in       // from BoardController
```

Rules: renderer owns pixels/hit-testing only; `BoardController` (in
`packages/ui`) owns all interaction semantics; chess legality comes from
`chess-core` in both renderers.

## Consequences

- MVP bundle stays small; 3D is opt-in per platform via feature flag.
- Phase 3 gate: a spike must prove (1) Bevy 0.20 runs embedded in a Dioxus
  web component on wasm32, (2) pointer drag works on canvas in Firefox +
  Chrome + mobile Safari, (3) frame budget acceptable on mid-range mobile.
  If any fails, 3D ships desktop-only first (documented degradation).
- Asset pipeline (GLB packs, SVG sanitization) is scoped in overview.md §9
  but implemented only in Phase 3+.