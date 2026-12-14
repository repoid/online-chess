//! Build script for `chess-protocol`.
//!
//! Generated code is **committed** at `src/gen/` — consumers do not need
//! `protoc`. This script regenerates only when `PROTOC_REGENERATE=1` is
//! set (exact match; any other value or absence is a normal build).
//!
//! Rerun directives: `PROTOC_REGENERATE` and `PROTOC` environment
//! variables, plus the `.proto` source file. A plain `cargo build`
//! (no env changes, untouched proto) does not rerun this script;
//! flipping `PROTOC_REGENERATE` on, or editing the proto, does —
//! without `cargo clean`.

fn main() {
    println!("cargo:rerun-if-env-changed=PROTOC_REGENERATE");
    println!("cargo:rerun-if-env-changed=PROTOC");
    println!("cargo:rerun-if-changed=proto/chess/v1/chess.proto");

    let regenerate = std::env::var("PROTOC_REGENERATE");
    if regenerate.as_deref().unwrap_or_default() != "1" {
        return;
    }

    let protoc = std::env::var("PROTOC").unwrap_or_else(|_| "protoc".to_string());

    let output = std::process::Command::new(&protoc)
        .arg("--version")
        .output()
        .unwrap_or_else(|e| panic!("failed to run {protoc}: {e}"));
    if !output.status.success() {
        panic!(
            "protoc ({protoc}) exited with {}:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let version = String::from_utf8_lossy(&output.stdout);
    // protoc prints "libprotoc 37.0"
    let version_str = version.trim();
    if version_str != "libprotoc 37.0" {
        panic!(
            "expected protoc 37.0, got {version_str:?} \
             (set PROTOC=/path/to/protoc-37.0/bin/protoc)"
        );
    }

    prost_build::Config::new()
        .out_dir("src/gen")
        .compile_protos(&["proto/chess/v1/chess.proto"], &["proto"])
        .expect("prost-build failed");
}
