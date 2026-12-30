use crate::bitboard::*;
use crate::eval::{evaluate, insufficient_material};
use crate::movegen;
use crate::position::Position;
use crate::tt::*;
use crate::types::*;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub const MAX_PLY: usize = 128;

const CONTEMPT: i32 = 15;
const USE_RECAPTURE: bool = false;
const USE_QS_CHECKS: bool = false;
const USE_PROBCUT: bool = false;
const USE_RAZOR: bool = true;
const USE_FAST_TM: bool = false;

#[derive(Clone, Default)]
pub struct Limits {
    pub depth: Option<i32>,
    pub movetime: Option<u64>,
    pub wtime: Option<u64>,
    pub btime: Option<u64>,
    pub winc: u64,
    pub binc: u64,
    pub movestogo: Option<u64>,
    pub infinite: bool,
    pub nodes: Option<u64>,
}

const MOVE_OVERHEAD_MS: u64 = 30;

pub struct Search {
    pub tt: Arc<TransTable>,
    killers: Vec<[Move; 3]>,
    history: Box<[[[i32; 64]; 64]; 2]>,
    cap_hist: Box<[[[[i32; 6]; 64]; 6]; 2]>,
    corr: Box<[i32; 65536]>,
    counter: Vec<[Move; 64]>, // indexed by piece type (6) x destination (64)
    pub nodes: u64,
    pub pc_tries: u64,
    pub seldepth: usize,
    pub stop: Arc<AtomicBool>,
    pub aborted: bool,
    pub quiet: bool,
    pub skill: u8,
    soft: Option<Instant>,
    hard: Option<Instant>,
    node_limit: Option<u64>,
    evaluations: [i32; MAX_PLY + 2],
    prev_moves: [Move; MAX_PLY + 2],
    path: Vec<u64>,
    lmr: [[i32; 64]; 64],
    excluded: Move,
    pub bullet_move_time: i32,
    pub blitz_move_time: i32,
    pub rapid_move_time: i32,
    tc_class: Option<u8>,
    use_qsee: bool,
    use_se: bool,
    use_hlmr: bool,
}

impl Search {
    pub fn new(hash_mb: usize, stop: Arc<AtomicBool>) -> Search {
        Self::build(Arc::new(TransTable::new(hash_mb)), stop)
    }

    pub fn from_shared(tt: Arc<TransTable>, stop: Arc<AtomicBool>) -> Search {
        Self::build(tt, stop)
    }

    fn build(tt: Arc<TransTable>, stop: Arc<AtomicBool>) -> Search {
        let mut lmr = [[0i32; 64]; 64];
        for d in 1..64 {
            for m in 1..64 {
                lmr[d][m] = (0.75 + (d as f64).ln() * (m as f64).ln() / 1.85) as i32;
            }
        }
        Search {
            tt,
            killers: vec![[NULL_MOVE; 3]; MAX_PLY + 2],
            history: Box::new([[[0; 64]; 64]; 2]),
            cap_hist: Box::new([[[[0; 6]; 64]; 6]; 2]),
            corr: Box::new([0; 65536]),
            counter: vec![[NULL_MOVE; 64]; 6],
            nodes: 0,
            pc_tries: 0,
            seldepth: 0,
            stop,
            aborted: false,
            quiet: false,
            skill: 20,
            soft: None,
            hard: None,
            node_limit: None,
            evaluations: [0; MAX_PLY + 2],
            prev_moves: [NULL_MOVE; MAX_PLY + 2],
            path: Vec::with_capacity(MAX_PLY + 512),
            lmr,
            excluded: NULL_MOVE,
            bullet_move_time: 0,
            blitz_move_time: 0,
            rapid_move_time: 0,
            tc_class: None,
            use_qsee: true,
            use_se: true,
            use_hlmr: true,
        }
    }

    pub fn clear(&mut self) {
        self.tt.clear();
        *self.history = [[[0; 64]; 64]; 2];
        self.counter = vec![[NULL_MOVE; 64]; 6];
        self.killers = vec![[NULL_MOVE; 3]; MAX_PLY + 2];
        self.tc_class = None;
    }

    pub fn new_game(&mut self) {
        self.clear();
    }

    #[inline(always)]
    fn should_stop(&self) -> bool {
        if self.stop.load(Ordering::Relaxed) {
            return true;
        }
        if let Some(nd) = self.node_limit {
            if self.nodes >= nd {
                return true;
            }
        }
        if let Some(h) = self.hard {
            if Instant::now() >= h {
                return true;
            }
        }
        false
    }

