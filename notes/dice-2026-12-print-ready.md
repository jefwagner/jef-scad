# Dice after the print-ready run, 2026-12

Run `agent/2026-12-14-print-ready-dice` (goal 2026-12-14). Probe:
`notes/probes-2026-12/dice_probe.py one`: the 28 runs of
`notes/dice-2026-12-multi-digit.md` (d4, d6, d8, d10, d12, d20, d100; regular
and oblique; auto and small size) plus 4 rows of the real d4 (`d4v`: a number
per vertex, `engrave_vertex_labels`), each meshed and then refined with
`Mesh.refine(split_brep_edges=True)` (what `dice.print_mesh` does; opt-in,
decision 4). Angles are **radians** everywhere in this note. The earlier notes'
angles were degrees: `Mesh.quality()` reported degrees until `f7b9dae`; the
metric was checked against a 3-4-5 triangle. Tables come from
`notes/probes-2026-12/probe_table.py`. Floor π/180 ≈ 0.017453, target
π/9 ≈ 0.349066; "away from sharp corners" is decision 2's measure (triangles
incident to an input corner sharper than the bound left out).

## Summary

| | Multi-digit run (`25e66cb`) | Before this run's fix (`f7b9dae`, R2–R4 refiner) | This run (`ccac224`) |
|---|---|---|---|
| Runs OK (closed, manifold, 1 solid, volume) | 28 / 28 | 28 / 28 | **32 / 32** (28 + 4 real d4) |
| Smallest angle, default mesh | 0.000–0.016° | 0.000001–0.000274 | unchanged (`mesh()` is unchanged) |
| Smallest angle, Delaunay | 0.104–1.613° | 0.001824–0.028148 | unchanged |
| Refined, bound π/180 | — | 4 / 28 above the floor | **32 / 32** above the floor |
| Refined, bound π/9 | — | 0 / 28 at target; 2 degenerate | **30 / 32** at π/9; 2 at the floor |
| Volume error after refinement | — | ≤ 0.006% | ≤ 0.005% (no worse than the mesh) |
| Triangles after / before | — | — | ×1.6–×4.8 |
| Times: boolean / mesh / refine | — | — | 0.6–3.6 s / ≤ 0.02 s / 0.00–0.10 s |

**Targets reached (decision 2):** π/9 on every die and size except the
small-text d100s, regular (0.197875) and oblique (0.033783), which reach the
floor. π/10 does not help them (0.184181 and 0.033783, below). No die needed
the sharp-corner exemption: no run has an input corner below π/9
(`sharp_corners` 0) or an exempt triangle (`exempt` 0), so the raw minimum and
decision 2's measure agree on every row.

**Times** (decision 5, no cap): the boolean dominates
(0.6–3.6 s); meshing is ≤ 0.02 s; refinement
0.00–0.10 s.

## Where the target stops

The small-text d100s ("00"–"90" at 0.4 × the auto size) keep 1 (regular) and 8
(oblique) bad triangles, rejected because the walk to their circumcenter
through each triangle's tangent chart cycles. The ones inspected are on curved
glyph (extrusion) walls; in the one traced on the regular die, the projected
circumcenter was 25% of an edge's length across the shared edge, as seen from
both triangles. Two attempts (stall rule): a walk in the face's uv
chart (made the refinement cascade on the Q die and on these dice; dropped), and
taking the shared edge when the point is within 2% of its length (kept: it took
the small d20s from the floor to π/9, not these). A walk in a developed
(arc-length) chart of the extrusion is the likely next step; not attempted.

## Final table, bound π/9

