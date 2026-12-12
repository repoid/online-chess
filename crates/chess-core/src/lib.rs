//! Chess core library - project-owned facade over an internal rules engine.
//!
//! This crate provides a project-owned API for chess rules, ensuring
//! architectural independence and a stable interface for the rest of the
//! project. No public type, field, function signature, constructor, or
//! conversion trait in this crate exposes the internal engine's types:
//! all conversions to and from the internal representation are crate-private
//! (see the private `convert` module).
//!
//! Standard chess only: castling is exposed as kingside/queenside rights.
//! Chess960 / Shredder-FEN castling is not supported or implied.
//!
//! The uncapped halfmove clock is owned by [`ChessBoard`], so FEN values
//! greater than 100 round-trip even though the internal engine caps its
//! own counter at 100 for move generation.

mod board;
mod chess_move;
mod color;
mod convert;
mod error;
mod game;
mod history;
mod piece;
mod square;
mod status;

pub use board::{ChessBoard, ChessCastleRights};
pub use chess_move::ChessMove;
pub use color::ChessColor;
pub use error::{ChessError, ChessResult};
pub use game::GameState;
pub use history::{GameHistory, RepetitionKey};
pub use piece::{ChessPiece, PromotionPiece};
pub use square::ChessSquare;
pub use status::PositionStatus;

/// Module documenting repetition and draw rule responsibilities.
///
/// This module documents the division of responsibilities between the
/// internal move-generation engine and this project-owned facade for draw
/// rule implementation. The draw-claim layer is built in later Phase 1
/// milestones (claim evaluation/apply, automatic fivefold/75-move
/// draws); repetition identity and history tracking are implemented by
/// [`RepetitionKey`] / [`GameHistory`].
///
/// ## Capability Matrix
///
/// | Capability | Internal engine | chess-core (project-owned) | Notes |
/// |---|---|---|---|
/// | Position equality (`same_position`) | ✅ | ✅ `ChessBoard::same_position`, via [`RepetitionKey`] | FIDE repetition identity; ignores counters |
/// | Repetition history tracking | ❌ | ✅ [`GameHistory`] | Per-ply `RepetitionKey` snapshots and occurrence counts; seeded-differentially cross-checked against the engine identity in tests |
/// | Threefold repetition claim | ❌ | 🔄 Planned | Claimable only (M3) |
/// | Fivefold repetition (automatic) | ❌ | 🔄 Planned | Automatic at 5 occurrences (M3) |
/// | Fifty-move rule claim | ❌ | 🔄 Planned | Claimable at halfmove clock ≥ 100 (M3) |
/// | Seventy-five-move rule (automatic) | ❌ | 🔄 Planned | Automatic at 150; mate takes precedence (M3) |
/// | Dead position detection | ❌ | 🔄 Planned, limited scope | Only K–K, K+B–K, K+N–K, K+B–K+B (same bishop color). **This is not complete detection of all FIDE dead positions**; other dead material (e.g. opposite-color bishops) is deliberately not auto-drawn in Phase 1. |
/// | Move generation & legality | ✅ | ✅ Facade | Complete via internal engine |
/// | FEN parsing/serialization | ✅ | ✅ Facade, project-owned counters | Halfmove values >100 round-trip |
/// | Check/checkmate/stalemate | ✅ (via engine primitives) | ✅ `PositionStatus` | Computed project-side; checkmate winner is the side not to move |
///
/// ## Design Principle
///
/// The internal engine provides move generation primitives. Chess-core
/// provides the policy (history management, claim evaluation, automatic
/// detection), so draw-rule logic survives replacing the engine.
pub mod draw_rules {
    // Documentation-only module; implementation lands in later milestones.
}
