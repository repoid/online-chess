//! Standard Algebraic Notation (SAN): generation and parsing.
//!
//! Implemented on [`ChessBoard`] (which owns the pre-move position the
//! notation is resolved against) and, for recorded games, on
//! [`GameHistory`] (per-ply helpers).
//!
//! ## Generation ([`ChessBoard::to_san`])
//!
//! Minimal standard SAN: pawn moves with capture origin file, piece
//! letters, captures marked `x`, disambiguation (file, rank, or both)
//! exactly when another piece of the same kind can legally move to the
//! same destination, `O-O`/`O-O-O` castling, `=Q`/`=R`/`=B`/`=N`
//! promotions, and a trailing `+`/`#` taken from the *resulting*
//! position's status (true checkmate, not mere attack detection).
//! Commentary annotations (`!`, `?`) are never generated.
//!
//! ## Parsing ([`ChessBoard::parse_san`])
//!
//! The notation is tokenized and then resolved against the position's
//! legal moves; it is never trusted as a string transformation. Rules:
//!
//! * Resolution must find exactly one matching legal move. Zero matches
//!   (illegal move, wrong piece, wrong capture marker) and multiple
//!   matches (ambiguous notation) are [`ChessError::InvalidSan`].
//! * The capture marker `x` must be present exactly when the move is a
//!   capture (en passant counts as a capture). Promotion requires an
//!   uppercase `=Q`/`=R`/`=B`/`=N` suffix. Piece letters and the
//!   destination file are uppercase/lowercase as in standard SAN.
//! * Castling must be written `O-O`/`O-O-O` (digit-zero `0-0`/`0-0-0`
//!   spellings are accepted on input). A castling king move written as
//!   an ordinary king move (`Kg1` from e1) never matches.
//! * Over-disambiguation is accepted when it still resolves uniquely.
//! * A supplied `+`/`#` suffix must be exactly right (`+` = check but
//!   not mate, `#` = mate); an absent suffix is accepted. Generation
//!   always emits the correct suffix.
//! * Decision: one or two trailing annotation glyphs from `!`/`?`
//!   (after any `+`/`#`) are accepted and ignored — they are PGN-style
//!   commentary, not part of move identity. More than two is malformed.
//!
//! All parse failures are [`ChessError::InvalidSan`] with a descriptive
//! reason; generation failures are [`ChessError::IllegalMove`].

use crate::{
    ChessBoard, ChessColor, ChessError, ChessMove, ChessPiece, ChessResult, ChessSquare,
    GameHistory, PositionStatus, PromotionPiece,
};

fn file_char(file: u8) -> char {
    (b'a' + file) as char
}

fn rank_char(rank: u8) -> char {
    (b'1' + rank) as char
}

fn piece_letter(piece: ChessPiece) -> char {
    match piece {
        ChessPiece::Pawn => 'P',
        ChessPiece::Knight => 'N',
        ChessPiece::Bishop => 'B',
        ChessPiece::Rook => 'R',
        ChessPiece::Queen => 'Q',
        ChessPiece::King => 'K',
    }
}

fn piece_from_letter(c: char) -> Option<ChessPiece> {
    match c {
        'N' => Some(ChessPiece::Knight),
        'B' => Some(ChessPiece::Bishop),
        'R' => Some(ChessPiece::Rook),
        'Q' => Some(ChessPiece::Queen),
        'K' => Some(ChessPiece::King),
        _ => None,
    }
}

fn promotion_letter(promotion: PromotionPiece) -> char {
    match promotion {
        PromotionPiece::Queen => 'Q',
        PromotionPiece::Rook => 'R',
        PromotionPiece::Bishop => 'B',
        PromotionPiece::Knight => 'N',
    }
}

fn promotion_from_letter(c: char) -> Option<PromotionPiece> {
    match c {
        'Q' => Some(PromotionPiece::Queen),
        'R' => Some(PromotionPiece::Rook),
        'B' => Some(PromotionPiece::Bishop),
        'N' => Some(PromotionPiece::Knight),
        _ => None,
    }
}

