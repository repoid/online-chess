# ADR-0002 — Chess Rules and Move-Generation Library

- **Status:** **Approved — 2026-12-12** (explicit project-owner approval)
- **Approved library:** `cozy-chess 0.3.4`
- **Approved license:** MIT
- **Architectural boundary:** `cozy-chess` must remain behind the project-owned `chess-core` facade.
- **Date:** 2026-12-08 (rev. 2 after architecture review; approval recorded 2026-12-12)
- **Supersedes:** the earlier "0002-chess-engine" proposal (shakmaty), which
  conflated the rules library with the AI engine and did not surface the
  GPL question. The AI engine is now a separate decision: **ADR-0008**.

## Context

`chess-core` needs a Rust rules/move-generation backend behind the
project-owned facade (overview.md §3). Two constraints from the review:

1. The project owner has **not** approved GPL licensing — the previous
   shakmaty recommendation assumed it.
2. An MIT license alone does not establish technical suitability.

Verified facts (2026-12-08, sources: crates.io API, docs.rs, GitHub,
chessprogramming.org):

| Library | Version | License | Last activity | Notes |
|---|---|---|---|---|
| **cozy-chess** | 0.3.4 | **MIT** | crate published 2024; repo last commit 2024-04-05 (**dormant ~2.7 y**) | `no_std`, magic bitboards, Chess960/DFRC, competitive perft-oriented design, typed API, perft example included; v0.3.3 changelog records a "checkmate takes precedence over 50-move rule" fix |
| shakmaty | 0.30.3 | **GPL-3.0-or-later** | 2026-11-19 (active) | Niklas Fiekas / Lichess; most complete: FEN, SAN, UCI, Zobrist, bitboards, position API; PGN only via experimental `pgn-reader`; all Lichess variants use it |
| chess (jordanbray) | 3.2.0 | MIT | **stale since ~2021** | SAN/PGN/FEN present; slow movegen era; no Chess960 |
| legal_chess | 0.6.x | MIT | stale since ~2020 | zero-allocation claim, no active maintenance signal |
| pleco | 0.5.x | MIT/Apache-2.0 | stale since ~2019 | older API style |

(Perft reference values and the Kiwipete FEN used below:
chessprogramming.org "Perft" page, CC BY-SA 3.0.)

## Evaluation

| Criterion | cozy-chess | shakmaty | chess | legal_chess / pleco |
|---|---|---|---|---|
| Correctness evidence | perft example; Lichess-adjacent author; changelog bug-fix discipline; **verify: full perft suite d1–7 both positions through our facade (S-S2, P1)** | battle-tested (Lichess) | tested but dated | thin evidence |
| Maintenance | **weak** (dormant since 2024-04) | strong | weak | weak |
| Movegen performance | designed for it (magic bitboards, `no_std`) | fast (bitboards) | slower | middling |
| Chess960 | **yes (incl. DFRC)** | yes | no | no |
| Typed API quality | strong (Rust-idiomatic enums) | strong but `Cow`-heavy ergonomics | ok | ok |
| Serialization (FEN/SAN/PGN) | **S — verify surface**; if FEN/SAN absent or thin, facade implements them over movegen+history (P1 scope) | all (PGN experimental) | all | FEN/SAN; PGN varies |
| WASM | pure Rust, no C deps, `no_std` ⇒ expected fine **(S — S-S2 compiles it for wasm32)** | pure Rust, fine | fine | fine |
| Server + desktop | fine (same crate) | fine | fine | fine |
| License | MIT | **GPL-3.0-or-later** | MIT | MIT |
| Dependency licensing | none notable (verify tree in P1) | none notable | none notable | none notable |

**cozy-chess risks (recorded honestly):** dormancy (~2.7 years without
commits) means no upstream fixes if our perft suite finds a bug — we would
patch/fork; its serialization surface is less verified than shakmaty's;
smaller community. **shakmaty licensing risk (stated precisely):**
GPL-3.0-or-later obligations attach when a **combined work is
distributed**. A rules library statically linked into our client/server
binaries is ordinarily treated as part of a combined work with them (the
standard conservative reading — this is engineering documentation, not
legal advice), so the practical trigger is *distribution*: the WASM client
bundle, desktop bundles, and server images we ship. Note what that does
**not** mean: GPL-3 has **no network clause** — running shakmaty purely
server-side, behind our own API, is not AGPL-style network use and creates
no disclosure obligation by itself (an AGPL §13 trigger would apply only to
AGPL-licensed code). Because we *do* distribute client bundles and server
images, the conservative combined-work reading is the one that bites.
Precedent exists (Lichess is GPL), but only the project owner can accept
it.

## Decision (approved)

**cozy-chess 0.3.4 behind the `chess-core` facade**, with the S-S2/P1 verification gate:

- S-S2 (P0): compiles for `wasm32-unknown-unknown` and passes startpos
  perft d4 through the facade.
- P1: full conformance — startpos perft d1–5 (20 / 400 / 8,902 / 197,281 /
  4,865,609), Kiwipete d1–4 (48 / 2,039 / 97,862 / 4,085,603; d5
  193,690,690 optional) with FEN
  `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1`,
  plus castling/ep/promotion/repetition (incl. repetition-identity:
  normalized `RepetitionKey`, castling-availability and
  legal-en-passant-availability cases — multiplayer.md §5.7)/
  75-move-mate-precedence suites.
  Any gap ⇒ facade implements it; any perft failure ⇒ decision reopens
  (fallback: shakmaty with owner's explicit GPL acceptance, or `chess`).

**Why the facade makes this low-regret:** all consumers (models,
game-server, UI) depend on `chess-core` types only; a backend swap is a
contained change validated by the same conformance suite. The suite is the
contract, not the library.

## Consequences

- License: MIT — retain copyright notice in third-party notices (trivial).
- Chess960 support comes free (facade exposes standard chess first; 960 is
  a later feature, no API change).
- `no_std` compatible ⇒ wasm32-unknown-unknown and future embedded surface.
- PGN/SAN gaps (if confirmed in P1) become facade work, budgeted in P1.
- Dormancy accepted with the reopen condition above.