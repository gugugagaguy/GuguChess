//! GuguChess 2 evaluation - attack-map based tapered HCE.

use crate::bitboard::*;
use crate::position::Position;
use crate::types::*;
use std::cell::RefCell;

const MG_VALUE: [i32; 6] = [82, 337, 365, 477, 1025, 0];
const EG_VALUE: [i32; 6] = [94, 281, 297, 512, 936, 0];
const PHASE_INC: [i32; 6] = [0, 1, 1, 2, 4, 0];
const PHASE_MAX: i32 = 24;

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
const PASSED_MG: [i32; 8] = [0, 5, 10, 22, 48, 88, 150, 0];
const PASSED_EG: [i32; 8] = [0, 12, 20, 40, 80, 135, 240, 0];
const KS_WEIGHT: [i32; 6] = [1, 2, 3, 3, 5, 0];

#[inline(always)]
pub fn pst_idx(color: Color, sq: Square) -> usize {
    if color == Color::White {
        (sq ^ 56) as usize
    } else {
        sq as usize
    }
}

#[inline(always)]
pub fn psq_val(color: Color, pt: usize, sq: Square) -> (i32, i32) {
    let idx = pst_idx(color, sq);
    (
        MG_VALUE[pt] + MG_PST[pt][idx],
        EG_VALUE[pt] + EG_PST[pt][idx],
    )
}

fn pawn_attack_map(color: Color, mut pawns: u64) -> u64 {
    let mut att = 0u64;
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

thread_local! {
    static EVAL_CACHE: RefCell<Vec<(u64, i32)>> = RefCell::new(vec![(0u64, 0i32); 1 << 16]);
}

pub fn evaluate(pos: &Position) -> i32 {
    // 50-move scaling depends on halfmove, which is not part of pos.hash:
    // bypass the cache when the scaling is active.
    if pos.halfmove >= 80 {
        return evaluate_hand(pos);
    }
    let h = pos.hash;
    EVAL_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let idx = (h as usize) & ((1 << 16) - 1);
        let e = c[idx];
        if e.0 == h && h != 0 {
            return e.1;
        }
        let v = evaluate_hand(pos);
        c[idx] = (h, v);
        v
    })
}

