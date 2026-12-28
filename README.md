# Kestrel

A UCI chess engine written in Rust. Pure hand-crafted evaluation (HCE) with a
modern alpha-beta search and Lazy SMP multi-threading.

Author: **Janardan Bora** (VibeCoded)

## Build

```
cargo build --release
```

The binary is `target/release/kestrel.exe` (Windows).

## Features

**Search**
- Iterative deepening with aspiration windows, PVS
- Shared lock-free transposition table (2-slot buckets, atomics)
- Move ordering: TT move, MVV-LVA captures, killers, history, countermove
- Null-move pruning, reverse futility, futility, late move pruning (LMP)
- Internal iterative reduction (IIR), late move reductions (LMR)
- Razoring, check extensions, mate-distance pruning
- Quiescence search with SEE pruning, check evasions
- Lazy SMP multi-threading (`Threads` option, 1..16)
- Draw detection (repetition, 50-move rule, insufficient material)
- Time management (soft/hard budgets from clock + increment)

**Evaluation (tapered MG/EG)**
- Material + piece-square tables
- Mobility, bishop pair, rook open/semi-open files, rook on 7th
- Knight outposts
- Pawn structure: isolated, doubled, connected, passed (with pawn hash cache)
- King safety: pawn shield, open files, attack units
- Tempo, opposite-bishop scaling, insufficient-material detection

**UCI options**
- `Hash`, `Threads`, `Skill Level`, `Bullet/Blitz/Rapid Move Time`, `Clear Hash`

## Testing

- `perft <depth> [fen]` — move generator correctness
- `bench <depth>` — fixed-depth benchmark
- `epd <file>` — EPD test suite

## SPRT

Matches are run with cutechess-cli at `10+0.1` with an opening EPD
(`openings.epd`) and SPRT bounds `elo0=0 elo1=10`.
