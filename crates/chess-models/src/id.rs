//! Identifier newtypes (§2: pure application-domain types).

use uuid::Uuid;

/// Stable game identifier (UUID). The lookup key for a game — **not** a
/// join secret; that is [InvitationToken](crate::InvitationToken) (§9.6).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub struct GameId(pub Uuid);

/// Authenticated player identifier (UUID). Seats bind a `PlayerId` to a
/// [Color](crate::Color) (§5.2).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub struct PlayerId(pub Uuid);

/// Client-generated idempotency key: unique per player per game (§4.2,
/// §8.2). Echoed on command acks and events; the server stores it for
/// duplicate detection (§8.2 step 2).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub struct CommandId(pub Uuid);

/// The single monotonic game version: `u64`, starting at 0 at creation,
/// incremented by exactly 1 per accepted state-changing command (§6.1).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub struct GameVersion(pub u64);
