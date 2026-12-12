//! Repetition identity and game history.
//!
//! [`RepetitionKey`] is the project-owned FIDE repetition identity of a
//! single position. [`GameHistory`] records the initial position and
//! every position produced by successfully applied moves, together with
//! their repetition keys and occurrence counts.

use crate::{
    ChessBoard, ChessCastleRights, ChessColor, ChessError, ChessMove, ChessPiece, ChessResult,
    ChessSquare, ClaimedDraw, DrawClaimRule,
};
use std::collections::HashMap;

/// The effective en-passant square of `board`: the raw en-passant
/// target, but only when at least one *legal* en-passant capture to
/// that square exists in this position.
///
/// Decided from legal move generation in public move space: a legal
/// pawn move landing diagonally on the raw target. This excludes
/// pinned en-passant captures (pseudo-legal but illegal, e.g. removing
/// both pawns from a rank/file exposes the moving king), which must not
/// distinguish repetition identity. A raw FEN en-passant target alone
/// is never sufficient.
fn effective_en_passant(board: &ChessBoard) -> Option<ChessSquare> {
    let target = board.en_passant()?;
    let side_to_move = board.side_to_move();
    board
        .legal_moves()
        .iter()
        .any(|mv| {
            mv.to == target
                && mv.from.file() != target.file()
                && board.piece_at(mv.from) == Some((side_to_move, ChessPiece::Pawn))
        })
        .then_some(target)
}

/// Project-owned FIDE repetition identity of a position.
///
/// Two positions have the same repetition identity exactly when:
///
/// * the piece placement is identical,
/// * the side to move is identical,
/// * the castling rights for both colors are identical (rights are
///   part of the identity even when castling is currently unplayable,
///   e.g. blocked or through check), and
/// * the *effective* en-passant availability is identical: an
///   en-passant target counts only when a legal en-passant capture
///   exists (see [`RepetitionKey::effective_en_passant`]).
///
/// The halfmove clock and fullmove number are **not** part of the
/// identity, so positions differing only in their counters have equal
/// keys. Identity is also not a FEN string: a raw FEN en-passant
/// target with no legal capture, and counter-only differences,
/// collapse to equal keys.
///
/// Keys are created only from a [`ChessBoard`] via
/// [`RepetitionKey::from_board`] (or [`ChessBoard::repetition_key`]),
/// so a key always matches the position it was taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RepetitionKey {
    /// Placement by square index (`rank * 8 + file`, a1 = 0).
    placement: [Option<(ChessColor, ChessPiece)>; 64],
    side_to_move: ChessColor,
    castling: ChessCastleRights,
    effective_en_passant: Option<ChessSquare>,
}

impl RepetitionKey {
    /// The repetition identity of `board`.
    pub fn from_board(board: &ChessBoard) -> Self {
        let mut placement = [None; 64];
        for rank in 0..8u8 {
            for file in 0..8u8 {
                // `file`/`rank` are in range by construction.
                let square = ChessSquare::new(file, rank).expect("square within the board");
                placement[square.index() as usize] = board.piece_at(square);
            }
        }
        Self {
            placement,
            side_to_move: board.side_to_move(),
            castling: board.castling_rights(),
            effective_en_passant: effective_en_passant(board),
        }
    }

    /// The piece (color and kind) on `square` in this key's placement,
    /// if any.
    pub fn piece_at(&self, square: ChessSquare) -> Option<(ChessColor, ChessPiece)> {
        self.placement[square.index() as usize]
    }

    /// Piece placement for all 64 squares, indexed by
    /// `rank * 8 + file` (a1 = 0, h8 = 63).
    pub fn placement(&self) -> &[Option<(ChessColor, ChessPiece)>; 64] {
        &self.placement
    }

    /// Side to move in this position.
    pub const fn side_to_move(&self) -> ChessColor {
        self.side_to_move
    }

    /// Castling rights for both colors.
    pub const fn castling_rights(&self) -> ChessCastleRights {
        self.castling
    }

