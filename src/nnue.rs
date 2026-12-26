use crate::position::Position;
use crate::types::*;
use std::sync::OnceLock;

pub const MAX_H: usize = 256;
pub const FEATURES: usize = 768;

pub struct NnueWeights {
    pub h: usize,
    pub w1: Vec<f32>,
    pub b1: Vec<f32>,
    pub w2: Vec<f32>,
    pub b2: f32,
}

static WEIGHTS: OnceLock<Option<NnueWeights>> = OnceLock::new();

pub fn weights() -> Option<&'static NnueWeights> {
    WEIGHTS.get_or_init(load).as_ref()
}

fn load() -> Option<NnueWeights> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/nnue/weights.bin");
    let data = match std::fs::read(path) {
        Ok(d) => d,
        Err(_) => return None,
    };
    if data.len() < 8 {
        return None;
    }
    let h = i32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let h2 = i32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    if h != 768 || h2 == 0 || h2 > MAX_H {
        return None;
    }
    let h = h2;
    let need = 8 + (FEATURES * h + h + h + 1) * 4;
    if data.len() < need {
        return None;
    }
    let mut off = 8usize;
    let mut read = |n: usize| -> Vec<f32> {
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(f32::from_le_bytes([
                data[off],
                data[off + 1],
                data[off + 2],
                data[off + 3],
            ]));
            off += 4;
        }
        v
    };
    let w1 = read(FEATURES * h);
    let b1 = read(h);
    let w2 = read(h);
    let b2 = read(1)[0];
    // degenerate zero net => treat as unavailable
    let energy: f32 = w2.iter().map(|x| x.abs()).sum();
    if energy < 1e-6 {
        return None;
    }
    Some(NnueWeights { h, w1, b1, w2, b2 })
}

/// Feature index for a piece, relative to the given perspective.
#[inline(always)]
pub fn feature_id(persp_white: bool, color: Color, pt: PieceType, sq: Square) -> usize {
    let own = (color == Color::White) == persp_white;
    let class = if own { pt.index() } else { 6 + pt.index() };
    let s = if persp_white { sq } else { sq ^ 56 };
    class * 64 + s as usize
}

#[inline(always)]
pub fn row(id: usize) -> Option<&'static [f32]> {
    let w = weights()?;
    Some(&w.w1[id * w.h..(id + 1) * w.h])
}

/// Evaluate from the side-to-move perspective using the incremental accumulator.
pub fn evaluate(pos: &Position) -> Option<i32> {
    let w = weights()?;
    let acc = &pos.acc[pos.stm.index()];
    let mut out = w.b2;
    for j in 0..w.h {
        let x = acc[j].clamp(0.0, 1.0);
        out += x * x * w.w2[j];
    }
    Some(out.round() as i32)
}
