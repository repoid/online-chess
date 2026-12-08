# ADR-0008 — AI Opponent Engine: Arasan 26.1 (Server-Side UCI Process)

- **Status:** **Proposed — requires explicit project-owner approval**
  (license + engine choice; separate from the rules-library decision,
  ADR-0002)
- **Date:** 2026-12-08

## Context

The product wants a computer opponent. The AI engine is a component
**independent of the rules library**: it communicates over UCI stdio, and
its suggested moves are validated by server-side `chess-core` before
acceptance (overview.md §7). No engine may ever be authoritative for
multiplayer move legality.

Verified facts (2026-12-08 — arasanchess.org license/site pages, GitHub
`jdart1/arasan-chess`, release page; **binary-level verification is a P6
task**, not yet performed here):

- **Arasan 26.1** — released 2026-10-12; native C++ UCI engine by Jon Dart;
  Windows / Linux / macOS release assets (Linux tar.gz; Intel + ARM dmg;
  32/64-bit Windows exe, ~29 MB each).
- **License:** MIT per the official license page and the LICENSE file,
  which covers the `src`, `book`, `doc`, `prj`, `tests`, and `network`
  directories (1994–2026). Carve-outs observed in the repo: GUI-related
  pieces (lunasvg — MIT; SVG piece art — MIT; chess-openings data — CC0).
  **Nalimov egtb files are not distributed in the source repo.**
- Strength: long-standing CCRL-listed engine; exact current CCRL rating
  **must be recorded at P6 from ccrl.com** — not asserted from memory here.
- UCI options relevant to difficulty: `Skill Level`, `Threads`, hash,
  per-move time controls — all runtime-configurable.

## Execution-mode evaluation

| Mode | Verdict |
|---|---|
| **1. Separate server-side process** | **Recommended for MVP.** No binary distributed to browsers; centralized upgrades; engine pool shared across games; difficulty per game via UCI options; crash isolation via supervision (kill/restart); server runs Linux (asset verified). Cost: one engine process per concurrent AI game (memory ~configurable hash; CPU capped by `Threads`) and network dependency for online AI play. |
| 2. Native desktop engine process | Viable later (desktop app spawns local Arasan for offline play). Deferred: process plumbing in the desktop shell + per-OS binary packaging. Not an MVP need. |
| 3. WebAssembly | **Not assumed feasible.** Arasan ships no emscripten/wasm build; porting a large C++ engine to wasm32 is a research project. (wasmtime/WASI execution of the native binary is theoretically conceivable — unproven, excluded.) Do not claim native binaries run in a browser. |
| 4. Remote engine service | Scaling evolution of mode 1 (dedicated analysis hosts, UCI over a socket/queue). The `Engine` trait is transport-agnostic, so this is a redeployment, not a redesign. Later phase. |

## Server-only option analysis

Chosen initially: **yes, server-only**, because:

- No engine binary in any client bundle; browser clients are unchanged.
- Upgrades/tuning centralized; difficulty configurable per user/game.
- Workload isolation: engine pool separate from Dioxus/game tasks;
  supervision (timeouts, recycling) lives in `game-server`.
- Latency: AI move latency = engine think time + WS delivery; fine for
  casual play.
- Limitations accepted: **AI play requires network** (no offline AI on
  desktop/mobile until mode 2 lands); server CPU scales with concurrent AI
  games (pool caps + queueing documented at P6).

**Licensing note (server-only ≠ license-free):** MIT obligations (retain
copyright + license text) apply when we *distribute* Arasan binaries with
the product (server images, desktop bundles) — not merely when a third
party runs their own Arasan. Server-only deployment still triggers the
trivial MIT notice duty if we ship the binary. General point, recorded for
future engines: **running an engine on our server does not by itself remove
distribution obligations** when the binary is part of our product/
deployment. Had the engine been GPL (e.g., Stockfish), the trigger would
still be **distribution** of our binaries/images — GPL-3 has no network
clause, so engine use behind our own API is not itself a disclosure
obligation (that would be an AGPL §13 trigger, and Stockfish is not AGPL) —
but we distribute the server, so the obligation attaches anyway. Server-
only is an operational choice, not a license escape hatch; Stockfish's
strength-vs-GPL trade-off is exactly what the owner weighs here.

**Bundled assets require independent verification:** Arasan ships a neural
network (`network/`) and an opening book (`book/`) next to the binary. The
LICENSE text claims MIT over those directories, but a permissive engine
license does not automatically cover third-party assets bundled alongside
it — **every asset (net files, book data, any endgame tablebases added
later) is verified individually at P6** before vendoring, and the license
texts are archived with the binary.

## Alternatives considered

| Engine | License | Verdict |
|---|---|---|
| **Arasan 26.1** | MIT | **Chosen.** Permissive, UCI, all-target assets, tunable difficulty, opening book + eval nets included |
| Stockfish | **GPL-3.0-or-later** | Strongest per MB, but GPL — same license question as shakmaty; would force a GPL distribution posture. Fallback only if the owner accepts GPL |
| Viridithas (Rust) | GPL-3.0 | Rust-native but GPL + younger track record |
| RubiChess | GPL-3.0 | Weaker; GPL |
| Small Rust UCI projects (+ `uci` crate 0.2.3, MIT) | varies | Chosen-not: small/experimental projects selected for language convenience rather than strength/maturity (explicitly per the review instruction) |

## Decision (proposed)

**Arasan 26.1 as a supervised server-side UCI child process**, behind the
project-owned `Engine` abstraction in `game-server::ai-opponent`, pending
owner approval. P6 gates: Linux binary runs on the target host, UCI
`go`/`setoption`/`ucinewgame` verified end-to-end, license text archived
with the vendored binary, CCRL rating recorded, resource profile measured
(RAM/CPU per concurrent game).

## Consequences

- AI is optional: `chess-core`, `chess-models`, and human-vs-human play
  have zero engine dependency (feature-gated module).
- Difficulty = UCI options mapping in `EngineDifficulty`; time limits via
  `EngineConfig`.
- Engine crashes/timeouts recycle without corrupting games (AI moves enter
  the normal command pipeline; illegal suggestion ⇒ logged internal error +
  recycle).
- If mode 2 (desktop offline AI) is ever wanted, the same trait gains a
  local-process impl.