    /// The en-passant square that distinguishes this identity: the raw
    /// en-passant target when (and only when) a legal en-passant
    /// capture exists in the position, otherwise `None`.
    pub const fn effective_en_passant(&self) -> Option<ChessSquare> {
        self.effective_en_passant
    }
}

/// Append-only history of a single game: the initial position (ply 0),
/// every successfully applied move, a [`ChessBoard`] snapshot and
/// [`RepetitionKey`] per ply, and occurrence counts per key.
///
/// # FEN history boundary
///
/// A history initialized from a FEN position starts a **new known
/// history at that supplied position**: the FEN position is recorded
/// as ply 0 with occurrence count 1 for its key. Repetitions that may
/// have occurred *before* the supplied FEN are unknown to this history
/// and are never invented or inferred. Callers that need earlier
/// occurrences must supply the true initial position and the moves
/// played since it (see [`GameHistory::reconstruct`]).
///
/// Snapshots are full [`ChessBoard`]s, so the board-owned uncapped
/// halfmove clock (and the fullmove number) is preserved at every ply,
/// even though neither participates in repetition identity.
#[derive(Debug, Clone, PartialEq)]
pub struct GameHistory {
    positions: Vec<ChessBoard>,
    moves: Vec<ChessMove>,
    keys: Vec<RepetitionKey>,
    counts: HashMap<RepetitionKey, usize>,
    /// A granted draw claim latched by `apply_draw_claim` (M3), if
    /// the game ended by claim. Crate-private: the public accessor
    /// is `GameHistory::claimed_draw` in the draw module, and only
    /// the claim transition in that module writes this field.
    pub(crate) claimed_draw: Option<ClaimedDraw>,
}

impl GameHistory {
    /// A new history whose ply 0 is `initial` (counted once).
    ///
    /// When `initial` comes from a FEN string this starts a new known
    /// history at that position; see the type-level documentation on
    /// the FEN history boundary.
    pub fn new(initial: ChessBoard) -> Self {
        let key = RepetitionKey::from_board(&initial);
        let mut counts = HashMap::new();
        counts.insert(key, 1);
        Self {
            positions: vec![initial],
            moves: Vec::new(),
            keys: vec![key],
            counts,
            claimed_draw: None,
        }
    }

    /// A new history starting at the position parsed from `fen`.
    ///
    /// The FEN position is ply 0 with occurrence count 1. Repetitions
    /// before the supplied FEN are not known and are not invented.
    pub fn from_fen(fen: &str) -> ChessResult<Self> {
        Ok(Self::new(ChessBoard::from_fen(fen)?))
    }

    /// Replay `moves` from `initial`, building a history.
    ///
    /// Every move is validated against the position it is played
    /// from. The first illegal move rejects the whole reconstruction
    /// with [`ChessError::IllegalMoveAtPly`] (`ply` = number of moves
    /// already successfully applied); no partial history is returned.
    pub fn reconstruct(initial: ChessBoard, moves: &[ChessMove]) -> ChessResult<Self> {
        let mut history = Self::new(initial);
        for (ply, mv) in moves.iter().enumerate() {
            history
                .apply_move(*mv)
                .map_err(|_| ChessError::IllegalMoveAtPly { ply, mv: *mv })?;
        }
        Ok(history)
    }

    /// Replay `moves` from the position parsed from `fen`.
    ///
    /// Starts a new known history at the FEN position (see the type
    /// documentation on the FEN history boundary). An invalid FEN
    /// yields [`ChessError::InvalidFen`]; an illegal move yields
    /// [`ChessError::IllegalMoveAtPly`].
    pub fn reconstruct_from_fen(fen: &str, moves: &[ChessMove]) -> ChessResult<Self> {
        Self::reconstruct(ChessBoard::from_fen(fen)?, moves)
    }

