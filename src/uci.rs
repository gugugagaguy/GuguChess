use crate::movegen;
use crate::perft;
use crate::position::Position;
use crate::search::{Limits, Search};
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

pub struct Uci {
    pos: Position,
    search: Arc<Mutex<Search>>,
    game_hist: Vec<u64>,
    go_thread: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    threads: usize,
}

impl Uci {
    pub fn new() -> Uci {
        // Eagerly initialize attack tables (magic number search) so the first
        // search does not stall on the engine's clock.
        let _ = crate::bitboard::tables();
        let stop = Arc::new(AtomicBool::new(false));
        let search = Arc::new(Mutex::new(Search::new(64, stop.clone())));
        Uci {
            pos: Position::startpos(),
            search,
            game_hist: Vec::new(),
            go_thread: None,
            stop,
            threads: 1,
        }
    }

    pub fn run(&mut self) {
        self.game_hist.push(self.pos.hash);
        let stdin = io::stdin();
        let mut lines = stdin.lock().lines();
        while let Some(Ok(line)) = lines.next() {
            let mut it = line.split_whitespace();
            let cmd = it.next().unwrap_or("");
            match cmd {
                "uci" => {
                    println!("id name GuguChess 1.5.4");
                    println!("id author Janardan Bora");
                    println!("option name Hash type spin default 64 min 1 max 2048");
                    println!("option name Threads type spin default 1 min 1 max 16");
                    println!("option name Skill Level type spin default 20 min 0 max 20");
                    println!("option name Bullet Move Time type spin default 0 min 0 max 60000");
                    println!("option name Blitz Move Time type spin default 0 min 0 max 60000");
                    println!("option name Rapid Move Time type spin default 0 min 0 max 60000");
                    println!("option name Clear Hash type button");
                    println!("uciok");
                }
                "isready" => println!("readyok"),
                "ucinewgame" => {
                    self.stop_search();
                    self.search.lock().unwrap().new_game();
                    self.game_hist.clear();
                    self.pos = Position::startpos();
                    self.game_hist.push(self.pos.hash);
                }
                "position" => self.handle_position(&line),
                "go" => self.handle_go(&line),
                "stop" => self.stop_search(),
                "quit" => {
                    self.stop_search();
                    break;
                }
                "setoption" => self.handle_setoption(&line),
                "d" => {
                    println!("Fen: {}", self.pos.to_fen());
                    println!("Hash: {:016x}", self.pos.hash);
                }
                "evalb" => {
                    for (name, mg, eg) in crate::eval::eval_breakdown(&self.pos) {
                        println!("{:16} mg={:6} eg={:6}", name, mg, eg);
                    }
                    println!("evaluate() = {}", crate::eval::evaluate(&self.pos));
                }
                "evbench" => {
                    let n: u64 = 200_000;
                    let t0 = std::time::Instant::now();
                    let mut acc: i64 = 0;
                    for _ in 0..n {
                        acc += crate::eval::evaluate(&self.pos) as i64;
                    }
                    let el = t0.elapsed().as_secs_f64();
                    println!(
                        "evbench {} evals in {:.3}s -> {:.0} evals/s (checksum {})",
                        n,
                        el,
                        n as f64 / el,
                        acc
                    );
                }
                "perft" => {
                    let d: u32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(5);
                    let start = std::time::Instant::now();
                    let n = perft::perft(&self.pos, d);
                    println!(
                        "perft({}) = {} in {:?} ({:.1} Mnps)",
                        d,
                        n,
                        start.elapsed(),
                        n as f64 / start.elapsed().as_secs_f64() / 1e6
                    );
                }
                _ => {}
            }
            let _ = io::stdout().flush();
        }
    }

    fn stop_search(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.go_thread.take() {
            let _ = h.join();
        }
        self.stop.store(false, Ordering::Relaxed);
    }

    fn handle_position(&mut self, line: &str) {
        self.stop_search();
        let mut it = line.split_whitespace();
        it.next();
        let mut pos;
        match it.next() {
            Some("startpos") => pos = Position::startpos(),
            Some("fen") => {
                let mut fen = String::new();
                loop {
                    match it.clone().next() {
                        Some(tok) if tok != "moves" => {
                            fen.push_str(it.next().unwrap());
                            fen.push(' ');
                        }
                        _ => break,
                    }
                }
                pos = Position::from_fen(fen.trim()).unwrap_or_else(|_| Position::startpos());
            }
            _ => return,
        }
        let mut hist = vec![pos.hash];
        let rest: Vec<&str> = it.collect();
        if let Some(idx) = rest.iter().position(|&t| t == "moves") {
            for mv_str in &rest[idx + 1..] {
                let legal = movegen::generate_legal(&pos);
                let mut found = None;
                for &m in legal.as_slice() {
                    if m.to_uci(false) == *mv_str {
                        found = Some(m);
                        break;
                    }
                }
                match found {
                    Some(m) => {
                        pos.make_move(m);
                        hist.push(pos.hash);
                    }
                    None => break,
                }
            }
        }
        self.pos = pos;
        self.game_hist = hist;
    }

