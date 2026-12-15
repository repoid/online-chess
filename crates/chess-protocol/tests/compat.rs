//! Compatibility-rule tests (§4.5, §12 row 1).
//!
//! - Unknown fields are ignored on both directions (Protobuf default).
//! - The envelope version representation matches the crate constants and
//!   a major mismatch is a hard error (negotiation logic itself lands in
//!   `game-server`, P3-M2).

use chess_protocol::v1::*;
use prost::Message;

#[test]
fn unknown_fields_are_ignored_client_to_server() {
    let msg = ClientMessage {
        protocol_version: Some(Version { major: 1, minor: 0 }),
        request_id: "r".into(),
        command: Some(client_message::Command::Ping(Ping {})),
    };
    let mut bytes = msg.encode_to_vec();
    // Append an unknown field 99, varint wire type: tag 99<<3|0 = 792
    // (varint 0x98 0x06), value 1.
    bytes.extend_from_slice(&[0x98, 0x06, 0x01]);

    let decoded =
        ClientMessage::decode(bytes.as_slice()).expect("decode with unknown field failed");
    assert_eq!(decoded, msg);
}

#[test]
fn unknown_fields_are_ignored_server_to_client() {
    let msg = ServerMessage {
        protocol_version: Some(Version { major: 1, minor: 0 }),
        request_id: String::new(),
        message: Some(server_message::Message::Pong(Pong {})),
    };
    let mut bytes = msg.encode_to_vec();
    bytes.extend_from_slice(&[0x98, 0x06, 0x01]);

    let decoded =
        ServerMessage::decode(bytes.as_slice()).expect("decode with unknown field failed");
    assert_eq!(decoded, msg);
}

#[test]
fn minor_version_skew_tolerated() {
    // A message carrying a newer minor version (additive fields the older
    // side ignores) decodes and preserves the envelope version.
    let msg = ServerMessage {
        protocol_version: Some(Version { major: 1, minor: 3 }),
        request_id: String::new(),
        message: Some(server_message::Message::Pong(Pong {})),
    };
    let decoded = round_trip(&msg);
    assert_eq!(
        decoded.protocol_version,
        Some(Version { major: 1, minor: 3 })
    );
}

#[test]
fn version_constants_match_the_wire_envelope() {
    let v = Version {
        major: chess_protocol::PROTOCOL_MAJOR,
        minor: chess_protocol::PROTOCOL_MINOR,
    };
    let msg = ClientMessage {
        protocol_version: Some(v),
        request_id: String::new(),
        command: Some(client_message::Command::Ping(Ping {})),
    };
    let bytes = msg.encode_to_vec();
    let decoded = ClientMessage::decode(bytes.as_slice()).unwrap();
    let version = decoded.protocol_version.expect("version present");
    assert_eq!(version.major, chess_protocol::PROTOCOL_MAJOR);
    assert_eq!(version.minor, chess_protocol::PROTOCOL_MINOR);
}

fn round_trip<M: Message + PartialEq + Default>(msg: &M) -> M {
    M::decode(msg.encode_to_vec().as_slice()).unwrap()
}
