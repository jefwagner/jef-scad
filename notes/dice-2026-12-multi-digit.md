# Dice after the multi-digit run, 2026-12

The dice probe of the evaluation (`notes/probes-2026-12/dice_probe.py`, mode
`one`: one difference per die, today's `engrave_labels`) re-run on
`agent/2026-12-13-multi-digit-labels` at `25e66cb`, after the run's two steps:
the three small exact bugs (cubic area, "11" nesting, a mesher panic) and
booleans between parallel ruled walls. Same set, same measures as
`notes/state-2026-12.md` §2: d4, d6, d8, d10 (0–9), d12, d20, d100 (00–90),
each on a regular and an oblique (sheared) blank, at the auto-fit size and a
small explicit size (0.4 × auto), DejaVuSans, depth 4% of the inradius.

## Summary

| | Evaluation (2026-12-13, `73c6f62`) | This run (`25e66cb`) |
|---|---|---|
| `one` runs OK | 20 / 28 | **28 / 28** |
| Fails | d12 oblique (both sizes); d20 regular (both), d20 oblique small; d100 regular (both), d100 oblique small | none |
| Every OK run | closed, manifold, one solid, signed volume > 0, volume within 0.005%, no warnings | the same; volume within 0.006% (d100 regular auto) |
| Smallest angle, default mesh | 0.000–0.021° | 0.000–0.016° |
| Smallest angle, `mesh(delaunay=True)` | 0.15–1.6° (worst d20 oblique, 0.148°) | 0.104–1.613° (worst d20 oblique small, 0.104°, newly OK) |

The 8 runs that failed in the evaluation now pass. Of the two causes named
there, the "11" on d20 face 10 was the nesting bug (fixed in step 1: the d20
regular die at the auto size, `test_d20_regular_engraves`, passes with step 1
alone), and every "plane parallel to extrusion direction" and "unsupported
surface pair" was the missing boolean between parallel ruled walls (step 2;
the small d20s also needed it, for "10", "12", "13", "15", "16" and "20"). The
20 runs that were OK before are OK still, within the evaluation's ranges (it
recorded ranges, not per-run values). The Delaunay worst case among them is
unchanged: d20 oblique auto, 0.148°.

**Mesh quality is untouched and not acted on (roadmap item 3, now order
item 1):** the default mesh's smallest angle is still near 0° on every die, and
the newly OK multi-digit dice add the smallest Delaunay angles of the set
(0.104° on d20 oblique small, 0.144° on d100 oblique small). No threshold is
agreed.

## Results (`one`)

"Was" is the evaluation's verdict for the same run. Volume error is against
blank − Σ text area × depth, in percent. Angles in degrees.

| Die | Blank | Size | Was | Now | Closed | Manifold | Solids | Vol err % | Min angle | Min angle (Delaunay) |
|---|---|---|---|---|---|---|---|---|---|---|
| d4 | regular | auto | OK | OK | yes | yes | 1 | 0.001 | 0.016 | 0.729 |
| d4 | regular | small | OK | OK | yes | yes | 1 | 0.000 | 0.002 | 0.444 |
| d4 | oblique | auto | OK | OK | yes | yes | 1 | 0.000 | 0.006 | 0.589 |
| d4 | oblique | small | OK | OK | yes | yes | 1 | 0.000 | 0.012 | 0.319 |
| d6 | regular | auto | OK | OK | yes | yes | 1 | 0.003 | 0.000 | 1.613 |
| d6 | regular | small | OK | OK | yes | yes | 1 | 0.000 | 0.016 | 0.728 |
| d6 | oblique | auto | OK | OK | yes | yes | 1 | 0.002 | 0.005 | 1.274 |
| d6 | oblique | small | OK | OK | yes | yes | 1 | 0.000 | 0.012 | 0.669 |
| d8 | regular | auto | OK | OK | yes | yes | 1 | 0.001 | 0.002 | 0.653 |
| d8 | regular | small | OK | OK | yes | yes | 1 | 0.000 | 0.001 | 0.334 |
| d8 | oblique | auto | OK | OK | yes | yes | 1 | 0.001 | 0.016 | 0.305 |
| d8 | oblique | small | OK | OK | yes | yes | 1 | 0.000 | 0.013 | 0.176 |
| d10 | regular | auto | OK | OK | yes | yes | 1 | 0.002 | 0.004 | 0.647 |
| d10 | regular | small | OK | OK | yes | yes | 1 | 0.000 | 0.004 | 0.304 |
| d10 | oblique | auto | OK | OK | yes | yes | 1 | 0.001 | 0.004 | 0.381 |
| d10 | oblique | small | OK | OK | yes | yes | 1 | 0.000 | 0.016 | 0.216 |
| d12 | regular | auto | OK | OK | yes | yes | 1 | 0.002 | 0.002 | 1.194 |
| d12 | regular | small | OK | OK | yes | yes | 1 | 0.000 | 0.008 | 0.456 |
| d12 | oblique | auto | fail | OK | yes | yes | 1 | 0.001 | 0.002 | 1.224 |
| d12 | oblique | small | fail | OK | yes | yes | 1 | 0.000 | 0.006 | 0.412 |
| d20 | regular | auto | fail | OK | yes | yes | 1 | 0.002 | 0.001 | 0.281 |
| d20 | regular | small | fail | OK | yes | yes | 1 | 0.000 | 0.001 | 0.159 |
| d20 | oblique | auto | OK | OK | yes | yes | 1 | 0.001 | 0.008 | 0.148 |
| d20 | oblique | small | fail | OK | yes | yes | 1 | 0.000 | 0.000 | 0.104 |
| d100 | regular | auto | fail | OK | yes | yes | 1 | 0.006 | 0.002 | 0.429 |
| d100 | regular | small | fail | OK | yes | yes | 1 | 0.001 | 0.004 | 0.212 |
| d100 | oblique | auto | OK | OK | yes | yes | 1 | 0.005 | 0.002 | 0.254 |
| d100 | oblique | small | fail | OK | yes | yes | 1 | 0.001 | 0.000 | 0.144 |

