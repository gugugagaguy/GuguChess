use crate::bitboard::*;
use crate::position::Position;
use crate::types::*;
use std::cell::RefCell;
use std::sync::OnceLock;

const MG_VALUE: [i32; 6] = [82, 337, 365, 477, 1025, 0];
const EG_VALUE: [i32; 6] = [94, 281, 297, 512, 936, 0];
const PHASE_INC: [i32; 6] = [0, 1, 1, 2, 4, 0];
const PHASE_MAX: i32 = 24;

// Piece-square tables, printed rank-8-first (a8..h8 on the first row).
#[rustfmt::skip]
const MG_PST: [[i32; 64]; 6] = [
    [ // Pawn
          0,   0,   0,   0,   0,   0,   0,   0,
         98, 134,  61,  95,  68, 126,  34, -11,
         -6,   7,  26,  31,  65,  56,  25, -20,
        -14,  13,   6,  21,  23,  12,  17, -23,
        -27,  -2,  -5,  12,  17,   6,  10, -25,
        -26,  -4,  -4, -10,   3,   3,  33, -12,
        -35,  -1, -20, -23, -15,  24,  38, -22,
          0,   0,   0,   0,   0,   0,   0,   0,
    ],
    [ // Knight
       -167, -89, -34, -49,  61, -97, -15, -107,
        -73, -41,  72,  36,  23,  62,   7,  -17,
        -47,  60,  37,  65,  84, 129,  73,   44,
         -9,  17,  19,  53,  37,  69,  18,   22,
        -13,   4,  16,  13,  28,  19,  21,   -8,
        -23,  -9,  12,  10,  19,  17,  25,  -16,
        -29, -53, -12,  -3,  -1,  18, -14,  -19,
       -105, -21, -58, -33, -17, -28, -19,  -23,
    ],
    [ // Bishop
        -29,   4, -82, -37, -25, -42,   7,  -8,
        -26,  16, -18, -13,  30,  59,  18, -47,
        -16,  37,  43,  40,  35,  50,  37,  -2,
         -4,   5,  19,  50,  37,  37,   7,  -2,
         -6,  13,  13,  26,  34,  12,  10,   4,
          0,  15,  15,  15,  14,  27,  18,  10,
          4,  15,  16,   0,   7,  21,  33,   1,
        -33,  -3, -14, -21, -13, -12, -39, -21,
    ],
    [ // Rook
         32,  42,  32,  51,  63,   9,  31,  43,
         27,  32,  58,  62,  80,  67,  26,  44,
         -5,  19,  26,  36,  17,  45,  61,  16,
        -24, -11,   7,  26,  24,  35,  -8, -20,
        -36, -26, -12,  -1,   9,  -7,   6, -23,
        -45, -25, -16, -17,   3,   0,  -5, -33,
        -44, -16, -20,  -9,  -1,  11,  -6, -71,
        -19, -13,   1,  17,  16,   7, -37, -26,
    ],
    [ // Queen
        -28,   0,  29,  12,  59,  44,  43,  45,
        -24, -39,  -5,   1, -16,  57,  28,  54,
        -13, -17,   7,   8,  29,  56,  47,  57,
        -27, -27, -16, -16,  -1,  17,  -2,   1,
         -9, -26,  -9, -10,  -2,  -4,   3,  -3,
        -14,   2, -11,  -2,  -5,   2,  14,   5,
        -35,  -8,  11,   2,   8,  15,  -3,   1,
         -1, -18,  -9,  10, -15, -25, -31, -50,
    ],
    [ // King
        -65,  23,  16, -15, -56, -34,   2,  13,
         29,  -1, -20,  -7,  -8,  -4, -38, -29,
         -9,  24,   2, -16, -20,   6,  22, -22,
        -17, -20, -12, -27, -30, -25, -14, -36,
        -49,  -1, -27, -39, -46, -44, -33, -51,
        -14, -14, -22, -46, -44, -30, -15, -27,
          1,   7,  -8, -64, -43, -16,   9,   8,
        -15,  36,  12, -54,   8, -28,  24,  14,
    ],
];

