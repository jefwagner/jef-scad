# Shared edges: the random models

Goal: `goal-2026-12-24-shared-edges.md`. Run 2026-12-24 on the final kernel of
`agent/2026-12-24-shared-edges`, with `tests/shared_edge_sweep.py`:

    python tests/shared_edge_sweep.py --count 200 --workers 10

Each family draws sizes, turns the round solids about their own axes (a ball about any axis) and
keeps the one contact it is about. The model is then scaled by 1e-3 to 1e3, rotated and moved.
All four operations are judged as a grid cell is: no error, a STEP file OCP reads as valid, a
closed outward mesh, and volumes that add up, against a closed form where there is one.

| Family | The contact | Right |
|---|---|---|
| `rod` | a ball of a cylinder's radius on one of its ends | 798 of 800 |
| `equator-plane` | a flat round base in the plane of a ball's equator, off centre | 800 of 800 |
| `base-circle` | two cylinders or cones on one base circle | 800 of 800 |
| `same-wall` | two cylinders of one radius and axis, end to end or overlapping | 800 of 800 |
| `box-edge` | a box edge or two along a cylinder's wall | 800 of 800 |
| `inscribed` | a round solid that just fits in a box, a ball or a cylinder; a box in a ball | 800 of 800 |
| `cone-tip` | a box corner on a cone's tip | 800 of 800 |
| `corner-on-wall` | a box corner on the wall of a cylinder, a cone or a ball | 799 of 800 |

200 models each, seeds 0 to 199. 6397 of 6400 results are right. The other three, from two models,
raise an error; none is a wrong solid:

- `rod` 93, intersection and a-b: the ball is turned 0.006 rad off the rod's axis, so its edge and
  the rim cross at that angle, and points up to 1.3e-4 apart (the vertex snap at this size) count
  as one. "edge endpoints do not match its vertices". In place, without the scale and turn, it
  works. `rod` 526, tilted 0.003 rad, fails in place too.
- `corner-on-wall` 100, union: a box corner is 0.002 inside the cylinder's rim, nearer than a chord
  of the default mesh is to the circle, so the cap's outline crosses itself. The solid and its STEP
  file are right, and it meshes with `linear_deflection=0.005`.

Other seeds were run while the causes were being found (1000 to 1039, 2000 to 2039, 3000 to 3039,
5000 to 5039). They pass on the kernel they were last run on. The seeds that showed a cause of their
own are in `test_a_random_model_that_found_a_cause`.

`tests/test_shared_edges.py` runs seeds 0 to 19 of each family.