pub fn evaluate_hand(pos: &Position) -> i32 {
    let occ = pos.occupied();
    let wp = pos.pieces_bb(PieceType::Pawn, Color::White);
    let bp = pos.pieces_bb(PieceType::Pawn, Color::Black);
    let pawn_att = [
        pawn_attack_map(Color::White, wp),
        pawn_attack_map(Color::Black, bp),
    ];

    // attack maps per color per piece type (N=1 B=2 R=3 Q=4)
    let mut att = [[0u64; 6]; 2];
    for color in [Color::White, Color::Black] {
        let ci = color.index();
        let mut bb = pos.pieces_bb(PieceType::Knight, color);
        while bb != 0 {
            let sq = pop_lsb(&mut bb);
            att[ci][1] |= knight_attacks(sq);
        }
        let mut bb = pos.pieces_bb(PieceType::Bishop, color);
        while bb != 0 {
            let sq = pop_lsb(&mut bb);
            att[ci][2] |= bishop_attacks(sq, occ);
        }
        let mut bb = pos.pieces_bb(PieceType::Rook, color);
        while bb != 0 {
            let sq = pop_lsb(&mut bb);
            att[ci][3] |= rook_attacks(sq, occ);
        }
        let mut bb = pos.pieces_bb(PieceType::Queen, color);
        while bb != 0 {
            let sq = pop_lsb(&mut bb);
            att[ci][4] |= queen_attacks(sq, occ);
        }
    }

    let mut mg = 0i32;
    let mut eg = 0i32;
    let mut phase = 0i32;

    for color in [Color::White, Color::Black] {
        let sign = if color == Color::White { 1 } else { -1 };
        let us = color.index();
        let them = color.flip().index();
        let own_occ = pos.occ[us];
        let opp_pawn_att = pawn_att[them];
        let own_pawns = pos.pieces_bb(PieceType::Pawn, color);
        let opp_pawns = pos.pieces_bb(PieceType::Pawn, color.flip());

        // material + PSQT + phase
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
                phase += PHASE_INC[pt.index()];
                let (m, e) = psq_val(color, pt.index(), sq);
                mg += sign * m;
                eg += sign * e;
            }
        }

        // mobility
        for pt in [
            PieceType::Knight,
            PieceType::Bishop,
            PieceType::Rook,
            PieceType::Queen,
        ] {
            let mob = popcount(att[us][pt.index()] & !own_occ & !opp_pawn_att) as i32;
            mg += sign * mob * MOB_MG[pt.index()];
            eg += sign * mob * MOB_EG[pt.index()];
        }

        // bishop pair
        if popcount(pos.pieces_bb(PieceType::Bishop, color)) >= 2 {
            mg += sign * 30;
            eg += sign * 48;
        }

        // rooks: open / semi-open files and 7th rank
        let mut rk = pos.pieces_bb(PieceType::Rook, color);
        while rk != 0 {
            let sq = pop_lsb(&mut rk);
            let f = file_of(sq);
            let fmask = FILE_A << f;
            if fmask & own_pawns == 0 {
                if fmask & opp_pawns == 0 {
                    mg += sign * 28;
                    eg += sign * 15;
                } else {
                    mg += sign * 13;
                    eg += sign * 8;
                }
            }
            let seventh = if color == Color::White { 6 } else { 1 };
            if rank_of(sq) == seventh {
                mg += sign * 16;
                eg += sign * 26;
            }
        }

        // threats (value-aware, from the attack maps)
        let opp_minors = pos.pieces_bb(PieceType::Knight, color.flip())
            | pos.pieces_bb(PieceType::Bishop, color.flip());
        let opp_rooks = pos.pieces_bb(PieceType::Rook, color.flip());
        let opp_queens = pos.pieces_bb(PieceType::Queen, color.flip());
        let minor_att = att[us][1] | att[us][2];

        let t_minor = popcount(minor_att & opp_minors) as i32;
        let t_rook = popcount(minor_att & opp_rooks) as i32;
        let t_queen = popcount(minor_att & opp_queens) as i32;
        mg += sign * (t_minor * 8 + t_rook * 14 + t_queen * 22);
        eg += sign * (t_minor * 4 + t_rook * 8 + t_queen * 12);

        let r_rook = popcount(att[us][3] & opp_rooks) as i32;
        let r_queen = popcount(att[us][3] & opp_queens) as i32;
        mg += sign * (r_rook * 12 + r_queen * 20);
        eg += sign * (r_rook * 6 + r_queen * 10);

        let q_queen = popcount(att[us][4] & opp_queens) as i32;
        mg += sign * q_queen * 16;
        eg += sign * q_queen * 8;

        // pawn attacks on pieces
        let p_minor = popcount(pawn_att[us] & opp_minors) as i32;
        let p_rook = popcount(pawn_att[us] & opp_rooks) as i32;
        let p_queen = popcount(pawn_att[us] & opp_queens) as i32;
        mg += sign * (p_minor * 18 + p_rook * 28 + p_queen * 40);
        eg += sign * (p_minor * 10 + p_rook * 16 + p_queen * 24);

        // hanging pieces: attacked and not defended by any enemy piece
        let all_att = att[us][1] | att[us][2] | att[us][3] | att[us][4] | pawn_att[us];
        let defended = att[them][1] | att[them][2] | att[them][3] | att[them][4] | pawn_att[them];
        let h = all_att & !defended;
        let h_minor = popcount(h & opp_minors) as i32;
        let h_rook = popcount(h & opp_rooks) as i32;
        let h_queen = popcount(h & opp_queens) as i32;
        mg += sign * (h_minor * 8 + h_rook * 12 + h_queen * 16);
        eg += sign * (h_minor * 5 + h_rook * 8 + h_queen * 10);

        // king safety: attack units in the king ring, quadratic
        let ksq = pos.king_sq[us];
        let ring = king_attacks(ksq) | bit(ksq);
        let mut units = popcount(pawn_att[them] & ring) as i32;
        let mut attackers = if units > 0 { 1 } else { 0 };
        for pt in [
            PieceType::Knight,
            PieceType::Bishop,
            PieceType::Rook,
            PieceType::Queen,
        ] {
            let hit = att[them][pt.index()] & ring;
            if hit != 0 {
                units += KS_WEIGHT[pt.index()] * popcount(hit) as i32;
                attackers += 1;
            }
        }
        if attackers >= 2 {
            let base = (units * units / 2 + units * 4).min(400);
            mg -= sign * base;
        } else if attackers == 1 {
            mg -= sign * 10;
        }
        // weak ring squares (not defended by own pawns)
        let weak = popcount((ring & !bit(ksq)) & !pawn_att[us]) as i32;
        mg -= sign * weak * 2;

        // shield: own pawns directly in front of the king
        let dir: i16 = if color == Color::White { 8 } else { -8 };
        let mut shield = 0i32;
        for df in -1i16..=1 {
            let f = file_of(ksq) as i16 + df;
            if !(0..8).contains(&f) {
                continue;
            }
            let s = ksq as i16 + dir + (f - file_of(ksq) as i16);
            if (0..64).contains(&s) && own_pawns & bit(s as u8) != 0 {
                shield += 1;
            }
        }
        mg += sign * shield * 5;

        // pawn structure: isolated, doubled, passed
        let mut fcnt = [0i32; 8];
        let mut p1 = own_pawns;
        while p1 != 0 {
            let sq = pop_lsb(&mut p1);
            fcnt[file_of(sq) as usize] += 1;
        }
        let mut p2 = own_pawns;
        while p2 != 0 {
            let sq = pop_lsb(&mut p2);
            let f = file_of(sq) as usize;
            let left = if f == 0 { 0 } else { fcnt[f - 1] };
            let right = if f == 7 { 0 } else { fcnt[f + 1] };
            if fcnt[f] == 1 && left == 0 && right == 0 {
                mg -= sign * 17;
                eg -= sign * 12;
            }
            if passed_mask(color, sq) & opp_pawns == 0 {
                let rel = if color == Color::White {
                    rank_of(sq) as usize
                } else {
                    (7 - rank_of(sq)) as usize
                };
                mg += sign * PASSED_MG[rel];
                eg += sign * PASSED_EG[rel];
            }
        }
        for f in 0..8 {
            if fcnt[f] > 1 {
                mg -= sign * (fcnt[f] - 1) * 14;
                eg -= sign * (fcnt[f] - 1) * 22;
            }
        }

        // outposts: knight/bishop on a pawn-protected square, no enemy pawn attack
        for pt in [PieceType::Knight, PieceType::Bishop] {
            let mut ob = pos.pieces_bb(pt, color);
            while ob != 0 {
                let sq = pop_lsb(&mut ob);
                if pawn_att[us] & bit(sq) != 0 && opp_pawn_att & bit(sq) == 0 {
                    mg += sign * 24;
                    eg += sign * 12;
                }
            }
        }
    }

    phase = phase.min(PHASE_MAX);
    let mut score = (mg * phase + eg * (PHASE_MAX - phase)) / PHASE_MAX;

    let tempo = 14 * phase / PHASE_MAX;
    score += if pos.stm == Color::White { tempo } else { -tempo };

    if pos.stm == Color::Black {
        -score
    } else {
        score
    }
}

pub fn eval_breakdown(_pos: &Position) -> Vec<(&'static str, i32, i32)> {
    Vec::new()
}