    /// Apply `mv` to the current position and record the result.
    ///
    /// On success exactly one new position snapshot/ply is appended.
    /// If `mv` is illegal in the current position the error is
    /// returned and the history is left completely unchanged (moves,
    /// snapshots, keys, and counts). If the game is already over —
    /// checkmate, stalemate, dead position, an automatic
    /// fivefold/75-move draw, or a granted claim latched on this
    /// history — [`ChessError::GameAlreadyOver`] is returned and the
    /// history is likewise unchanged.
    pub fn apply_move(&mut self, mv: ChessMove) -> ChessResult<()> {
        if self.game_status().is_terminal() {
            return Err(ChessError::GameAlreadyOver);
        }
        // Validate and compute the next position before mutating
        // anything, so an illegal move cannot corrupt the history.
        let next = self
            .positions
            .last()
            .expect("history always contains at least the initial position")
            .apply(mv)?;
        let key = RepetitionKey::from_board(&next);
        self.moves.push(mv);
        self.positions.push(next);
        self.keys.push(key);
        *self.counts.entry(key).or_insert(0) += 1;
        Ok(())
    }

    /// Check the internal consistency of this history:
    ///
    /// * snapshot, key, and move sequences have consistent lengths
    ///   (`positions.len() == keys.len() == moves.len() + 1`),
    /// * every stored key equals the repetition identity recomputed
    ///   from its snapshot,
    /// * replaying each stored move from the previous snapshot
    ///   reproduces the next snapshot exactly (including the uncapped
    ///   halfmove clock), and
    /// * the stored occurrence counts equal a recount of the keys,
    /// * any latched granted draw claim sits at the final ply, was
    ///   made by the side to move there, and its rule condition holds
    ///   at its target position.
    ///
    /// The first inconsistency found yields
    /// [`ChessError::HistoryMismatch`] with the index of the offending
    /// position. Histories built through this crate's constructors
    /// and [`GameHistory::apply_move`] satisfy these invariants by
    /// construction; `validate` exists to verify that claim and to
    /// catch corruption introduced by future changes.
    pub fn validate(&self) -> ChessResult<()> {
        let mismatch = |ply: usize, reason: String| ChessError::HistoryMismatch { ply, reason };

        if self.positions.is_empty() {
            return Err(mismatch(0, "history has no initial position".to_string()));
        }
        if self.keys.len() != self.positions.len() {
            let ply = self.keys.len().min(self.positions.len());
            return Err(mismatch(
                ply,
                format!(
                    "key count {} does not match position count {}",
                    self.keys.len(),
                    self.positions.len()
                ),
            ));
        }
        if self.moves.len() + 1 != self.positions.len() {
            let ply = (self.moves.len() + 1).min(self.positions.len());
            return Err(mismatch(
                ply,
                format!(
                    "move count {} does not match position count {}",
                    self.moves.len(),
                    self.positions.len()
                ),
            ));
        }

        for (ply, (position, key)) in self.positions.iter().zip(&self.keys).enumerate() {
            if *key != RepetitionKey::from_board(position) {
                return Err(mismatch(
                    ply,
                    "stored repetition key does not match its position snapshot".to_string(),
                ));
            }
        }

        for ply in 1..self.positions.len() {
            let mv = self.moves[ply - 1];
            let expected = self.positions[ply - 1].apply(mv).map_err(|_| {
                mismatch(
                    ply,
                    format!(
                        "move {mv} from snapshot {} is illegal, so it cannot produce snapshot {ply}",
                        ply - 1
                    ),
                )
            })?;
            if expected != self.positions[ply] {
                return Err(mismatch(
                    ply,
                    format!(
                        "replaying move {mv} from snapshot {} does not reproduce snapshot {ply}",
                        ply - 1
                    ),
                ));
            }
        }

        let mut recount: HashMap<RepetitionKey, usize> = HashMap::new();
        for key in &self.keys {
            *recount.entry(*key).or_insert(0) += 1;
        }
        if recount != self.counts {
            let ply = self
                .keys
                .iter()
                .position(|key| self.counts.get(key) != recount.get(key))
                .unwrap_or(0);
            return Err(mismatch(
                ply,
                format!(
                    "stored occurrence counts do not match a recount of the keys \
                     (first affected key at ply {ply})"
                ),
            ));
        }

        // A latched granted claim (M3) must sit exactly at the end of
        // the recorded history, be made by the side to move at that
        // ply, and satisfy its rule's condition at its target
        // position (current, or after the intended move simulated
        // from that ply — the intended move itself is never played,
        // so it must not be the move that produced a later ply; there
        // are no later plies by the ply check).
        if let Some(claimed) = &self.claimed_draw {
            let ply = claimed.ply();
            if ply != self.moves.len() {
                let at = ply.min(self.moves.len());
                return Err(mismatch(
                    at,
                    format!(
                        "claimed draw recorded at ply {ply} but history ends at ply {}",
                        self.moves.len()
                    ),
                ));
            }
            let board = &self.positions[ply];
            if claimed.claimer() != board.side_to_move() {
                return Err(mismatch(
                    ply,
                    "claimed draw was not made by the side to move".to_string(),
                ));
            }
            let (target_count, target_halfmove) = match claimed.intended_move() {
                None => (self.count_of(&self.keys[ply]), board.halfmove_clock()),
                Some(mv) => {
                    let next = board.apply(mv).map_err(|_| {
                        mismatch(
                            ply,
                            format!("claimed intended move {mv} is illegal at ply {ply}"),
                        )
                    })?;
                    (
                        self.count_of(&next.repetition_key()) + 1,
                        next.halfmove_clock(),
                    )
                }
            };
            let (rule, met) = match claimed.reason() {
                crate::DrawReason::ThreefoldRepetitionClaim => {
                    (DrawClaimRule::ThreefoldRepetition, target_count >= 3)
                }
                crate::DrawReason::FiftyMoveClaim => {
                    (DrawClaimRule::FiftyMove, target_halfmove >= 100)
                }
                other => {
                    return Err(mismatch(
                        ply,
                        format!("latched claim reason {other:?} is not a claimable draw"),
                    ));
                }
            };
            if !met {
                return Err(mismatch(
                    ply,
                    format!(
                        "latched {:?} claim condition does not hold at ply {ply} \
                         (target count {target_count}, target halfmove {target_halfmove})",
                        rule
                    ),
                ));
            }
        }

        Ok(())
    }

