"""End-to-end acceptance: the unit-scale d8 from notes/scale-sensitivity-booleans.md.

The original notebook modelled an octahedron with vertices at +-1 and engraved
eight labels. That failed (``open result: edge 495 has 1 coedges``) and was only
worked around by scaling the model up. It must work at unit scale, produce a
watertight manifold, and match the scaled-up result exactly (volumes scale as
``s**3``).
"""

import warnings

import pytest

import jef_scad as js
from jef_scad import dice

FONT = "tests/data/DejaVuSans.ttf"
LABELS = {0: "1", 1: "5", 2: "3", 3: "7", 4: "2", 5: "6", 6: "4", 7: "8"}
DEPTH_FRACTION = 0.05  # of the unit; thickness is 1.155 at unit scale


def octahedron(s):
    pts = [(0, 0, -1), (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1)]
    return js.convex_hull([(x * s, y * s, z * s) for x, y, z in pts])


def d8(s):
    return dice.engrave_labels(octahedron(s), LABELS, FONT, depth=DEPTH_FRACTION * s)


@pytest.fixture(scope="module")
def unit_d8():
    with warnings.catch_warnings():
        warnings.simplefilter("error", dice.EngravingWarning)
        node = d8(1.0)
    return node, node.mesh()


def test_unit_scale_d8_is_a_watertight_manifold(unit_d8):
    node, mesh = unit_d8
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == 1


def test_unit_scale_d8_removes_material_only_at_the_labels(unit_d8):
    _, mesh = unit_d8
    full = octahedron(1.0).mesh().volume()
    removed = full - mesh.volume()
    assert 0.0 < removed < 0.05 * full
    # Every label removes material: engraving all 8 faces beats engraving none.
    one = dice.engrave_labels(octahedron(1.0), {0: "8"}, FONT, depth=DEPTH_FRACTION)
    assert removed > 4 * (full - one.mesh().volume())


def test_unit_scale_d8_matches_the_scaled_up_model(unit_d8):
    _, mesh = unit_d8
    big = d8(10.0)
    big_mesh = big.mesh()
    assert big_mesh.is_watertight()
    assert mesh.volume() == pytest.approx(big_mesh.volume() / 1000.0, rel=1e-6)


def test_unit_scale_d8_delaunay_mesh_and_stl_round_trip(unit_d8, tmp_path):
    node, _ = unit_d8
    mesh = node.mesh(delaunay=True)
    assert mesh.is_watertight() and mesh.is_manifold()
    path = tmp_path / "d8.stl"
    node.export_stl(str(path))
    reread = js.read_stl(str(path))
    assert reread.is_watertight()
    assert reread.is_manifold()
    # Binary STL stores float32 coordinates.
    assert reread.volume() == pytest.approx(node.mesh().volume(), rel=1e-5)
