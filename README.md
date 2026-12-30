# GuguChess

A UCI chess engine written in Rust. Previously known as **Kestrel**. Pure hand-crafted evaluation (HCE) with a
modern alpha-beta search and Lazy SMP multi-threading.

## Credits

- **Author**: kestrelguy(VibeCoded)
- **Co-developed with**: **Particle AI**

## Download & run

Grab a ready-to-run binary from [`releases/`](releases/) (Windows x64) — e.g.
`releases/guguchess_1.5.4.exe`. See [`VERSIONS.md`](VERSIONS.md) for the
version history and what changed in each.

It is a normal UCI engine. Quick check:

```
guguchess_1.5.4.exe
uci
isready
position startpos
go movetime 1000
```

Play it against another engine with cutechess-cli:

```
cutechess-cli.exe ^
  -engine cmd=guguchess_1.5.4.exe name=GuguChess proto=uci ^
  -engine cmd=stockfish.exe name=SF proto=uci ^
  -each tc=10+0.1 -rounds 10 -repeat ^
  -openings file=openings.epd format=epd order=random
```

## Build

```
cargo build --release
```

The binary is `target/release/guguchess.exe` (Windows).

## Features

**Search**
- Iterative deepening with aspiration windows, PVS
- Shared lock-free transposition table (2-slot buckets, atomics, prefetch)
- Move ordering: TT move, MVV-LVA captures, 3 killers, history, countermove, capture history
- Null-move pruning, reverse futility, futility, late move pruning (LMP)
- Internal iterative reduction (IIR), late move reductions (LMR), recapture extensions
- Razoring, check extensions, singular extensions, mate-distance pruning
- Quiescence search with SEE pruning, check evasions, delta pruning
- Correction history, Lazy SMP multi-threading (`Threads` option, 1..16)
- Incremental PSQT evaluation (material + piece-square updated on make/unmake)
- Draw detection (repetition, 50-move rule, insufficient material)
- Time management (soft/hard budgets from clock + increment)

**Evaluation (tapered MG/EG)**
- Material + piece-square tables (incremental)
- Mobility, bishop pair, rook open/semi-open files, rook on 7th
- Knight outposts, knight-on-rim, pawn islands, bad bishop, pawn-protected pieces
- Pawn structure: isolated, doubled, connected, passed (with pawn hash cache),
  rook behind passed pawn, king proximity to passed pawns, rule of the square
- King safety: pawn shield, open files, attack units, escape-square factor,
  pawn storm, KS4 shield attackers, quadratic attacker scaling, weak ring
  squares, no-queen attenuation (KS5)
- Threat evaluation v2: piece attacks on minors/rooks/queens counted per target,
  defended vs undefended (hanging) bonus, plus pawn threats
- Space, tempo (phase-scaled), trapped pieces, virtual king mobility
- Material imbalance, correction history, 50-move/endgame scaling
- Opposite-bishop scaling, insufficient-material detection

**UCI options**
- `Hash`, `Threads`, `Skill Level`, `Bullet/Blitz/Rapid Move Time`, `Clear Hash`

## Testing

- `perft <depth> [fen]` — move generator correctness
- `bench <depth>` — fixed-depth benchmark
- `epd <file>` — EPD test suite

## SPRT

Matches are run with cutechess-cli / fastchess at `10+0.1` with an opening EPD
(`openings.epd`) and SPRT bounds `elo0=0 elo1=10`.
