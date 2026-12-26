use crate::types::*;
use std::sync::OnceLock;

pub const FILE_A: u64 = 0x0101_0101_0101_0101;
pub const FILE_H: u64 = 0x8080_8080_8080_8080;
pub const RANK_1: u64 = 0x0000_0000_0000_00FF;
pub const RANK_8: u64 = 0xFF00_0000_0000_0000;

#[inline(always)]
pub fn bit(sq: Square) -> u64 {
    1u64 << sq
}

#[inline(always)]
pub fn popcount(bb: u64) -> u32 {
    bb.count_ones()
}

#[inline(always)]
pub fn pop_lsb(bb: &mut u64) -> Square {
    let sq = bb.trailing_zeros() as Square;
    *bb &= *bb - 1;
    sq
}

#[inline(always)]
pub fn lsb(bb: u64) -> Square {
    bb.trailing_zeros() as Square
}

pub struct Tables {
    pub knight: [u64; 64],
    pub king: [u64; 64],
    pub pawn: [[u64; 64]; 2],
    pub between: [[u64; 64]; 64],
    pub line: [[u64; 64]; 64],
    // squares strictly in front of a pawn (same + adjacent files), indexed [color][sq]
    pub front_span: [[u64; 64]; 2],
    pub adjacent_files: [u64; 64],
    pub passed_mask: [[u64; 64]; 2],
    rook_mask: [u64; 64],
    rook_magic: [u64; 64],
    rook_shift: [u32; 64],
    rook_attacks: Vec<Box<[u64]>>,
    bishop_mask: [u64; 64],
    bishop_magic: [u64; 64],
    bishop_shift: [u32; 64],
    bishop_attacks: Vec<Box<[u64]>>,
}

static TABLES: OnceLock<Tables> = OnceLock::new();

#[inline(always)]
pub fn tables() -> &'static Tables {
    TABLES.get_or_init(Tables::new)
}

#[inline(always)]
pub fn knight_attacks(sq: Square) -> u64 {
    tables().knight[sq as usize]
}

#[inline(always)]
pub fn king_attacks(sq: Square) -> u64 {
    tables().king[sq as usize]
}

#[inline(always)]
pub fn pawn_attacks(color: Color, sq: Square) -> u64 {
    tables().pawn[color.index()][sq as usize]
}

#[inline(always)]
pub fn rook_attacks(sq: Square, occ: u64) -> u64 {
    let t = tables();
    let i = sq as usize;
    let idx = ((occ & t.rook_mask[i]).wrapping_mul(t.rook_magic[i]) >> t.rook_shift[i]) as usize;
    t.rook_attacks[i][idx]
}

#[inline(always)]
pub fn bishop_attacks(sq: Square, occ: u64) -> u64 {
    let t = tables();
    let i = sq as usize;
    let idx = ((occ & t.bishop_mask[i]).wrapping_mul(t.bishop_magic[i]) >> t.bishop_shift[i]) as usize;
    t.bishop_attacks[i][idx]
}

#[inline(always)]
pub fn queen_attacks(sq: Square, occ: u64) -> u64 {
    rook_attacks(sq, occ) | bishop_attacks(sq, occ)
}

#[inline(always)]
pub fn between(a: Square, b: Square) -> u64 {
    tables().between[a as usize][b as usize]
}

#[inline(always)]
pub fn line_through(a: Square, b: Square) -> u64 {
    tables().line[a as usize][b as usize]
}

#[inline(always)]
pub fn front_span(color: Color, sq: Square) -> u64 {
    tables().front_span[color.index()][sq as usize]
}

#[inline(always)]
pub fn passed_mask(color: Color, sq: Square) -> u64 {
    tables().passed_mask[color.index()][sq as usize]
}

#[inline(always)]
pub fn adjacent_files(sq: Square) -> u64 {
    tables().adjacent_files[sq as usize]
}

fn slow_sliding_attacks(sq: Square, occ: u64, rook: bool) -> u64 {
    let deltas: &[(i32, i32)] = if rook {
        &[(0, 1), (0, -1), (1, 0), (-1, 0)]
    } else {
        &[(1, 1), (1, -1), (-1, 1), (-1, -1)]
    };
    let mut att = 0u64;
    for &(df, dr) in deltas {
        let mut f = file_of(sq) as i32 + df;
        let mut r = rank_of(sq) as i32 + dr;
        while (0..8).contains(&f) && (0..8).contains(&r) {
            let t = make_sq(f as u8, r as u8);
            att |= bit(t);
            if occ & bit(t) != 0 {
                break;
            }
            f += df;
            r += dr;
        }
    }
    att
}

