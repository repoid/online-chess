//! Connection-session state and frame inputs/outputs.
//!
//! A [ConnectionSession] is the per-connection state the registry operates
//! on: the authenticated [VerifiedPrincipal] and this connection's outbox.
//! Per-connection fan-out and socket writing belong to the transport (P3-M4);
//! here the outbox is simply drained by the caller.

use chess_models::GameError;
use chess_protocol::v1::{ClientMessage, ServerMessage};

use crate::security::VerifiedPrincipal;

/// One inbound frame. [FrameInput::Undecodable] covers a frame that fails
/// Protobuf decoding: the connection closes with **no** `Error` message
/// (§4.4).
pub enum FrameInput {
    Decodable(ClientMessage),
    Undecodable,
}

/// What the registry tells the transport to do after handling a frame.
///
/// * [FrameOutcome::Continued] — the connection stays open; everything the
///   registry wants said is already in the session outbox.
/// * [FrameOutcome::Close] — close the connection. `Some(err)` means an
///   `Error` was already queued (protocol-version rejection); `None` means
///   close silently (undecodable first frame).
pub enum FrameOutcome {
    Continued,
    Close(Option<GameError>),
}

/// Per-connection state: identity + outbox (§9.2).
pub struct ConnectionSession {
    connection_id: String,
    principal: VerifiedPrincipal,
    outbox: Vec<ServerMessage>,
}

impl ConnectionSession {
    pub fn new(connection_id: String, principal: VerifiedPrincipal) -> Self {
        Self {
            connection_id,
            principal,
            outbox: Vec::new(),
        }
    }

    pub fn connection_id(&self) -> &str {
        &self.connection_id
    }

    pub fn player_id(&self) -> chess_models::PlayerId {
        self.principal.player_id
    }

    pub fn principal(&self) -> VerifiedPrincipal {
        self.principal
    }

    pub(crate) fn push(&mut self, message: ServerMessage) {
        self.outbox.push(message);
    }

    /// Take everything queued for this connection (the transport's job in
    /// P3-M4 is to write and clear it).
    pub fn drain(&mut self) -> Vec<ServerMessage> {
        std::mem::take(&mut self.outbox)
    }

    pub fn has_pending(&self) -> bool {
        !self.outbox.is_empty()
    }
}
