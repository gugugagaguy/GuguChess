use crate::movegen::generate_legal;
use crate::position::Position;

pub fn perft(pos: &Position, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let legal = generate_legal(pos);
    if depth == 1 {
        return legal.len as u64;
    }
    let mut nodes = 0;
    for &m in legal.as_slice() {
        let mut p = *pos;
        p.make_move(m);
        nodes += perft(&p, depth - 1);
    }
    nodes
}

pub fn perft_divide(pos: &Position, depth: u32) {
    let legal = generate_legal(pos);
    let mut total = 0;
    for &m in legal.as_slice() {
        let mut p = *pos;
        p.make_move(m);
        let n = perft(&p, depth - 1);
        total += n;
        println!("{}: {}", m.to_uci(false), n);
    }
    println!("\nTotal: {}", total);
}