| Die | Blank | Size | Status | Closed / manifold / solids (refined) | Vol err % (mesh / refined) | Min angle (default) | (Delaunay) | (refined) | (refined, away from sharp corners) | Reached | Tris (before → after) | Inserted / boundary splits / remaining bad / exempt | t bool / mesh / refine (s) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| d4 | regular | auto | OK | yes / yes / 1 | 0.001 / 0.0 | 0.000274 | 0.012723 | 0.349589 | 0.349589 | target | 644 → 2686 | 445 / 576 / 0 / 0 | 0.85 / 0.0 / 0.01 |
| d4 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000032 | 0.007749 | 0.350340 | 0.350340 | target | 580 → 1332 | 210 / 166 / 0 / 0 | 0.65 / 0.0 / 0.0 |
| d4 | oblique | auto | OK | yes / yes / 1 | 0.0 / -0.0 | 0.000099 | 0.010276 | 0.349274 | 0.349274 | target | 612 → 2964 | 508 / 668 / 0 / 0 | 0.7 / 0.0 / 0.01 |
| d4 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000208 | 0.005570 | 0.349593 | 0.349593 | target | 568 → 1456 | 241 / 203 / 0 / 0 | 0.62 / 0.0 / 0.0 |
| d6 | regular | auto | OK | yes / yes / 1 | 0.003 / 0.002 | 0.000002 | 0.028148 | 0.349398 | 0.349398 | target | 1244 → 3278 | 437 / 580 / 0 / 0 | 0.6 / 0.0 / 0.02 |
| d6 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000274 | 0.012706 | 0.349651 | 0.349651 | target | 1132 → 2124 | 326 / 170 / 0 / 0 | 0.58 / 0.0 / 0.01 |
| d6 | oblique | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000080 | 0.022227 | 0.349160 | 0.349160 | target | 1164 → 3120 | 432 / 546 / 0 / 0 | 0.89 / 0.0 / 0.01 |
| d6 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000207 | 0.011669 | 0.349596 | 0.349596 | target | 1100 → 2066 | 330 / 153 / 0 / 0 | 0.82 / 0.0 / 0.01 |
| d8 | regular | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000032 | 0.011393 | 0.349490 | 0.349490 | target | 1664 → 3254 | 415 / 380 / 0 / 0 | 0.94 / 0.0 / 0.01 |
| d8 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000023 | 0.005824 | 0.349481 | 0.349481 | target | 1632 → 3072 | 519 / 201 / 0 / 0 | 0.94 / 0.0 / 0.01 |
| d8 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000274 | 0.005330 | 0.349138 | 0.349138 | target | 1648 → 3570 | 488 / 473 / 0 / 0 | 1.12 / 0.0 / 0.02 |
| d8 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000222 | 0.003079 | 0.349215 | 0.349215 | target | 1632 → 3122 | 540 / 205 / 0 / 0 | 1.07 / 0.0 / 0.01 |
| d10 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000062 | 0.011294 | 0.349085 | 0.349085 | target | 2336 → 4070 | 528 / 339 / 0 / 0 | 1.34 / 0.01 / 0.02 |
| d10 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000064 | 0.005307 | 0.349520 | 0.349520 | target | 2268 → 4264 | 754 / 244 / 0 / 0 | 1.27 / 0.0 / 0.02 |
| d10 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.002 | 0.000071 | 0.006653 | 0.350930 | 0.350930 | target | 2304 → 4058 | 560 / 317 / 0 / 0 | 1.3 / 0.01 / 0.02 |
| d10 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000274 | 0.003772 | 0.349316 | 0.349316 | target | 2268 → 4292 | 770 / 242 / 0 / 0 | 1.28 / 0.01 / 0.02 |
| d12 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000043 | 0.020833 | 0.349431 | 0.349431 | target | 2696 → 4758 | 600 / 431 / 0 / 0 | 1.94 / 0.01 / 0.02 |
| d12 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000137 | 0.007957 | 0.349161 | 0.349161 | target | 2620 → 5030 | 888 / 317 / 0 / 0 | 1.75 / 0.01 / 0.02 |
| d12 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.002 | 0.000036 | 0.021362 | 0.349915 | 0.349915 | target | 2648 → 4896 | 651 / 473 / 0 / 0 | 1.91 / 0.01 / 0.02 |
| d12 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000101 | 0.007184 | 0.349169 | 0.349169 | target | 2620 → 5070 | 895 / 330 / 0 / 0 | 1.83 / 0.01 / 0.02 |
| d20 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.001 | 0.000013 | 0.004911 | 0.349093 | 0.349093 | target | 5100 → 8704 | 1151 / 651 / 0 / 0 | 3.17 / 0.01 / 0.05 |
| d20 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000019 | 0.002770 | 0.349148 | 0.349148 | target | 5064 → 10910 | 1928 / 995 / 0 / 0 | 2.96 / 0.01 / 0.1 |
| d20 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000137 | 0.002585 | 0.349191 | 0.349191 | target | 5092 → 9084 | 1278 / 718 / 0 / 0 | 3.65 / 0.01 / 0.05 |
| d20 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000001 | 0.001824 | 0.349224 | 0.349224 | target | 5056 → 10900 | 1956 / 966 / 0 / 0 | 3.59 / 0.01 / 0.08 |
| d100 | regular | auto | OK | yes / yes / 1 | 0.006 / 0.005 | 0.000043 | 0.007481 | 0.349155 | 0.349155 | target | 5116 → 8354 | 1367 / 252 / 0 / 0 | 2.74 / 0.01 / 0.03 |
| d100 | regular | small | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000073 | 0.003703 | 0.197875 | 0.197875 | floor | 5104 → 10186 | 2053 / 488 / 1 / 0 | 2.75 / 0.01 / 0.05 |
| d100 | oblique | auto | OK | yes / yes / 1 | 0.005 / 0.003 | 0.000033 | 0.004438 | 0.349083 | 0.349083 | target | 5116 → 8546 | 1398 / 317 / 0 / 0 | 2.88 / 0.01 / 0.03 |
| d100 | oblique | small | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000008 | 0.002507 | 0.033783 | 0.033783 | floor | 5104 → 10282 | 2123 / 466 / 8 / 0 | 2.88 / 0.01 / 0.05 |
| d4v | regular | auto | OK | yes / yes / 1 | 0.001 / 0.0 | 0.000026 | 0.005010 | 0.349175 | 0.349175 | target | 1792 → 4984 | 721 / 875 / 0 / 0 | 3.46 / 0.0 / 0.03 |
| d4v | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000137 | 0.003245 | 0.350011 | 0.350011 | target | 1696 → 3408 | 595 / 261 / 0 / 0 | 2.95 / 0.0 / 0.01 |
| d4v | oblique | auto | OK | yes / yes / 1 | 0.0 / 0.001 | 0.000084 | 0.004551 | 0.349084 | 0.349084 | target | 1716 → 5526 | 824 / 1081 / 0 / 0 | 3.23 / 0.0 / 0.04 |
| d4v | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000031 | 0.002394 | 0.349593 | 0.349593 | target | 1684 → 3454 | 620 / 265 / 0 / 0 | 2.99 / 0.0 / 0.01 |