    fn compute_deadlines(&mut self, stm: Color, limits: &Limits, opening: bool) {
        self.soft = None;
        self.hard = None;
        self.node_limit = limits.nodes;
        let now = Instant::now();
        if let Some(mt) = limits.movetime {
            let mt = mt.saturating_sub(MOVE_OVERHEAD_MS).max(1);
            self.soft = Some(now + std::time::Duration::from_millis(mt * 85 / 100));
            self.hard = Some(now + std::time::Duration::from_millis(mt));
            return;
        }
        if limits.infinite {
            return;
        }
        let (t, inc) = match stm {
            Color::White => (limits.wtime, limits.winc),
            Color::Black => (limits.btime, limits.binc),
        };
        if let Some(t) = t {
            let (soft, hard) = if USE_FAST_TM {
                // Fast-TM (Lichess bot): t/80 + inc/2, opening discount, bullet cap.
                let mtg = 80u64;
                let mut base = (t / mtg + inc / 2).max(15);
                if opening {
                    base = (base / 2).max(15);
                }
                // Bullet = 1+0/1+1/2+1 style: small increment (<=1s) and short clock.
                // (Blitz 3+2/5+3 with inc 2-3s must NOT be capped to bullet speed.)
                let bullet = inc >= 500 && inc <= 1000 && t < 120_000;
                if bullet {
                    // Bullet: scale with remaining clock — up to 700ms, floor 60ms.
                    base = (t / 30).clamp(60, 700);
                }
                let mut hard = (base * 3 / 2).min(t / 10 + inc / 2).max(1);
                if bullet {
                    hard = hard.min(900);
                }
                (base.max(1), hard)
            } else {
                // Baseline TM (same as KS2): 8% soft / 15% hard below 60s clock.
                let frac = if t < 60_000 { 8 } else { 6 };
                let hard_frac = if t < 60_000 { 15 } else { 12 };
                let base = (t * frac / 100).max(30).saturating_sub(MOVE_OVERHEAD_MS).max(1);
                let soft = base.max(1);
                let hard = (t * hard_frac / 100).max(base * 2).max(1);
                let hard_cap = t * 3 / 10 + inc;
                let hard = hard.min(hard_cap);
                (soft, hard)
            };
            self.soft = Some(
                now + std::time::Duration::from_millis(soft.saturating_sub(MOVE_OVERHEAD_MS).max(1)),
            );
            self.hard = Some(
                now + std::time::Duration::from_millis(hard.saturating_sub(MOVE_OVERHEAD_MS).max(1)),
            );
        }
    }

    pub fn think(
        &mut self,
        pos: &Position,
        limits: &Limits,
        game_history: &[u64],
    ) -> (Move, i32, Vec<Move>) {
        self.nodes = 0;
        self.seldepth = 0;
        self.aborted = false;
        self.path.clear();
        self.path.extend_from_slice(game_history);
        for k in self.killers.iter_mut() {
            *k = [NULL_MOVE; 3];
        }
        self.tt.new_search();
        self.compute_deadlines(pos.stm, limits, game_history.len() < 16);

        let root_moves = movegen::generate_legal(pos);
        if root_moves.len == 0 {
            return (NULL_MOVE, 0, Vec::new());
        }
        if root_moves.len == 1 {
            let m = root_moves.as_slice()[0];
            if !self.quiet {
                println!(
                    "info depth 0 score cp 0 nodes 0 nps 0 time 0 pv {}",
                    m.to_uci(false)
                );
            }
            return (m, 0, vec![m]);
        }

        let mut best_move = root_moves.as_slice()[0];
        let mut best_score = 0i32;
        let mut best_pv: Vec<Move> = Vec::new();
        let start = Instant::now();
        let mut max_depth = limits
            .depth
            .unwrap_or(MAX_PLY as i32 - 4)
            .min(MAX_PLY as i32 - 4);
        if self.skill < 20 {
            let cap = (self.skill as i32 / 2) + 1;
            max_depth = max_depth.min(cap.max(1));
        }

        let mut prev_score = 0i32;
        let mut stability = 0i32;
        let mut last_best = NULL_MOVE;
        for depth in 1..=max_depth {
            if self.should_stop() {
                self.aborted = true;
                break;
            }
            let score = self.aspiration(pos, depth, prev_score);
            if self.aborted {
                break;
            }
            prev_score = score;
            best_score = score;
            let pv = self.extract_pv(pos);
            if let Some(&m) = pv.first() {
                if m == last_best {
                    stability += 1;
                } else {
                    stability = 0;
                    last_best = m;
                }
                best_move = m;
                best_pv = pv;
            }
            let elapsed = start.elapsed().as_millis().max(1) as u64;
            let nps = self.nodes * 1000 / elapsed;
            if !self.quiet {
                let score_str = format_score(score);
                let pv_str: Vec<String> = best_pv.iter().map(|m| m.to_uci(false)).collect();
                println!(
                    "info depth {} seldepth {} score {} nodes {} nps {} hashfull {} time {} pv {}",
                    depth,
                    self.seldepth,
                    score_str,
                    self.nodes,
                    nps,
                    self.tt.hashfull(),
                    elapsed,
                    pv_str.join(" ")
                );
                let _ = io::stdout().flush();
            }

            if score.abs() >= MATE_SCORE - 100 {
                break;
            }
            if let Some(soft) = self.soft {
                // if the best move just changed, keep looking a bit longer
                if Instant::now() >= soft && stability >= 2 {
                    break;
                }
            }
            if self.should_stop() {
                break;
            }
        }

        // weaken below full skill: sometimes play a random legal move
        if self.skill < 20 {
            let mut rng = pos.hash
                ^ self.nodes.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() as u64)
                    .unwrap_or(0);
            rng ^= rng >> 33;
            rng = rng.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
            rng ^= rng >> 33;
            let chance = (20 - self.skill) as u64 * 4; // percent
            if rng % 100 < chance {
                let pick = (rng / 100) as usize % root_moves.len;
                best_move = root_moves.as_slice()[pick];
                best_pv = vec![best_move];
            }
        }