#[rustfmt::skip]
const EG_PST: [[i32; 64]; 6] = [
    [ // Pawn
          0,   0,   0,   0,   0,   0,   0,   0,
        178, 173, 158, 134, 147, 132, 165, 187,
         94, 100,  85,  67,  56,  53,  82,  84,
         32,  24,  13,   5,  -2,   4,  17,  17,
         13,   9,  -3,  -7,  -7,  -8,   3,  -1,
          4,   7,  -6,   1,   0,  -5,  -1,  -8,
         13,   8,   8,  10,  13,   0,   2,  -7,
          0,   0,   0,   0,   0,   0,   0,   0,
    ],
    [ // Knight
        -58, -38, -13, -28, -31, -27, -63, -99,
        -25,  -8, -25,  -2,  -9, -25, -24, -52,
        -24, -20,  10,   9,  -1,  -9, -19, -41,
        -17,   3,  22,  22,  22,  11,   8, -18,
        -18,  -6,  16,  25,  16,  17,   4, -18,
        -23,  -3,  -1,  15,  10,  -3, -20, -22,
        -42, -20, -10,  -5,  -2, -20, -23, -44,
        -29, -51, -23, -15, -22, -18, -50, -64,
    ],
    [ // Bishop
        -14, -21, -11,  -8,  -7,  -9, -17, -24,
         -8,  -4,   7, -12,  -3, -13,  -4, -14,
          2,  -8,   0,  -1,  -2,   6,   0,   4,
         -3,   9,  12,   9,  14,  10,   3,   2,
         -6,   3,  13,  19,   7,  10,  -3,  -9,
        -12,  -3,   8,  10,  13,   3,  -7, -15,
        -14, -18,  -7,  -1,   4,  -9, -15, -27,
        -23,  -9, -23,  -5,  -9, -16,  -5, -17,
    ],
    [ // Rook
         13,  10,  18,  15,  12,  12,   8,   5,
         11,  13,  13,  11,  -3,   3,   8,   3,
          7,   7,   7,   5,   4,  -3,  -5,  -3,
          4,   3,  13,   1,   2,   1,  -1,   2,
          3,   5,   8,   4,  -5,  -6,  -8, -11,
         -4,   0,  -5,  -1,  -7, -12,  -8, -16,
         -6,  -6,   0,   2,  -9,  -9, -11,  -3,
         -9,   2,   3,  -1,  -5, -13,   4, -20,
    ],
    [ // Queen
         -9,  22,  22,  27,  27,  19,  10,  20,
        -17,  20,  32,  41,  58,  25,  30,   0,
        -20,   6,   9,  49,  47,  35,  19,   9,
          3,  22,  24,  45,  57,  40,  57,  36,
        -18,  28,  19,  47,  31,  34,  39,  23,
        -16, -27,  15,   6,   9,  17,  10,   5,
        -22, -23, -30, -16, -16, -23, -36, -32,
        -33, -28, -22, -43,  -5, -32, -20, -41,
    ],
    [ // King
        -74, -35, -18, -18, -11,  15,   4, -17,
        -12,  17,  14,  17,  17,  38,  23,  11,
         10,  17,  23,  15,  20,  45,  44,  13,
         -8,  22,  24,  27,  26,  33,  26,   3,
        -18,  -4,  21,  24,  27,  23,   9, -11,
        -19,  -3,  11,  21,  23,  16,   7,  -9,
        -27, -11,   4,  13,  14,   4,  -5, -17,
        -53, -34, -21, -11, -28, -14, -24, -43,
    ],
];

const MOB_MG: [i32; 6] = [0, 4, 3, 2, 1, 0];
const MOB_EG: [i32; 6] = [0, 4, 3, 4, 2, 0];

const PASSED_MG: [i32; 8] = [0, 4, 8, 18, 40, 75, 130, 0];
const PASSED_EG: [i32; 8] = [0, 10, 16, 32, 65, 110, 170, 0];

const ATTACK_WEIGHT: [i32; 6] = [0, 2, 2, 3, 4, 0];

#[inline(always)]
fn pst_idx(color: Color, sq: Square) -> usize {
    if color == Color::White {
        (sq ^ 56) as usize
    } else {
        sq as usize
    }
}

fn pawn_attack_map(color: Color, mut pawns: u64) -> u64 {
    let mut att = 0;
    while pawns != 0 {
        let sq = pop_lsb(&mut pawns);
        att |= pawn_attacks(color, sq);
    }
    att
}

