//! Client commands (§4.2, §8.1).

use serde::{Deserialize, Serialize};

use crate::game::Color;
use crate::id::{CommandId, GameId, GameVersion};
use crate::invitation::InvitationToken;

/// Draw rule a player may claim (§5.6). The snapshot's
/// [ClaimableDraws](crate::ClaimableDraws) flags say *which* rules are
/// claimable at a given version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawRule {
    ThreefoldRepetition,
    FiftyMove,
}

/// The client commands of §4.2 (twelve with the §14A D-1 `CancelGame`
/// addition).
///
/// The **wire** representation is the Protobuf `ClientMessage` in
/// `chess-protocol`; conversions live in `game-server`. Serde is
/// deliberately **not** implemented on `Command`: it embeds the
/// [InvitationToken](crate::InvitationToken) secret in `JoinGame`, and the
/// transport is Protobuf — JSON round-trip behavior is not worth exposing
/// the secret through ordinary application-domain serialization.
/// [DrawRule](crate::DrawRule) keeps Serde (no secret; §4.2 payload).
///
/// Every mutating command carries `command_id` + `expected_version`
/// (§4.2 rule); `CreateGame` is the sole exception (no game exists yet).
/// `RequestSync` and `Ping` are non-mutating: no `command_id`, no
/// `expected_version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Creates a game. `color` is the creator's choice; an omitted color
    /// means White (owner-approved decision #4, §4.2/§14). Its `CommandAck`
    /// returns the new `game_id` and the single-use `invitation_token`
    /// (§9.6), delivered exactly once to the creator.
    CreateGame { color: Color, command_id: CommandId },
    /// Joins with a single-use invitation token (§9.6). Mutating (§8.2
    /// steps 2/11), so it carries `command_id` + `expected_version` like
    /// every other mutating command; the §4.2 sketch line is abbreviated
    /// (see crate docs). Invalid, consumed, or wrong-game tokens all fail
    /// identically with `NOT_AUTHORIZED` / `invalid_invitation`.
    JoinGame {
        game_id: GameId,
        invitation_token: InvitationToken,
        command_id: CommandId,
        expected_version: GameVersion,
    },
    /// Starts the game once both seats are filled (§5.1).
    StartGame {
        game_id: GameId,
        command_id: CommandId,
        expected_version: GameVersion,
    },
    /// Submits a move intent as a UCI string (e.g. `e2e4`, `e7e8q`); the
    /// server validates and translates via chess-core (§4.2). Clients
    /// never submit board state.
    MakeMove {
        game_id: GameId,
        command_id: CommandId,
        expected_version: GameVersion,
        uci: String,
    },
    /// Claims a draw under a claimable rule (§5.6). An inadmissible claim
    /// is a processed command with a negative evaluation
    /// (`DrawClaimResult { granted: false, reason }`), not an error.
    ClaimDraw {
        game_id: GameId,
        command_id: CommandId,
        expected_version: GameVersion,
        rule: DrawRule,
    },
    /// Offers a draw to the opponent (§5.5).
    OfferDraw {
        game_id: GameId,
        command_id: CommandId,
        expected_version: GameVersion,
    },
    /// Cancels the caller's own pending draw offer (§5.5).
    CancelDrawOffer {
        game_id: GameId,
        command_id: CommandId,
        expected_version: GameVersion,
    },
    /// Responds to the opponent's pending draw offer (§5.5).
    RespondDrawOffer {
        game_id: GameId,
        command_id: CommandId,
        expected_version: GameVersion,
        accept: bool,
    },
    /// Resigns; the game ends `Finished` with the opponent's win (§5.3).
    Resign {
        game_id: GameId,
        command_id: CommandId,
        expected_version: GameVersion,
    },
    /// Cancels a game that has not yet started (§14A D-1, §5.1:
    /// `WaitingForPlayers` or `Ready`); the game ends `Finished` with
    /// `result = cancelled`. The creator is the intended caller, but
    /// cancellation is not seat-restricted beyond the seat-membership
    /// check of §8.2 step 6.
    CancelGame {
        game_id: GameId,
        command_id: CommandId,
        expected_version: GameVersion,
    },
    /// Requests a snapshot from `since_version`; `0` requests a full
    /// snapshot (§6.2). Non-mutating: never advances the version.
    RequestSync {
        game_id: GameId,
        since_version: GameVersion,
    },
    /// Keep-alive; non-mutating (§4.2).
    Ping,
}
