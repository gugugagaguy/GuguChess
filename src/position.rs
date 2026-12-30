use crate::bitboard::*;
use crate::types::*;
use crate::zobrist::{init, Zobrist};
use std::sync::OnceLock;

static ZOB: OnceLock<Zobrist> = OnceLock::new();

pub fn zob() -> &'static Zobrist {
    ZOB.get_or_init(init)
}

const CASTLE_MASK: [u8; 64] = {
    let mut m = [0xFu8; 64];
    m[0] = 0xF & !CASTLE_WQ;
    m[4] = 0xF & !(CASTLE_WK | CASTLE_WQ);
    m[7] = 0xF & !CASTLE_WK;
    m[56] = 0xF & !CASTLE_BQ;
    m[60] = 0xF & !(CASTLE_BK | CASTLE_BQ);
    m[63] = 0xF & !CASTLE_BK;
    m
};

#[derive(Copy, Clone)]
pub struct Position {
    pub pieces: [Piece; 64],
    pub bb: [u64; 6],
    pub occ: [u64; 2],
    pub king_sq: [Square; 2],
    pub stm: Color,
    pub castling: u8,
    pub ep: Square,
    pub halfmove: u8,
    pub hash: u64,
    pub psq_mg: i32,
    pub psq_eg: i32,
}

impl Position {
    pub fn empty() -> Position {
        Position {
            pieces: [EMPTY; 64],
            bb: [0; 6],
            occ: [0; 2],
            king_sq: [NO_SQ; 2],
            stm: Color::White,
            castling: 0,
            ep: NO_SQ,
            halfmove: 0,
            hash: 0,
            psq_mg: 0,
            psq_eg: 0,
        }
    }

    pub fn startpos() -> Position {
        Position::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap()
    }

    #[inline(always)]
    pub fn pieces_bb(&self, pt: PieceType, color: Color) -> u64 {
        self.bb[pt.index()] & self.occ[color.index()]
    }

    #[inline(always)]
    pub fn piece_at(&self, sq: Square) -> Piece {
        self.pieces[sq as usize]
    }

    #[inline(always)]
    pub fn occupied(&self) -> u64 {
        self.occ[0] | self.occ[1]
    }

    #[inline(always)]
    pub fn attackers_to(&self, sq: Square, occ: u64) -> u64 {
        let pawns = self.bb[PieceType::Pawn.index()];
        (pawn_attacks(Color::White, sq) & self.occ[Color::Black.index()] & pawns)
            | (pawn_attacks(Color::Black, sq) & self.occ[Color::White.index()] & pawns)
            | (knight_attacks(sq) & self.bb[PieceType::Knight.index()])
            | (king_attacks(sq) & self.bb[PieceType::King.index()])
            | (bishop_attacks(sq, occ)
                & (self.bb[PieceType::Bishop.index()] | self.bb[PieceType::Queen.index()]))
            | (rook_attacks(sq, occ)
                & (self.bb[PieceType::Rook.index()] | self.bb[PieceType::Queen.index()]))
    }

    #[inline(always)]
    pub fn is_attacked(&self, sq: Square, by: Color) -> bool {
        self.attackers_to(sq, self.occupied()) & self.occ[by.index()] != 0
    }

    #[inline(always)]
    pub fn is_attacked_occ(&self, sq: Square, occ: u64, by: Color) -> bool {
        self.attackers_to(sq, occ) & self.occ[by.index()] != 0
    }

    #[inline(always)]
    pub fn in_check(&self) -> bool {
        self.is_attacked(self.king_sq[self.stm.index()], self.stm.flip())
    }

    #[inline(always)]
    pub fn gives_check(&self, m: Move) -> bool {
        let mut p = *self;
        p.make_move(m);
        p.is_attacked(p.king_sq[p.stm.index()], p.stm.flip())
    }

    #[inline(always)]
    fn ep_capturable(&self) -> bool {
        // can the side to move capture en passant on self.ep?
        if self.ep == NO_SQ {
            return false;
        }
        let us = self.stm;
        let them = us.flip();
        pawn_attacks(them, self.ep)
            & self.bb[PieceType::Pawn.index()]
            & self.occ[us.index()]
            != 0
    }

    #[inline(always)]
    fn add_piece(&mut self, p: Piece, sq: Square) {
        let color = piece_color(p);
        let pt = piece_type(p);
        self.pieces[sq as usize] = p;
        self.bb[pt.index()] |= bit(sq);
        self.occ[color.index()] |= bit(sq);
        self.hash ^= zob().piece[(color as usize) * 6 + pt.index()][sq as usize];
        if pt == PieceType::King {
            self.king_sq[color.index()] = sq;
        }
        let sign = if color == Color::White { 1 } else { -1 };
        let (m, e) = crate::eval::psq_val(color, pt.index(), sq);
        self.psq_mg += sign * m;
        self.psq_eg += sign * e;
    }