/// Castling side of a legal king move (`true` = kingside), if `mv` is a
/// castling move for `piece`. Standard chess only: the king starts on
/// the e-file of its home rank and moves two files. In public move
/// space no non-castling king move can do that, so the square pattern
/// identifies castling exactly.
fn castling_kingside(piece: ChessPiece, mv: ChessMove) -> Option<bool> {
    if piece != ChessPiece::King || mv.from.file() != 4 || mv.from.rank() != mv.to.rank() {
        return None;
    }
    match mv.to.file() {
        6 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// Is `mv` (by `piece`) a capture in `board`? En passant counts: a pawn
/// moving diagonally onto the position's en-passant target.
fn is_capture(board: &ChessBoard, mv: ChessMove, piece: ChessPiece) -> bool {
    board.piece_at(mv.to).is_some()
        || (piece == ChessPiece::Pawn
            && mv.from.file() != mv.to.file()
            && board.en_passant() == Some(mv.to))
}

/// Check/checkmate suffix of `mv` played from `board`, from the
/// resulting position's status (checkmate only when the side to move
/// is actually checkmated — never from attack detection alone).
/// The caller has established that `mv` is legal, so `apply` succeeds.
fn suffix_after(board: &ChessBoard, mv: ChessMove) -> Option<char> {
    let next = board.apply(mv).expect("legal move applies");
    match next.position_status() {
        PositionStatus::Checkmate { .. } => Some('#'),
        PositionStatus::Check => Some('+'),
        _ => None,
    }
}

impl ChessBoard {
    /// Standard Algebraic Notation for `mv` in this position.
    ///
    /// `mv` must be legal here; otherwise
    /// [`ChessError::IllegalMove`] is returned and nothing changes.
    /// Disambiguation is minimal (see the module docs), and the
    /// trailing `+`/`#`, when present, is computed from the position
    /// resulting from `mv`.
    pub fn to_san(&self, mv: ChessMove) -> ChessResult<String> {
        let legal = self.legal_moves();
        if !legal.contains(&mv) {
            return Err(ChessError::IllegalMove(mv));
        }
        let (_, piece) = self
            .piece_at(mv.from)
            .expect("a legal move starts on a piece of the side to move");
        let capture = is_capture(self, mv, piece);
        let dest = mv.to.to_algebraic();

        let mut out = String::new();
        if let Some(kingside) = castling_kingside(piece, mv) {
            out.push_str(if kingside { "O-O" } else { "O-O-O" });
        } else if piece == ChessPiece::Pawn {
            if capture {
                out.push(file_char(mv.from.file()));
                out.push('x');
            }
            out.push_str(&dest);
            if let Some(promotion) = mv.promotion {
                out.push('=');
                out.push(promotion_letter(promotion));
            }
        } else {
            out.push(piece_letter(piece));
            // Rivals: other legal moves by the same piece kind to the
            // same destination (promotions are pawns, handled above;
            // castling is handled above, and only one king exists).
            let rivals: Vec<ChessMove> = legal
                .iter()
                .copied()
                .filter(|other| {
                    *other != mv
                        && other.to == mv.to
                        && self.piece_at(other.from).map(|(_, p)| p) == Some(piece)
                })
                .collect();
            if !rivals.is_empty() {
                let same_file = rivals.iter().any(|o| o.from.file() == mv.from.file());
                let same_rank = rivals.iter().any(|o| o.from.rank() == mv.from.rank());
                if !same_file {
                    out.push(file_char(mv.from.file()));
                } else if !same_rank {
                    out.push(rank_char(mv.from.rank()));
                } else {
                    out.push(file_char(mv.from.file()));
                    out.push(rank_char(mv.from.rank()));
                }
            }
            if capture {
                out.push('x');
            }
            out.push_str(&dest);
        }

        if let Some(suffix) = suffix_after(self, mv) {
            out.push(suffix);
        }
        Ok(out)
    }

    /// Resolve `san` against this position's legal moves.
    ///
    /// Returns the unique matching move, or
    /// [`ChessError::InvalidSan`] describing why the notation is
    /// malformed, ambiguous, illegal here, or carries a wrong
    /// `+`/`#` suffix. See the module documentation for the full
    /// parsing policy (annotations, suffix optionality, strict
    /// capture/promotion markers, castling spellings).
    pub fn parse_san(&self, san: &str) -> ChessResult<ChessMove> {
        let invalid = |reason: String| ChessError::InvalidSan(reason);

        let mut core = san.trim();
        if core.is_empty() {
            return Err(invalid("empty SAN notation".to_string()));
        }

        // Trailing commentary annotations: 1-2 glyphs of '!'/'?' after
        // the move (and its suffix) are accepted and ignored.
        let annotation_len = core
            .chars()
            .rev()
            .take_while(|c| *c == '!' || *c == '?')
            .count();
        if annotation_len > 2 {
            return Err(invalid(format!(
                "too many trailing annotation glyphs in `{san}`"
            )));
        }
        if annotation_len > 0 {
            core = &core[..core.len() - annotation_len];
        }

        // Optional check/checkmate suffix; validated below when present.
        let mut suffix: Option<char> = None;
        if let Some(stripped) = core.strip_suffix('+').or_else(|| core.strip_suffix('#')) {
            suffix = core.chars().last();
            core = stripped;
        }
        if core.is_empty() {
            return Err(invalid(format!("missing move in `{san}`")));
        }

        let validate_suffix = |mv: ChessMove| -> ChessResult<ChessMove> {
            if let Some(given) = suffix {
                let actual = suffix_after(self, mv);
                if actual != Some(given) {
                    let expected = actual.unwrap_or('-');
                    return Err(invalid(format!(
                        "wrong suffix '{given}' in `{san}`: this move is \
                         '{expected}' (check is '+', checkmate is '#')"
                    )));
                }
            }
            Ok(mv)
        };

        // Castling must use castling notation.
        let kingside = match core {
            "O-O" | "0-0" => Some(true),
            "O-O-O" | "0-0-0" => Some(false),
            _ => None,
        };
        if let Some(kingside) = kingside {
            let rank = match self.side_to_move() {
                ChessColor::White => 0,
                ChessColor::Black => 7,
            };
            let from = ChessSquare::new(4, rank).expect("e-file home square");
            let to = ChessSquare::new(if kingside { 6 } else { 2 }, rank)
                .expect("castling destination on the board");
            let mv = ChessMove::new(from, to, None);
            if !self.is_legal_move(mv) {
                return Err(invalid(format!(
                    "castling `{san}` is not legal in this position"
                )));
            }
            return validate_suffix(mv);
        }

        // Promotion suffix: exactly '=Q'/'=R'/'=B'/'=N' (uppercase).
        // From here on the parser works in char space (`Vec<char>`), so no
        // byte slicing is performed on `core`. Arbitrary UTF-8 input can
        // therefore never hit a mid-character boundary and panic; it is
        // always rejected as malformed instead.
        let chars: Vec<char> = core.chars().collect();

        let mut promotion: Option<PromotionPiece> = None;
        let mut body: &[char] = &chars;
        if body.len() >= 2 && body[body.len() - 2] == '=' {
            match promotion_from_letter(*body.last().expect("body non-empty")) {
                Some(p) => {
                    promotion = Some(p);
                    body = &body[..body.len() - 2];
                }
                None => {
                    let letter = body.last().expect("body non-empty");
                    return Err(invalid(format!(
                        "invalid promotion piece '={letter}' in `{san}` \
                         (expected =Q, =R, =B, or =N)"
                    )));
                }
            }
        }
        if body.is_empty() {
            return Err(invalid(format!("malformed SAN `{san}`")));
        }

        // Destination square is the final two characters.
        let dest: ChessSquare = {
            if body.len() < 2 {
                return Err(invalid(format!("malformed SAN `{san}`")));
            }
            let ds: String = body[body.len() - 2..].iter().collect();
            ChessSquare::parse(&ds)
                .ok_or_else(|| invalid(format!("invalid destination square `{ds}` in `{san}`")))?
        };
        let head = &body[..body.len() - 2];

        // Optional capture marker directly before the destination.
        let capture = head.last() == Some(&'x');
        let head_body = if capture {
            &head[..head.len() - 1]
        } else {
            head
        };
        if head_body.iter().any(|c| *c == 'x') {
            return Err(invalid(format!("misplaced 'x' in `{san}`")));
        }

        // Head: [piece letter | pawn origin file] [disambiguation].
        let mut piece = ChessPiece::Pawn;
        let mut disambig_file: Option<u8> = None;
        let mut disambig_rank: Option<u8> = None;
        if let Some(&first) = head_body.first() {
            if let Some(kind) = piece_from_letter(first) {
                piece = kind;
                let rest = &head_body[1..];
                match rest.len() {
                    0 => {}
                    1 => {
                        let c = rest[0];
                        if c.is_ascii() && (b'a'..=b'h').contains(&(c as u8)) {
                            disambig_file = Some(c as u8 - b'a');
                        } else if c.is_ascii() && (b'1'..=b'8').contains(&(c as u8)) {
                            disambig_rank = Some(c as u8 - b'1');
                        } else {
                            return Err(invalid(format!("invalid disambiguation in `{san}`")));
                        }
                    }
                    2 => {
                        let (f, r) = (rest[0], rest[1]);
                        if f.is_ascii()
                            && (b'a'..=b'h').contains(&(f as u8))
                            && r.is_ascii()
                            && (b'1'..=b'8').contains(&(r as u8))
                        {
                            disambig_file = Some(f as u8 - b'a');
                            disambig_rank = Some(r as u8 - b'1');
                        } else {
                            return Err(invalid(format!(
                                "invalid disambiguation in `{san}` \
                                 (expected file then rank, e.g. Nf3, Nbd7, Qh4e1)"
                            )));
                        }
                    }
                    _ => {
                        return Err(invalid(format!("disambiguation too long in `{san}`")));
                    }
                }
            } else if head_body.len() == 1
                && first.is_ascii()
                && (b'a'..=b'h').contains(&(first as u8))
            {
                // Pawn capture origin file ("exd5"); a push has no head.
                disambig_file = Some(first as u8 - b'a');
            } else {
                return Err(invalid(format!("malformed SAN `{san}`")));
            }
        }
        if piece == ChessPiece::Pawn && capture && disambig_file.is_none() {
            return Err(invalid(format!(
                "pawn capture needs its origin file in `{san}`"
            )));
        }

        // Resolve against legal moves. Castling moves are excluded:
        // they are reachable only through O-O notation (handled above).
        let side_to_move = self.side_to_move();
        let matches: Vec<ChessMove> = self
            .legal_moves()
            .into_iter()
            .filter(|cand| {
                let Some((_, cand_piece)) = self.piece_at(cand.from) else {
                    return false;
                };
                if castling_kingside(cand_piece, *cand).is_some() {
                    return false;
                }
                if cand_piece != piece || cand.to != dest || cand.promotion != promotion {
                    return false;
                }
                if is_capture(self, *cand, cand_piece) != capture {
                    return false;
                }
                if disambig_file.is_some_and(|f| cand.from.file() != f) {
                    return false;
                }
                if disambig_rank.is_some_and(|r| cand.from.rank() != r) {
                    return false;
                }
                // Legal moves belong to the side to move by construction;
                // the color check keeps the intent explicit.
                self.piece_at(cand.from).map(|(c, _)| c) == Some(side_to_move)
            })
            .collect();

        match matches.as_slice() {
            [] => Err(invalid(format!(
                "no legal move matches SAN `{san}` in this position"
            ))),
            [only] => validate_suffix(*only),
            many => Err(invalid(format!(
                "ambiguous SAN `{san}`: {} legal moves match ({})",
                many.len(),
                many.iter()
                    .map(|m| m.to_uci_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))),
        }
    }
}

impl GameHistory {
    /// SAN of the move played from position `ply` (the move at index
    /// `ply` in [`GameHistory::moves`]), generated from that pre-move
    /// position — so disambiguation and suffixes reflect the board at
    /// the time the move was made. `None` if `ply` is not the index of
    /// a recorded move (i.e. `ply >= self.ply()`).
    pub fn san_at(&self, ply: usize) -> Option<String> {
        let mv = *self.moves().get(ply)?;
        let position = self.position_at(ply)?;
        position.to_san(mv).ok()
    }

    /// SAN for every recorded move, in order. Equivalent to mapping
    /// [`GameHistory::san_at`] over all plies.
    pub fn san_moves(&self) -> Vec<String> {
        (0..self.moves().len())
            .filter_map(|ply| self.san_at(ply))
            .collect()
    }
}
