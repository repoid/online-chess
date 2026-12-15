//! Protobuf wire-format definitions for the online-chess multiplayer
//! protocol (`chess.v1`).
//!
//! Generated Rust types live in [`v1`] (committed at `src/gen/`). The
//! `.proto` source is [`proto/chess/v1/chess.proto`](../proto/chess/v1/chess.proto).
//!
//! # Versioning (§4.6)
//!
//! ```
//! assert_eq!(chess_protocol::PROTOCOL_MAJOR, 1);
//! assert_eq!(chess_protocol::PROTOCOL_MINOR, 1);
//! ```
//!
//! # Regeneration
//!
//! Generated code is committed. To regenerate:
//!
//! ```sh
//! PROTOC=/path/to/protoc-37.0/bin/protoc PROTOC_REGENERATE=1 cargo build -p chess-protocol
//! ```
//!
//! The build script verifies `protoc --version` equals `libprotoc 37.0`
//! before running `prost-build`. See `docs/protobuf-build.md` for full
//! setup instructions.

/// The `chess.v1` generated wire types (re-exported so consumers can
/// `use chess_protocol::v1::ServerMessage` without knowing the file layout).
#[path = "gen/chess.v1.rs"]
pub mod v1;

pub use v1::*;

/// Protocol major version (§4.6, §12). A major mismatch is a hard error
/// (`PROTOCOL_VERSION_UNSUPPORTED` / `major_mismatch`).
pub const PROTOCOL_MAJOR: u32 = 1;

/// Protocol minor version (§4.6). A minor mismatch is informational:
/// older minor accepts newer minor features; newer minor accepts older
/// minor as a strict subset.
///
/// 1: P3-M2 additions — `CancelGame`, `CommandAccepted` ack, ack
/// `command_id`/`version` fields, lifecycle `GameEvent` envelope +
/// variants.
pub const PROTOCOL_MINOR: u32 = 1;
