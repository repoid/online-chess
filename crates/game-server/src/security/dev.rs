//! In-memory session verifier with seeded test players (§9.3).
//!
//! **Development and test only** — gated behind the `dev-auth` feature and
//! never enabled in production builds. Credentials are seeded up front; an
//! unknown credential fails with [AuthFailureReason::InvalidCredential].

use std::collections::HashMap;
use std::future::{ready, Future};
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use chess_models::PlayerId;

use super::{
    AuthError, AuthFailureReason, Credential, SessionVerifier, UpgradeRequest, VerifiedPrincipal,
};

/// A seeded credential → player mapping.
pub struct SeededPlayer {
    pub credential: Credential,
    pub player_id: PlayerId,
}

/// An in-memory [SessionVerifier] holding a fixed credential table.
pub struct InMemorySessionVerifier {
    seeds: Mutex<HashMap<Credential, PlayerId>>,
}

impl InMemorySessionVerifier {
    pub fn new(seeds: Vec<SeededPlayer>) -> Self {
        Self {
            seeds: Mutex::new(
                seeds
                    .into_iter()
                    .map(|s| (s.credential, s.player_id))
                    .collect(),
            ),
        }
    }

    pub fn seed(&self, credential: Credential, player_id: PlayerId) {
        self.seeds().insert(credential, player_id);
    }

    fn seeds(&self) -> MutexGuard<'_, HashMap<Credential, PlayerId>> {
        // The map only ever holds (credential, player id) pairs and a panic
        // mid-insert cannot corrupt it, so poisoning is ignored here.
        self.seeds.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SessionVerifier for InMemorySessionVerifier {
    fn verify<'a>(
        &'a self,
        request: &'a UpgradeRequest,
    ) -> Pin<Box<dyn Future<Output = Result<VerifiedPrincipal, AuthError>> + Send + 'a>> {
        let result = match &request.credential {
            None => Err(AuthError {
                reason: AuthFailureReason::MissingCredential,
            }),
            Some(credential) => {
                let found = self.seeds().get(credential).copied();
                match found {
                    Some(player_id) => Ok(VerifiedPrincipal {
                        player_id,
                        auth_method: credential.auth_method(),
                        verified_at: SystemTime::now(),
                    }),
                    None => Err(AuthError {
                        reason: AuthFailureReason::InvalidCredential,
                    }),
                }
            }
        };
        Box::pin(ready(result))
    }
}

#[cfg(test)]
mod tests {
    use chess_models::PlayerId;
    use uuid::Uuid;

    use super::*;
    use crate::security::AuthMethod;

    fn alice() -> PlayerId {
        PlayerId(Uuid::from_u128(1))
    }

    fn cookie(value: &str) -> Credential {
        Credential::SessionCookie(value.to_string())
    }

    #[test]
    fn known_credential_verifies() {
        let verifier = InMemorySessionVerifier::new(vec![SeededPlayer {
            credential: cookie("alice-cookie"),
            player_id: alice(),
        }]);
        let request = UpgradeRequest {
            credential: Some(cookie("alice-cookie")),
            game_id_hint: None,
        };
        let principal = futures::executor::block_on(verifier.verify(&request)).expect("known");
        assert_eq!(principal.player_id, alice());
        assert_eq!(principal.auth_method, AuthMethod::Cookie);
    }

    #[test]
    fn unknown_credential_is_invalid() {
        let verifier = InMemorySessionVerifier::new(vec![]);
        let request = UpgradeRequest {
            credential: Some(cookie("eve-cookie")),
            game_id_hint: None,
        };
        let err = futures::executor::block_on(verifier.verify(&request)).expect_err("unknown");
        assert_eq!(err.reason, AuthFailureReason::InvalidCredential);
    }

    #[test]
    fn absent_credential_is_missing() {
        let verifier = InMemorySessionVerifier::new(vec![]);
        let request = UpgradeRequest {
            credential: None,
            game_id_hint: None,
        };
        let err = futures::executor::block_on(verifier.verify(&request)).expect_err("absent");
        assert_eq!(err.reason, AuthFailureReason::MissingCredential);
    }

    #[test]
    fn seed_after_construction() {
        let verifier = InMemorySessionVerifier::new(vec![]);
        verifier.seed(cookie("late"), alice());
        let request = UpgradeRequest {
            credential: Some(cookie("late")),
            game_id_hint: None,
        };
        let principal = futures::executor::block_on(verifier.verify(&request)).expect("seeded");
        assert_eq!(principal.player_id, alice());
    }
}
