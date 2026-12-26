use crate::bitboard::*;
use crate::position::Position;
use crate::types::*;

pub fn generate(pos: &Position) -> MoveList {
    let mut list = MoveList::new();
    let us = pos.stm;
    let them = us.flip();
    let own_occ = pos.occ[us.index()];
    let enemy_occ = pos.occ[them.index()];
    let occ = own_occ | enemy_occ;

    // Pawns
    let pawns = pos.pieces_bb(PieceType::Pawn, us);
    let mut pawns_bb = pawns;
    while pawns_bb != 0 {
        let from = pop_lsb(&mut pawns_bb);
        let promotion_rank = if us == Color::White { 6 } else { 1 };
        let forward: i16 = if us == Color::White { 8 } else { -8 };
        let start_rank = if us == Color::White { 1 } else { 6 };

        let to_sq = (from as i16 + forward) as Square;
        if occ & bit(to_sq) == 0 {
            if rank_of(from) == promotion_rank {
                for f in [FLAG_PROMO_N, FLAG_PROMO_B, FLAG_PROMO_R, FLAG_PROMO_Q] {
                    list.push(Move::new(from, to_sq, f));
                }
            } else {
                list.push(Move::new(from, to_sq, FLAG_QUIET));
                if rank_of(from) == start_rank {
                    let dbl = (from as i16 + 2 * forward) as Square;
                    if occ & bit(dbl) == 0 {
                        list.push(Move::new(from, dbl, FLAG_DOUBLE));
                    }
                }
            }
        }

        let mut caps = pawn_attacks(us, from) & enemy_occ;
        while caps != 0 {
            let to = pop_lsb(&mut caps);
            if rank_of(from) == promotion_rank {
                for f in [
                    FLAG_PROMO_CAP_N,
                    FLAG_PROMO_CAP_B,
                    FLAG_PROMO_CAP_R,
                    FLAG_PROMO_CAP_Q,
                ] {
                    list.push(Move::new(from, to, f));
                }
            } else {
                list.push(Move::new(from, to, FLAG_CAPTURE));
            }
        }

        if pos.ep != NO_SQ && pawn_attacks(us, from) & bit(pos.ep) != 0 {
            list.push(Move::new(from, pos.ep, FLAG_EP));
        }
    }

    // Knights
    let mut knights = pos.pieces_bb(PieceType::Knight, us);
    while knights != 0 {
        let from = pop_lsb(&mut knights);
        let mut att = knight_attacks(from) & !own_occ;
        while att != 0 {
            let to = pop_lsb(&mut att);
            let flag = if enemy_occ & bit(to) != 0 {
                FLAG_CAPTURE
            } else {
                FLAG_QUIET
            };
            list.push(Move::new(from, to, flag));
        }
    }

    // Bishops
    let mut bishops = pos.pieces_bb(PieceType::Bishop, us);
    while bishops != 0 {
        let from = pop_lsb(&mut bishops);
        let mut att = bishop_attacks(from, occ) & !own_occ;
        while att != 0 {
            let to = pop_lsb(&mut att);
            let flag = if enemy_occ & bit(to) != 0 {
                FLAG_CAPTURE
            } else {
                FLAG_QUIET
            };
            list.push(Move::new(from, to, flag));
        }
    }

    // Rooks
    let mut rooks = pos.pieces_bb(PieceType::Rook, us);
    while rooks != 0 {
        let from = pop_lsb(&mut rooks);
        let mut att = rook_attacks(from, occ) & !own_occ;
        while att != 0 {
            let to = pop_lsb(&mut att);
            let flag = if enemy_occ & bit(to) != 0 {
                FLAG_CAPTURE
            } else {
                FLAG_QUIET
            };
            list.push(Move::new(from, to, flag));
        }
    }

    // Queens
    let mut queens = pos.pieces_bb(PieceType::Queen, us);
    while queens != 0 {
        let from = pop_lsb(&mut queens);
        let mut att = queen_attacks(from, occ) & !own_occ;
        while att != 0 {
            let to = pop_lsb(&mut att);
            let flag = if enemy_occ & bit(to) != 0 {
                FLAG_CAPTURE
            } else {
                FLAG_QUIET
            };
            list.push(Move::new(from, to, flag));
        }
    }

    // King
    let from = pos.king_sq[us.index()];
    let mut att = king_attacks(from) & !own_occ;
    while att != 0 {
        let to = pop_lsb(&mut att);
        let flag = if enemy_occ & bit(to) != 0 {
            FLAG_CAPTURE
        } else {
            FLAG_QUIET
        };
        list.push(Move::new(from, to, flag));
    }

    // Castling (path squares must be empty and not attacked)
    if us == Color::White {
        if pos.castling & CASTLE_WK != 0 {
            if occ & (bit(5) | bit(6)) == 0
                && !pos.is_attacked(4, Color::Black)
                && !pos.is_attacked(5, Color::Black)
                && !pos.is_attacked(6, Color::Black)
            {
                list.push(Move::new(4, 6, FLAG_KCASTLE));
            }
        }
        if pos.castling & CASTLE_WQ != 0 {
            if occ & (bit(1) | bit(2) | bit(3)) == 0
                && !pos.is_attacked(4, Color::Black)
                && !pos.is_attacked(3, Color::Black)
                && !pos.is_attacked(2, Color::Black)
            {
                list.push(Move::new(4, 2, FLAG_QCASTLE));
            }
        }
    } else {
        if pos.castling & CASTLE_BK != 0 {
            if occ & (bit(61) | bit(62)) == 0
                && !pos.is_attacked(60, Color::White)
                && !pos.is_attacked(61, Color::White)
                && !pos.is_attacked(62, Color::White)
            {
                list.push(Move::new(60, 62, FLAG_KCASTLE));
            }
        }
        if pos.castling & CASTLE_BQ != 0 {
            if occ & (bit(57) | bit(58) | bit(59)) == 0
                && !pos.is_attacked(60, Color::White)
                && !pos.is_attacked(59, Color::White)
                && !pos.is_attacked(58, Color::White)
            {
                list.push(Move::new(60, 58, FLAG_QCASTLE));
            }
        }
    }

    list
}

