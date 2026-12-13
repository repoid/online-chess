use cozy_chess::{Board, PieceMoves};

use crate::convert;
use crate::{
    ChessColor, ChessError, ChessMove, ChessPiece, ChessResult, ChessSquare, PositionStatus,
    RepetitionKey,
};

/// Project-owned castling rights for both colors.
///
/// Standard chess only: `kingside`/`queenside` booleans. No Chess960
/// rook-file generality is implied by this type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ChessCastleRights {
    pub white_kingside: bool,
    pub white_queenside: bool,
    pub black_kingside: bool,
    pub black_queenside: bool,
}

/// Project-owned chess position.
///
/// The internal board representation is private. This type owns the
/// uncapped halfmove clock: the internal engine caps its counter at 100
/// (which cannot represent the 75-move rule's 150 halfmoves, and its FEN
/// parser rejects values above 100), so the true counter lives here and
/// FEN import/export round-trips values above 100. The engine-internal
/// copy is kept clamped to at most 100 purely for move generation.
///
/// Standard chess only; Chess960 positions are not supported.
#[derive(Clone)]
pub struct ChessBoard {
    inner: Board,
    halfmove_clock_uncapped: u32,
}

impl std::fmt::Debug for ChessBoard {
    /// Project-owned debug representation (FEN + uncapped halfmove
    /// clock). Deliberately does not delegate to the internal board's
    /// `Debug`, which would expose engine-internal types/fields
    /// through a public trait (amendment C audit, M1 verification).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChessBoard")
            .field("fen", &self.to_fen())
            .field("halfmove_clock", &self.halfmove_clock_uncapped)
            .finish()
    }
}

impl ChessBoard {
    /// The standard starting position.
    pub fn new() -> Self {
        Self {
            inner: Board::default(),
            halfmove_clock_uncapped: 0,
        }
    }

    /// Parse a standard-chess FEN string.
    ///
    /// The halfmove-clock field may exceed 100 (the internal engine
    /// cannot parse that itself): it is read here, clamped only for the
    /// internal copy, and preserved uncapped in this board.
    ///
    /// Chess960/Shredder-FEN castling fields (rook files such as `HAha`)
    /// are rejected: only `KQkq` combinations or `-` are accepted.
    pub fn from_fen(fen: &str) -> ChessResult<Self> {
        let invalid = |reason: String| ChessError::InvalidFen(reason);
        let fields: Vec<&str> = fen.split_whitespace().collect();

        // Standard chess only: reject Chess960/Shredder castling letters.
        if let Some(castling) = fields.get(2) {
            if *castling != "-"
                && (*castling == "-" || castling.chars().any(|c| !"KQkq".contains(c)))
            {
                return Err(invalid(format!(
                    "unsupported castling field `{castling}`: standard chess \
                     (KQkq or -) only; Chess960/Shredder-FEN is not supported"
                )));
            }
            if castling.is_empty() {
                return Err(invalid("empty castling field".to_string()));
            }
        }

        let halfmove_clock_uncapped: u32 = match fields.get(4) {
            Some(field) => field
                .parse()
                .map_err(|_| invalid(format!("invalid halfmove clock `{field}`")))?,
            None => 0,
        };

        // Clamp only the copy handed to the internal engine, whose FEN
        // parser rejects halfmove values above 100.
        let engine_fen = if fields.len() >= 5 {
            let mut clamped: Vec<String> = fields.iter().map(|s| s.to_string()).collect();
            clamped[4] = halfmove_clock_uncapped.min(100).to_string();
            clamped.join(" ")
        } else {
            fen.to_string()
        };

        let inner: Board = engine_fen
            .parse()
            .map_err(|e: cozy_chess::FenParseError| invalid(e.to_string()))?;

        Ok(Self {
            inner,
            halfmove_clock_uncapped,
        })
    }

    /// Export this position as FEN, writing the true uncapped halfmove
    /// clock (which may exceed 100).
    pub fn to_fen(&self) -> String {
        let engine_fen = self.inner.to_string();
        let mut fields: Vec<String> = engine_fen.split(' ').map(str::to_string).collect();
        if fields.len() >= 6 {
            fields[4] = self.halfmove_clock_uncapped.to_string();
        }
        fields.join(" ")
    }

    /// Piece and color on a square, if any. Never panics.
    pub fn piece_at(&self, square: ChessSquare) -> Option<(ChessColor, ChessPiece)> {
        let engine_square = convert::square_to_engine(square);
        let piece = self.inner.piece_on(engine_square)?;
        // An occupied square always has a color in a valid board; if the
        // internal invariant were ever broken, report empty rather than panic.
        let color = self.inner.color_on(engine_square)?;
        Some((
            convert::color_from_engine(color),
            convert::piece_from_engine(piece),
        ))
    }

    pub fn side_to_move(&self) -> ChessColor {
        convert::color_from_engine(self.inner.side_to_move())
    }

    /// Combined castling rights for both colors (each color reported
    /// independently). Standard chess only.
    pub fn castling_rights(&self) -> ChessCastleRights {
        let (white_kingside, white_queenside) = convert::castle_rights_from_engine(
            self.inner
                .castle_rights(convert::color_to_engine(ChessColor::White)),
        );
        let (black_kingside, black_queenside) = convert::castle_rights_from_engine(
            self.inner
                .castle_rights(convert::color_to_engine(ChessColor::Black)),
        );
        ChessCastleRights {
            white_kingside,
            white_queenside,
            black_kingside,
            black_queenside,
        }
    }

