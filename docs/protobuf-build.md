# Protobuf build documentation

The `chess-protocol` crate generates its Rust wire types from
`crates/chess-protocol/proto/chess/v1/chess.proto` with **`prost-build`**
in a `build.rs`. Normative sources: `multiplayer.md` rev. 6 §4.6
(Protobuf tooling decision; unchanged since rev. 5) and ADR-0003 rev. 3 / ADR-0006 rev. 4.

## Pinned protoc version

**Required `protoc`: `37.0`** (owner-approved decision #2 — pin the latest
stable `protoc` at P3-M1 start, recorded 2026-12-14).

- Download (linux x86_64):
  `https://github.com/protocolbuffers/protobuf/releases/download/v37.0/protoc-37.0-linux-x86_64.zip`
- SHA-256 of the zip:
  `afa8f4004b4c8f446c03359258f6819d57bf061e6a92d5d52b42949a28c6ba88`

`protoc` is **not vendored** and there is no `protoc-bin-vendored`
dependency (§4.6). The build script verifies `protoc --version` prints
exactly `libprotoc 37.0` before generating; a missing or wrong-version
compiler fails the build (and the CI protobuf-check job).

## Developer setup

1. Install `protoc` 37.0 (any platform; verify with
   `protoc --version` → `libprotoc 37.0`).
2. Point the build script at it (or put it on `PATH`):

   ```sh
   export PROTOC=/path/to/protoc-37.0/bin/protoc
   ```

3. Normal builds work with **no `protoc` at all** — generated code is
   committed (`crates/chess-protocol/src/gen/`) and the build script only
   regenerates when explicitly asked (§4.6: consumers without `protoc`
   build against checked-in code).

## Regenerating

```sh
PROTOC=/path/to/protoc-37.0/bin/protoc PROTOC_REGENERATE=1 cargo build -p chess-protocol
```

- `PROTOC_REGENERATE=1` is the gate (exact match; unset or any other value
  is a normal build): without it the build script is a no-op, so ordinary
  `cargo build`/`cargo test` never require `protoc`.
- Rerun directives: `cargo:rerun-if-env-changed` for `PROTOC_REGENERATE`
  and `PROTOC`, plus `cargo:rerun-if-changed` on
  `proto/chess/v1/chess.proto`. Flipping `PROTOC_REGENERATE`, changing
  `PROTOC`, or editing the proto reruns the build script without
  `cargo clean`; an untouched normal build does not rerun it.
- Regenerated output lands in `crates/chess-protocol/src/gen/`
  (`chess.v1.rs`) and must be **committed** together with any `.proto`
  change.

## CI protobuf-check job

`.github/workflows/ci.yml` runs a dedicated job that:

1. installs `protoc` 37.0 (sha256-verified),
2. runs the regeneration command above,
3. fails if `git diff --exit-code -- crates/chess-protocol/src/gen` shows
   a difference — i.e. the committed generated code is stale relative to
   the `.proto` source, or `protoc` is missing/wrong-version.

## Bumping the protoc version

1. Pick the latest stable release; record its `protoc-<version>` tag.
2. Update the version check in `crates/chess-protocol/build.rs`
   (`libprotoc <version>`), this document (version + SHA-256), and the CI
   workflow's protoc download.
3. Regenerate, inspect the diff (prost output should be stable across
   patch versions; review any structural changes), and commit the
   regenerated code together with the manifest/doc/workflow changes.