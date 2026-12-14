//! Compile-fail fixture: `Command` implements no `serde::Serialize`.
//!
//! Expected diagnostic: the missing `Serialize` trait bound on the
//! `serde_json::to_string` call (E0277). This is the security regression
//! fixture for the invitation-token serialization rule (§9.6): `Command`
//! embeds the secret in `JoinGame`, so it must not be serializable
//! either. If `Command` ever regains a `Serialize` impl, this fixture
//! compiles and the trybuild harness fails.

fn main() {
    use chess_models::{Command, GameId, GameVersion, InvitationToken};
    use uuid::Uuid;

    let cmd = Command::JoinGame {
        game_id: GameId(Uuid::from_u128(1)),
        invitation_token: InvitationToken::new("super-secret-token"),
        command_id: chess_models::CommandId(Uuid::from_u128(2)),
        expected_version: GameVersion(0),
    };
    let _json = serde_json::to_string(&cmd).unwrap();
}