    /// Castling rights for one color only; the other color's fields are
    /// `false`.
    pub fn castling_rights_for(&self, color: ChessColor) -> ChessCastleRights {
        let (kingside, queenside) = convert::castle_rights_from_engine(
            self.inner.castle_rights(convert::color_to_engine(color)),
        );
        match color {
            ChessColor::White => ChessCastleRights {
                white_kingside: kingside,
                white_queenside: queenside,
                black_kingside: false,
                black_queenside: false,
            },
            ChessColor::Black => ChessCastleRights {
                white_kingside: false,
                white_queenside: false,
                black_kingside: kingside,
                black_queenside: queenside,
            },
        }
    }

    /// The raw en-passant target square set by the last double pawn push,
    /// if any. This is the raw target only: it is present even when no
    /// legal en-passant capture exists. Repetition identity uses the
    /// *effective* en-passant square instead — see
    /// [`RepetitionKey::effective_en_passant`].
    pub fn en_passant(&self) -> Option<ChessSquare> {
        let file = self.inner.en_passant()?;
        // Rank depends on side to move: white to move captures on rank 6,
        // black to move on rank 3.
        let rank = match self.side_to_move() {
            ChessColor::White => 5,
            ChessColor::Black => 2,
        };
        ChessSquare::new(file as u8, rank)
    }

    /// Uncapped halfmove clock (plies since the last pawn move or
    /// capture). Owned by this board; may exceed 100.
    pub const fn halfmove_clock(&self) -> u32 {
        self.halfmove_clock_uncapped
    }

    pub fn fullmove_number(&self) -> u32 {
        self.inner.fullmove_number() as u32
    }

    /// All legal moves in this position, in deterministic order.
    pub fn legal_moves(&self) -> Vec<ChessMove> {
        let mut moves = Vec::new();
        self.inner.generate_moves(|piece_moves: PieceMoves| {
            let piece = piece_moves.piece;
            for mv in piece_moves {
                if let Some(mv) = convert::move_from_engine(mv, piece) {
                    moves.push(mv);
                }
            }
            false
        });
        moves
    }

    /// Is `mv` legal in this position?
    ///
    /// Compared in public move space against the generated legal
    /// moves. (Converting the caller's move into the engine's encoding
    /// and checking there would wrongly accept the engine's internal
    /// castling encoding — e.g. `e1h1` for O-O — as a legal public
    /// move; the translation in `legal_moves` is one-way public.)
    pub fn is_legal_move(&self, mv: ChessMove) -> bool {
        self.legal_moves().contains(&mv)
    }

    /// Apply a legal move, returning the resulting new board. The
    /// original board is unchanged, including on error.
    ///
    /// The uncapped halfmove clock is reset on pawn moves and captures
    /// (including en-passant captures) and incremented otherwise.
    pub fn apply(&self, mv: ChessMove) -> ChessResult<ChessBoard> {
        if !self.is_legal_move(mv) {
            return Err(ChessError::IllegalMove(mv));
        }
        let moving_piece = self.piece_at(mv.from).map(|(_, p)| p);
        let is_pawn = matches!(moving_piece, Some(ChessPiece::Pawn));
        let is_capture =
            self.piece_at(mv.to).is_some() || (is_pawn && self.en_passant() == Some(mv.to));
        let halfmove_clock_uncapped = if is_pawn || is_capture {
            0
        } else {
            self.halfmove_clock_uncapped.saturating_add(1)
        };

        let mut inner = self.inner.clone();
        inner.play_unchecked(convert::move_to_engine(mv, moving_piece));
        // Keep the engine-internal counter clamped to its supported range;
        // the true counter lives in the field above.
        inner.set_halfmove_clock(halfmove_clock_uncapped.min(100) as u8);

        Ok(ChessBoard {
            inner,
            halfmove_clock_uncapped,
        })
    }

    /// Is `color`'s king under attack?
    ///
    /// Correct for either color, including the color that is not to
    /// move. Computed with a project-owned attack scan (pawn, knight,
    /// and king offsets plus sliding rays), independent of whose turn
    /// it is. A position without a king of `color` reports `false`.
    ///
    /// Assumptions and semantics (reviewed for M1 verification):
    ///
    /// * **Geometric attack (FIDE Laws 3.1.2):** a square is attacked
    ///   by an enemy piece even if that piece cannot legally move —
    ///   e.g. it is pinned to its own king. The scan therefore ignores
    ///   pins and legality entirely; a pinned enemy bishop still gives
    ///   check along its diagonals (`is_in_check` answers "is the king
    ///   attacked?", not "does the attacker have a legal move?").
    /// * **Blockers:** sliding rays stop at the first piece met,
    ///   whatever its color. Any piece (own or enemy) between a slider
    ///   and the king blocks the attack; knights, pawns, and kings are
    ///   never blocked.
    /// * **Pawn direction:** a white pawn attacks from one rank below
    ///   the target, a black pawn from one rank above it.
    /// * **Exactly one king:** positions constructed through
    ///   [`ChessBoard::from_fen`] are validated by the internal engine
    ///   to contain exactly one king per color, and legal play
    ///   preserves that. The scan returns the first king found of
    ///   `color`.
    /// * **Non-side-to-move king:** a position with the non-side-to-move
    ///   king in check is unreachable in legal play and is rejected by
    ///   FEN parsing, but the scan is color-symmetric and would answer
    ///   correctly for either color if such a board were constructed
    ///   internally. Adjacent kings (attack via the king-offset branch)
    ///   are unreachable in legal play; note the engine's own FEN
    ///   validator does not count king attacks, so such a FEN is
    ///   accepted by parsing — the scan still reports both kings in
    ///   check (covered by a unit test).
    /// * **Cost:** the king lookup scans 64 squares via `piece_at`;
    ///   negligible at game scale.
    pub fn is_in_check(&self, color: ChessColor) -> bool {
        let Some(king_square) = self.king_square(color) else {
            return false;
        };
        self.is_square_attacked(king_square, color.opposite())
    }

