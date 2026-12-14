//! Build script for `chess-protocol`.
//!
//! Generated code is **committed** at `src/gen/` — consumers do not need
//! `protoc`. This script regenerates only when `PROTOC_REGENERATE=1` is set.

fn main() {
    if std::env::var("PROTOC_REGENERATE").is_err() {
        return;
    }

    let protoc = std::env::var("PROTOC").unwrap_or_else(|_| "protoc".to_string());

    let output = std::process::Command::new(&protoc)
        .arg("--version")
        .output()
        .unwrap_or_else(|e| panic!("failed to run {protoc}: {e}"));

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
