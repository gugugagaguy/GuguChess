use crate::types::*;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};

pub const BOUND_NONE: u8 = 0;
pub const BOUND_UPPER: u8 = 1;
pub const BOUND_LOWER: u8 = 2;
pub const BOUND_EXACT: u8 = 3;

/// Two atomic words: w0 = key(16) | mv(16), w1 = score(16) | depth(8) | bound(8) | gen(8)
pub struct TtEntry {
    w0: AtomicU64,
    w1: AtomicU64,
}

#[derive(Copy, Clone)]
pub struct TtProbe {
    pub mv: Move,
    pub score: i32,
    pub depth: i32,
    pub bound: u8,
}

impl TtEntry {
    fn empty() -> TtEntry {
        TtEntry {
            w0: AtomicU64::new(0),
            w1: AtomicU64::new(0),
        }
    }
}

pub struct TransTable {
    entries: Vec<TtEntry>,
    mask: usize,
    generation: AtomicU8,
}

impl TransTable {
    pub fn new(mb: usize) -> TransTable {
        let bytes = mb.max(1) * 1024 * 1024;
        // Each bucket = 2 entries (32 bytes).
        let want_buckets = bytes / 32;
        let mut count = 1usize;
        while count * 2 <= want_buckets {
            count *= 2;
        }
        let mut entries = Vec::with_capacity(count * 2);
        for _ in 0..(count * 2) {
            entries.push(TtEntry::empty());
        }
        TransTable {
            entries,
            mask: count - 1,
            generation: AtomicU8::new(1),
        }
    }

    pub fn clear(&self) {
        for e in &self.entries {
            e.w0.store(0, Ordering::Relaxed);
            e.w1.store(0, Ordering::Relaxed);
        }
        self.generation.store(1, Ordering::Relaxed);
    }

    pub fn new_search(&self) {
        let g = self.generation.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        if g == 0 {
            self.clear();
        }
    }

    #[inline(always)]
    fn read(e: &TtEntry, key: u16) -> Option<TtProbe> {
        let w0 = e.w0.load(Ordering::Relaxed);
        if (w0 >> 48) as u16 != key {
            return None;
        }
        let w1 = e.w1.load(Ordering::Relaxed);
        let bound = ((w1 >> 24) & 0xff) as u8;
        if bound == BOUND_NONE {
            return None;
        }
        Some(TtProbe {
            mv: Move(w0 as u16),
            score: ((w1 & 0xffff) as u16 as i16) as i32,
            depth: (((w1 >> 16) & 0xff) as u8 as i8) as i32,
            bound,
        })
    }

    #[inline(always)]
    #[inline(always)]
    pub fn prefetch(&self, hash: u64) {
        let base = ((hash as usize) & self.mask) * 2;
        unsafe {
            let p = self.entries.as_ptr().add(base) as *const i8;
            #[cfg(target_arch = "x86_64")]
            std::arch::x86_64::_mm_prefetch(p, std::arch::x86_64::_MM_HINT_T0);
        }
    }

    pub fn probe(&self, hash: u64) -> Option<TtProbe> {
        let base = ((hash as usize) & self.mask) * 2;
        let key = (hash >> 48) as u16;
        if let Some(p) = Self::read(&self.entries[base], key) {
            return Some(p);
        }
        Self::read(&self.entries[base + 1], key)
    }

    #[inline(always)]
    pub fn store(&self, hash: u64, mv: Move, score: i32, depth: i32, bound: u8) {
        let base = ((hash as usize) & self.mask) * 2;
        let key = (hash >> 48) as u16;
        let e0 = &self.entries[base];
        let e1 = &self.entries[base + 1];
        let w0_0 = e0.w0.load(Ordering::Relaxed);
        let w1_0 = e0.w1.load(Ordering::Relaxed);
        let w0_1 = e1.w0.load(Ordering::Relaxed);
        let w1_1 = e1.w1.load(Ordering::Relaxed);
        let key0 = (w0_0 >> 48) as u16;
        let key1 = (w0_1 >> 48) as u16;
        let depth0 = (((w1_0 >> 16) & 0xff) as u8 as i8) as i32;
        let depth1 = (((w1_1 >> 16) & 0xff) as u8 as i8) as i32;
        let gen = self.generation.load(Ordering::Relaxed);
        let gen0 = ((w1_0 >> 32) & 0xff) as u8;
        let gen1 = ((w1_1 >> 32) & 0xff) as u8;

        let (target, old_depth, old_gen) = if key0 == key {
            (e0, depth0, gen0)
        } else if key1 == key {
            (e1, depth1, gen1)
        } else if depth0 <= depth1 {
            (e0, depth0, gen0)
        } else {
            (e1, depth1, gen1)
        };

        if old_gen != gen || old_depth <= depth {
            let sc = score.clamp(-32000, 32000) as i16 as u16 as u64;
            let d = depth.clamp(-1, 127) as i8 as u8 as u64;
            let nw1 = sc | (d << 16) | ((bound as u64) << 24) | ((gen as u64) << 32);
            target.w1.store(nw1, Ordering::Relaxed);
            target
                .w0
                .store(((key as u64) << 48) | (mv.0 as u64), Ordering::Relaxed);
        }
    }

    pub fn hashfull(&self) -> u32 {
        let n = 1000.min(self.entries.len());
        let mut count = 0u32;
        let gen = self.generation.load(Ordering::Relaxed);
        for e in &self.entries[..n] {
            let w1 = e.w1.load(Ordering::Relaxed);
            let bound = ((w1 >> 24) & 0xff) as u8;
            let g = ((w1 >> 32) & 0xff) as u8;
            if bound != BOUND_NONE && g == gen {
                count += 1;
            }
        }
        count * 1000 / n as u32
    }
}