    fn handle_go(&mut self, line: &str) {
        self.stop_search();
        let mut limits = Limits::default();
        let toks: Vec<&str> = line.split_whitespace().collect();
        let mut i = 1;
        while i < toks.len() {
            match toks[i] {
                "wtime" => {
                    i += 1;
                    limits.wtime = toks.get(i).and_then(|s| s.parse().ok());
                }
                "btime" => {
                    i += 1;
                    limits.btime = toks.get(i).and_then(|s| s.parse().ok());
                }
                "winc" => {
                    i += 1;
                    limits.winc = toks.get(i).and_then(|s| s.parse().ok()).unwrap_or(0);
                }
                "binc" => {
                    i += 1;
                    limits.binc = toks.get(i).and_then(|s| s.parse().ok()).unwrap_or(0);
                }
                "movestogo" => {
                    i += 1;
                    limits.movestogo = toks.get(i).and_then(|s| s.parse().ok());
                }
                "movetime" => {
                    i += 1;
                    limits.movetime = toks.get(i).and_then(|s| s.parse().ok());
                }
                "depth" => {
                    i += 1;
                    limits.depth = toks.get(i).and_then(|s| s.parse().ok());
                }
                "nodes" => {
                    i += 1;
                    limits.nodes = toks.get(i).and_then(|s| s.parse().ok());
                }
                "infinite" => limits.infinite = true,
                _ => {}
            }
            i += 1;
        }
        let pos = self.pos;
        let hist = self.game_hist.clone();
        let search = Arc::clone(&self.search);
        let stop = Arc::clone(&self.stop);
        let nthreads = self.threads.max(1);
        let tt = Arc::clone(&self.search.lock().unwrap().tt);
        self.go_thread = Some(std::thread::spawn(move || {
            let mut helpers = Vec::new();
            for _ in 1..nthreads {
                let h_tt = Arc::clone(&tt);
                let h_stop = Arc::clone(&stop);
                let h_pos = pos;
                let h_hist = hist.clone();
                let h_limits = limits.clone();
                helpers.push(std::thread::spawn(move || {
                    let mut hs = Search::from_shared(h_tt, h_stop);
                    hs.quiet = true;
                    let _ = hs.think(&h_pos, &h_limits, &h_hist);
                }));
            }
            let mut s = search.lock().unwrap();
            let (best, _score, pv) = s.think(&pos, &limits, &hist);
            stop.store(true, Ordering::Relaxed);
            for h in helpers {
                let _ = h.join();
            }
            let mut out = if best.is_null() {
                "bestmove 0000".to_string()
            } else {
                format!("bestmove {}", best.to_uci(false))
            };
            if pv.len() >= 2 {
                out.push_str(&format!(" ponder {}", pv[1].to_uci(false)));
            }
            println!("{}", out);
            let _ = io::stdout().flush();
        }));
    }

    fn handle_setoption(&mut self, line: &str) {
        self.stop_search();
        let toks: Vec<&str> = line.split_whitespace().collect();
        let mut name_parts = Vec::new();
        let mut value = String::new();
        let mut i = 1;
        while i < toks.len() {
            match toks[i] {
                "name" => {
                    i += 1;
                    while i < toks.len() && toks[i] != "value" {
                        name_parts.push(toks[i]);
                        i += 1;
                    }
                    continue;
                }
                "value" => {
                    i += 1;
                    while i < toks.len() {
                        value.push_str(toks[i]);
                        value.push(' ');
                        i += 1;
                    }
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
        let name = name_parts.join(" ");
        match name.as_str() {
            "Hash" => {
                if let Ok(mb) = value.trim().parse::<usize>() {
                    let tt = Arc::new(crate::tt::TransTable::new(mb.clamp(1, 2048)));
                    self.search.lock().unwrap().tt = tt;
                }
            }
            "Threads" => {
                if let Ok(v) = value.trim().parse::<usize>() {
                    self.threads = v.clamp(1, 16);
                }
            }
            "Skill Level" => {
                if let Ok(v) = value.trim().parse::<u8>() {
                    self.search.lock().unwrap().skill = v.min(20);
                }
            }
            "Bullet Move Time" => {
                if let Ok(v) = value.trim().parse::<i32>() {
                    self.search.lock().unwrap().bullet_move_time = v.clamp(0, 60000);
                }
            }
            "Blitz Move Time" => {
                if let Ok(v) = value.trim().parse::<i32>() {
                    self.search.lock().unwrap().blitz_move_time = v.clamp(0, 60000);
                }
            }
            "Rapid Move Time" => {
                if let Ok(v) = value.trim().parse::<i32>() {
                    self.search.lock().unwrap().rapid_move_time = v.clamp(0, 60000);
                }
            }
            "Clear Hash" => {
                self.search.lock().unwrap().clear();
            }
            _ => {}
        }
    }
}
