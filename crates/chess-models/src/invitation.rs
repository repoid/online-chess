//! Single-use game-join secret (§9.6).

/// A high-entropy, single-use invitation token (§9.6; owner-approved
/// decision #5).
///
/// - Issued **exactly once**, in the `CreateGame` `CommandAck`, to the
///   creator only; never included in snapshots, `GameEvent`s, lobby
///   listings, or logs.
/// - The inner value is **private**, `Debug` is **redacted**, and Serde is
///   **not implemented** — the secret cannot leak through logs, derived
///   output, or ordinary application-domain serialization (including
///   containers such as [Command](crate::Command), which also drops
///   Serde). The only way to read the token is the explicit [as_str]
///   accessor, used at the transport boundary to build the Protobuf
///   `JoinGame` message over the intended authenticated transport.
/// - Issuance (CSPRNG, ≥ 128 bits), verification, single-use consumption,
///   and hash-only persistence are P3-M2/P3-M3 server logic — this type
///   is pure data with no issuance behavior.
#[derive(Clone, PartialEq, Eq, Hash)]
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

    /// The token string. The **only** accessor of the secret; call it at
    /// the transport boundary (Protobuf conversion in `game-server`) and
    /// never log the result (§9.6).
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for InvitationToken {
    /// Redacted, like `Debug` — Display is equally easy to leak through
    /// error messages and `to_string()`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InvitationToken(<redacted>)")
    }
}
