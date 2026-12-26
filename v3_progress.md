# Kestrel V3 — SPRT / work tracker

## Accepted (in staging)
| # | Change | Result | Notes |
|---|---|---|---|
| 1 | movegen fast-path (is_legal occupancy) | +8.7 Elo (LOS 70.8%, inconclusive-positive, kept) | perft OK: 4,865,609 / 193,690,690 |
| 2 | IIR (internal iterative reduction) | 0.525 over 240g (+17 Elo, inconclusive-positive) | `kestrel_v3_iir.exe` |
| 3 | LMP (4 + depth²) | 0.537 over 240g (+26 Elo) | `kestrel_v3_iir_lmp.exe` |
| 4 | Lazy SMP (Threads=4) | 0.668 @ 161g, **SPRT ACCEPTED** (+121 Elo) | `kestrel_v3_smp_only.exe` |

## Rejected
| # | Change | Result | Action |
|---|---|---|---|
| 5 | ProbCut (beta+180, d>=5, SEE>=100) | 0.487 over 240g (−9 Elo) | REJECTED, USE_PROBCUT=false |

## Running
| # | Change | Status | Binary |
|---|---|---|---|
| 12 | ph + razor + TT2 (no ProbCut) | SPRT running `sprt_next_vs_smp.pgn` vs smp_only | `kestrel_v3_next.exe` |

## Queued SPRTs (binaries built)
| # | Change | Binary |
|---|---|---|
| 6 | Singular extensions on | `kestrel_v3_se.exe` |
| 7 | SEE quiet pruning on | `kestrel_v3_qsee.exe` |
| 8 | History-LMR on | `kestrel_v3_hlmr.exe` |
| 9 | Razoring | `kestrel_v3_ph_razor.exe` (vs `kestrel_v3_pawnhash.exe`) |
| 10 | TT 2-slot bucket | built `kestrel_v3_ph_razor_tt.exe` (on top of ph+razor) |
| 11 | Threads 8 vs 4 | queued (SPRT) |

## Non-SPRT (bench only)
| # | Change | Status |
|---|---|---|
| 9 | Pawn hash | DONE — built `kestrel_v3_pawnhash.exe` (thread-local 16k cache, pawn zobrist; dropped blocked-passed halving) |
| 10 | SMP scaling check | done: 1T 3062ms, 4T 1271ms, 8T 701ms (depth 16) — 2.4x / 4.4x |
| - | qsearch SEE filtering | already present (line 757) |
| - | razor check | razor was absent → added (USE_RAZOR) |

## Measurement notes
- 10+0.1, cutechess, concurrency 2, Threads=4 both sides (for SMP SPRTs)
- Opening book: `E:\filess\openings.epd` (30 lines)
- V3(T4) vs V1 no-book 20g: **9-11-0 = 0.725 (+169 Elo)** (2026-12-26)
- V3(T4) vs SF2700 no-book 20g: 8-7-5 = 0.525 (+17 ±139)
- V3(T4) vs SF2700 with book 20g: 4-9-7 = 0.375  (book hurts; avoid it for SF matches)
- V3(T4) vs SF2800 with book 20g: 6-11-3 = 0.375