        (best_move, best_score, best_pv)
    }

    fn aspiration(&mut self, pos: &Position, depth: i32, prev: i32) -> i32 {
        // Tighter initial window (12 cp) doubling on each fail.
        let mut delta = 12i32;
        let mut alpha = -INF;
        let mut beta = INF;
        if depth >= 4 && prev.abs() < MATE_BOUND {
            alpha = (prev - delta).max(-INF);
            beta = (prev + delta).min(INF);
        }
        let mut retries = 0;
        loop {
            let score = self.search(pos, depth, alpha, beta, 0, true);
            if self.aborted {
                return 0;
            }
            if score <= alpha {
                alpha = (score - delta).max(-INF);
                delta = (delta * 2).min(2000);
            } else if score >= beta {
                beta = (score + delta).min(INF);
                delta = (delta * 2).min(2000);
            } else {
                return score;
            }
            retries += 1;
            if retries > 12 || self.should_stop() {
                return score;
            }
        }
    }

    fn search(
        &mut self,
        pos: &Position,
        mut depth: i32,
        mut alpha: i32,
        mut beta: i32,
        ply: usize,
        pv: bool,
    ) -> i32 {
        if self.should_stop() {
            self.aborted = true;
            return 0;
        }
        self.nodes += 1;
        if ply > self.seldepth {
            self.seldepth = ply;
        }
        if ply >= MAX_PLY - 2 {
            return evaluate(pos);
        }
        if self.nodes & 63 == 0 && self.should_stop() {
            self.aborted = true;
            return 0;
        }

        let excluded_here = self.excluded;
        self.excluded = NULL_MOVE;

        let in_check = pos.in_check();

        if ply > 0 {
            // mate distance pruning
            alpha = alpha.max(-MATE_SCORE + ply as i32);
            beta = beta.min(MATE_SCORE - ply as i32 - 1);
            if alpha >= beta {
                return alpha;
            }
            // draws (with small contempt: avoid drawing when the root side is better)
            let draw_score = if ply % 2 == 0 { -CONTEMPT } else { CONTEMPT };
            if pos.halfmove >= 100 || self.is_repetition(pos.hash) {
                return draw_score;
            }
            if insufficient_material(pos) {
                return draw_score;
            }
        }

        // TT probe (with prefetch)
        self.tt.prefetch(pos.hash);
        let mut tt_move = NULL_MOVE;
        let mut tt_probe = None;
        if excluded_here.is_null() {
            if let Some(p) = self.tt.probe(pos.hash) {
                tt_move = p.mv;
                tt_probe = Some(p);
                if !pv && p.depth >= depth {
                    let sc = score_from_tt(p.score, ply);
                    match p.bound {
                        BOUND_EXACT => return sc,
                        BOUND_LOWER => {
                            if sc >= beta {
                                return sc;
                            }
                        }
                        BOUND_UPPER => {
                            if sc <= alpha {
                                return sc;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        // Internal iterative reduction (IIR): with no TT move the node is
        // likely poorly ordered; search one ply shallower to get a move.
        if tt_move.is_null() && depth >= 4 && !in_check && excluded_here.is_null() {
            depth -= 1;
        }

        if depth <= 0 {
            return self.qsearch(pos, alpha, beta, ply);
        }

        let eval = if in_check {
            -INF
        } else {
            let idx = (pos.hash as usize) & 0xffff;
            evaluate(pos) + self.corr[idx] / 16
        };
        self.evaluations[ply] = eval;
        let improving = if in_check {
            true
        } else if ply >= 2 {
            eval > self.evaluations[ply - 2]
        } else {
            true
        };

        if !pv && !in_check {
            // razoring: if even the tactical continuation cannot reach alpha
            if USE_RAZOR && depth <= 4 && eval + 250 * depth < alpha {
                let q = self.qsearch(pos, alpha, beta, ply);
                if q < alpha {
                    return q;
                }
            }
            // reverse futility pruning
            if depth <= 8 && eval - 75 * depth >= beta && eval.abs() < MATE_BOUND {
                return eval;
            }
            // null move pruning
            if depth >= 3
                && eval >= beta
                && beta > -MATE_BOUND
                && has_non_pawn_material(pos, pos.stm)
            {
                let r = (2 + depth / 6 + (eval - beta) / 180).min(depth - 1);
                let mut np = *pos;
                np.make_null_move();
                self.prev_moves[ply] = NULL_MOVE;
                self.path.push(np.hash);
                let score = -self.search(&np, depth - r - 1, -beta, -beta + 1, ply + 1, false);
                self.path.pop();
                if self.aborted {
                    return 0;
                }
                if score >= beta {
                    if score.abs() >= MATE_BOUND {
                        return beta;
                    }
                    return score;
                }
            }
        }

        // check extension
        let extension = if in_check && ply < 40 { 1 } else { 0 };
        let mut search_depth = depth + extension;

        // singular extension: if the TT move looks forced, extend it
        let mut tt_extension = 0;
        if self.use_se
            && excluded_here.is_null()
            && depth >= 6
            && !tt_move.is_null()
            && !tt_move.is_capture()
            && !in_check
        {
            if let Some(p) = tt_probe {
                if p.depth >= depth - 3
                    && (p.bound == BOUND_LOWER || p.bound == BOUND_EXACT)
                    && !p.mv.is_null()
                {
                    let tt_score = score_from_tt(p.score, ply);
                    if tt_score.abs() < MATE_BOUND {
                        let sb = tt_score - 3 * depth / 2;
                        self.excluded = tt_move;
                        let score = self.search(pos, (depth - 2) / 2, sb - 1, sb, ply, false);
                        self.excluded = NULL_MOVE;
                        if self.aborted {
                            return 0;
                        }
                        if score < sb {
                            tt_extension = 1;
                        }
                    }
                }
            }
        }

        // ProbCut: a capture that beats an inflated beta at reduced depth is a
        // strong cutoff candidate.
        if USE_PROBCUT && !pv && !in_check && depth >= 6 && excluded_here.is_null() && !tt_move.is_null() {
            self.pc_tries += 1;
            let pc_beta = beta + 230;
            if pc_beta < MATE_BOUND {
                let pcl = movegen::generate_captures(pos);
                for &m in pcl.as_slice() {
                    if m == excluded_here || !pos.is_legal(m) {
                        continue;
                    }
                    if see(pos, m) < 0 {
                        continue;
                    }
                    let mut child = *pos;
                    child.make_move(m);
                    self.path.push(child.hash);
                    let sc = -self.search(&child, depth - 4, -pc_beta, -pc_beta + 1, ply + 1, false);
                    self.path.pop();
                    if self.aborted {
                        return 0;
                    }
                    if sc >= pc_beta {
                        return pc_beta;
                    }
                }
            }
        }

        let mut moves = movegen::generate(pos);
        let mut scores = self.score_moves(pos, &moves, tt_move, ply);
        let old_alpha = alpha;
        let mut best_score = -INF;
        let mut best_move = NULL_MOVE;
        let mut legal = 0usize;
        let mut quiets_tried: [Move; 64] = [NULL_MOVE; 64];
        let mut quiet_count = 0usize;

        for i in 0..moves.len {
            let m = pick_move(&mut moves, &mut scores, i);
            if m == excluded_here {
                continue;
            }
            if !pos.is_legal(m) {
                continue;
            }
            legal += 1;
            let is_quiet = !m.is_capture() && !m.is_promo();
            if is_quiet && quiet_count < 64 {
                quiets_tried[quiet_count] = m;
                quiet_count += 1;
            }

            // futility pruning for quiets at shallow depth
            if !pv
                && !in_check
                && is_quiet
                && legal > 1
                && depth <= 3
                && eval + 100 * depth <= alpha
            {
                continue;
            }

            // late move pruning: at shallow depths skip late quiet moves
            if !pv
                && !in_check
                && is_quiet
                && depth <= 4
                && legal as i32 > 3 + depth * depth / 2
                && best_score > -MATE_BOUND
            {
                continue;
            }

            // SEE pruning: skip quiets that lose material on the target square
            if self.use_qsee
                && !pv
                && !in_check
                && is_quiet
                && legal > 1
                && depth <= 6
                && best_score > -MATE_BOUND
                && see(pos, m) < -75 * depth
            {
                continue;
            }

            let mut child = *pos;
            child.make_move(m);
            let recapture_ext = if USE_RECAPTURE && ply > 0 && ply < 40 && depth >= 2 {
                let prev = self.prev_moves[ply - 1];
                if !prev.is_null() && prev.is_capture() && m.is_capture() && m.to() == prev.to() {
                    1
                } else {
                    0
                }
            } else {
                0
            };
            let new_depth = search_depth - 1 + recapture_ext + if m == tt_move { tt_extension } else { 0 };

            let mut score;
            if legal == 1 {
                self.prev_moves[ply] = m;
                self.path.push(child.hash);
                score = -self.search(&child, new_depth, -beta, -alpha, ply + 1, pv);
                self.path.pop();
            } else {
                let mut r = 0;
                if depth >= 3 && is_quiet && legal > 3 {
                    r = self.lmr[depth.min(63) as usize][legal.min(63) as usize];
                    if pv {
                        r -= 1;
                    }
                    if !improving {
                        r += 1;
                    }
                    if self.use_hlmr {
                        let h = self.history[pos.stm.index()][m.from() as usize][m.to() as usize];
                        if h > 3000 {
                            r -= 1;
                        } else if h < -1000 {
                            r += 1;
                        }
                    }
                    r = r.clamp(0, (new_depth - 1).max(0));
                }
                self.prev_moves[ply] = m;
                self.path.push(child.hash);
                score = -self.search(&child, new_depth - r, -alpha - 1, -alpha, ply + 1, false);
                if score > alpha && r > 0 {
                    score = -self.search(&child, new_depth, -alpha - 1, -alpha, ply + 1, false);
                }
                if score > alpha && score < beta {
                    score = -self.search(&child, new_depth, -beta, -alpha, ply + 1, pv);
                }
                self.path.pop();
            }
            if self.aborted {
                return 0;
            }

            if score > best_score {
                best_score = score;
                best_move = m;
                if score > alpha {
                    alpha = score;
                    if score >= beta {
                        if is_quiet {
                            self.update_quiet_stats(pos, m, depth, ply, &quiets_tried[..quiet_count]);
                        } else if m.is_capture() {
                            let bonus = (depth * depth * 4).min(1200);
                            let cpt = piece_type(pos.piece_at(m.from())).index();
                            let vpt = if m.flag() == FLAG_EP {
                                PieceType::Pawn.index()
                            } else {
                                let p = pos.piece_at(m.to());
                                if p != EMPTY {
                                    piece_type(p).index()
                                } else {
                                    0
                                }
                            };
                            let us = pos.stm.index();
                            let e = &mut self.cap_hist[us][cpt][m.to() as usize][vpt];
                            *e = (*e + bonus).min(100_000);
                        }
                        break;
                    }
                }
            }
        }

        if legal == 0 {
            return if in_check {
                -MATE_SCORE + ply as i32
            } else {
                0
            };
        }

        // correction history: remember (search score - static eval)
        if !in_check && depth >= 4 && best_score.abs() < MATE_BOUND {
            let idx = (pos.hash as usize) & 0xffff;
            let diff = (best_score - eval).clamp(-100, 100);
            self.corr[idx] += (diff * 16 - self.corr[idx]) / 16;
        }

        let bound = if best_score >= beta {
            BOUND_LOWER
        } else if best_score > old_alpha {
            BOUND_EXACT
        } else {
            BOUND_UPPER
        };
        if excluded_here.is_null() {
            self.tt.store(
                pos.hash,
                best_move,
                score_to_tt(best_score, ply),
                depth,
                bound,
            );
        }

        best_score
    }

    fn qsearch(&mut self, pos: &Position, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        self.nodes += 1;
        if ply > self.seldepth {
            self.seldepth = ply;
        }
        if ply >= MAX_PLY - 2 {
            return evaluate(pos);
        }
        if self.nodes & 63 == 0 && self.should_stop() {
            self.aborted = true;
            return 0;
        }

        let in_check = pos.in_check();

        let mut tt_move = NULL_MOVE;
        if let Some(p) = self.tt.probe(pos.hash) {
            tt_move = p.mv;
            let sc = score_from_tt(p.score, ply);
            match p.bound {
                BOUND_EXACT => return sc,
                BOUND_LOWER => {
                    if sc >= beta {
                        return sc;
                    }
                }
                BOUND_UPPER => {
                    if sc <= alpha {
                        return sc;
                    }
                }
                _ => {}
            }
        }

        let mut best_score;
        let mut moves;
        if in_check {
            // generate all evasions
            moves = movegen::generate(pos);
            best_score = -INF;
        } else {
            let stand = evaluate(pos);
            best_score = stand;
            if stand >= beta {
                return stand;
            }
            if stand > alpha {
                alpha = stand;
            }
            moves = movegen::generate_captures(pos);
            // qsearch checks: also try checking moves at shallow plies
            if USE_QS_CHECKS && ply < 14 {
                let all = movegen::generate_legal(pos);
                for j in 0..all.len {
                    let m = all.moves[j];
                    if m.is_capture() || m.is_promo() {
                        continue;
                    }
                    let mut child = *pos;
                    child.make_move(m);
                    if child.in_check() && moves.len < 250 {
                        moves.moves[moves.len] = m;
                        moves.len += 1;
                    }
                }
            }
        }
        let mut scores = [0i32; 256];
        for i in 0..moves.len {
            let m = moves.moves[i];
            scores[i] = if m == tt_move {
                1_000_000
            } else if m.is_capture() {
                let victim = if m.flag() == FLAG_EP {
                    value_of(PieceType::Pawn)
                } else {
                    let p = pos.piece_at(m.to());
                    if p != EMPTY {
                        value_of(piece_type(p))
                    } else {
                        0
                    }
                };
                let mover = value_of(piece_type(pos.piece_at(m.from())));
                100_000 + victim * 16 - mover
            } else if m.is_promo() {
                90_000 + value_of(m.promo_pt())
            } else {
                0
            };
        }

        let mut legal = 0usize;
        let mut best_move_q = NULL_MOVE;
        for i in 0..moves.len {
            let m = pick_move(&mut moves, &mut scores, i);
            if !pos.is_legal(m) {
                continue;
            }
            legal += 1;

            if !in_check {
                // delta pruning
                let victim = if m.flag() == FLAG_EP {
                    value_of(PieceType::Pawn)
                } else if m.is_capture() {
                    let p = pos.piece_at(m.to());
                    if p != EMPTY {
                        value_of(piece_type(p))
                    } else {
                        0
                    }
                } else {
                    0
                };
                if !m.is_promo() && best_score + victim + 200 <= alpha {
                    continue;
                }
                // SEE pruning: skip bad captures
                if m.is_capture() && !m.is_promo() && see(pos, m) < 0 {
                    continue;
                }
            }

            let mut child = *pos;
            child.make_move(m);
            let score = -self.qsearch(&child, -beta, -alpha, ply + 1);
            if self.aborted {
                return 0;
            }
            if score > best_score {
                best_score = score;
                best_move_q = m;
                if score > alpha {
                    alpha = score;
                    if score >= beta {
                        break;
                    }
                }
            }
        }

        if in_check && legal == 0 {
            return -MATE_SCORE + ply as i32;
        }

        let bound = if best_score >= beta {
            BOUND_LOWER
        } else if best_score > alpha {
            BOUND_EXACT
        } else {
            BOUND_UPPER
        };
        self.tt
            .store(pos.hash, best_move_q, score_to_tt(best_score, ply), 0, bound);

        best_score
    }

    fn score_moves(
        &self,
        pos: &Position,
        list: &MoveList,
        tt_move: Move,
        ply: usize,
    ) -> [i32; 256] {
        let mut scores = [0i32; 256];
        let prev = if ply > 0 {
            self.prev_moves[ply - 1]
        } else {
            NULL_MOVE
        };
        let counter_move = if !prev.is_null() {
            let p = pos.piece_at(prev.to());
            if p != EMPTY {
                self.counter[piece_type(p).index()][prev.to() as usize]
            } else {
                NULL_MOVE
            }
        } else {
            NULL_MOVE
        };
        let us = pos.stm.index();
        let k0 = self.killers[ply][0];
        let k1 = self.killers[ply][1];
        let k2 = self.killers[ply][2];

        for i in 0..list.len {
            let m = list.moves[i];
            let s;
            if m == tt_move {
                s = 3_000_000;
            } else if m.is_promo() {
                s = 2_200_000 + value_of(m.promo_pt());
            } else if m.is_capture() {
                let (victim, vpt) = if m.flag() == FLAG_EP {
                    (value_of(PieceType::Pawn), PieceType::Pawn.index())
                } else {
                    let p = pos.piece_at(m.to());
                    if p != EMPTY {
                        (value_of(piece_type(p)), piece_type(p).index())
                    } else {
                        (0, 0)
                    }
                };
                let mover = value_of(piece_type(pos.piece_at(m.from())));
                let cpt = piece_type(pos.piece_at(m.from())).index();
                let ch = self.cap_hist[us][cpt][m.to() as usize][vpt].min(1000);
                if see(pos, m) >= 0 {
                    s = 2_000_000 + victim * 16 - mover + ch;
                } else {
                    s = -100_000 + victim * 16 - mover + ch;
                }
            } else if m == k0 {
                s = 1_900_000;
            } else if m == k1 {
                s = 1_800_000;
            } else if m == k2 {
                s = 1_750_000;
            } else if m == counter_move {
                s = 1_700_000;
            } else {
                s = self.history[us][m.from() as usize][m.to() as usize].min(1_600_000);
            }
            scores[i] = s;
        }
        scores
    }

    fn update_quiet_stats(&mut self, pos: &Position, m: Move, depth: i32, ply: usize, tried: &[Move]) {
        let us = pos.stm.index();
        let bonus = (depth * depth * 4).min(1200);
        let from = m.from() as usize;
        let to = m.to() as usize;
        // history gravity: saturate smoothly instead of hard clamping
        let h = self.history[us][from][to];
        self.history[us][from][to] = (h + bonus - h * bonus / 16000).clamp(-200_000, 200_000);
        for &q in tried {
            if q != m && !q.is_null() {
                let f = q.from() as usize;
                let t = q.to() as usize;
                let h = self.history[us][f][t];
                let pen = bonus / 2;
                self.history[us][f][t] = (h - pen + h * pen / 16000).clamp(-200_000, 200_000);
            }
        }
        if self.killers[ply][0] != m {
            self.killers[ply][2] = self.killers[ply][1];
            self.killers[ply][1] = self.killers[ply][0];
            self.killers[ply][0] = m;
        }
        if ply > 0 {
            let prev = self.prev_moves[ply - 1];
            if !prev.is_null() {
                let p = pos.piece_at(prev.to());
                if p != EMPTY {
                    self.counter[piece_type(p).index()][prev.to() as usize] = m;
                }
            }
        }
    }

    fn is_repetition(&self, hash: u64) -> bool {
        let n = self.path.len();
        if n < 5 {
            return false;
        }
        let mut i = n as i64 - 3;
        let stop = (n as i64 - 1 - 100).max(0);
        while i >= stop {
            if self.path[i as usize] == hash {
                return true;
            }
            i -= 2;
        }
        false
    }

    fn extract_pv(&self, pos: &Position) -> Vec<Move> {
        let mut p = *pos;
        let mut pv = Vec::new();
        let mut seen: Vec<u64> = Vec::with_capacity(64);
        for _ in 0..64 {
            if seen.contains(&p.hash) {
                break;
            }
            seen.push(p.hash);
            let e = match self.tt.probe(p.hash) {
                Some(e) => e,
                None => break,
            };
            if e.mv.is_null() {
                break;
            }
            let legal = movegen::generate_legal(&p);
            let mut found = None;
            for &m in legal.as_slice() {
                if m.from() == e.mv.from() && m.to() == e.mv.to() {
                    let promo_ok = if m.is_promo() && e.mv.is_promo() {
                        m.promo_pt() == e.mv.promo_pt()
                    } else {
                        m.is_promo() == e.mv.is_promo()
                    };
                    if promo_ok {
                        found = Some(m);
                        break;
                    }
                }
            }
            match found {
                Some(m) => {
                    pv.push(m);
                    p.make_move(m);
                }
                None => break,
            }
        }
        pv
    }
}

#[inline(always)]
fn has_non_pawn_material(pos: &Position, color: Color) -> bool {
    let pieces = pos.bb[PieceType::Knight.index()]
        | pos.bb[PieceType::Bishop.index()]
        | pos.bb[PieceType::Rook.index()]
        | pos.bb[PieceType::Queen.index()];
    pieces & pos.occ[color.index()] != 0
}

#[inline(always)]
fn pick_move(moves: &mut MoveList, scores: &mut [i32; 256], from: usize) -> Move {
    let mut best = from;
    for j in (from + 1)..moves.len {
        if scores[j] > scores[best] {
            best = j;
        }
    }
    moves.moves.swap(from, best);
    scores.swap(from, best);
    moves.moves[from]
}

#[inline(always)]
fn score_to_tt(score: i32, ply: usize) -> i32 {
    if score >= MATE_BOUND {
        score + ply as i32
    } else if score <= -MATE_BOUND {
        score - ply as i32
    } else {
        score
    }
}

#[inline(always)]
fn score_from_tt(score: i32, ply: usize) -> i32 {
    if score >= MATE_BOUND {
        score - ply as i32
    } else if score <= -MATE_BOUND {
        score + ply as i32
    } else {
        score
    }
}

pub fn format_score(score: i32) -> String {
    if score >= MATE_BOUND {
        let mate_in = (MATE_SCORE - score + 1) / 2;
        format!("mate {}", mate_in)
    } else if score <= -MATE_BOUND {
        let mate_in = -((MATE_SCORE + score + 1) / 2);
        format!("mate {}", mate_in)
    } else {
        format!("cp {}", score)
    }
}

pub fn see(pos: &Position, m: Move) -> i32 {
    let to = m.to();
    let from = m.from();
    let us = pos.stm;

    let mut gain = [0i32; 40];
    let mut on_to: i32;
    if m.flag() == FLAG_EP {
        on_to = value_of(PieceType::Pawn);
    } else if m.is_capture() {
        let p = pos.piece_at(to);
        on_to = if p != EMPTY {
            value_of(piece_type(p))
        } else {
            0
        };
    } else {
        on_to = 0;
    }
    if m.is_promo() {
        on_to += value_of(m.promo_pt()) - value_of(PieceType::Pawn);
    }
    gain[0] = on_to;

    let mut occ = pos.occupied();
    if m.flag() == FLAG_EP {
        let cap_sq = if us == Color::White { to - 8 } else { to + 8 };
        occ &= !bit(cap_sq);
    }
    occ &= !bit(from);
    let mut attackers = pos.attackers_to(to, occ); // occupancy without the moving piece
    let mut side = us.flip();
    let mut value_now = value_of(piece_type(pos.piece_at(from))); // piece now on `to`
    let mut d = 0usize;

    loop {
        if d >= 38 {
            break;
        }
        attackers &= occ;
        let my = attackers & pos.occ[side.index()];
        if my == 0 {
            break;
        }
        let mut chosen = 0u64;
        let mut chosen_pt = PieceType::King;
        for pt in [
            PieceType::Pawn,
            PieceType::Knight,
            PieceType::Bishop,
            PieceType::Rook,
            PieceType::Queen,
            PieceType::King,
        ] {
            let cand = my & pos.bb[pt.index()];
            if cand != 0 {
                chosen = cand & cand.wrapping_neg();
                chosen_pt = pt;
                break;
            }
        }
        if chosen == 0 {
            break;
        }
        if chosen_pt == PieceType::King {
            // king cannot recapture on a defended square
            let rest = (attackers & occ & !bit(lsb(chosen))) & pos.occ[side.flip().index()];
            if rest != 0 {
                break;
            }
            d += 1;
            gain[d] = value_now - gain[d - 1];
            break;
        }
        d += 1;
        gain[d] = value_now - gain[d - 1];
        let sq = lsb(chosen);
        value_now = value_of(chosen_pt);
        occ &= !bit(sq);
        attackers |= rook_attacks(to, occ)
            & (pos.bb[PieceType::Rook.index()] | pos.bb[PieceType::Queen.index()]);
        attackers |= bishop_attacks(to, occ)
            & (pos.bb[PieceType::Bishop.index()] | pos.bb[PieceType::Queen.index()]);
        side = side.flip();
    }

    let mut dd = d;
    while dd > 0 {
        gain[dd - 1] = gain[dd - 1].min(-gain[dd]);
        dd -= 1;
    }
    gain[0]
}
