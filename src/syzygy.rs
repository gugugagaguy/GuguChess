use std::sync::OnceLock;

use shakmaty::fen::Fen;
use shakmaty::CastlingMode;
use shakmaty_syzygy::{AmbiguousWdl, Tablebase};

use crate::position::Position;

static TB: OnceLock<Option<Tablebase<shakmaty::Chess>>> = OnceLock::new();

pub fn init(path: &str) {
    let _ = TB.get_or_init(|| {
        let mut tb: Tablebase<shakmaty::Chess> = Tablebase::new();
        match tb.add_directory(path) {
            Ok(_) => Some(tb),
            Err(_) => None,
        }
    });
}

pub fn probe(pos: &Position) -> Option<i32> {
    if pos.occupied().count_ones() > 5 {
        return None;
    }
    let tb = TB.get()?.as_ref()?;
    let fen = Fen::from_ascii(pos.to_fen().as_bytes()).ok()?;
    let ch: shakmaty::Chess = fen.into_position(CastlingMode::Standard).ok()?;
    let wdl = tb.probe_wdl(&ch).ok()?;
    let v = match wdl {
        AmbiguousWdl::Win => 20000,
        AmbiguousWdl::MaybeWin => 100,
        AmbiguousWdl::CursedWin => 10,
        AmbiguousWdl::Draw => 0,
        AmbiguousWdl::BlessedLoss => -10,
        AmbiguousWdl::MaybeLoss => -100,
        AmbiguousWdl::Loss => -20000,
    };
    Some(v)
}
