//! Typed error constructors (§10).
//!
//! Every helper builds a [GameError] with the stable subcode string and the
//! §10 classification for its code. Human-readable wire messages are
//! generated at serialization time in `conv`, never here.

use chess_models::{ErrorClassification, ErrorCode, GameError, GameVersion};

pub fn unauthenticated() -> GameError {
    GameError {
        code: ErrorCode::Unauthenticated,
        subcode: Some("upgrade_rejected".into()),
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

pub fn not_authorized(subcode: &str) -> GameError {
    GameError {
        code: ErrorCode::NotAuthorized,
        subcode: Some(subcode.into()),
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

pub fn game_not_found() -> GameError {
    GameError {
        code: ErrorCode::GameNotFound,
        subcode: None,
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

pub fn game_full(subcode: &str) -> GameError {
    GameError {
        code: ErrorCode::GameFull,
        subcode: Some(subcode.into()),
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

pub fn seat_taken(subcode: &str) -> GameError {
    GameError {
        code: ErrorCode::SeatTaken,
        subcode: Some(subcode.into()),
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

/// `GAME_NOT_ACTIVE` (§10). Subcodes emitted by P3-M2: `not_started` (the
/// game has not reached the lifecycle state the command requires) or
/// `already_finished` (the game is terminal — §5.1 post-finish rejection,
/// which per §14A D-1 also covers commands against a *cancelled* game).
/// The third documented subcode, `cancelled`, is **reserved** (§10, §14A
/// D-1): no P3-M2 command emits it, and post-cancellation rejections use
/// `already_finished`.
pub fn game_not_active(subcode: Option<&str>) -> GameError {
    GameError {
        code: ErrorCode::GameNotActive,
        subcode: subcode.map(str::to_string),
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

pub fn not_your_turn() -> GameError {
    GameError {
        code: ErrorCode::NotYourTurn,
        subcode: Some("wrong_color".into()),
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

pub fn stale_version(current: GameVersion) -> GameError {
    GameError {
        code: ErrorCode::StaleVersion,
        subcode: Some("version_mismatch".into()),
        classification: ErrorClassification::RequiresSync,
        current_version: Some(current),
    }
}

pub fn illegal_move(subcode: &str) -> GameError {
    GameError {
        code: ErrorCode::IllegalMove,
        subcode: Some(subcode.into()),
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

pub fn duplicate_command(subcode: &str) -> GameError {
    GameError {
        code: ErrorCode::DuplicateCommand,
        subcode: Some(subcode.into()),
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

pub fn draw_offer_not_pending(subcode: &str) -> GameError {
    GameError {
        code: ErrorCode::DrawOfferNotPending,
        subcode: Some(subcode.into()),
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

pub fn invalid_command(subcode: &str) -> GameError {
    GameError {
        code: ErrorCode::InvalidCommand,
        subcode: Some(subcode.into()),
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

pub fn protocol_version_unsupported() -> GameError {
    GameError {
        code: ErrorCode::ProtocolVersionUnsupported,
        subcode: Some("major_mismatch".into()),
        classification: ErrorClassification::Terminal,
        current_version: None,
    }
}

pub fn internal() -> GameError {
    GameError {
        code: ErrorCode::InternalError,
        subcode: Some("internal".into()),
        classification: ErrorClassification::Retryable,
        current_version: None,
    }
}

/// `INTERNAL_ERROR` with the stable `persistence` subcode (§10, §7.2):
/// the §10 mapping of a repository persistence failure
/// ([repository::RepoError::Persistence]). Retryable, never a client
/// fault (§8.5).
pub fn persistence() -> GameError {
    GameError {
        code: ErrorCode::InternalError,
        subcode: Some("persistence".into()),
        classification: ErrorClassification::Retryable,
        current_version: None,
    }
}
