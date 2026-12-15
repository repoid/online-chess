//! Upgrade-time authentication seam (§9.1–§9.3, ADR-0009).
//!
//! The server verifies credentials **once at connection upgrade** and never
//! again per frame; the resulting [VerifiedPrincipal] is the sole identity
//! source for every command on that connection. This module defines the
//! transport-independent seam; the transport (P3-M4) maps connection errors
//! onto [AuthError].
//!
//! Scope note (§14A / review-notes round 30): only [SessionVerifier] is
//! implemented in P3-M2 — it is the one abstraction the in-memory registry
//! actually consumes. The broader `AuthProvider` abstraction of ADR-0009
//! (session stores, ticket exchange, revocation) has no consumer until P5
//! and is deliberately not invented here.

use std::future::Future;
use std::pin::Pin;
use std::time::SystemTime;

use chess_models::{GameId, PlayerId};

#[cfg(feature = "dev-auth")]
pub mod dev;

#[cfg(feature = "dev-auth")]
pub use dev::{InMemorySessionVerifier, SeededPlayer};

/// How the principal was authenticated (§9.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthMethod {
    Cookie,
    Ticket,
}

/// The authenticated identity of a connection (§9.2). Carries no secrets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedPrincipal {
    pub player_id: PlayerId,
    pub auth_method: AuthMethod,
    pub verified_at: SystemTime,
}

/// Credentials presented at upgrade time (§9.1–§9.2).
///
/// Deliberately **redacted** under `Debug`: these are secrets, and
/// [UpgradeRequest] holds them in an `Option` that must stay printable for
/// diagnostics. A derived impl would print the raw credential, so the impl
/// is written by hand and never reveals it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Credential {
    SessionCookie(String),
    Ticket(String),
}

impl std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Credential(<redacted>)")
    }
}

impl Credential {
    pub fn auth_method(&self) -> AuthMethod {
        match self {
            Credential::SessionCookie(_) => AuthMethod::Cookie,
            Credential::Ticket(_) => AuthMethod::Ticket,
        }
    }
}

/// A connection-upgrade request (§9.2 projection).
#[derive(Debug, Clone)]
pub struct UpgradeRequest {
    /// Absent when the client presented no credentials at all; the verifier
    /// then answers [AuthFailureReason::MissingCredential].
    pub credential: Option<Credential>,
    /// Optional game the client wants to rejoin after a reconnect (§9.2);
    /// used for connection routing, never for authorization.
    pub game_id_hint: Option<GameId>,
}

/// Why verification failed. The transport maps these onto `Error`s; the
/// reasons are deliberately coarse (§9.2: clients must not learn more).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthFailureReason {
    MissingCredential,
    InvalidCredential,
    ExpiredCredential,
    Internal,
}

/// A failed upgrade (§10 `UNAUTHENTICATED/upgrade_rejected` at the wire).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthError {
    pub reason: AuthFailureReason,
}

/// Verifies upgrade credentials and yields the connection's principal.
///
/// Implementations must be safe to share across threads. The boxed future
/// keeps the trait object-safe while allowing async verifiers (a database
/// or cookie service lookup) without forcing one on the in-memory case.
pub trait SessionVerifier: Send + Sync {
    fn verify<'a>(
        &'a self,
        request: &'a UpgradeRequest,
    ) -> Pin<Box<dyn Future<Output = Result<VerifiedPrincipal, AuthError>> + Send + 'a>>;
}
