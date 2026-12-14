# Dice after the print-ready run, 2026-12 (in progress)

Run `agent/2026-12-14-print-ready-dice` (goal 2026-12-14). Probe:
`notes/probes-2026-12/dice_probe.py one`, the same 28 runs as
`notes/dice-2026-12-multi-digit.md`, now with refinement of each result (opt-in,
decision 4) and wall times. Angles are **radians** everywhere in this note (the
earlier notes' angles were degrees: `Mesh.quality()` reported degrees until
`f7b9dae`; the metric was checked against a 3-4-5 triangle). Tables come from
`notes/probes-2026-12/probe_table.py`. Floor π/180 ≈ 0.017453, target
π/9 ≈ 0.349066.

## First refined table (before any fix)

`Mesh.refine` as it was at `f7b9dae` (the R0–R6 refiner, renamed to radians,
otherwise unchanged), `planar_only=False`, `max_radius_edge = 1/(2 sin θ)`.

### Bound θ = π/180 (the floor)

| Die | Blank | Size | Status | Closed / manifold / solids (refined) | Vol err % (mesh / refined) | Min angle (default) | (Delaunay) | (refined) | Refined ≥ | Tris (before → after) | Inserted / boundary splits / remaining bad | t bool / mesh / refine (s) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| d4 | regular | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000274 | 0.012723 | 0.012723 | **below floor** | 644 → 644 | 0 / 0 / 4 | 0.85 / 0.0 / 0.0 |
| d4 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000032 | 0.007749 | 0.007749 | **below floor** | 580 → 580 | 0 / 0 / 26 | 0.64 / 0.0 / 0.0 |
| d4 | oblique | auto | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000099 | 0.010276 | 0.010276 | **below floor** | 612 → 612 | 0 / 0 / 6 | 0.69 / 0.0 / 0.0 |
| d4 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000208 | 0.005570 | 0.005570 | **below floor** | 568 → 568 | 0 / 0 / 29 | 0.63 / 0.0 / 0.0 |
| d6 | regular | auto | OK | yes / yes / 1 | 0.003 / 0.003 | 0.000002 | 0.028148 | 0.028148 | floor | 1244 → 1244 | 0 / 0 / 0 | 0.58 / 0.0 / 0.0 |
| d6 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000274 | 0.012706 | 0.012706 | **below floor** | 1132 → 1132 | 0 / 0 / 4 | 0.6 / 0.0 / 0.0 |
| d6 | oblique | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000080 | 0.022227 | 0.022227 | floor | 1164 → 1164 | 0 / 0 / 0 | 0.88 / 0.0 / 0.0 |
| d6 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000207 | 0.011669 | 0.011669 | **below floor** | 1100 → 1100 | 0 / 0 / 12 | 0.81 / 0.0 / 0.0 |
| d8 | regular | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000032 | 0.011393 | 0.011393 | **below floor** | 1664 → 1664 | 0 / 0 / 12 | 0.96 / 0.0 / 0.0 |
| d8 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000023 | 0.005824 | 0.005824 | **below floor** | 1632 → 1632 | 0 / 0 / 72 | 0.94 / 0.0 / 0.01 |
| d8 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000274 | 0.005330 | 0.005330 | **below floor** | 1648 → 1648 | 0 / 0 / 19 | 1.17 / 0.0 / 0.0 |
| d8 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000222 | 0.003079 | 0.003079 | **below floor** | 1632 → 1632 | 0 / 0 / 96 | 1.09 / 0.0 / 0.01 |
| d10 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000062 | 0.011294 | 0.011294 | **below floor** | 2336 → 2336 | 0 / 0 / 7 | 1.37 / 0.01 / 0.0 |
| d10 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000064 | 0.005307 | 0.005307 | **below floor** | 2268 → 2268 | 0 / 0 / 53 | 1.3 / 0.0 / 0.01 |
| d10 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000071 | 0.006653 | 0.006653 | **below floor** | 2304 → 2304 | 0 / 0 / 11 | 1.35 / 0.0 / 0.0 |
| d10 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000274 | 0.003772 | 0.003772 | **below floor** | 2268 → 2268 | 0 / 0 / 87 | 1.31 / 0.01 / 0.01 |
| d12 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000043 | 0.020833 | 0.020833 | floor | 2696 → 2696 | 0 / 0 / 0 | 1.96 / 0.01 / 0.0 |
| d12 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000137 | 0.007957 | 0.007957 | **below floor** | 2620 → 2620 | 0 / 0 / 17 | 1.79 / 0.01 / 0.01 |
| d12 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000036 | 0.021362 | 0.021362 | floor | 2648 → 2648 | 0 / 0 / 0 | 1.97 / 0.01 / 0.0 |
| d12 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000101 | 0.007184 | 0.007184 | **below floor** | 2620 → 2620 | 0 / 0 / 36 | 1.87 / 0.01 / 0.01 |
| d20 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000013 | 0.004911 | 0.004911 | **below floor** | 5100 → 5100 | 0 / 0 / 53 | 3.23 / 0.01 / 0.02 |
| d20 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000019 | 0.002770 | 0.002770 | **below floor** | 5064 → 5064 | 0 / 0 / 229 | 3.01 / 0.01 / 0.08 |
| d20 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000137 | 0.002585 | 0.002585 | **below floor** | 5092 → 5092 | 0 / 0 / 63 | 3.78 / 0.01 / 0.03 |
| d20 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000001 | 0.001824 | 0.001824 | **below floor** | 5056 → 5056 | 0 / 0 / 250 | 3.69 / 0.01 / 0.08 |
| d100 | regular | auto | OK | yes / yes / 1 | 0.006 / 0.006 | 0.000043 | 0.007481 | 0.007481 | **below floor** | 5116 → 5116 | 0 / 0 / 52 | 2.82 / 0.01 / 0.02 |
| d100 | regular | small | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000073 | 0.003703 | 0.003703 | **below floor** | 5104 → 5104 | 0 / 0 / 182 | 2.84 / 0.01 / 0.07 |
| d100 | oblique | auto | OK | yes / yes / 1 | 0.005 / 0.005 | 0.000033 | 0.004438 | 0.004438 | **below floor** | 5116 → 5116 | 0 / 0 / 49 | 2.99 / 0.02 / 0.02 |
| d100 | oblique | small | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000008 | 0.002507 | 0.002507 | **below floor** | 5104 → 5104 | 0 / 0 / 210 | 3.06 / 0.02 / 0.07 |