    /// The project-owned FIDE repetition identity of this position:
    /// piece placement, side to move, castling rights for both colors,
    /// and the effective en-passant square (present only when a legal
    /// en-passant capture exists). Halfmove and fullmove counters are
    /// excluded. See [`RepetitionKey`].
    pub fn repetition_key(&self) -> RepetitionKey {
        RepetitionKey::from_board(self)
    }

    /// FIDE position equality for repetition purposes: piece placement,
    /// side to move, castling rights, and en-passant availability (only
    /// where a legal en-passant capture exists). Halfmove/fullmove
    /// counters are ignored. This is distinct from structural equality
    /// (`PartialEq`), which includes the counters. Implemented with the
    /// project-owned [`RepetitionKey`] (and therefore equivalent to
    /// `self.repetition_key() == other.repetition_key()`).
    pub fn same_position(&self, other: &ChessBoard) -> bool {
        self.repetition_key() == other.repetition_key()
    }

    /// Status of this single position (no history).
    ///
    /// Precedence: checkmate and stalemate (no legal moves) first,
    /// then dead position, then check, then ongoing. History-dependent
    /// game outcomes (fivefold repetition, seventy-five-move rule,
    /// claims) are not single-position facts and are reported by
    /// `GameHistory::game_status` instead.
    pub fn position_status(&self) -> PositionStatus {
        let side_to_move = self.side_to_move();
        let in_check = self.is_in_check(side_to_move);
        // `generate_moves` with a callback that always stops returns
        // whether any legal move exists.
        let has_legal_moves = self.inner.generate_moves(|_| true);
        match (has_legal_moves, in_check) {
            (false, true) => PositionStatus::Checkmate {
                // The side to move is mated; the other color delivered mate.
                winner: side_to_move.opposite(),
            },
            (false, false) => PositionStatus::Stalemate,
            (true, _) if self.is_dead_position() => PositionStatus::DeadPosition,
            (true, true) => PositionStatus::Check,
            (true, false) => PositionStatus::Ongoing,
        }
    }

    /// Whether no legal sequence of moves can ever lead to checkmate
    /// from this position's material, for the four approved recognized
    /// cases only:
    ///
    /// * K–K (bare kings),
    /// * K+B–K and K+N–K (a single bishop or knight in total),
    /// * K+B–K+B with both bishops on the same color of square.
    ///
    /// **Limitation (approved):** this is deliberately not complete
    /// FIDE dead-position detection. Other material that may in fact
    /// be dead — e.g. opposite-color K+B–K+B or multiple same-color
    /// bishops on one side — is **not** reported dead here and the
    /// game continues. Positions from which mate is possible
    /// (K+N+N–K, K+R–K, any pawn or queen, …) are likewise not dead.
    pub fn is_dead_position(&self) -> bool {
        let mut minors: Vec<(ChessColor, ChessPiece, ChessSquare)> = Vec::new();
        for rank in 0..8u8 {
            for file in 0..8u8 {
                let Some(square) = ChessSquare::new(file, rank) else {
                    continue;
                };
                let Some((color, piece)) = self.piece_at(square) else {
                    continue;
                };
                match piece {
                    ChessPiece::King => {}
                    ChessPiece::Bishop | ChessPiece::Knight => {
                        minors.push((color, piece, square));
                    }
                    // Any pawn, rook, or queen can participate in a
                    // mating position, so mate is not impossible.
                    ChessPiece::Pawn | ChessPiece::Rook | ChessPiece::Queen => {
                        return false;
                    }
                }
            }
        }
        match minors.as_slice() {
            // K–K.
            [] => true,
            // K+B–K / K+N–K.
            [_] => true,
            // K+B–K+B, one bishop per color, same square color.
            [(c1, ChessPiece::Bishop, s1), (c2, ChessPiece::Bishop, s2)]
                if c1 != c2 && (s1.file() + s1.rank()) % 2 == (s2.file() + s2.rank()) % 2 =>
            {
                true
            }
            _ => false,
        }
    }

    fn king_square(&self, color: ChessColor) -> Option<ChessSquare> {
        for rank in 0..8u8 {
            for file in 0..8u8 {
                if let Some(square) = ChessSquare::new(file, rank) {
                    if self.piece_at(square) == Some((color, ChessPiece::King)) {
                        return Some(square);
                    }
                }
            }
        }
        None
    }

    fn square_from(file: i16, rank: i16) -> Option<ChessSquare> {
        if (0..8).contains(&file) && (0..8).contains(&rank) {
            ChessSquare::new(file as u8, rank as u8)
        } else {
            None
        }
    }