pub fn generate_legal(pos: &Position) -> MoveList {
    let pseudo = generate(pos);
    let mut legal = MoveList::new();
    for &m in pseudo.as_slice() {
        if pos.is_legal(m) {
            legal.push(m);
        }
    }
    legal
}

/// Captures and promotions only, used by quiescence search.
/// If in check, generates all moves (full evasions).
pub fn generate_captures(pos: &Position) -> MoveList {
    if pos.in_check() {
        return generate(pos);
    }
    let mut list = MoveList::new();
    let us = pos.stm;
    let them = us.flip();
    let own_occ = pos.occ[us.index()];
    let enemy_occ = pos.occ[them.index()];
    let occ = own_occ | enemy_occ;

    let pawns = pos.pieces_bb(PieceType::Pawn, us);
    let mut pawns_bb = pawns;
    while pawns_bb != 0 {
        let from = pop_lsb(&mut pawns_bb);
        let promotion_rank = if us == Color::White { 6 } else { 1 };
        let forward: i16 = if us == Color::White { 8 } else { -8 };

        let to_sq = (from as i16 + forward) as Square;
        if occ & bit(to_sq) == 0 && rank_of(from) == promotion_rank {
            for f in [FLAG_PROMO_N, FLAG_PROMO_B, FLAG_PROMO_R, FLAG_PROMO_Q] {
                list.push(Move::new(from, to_sq, f));
            }
        }

        let mut caps = pawn_attacks(us, from) & enemy_occ;
        while caps != 0 {
            let to = pop_lsb(&mut caps);
            if rank_of(from) == promotion_rank {
                for f in [
                    FLAG_PROMO_CAP_N,
                    FLAG_PROMO_CAP_B,
                    FLAG_PROMO_CAP_R,
                    FLAG_PROMO_CAP_Q,
                ] {
                    list.push(Move::new(from, to, f));
                }
            } else {
                list.push(Move::new(from, to, FLAG_CAPTURE));
            }
        }

        if pos.ep != NO_SQ && pawn_attacks(us, from) & bit(pos.ep) != 0 {
            list.push(Move::new(from, pos.ep, FLAG_EP));
        }
    }

    let mut knights = pos.pieces_bb(PieceType::Knight, us);
    while knights != 0 {
        let from = pop_lsb(&mut knights);
        let mut att = knight_attacks(from) & enemy_occ;
        while att != 0 {
            let to = pop_lsb(&mut att);
            list.push(Move::new(from, to, FLAG_CAPTURE));
        }
    }

    let mut bishops = pos.pieces_bb(PieceType::Bishop, us);
    while bishops != 0 {
        let from = pop_lsb(&mut bishops);
        let mut att = bishop_attacks(from, occ) & enemy_occ;
        while att != 0 {
            let to = pop_lsb(&mut att);
            list.push(Move::new(from, to, FLAG_CAPTURE));
        }
    }

    let mut rooks = pos.pieces_bb(PieceType::Rook, us);
    while rooks != 0 {
        let from = pop_lsb(&mut rooks);
        let mut att = rook_attacks(from, occ) & enemy_occ;
        while att != 0 {
            let to = pop_lsb(&mut att);
            list.push(Move::new(from, to, FLAG_CAPTURE));
        }
    }

    let mut queens = pos.pieces_bb(PieceType::Queen, us);
    while queens != 0 {
        let from = pop_lsb(&mut queens);
        let mut att = queen_attacks(from, occ) & enemy_occ;
        while att != 0 {
            let to = pop_lsb(&mut att);
            list.push(Move::new(from, to, FLAG_CAPTURE));
        }
    }

    let from = pos.king_sq[us.index()];
    let mut att = king_attacks(from) & enemy_occ;
    while att != 0 {
        let to = pop_lsb(&mut att);
        list.push(Move::new(from, to, FLAG_CAPTURE));
    }

    list
}