## Final table, bound π/180 (the floor)

| Die | Blank | Size | Status | Closed / manifold / solids (refined) | Vol err % (mesh / refined) | Min angle (default) | (Delaunay) | (refined) | (refined, away from sharp corners) | Reached | Tris (before → after) | Inserted / boundary splits / remaining bad / exempt | t bool / mesh / refine (s) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| d4 | regular | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000274 | 0.012723 | 0.040101 | 0.040101 | floor | 644 → 1188 | 0 / 272 / 0 / 0 | 0.83 / 0.0 / 0.0 |
| d4 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000032 | 0.007749 | 0.020558 | 0.020558 | floor | 580 → 746 | 0 / 83 / 0 / 0 | 0.63 / 0.0 / 0.0 |
| d4 | oblique | auto | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000099 | 0.010276 | 0.024438 | 0.024438 | floor | 612 → 990 | 0 / 189 / 0 / 0 | 0.69 / 0.0 / 0.0 |
| d4 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000208 | 0.005570 | 0.017512 | 0.017512 | floor | 568 → 796 | 1 / 113 / 0 / 0 | 0.61 / 0.0 / 0.0 |
| d6 | regular | auto | OK | yes / yes / 1 | 0.003 / 0.003 | 0.000002 | 0.028148 | 0.043630 | 0.043630 | floor | 1244 → 1736 | 0 / 246 / 0 / 0 | 0.57 / 0.0 / 0.01 |
| d6 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000274 | 0.012706 | 0.017478 | 0.017478 | floor | 1132 → 1352 | 0 / 110 / 0 / 0 | 0.57 / 0.0 / 0.0 |
| d6 | oblique | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000080 | 0.022227 | 0.036367 | 0.036367 | floor | 1164 → 1526 | 0 / 181 / 0 / 0 | 0.86 / 0.0 / 0.0 |
| d6 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000207 | 0.011669 | 0.022461 | 0.022461 | floor | 1100 → 1308 | 2 / 102 / 0 / 0 | 0.79 / 0.0 / 0.0 |
| d8 | regular | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000032 | 0.011393 | 0.041992 | 0.041992 | floor | 1664 → 2076 | 0 / 206 / 0 / 0 | 0.93 / 0.0 / 0.01 |
| d8 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000023 | 0.005824 | 0.017662 | 0.017662 | floor | 1632 → 1902 | 1 / 134 / 0 / 0 | 0.93 / 0.0 / 0.0 |
| d8 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000274 | 0.005330 | 0.041719 | 0.041719 | floor | 1648 → 2140 | 0 / 246 / 0 / 0 | 1.11 / 0.0 / 0.01 |
| d8 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000222 | 0.003079 | 0.017572 | 0.017572 | floor | 1632 → 1912 | 2 / 138 / 0 / 0 | 1.08 / 0.0 / 0.0 |
| d10 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000062 | 0.011294 | 0.033480 | 0.033480 | floor | 2336 → 2740 | 0 / 202 / 0 / 0 | 1.37 / 0.01 / 0.01 |
| d10 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000064 | 0.005307 | 0.018871 | 0.018871 | floor | 2268 → 2532 | 4 / 128 / 0 / 0 | 1.27 / 0.0 / 0.01 |
| d10 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000071 | 0.006653 | 0.032044 | 0.032044 | floor | 2304 → 2658 | 0 / 177 / 0 / 0 | 1.29 / 0.0 / 0.01 |
| d10 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000274 | 0.003772 | 0.018788 | 0.018788 | floor | 2268 → 2556 | 7 / 137 / 0 / 0 | 1.27 / 0.0 / 0.01 |
| d12 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000043 | 0.020833 | 0.032092 | 0.032092 | floor | 2696 → 3276 | 0 / 290 / 0 / 0 | 1.89 / 0.01 / 0.01 |
| d12 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000137 | 0.007957 | 0.017760 | 0.017760 | floor | 2620 → 2972 | 4 / 172 / 0 / 0 | 1.73 / 0.01 / 0.01 |
| d12 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.002 | 0.000036 | 0.021362 | 0.029727 | 0.029727 | floor | 2648 → 3222 | 0 / 287 / 0 / 0 | 1.88 / 0.01 / 0.01 |
| d12 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000101 | 0.007184 | 0.017899 | 0.017899 | floor | 2620 → 3004 | 6 / 186 / 0 / 0 | 1.8 / 0.01 / 0.01 |
| d20 | regular | auto | OK | yes / yes / 1 | 0.002 / 0.002 | 0.000013 | 0.004911 | 0.023777 | 0.023777 | floor | 5100 → 6090 | 0 / 495 / 0 / 0 | 3.14 / 0.01 / 0.03 |
| d20 | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000019 | 0.002770 | 0.017575 | 0.017575 | floor | 5064 → 5682 | 10 / 299 / 0 / 0 | 2.93 / 0.01 / 0.02 |
| d20 | oblique | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000137 | 0.002585 | 0.024605 | 0.024605 | floor | 5092 → 6230 | 0 / 569 / 0 / 0 | 3.59 / 0.01 / 0.03 |
| d20 | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000001 | 0.001824 | 0.017457 | 0.017457 | floor | 5056 → 5764 | 17 / 337 / 0 / 0 | 3.54 / 0.01 / 0.02 |
| d100 | regular | auto | OK | yes / yes / 1 | 0.006 / 0.006 | 0.000043 | 0.007481 | 0.026091 | 0.026091 | floor | 5116 → 5416 | 0 / 150 / 0 / 0 | 2.69 / 0.01 / 0.01 |
| d100 | regular | small | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000073 | 0.003703 | 0.018964 | 0.018964 | floor | 5104 → 5378 | 29 / 108 / 0 / 0 | 2.71 / 0.01 / 0.01 |
| d100 | oblique | auto | OK | yes / yes / 1 | 0.005 / 0.005 | 0.000033 | 0.004438 | 0.017858 | 0.017858 | floor | 5116 → 5478 | 0 / 181 / 0 / 0 | 2.85 / 0.01 / 0.02 |
| d100 | oblique | small | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000008 | 0.002507 | 0.017628 | 0.017628 | floor | 5104 → 5398 | 33 / 114 / 0 / 0 | 2.85 / 0.01 / 0.01 |
| d4v | regular | auto | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000026 | 0.005010 | 0.043630 | 0.043630 | floor | 1792 → 2586 | 0 / 397 / 0 / 0 | 3.43 / 0.0 / 0.01 |
| d4v | regular | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000137 | 0.003245 | 0.018172 | 0.018172 | floor | 1696 → 2152 | 0 / 228 / 0 / 0 | 2.96 / 0.0 / 0.01 |
| d4v | oblique | auto | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000084 | 0.004551 | 0.036130 | 0.036130 | floor | 1716 → 2568 | 0 / 426 / 0 / 0 | 3.22 / 0.0 / 0.01 |
| d4v | oblique | small | OK | yes / yes / 1 | 0.0 / 0.0 | 0.000031 | 0.002394 | 0.017874 | 0.017874 | floor | 1684 → 2148 | 3 / 229 / 0 / 0 | 2.99 / 0.0 / 0.01 |