    /// The initial position (ply 0).
    pub fn initial_position(&self) -> &ChessBoard {
        &self.positions[0]
    }

    /// The current position (the last snapshot).
    pub fn current_position(&self) -> &ChessBoard {
        self.positions
            .last()
            .expect("history always contains at least the initial position")
    }

    /// All position snapshots in order; index 0 is the initial
    /// position, index `ply()` is the current position.
    pub fn positions(&self) -> &[ChessBoard] {
        &self.positions
    }

    /// Snapshot at `ply`, if that ply exists.
    pub fn position_at(&self, ply: usize) -> Option<&ChessBoard> {
        self.positions.get(ply)
    }

    /// Moves played so far, in order. `moves()[i]` produced ply
    /// `i + 1` from ply `i`.
    pub fn moves(&self) -> &[ChessMove] {
        &self.moves
    }

    /// Number of moves applied so far (also the ply index of the
    /// current position).
    pub fn ply(&self) -> usize {
        self.moves.len()
    }

    /// Number of position snapshots (`ply() + 1`).
    pub fn position_count(&self) -> usize {
        self.positions.len()
    }

    /// Repetition keys for every position snapshot, in ply order.
    pub fn repetition_keys(&self) -> &[RepetitionKey] {
        &self.keys
    }

    /// Repetition key at `ply`, if that ply exists.
    pub fn key_at(&self, ply: usize) -> Option<RepetitionKey> {
        self.keys.get(ply).copied()
    }

    /// Repetition key of the current position.
    pub fn current_key(&self) -> RepetitionKey {
        *self
            .keys
            .last()
            .expect("history always contains at least the initial position")
    }

    /// How often `key` occurs among all snapshots so far (0 if the
    /// key is not in this history).
    pub fn count_of(&self, key: &RepetitionKey) -> usize {
        self.counts.get(key).copied().unwrap_or(0)
    }