fn relevant_mask(sq: Square, rook: bool) -> u64 {
    let deltas: &[(i32, i32)] = if rook {
        &[(0, 1), (0, -1), (1, 0), (-1, 0)]
    } else {
        &[(1, 1), (1, -1), (-1, 1), (-1, -1)]
    };
    let mut mask = 0u64;
    for &(df, dr) in deltas {
        let mut f = file_of(sq) as i32 + df;
        let mut r = rank_of(sq) as i32 + dr;
        while (0..8).contains(&f) && (0..8).contains(&r) {
            let t = make_sq(f as u8, r as u8);
            let nf = f + df;
            let nr = r + dr;
            if !(0..8).contains(&nf) || !(0..8).contains(&nr) {
                break; // exclude edge square
            }
            mask |= bit(t);
            f = nf;
            r = nr;
        }
    }
    mask
}

struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn sparse(&mut self) -> u64 {
        self.next() & self.next() & self.next()
    }
}

fn find_magic(sq: Square, rook: bool, rng: &mut SplitMix) -> (u64, Box<[u64]>, u32) {
    let mask = relevant_mask(sq, rook);
    let bits = popcount(mask);
    let size = 1usize << bits;
    let mut occupancies = vec![0u64; size];
    let mut attacks = vec![0u64; size];
    // carry-rippler subset enumeration
    let mut occ = 0u64;
    for i in 0..size {
        occupancies[i] = occ;
        attacks[i] = slow_sliding_attacks(sq, occ, rook);
        occ = occ.wrapping_sub(mask) & mask;
    }
    let shift = 64 - bits;
    loop {
        let magic = rng.sparse();
        if popcount(mask.wrapping_mul(magic) >> 56) < 6 {
            continue;
        }
        let mut table = vec![0u64; size];
        let mut ok = true;
        for i in 0..size {
            let idx = (occupancies[i].wrapping_mul(magic) >> shift) as usize;
            if table[idx] == 0 {
                table[idx] = attacks[i];
            } else if table[idx] != attacks[i] {
                ok = false;
                break;
            }
        }
        if ok {
            return (magic, table.into_boxed_slice(), shift);
        }
    }
}

