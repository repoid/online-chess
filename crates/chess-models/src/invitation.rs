//! Single-use game-join secret (§9.6).

use serde::{Deserialize, Serialize};

/// A high-entropy, single-use invitation token (§9.6; owner-approved
/// decision #5).
///
/// - Issued **exactly once**, in the `CreateGame` `CommandAck`, to the
///   creator only; never included in snapshots, `GameEvent`s, lobby
///   listings, or logs.
/// - The inner value is **private** and `Debug` is **redacted**, so the
///   secret cannot leak through logs or derived output (including derived
///   `Debug` of containers such as [Command](crate::Command)).
/// - Issuance (CSPRNG, ≥ 128 bits), verification, single-use consumption,
///   and hash-only persistence are P3-M2/P3-M3 server logic — this type
///   is pure data with no issuance behavior.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct InvitationToken(String);

impl std::fmt::Debug for InvitationToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InvitationToken(<redacted>)")
    }
}

impl InvitationToken {
    /// Wraps a token string. Carries no issuance logic — see type docs.
    pub fn new(token: impl Into<String>) -> Self {
        Self(token.into())
    }

    /// The token string. Callers must never log it (§9.6).
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
