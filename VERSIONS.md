# GuguChess (Kestrel) — version history

Numbering: minor bump for big gains, patch for small accepted steps.

Rename note: the engine was previously called **Kestrel**; it is now **GuguChess**.

| Version | File | What changed | SPRT note |
|---|---|---|---|
| 1.0 | guguchess_1.0.exe | movegen fast-path (occupancy is_legal) | +8.7 |
| 1.0.1 | guguchess_1.0.1.exe | IIR (internal iterative reduction) | +17 |
| 1.0.2 | guguchess_1.0.2.exe | LMP (late move pruning) | +26 |
| **1.1** | guguchess_1.1.exe | **Lazy SMP (4 threads)** | **+121** |
| 1.1.1 | guguchess_1.1.1.exe | pawn hash fix (blocked-passed restored) | +7 |
| 1.1.2 | guguchess_1.1.2.exe | king safety rework (KS2: piece weights, safe attackers, escape factor) | +12 |
| **1.2** | guguchess_1.2.exe | Bundle A: SEE quiet pruning, history-LMR, capture history, KS3 | **+28** |
| 1.2.1 | guguchess_1.2.1.exe | singular extensions | 49.0 (ship on theory) |
| 1.2.2 | guguchess_1.2.2.exe | threat eval (pawn attacks on minors/majors) | +21 |
| 1.2.3 | guguchess_1.2.3.exe | KS4 bundle: contempt 15, history gravity, aspiration 12, KS4 | +18 |
| 1.2.4 | guguchess_1.2.4.exe | 3rd killer slot + LMR divisor 1.95 | +29 |
| 1.2.5 | guguchess_1.2.5.exe | LMR 1.85 + LMP 3+d²/2 | +5 |
| 1.2.6 | guguchess_1.2.6.exe | futility 100, razor 250, NMP R 2+d/6, SE 1.5d | ~0 |
| **1.3** | guguchess_1.3.exe | eval bundle: knight rim, pawn islands, pawn-protected, bad bishop, rook behind passed, 50-move scaling | **+29** |
| **1.4** | guguchess_1.4.exe | king proximity to passed pawns, pawn storm, phase-scaled tempo | **+57** |
| 1.4.1 | guguchess_1.4.1.exe | rule of the square | ~0 |
| **1.5** | guguchess_1.5.exe | correction history + material imbalance | **+29** |
| 1.5.1 | guguchess_1.5.1.exe | space, endgame scaling, trapped pieces, virtual king mobility | ~0 |
| 1.5.2 | guguchess_1.5.2.exe | incremental PSQT evaluation (eval speed +18.6%) | 0.507 |
| 1.5.3 | guguchess_1.5.3.exe | threat eval v2 (per-target attacked pieces, defended/hanging bonus) + KS5 (quadratic attacker scaling, weak ring squares, no-queen damping) | 0.500 @ 200g (tie) |
| **1.5.4** | guguchess_1.5.4.exe | **new baseline**: 1.5.3 + steeper passed-pawn MG/EG values, renamed to GuguChess | 0.520 @ 200g vs 1.5.2 |
| **1.5.5** | guguchess_1.5.5.exe | **GuguChess 2 eval**: new attack-map based HCE (mobility, value-aware threats, quadratic king safety, pawn structure, outposts, passers) | **0.578 @ 200g vs 1.5.4 (~+55 Elo)** |

Failed / not shipped (kept out): ProbCut (both versions), continuation history,
candidate-passed/phalanx/backward pawn bundle (evalC), king-tropism bundle (bundle4),
connected-passed/pawn-majority (bundle5), Syzygy 5-man integration (needs search-level rework),
Texel linear PST fit, recapture extension (node explosion, 0.41 — removed).