### Bound θ = π/9 (the target)

| Die | Blank | Size | Status | Closed / manifold / solids (refined) | Vol err % (mesh / refined) | Min angle (default) | (Delaunay) | (refined) | Refined ≥ | Tris (before → after) | Inserted / boundary splits / remaining bad | t bool / mesh / refine (s) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| d4 | regular | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000274 | 0.012723 | 0.012723 | **below floor** | 644 → 684 | 20 / 0 / 340 | 0.86 / 0.0 / 0.02 |
| d4 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000032 | 0.007749 | 0.007749 | **below floor** | 580 → 612 | 16 / 0 / 184 | 0.64 / 0.0 / 0.01 |
| d4 | oblique | auto | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000099 | 0.010276 | 0.010276 | **below floor** | 612 → 650 | 19 / 0 / 332 | 0.7 / 0.0 / 0.02 |
| d4 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000208 | 0.005570 | 0.005570 | **below floor** | 568 → 600 | 16 / 0 / 190 | 0.63 / 0.0 / 0.01 |
| d6 | regular | auto | OK | yes / yes / 1 | 0.003 / 0.003 | 0.000002 | 0.028148 | 0.028148 | floor | 1244 → 1346 | 51 / 0 / 411 | 0.57 / 0.0 / 0.04 |
| d6 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000274 | 0.012706 | 0.012706 | **below floor** | 1132 → 1228 | 48 / 0 / 281 | 0.59 / 0.0 / 0.03 |
| d6 | oblique | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000080 | 0.022227 | 0.022227 | floor | 1164 → 1260 | 48 / 0 / 412 | 0.88 / 0.0 / 0.04 |
| d6 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000207 | 0.011669 | 0.011669 | **below floor** | 1100 → 1188 | 44 / 0 / 277 | 0.81 / 0.0 / 0.02 |
| d8 | regular | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000032 | 0.011393 | 0.011393 | **below floor** | 1664 → 1868 | 102 / 0 / 430 | 0.96 / 0.0 / 0.06 |
| d8 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000023 | 0.005824 | 0.005824 | **below floor** | 1632 → 1896 | 132 / 0 / 609 | 0.95 / 0.0 / 0.08 |
| d8 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000274 | 0.005330 | 0.005330 | **below floor** | 1648 → 1846 | 99 / 0 / 429 | 1.14 / 0.0 / 0.06 |
| d8 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000222 | 0.003079 | 0.003079 | **below floor** | 1632 → 1892 | 130 / 0 / 659 | 1.09 / 0.0 / 0.09 |
| d10 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000062 | 0.011294 | 0.011294 | **below floor** | 2336 → 2672 | 168 / 0 / 472 | 1.37 / 0.01 / 0.11 |
| d10 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000064 | 0.005307 | 0.005307 | **below floor** | 2268 → 2680 | 206 / 0 / 956 | 1.3 / 0.01 / 0.18 |
| d10 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000071 | 0.006653 | 0.006653 | **below floor** | 2304 → 2632 | 164 / 0 / 476 | 1.33 / 0.0 / 0.11 |
| d10 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000274 | 0.003772 | 0.003772 | **below floor** | 2268 → 2678 | 205 / 0 / 984 | 1.29 / 0.01 / 0.19 |
| d12 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000043 | 0.020833 | 0.001116 | **below floor** | 2696 → 3290 | 297 / 0 / 693 | 1.95 / 0.01 / 0.2 |
| d12 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000137 | 0.007957 | 0.005886 | **below floor** | 2620 → 3242 | 311 / 0 / 1031 | 1.8 / 0.01 / 0.25 |
| d12 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000036 | 0.021362 | 0.009687 | **below floor** | 2648 → 3052 | 202 / 0 / 637 | 1.97 / 0.01 / 0.16 |
| d12 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000101 | 0.007184 | 0.005658 | **below floor** | 2620 → 3230 | 305 / 0 / 1071 | 1.85 / 0.01 / 0.26 |
| d20 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000013 | 0.004911 | 0.004911 | **below floor** | 5100 → 5964 | 432 / 0 / 1792 | 3.22 / 0.01 / 0.74 |
| d20 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000019 | 0.002770 | 0.002770 | **below floor** | 5064 → 5740 | 338 / 0 / 2882 | 3.02 / 0.01 / 1.02 |
| d20 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000137 | 0.002585 | 0.000000 | **below floor** | 5092 → 5958 | 433 / 0 / 1676 | 3.74 / 0.02 / 0.71 |
| d20 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000001 | 0.001824 | 0.001824 | **below floor** | 5056 → 5738 | 341 / 0 / 2881 | 3.67 / 0.01 / 1.04 |
| d100 | regular | auto | OK | yes / yes / 1 | 0.006 / 0.006 | 0.000043 | 0.007481 | 0.000000 | **below floor** | 5116 → 6608 | 746 / 0 / 1457 | 2.79 / 0.01 / 0.8 |
| d100 | regular | small | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000073 | 0.003703 | 0.003703 | **below floor** | 5104 → 6520 | 708 / 0 / 2829 | 2.79 / 0.01 / 1.24 |
| d100 | oblique | auto | OK | yes / yes / 1 | 0.005 / 0.005 | 0.000033 | 0.004438 | 0.000825 | **below floor** | 5116 → 6808 | 846 / 0 / 1637 | 2.98 / 0.01 / 0.93 |
| d100 | oblique | small | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000008 | 0.002507 | 0.002507 | **below floor** | 5104 → 6500 | 698 / 0 / 2613 | 2.94 / 0.01 / 1.16 |

**What it shows.** With the floor as the bound, refinement inserts nothing on
any die: every bad triangle's circumcenter encroaches a b-rep boundary edge,
and the refiner never splits those (they are locked, `spec/meshing-export.md`
§4.3, `notes/mesh-refinement-plan.md` §4.2 step 5), so it rejects them. 4 of 28
runs are above the floor, and only because their Delaunay mesh already was
(d6 and d12 at the auto size). With π/9 it inserts some interior points
(16–846) and still rejects most bad triangles; on d20 oblique auto and d100
regular auto the refined minimum is **0.0**: the R3/R4 curved insertion made a
degenerate triangle. Refinement takes 0.01–1.2 s; the boolean dominates
(0.6–3.7 s); meshing is ≤ 0.02 s.
