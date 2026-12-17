# Gap 1 run: the base (2026-12-17)

Step 0 of `notes/goal-2026-12-17-gap1-extrusion.md` (branch
`agent/2026-12-17-gap1-extrusion`, from `dev` at `e6a4546`). Recorded before any
kernel change, with the extension built from `e6a4546` (`maturin develop --release`)
in a separate checkout of that commit, so later builds can't touch it.

## Suites

| | Base |
|---|---|
| `pytest` (JUnit) | 2911 passed, 34 skipped, 59 xfailed (7 min 30 s) |
| grid runner (`run --all`) | 5825 of 8388 cells pass (7 min 6 s) |

The per-test JUnit results and the grid runner's per-cell JSON are kept outside the
tree (`worktree/gap1-run/base.*`, gitignored, too large to commit). Every code
commit of the run is compared with them by script (decision 7): each test that
passed at the base must pass, each cell that passed must pass, and the xfail file
must be consistent (no failing cell without a line, no line for a passing cell).

## Gap 1's 564 cells

By wall kind and the surface it meets. The grid has no elliptical-profile shape: an
elliptical wall is an arc wall under the `scale` transform (a stretched stadium), and
a scaled cylinder is an elliptical wall too. "Crossing" is two extrusions with
crossing directions (the `cross` placement of two curved-wall shapes).

| Kind | Surface | Clear overlaps | Other placements | All |
|---|---|---|---|---|
| arc | cylinder | 24 | 0 | 24 |
| arc | cone | 32 | 44 | 76 |
| arc | sphere | 32 | 28 | 60 |
| elliptical | cylinder (elliptic) | 4 | 0 | 4 |
| quadratic | cylinder | 28 | 0 | 28 |
| quadratic | cone | 32 | 44 | 76 |
| quadratic | sphere | 32 | 28 | 60 |
| cubic | cylinder | 28 | 0 | 28 |
| cubic | cone | 32 | 44 | 76 |
| cubic | sphere | 32 | 28 | 60 |
| crossing | extrusion | 72 | 0 | 72 |
| **all** | | **348** | **216** | **564** |

- "Cylinder" includes the revolved tube and puck (`rv-par`, `rv-perp`), "cone" the
  frustum (`rv-angled`), "sphere" the revolved half disc (`rv-arc-on`). The
  quadratic and cubic cylinder rows have 4 more cells than the arc row: the
  elliptical walls under `scale` count under "elliptical" only for arc profiles.
- Every one fails with `ValueError: boolean: unsupported surface pair`.
- By placement: cross 252 and overlap 96 (clear); touch 96, contained 72,
  coincident 48 (other).
- By transform: none 252, rotate 276, scale 36. Under `scale` a sphere becomes an
  ellipsoid and a cone an elliptic cone (gap 4), so those cells are pinned on gap 4,
  not here; gap 1's `scale` cells are the 4 elliptical × elliptic-cylinder cells and
  the 32 crossing cells.

## Step 0's loose ends

- `test_boolean_errors::test_classification_failure_names_operation_and_operands` and
  `test_uv_domain_failure_has_operand_context` (decision 9). Their helper `failure()`
  catches `RuntimeError` only; the named errors that stay through the beta are
  `ValueError`s: extrusion × torus ("boolean: unsupported surface pair", with the
  operand spans) and a quadratic or cubic revolve ("a revolved profile with a
  quadratic or cubic bezier segment is not supported", raised when the node is
  built, without operand context). So no allowed input produces these tests'
  error, and both stay skipped, for that reason. Probed: a stadium extrusion minus a
  torus, its union, a cylinder minus a Bézier revolve and a box minus one.
- `spec/boolean-ops.md` §3.2: the sentence on a section tangent to a sphere's
  equator or seam meridian now names the two tests and what is untested.
