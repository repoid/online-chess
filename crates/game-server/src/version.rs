//! Protocol-version validation (§4.4, §14A D-4).
//!
//! Pure and transport-independent: the version of **every** frame is checked
//! after upgrade-time authentication and before command processing. A
//! missing `protocol_version` is treated as major 0 (§4.4).

/// The outcome of checking a frame's `protocol_version`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VersionDecision {
    /// Exact major/minor match.
    Accept,
    /// Same major, different minor: accept and log informationally (the
    /// log itself lands with the transport in P3-M4).
    AcceptMinorSkew,
    /// Major mismatch (or absent version = major 0): answer with
    /// `PROTOCOL_VERSION_UNSUPPORTED/major_mismatch` and close.
    RejectMajorMismatch,
}

/// Check `observed` against the server's [chess_protocol::PROTOCOL_MAJOR] /
/// [chess_protocol::PROTOCOL_MINOR].
pub fn check(observed: Option<&chess_protocol::v1::Version>) -> VersionDecision {
    let (major, minor) = match observed {
        Some(v) => (v.major, v.minor),
        None => (0, 0),
    };
    if major != chess_protocol::PROTOCOL_MAJOR {
        VersionDecision::RejectMajorMismatch
    } else if minor != chess_protocol::PROTOCOL_MINOR {
        VersionDecision::AcceptMinorSkew
    } else {
        VersionDecision::Accept
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chess_protocol::v1::Version;

    #[test]
    fn exact_match_accepts() {
        let v = Version {
            major: chess_protocol::PROTOCOL_MAJOR,
            minor: chess_protocol::PROTOCOL_MINOR,
        };
        assert_eq!(check(Some(&v)), VersionDecision::Accept);
    }

    #[test]
    fn minor_skew_accepts() {
        let v = Version {
            major: chess_protocol::PROTOCOL_MAJOR,
            minor: chess_protocol::PROTOCOL_MINOR + 1,
        };
        assert_eq!(check(Some(&v)), VersionDecision::AcceptMinorSkew);
        let older = Version {
            major: chess_protocol::PROTOCOL_MAJOR,
            minor: 0,
        };
        assert_eq!(check(Some(&older)), VersionDecision::AcceptMinorSkew);
    }

    #[test]
    fn major_mismatch_rejects() {
        let v = Version {
            major: chess_protocol::PROTOCOL_MAJOR + 1,
            minor: 0,
        };
        assert_eq!(check(Some(&v)), VersionDecision::RejectMajorMismatch);
    }

    #[test]
    fn absent_version_is_major_zero() {
        assert_eq!(check(None), VersionDecision::RejectMajorMismatch);
    }
}
