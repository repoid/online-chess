//! The publish path (§8.8 step 13, §6.4).
//!
//! The registry publishes **only after** the state transition is committed
//! ("durable before visible"); in P3-M2 "committed" means the in-memory
//! transition. Per-connection fan-out and any pub/sub relay arrive with the
//! transport (P3-M4) and future scaling (§11.2) — the registry never talks
//! to connections directly.

use chess_models::GameEventEnvelope;
use chess_models::GameSnapshot;

/// A committed state change to publish.
pub enum Publication {
    /// A lifecycle/turn event envelope (§4.4): `game_id` and `version` live
    /// in the envelope, never in the payload.
    Event(GameEventEnvelope),
    /// The post-transition snapshot, published alongside terminal and
    /// version-advancing transitions (§8.8 step 13).
    Snapshot(GameSnapshot),
}

/// Sink for committed publications. Implementations must be cheap and
/// non-blocking from the registry's perspective.
pub trait EventPublisher: Send + Sync {
    fn publish(&self, publication: Publication);
}
