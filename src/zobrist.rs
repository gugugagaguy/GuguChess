pub struct Zobrist {
    pub piece: [[u64; 64]; 12],
    pub castle: [u64; 16],
    pub ep_file: [u64; 8],
    pub side: u64,
}

const fn seed() -> u64 {
    0x9D39_2B7E_1514_D9A5
}

const fn next(x: u64) -> u64 {
    let z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn init() -> Zobrist {
    let mut s = seed();
    let mut z = Zobrist {
        piece: [[0; 64]; 12],
        castle: [0; 16],
        ep_file: [0; 8],
        side: 0,
    };
    for p in 0..12 {
        for sq in 0..64 {
            s = next(s);
            z.piece[p][sq] = s;
        }
    }
    for c in 0..16 {
        s = next(s);
        z.castle[c] = s;
    }
    for f in 0..8 {
        s = next(s);
        z.ep_file[f] = s;
    }
    s = next(s);
    z.side = s;
    z
}
