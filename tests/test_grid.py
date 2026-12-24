"""The geometry grid (R5): shape x shape x op x placement x transform, read back by OCP.

The cells, placements and classes are in ``grid_cells.py``; how a group of cells is run
and judged is in ``grid_runner.py``. Each cell passes when (decision 6 of the 2026-12-15
geometry-grid goal):

- it compiles to a valid closed solid set, or a clean empty result;
- its STEP file reads back through OCP as a valid shape with the kernel's solid count;
- its volume agrees with the oracle (decision 7): closed-form operand volumes,
  inclusion-exclusion across the group's ops, and a closed form for vol(A n B) where the
  placement has one; within 1e-6 of the larger operand (1e-5 with an
  ``INTERSECTION_CURVE``).

A cell outside the supported matrix passes when it raises a readable jef-scad error (a
``ValueError`` or ``RuntimeError`` with a message, the Python form of the kernel's
``JefScadError``), or gives the correct result anyway. A panic, a crash, a broken STEP file
or a wrong volume is always a failure.

Failing cells are pinned in ``grid_xfail.toml`` as strict xfails, each with the order item
or backlog entry it waits on. The default run takes a fixed sample of the grid
(``grid_cells.sample_groups``); ``pytest -m grid`` runs every cell. Every group runs in a
worker subprocess, so a crash fails its cells, not the run.
"""

import pytest

pytest.importorskip("OCP")

import grid_cells as G  # noqa: E402
import grid_runner as R  # noqa: E402

XFAILS = R.load_xfails()


def _params(cells):
    out = []
    for c in cells:
        marks = []
        if c in XFAILS:
            marks.append(pytest.mark.xfail(strict=True, reason=XFAILS[c]))
        out.append(pytest.param(c, marks=marks, id=c))
    return out


SAMPLE_CELLS = [c for g in G.sample_groups() for c in G.cells_of_group(g)]


@pytest.fixture(scope="session")
def grid_results(request):
    """Run every group with a cell among the session's selected grid tests, once."""
    wanted = set()
    for item in request.session.items:
        cs = getattr(item, "callspec", None)
        if cs is not None and "cell" in cs.params and item.originalname in ("test_grid_cell", "test_grid_sample_cell"):
            wanted.add(G.group_of_cell(cs.params["cell"]))
    return R.run_groups(sorted(wanted))


def _check(cell, grid_results):
    rec = grid_results[cell]
    ok, why = R.cell_passes(cell, rec)
    assert ok, f"[{G.cell_class(cell)}] {why}"


@pytest.mark.parametrize("cell", _params(SAMPLE_CELLS))
def test_grid_sample_cell(cell, grid_results):
    _check(cell, grid_results)


@pytest.mark.grid
@pytest.mark.parametrize("cell", _params(G.all_cells()))
def test_grid_cell(cell, grid_results):
    _check(cell, grid_results)


def test_the_sample_covers_the_grid():
    shapes, placements, transforms, classes = set(), set(), set(), set()
    for g in G.sample_groups():
        a, b, p, t = G.parse_group(g)
        shapes |= {a, b}
        placements.add(p)
        transforms.add(t)
        classes.add(G.group_class(g))
    assert shapes == set(G.SHAPES)
    assert placements == {p for g in G.all_groups() for p in [G.parse_group(g)[2]]}
    assert transforms == set(G.TRANSFORMS)
    assert classes == {"clear", "other", "out"}


def test_every_xfail_names_a_cell_and_a_reason():
    cells = set(G.all_cells())
    for c, reason in XFAILS.items():
        assert c in cells, f"{c} is not a cell of the grid"
        assert reason.strip(), f"{c} has no reason"


def test_the_operand_oracles_are_exact():
    # the volumes of revolution and extrusion against independent closed forms
    import math

    pi = math.pi
    assert G.SHAPES["rv-par"].volume == pytest.approx(pi * (0.25 - 0.0625), rel=1e-14)
    assert G.SHAPES["rv-perp"].volume == pytest.approx(pi * 0.25 * 0.5, rel=1e-14)
    assert G.SHAPES["rv-arc-on"].volume == pytest.approx(4.0 / 3.0 * pi * 0.125, rel=1e-14)
    # Pappus: the half disc of radius 0.2 right of r = 0.3 has its centroid at
    # 0.3 + 4 * 0.2 / (3 pi)
    half = 0.5 * pi * 0.04
    assert G.SHAPES["rv-arc-off"].volume == pytest.approx(2 * pi * (0.3 + 0.8 / (3 * pi)) * half, rel=1e-14)
    # a stadium: a 0.5 x 0.6 rectangle and a disc of radius 0.3
    assert G.SHAPES["ex-arc"].volume == pytest.approx(0.3 + pi * 0.09, rel=1e-14)
    assert G.SHAPES["ex-line"].volume == pytest.approx(0.7525, rel=1e-14)