pub fn insufficient_material(pos: &Position) -> bool {
    let occ = pos.occupied();
    let wp = pos.pieces_bb(PieceType::Pawn, Color::White);
    let bp = pos.pieces_bb(PieceType::Pawn, Color::Black);
    if wp | bp | pos.bb[PieceType::Rook.index()] | pos.bb[PieceType::Queen.index()] != 0 {
        return false;
    }
    let wn = popcount(pos.pieces_bb(PieceType::Knight, Color::White));
    let wb = popcount(pos.pieces_bb(PieceType::Bishop, Color::White));
    let bn = popcount(pos.pieces_bb(PieceType::Knight, Color::Black));
    let bb = popcount(pos.pieces_bb(PieceType::Bishop, Color::Black));
    let _ = occ;
    // K vs K, K+minor vs K
    if wn + wb <= 1 && bn + bb <= 1 {
        return true;
    }
    // K+N+N vs K cannot force mate
    if wn == 2 && wb == 0 && bn == 0 && bb == 0 {
        return true;
    }
    if bn == 2 && bb == 0 && wn == 0 && wb == 0 {
        return true;
    }
    // K+B vs K+B same colored bishops is a dead draw
    if wn == 0 && wb == 1 && bn == 0 && bb == 1 {
        let wsq = lsb(pos.pieces_bb(PieceType::Bishop, Color::White));
        let bsq = lsb(pos.pieces_bb(PieceType::Bishop, Color::Black));
        let wcolor = (wsq ^ (wsq >> 3)) & 1;
        let bcolor = (bsq ^ (bsq >> 3)) & 1;
        if wcolor == bcolor {
            return true;
        }
    }
    false
}

#[derive(Copy, Clone)]
struct PawnEntry {
    key: u64,
    mg: i16,
    eg: i16,
}

const PAWN_CACHE_SIZE: usize = 1 << 14;

thread_local! {
    static PAWN_CACHE: RefCell<Vec<PawnEntry>> =
        RefCell::new(vec![PawnEntry { key: 0, mg: 0, eg: 0 }; PAWN_CACHE_SIZE]);
}

static PAWN_Z: OnceLock<[[u64; 64]; 2]> = OnceLock::new();

fn pawn_z() -> &'static [[u64; 64]; 2] {
    PAWN_Z.get_or_init(|| {
        let mut t = [[0u64; 64]; 2];
        let mut seed = 0x123456789abcdef0u64;
        for c in 0..2 {
            for s in 0..64 {
                seed = seed.wrapping_add(0x9e3779b97f4a7c15);
                let mut x = seed;
                x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
                t[c][s] = x ^ (x >> 31);
            }
        }
        t
    })
}

fn pawn_hash(wp: u64, bp: u64) -> u64 {
    let z = pawn_z();
    let mut h = 0u64;
    let mut x = wp;
    while x != 0 {
        let sq = x.trailing_zeros() as usize;
        h ^= z[0][sq];
        x &= x - 1;
    }
    let mut x = bp;
    while x != 0 {
        let sq = x.trailing_zeros() as usize;
        h ^= z[1][sq];
        x &= x - 1;
    }
    h
}

fn pawn_eval(pos: &Position) -> (i32, i32) {
    let mut mg = 0i32;
    let mut eg = 0i32;
    let white_pawns = pos.pieces_bb(PieceType::Pawn, Color::White);
    let black_pawns = pos.pieces_bb(PieceType::Pawn, Color::Black);

    for color in [Color::White, Color::Black] {
        let sign = if color == Color::White { 1 } else { -1 };
        let own_pawns = if color == Color::White { white_pawns } else { black_pawns };
        let opp_pawns = if color == Color::White { black_pawns } else { white_pawns };

        let mut file_counts = [0i32; 8];
        let mut pawns = own_pawns;
        while pawns != 0 {
            let sq = pop_lsb(&mut pawns);
            let f = file_of(sq) as usize;
            let r = rank_of(sq);
            file_counts[f] += 1;

            let iso = file_counts[f] == 1
                && (f == 0 || (own_pawns & (FILE_A << (f - 1))) == 0)
                && (f == 7 || (own_pawns & (FILE_A << (f + 1))) == 0);
            if iso {
                mg -= sign * 13;
                eg -= sign * 9;
            }

            if passed_mask(color, sq) & opp_pawns == 0 {
                let rel_rank = if color == Color::White {
                    r as usize
                } else {
                    (7 - r) as usize
                };
                mg += sign * PASSED_MG[rel_rank];
                eg += sign * PASSED_EG[rel_rank];
            }

            if pawn_attacks(color.flip(), sq) & own_pawns != 0 {
                mg += sign * 5;
                eg += sign * 3;
            }
        }
        for f in 0..8 {
            if file_counts[f] > 1 {
                mg -= sign * (file_counts[f] - 1) * 11;
                eg -= sign * (file_counts[f] - 1) * 18;
            }
        }
    }
    (mg, eg)
}