## The d100s at π/10

| Die | Blank | Size | Status | Closed / manifold / solids (refined) | Vol err % (mesh / refined) | Min angle (default) | (Delaunay) | (refined) | (refined, away from sharp corners) | Reached | Tris (before → after) | Inserted / boundary splits / remaining bad / exempt | t bool / mesh / refine (s) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| d100 | regular | auto | OK | yes / yes / 1 | 0.006 / 0.005 | 0.000043 | 0.007481 | 0.314512 | 0.314512 | target | 5116 → 7756 | 1080 / 240 / 0 / 0 | 2.7 / 0.01 / 0.03 |
| d100 | regular | small | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000073 | 0.003703 | 0.184181 | 0.184181 | floor | 5104 → 9376 | 1683 / 453 / 2 / 0 | 2.72 / 0.01 / 0.05 |
| d100 | oblique | auto | OK | yes / yes / 1 | 0.005 / 0.004 | 0.000033 | 0.004438 | 0.314321 | 0.314321 | target | 5116 → 7832 | 1086 / 272 / 0 / 0 | 2.86 / 0.01 / 0.03 |
| d100 | oblique | small | OK | yes / yes / 1 | 0.001 / 0.001 | 0.000008 | 0.002507 | 0.033783 | 0.033783 | floor | 5104 → 9058 | 1587 / 390 / 8 / 0 | 2.85 / 0.01 / 0.05 |