## Raw output

```
OK   d4 regular one-diff auto                      1.2s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 0.016, 'min_angle_dl': 0.729, 'dl_closed+manifold': True, 'warnings': 0}
OK   d4 regular one-diff small                     0.8s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.002, 'min_angle_dl': 0.444, 'dl_closed+manifold': True, 'warnings': 0}
OK   d4 oblique one-diff auto                      0.8s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.006, 'min_angle_dl': 0.589, 'dl_closed+manifold': True, 'warnings': 0}
OK   d4 oblique one-diff small                     0.8s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.012, 'min_angle_dl': 0.319, 'dl_closed+manifold': True, 'warnings': 0}
OK   d6 regular one-diff auto                      0.7s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.003, 'min_angle': 0.0, 'min_angle_dl': 1.613, 'dl_closed+manifold': True, 'warnings': 0}
OK   d6 regular one-diff small                     0.8s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.016, 'min_angle_dl': 0.728, 'dl_closed+manifold': True, 'warnings': 0}
OK   d6 oblique one-diff auto                      1.4s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.002, 'min_angle': 0.005, 'min_angle_dl': 1.274, 'dl_closed+manifold': True, 'warnings': 0}
OK   d6 oblique one-diff small                     1.3s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.012, 'min_angle_dl': 0.669, 'dl_closed+manifold': True, 'warnings': 0}
OK   d8 regular one-diff auto                      1.3s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 0.002, 'min_angle_dl': 0.653, 'dl_closed+manifold': True, 'warnings': 0}
OK   d8 regular one-diff small                     1.3s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.001, 'min_angle_dl': 0.334, 'dl_closed+manifold': True, 'warnings': 0}
OK   d8 oblique one-diff auto                      1.5s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 0.016, 'min_angle_dl': 0.305, 'dl_closed+manifold': True, 'warnings': 0}
OK   d8 oblique one-diff small                     1.4s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.013, 'min_angle_dl': 0.176, 'dl_closed+manifold': True, 'warnings': 0}
OK   d10 regular one-diff auto                     1.8s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.002, 'min_angle': 0.004, 'min_angle_dl': 0.647, 'dl_closed+manifold': True, 'warnings': 0}
OK   d10 regular one-diff small                    1.7s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.004, 'min_angle_dl': 0.304, 'dl_closed+manifold': True, 'warnings': 0}
OK   d10 oblique one-diff auto                     1.8s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 0.004, 'min_angle_dl': 0.381, 'dl_closed+manifold': True, 'warnings': 0}
OK   d10 oblique one-diff small                    1.6s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.016, 'min_angle_dl': 0.216, 'dl_closed+manifold': True, 'warnings': 0}
OK   d12 regular one-diff auto                     2.6s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.002, 'min_angle': 0.002, 'min_angle_dl': 1.194, 'dl_closed+manifold': True, 'warnings': 0}
OK   d12 regular one-diff small                    2.5s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.008, 'min_angle_dl': 0.456, 'dl_closed+manifold': True, 'warnings': 0}
OK   d12 oblique one-diff auto                     2.6s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 0.002, 'min_angle_dl': 1.224, 'dl_closed+manifold': True, 'warnings': 0}
OK   d12 oblique one-diff small                    2.5s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.006, 'min_angle_dl': 0.412, 'dl_closed+manifold': True, 'warnings': 0}
OK   d20 regular one-diff auto                     4.5s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.002, 'min_angle': 0.001, 'min_angle_dl': 0.281, 'dl_closed+manifold': True, 'warnings': 0}
OK   d20 regular one-diff small                    4.1s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.001, 'min_angle_dl': 0.159, 'dl_closed+manifold': True, 'warnings': 0}
OK   d20 oblique one-diff auto                     4.9s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 0.008, 'min_angle_dl': 0.148, 'dl_closed+manifold': True, 'warnings': 0}
OK   d20 oblique one-diff small                    4.7s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.0, 'min_angle': 0.0, 'min_angle_dl': 0.104, 'dl_closed+manifold': True, 'warnings': 0}
OK   d100 regular one-diff auto                    3.7s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.006, 'min_angle': 0.002, 'min_angle_dl': 0.429, 'dl_closed+manifold': True, 'warnings': 0}
OK   d100 regular one-diff small                   3.9s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 0.004, 'min_angle_dl': 0.212, 'dl_closed+manifold': True, 'warnings': 0}
OK   d100 oblique one-diff auto                    4.0s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.005, 'min_angle': 0.002, 'min_angle_dl': 0.254, 'dl_closed+manifold': True, 'warnings': 0}
OK   d100 oblique one-diff small                   3.9s {'closed': True, 'manifold': True, 'solids': 1, 'svol>0': True, 'vol_err%': 0.001, 'min_angle': 0.0, 'min_angle_dl': 0.144, 'dl_closed+manifold': True, 'warnings': 0}
```