fn pawn_eval_cached(pos: &Position) -> (i32, i32) {
    let wp = pos.pieces_bb(PieceType::Pawn, Color::White);
    let bp = pos.pieces_bb(PieceType::Pawn, Color::Black);
    let h = pawn_hash(wp, bp);
    PAWN_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let idx = (h as usize) & (PAWN_CACHE_SIZE - 1);
        let e = c[idx];
        if e.key == h {
            return (e.mg as i32, e.eg as i32);
        }
        let (mg, eg) = pawn_eval(pos);
        c[idx] = PawnEntry { key: h, mg: mg as i16, eg: eg as i16 };
        (mg, eg)
    })
}

pub fn evaluate(pos: &Position) -> i32 {
    evaluate_hand(pos)
}

pub fn evaluate_hand(pos: &Position) -> i32 {
    if insufficient_material(pos) {
        return 0;
    }

    let mut mg = 0i32;
    let mut eg = 0i32;
    let mut phase = 0i32;

    let occ = pos.occupied();
    let white_pawns = pos.pieces_bb(PieceType::Pawn, Color::White);
    let black_pawns = pos.pieces_bb(PieceType::Pawn, Color::Black);
    let w_pawn_att = pawn_attack_map(Color::White, white_pawns);
    let b_pawn_att = pawn_attack_map(Color::Black, black_pawns);

    for color in [Color::White, Color::Black] {
        let sign = if color == Color::White { 1 } else { -1 };
        let own_occ = pos.occ[color.index()];
        let opp_occ = pos.occ[color.flip().index()];
        let own_pawns = if color == Color::White { white_pawns } else { black_pawns };
        let opp_pawns = if color == Color::White { black_pawns } else { white_pawns };
        let opp_pawn_att = if color == Color::White { b_pawn_att } else { w_pawn_att };

        // Material, PST, mobility
        for pt in [
            PieceType::Pawn,
            PieceType::Knight,
            PieceType::Bishop,
            PieceType::Rook,
            PieceType::Queen,
            PieceType::King,
        ] {
            let mut bb = pos.pieces_bb(pt, color);
            while bb != 0 {
                let sq = pop_lsb(&mut bb);
                let idx = pst_idx(color, sq);
                phase += PHASE_INC[pt.index()];
                mg += sign * (MG_VALUE[pt.index()] + MG_PST[pt.index()][idx]);
                eg += sign * (EG_VALUE[pt.index()] + EG_PST[pt.index()][idx]);

                let mobility = match pt {
                    PieceType::Knight => {
                        popcount(knight_attacks(sq) & !own_occ & !opp_pawn_att) as i32
                    }
                    PieceType::Bishop => {
                        popcount(bishop_attacks(sq, occ) & !own_occ & !opp_pawn_att) as i32
                    }
                    PieceType::Rook => {
                        popcount(rook_attacks(sq, occ) & !own_occ & !opp_pawn_att) as i32
                    }
                    PieceType::Queen => {
                        popcount(queen_attacks(sq, occ) & !own_occ & !opp_pawn_att) as i32
                    }
                    _ => 0,
                };
                mg += sign * mobility * MOB_MG[pt.index()];
                eg += sign * mobility * MOB_EG[pt.index()];
            }
        }

        // Bishop pair
        if popcount(pos.pieces_bb(PieceType::Bishop, color)) >= 2 {
            mg += sign * 26;
            eg += sign * 44;
        }

        // Rooks: open/semi-open files and 7th rank
        let mut rooks = pos.pieces_bb(PieceType::Rook, color);
        while rooks != 0 {
            let sq = pop_lsb(&mut rooks);
            let f = file_of(sq);
            let file_mask = FILE_A << f;
            if file_mask & own_pawns == 0 {
                if file_mask & opp_pawns == 0 {
                    mg += sign * 25;
                    eg += sign * 12;
                } else {
                    mg += sign * 11;
                    eg += sign * 7;
                }
            }
            let seventh = if color == Color::White { 6 } else { 1 };
            if rank_of(sq) == seventh {
                mg += sign * 16;
                eg += sign * 26;
            }
        }

        // Knight outposts: supported by a pawn, not attackable by enemy pawns
        let mut knights = pos.pieces_bb(PieceType::Knight, color);
        while knights != 0 {
            let sq = pop_lsb(&mut knights);
            let r = rank_of(sq);
            let good_rank = if color == Color::White {
                (3..=5).contains(&r)
            } else {
                (2..=4).contains(&r)
            };
            if good_rank
                && pawn_attacks(color.flip(), sq) & own_pawns != 0
                && passed_mask(color, sq) & opp_pawns == 0
            {
                mg += sign * 26;
                eg += sign * 14;
            }
        }

        // Pawn structure is evaluated (cached) after the per-color loop.

        // King safety (midgame only)
        let ksq = pos.king_sq[color.index()];
        let kf = file_of(ksq);
        // pawn shield
        let dir: i16 = if color == Color::White { 8 } else { -8 };
        for df in -1i16..=1 {
            let f = kf as i16 + df;
            if !(0..8).contains(&f) {
                continue;
            }
            let f = f as u8;
            let mut has_near = false;
            for dr in 1..=3i16 {
                let s = ksq as i16 + dir * dr + (f as i16 - kf as i16);
                if !(0..64).contains(&s) {
                    break;
                }
                if own_pawns & bit(s as u8) != 0 {
                    has_near = true;
                    match dr {
                        1 => {
                            mg += sign * 12;
                        }
                        2 => {
                            mg += sign * 7;
                        }
                        _ => {
                            mg += sign * 2;
                        }
                    }
                    break;
                }
            }
            if !has_near {
                mg -= sign * 16;
            }
            // open/semi-open file near king
            let file_mask = FILE_A << f;
            if file_mask & own_pawns == 0 {
                if file_mask & opp_pawns == 0 {
                    mg -= sign * 16;
                } else {
                    mg -= sign * 8;
                }
            }
        }
        // attackers on the king ring
        let ring = king_attacks(ksq) | bit(ksq);
        let mut units = 0i32;
        for pt in [
            PieceType::Knight,
            PieceType::Bishop,
            PieceType::Rook,
            PieceType::Queen,
        ] {
            let mut attackers = pos.pieces_bb(pt, color.flip());
            while attackers != 0 {
                let sq = pop_lsb(&mut attackers);
                let att = match pt {
                    PieceType::Knight => knight_attacks(sq),
                    PieceType::Bishop => bishop_attacks(sq, occ),
                    PieceType::Rook => rook_attacks(sq, occ),
                    _ => queen_attacks(sq, occ),
                };
                if att & ring != 0 {
                    units += ATTACK_WEIGHT[pt.index()];
                }
            }
        }
        let enemy_pawn_attacks = if color == Color::White { b_pawn_att } else { w_pawn_att };
        units += popcount(enemy_pawn_attacks & ring) as i32;
        if own_occ & ring != 0 {
            let pen = (units * units * 4).min(400);
            mg -= sign * pen;
        }
    }

    // Pawn structure (cached by pawn hash)
    let (pmg, peg) = pawn_eval_cached(pos);
    mg += pmg;
    eg += peg;

    phase = phase.min(PHASE_MAX);
    let mut score = (mg * phase + eg * (PHASE_MAX - phase)) / PHASE_MAX;

    // Tempo
    score += if pos.stm == Color::White { 14 } else { -14 };

    // Drawish scaling: opposite-colored single bishops
    let wb = pos.pieces_bb(PieceType::Bishop, Color::White);
    let bb = pos.pieces_bb(PieceType::Bishop, Color::Black);
    let majors = pos.bb[PieceType::Rook.index()] | pos.bb[PieceType::Queen.index()];
    let knights = pos.bb[PieceType::Knight.index()];
    if popcount(wb) == 1 && popcount(bb) == 1 && majors == 0 {
        let w_sq_color = (lsb(wb) ^ (lsb(wb) >> 3)) & 1;
        let b_sq_color = (lsb(bb) ^ (lsb(bb) >> 3)) & 1;
        if w_sq_color != b_sq_color {
            // opposite colored bishops
            score = score * if knights == 0 { 1 } else { 3 } / 4;
        }
    }

    if pos.stm == Color::Black {
        -score
    } else {
        score
    }
}