## Raw output (bound π/9)

```
OK   d4 regular one-diff auto                      0.9s {'solids': 1, 't_bool': 0.85, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 0.000274, 'tris': 644, 'min_angle_dl': 0.012723, 'dl_closed+manifold': True, 't_refine': 0.01, 'min_angle_ref': 0.349589, 'min_angle_ref_away': 0.349589, 'sharp_corners': 0, 'tris_ref': 2686, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 445, 'boundary_splits': 576, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d4 regular one-diff small                     0.7s {'solids': 1, 't_bool': 0.65, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 3.2e-05, 'tris': 580, 'min_angle_dl': 0.007749, 'dl_closed+manifold': True, 't_refine': 0.0, 'min_angle_ref': 0.35034, 'min_angle_ref_away': 0.35034, 'sharp_corners': 0, 'tris_ref': 1332, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 210, 'boundary_splits': 166, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d4 oblique one-diff auto                      0.7s {'solids': 1, 't_bool': 0.7, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 9.9e-05, 'tris': 612, 'min_angle_dl': 0.010276, 'dl_closed+manifold': True, 't_refine': 0.01, 'min_angle_ref': 0.349274, 'min_angle_ref_away': 0.349274, 'sharp_corners': 0, 'tris_ref': 2964, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': -0.0, 'ref_stats': {'inserted': 508, 'boundary_splits': 668, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d4 oblique one-diff small                     0.6s {'solids': 1, 't_bool': 0.62, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.000208, 'tris': 568, 'min_angle_dl': 0.00557, 'dl_closed+manifold': True, 't_refine': 0.0, 'min_angle_ref': 0.349593, 'min_angle_ref_away': 0.349593, 'sharp_corners': 0, 'tris_ref': 1456, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 241, 'boundary_splits': 203, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d6 regular one-diff auto                      0.6s {'solids': 1, 't_bool': 0.6, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.003, 'min_angle': 2e-06, 'tris': 1244, 'min_angle_dl': 0.028148, 'dl_closed+manifold': True, 't_refine': 0.02, 'min_angle_ref': 0.349398, 'min_angle_ref_away': 0.349398, 'sharp_corners': 0, 'tris_ref': 3278, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.002, 'ref_stats': {'inserted': 437, 'boundary_splits': 580, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d6 regular one-diff small                     0.6s {'solids': 1, 't_bool': 0.58, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.000274, 'tris': 1132, 'min_angle_dl': 0.012706, 'dl_closed+manifold': True, 't_refine': 0.01, 'min_angle_ref': 0.349651, 'min_angle_ref_away': 0.349651, 'sharp_corners': 0, 'tris_ref': 2124, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 326, 'boundary_splits': 170, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d6 oblique one-diff auto                      0.9s {'solids': 1, 't_bool': 0.89, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.002, 'min_angle': 8e-05, 'tris': 1164, 'min_angle_dl': 0.022227, 'dl_closed+manifold': True, 't_refine': 0.01, 'min_angle_ref': 0.34916, 'min_angle_ref_away': 0.34916, 'sharp_corners': 0, 'tris_ref': 3120, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.002, 'ref_stats': {'inserted': 432, 'boundary_splits': 546, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d6 oblique one-diff small                     0.8s {'solids': 1, 't_bool': 0.82, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.000207, 'tris': 1100, 'min_angle_dl': 0.011669, 'dl_closed+manifold': True, 't_refine': 0.01, 'min_angle_ref': 0.349596, 'min_angle_ref_away': 0.349596, 'sharp_corners': 0, 'tris_ref': 2066, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 330, 'boundary_splits': 153, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d8 regular one-diff auto                      1.0s {'solids': 1, 't_bool': 0.94, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 3.2e-05, 'tris': 1664, 'min_angle_dl': 0.011393, 'dl_closed+manifold': True, 't_refine': 0.01, 'min_angle_ref': 0.34949, 'min_angle_ref_away': 0.34949, 'sharp_corners': 0, 'tris_ref': 3254, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.001, 'ref_stats': {'inserted': 415, 'boundary_splits': 380, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d8 regular one-diff small                     1.0s {'solids': 1, 't_bool': 0.94, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 2.3e-05, 'tris': 1632, 'min_angle_dl': 0.005824, 'dl_closed+manifold': True, 't_refine': 0.01, 'min_angle_ref': 0.349481, 'min_angle_ref_away': 0.349481, 'sharp_corners': 0, 'tris_ref': 3072, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 519, 'boundary_splits': 201, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d8 oblique one-diff auto                      1.2s {'solids': 1, 't_bool': 1.12, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 0.000274, 'tris': 1648, 'min_angle_dl': 0.00533, 'dl_closed+manifold': True, 't_refine': 0.02, 'min_angle_ref': 0.349138, 'min_angle_ref_away': 0.349138, 'sharp_corners': 0, 'tris_ref': 3570, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.001, 'ref_stats': {'inserted': 488, 'boundary_splits': 473, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d8 oblique one-diff small                     1.1s {'solids': 1, 't_bool': 1.07, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.000222, 'tris': 1632, 'min_angle_dl': 0.003079, 'dl_closed+manifold': True, 't_refine': 0.01, 'min_angle_ref': 0.349215, 'min_angle_ref_away': 0.349215, 'sharp_corners': 0, 'tris_ref': 3122, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 540, 'boundary_splits': 205, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d10 regular one-diff auto                     1.4s {'solids': 1, 't_bool': 1.34, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.002, 'min_angle': 6.2e-05, 'tris': 2336, 'min_angle_dl': 0.011294, 'dl_closed+manifold': True, 't_refine': 0.02, 'min_angle_ref': 0.349085, 'min_angle_ref_away': 0.349085, 'sharp_corners': 0, 'tris_ref': 4070, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.002, 'ref_stats': {'inserted': 528, 'boundary_splits': 339, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d10 regular one-diff small                    1.3s {'solids': 1, 't_bool': 1.27, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 6.4e-05, 'tris': 2268, 'min_angle_dl': 0.005307, 'dl_closed+manifold': True, 't_refine': 0.02, 'min_angle_ref': 0.34952, 'min_angle_ref_away': 0.34952, 'sharp_corners': 0, 'tris_ref': 4264, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 754, 'boundary_splits': 244, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d10 oblique one-diff auto                     1.3s {'solids': 1, 't_bool': 1.3, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 7.1e-05, 'tris': 2304, 'min_angle_dl': 0.006653, 'dl_closed+manifold': True, 't_refine': 0.02, 'min_angle_ref': 0.35093, 'min_angle_ref_away': 0.35093, 'sharp_corners': 0, 'tris_ref': 4058, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.002, 'ref_stats': {'inserted': 560, 'boundary_splits': 317, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d10 oblique one-diff small                    1.3s {'solids': 1, 't_bool': 1.28, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.000274, 'tris': 2268, 'min_angle_dl': 0.003772, 'dl_closed+manifold': True, 't_refine': 0.02, 'min_angle_ref': 0.349316, 'min_angle_ref_away': 0.349316, 'sharp_corners': 0, 'tris_ref': 4292, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 770, 'boundary_splits': 242, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d12 regular one-diff auto                     2.0s {'solids': 1, 't_bool': 1.94, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.002, 'min_angle': 4.3e-05, 'tris': 2696, 'min_angle_dl': 0.020833, 'dl_closed+manifold': True, 't_refine': 0.02, 'min_angle_ref': 0.349431, 'min_angle_ref_away': 0.349431, 'sharp_corners': 0, 'tris_ref': 4758, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.002, 'ref_stats': {'inserted': 600, 'boundary_splits': 431, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d12 regular one-diff small                    1.8s {'solids': 1, 't_bool': 1.75, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.000137, 'tris': 2620, 'min_angle_dl': 0.007957, 'dl_closed+manifold': True, 't_refine': 0.02, 'min_angle_ref': 0.349161, 'min_angle_ref_away': 0.349161, 'sharp_corners': 0, 'tris_ref': 5030, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 888, 'boundary_splits': 317, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d12 oblique one-diff auto                     2.0s {'solids': 1, 't_bool': 1.91, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 3.6e-05, 'tris': 2648, 'min_angle_dl': 0.021362, 'dl_closed+manifold': True, 't_refine': 0.02, 'min_angle_ref': 0.349915, 'min_angle_ref_away': 0.349915, 'sharp_corners': 0, 'tris_ref': 4896, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.002, 'ref_stats': {'inserted': 651, 'boundary_splits': 473, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d12 oblique one-diff small                    1.9s {'solids': 1, 't_bool': 1.83, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.000101, 'tris': 2620, 'min_angle_dl': 0.007184, 'dl_closed+manifold': True, 't_refine': 0.02, 'min_angle_ref': 0.349169, 'min_angle_ref_away': 0.349169, 'sharp_corners': 0, 'tris_ref': 5070, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 895, 'boundary_splits': 330, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d20 regular one-diff auto                     3.3s {'solids': 1, 't_bool': 3.17, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.002, 'min_angle': 1.3e-05, 'tris': 5100, 'min_angle_dl': 0.004911, 'dl_closed+manifold': True, 't_refine': 0.05, 'min_angle_ref': 0.349093, 'min_angle_ref_away': 0.349093, 'sharp_corners': 0, 'tris_ref': 8704, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.001, 'ref_stats': {'inserted': 1151, 'boundary_splits': 651, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d20 regular one-diff small                    3.1s {'solids': 1, 't_bool': 2.96, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 1.9e-05, 'tris': 5064, 'min_angle_dl': 0.00277, 'dl_closed+manifold': True, 't_refine': 0.1, 'min_angle_ref': 0.349148, 'min_angle_ref_away': 0.349148, 'sharp_corners': 0, 'tris_ref': 10910, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 1928, 'boundary_splits': 995, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d20 oblique one-diff auto                     3.8s {'solids': 1, 't_bool': 3.65, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 0.000137, 'tris': 5092, 'min_angle_dl': 0.002585, 'dl_closed+manifold': True, 't_refine': 0.05, 'min_angle_ref': 0.349191, 'min_angle_ref_away': 0.349191, 'sharp_corners': 0, 'tris_ref': 9084, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.001, 'ref_stats': {'inserted': 1278, 'boundary_splits': 718, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d20 oblique one-diff small                    3.7s {'solids': 1, 't_bool': 3.59, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 1e-06, 'tris': 5056, 'min_angle_dl': 0.001824, 'dl_closed+manifold': True, 't_refine': 0.08, 'min_angle_ref': 0.349224, 'min_angle_ref_away': 0.349224, 'sharp_corners': 0, 'tris_ref': 10900, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 1956, 'boundary_splits': 966, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d100 regular one-diff auto                    2.8s {'solids': 1, 't_bool': 2.74, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.006, 'min_angle': 4.3e-05, 'tris': 5116, 'min_angle_dl': 0.007481, 'dl_closed+manifold': True, 't_refine': 0.03, 'min_angle_ref': 0.349155, 'min_angle_ref_away': 0.349155, 'sharp_corners': 0, 'tris_ref': 8354, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.005, 'ref_stats': {'inserted': 1367, 'boundary_splits': 252, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d100 regular one-diff small                   2.9s {'solids': 1, 't_bool': 2.75, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 7.3e-05, 'tris': 5104, 'min_angle_dl': 0.003703, 'dl_closed+manifold': True, 't_refine': 0.05, 'min_angle_ref': 0.197875, 'min_angle_ref_away': 0.197875, 'sharp_corners': 0, 'tris_ref': 10186, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.001, 'ref_stats': {'inserted': 2053, 'boundary_splits': 488, 'rejected': 1, 'remaining_bad': 1, 'exempt': 0}, 'warnings': 0}
OK   d100 oblique one-diff auto                    3.0s {'solids': 1, 't_bool': 2.88, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.005, 'min_angle': 3.3e-05, 'tris': 5116, 'min_angle_dl': 0.004438, 'dl_closed+manifold': True, 't_refine': 0.03, 'min_angle_ref': 0.349083, 'min_angle_ref_away': 0.349083, 'sharp_corners': 0, 'tris_ref': 8546, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.003, 'ref_stats': {'inserted': 1398, 'boundary_splits': 317, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d100 oblique one-diff small                   3.0s {'solids': 1, 't_bool': 2.88, 't_mesh': 0.01, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 8e-06, 'tris': 5104, 'min_angle_dl': 0.002507, 'dl_closed+manifold': True, 't_refine': 0.05, 'min_angle_ref': 0.033783, 'min_angle_ref_away': 0.033783, 'sharp_corners': 0, 'tris_ref': 10282, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.001, 'ref_stats': {'inserted': 2123, 'boundary_splits': 466, 'rejected': 8, 'remaining_bad': 8, 'exempt': 0}, 'warnings': 0}
OK   d4v regular one-diff auto                     3.5s {'solids': 1, 't_bool': 3.46, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 2.6e-05, 'tris': 1792, 'min_angle_dl': 0.00501, 'dl_closed+manifold': True, 't_refine': 0.03, 'min_angle_ref': 0.349175, 'min_angle_ref_away': 0.349175, 'sharp_corners': 0, 'tris_ref': 4984, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 721, 'boundary_splits': 875, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d4v regular one-diff small                    3.0s {'solids': 1, 't_bool': 2.95, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.000137, 'tris': 1696, 'min_angle_dl': 0.003245, 'dl_closed+manifold': True, 't_refine': 0.01, 'min_angle_ref': 0.350011, 'min_angle_ref_away': 0.350011, 'sharp_corners': 0, 'tris_ref': 3408, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 595, 'boundary_splits': 261, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d4v oblique one-diff auto                     3.3s {'solids': 1, 't_bool': 3.23, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 8.4e-05, 'tris': 1716, 'min_angle_dl': 0.004551, 'dl_closed+manifold': True, 't_refine': 0.04, 'min_angle_ref': 0.349084, 'min_angle_ref_away': 0.349084, 'sharp_corners': 0, 'tris_ref': 5526, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.001, 'ref_stats': {'inserted': 824, 'boundary_splits': 1081, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
OK   d4v oblique one-diff small                    3.0s {'solids': 1, 't_bool': 2.99, 't_mesh': 0.0, 'closed': True, 'manifold': True, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 3.1e-05, 'tris': 1684, 'min_angle_dl': 0.002394, 'dl_closed+manifold': True, 't_refine': 0.01, 'min_angle_ref': 0.349593, 'min_angle_ref_away': 0.349593, 'sharp_corners': 0, 'tris_ref': 3454, 'ref_closed': True, 'ref_manifold': True, 'ref_vol_err%': 0.0, 'ref_stats': {'inserted': 620, 'boundary_splits': 265, 'rejected': 0, 'remaining_bad': 0, 'exempt': 0}, 'warnings': 0}
```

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
