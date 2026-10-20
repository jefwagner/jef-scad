# Unsupervised run 10 — 2026-10-20 (open/seam numeric SSI: blocked)

**Tier: 2 retained. The declared open/seam numeric acceptance did not land.**
The closed sphere–sphere numeric lens is still green, but both Steinmetz cases
are blocked in the uv arrangement. This is a partial/blocked run, not a Tier-3
claim.

- Branch `agent/run-2026-10-20`, start `15f2f9f`, final spend **$1.30** of the
  $6.00 cap (cumulative ≈$6.70). Stopped on a repeated arrangement failure, per
  the goal's "stop and report" guard.

## What landed

1. Seam-branch pcurves: `NumericPcurve2::u_shift` lifts a projected `u < pi` by
   `2*pi` for a right-hand face domain, so a seam endpoint stays at `2*pi`.
2. `numeric::march_segment`: boundary-aware marching with bisection and Newton
   correction at the terminating face boundary; a unit test covers an open
   half-circle.
3. Multi-seed discovery and closed-loop clipping: the boolean marches the full
   closed surface loop, samples it against a face pair, bisects domain crossings,
   and can produce open numeric arc segments.
4. The closed sphere–sphere numeric boolean remains watertight and within the
   volume oracle.

## What does not work

- The uv arrangement cannot consume a boundary-to-boundary open cut. Its cycle
  walk treats the cut path as a bridge: one cycle traverses the cut forward and
  backward, while the other is the outer boundary only. Emitting the negative
  cycle as an extra outer duplicates a boundary coedge orientation (two Reverse
  coedges); ignoring it loses a region.
- `boolean()` therefore returns `Unsupported` for any open numeric segment. The
  centered and truncated Steinmetz acceptance cases are **not green**.
- Seam-crossing open cuts remain future work; no polyline fallback or broken
  shell is emitted.

## Tests

- `cargo test`: **88 passed, 0 failed, 0 ignored**.
- `pytest`: **68 passed, 0 xfailed**.
- fmt clean; clippy warning-free.

## Surprises and decisions

- The full closed numeric loop plus face-pair clipping is a clean way to get
  boundary endpoints, but the arrangement graph is the wrong abstraction for
  open cuts when the patch boundary is just another cycle. A chord produces a
  figure-eight cycle rather than two region cycles.
- The negative-cycle-as-outer idea is not a safe shortcut: it violates the
  two-coedge orientation invariant. The fix should be direct loop splitting at
  the cut endpoints (split the boundary cycle at both endpoints, insert the cut
  path into both resulting loops) or an explicitly boundary-aware embedding.

## Next steps (run 11)

1. Implement direct face-loop splitting for open numeric cut paths, then enable
   the Steinmetz Case A/B tests.
2. Keep the seam pcurve branch and `march_segment`; they are tested and do not
   need rework.
3. Only after both acceptance cases are green, consider merging
   `agent/run-2026-10-20` into `main` via the plan-mode merge step.

## Wiki proposal (not written; wiki read-only)

A note would say: clipping a numeric SSI loop to a face pair is easy; making the
uv arrangement treat an open cut as two regions is not, because cycle traversal
sees a boundary-to-boundary cut as a bridge. Split the face loop explicitly
instead of trying to reinterpret the cycle signs.