    #[inline(always)]
    fn remove_piece(&mut self, p: Piece, sq: Square) {
        let color = piece_color(p);
        let pt = piece_type(p);
        self.pieces[sq as usize] = EMPTY;
        self.bb[pt.index()] &= !bit(sq);
        self.occ[color.index()] &= !bit(sq);
        self.hash ^= zob().piece[(color as usize) * 6 + pt.index()][sq as usize];
        let sign = if color == Color::White { 1 } else { -1 };
        let (m, e) = crate::eval::psq_val(color, pt.index(), sq);
        self.psq_mg -= sign * m;
        self.psq_eg -= sign * e;
    }

    pub fn make_move(&mut self, m: Move) {
        let from = m.from();
        let to = m.to();
        let flag = m.flag();
        let us = self.stm;
        let them = us.flip();
        let piece = self.pieces[from as usize];
        debug_assert!(piece != EMPTY);
        let pt = piece_type(piece);

        // Remove old castling/ep contributions from the hash
        self.hash ^= zob().castle[self.castling as usize];
        if self.ep_capturable() {
            self.hash ^= zob().ep_file[file_of(self.ep) as usize];
        }
        self.hash ^= zob().side;

        if pt == PieceType::Pawn || m.is_capture() {
            self.halfmove = 0;
        } else {
            self.halfmove = self.halfmove.saturating_add(1);
        }

        // handle capture
        let mut cap_mask_sq = NO_SQ;
        if flag == FLAG_EP {
            let cap_sq = if us == Color::White { to - 8 } else { to + 8 };
            let cap = self.pieces[cap_sq as usize];
            self.remove_piece(cap, cap_sq);
            cap_mask_sq = cap_sq;
        } else if m.is_capture() {
            let cap = self.pieces[to as usize];
            self.remove_piece(cap, to);
            cap_mask_sq = to;
        }

        // move the piece
        self.remove_piece(piece, from);
        let placed = if m.is_promo() {
            make_piece(us, m.promo_pt())
        } else {
            piece
        };
        self.add_piece(placed, to);

        // castling rook move
        match flag {
            FLAG_KCASTLE => {
                let (rf, rt) = if us == Color::White { (7, 5) } else { (63, 61) };
                let rook = self.pieces[rf as usize];
                self.remove_piece(rook, rf);
                self.add_piece(rook, rt);
            }
            FLAG_QCASTLE => {
                let (rf, rt) = if us == Color::White { (0, 3) } else { (56, 59) };
                let rook = self.pieces[rf as usize];
                self.remove_piece(rook, rf);
                self.add_piece(rook, rt);
            }
            _ => {}
        }

        // castling rights
        self.castling &= CASTLE_MASK[from as usize];
        if cap_mask_sq != NO_SQ {
            self.castling &= CASTLE_MASK[cap_mask_sq as usize];
        }

        // en passant square
        self.ep = if flag == FLAG_DOUBLE {
            if us == Color::White {
                from + 8
            } else {
                from - 8
            }
        } else {
            NO_SQ
        };

        self.stm = them;

        // Add new castling/ep contributions
        self.hash ^= zob().castle[self.castling as usize];
        if self.ep_capturable() {
            self.hash ^= zob().ep_file[file_of(self.ep) as usize];
        }
    }

    pub fn make_null_move(&mut self) {
        self.hash ^= zob().castle[self.castling as usize];
        if self.ep_capturable() {
            self.hash ^= zob().ep_file[file_of(self.ep) as usize];
        }
        self.ep = NO_SQ;
        self.stm = self.stm.flip();
        self.hash ^= zob().side;
        self.hash ^= zob().castle[self.castling as usize];
    }

    pub fn is_legal(&self, m: Move) -> bool {
        let us = self.stm;
        let them = us.flip();
        let from = m.from();
        let to = m.to();
        let ksq = self.king_sq[us.index()];

        // Captures: occupancy-based fast path, excluding the captured piece
        // from the enemy occupancy. En passant (captured off-square) simulates.
        if m.is_capture() {
            if m.flag() == FLAG_EP {
                let mut p = *self;
                p.make_move(m);
                return !p.is_attacked(p.king_sq[us.index()], them);
            }
            let occ = self.occupied();
            let occ_after = (occ & !bit(from)) | bit(to);
            let them_occ_after = self.occ[them.index()] & !bit(to);
            let kt = if from == ksq { to } else { ksq };
            return self.attackers_to(kt, occ_after) & them_occ_after == 0;
        }
        // Castling path legality is validated during move generation.
        if m.is_castle() {
            return true;
        }

        let occ = self.occupied();
        let occ_after = (occ & !bit(from)) | bit(to);
        let king_target = if from == ksq { to } else { ksq };
        !self.is_attacked_occ(king_target, occ_after, them)
    }

