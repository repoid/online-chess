//! Invitation-token issuance and redemption (§9.6, §14A D-5).
//!
//! Exactly 32 CSPRNG bytes, URL-safe Base64 **without padding** on the wire.
//! Only the SHA-256 digest over the domain-separation prefix
//! `chess.invitation-token.v1` + raw bytes is stored on the game aggregate;
//! the plaintext exists only in the single `GameCreated` ack to the creator.
//! Redemption is a fixed-length **constant-time** compare; the plaintext
//! token never reaches logs, errors, snapshots, or events.

use base64::Engine;
use rand::RngCore;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

pub(crate) const TOKEN_DOMAIN_PREFIX: &[u8] = b"chess.invitation-token.v1";
pub(crate) const TOKEN_BYTE_LEN: usize = 32;

/// A freshly generated invitation token: the wire form delivered once to
/// the creator and the stored digest.
pub(crate) struct IssuedToken {
    pub wire: String,
    pub digest: [u8; TOKEN_BYTE_LEN],
}

/// Generate a token from `rng` (CSPRNG in production; injectable for tests).
pub(crate) fn generate(rng: &mut dyn RngCore) -> IssuedToken {
    let mut raw = [0u8; TOKEN_BYTE_LEN];
    rng.fill_bytes(&mut raw);
    IssuedToken {
        wire: encode_wire(&raw),
        digest: digest_of(&raw),
    }
}

/// The wire encoding: URL-safe Base64 without padding.
pub(crate) fn encode_wire(raw: &[u8; TOKEN_BYTE_LEN]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw)
}

/// Strict parse of a wire token: valid URL-safe Base64 without padding,
/// exactly [TOKEN_BYTE_LEN] bytes, and canonical (re-encoding round-trips).
/// Anything else is `None` — callers must not distinguish *why* parsing
/// failed (§9.6: invalid, wrong-game, and consumed tokens are
/// indistinguishable).
pub(crate) fn parse_wire(wire: &str) -> Option<[u8; TOKEN_BYTE_LEN]> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(wire)
        .ok()?;
    if bytes.len() != TOKEN_BYTE_LEN {
        return None;
    }
    if encode_wire(bytes.as_slice().try_into().ok()?) != wire {
        return None;
    }
    Some(bytes.try_into().expect("length checked above"))
}

/// SHA-256 over `TOKEN_DOMAIN_PREFIX || raw` (§9.6).
pub(crate) fn digest_of(raw: &[u8; TOKEN_BYTE_LEN]) -> [u8; TOKEN_BYTE_LEN] {
    let mut hasher = Sha256::new();
    hasher.update(TOKEN_DOMAIN_PREFIX);
    hasher.update(raw);
    hasher.finalize().into()
}

/// Constant-time equality over fixed-length token digests (§9.6). The
/// length guard rejects mismatched lengths early — lengths are not
/// secret — and the content comparison runs in constant time via `subtle`.
pub(crate) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.ct_eq(b).into()
}

#[cfg(test)]
mod tests {
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    use super::*;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(42)
    }

    #[test]
    fn generated_tokens_are_unique_and_canonical() {
        let mut rng = rng();
        let a = generate(&mut rng);
        let b = generate(&mut rng);
        assert_ne!(a.wire, b.wire);
        assert_eq!(a.wire.len(), 43);
        let raw = parse_wire(&a.wire).expect("generated token must parse");
        assert_eq!(digest_of(&raw), a.digest);
    }

    #[test]
    fn digest_is_domain_separated() {
        let raw = [7u8; TOKEN_BYTE_LEN];
        let plain = Sha256::digest(raw);
        assert_ne!(plain.as_slice(), digest_of(&raw).as_slice());
    }

    #[test]
    fn rejects_non_canonical_wire_forms() {
        let raw = [3u8; TOKEN_BYTE_LEN];
        let wire = encode_wire(&raw);
        assert!(parse_wire("").is_none());
        assert!(parse_wire(&wire[..42]).is_none());
        assert!(parse_wire(&format!("{wire}=")).is_none());
        assert!(parse_wire(&format!(" {wire}")).is_none());
    }

    #[test]
    fn constant_time_equality() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
        assert!(constant_time_eq(b"", b""));
    }

    #[test]
    fn issuance_uses_256_bits_of_entropy() {
        // §9.6: exactly 32 CSPRNG bytes (256 bits) per token, encoded as
        // URL-safe Base64 without padding — 43 characters.
        assert_eq!(TOKEN_BYTE_LEN, 32);
        let mut rng = rng();
        let token = generate(&mut rng);
        assert_eq!(token.wire.len(), 43);
        let raw = parse_wire(&token.wire).expect("generated token must parse");
        assert_eq!(raw.len(), TOKEN_BYTE_LEN);
        assert_eq!(digest_of(&raw), token.digest);
    }
}
