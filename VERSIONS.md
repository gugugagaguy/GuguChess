# Kestrel — version history

Numbering: minor bump for big gains, patch for small accepted steps.

| Version | File | What changed | SPRT note |
|---|---|---|---|
| 1.0 | kestrel_1.0.exe | movegen fast-path (occupancy is_legal) | +8.7 |
| 1.0.1 | kestrel_1.0.1.exe | IIR (internal iterative reduction) | +17 |
| 1.0.2 | kestrel_1.0.2.exe | LMP (late move pruning) | +26 |
| **1.1** | kestrel_1.1.exe | **Lazy SMP (4 threads)** | **+121** |
| 1.1.1 | kestrel_1.1.1.exe | pawn hash fix (blocked-passed restored) | +7 |
| 1.1.2 | kestrel_1.1.2.exe | king safety rework (KS2: piece weights, safe attackers, escape factor) | +12 |
| **1.2** | kestrel_1.2.exe | Bundle A: SEE quiet pruning, history-LMR, capture history, KS3 | **+28** |
| 1.2.1 | kestrel_1.2.1.exe | singular extensions | 49.0 (ship on theory) |
| 1.2.2 | kestrel_1.2.2.exe | threat eval (pawn attacks on minors/majors) | +21 |
| 1.2.3 | kestrel_1.2.3.exe | KS4 bundle: contempt 15, history gravity, aspiration 12, KS4 | +18 |
| 1.2.4 | kestrel_1.2.4.exe | 3rd killer slot + LMR divisor 1.95 | +29 |
| 1.2.5 | kestrel_1.2.5.exe | LMR 1.85 + LMP 3+d²/2 | +5 |
| 1.2.6 | kestrel_1.2.6.exe | futility 100, razor 250, NMP R 2+d/6, SE 1.5d | ~0 |
| **1.3** | kestrel_1.3.exe | eval bundle: knight rim, pawn islands, pawn-protected, bad bishop, rook behind passed, 50-move scaling | **+29** |
| **1.4** | kestrel_1.4.exe | king proximity to passed pawns, pawn storm, phase-scaled tempo | **+57** |
| 1.4.1 | kestrel_1.4.1.exe | rule of the square | ~0 |
| **1.5** | kestrel_1.5.exe | correction history + material imbalance | **+29** |
| 1.5.1 | kestrel_1.5.1.exe | space, endgame scaling, trapped pieces, virtual king mobility | ~0 |
| 1.5.2 | kestrel_1.5.2.exe | incremental PSQT evaluation (eval speed +18.6%) | 0.507 |
| 1.5.3 | kestrel_1.5.3.exe | threat eval v2 (per-target attacked pieces, defended/hanging bonus) + KS5 (quadratic attacker scaling, weak ring squares, no-queen damping) | 0.490 @ 155g, SPRT running |

Failed / not shipped (kept out): ProbCut (both versions), continuation history,
candidate-passed/phalanx/backward pawn bundle (evalC), king-tropism bundle (bundle4),
connected-passed/pawn-majority (bundle5), Syzygy 5-man integration (needs search-level rework),
Texel linear PST fit, recapture extension (node explosion, 0.41 — removed).