    fn is_square_attacked(&self, target: ChessSquare, by: ChessColor) -> bool {
        let file = target.file() as i16;
        let rank = target.rank() as i16;

        // Pawns: a white attacker sits one rank below the target, a
        // black attacker one rank above it, one file aside.
        let pawn_rank = match by {
            ChessColor::White => rank - 1,
            ChessColor::Black => rank + 1,
        };
        for df in [-1i16, 1] {
            if let Some(sq) = Self::square_from(file + df, pawn_rank) {
                if self.piece_at(sq) == Some((by, ChessPiece::Pawn)) {
                    return true;
                }
            }
        }

        // Knights.
        for (df, dr) in [
            (1, 2),
            (2, 1),
            (2, -1),
            (1, -2),
            (-1, -2),
            (-2, -1),
            (-2, 1),
            (-1, 2),
        ] {
            if let Some(sq) = Self::square_from(file + df, rank + dr) {
                if self.piece_at(sq) == Some((by, ChessPiece::Knight)) {
                    return true;
                }
            }
        }

        // King.
        for df in [-1i16, 0, 1] {
            for dr in [-1i16, 0, 1] {
                if df == 0 && dr == 0 {
                    continue;
                }
                if let Some(sq) = Self::square_from(file + df, rank + dr) {
                    if self.piece_at(sq) == Some((by, ChessPiece::King)) {
                        return true;
                    }
                }
            }
        }

        // Sliding pieces: walk each ray from the target; the first piece
        // met decides.
        const ORTHOGONAL: [(i16, i16); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        const DIAGONAL: [(i16, i16); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
        for (df, dr) in ORTHOGONAL {
            if self.ray_attacked(
                file,
                rank,
                df,
                dr,
                by,
                &[ChessPiece::Rook, ChessPiece::Queen],
            ) {
                return true;
            }
        }
        for (df, dr) in DIAGONAL {
            if self.ray_attacked(
                file,
                rank,
                df,
                dr,
                by,
                &[ChessPiece::Bishop, ChessPiece::Queen],
            ) {
                return true;
            }
        }

        false
    }

    fn ray_attacked(
        &self,
        file: i16,
        rank: i16,
        df: i16,
        dr: i16,
        by: ChessColor,
        attackers: &[ChessPiece],
    ) -> bool {
        let mut step = 1i16;
        while let Some(sq) = Self::square_from(file + df * step, rank + dr * step) {
            if let Some((color, piece)) = self.piece_at(sq) {
                return color == by && attackers.contains(&piece);
            }
            step += 1;
        }
        false
    }
}

impl Default for ChessBoard {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for ChessBoard {
    /// Structural equality: internal position plus the uncapped
    /// halfmove and fullmove counters. Distinct from FIDE repetition
    /// identity ([`ChessBoard::same_position`]).
    fn eq(&self, other: &Self) -> bool {
        self.halfmove_clock_uncapped == other.halfmove_clock_uncapped && self.inner == other.inner
    }
}

/// Test-only differential oracle: the internal engine's own FIDE
/// `same_position`. Used by crate-internal seeded/crafted differential
/// tests to cross-check the project-owned [`RepetitionKey`] identity
/// (Phase 1 M2 tripwire). Not part of the production or public API.
#[cfg(test)]
pub(crate) fn engine_same_position_for_test(a: &ChessBoard, b: &ChessBoard) -> bool {
    a.inner.same_position(&b.inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChessColor::*, PromotionPiece};

    const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

    fn sq(name: &str) -> ChessSquare {
        ChessSquare::parse(name).unwrap()
    }

    fn mv(uci: &str) -> ChessMove {
        ChessMove::parse_uci(uci).unwrap()
    }

    fn play(board: &ChessBoard, uci: &str) -> ChessBoard {
        board.apply(mv(uci)).unwrap()
    }

    /// Fast internal perft over the private board (movegen-relevant
    /// state only; counters do not affect move generation).
    fn perft(board: &Board, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let mut moves = Vec::new();
        board.generate_moves(|piece_moves: PieceMoves| {
            for m in piece_moves {
                moves.push(m);
            }
            false
        });
        if depth == 1 {
            return moves.len() as u64;
        }
        moves
            .iter()
            .map(|m| {
                let mut next = board.clone();
                next.play_unchecked(*m);
                perft(&next, depth - 1)
            })
            .sum()
    }

    #[test]
    fn perft_startpos_depths_1_to_5() {
        let board = Board::default();
        assert_eq!(perft(&board, 1), 20);
        assert_eq!(perft(&board, 2), 400);
        assert_eq!(perft(&board, 3), 8_902);
        assert_eq!(perft(&board, 4), 197_281);
        assert_eq!(perft(&board, 5), 4_865_609);
    }

    #[test]
    fn perft_kiwipete_depths_1_to_4() {
        let board: Board = KIWIPETE.parse().unwrap();
        assert_eq!(perft(&board, 1), 48);
        assert_eq!(perft(&board, 2), 2_039);
        assert_eq!(perft(&board, 3), 97_862);
        assert_eq!(perft(&board, 4), 4_085_603);
    }

    #[test]
    #[ignore = "release-mode gate: cargo test --release -p chess-core --lib -- --ignored"]
    fn perft_kiwipete_depth_5_release() {
        let board: Board = KIWIPETE.parse().unwrap();
        assert_eq!(perft(&board, 5), 193_690_690);
    }

    #[test]
    fn checkmate_winner_is_black() {
        // Fool's mate: 1.f3 e5 2.g4 Qh4#
        let mut board = ChessBoard::new();
        for uci in ["f2f3", "e7e5", "g2g4", "d8h4"] {
            board = play(&board, uci);
        }
        assert_eq!(
            board.position_status(),
            PositionStatus::Checkmate { winner: Black }
        );
        assert!(board.is_in_check(White));
        assert!(!board.is_in_check(Black));
    }

    #[test]
    fn checkmate_winner_is_white() {
        // Scholar's mate: 1.e4 e5 2.Bc4 Nc6 3.Qh5 Nf6 4.Qxf7#
        let mut board = ChessBoard::new();
        for uci in ["e2e4", "e7e5", "f1c4", "b8c6", "d1h5", "g8f6", "h5f7"] {
            board = play(&board, uci);
        }
        assert_eq!(
            board.position_status(),
            PositionStatus::Checkmate { winner: White }
        );
        assert!(board.is_in_check(Black));
    }

    #[test]
    fn stalemate_status() {
        // Black king h8: g8, g7, h7 are all covered by Qf7, h8 itself is not attacked.
        let board = ChessBoard::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        assert_eq!(board.position_status(), PositionStatus::Stalemate);
        assert!(!board.is_in_check(Black));
    }

    #[test]
    fn check_status_and_both_colors() {
        // White to move and in check from Re2.
        let board = ChessBoard::from_fen("4k3/8/8/8/8/8/4r3/4K3 w - - 0 1").unwrap();
        assert_eq!(board.position_status(), PositionStatus::Check);
        assert!(board.is_in_check(White));
        assert!(!board.is_in_check(Black));

        // Black to move and in check from Re7: either color is evaluated
        // by the same attack scan, whichever side is to move. (A legally
        // reachable position never has the non-side-to-move king in check,
        // and the engine's FEN validation rejects such placements.)
        let board = ChessBoard::from_fen("4k3/4R3/8/8/8/8/8/4K3 b - - 0 1").unwrap();
        assert!(board.is_in_check(Black));
        assert!(!board.is_in_check(White));
        assert_eq!(board.position_status(), PositionStatus::Check);

        // After White delivers check, it is Black to move and the same
        // query answers for both colors.
        let board = ChessBoard::from_fen("4k3/8/8/8/8/8/8/4K2R w - - 0 1").unwrap();
        let board = play(&board, "h1h8");
        assert!(board.is_in_check(Black));
        assert!(!board.is_in_check(White));
    }

    #[test]
    fn castling_rights_are_per_color() {
        let board = ChessBoard::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w Kq - 0 1").unwrap();
        assert_eq!(
            board.castling_rights(),
            ChessCastleRights {
                white_kingside: true,
                white_queenside: false,
                black_kingside: false,
                black_queenside: true,
            }
        );
        assert_eq!(
            board.castling_rights_for(White),
            ChessCastleRights {
                white_kingside: true,
                white_queenside: false,
                black_kingside: false,
                black_queenside: false,
            }
        );
        assert_eq!(
            board.castling_rights_for(Black),
            ChessCastleRights {
                white_kingside: false,
                white_queenside: false,
                black_kingside: false,
                black_queenside: true,
            }
        );
        // Startpos: all four rights held.
        assert_eq!(
            ChessBoard::new().castling_rights(),
            ChessCastleRights {
                white_kingside: true,
                white_queenside: true,
                black_kingside: true,
                black_queenside: true,
            }
        );
    }

    #[test]
    fn castling_rights_lost_by_king_rook_and_rook_capture() {
        let fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        // King move loses both white rights; black unchanged.
        let board = play(&ChessBoard::from_fen(fen).unwrap(), "e1e2");
        let rights = board.castling_rights();
        assert!(!rights.white_kingside && !rights.white_queenside);
        assert!(rights.black_kingside && rights.black_queenside);

        // Moving the h1 rook loses only kingside.
        let board = play(&ChessBoard::from_fen(fen).unwrap(), "h1h2");
        let rights = board.castling_rights();
        assert!(!rights.white_kingside && rights.white_queenside);

        // Capturing the a1 rook with ...Rxa1 loses white queenside and
        // (black rook left a8) black queenside.
        let board = ChessBoard::from_fen("r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1").unwrap();
        let board = play(&board, "a8a1");
        let rights = board.castling_rights();
        assert!(rights.white_kingside && !rights.white_queenside);
        assert!(rights.black_kingside && !rights.black_queenside);
    }

    #[test]
    fn castling_moves_king_and_rook() {
        let fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        let board = play(&ChessBoard::from_fen(fen).unwrap(), "e1g1");
        assert_eq!(board.piece_at(sq("g1")), Some((White, ChessPiece::King)));
        assert_eq!(board.piece_at(sq("f1")), Some((White, ChessPiece::Rook)));
        assert_eq!(board.piece_at(sq("e1")), None);
        assert_eq!(board.piece_at(sq("h1")), None);

        let board = play(&ChessBoard::from_fen(fen).unwrap(), "e1c1");
        assert_eq!(board.piece_at(sq("c1")), Some((White, ChessPiece::King)));
        assert_eq!(board.piece_at(sq("d1")), Some((White, ChessPiece::Rook)));
    }

    #[test]
    fn castling_through_check_is_illegal() {
        // Black rook f2 attacks f1: O-O passes through check.
        let board = ChessBoard::from_fen("r3k2r/8/8/8/8/8/5r2/R3K2R w KQkq - 0 1").unwrap();
        assert!(!board.is_legal_move(mv("e1g1")));
        let before = board.to_fen();
        assert_eq!(
            board.apply(mv("e1g1")),
            Err(ChessError::IllegalMove(mv("e1g1")))
        );
        assert_eq!(board.to_fen(), before);
    }

    #[test]
    fn en_passant_square_for_white_to_move() {
        // After 1.e4 a6 2.e5 d5, en-passant target is d6.
        let mut board = ChessBoard::new();
        for uci in ["e2e4", "a7a6", "e4e5", "d7d5"] {
            board = play(&board, uci);
        }
        assert_eq!(board.en_passant(), Some(sq("d6")));
        // exd6 e.p. is legal and removes the d5 pawn.
        let board = play(&board, "e5d6");
        assert_eq!(board.piece_at(sq("d6")), Some((White, ChessPiece::Pawn)));
        assert_eq!(board.piece_at(sq("d5")), None);
    }

    #[test]
    fn en_passant_square_for_black_to_move() {
        let board =
            ChessBoard::from_fen("rnbqkbnr/pppp1ppp/8/8/3Pp3/8/PPP1PPPP/RNBQKBNR b KQkq d3 0 2")
                .unwrap();
        assert_eq!(board.en_passant(), Some(sq("d3")));
        let board = play(&board, "e4d3");
        assert_eq!(board.piece_at(sq("d3")), Some((Black, ChessPiece::Pawn)));
        assert_eq!(board.piece_at(sq("d4")), None);
    }

    #[test]
    fn en_passant_exposing_king_is_illegal() {
        // White K a5, pawns b5/c5, black rook h5 on the same rank:
        // bxc6 e.p. removes both pawns from rank 5 and exposes Ka5.
        let pinned = ChessBoard::from_fen("k7/8/8/KPp4r/8/8/8/8 w - c6 0 2").unwrap();
        assert!(!pinned.is_legal_move(mv("b5c6")));
        // Without the rook the same capture is legal.
        let free = ChessBoard::from_fen("k7/8/8/KPp5/8/8/8/8 w - c6 0 2").unwrap();
        assert!(free.is_legal_move(mv("b5c6")));
    }

    #[test]
    fn promotions_all_four_and_capture_promotion() {
        let board = ChessBoard::from_fen("8/P7/8/8/8/8/k6K/8 w - - 0 1").unwrap();
        for (uci, piece) in [
            ("a7a8q", ChessPiece::Queen),
            ("a7a8r", ChessPiece::Rook),
            ("a7a8b", ChessPiece::Bishop),
            ("a7a8n", ChessPiece::Knight),
        ] {
            let next = play(&board, uci);
            assert_eq!(next.piece_at(sq("a8")), Some((White, piece)), "{uci}");
        }
        // Capture-promotion.
        let board = ChessBoard::from_fen("1r6/P7/8/8/8/8/k6K/8 w - - 0 1").unwrap();
        let next = play(&board, "a7b8q");
        assert_eq!(next.piece_at(sq("b8")), Some((White, ChessPiece::Queen)));
        assert_eq!(next.halfmove_clock(), 0);
    }

    #[test]
    fn invalid_promotions_are_rejected_by_the_type() {
        assert!(ChessMove::parse_uci("a7a8k").is_err());
        assert!(ChessMove::parse_uci("a7a8p").is_err());
        assert!(ChessMove::parse_uci("a7a8x").is_err());
        assert_eq!(PromotionPiece::from_chess_piece(ChessPiece::King), None);
        assert_eq!(PromotionPiece::from_chess_piece(ChessPiece::Pawn), None);
        assert_eq!(
            PromotionPiece::from_chess_piece(ChessPiece::Queen),
            Some(PromotionPiece::Queen)
        );
    }

    #[test]
    fn halfmove_over_100_round_trips_and_updates() {
        let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 150 80";
        let board = ChessBoard::from_fen(fen).unwrap();
        assert_eq!(board.halfmove_clock(), 150);
        assert_eq!(board.fullmove_number(), 80);
        assert_eq!(board.to_fen(), fen);
        assert_eq!(ChessBoard::from_fen(&board.to_fen()).unwrap(), board);

        // Quiet move increments beyond 100.
        let board = play(&board, "g1f3");
        assert_eq!(board.halfmove_clock(), 151);
        assert!(board.to_fen().ends_with(" 151 80"));

        // Pawn move resets.
        let board = ChessBoard::from_fen(fen).unwrap();
        let board = play(&board, "e2e4");
        assert_eq!(board.halfmove_clock(), 0);

        // Capture resets.
        let board =
            ChessBoard::from_fen("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 149 2")
                .unwrap();
        let board = play(&board, "e4d5");
        assert_eq!(board.halfmove_clock(), 0);
    }

    #[test]
    fn fen_invalid_inputs_are_errors_not_panics() {
        for fen in [
            "",
            "not a fen",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - abc 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - -1 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 extra",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQk 0 1",
            // Chess960/Shredder-FEN castling letters are rejected (amendment D).
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1",
            "8/8/8/8/8/8/8/8 w - - 0 1",
        ] {
            assert!(
                ChessBoard::from_fen(fen).is_err(),
                "expected error for {fen:?}"
            );
        }
    }

    #[test]
    fn illegal_move_leaves_board_unchanged() {
        let board = ChessBoard::new();
        let before = board.to_fen();
        assert_eq!(
            board.apply(mv("e2e5")),
            Err(ChessError::IllegalMove(mv("e2e5")))
        );
        assert_eq!(board.to_fen(), before);
    }

    #[test]
    fn piece_at_reports_occupants_and_empty_squares() {
        let board = ChessBoard::new();
        assert_eq!(board.piece_at(sq("e1")), Some((White, ChessPiece::King)));
        assert_eq!(board.piece_at(sq("d8")), Some((Black, ChessPiece::Queen)));
        assert_eq!(board.piece_at(sq("e4")), None);
    }

    #[test]
    fn structural_equality_includes_counters_unlike_same_position() {
        let a = ChessBoard::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 100 60").unwrap();
        let b = ChessBoard::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 101 60").unwrap();
        assert_ne!(a, b);
        assert!(a.same_position(&b));
    }

    // ---- M1 verification: differential `is_in_check` tests ----
    //
    // The project-owned attack scan is compared against the internal
    // engine's `checkers()` bitboard (which covers the side to move)
    // on legally reachable FEN positions, for every attacker type.
    // The expected value for the non-side-to-move color (always the
    // complement of check in these positions, since a reachable
    // position never has that king in check) is asserted by hand.

    /// Assert `is_in_check` for both colors, and differentially
    /// against the engine's `checkers()` for the side to move.
    fn assert_check(fen: &str, white_in_check: bool, black_in_check: bool) {
        let board = ChessBoard::from_fen(fen)
            .unwrap_or_else(|e| panic!("FEN should be valid ({e}): {fen}"));
        assert_eq!(
            board.is_in_check(White),
            white_in_check,
            "white king, FEN: {fen}"
        );
        assert_eq!(
            board.is_in_check(Black),
            black_in_check,
            "black king, FEN: {fen}"
        );
        // Differential check for the side to move against the engine.
        let engine: Board = fen.parse().unwrap();
        assert_eq!(
            board.is_in_check(board.side_to_move()),
            !engine.checkers().is_empty(),
            "differential vs engine checkers(), FEN: {fen}"
        );
    }

    #[test]
    fn is_in_check_pawn_attacks_both_colors() {
        // Black pawn d2 attacks e1 (white king), white to move.
        assert_check("4k3/8/8/8/8/8/3p4/4K3 w - - 0 1", true, false);
        // White pawn d7 attacks e8 (black king), black to move.
        assert_check("4k3/3P4/8/8/8/8/8/4K3 b - - 0 1", false, true);
        // Pawn one rank too far away attacks neither neighboring king:
        // black pawn d3 attacks c2/e2, not e1.
        assert_check("4k3/8/8/8/8/3p4/8/4K3 w - - 0 1", false, false);
        // Same placement with colors swapped and sides swapped:
        // white pawn d6 attacks c7/e7, not e8.. use d6 vs Ke8 -> false,
        // and white pawn e7 would attack but d6 does not reach e8.
        assert_check("4k3/8/3P4/8/8/8/8/4K3 b - - 0 1", false, false);
    }

    #[test]
    fn is_in_check_knight_attacks_both_colors() {
        // Black knight f3 attacks e1 (white king), white to move.
        assert_check("4k3/8/8/8/8/5n2/8/4K3 w - - 0 1", true, false);
        // White knight f6 attacks e8 (black king), black to move.
        assert_check("4k3/8/5N2/8/8/8/8/4K3 b - - 0 1", false, true);
        // Black knight d2 attacks b1/b3/c4/e4/f3/f1 — not e1.
        assert_check("4k3/8/8/8/8/8/3n4/4K3 w - - 0 1", false, false);
        // White knight g7 attacks e8 and e6/f5/h5 — use a knight that
        // misses: knight e6 attacks d8/f8/g7/g5/f4/d4/c7/c5, not e8.
        assert_check("4k3/8/4N3/8/8/8/8/4K3 b - - 0 1", false, false);
    }

    #[test]
    fn is_in_check_king_attacks() {
        // Kings two squares apart attack nothing: black king on e3
        // covers d2/e2/f2/d3/f3/d4/e4/f4, not e1.
        assert_check("8/8/8/8/8/4k3/8/4K3 w - - 0 1", false, false);
        assert_check("4k3/8/8/8/8/8/8/4K3 w - - 0 1", false, false);
        // Adjacent kings are unreachable in legal play. The engine's
        // FEN validator does not count king attacks in its checkers
        // calculation, so this FEN is accepted; the project-owned scan
        // must still report both kings in check (king-offset branch).
        // (No differential assertion here: the engine's `checkers()`
        // excludes king attacks by construction.)
        for fen in [
            "8/8/8/8/8/8/4k3/4K3 w - - 0 1",
            "8/8/8/8/8/8/4k3/4K3 b - - 0 1",
        ] {
            let board = ChessBoard::from_fen(fen).unwrap();
            assert!(board.is_in_check(White), "{fen}");
            assert!(board.is_in_check(Black), "{fen}");
        }
    }

    #[test]
    fn is_in_check_sliding_pieces_both_colors() {
        // Rook on the e-file checking White (existing case, now also
        // differentially checked).
        assert_check("4k3/4r3/8/8/8/8/8/4K3 w - - 0 1", true, false);
        // Rook on the e-file checking Black, black to move.
        assert_check("4k3/8/8/8/8/8/4R3/4K3 b - - 0 1", false, true);
        // Bishop b4 checking White along b4-c3-d2-e1.
        assert_check("4k3/8/8/8/1b6/8/8/4K3 w - - 0 1", true, false);
        // Bishop c5 checking Black along c5-d6-e7-f8? No: white bishop
        // on b5 attacks e8 along b5-c6-d7-e8.
        assert_check("4k3/8/8/1B6/8/8/8/4K3 b - - 0 1", false, true);
        // Queen h4 checking White along the diagonal h4-g3-f2-e1.
        assert_check("4k3/8/8/8/7q/8/8/4K3 w - - 0 1", true, false);
        // Queen h5 checking Black along h5-g6-f7-e8.
        assert_check("4k3/8/8/7Q/8/8/8/4K3 b - - 0 1", false, true);
        // Queen on the same file, far away, checking Black.
        assert_check("4k3/8/8/8/8/8/8/2K1Q3 b - - 0 1", false, true);
        // Slider aligned with the king but on the wrong ray kind:
        // rook a8 bears on the a-file/rank 8 only; black king e8 is on
        // rank 8 with empty squares between, so this *is* check —
        // use a bishop on a8 instead: a8 diagonal is b7..h1, not e8.
        assert_check("b3k3/8/8/8/8/8/8/4K3 b - - 0 1", false, false);
        // Rook beside (not on line with) the king: rook a1, white king
        // e1 is on rank 1 — that is check; move king off rank: Ke2.
        assert_check("4k3/8/8/8/8/8/4K3/r7 w - - 0 1", false, false);
    }

    #[test]
    fn is_in_check_blockers_stop_sliding_attacks() {
        // Black rook e8, black pawn e5 between it and White king e1:
        // the pawn (attacker's own piece) blocks the rook's ray.
        assert_check("k3r3/8/8/4p3/8/8/8/4K3 w - - 0 1", false, false);
        // Same without the pawn: check.
        assert_check("k3r3/8/8/8/8/8/8/4K3 w - - 0 1", true, false);
        // Defender's own piece blocks: white pawn e2 between black
        // rook e8 and white king e1.
        assert_check("k3r3/8/8/8/8/8/4P3/4K3 w - - 0 1", false, false);
        // Bishop b4 to White king e1 blocked by a pawn on c3.
        assert_check("4k3/8/8/8/1b6/2p5/8/4K3 w - - 0 1", false, false);
        // Same diagonal without the pawn: check (above), and with a
        // piece on d2 (the last square before the king): also blocked.
        assert_check("4k3/8/8/8/1b6/8/3P4/4K3 w - - 0 1", false, false);
        // Queen h4 blocked by a pawn on f2 along the diagonal.
        assert_check("4k3/8/8/8/7q/8/5P2/4K3 w - - 0 1", false, false);
        // A blocker *behind* the king does not matter: black rook e8,
        // white king e4, nothing between -> check.
        assert_check("k3r3/8/8/8/4K3/8/8/8 w - - 0 1", true, false);
    }

    #[test]
    fn is_in_check_pinned_enemy_piece_still_attacks() {
        // FIDE 3.1.2: a pinned piece still attacks its squares.
        // Black bishop d6 is pinned to the black king h6 by the white
        // rook a6 along rank 6, yet the bishop attacks e5, where the
        // white king sits. White (to move) is in check from the bishop,
        // while the black king itself is *not* in check: the bishop
        // blocks the rook's ray.
        let fen = "8/8/R2b3k/4K3/8/8/8/8 w - - 0 1";
        assert_check(fen, true, false);
        // Control: with the pinning rook removed the attack is unchanged.
        assert_check("8/8/3b3k/4K3/8/8/8/8 w - - 0 1", true, false);
        // Control: white king off the bishop's diagonal (e4) is not
        // attacked, in the pinned position.
        assert_check("8/8/R2b3k/8/4K3/8/8/8 w - - 0 1", false, false);
        // The pin is real: with Black to move (white king safely on e4),
        // every bishop move leaves rank 6 and would expose the black
        // king to the rook, so no move from d6 is legal — yet the
        // bishop still attacks e5 (square occupancy, not legality).
        let board = ChessBoard::from_fen("8/8/R2b3k/8/4K3/8/8/8 b - - 0 1").unwrap();
        assert!(
            board.legal_moves().iter().all(|m| m.from != sq("d6")),
            "pinned bishop must have no legal moves: {:?}",
            board.legal_moves()
        );
        assert!(!board.is_in_check(White));
        assert!(!board.is_in_check(Black));
    }

    #[test]
    fn is_in_check_lone_kings_no_check() {
        // A board without a king of a color cannot be built through
        // FEN or the engine builder (exactly one king per color is
        // required), so the missing-king `false` branch in
        // `is_in_check` is defensive-only; see the M1 report. The
        // closest reachable analogue: bare kings, no check either way.
        assert_check("4k3/8/8/8/8/8/8/4K3 w - - 0 1", false, false);
        assert_check("4k3/8/8/8/8/8/8/4K3 b - - 0 1", false, false);
    }
}
