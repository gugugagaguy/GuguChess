use guguchess::perft;
use guguchess::position::Position;
use guguchess::search::{Limits, Search};
use guguchess::uci::Uci;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("epd") {
        let path = args.get(2).expect("usage: guguchess epd <file.epd> [t<ms>|d<depth>]");
        let spec = args.get(3).cloned().unwrap_or_else(|| "t500".to_string());
        let mut limits = Limits::default();
        if let Some(rest) = spec.strip_prefix('t') {
            limits.movetime = Some(rest.parse().unwrap_or(500));
        } else if let Some(rest) = spec.strip_prefix('d') {
            limits.depth = Some(rest.parse().unwrap_or(8));
        } else {
            limits.movetime = Some(500);
        }
        let content = std::fs::read_to_string(path).expect("cannot read epd");
        let mut search = Search::new(64, Arc::new(AtomicBool::new(false)));
        search.quiet = true;
        let mut solved = 0;
        let mut total = 0;
        let mut failures = Vec::new();
        let start = std::time::Instant::now();
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 5 {
                continue;
            }
            let fen = parts[..4].join(" ");
            let mut bms: Vec<String> = Vec::new();
            if let Some(pos) = parts.iter().position(|&t| t == "bm") {
                for tok in &parts[pos + 1..] {
                    let clean = tok.trim_end_matches(';');
                    if !clean.is_empty() {
                        bms.push(clean.to_string());
                    }
                    if tok.ends_with(';') {
                        break;
                    }
                }
            }
            if bms.is_empty() {
                continue;
            }
            let pos = match Position::from_fen(&fen) {
                Ok(p) => p,
                Err(_) => continue,
            };
            total += 1;
            let hist = vec![pos.hash];
            let (best, _score, pv) = search.think(&pos, &limits, &hist);
            let best_uci = best.to_uci(false);
            let ok = bms.iter().any(|b| b == &best_uci)
                || pv.iter().any(|m| bms.contains(&m.to_uci(false)));
            if ok {
                solved += 1;
            } else {
                failures.push(format!("{}: best {} want {:?}", parts[0], best_uci, bms));
            }
            search.clear();
        }
        let secs = start.elapsed().as_secs_f64();
        for f in &failures {
            println!("MISS {}", f);
        }
        println!(
            "EPD: {}/{} solved ({:.1}%) in {:.1}s [{}]",
            solved,
            total,
            100.0 * solved as f64 / total.max(1) as f64,
            secs,
            spec
        );
        return;
    }
    if args.get(1).map(|s| s.as_str()) == Some("bench") {
        let depth: i32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(8);
        let fens = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
            "4rrk1/pp1n3p/3q2pQ/2p1pb2/2PP4/2P3N1/P2B2PP/4RRK1 b - - 7 19",
            "rq3rk1/ppp2ppp/1bnpb3/3N2B1/3NP3/7P/PPPQ1PP1/2KR3R w - - 7 14",
            "r1bq1r1k/1pp1n1pp/1p1p4/4p2Q/4Pp2/1BNP4/PPP2PPP/3R1RK1 w - - 2 14",
        ];
        let mut search = Search::new(64, Arc::new(AtomicBool::new(false)));
        let mut total_nodes = 0u64;
        let start = std::time::Instant::now();
        for fen in fens {
            let pos = Position::from_fen(fen).unwrap();
            let limits = Limits {
                depth: Some(depth),
                ..Default::default()
            };
            let hist = vec![pos.hash];
            let (best, score, pv) = search.think(&pos, &limits, &hist);
            total_nodes += search.nodes;
            println!(
                "bestmove {} score {} pv {:?}",
                best.to_uci(false),
                score,
                pv.iter().map(|m| m.to_uci(false)).collect::<Vec<_>>()
            );
            search.tt.clear();
        }
        let secs = start.elapsed().as_secs_f64();
        println!(
            "bench total: {} nodes in {:.2}s ({:.0} knps)",
            total_nodes,
            secs,
            total_nodes as f64 / secs / 1e3
        );
        return;
    }
    if args.get(1).map(|s| s.as_str()) == Some("perft") {
        let depth: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);
        let fen = if args.len() > 3 {
            args[3..].join(" ")
        } else {
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string()
        };
        let pos = Position::from_fen(&fen).expect("bad fen");
        let start = std::time::Instant::now();
        let nodes = perft::perft(&pos, depth);
        let secs = start.elapsed().as_secs_f64();
        println!(
            "perft({}) = {} nodes in {:.3}s ({:.1} Mnps)",
            depth,
            nodes,
            secs,
            nodes as f64 / secs / 1e6
        );
        return;
    }
    Uci::new().run();
}
