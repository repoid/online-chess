# ADR-0007 — Dioxus Version Strategy (0.7.1 vs 0.7.10)

- **Status:** Proposed (rev. 2 — resolves the pin-vs-range question and the
  workspace consistency story)
- **Date:** 2026-12-08

## Context

The workspace pins `dioxus = "0.7.1"` in `[workspace.dependencies]`; latest
stable is **0.7.10** (crates.io, 2026-07-30; same 0.7 minor line, bug-fix
releases; dioxus-server 0.7.10 published 2026-07-30 with the
`DioxusRouterExt` docs we rely on). There is **no `Cargo.lock`** — the
workspace has never been resolved, so nothing is actually pinned anywhere
yet. AGENTS.md forbids arbitrary upgrades.

## Semantics (stated precisely)

- `"0.7.1"` in Cargo is a **caret requirement**: `>=0.7.1, <0.8.0`. It is a
  *lower bound*, not a pin. Every fresh resolve could pick 0.7.10.
- **`Cargo.lock` is the pin**: it records the exact resolved version of
  every transitive dependency and makes builds reproducible. For
  applications/binaries the lockfile should be committed (this is an app
  workspace — all five packages produce binaries).
- Consistency across the workspace comes from `[workspace.dependencies]`:
  platform crates declare `dioxus = { workspace = true }`, so one manifest
  entry governs every crate. (Verified pattern: the template's platform
  crates already reference workspace deps.)

## Options

**A. Keep `"0.7.1"` bound, resolve, commit lock.** Lock captures whatever
is newest compatible at Phase 0 (likely 0.7.10 anyway).

**B. Bump the bound to `"0.7.10"` in Phase 0, resolve, commit lock.**
Explicit, deliberate, same-minor bug-fix line; the bump is the *justified
upgrade* AGENTS.md allows, made at the cheapest possible moment (zero
application code, empty lockfile).

**C. Widen to `"0.7"` and float.** Rejected: a floating bound adds nothing
once the lock is committed and weakens the lower-bound guarantee.

## Decision

**Option B** (fallback A if the Phase 0 build shows 0.7.10-specific breakage
in the template — recorded as a reopen condition):

1. `dioxus = "0.7.10"` in `[workspace.dependencies]` (manifest edit in P0 —
   the only dependency change P0 makes).
2. First full workspace resolve → commit `Cargo.lock`.
3. All Dioxus-family crates (dioxus, dioxus-fullstack, dioxus-router, …)
   resolve as one family through the `dioxus` crate's own versioned deps —
   we do **not** list them individually, avoiding family skew.
4. Future upgrades: deliberate, per-AGENTS.md, with the lock diff as the
   review artifact.

## Consequences

- Reproducible builds from P0 on; CI can cache on the lockfile.
- `dx` CLI version is recorded in P0 notes (CLI and library versions are
  compatible within 0.7.x per Dioxus policy — **verify** the exact CLI used
  in P0; not assumed).
- Risk: 0.7.10 behavior deltas vs 0.7.1 docs — mitigated because the
  integration evidence (ADR-0001/0005) was gathered from 0.7.1 *source* and
  0.7.10 docs; S-S1 spike in P0 re-validates on the resolved version.