impl Tables {
    fn new() -> Tables {
        let mut knight = [0u64; 64];
        let mut king = [0u64; 64];
        let mut pawn = [[0u64; 64]; 2];
        for sq in 0..64u8 {
            let f = file_of(sq) as i32;
            let r = rank_of(sq) as i32;
            for &(df, dr) in &[
                (1, 2),
                (2, 1),
                (2, -1),
                (1, -2),
                (-1, -2),
                (-2, -1),
                (-2, 1),
                (-1, 2),
            ] {
                let nf = f + df;
                let nr = r + dr;
                if (0..8).contains(&nf) && (0..8).contains(&nr) {
                    knight[sq as usize] |= bit(make_sq(nf as u8, nr as u8));
                }
            }
            for &(df, dr) in &[
                (0, 1),
                (1, 1),
                (1, 0),
                (1, -1),
                (0, -1),
                (-1, -1),
                (-1, 0),
                (-1, 1),
            ] {
                let nf = f + df;
                let nr = r + dr;
                if (0..8).contains(&nf) && (0..8).contains(&nr) {
                    king[sq as usize] |= bit(make_sq(nf as u8, nr as u8));
                }
            }
            for df in [-1i32, 1] {
                let nf = f + df;
                if (0..8).contains(&nf) {
                    if r < 7 {
                        pawn[Color::White.index()][sq as usize] |=
                            bit(make_sq(nf as u8, (r + 1) as u8));
                    }
                    if r > 0 {
                        pawn[Color::Black.index()][sq as usize] |=
                            bit(make_sq(nf as u8, (r - 1) as u8));
                    }
                }
            }
        }

        // between / line tables
        let mut between = [[0u64; 64]; 64];
        let mut line = [[0u64; 64]; 64];
        for a in 0..64u8 {
            for b in 0..64u8 {
                if a == b {
                    continue;
                }
                let fa = file_of(a) as i32;
                let ra = rank_of(a) as i32;
                let fb = file_of(b) as i32;
                let rb = rank_of(b) as i32;
                let df = fb - fa;
                let dr = rb - ra;
                let aligned = df == 0 || dr == 0 || df.abs() == dr.abs();
                if !aligned {
                    continue;
                }
                let sf = df.signum();
                let sr = dr.signum();
                let mut f = fa + sf;
                let mut r = ra + sr;
                while (f, r) != (fb, rb) {
                    between[a as usize][b as usize] |= bit(make_sq(f as u8, r as u8));
                    f += sf;
                    r += sr;
                }
                // full line through a and b
                let mut ln = 0u64;
                let mut f = fa;
                let mut r = ra;
                while (0..8).contains(&(f + sf)) && (0..8).contains(&(r + sr)) {
                    f += sf;
                    r += sr;
                    ln |= bit(make_sq(f as u8, r as u8));
                }
                let mut f = fa;
                let mut r = ra;
                while (0..8).contains(&(f - sf)) && (0..8).contains(&(r - sr)) {
                    f -= sf;
                    r -= sr;
                    ln |= bit(make_sq(f as u8, r as u8));
                }
                line[a as usize][b as usize] = ln | bit(a) | bit(b);
            }
        }

        let mut adjacent_files = [0u64; 64];
        for sq in 0..64u8 {
            let f = file_of(sq) as i32;
            adjacent_files[sq as usize] = (if f > 0 { FILE_A << (f - 1) } else { 0 })
                | (FILE_A << f)
                | (if f < 7 { FILE_A << (f + 1) } else { 0 });
        }

        let mut front_span = [[0u64; 64]; 2];
        for sq in 0..64u8 {
            let f = file_of(sq) as i32;
            let r = rank_of(sq) as i32;
            let file_mask = (if f > 0 { FILE_A << (f - 1) } else { 0 })
                | (FILE_A << f)
                | (if f < 7 { FILE_A << (f + 1) } else { 0 });
            // white: ranks above, black: ranks below
            for rr in (r + 1)..8 {
                front_span[Color::White.index()][sq as usize] |= file_mask << (8 * rr);
            }
            for rr in 0..r {
                front_span[Color::Black.index()][sq as usize] |= file_mask << (8 * rr);
            }
        }

        let mut passed_mask = [[0u64; 64]; 2];
        for sq in 0..64u8 {
            let f = file_of(sq) as i32;
            let file_mask = (if f > 0 { FILE_A << (f - 1) } else { 0 })
                | (FILE_A << f)
                | (if f < 7 { FILE_A << (f + 1) } else { 0 });
            passed_mask[Color::White.index()][sq as usize] =
                front_span[Color::White.index()][sq as usize] | file_mask;
            passed_mask[Color::Black.index()][sq as usize] =
                front_span[Color::Black.index()][sq as usize] | file_mask;
        }

        // magic tables
        let mut rng = SplitMix(0xDEAD_BEEF_1234_5678);
        let mut rook_mask = [0u64; 64];
        let mut rook_magic = [0u64; 64];
        let mut rook_shift = [0u32; 64];
        let mut rook_attacks: Vec<Box<[u64]>> = Vec::with_capacity(64);
        let mut bishop_mask = [0u64; 64];
        let mut bishop_magic = [0u64; 64];
        let mut bishop_shift = [0u32; 64];
        let mut bishop_attacks: Vec<Box<[u64]>> = Vec::with_capacity(64);
        for sq in 0..64u8 {
            let (m, t, s) = find_magic(sq, true, &mut rng);
            rook_mask[sq as usize] = relevant_mask(sq, true);
            rook_magic[sq as usize] = m;
            rook_shift[sq as usize] = s;
            rook_attacks.push(t);
            let (m, t, s) = find_magic(sq, false, &mut rng);
            bishop_mask[sq as usize] = relevant_mask(sq, false);
            bishop_magic[sq as usize] = m;
            bishop_shift[sq as usize] = s;
            bishop_attacks.push(t);
        }

        Tables {
            knight,
            king,
            pawn,
            between,
            line,
            front_span,
            adjacent_files,
            passed_mask,
            rook_mask,
            rook_magic,
            rook_shift,
            rook_attacks,
            bishop_mask,
            bishop_magic,
            bishop_shift,
            bishop_attacks,
        }
    }
}