    pub fn compute_hash(&self) -> u64 {
        let mut h = 0u64;
        for sq in 0..64u8 {
            let p = self.pieces[sq as usize];
            if p != EMPTY {
                let c = piece_color(p);
                let pt = piece_type(p);
                h ^= zob().piece[(c as usize) * 6 + pt.index()][sq as usize];
            }
        }
        h ^= zob().castle[self.castling as usize];
        if self.ep_capturable() {
            h ^= zob().ep_file[file_of(self.ep) as usize];
        }
        if self.stm == Color::Black {
            h ^= zob().side;
        }
        h
    }

    pub fn from_fen(fen: &str) -> Result<Position, String> {
        let mut pos = Position::empty();
        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.len() < 4 {
            return Err("invalid fen".to_string());
        }
        let mut rank = 7i32;
        let mut file = 0i32;
        for ch in parts[0].chars() {
            match ch {
                '/' => {
                    rank -= 1;
                    file = 0;
                }
                '1'..='8' => {
                    file += ch.to_digit(10).unwrap() as i32;
                }
                _ => {
                    let color = if ch.is_ascii_uppercase() {
                        Color::White
                    } else {
                        Color::Black
                    };
                    let pt = match ch.to_ascii_lowercase() {
                        'p' => PieceType::Pawn,
                        'n' => PieceType::Knight,
                        'b' => PieceType::Bishop,
                        'r' => PieceType::Rook,
                        'q' => PieceType::Queen,
                        'k' => PieceType::King,
                        _ => return Err("invalid piece".to_string()),
                    };
                    if !(0..8).contains(&rank) || !(0..8).contains(&file) {
                        return Err("invalid placement".to_string());
                    }
                    let sq = make_sq(file as u8, rank as u8);
                    pos.add_piece(make_piece(color, pt), sq);
                    file += 1;
                }
            }
        }
        pos.stm = if parts[1] == "b" {
            Color::Black
        } else {
            Color::White
        };
        pos.castling = 0;
        if parts[2].contains('K') {
            pos.castling |= CASTLE_WK;
        }
        if parts[2].contains('Q') {
            pos.castling |= CASTLE_WQ;
        }
        if parts[2].contains('k') {
            pos.castling |= CASTLE_BK;
        }
        if parts[2].contains('q') {
            pos.castling |= CASTLE_BQ;
        }
        pos.ep = NO_SQ;
        if parts[3] != "-" {
            let b = parts[3].as_bytes();
            if b.len() >= 2 {
                pos.ep = make_sq(b[0] - b'a', b[1] - b'1');
            }
        }
        pos.halfmove = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
        pos.hash = pos.compute_hash();
        Ok(pos)
    }

    pub fn to_fen(&self) -> String {
        let mut s = String::new();
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                let p = self.pieces[make_sq(file, rank) as usize];
                if p == EMPTY {
                    empty += 1;
                } else {
                    if empty > 0 {
                        s.push_str(&empty.to_string());
                        empty = 0;
                    }
                    let pt = piece_type(p);
                    let c = match pt {
                        PieceType::Pawn => 'p',
                        PieceType::Knight => 'n',
                        PieceType::Bishop => 'b',
                        PieceType::Rook => 'r',
                        PieceType::Queen => 'q',
                        PieceType::King => 'k',
                    };
                    if piece_color(p) == Color::White {
                        s.push(c.to_ascii_uppercase());
                    } else {
                        s.push(c);
                    }
                }
            }
            if empty > 0 {
                s.push_str(&empty.to_string());
            }
            if rank > 0 {
                s.push('/');
            }
        }
        s.push(' ');
        s.push(if self.stm == Color::White { 'w' } else { 'b' });
        s.push(' ');
        if self.castling == 0 {
            s.push('-');
        } else {
            if self.castling & CASTLE_WK != 0 {
                s.push('K');
            }
            if self.castling & CASTLE_WQ != 0 {
                s.push('Q');
            }
            if self.castling & CASTLE_BK != 0 {
                s.push('k');
            }
            if self.castling & CASTLE_BQ != 0 {
                s.push('q');
            }
        }
        s.push(' ');
        if self.ep == NO_SQ {
            s.push('-');
        } else {
            s.push((b'a' + file_of(self.ep)) as char);
            s.push((b'1' + rank_of(self.ep)) as char);
        }
        s.push_str(&format!(" {} 1", self.halfmove));
        s
    }
}
