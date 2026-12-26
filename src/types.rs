#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Color {
    White = 0,
    Black = 1,
}

impl Color {
    #[inline(always)]
    pub fn flip(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
    #[inline(always)]
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum PieceType {
    Pawn = 0,
    Knight = 1,
    Bishop = 2,
    Rook = 3,
    Queen = 4,
    King = 5,
}

impl PieceType {
    #[inline(always)]
    pub fn index(self) -> usize {
        self as usize
    }
}

// Piece encoding: 0 = empty, otherwise color*6 + pt + 1
pub type Piece = u8;

pub const EMPTY: Piece = 0;

#[inline(always)]
pub fn make_piece(color: Color, pt: PieceType) -> Piece {
    (color as u8) * 6 + (pt as u8) + 1
}

#[inline(always)]
pub fn piece_color(p: Piece) -> Color {
    if p <= 6 {
        Color::White
    } else {
        Color::Black
    }
}

#[inline(always)]
pub fn piece_type(p: Piece) -> PieceType {
    match (p - 1) % 6 {
        0 => PieceType::Pawn,
        1 => PieceType::Knight,
        2 => PieceType::Bishop,
        3 => PieceType::Rook,
        4 => PieceType::Queen,
        _ => PieceType::King,
    }
}

pub type Square = u8;

pub const NO_SQ: Square = 64;

#[inline(always)]
pub fn file_of(sq: Square) -> u8 {
    sq & 7
}

#[inline(always)]
pub fn rank_of(sq: Square) -> u8 {
    sq >> 3
}

#[inline(always)]
pub fn make_sq(file: u8, rank: u8) -> Square {
    rank * 8 + file
}

// Castling rights bits
pub const CASTLE_WK: u8 = 1;
pub const CASTLE_WQ: u8 = 2;
pub const CASTLE_BK: u8 = 4;
pub const CASTLE_BQ: u8 = 8;

// Move encoding: bits 0-5 from, 6-11 to, 12-15 flag
pub const FLAG_QUIET: u16 = 0;
pub const FLAG_DOUBLE: u16 = 1;
pub const FLAG_KCASTLE: u16 = 2;
pub const FLAG_QCASTLE: u16 = 3;
pub const FLAG_CAPTURE: u16 = 4;
pub const FLAG_EP: u16 = 5;
pub const FLAG_PROMO_N: u16 = 8;
pub const FLAG_PROMO_B: u16 = 9;
pub const FLAG_PROMO_R: u16 = 10;
pub const FLAG_PROMO_Q: u16 = 11;
pub const FLAG_PROMO_CAP_N: u16 = 12;
pub const FLAG_PROMO_CAP_B: u16 = 13;
pub const FLAG_PROMO_CAP_R: u16 = 14;
pub const FLAG_PROMO_CAP_Q: u16 = 15;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Move(pub u16);

pub const NULL_MOVE: Move = Move(0);

impl Move {
    #[inline(always)]
    pub fn new(from: Square, to: Square, flag: u16) -> Move {
        Move((from as u16) | ((to as u16) << 6) | (flag << 12))
    }
    #[inline(always)]
    pub fn from(self) -> Square {
        (self.0 & 63) as Square
    }
    #[inline(always)]
    pub fn to(self) -> Square {
        ((self.0 >> 6) & 63) as Square
    }
    #[inline(always)]
    pub fn flag(self) -> u16 {
        self.0 >> 12
    }
    #[inline(always)]
    pub fn is_null(self) -> bool {
        self.0 == 0
    }
    #[inline(always)]
    pub fn is_capture(self) -> bool {
        matches!(
            self.flag(),
            FLAG_CAPTURE | FLAG_EP | FLAG_PROMO_CAP_N..=FLAG_PROMO_CAP_Q
        )
    }
    #[inline(always)]
    pub fn is_promo(self) -> bool {
        self.flag() >= FLAG_PROMO_N
    }
    #[inline(always)]
    pub fn promo_pt(self) -> PieceType {
        match self.flag() & 3 {
            0 => PieceType::Knight,
            1 => PieceType::Bishop,
            2 => PieceType::Rook,
            _ => PieceType::Queen,
        }
    }
    #[inline(always)]
    pub fn is_castle(self) -> bool {
        matches!(self.flag(), FLAG_KCASTLE | FLAG_QCASTLE)
    }
    pub fn to_uci(self, promo_suffix_default: bool) -> String {
        let mut s = String::new();
        s.push((b'a' + file_of(self.from())) as char);
        s.push((b'1' + rank_of(self.from())) as char);
        s.push((b'a' + file_of(self.to())) as char);
        s.push((b'1' + rank_of(self.to())) as char);
        if self.is_promo() {
            let c = match self.promo_pt() {
                PieceType::Knight => 'n',
                PieceType::Bishop => 'b',
                PieceType::Rook => 'r',
                _ => 'q',
            };
            s.push(c);
        } else if promo_suffix_default && false {
            // unreachable; kept for signature stability
        }
        s
    }
    pub fn from_uci(s: &str) -> Option<Move> {
        let b = s.as_bytes();
        if b.len() < 4 {
            return None;
        }
        let from = make_sq(b[0].wrapping_sub(b'a'), b[1].wrapping_sub(b'1'));
        let to = make_sq(b[2].wrapping_sub(b'a'), b[3].wrapping_sub(b'1'));
        if from > 63 || to > 63 {
            return None;
        }
        let flag = if b.len() >= 5 {
            match b[4] {
                b'n' => FLAG_PROMO_N,
                b'b' => FLAG_PROMO_B,
                b'r' => FLAG_PROMO_R,
                _ => FLAG_PROMO_Q,
            }
        } else {
            FLAG_QUIET // exact flag resolved by caller when needed
        };
        Some(Move::new(from, to, flag))
    }
}

pub struct MoveList {
    pub moves: [Move; 256],
    pub len: usize,
}

impl MoveList {
    pub fn new() -> MoveList {
        MoveList {
            moves: [NULL_MOVE; 256],
            len: 0,
        }
    }
    #[inline(always)]
    pub fn push(&mut self, m: Move) {
        self.moves[self.len] = m;
        self.len += 1;
    }
    #[inline(always)]
    pub fn as_slice(&self) -> &[Move] {
        &self.moves[..self.len]
    }
}

// Score helpers
pub const MATE_SCORE: i32 = 32000;
pub const MATE_BOUND: i32 = MATE_SCORE - 1000;
pub const INF: i32 = 33000;

#[inline(always)]
pub fn value_of(pt: PieceType) -> i32 {
    match pt {
        PieceType::Pawn => 100,
        PieceType::Knight => 320,
        PieceType::Bishop => 330,
        PieceType::Rook => 500,
        PieceType::Queen => 950,
        PieceType::King => 0,
    }
}
