//! Compile-fail fixture: `InvitationToken` implements no `serde::Serialize`.
//!
//! Expected diagnostic: the missing `Serialize` trait bound on the
//! `serde_json::to_string` call (E0277). This is the security regression
//! fixture for the invitation-token serialization rule (§9.6): if
//! `InvitationToken` ever regains a `Serialize` impl, this fixture
//! compiles and the trybuild harness fails.

fn main() {
    use chess_models::InvitationToken;

    let token = InvitationToken::new("super-secret-token");
    let _json = serde_json::to_string(&token).unwrap();
}