    /// Occurrence count of the current position's key within this
    /// history (1 for a first occurrence).
    pub fn repetitions_of_current(&self) -> usize {
        self.count_of(&self.current_key())
    }
}

impl Default for GameHistory {
    /// The standard starting position as the initial position.
    fn default() -> Self {
        Self::new(ChessBoard::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::engine_same_position_for_test;

    fn mv(uci: &str) -> ChessMove {
        ChessMove::parse_uci(uci).unwrap()
    }

    fn fen_board(fen: &str) -> ChessBoard {
        ChessBoard::from_fen(fen).unwrap()
    }

    fn history_from(initial: ChessBoard, uci_moves: &[&str]) -> GameHistory {
        let moves: Vec<ChessMove> = uci_moves.iter().map(|u| mv(u)).collect();
        GameHistory::reconstruct(initial, &moves).unwrap()
    }

    // ---- validation detects tampering (internal-only access) ----

    fn valid_history() -> GameHistory {
        history_from(ChessBoard::new(), &["e2e4", "e7e5", "g1f3"])
    }

    fn assert_mismatch_at(history: &GameHistory, ply: usize) {
        match history.validate() {
            Err(ChessError::HistoryMismatch { ply: actual, .. }) => {
                assert_eq!(actual, ply, "mismatch ply");
            }
            other => panic!("expected HistoryMismatch at ply {ply}, got {other:?}"),
        }
    }

    #[test]
    fn validate_accepts_constructed_histories() {
        assert_eq!(valid_history().validate(), Ok(()));
        assert_eq!(GameHistory::new(ChessBoard::new()).validate(), Ok(()));
        let fen_history = history_from(
            fen_board("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 148 75"),
            &["h1h2", "h8h7"],
        );
        assert_eq!(fen_history.validate(), Ok(()));
    }

    #[test]
    fn validate_detects_inconsistent_key() {
        let mut history = valid_history();
        history.keys[1] = RepetitionKey::from_board(&ChessBoard::new());
        assert_mismatch_at(&history, 1);
    }

    #[test]
    fn validate_detects_inconsistent_snapshot_via_replay() {
        // Tamper snapshot ply 2 and fix its key, so only the replay
        // check (moves[1] from snapshot 1 must produce snapshot 2)
        // can catch it.
        let mut history = valid_history();
        let tampered = history.positions[1].apply(mv("d7d6")).unwrap();
        history.keys[2] = RepetitionKey::from_board(&tampered);
        history.positions[2] = tampered;
        assert_mismatch_at(&history, 2);
    }

    #[test]
    fn validate_detects_snapshot_counter_tampering() {
        // Same placement (identical key: counters are excluded) but a
        // different uncapped halfmove clock than replay produces.
        let mut history = valid_history();
        history.positions[1] =
            fen_board("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 99 1");
        assert_mismatch_at(&history, 1);
    }

    #[test]
    fn validate_detects_inconsistent_move_sequence() {
        let mut history = valid_history();
        history.moves[0] = mv("d2d4");
        assert_mismatch_at(&history, 1);
    }

    #[test]
    fn validate_detects_inconsistent_counts() {
        let mut history = valid_history();
        let initial_key = history.keys[0];
        *history.counts.get_mut(&initial_key).unwrap() += 1;
        assert_mismatch_at(&history, 0);
    }

    #[test]
    fn validate_detects_truncated_key_sequence() {
        let mut history = valid_history();
        history.keys.pop();
        // keys.len() (3) < positions.len() (4): first missing index.
        assert_mismatch_at(&history, 3);
    }

    // ---- crafted differential: project key == engine same_position ----

    #[test]
    fn repetition_key_matches_engine_on_crafted_pairs() {
        // (fen_a, fen_b, expected_equal, why)
        let cases: &[(&str, &str, bool, &str)] = &[
            (
                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 37 12",
                true,
                "counter-only + raw en-passant target with no legal capture collapses",
            ),
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 150 80",
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                true,
                "halfmove/fullmove only (150 > engine cap included)",
            ),
            (
                "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
                "4k3/8/8/8/8/8/8/4K3 b - - 0 1",
                false,
                "side to move differs",
            ),
            (
                "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
                "r3k2r/8/8/8/8/8/8/R3K2R w Kq - 9 5",
                false,
                "castling rights differ (queenside lost)",
            ),
            (
                "r3k2r/8/8/8/8/8/5r2/R3K2R w KQkq - 0 1",
                "r3k2r/8/8/8/8/8/5r2/R3K2R w KQkq - 44 9",
                true,
                "rights held but castling currently unplayable (through check); counters only",
            ),
            (
                "rnbqkb1r/ppp1pppp/5n2/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3",
                "rnbqkb1r/ppp1pppp/5n2/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq - 4 5",
                false,
                "legal en-passant capture exists (e5xd6)",
            ),
            (
                "rnbqkbnr/pppp1ppp/8/8/3Pp3/8/PPP1PPPP/RNBQKBNR b KQkq d3 0 2",
                "rnbqkbnr/pppp1ppp/8/8/3Pp3/8/PPP1PPPP/RNBQKBNR b KQkq - 4 7",
                false,
                "legal black en-passant capture exists (e4xd3)",
            ),
            (
                "k7/8/8/KPp4r/8/8/8/8 w - c6 0 2",
                "k7/8/8/KPp4r/8/8/8/8 w - - 0 2",
                true,
                "en-passant pinned along the rank: pseudo-legal but illegal, ignored",
            ),
            (
                "k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
                "k3r3/8/8/3pP3/8/8/8/4K3 w - - 0 2",
                true,
                "en-passant pinned along the file: pseudo-legal but illegal, ignored",
            ),
        ];
        for (fen_a, fen_b, expected, why) in cases {
            let a = fen_board(fen_a);
            let b = fen_board(fen_b);
            let key_eq = a.repetition_key() == b.repetition_key();
            let engine_eq = engine_same_position_for_test(&a, &b);
            assert_eq!(key_eq, *expected, "project key: {why}");
            assert_eq!(engine_eq, *expected, "engine same_position: {why}");
            assert_eq!(
                a.same_position(&b),
                engine_eq,
                "facade same_position: {why}"
            );
        }
    }

    // ---- seeded differential playouts ----

    /// Deterministic xorshift64* PRNG (no external dependency, D8).
    struct XorShift64(u64);

    impl XorShift64 {
        fn new(seed: u64) -> Self {
            assert_ne!(seed, 0);
            Self(seed)
        }
        fn next_u64(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 13;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
    }

    #[derive(Default)]
    struct DiffStats {
        playouts: usize,
        positions: usize,
        pairs: usize,
        equal_pairs: usize,
        raw_ep_positions: usize,
        effective_ep_positions: usize,
    }

    fn seeded_differential_playout(
        initial: ChessBoard,
        seed: u64,
        max_plies: usize,
        stats: &mut DiffStats,
    ) {
        stats.playouts += 1;
        let mut history = GameHistory::new(initial);
        let mut rng = XorShift64::new(seed);
        for _ in 0..max_plies {
            if history.game_status().is_terminal() {
                break;
            }
            let legal = history.current_position().legal_moves();
            if legal.is_empty() {
                break;
            }
            let mv = legal[(rng.next_u64() % legal.len() as u64) as usize];
            history.apply_move(mv).unwrap();
        }
        assert_eq!(history.validate(), Ok(()));
        for (index, position) in history.positions().iter().enumerate() {
            stats.positions += 1;
            if position.en_passant().is_some() {
                stats.raw_ep_positions += 1;
            }
            if history
                .key_at(index)
                .unwrap()
                .effective_en_passant()
                .is_some()
            {
                stats.effective_ep_positions += 1;
            }
            // Incremental invariant: stored count == brute-force recount.
            let key = history.key_at(index).unwrap();
            let brute = history
                .repetition_keys()
                .iter()
                .filter(|k| **k == key)
                .count();
            assert_eq!(history.count_of(&key), brute);
            // Differential: project key equality == engine same_position.
            for earlier in &history.positions()[..index] {
                stats.pairs += 1;
                let key_eq = history.key_at(index).unwrap() == RepetitionKey::from_board(earlier);
                let engine_eq = engine_same_position_for_test(position, earlier);
                assert_eq!(
                    key_eq,
                    engine_eq,
                    "key/engine divergence at ply {index}: {:?} vs {:?}",
                    position.to_fen(),
                    earlier.to_fen()
                );
                if key_eq {
                    stats.equal_pairs += 1;
                }
            }
        }
    }

    #[test]
    fn seeded_playouts_key_matches_engine_same_position() {
        let mut stats = DiffStats::default();

        // Uniform random legal playouts from three starting positions.
        let kiwipete =
            fen_board("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1");
        let ep_position = {
            let mut board = ChessBoard::new();
            for uci in ["e2e4", "a7a6", "e4e5", "d7d5"] {
                board = board.apply(mv(uci)).unwrap();
            }
            board
        };
        for seed in [1u64, 2, 3, 42, 12345, 987_654_321] {
            seeded_differential_playout(ChessBoard::new(), seed, 160, &mut stats);
        }
        for seed in [101u64, 202, 303, 404] {
            seeded_differential_playout(kiwipete.clone(), seed, 160, &mut stats);
        }
        for seed in [7u64, 77, 777] {
            seeded_differential_playout(ep_position.clone(), seed, 120, &mut stats);
        }

        // Shuttle-biased playouts (cycle count derived from the seed,
        // then uniform random moves) guarantee genuine repetitions so
        // the equal-key branch is differentially exercised, not just
        // unequal pairs.
        for seed in [5u64, 55, 555, 5_555] {
            let mut history = GameHistory::new(ChessBoard::new());
            let mut rng = XorShift64::new(seed);
            let cycles = 1 + (rng.next_u64() % 4) as usize;
            for _ in 0..cycles {
                for uci in ["g1f3", "g8f6", "f3g1", "f6g8"] {
                    history.apply_move(mv(uci)).unwrap();
                }
            }
            let extra = (rng.next_u64() % 60) as usize;
            for _ in 0..extra {
                if history.game_status().is_terminal() {
                    break;
                }
                let legal = history.current_position().legal_moves();
                if legal.is_empty() {
                    break;
                }
                let mv = legal[(rng.next_u64() % legal.len() as u64) as usize];
                history.apply_move(mv).unwrap();
            }
            stats.playouts += 1;
            assert_eq!(history.validate(), Ok(()));
            for (index, position) in history.positions().iter().enumerate() {
                stats.positions += 1;
                if position.en_passant().is_some() {
                    stats.raw_ep_positions += 1;
                }
                if history
                    .key_at(index)
                    .unwrap()
                    .effective_en_passant()
                    .is_some()
                {
                    stats.effective_ep_positions += 1;
                }
                for earlier in &history.positions()[..index] {
                    stats.pairs += 1;
                    let key_eq =
                        history.key_at(index).unwrap() == RepetitionKey::from_board(earlier);
                    let engine_eq = engine_same_position_for_test(position, earlier);
                    assert_eq!(key_eq, engine_eq, "shuttle divergence at ply {index}");
                    if key_eq {
                        stats.equal_pairs += 1;
                    }
                }
            }
        }

        eprintln!(
            "M2 seeded differential: playouts={} positions={} pairs_compared={} \
             equal_pairs={} raw_ep_positions={} effective_ep_positions={}",
            stats.playouts,
            stats.positions,
            stats.pairs,
            stats.equal_pairs,
            stats.raw_ep_positions,
            stats.effective_ep_positions
        );
        assert!(
            stats.positions > 1_000,
            "expected >1000 positions, got {}",
            stats.positions
        );
        assert!(
            stats.equal_pairs > 0,
            "seeded playouts must include repetitions"
        );
        assert!(
            stats.effective_ep_positions > 0,
            "seeded playouts must include positions with a legal en-passant capture"
        );
        assert!(
            stats.raw_ep_positions >= stats.effective_ep_positions,
            "effective EP positions are a subset of raw EP positions"
        );
    }
}
