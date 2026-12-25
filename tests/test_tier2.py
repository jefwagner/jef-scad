"""Tier 2 (M5) acceptance tests from spec/acceptance.md section 8.

These are black-box: public API only, geometry checked with independent oracles
(triangle incidence for watertightness, divergence-theorem volume against the
analytic value, and solid counts).
"""

import math

import pytest

import jef_scad as js


# ---------------------------------------------------------------------------
# Curved primitive volumes (analytic surfaces)
# ---------------------------------------------------------------------------


def test_sphere_volume_exact_radius():
    mesh = js.sphere(radius=5.0).mesh()
    assert mesh.is_watertight()
    expected = 4.0 / 3.0 * math.pi * 125.0
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


# ---------------------------------------------------------------------------
# Cube 20^3 minus a cylinder penetrating the top 5 mm
# ---------------------------------------------------------------------------


def test_cube_minus_cylinder_at_top_face():
    """Cube 20^3 minus cylinder r=3 overlapping the top 5 mm.

    The cylinder spans z=5..10, so its top cap is coincident with the cube's
    top face. Removed volume is pi*9*5 = 45*pi.
    """
    cube = js.cuboid(20.0, 20.0, 20.0)
    cylinder = js.cylinder(radius=3.0, height=5.0).translate(10.0, 10.0, 15.0)
    result = js.difference(cube, cylinder)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    expected = 8000.0 - math.pi * 9.0 * 5.0
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


def test_cube_minus_cylinder_interior():
    """Same removed volume with the cylinder wholly inside the cube."""
    cube = js.cuboid(20.0, 20.0, 20.0)
    cylinder = js.cylinder(radius=3.0, height=5.0).translate(10.0, 10.0, 7.5)
    mesh = js.difference(cube, cylinder).mesh()
    assert mesh.is_watertight()
    expected = 8000.0 - math.pi * 9.0 * 5.0
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


# ---------------------------------------------------------------------------
# Cylinder cut in two: multi-solid output
# ---------------------------------------------------------------------------


def test_cylinder_cut_in_two():
    """Cylinder r=5,h=20 minus a block z in [-1,1] yields two solids."""
    cylinder = js.cylinder(radius=5.0, height=20.0)
    # The extruded cylinder spans z in [0,20]; cut it through the middle.
    block = js.cuboid(20.0, 20.0, 2.0).translate(-10.0, -10.0, 9.0)
    result = js.difference(cylinder, block)
    assert result.num_solids() == 2
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    expected = math.pi * 25.0 * 20.0 - math.pi * 25.0 * 2.0
    assert mesh.volume() == pytest.approx(expected, rel=0.01)
    # A probe in the removed band misses; probes in each half hit.
    assert not result.contains((0.0, 0.0, 10.0))
    assert result.contains((0.0, 0.0, 5.0))
    assert result.contains((0.0, 0.0, 15.0))


# ---------------------------------------------------------------------------
# Overlapping cubes: union and intersection
# ---------------------------------------------------------------------------


def test_union_overlapping_cubes():
    a = js.cuboid(10.0, 10.0, 10.0)
    b = js.cuboid(10.0, 10.0, 10.0).translate(5.0, 0.0, 0.0)
    result = js.union(a, b)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert result.num_solids() == 1
    expected = 1500.0
    assert mesh.volume() == pytest.approx(expected, rel=0.001)


def test_intersection_overlapping_cubes():
    a = js.cuboid(10.0, 10.0, 10.0)
    b = js.cuboid(10.0, 10.0, 10.0).translate(5.0, 0.0, 0.0)
    result = js.intersection(a, b)
    mesh = result.mesh()
    assert mesh.is_watertight()
    expected = 500.0
    assert mesh.volume() == pytest.approx(expected, rel=0.001)


# ---------------------------------------------------------------------------
# Selection operators
# ---------------------------------------------------------------------------


def _cut_cylinder():
    cylinder = js.cylinder(radius=5.0, height=20.0)
    block = js.cuboid(20.0, 20.0, 2.0).translate(-10.0, -10.0, 9.0)
    return js.difference(cylinder, block)


def test_select_contains_picks_component():
    result = _cut_cylinder()
    assert result.num_solids() == 2
    lower = js.select_contains(result, (0.0, 0.0, 5.0))
    upper = js.select_contains(result, (0.0, 0.0, 15.0))
    assert lower.num_solids() == 1
    assert upper.num_solids() == 1
    lower_vol = lower.mesh().volume()
    upper_vol = upper.mesh().volume()
    assert lower_vol == pytest.approx(upper_vol, rel=0.05)
    # Ordering: the lower half sits nearer the origin-ish probe set.
    assert lower.mesh().bounds()[0][2] == pytest.approx(0.0, abs=1e-6)
    assert upper.mesh().bounds()[0][2] == pytest.approx(11.0, abs=1e-6)


def test_select_contains_disjoint_returns_empty():
    result = _cut_cylinder()
    empty = js.select_contains(result, (100.0, 100.0, 100.0))
    assert empty.num_solids() == 0
    with pytest.raises(RuntimeError):
        empty.mesh()


def test_select_closest_to():
    result = _cut_cylinder()
    upper = js.select_closest_to(result, (0.0, 0.0, 50.0))
    assert upper.num_solids() == 1
    assert upper.mesh().bounds()[0][2] == pytest.approx(11.0, abs=1e-6)


def test_select_largest():
    small = js.cuboid(2.0, 2.0, 2.0)
    big = js.cuboid(10.0, 10.0, 10.0).translate(20.0, 0.0, 0.0)
    both = js.union(small, big)
    assert both.num_solids() == 2
    largest = js.select_largest(both)
    assert largest.num_solids() == 1
    assert largest.mesh().volume() == pytest.approx(1000.0, rel=1e-6)


# ---------------------------------------------------------------------------
# Kissing solids (anti-aligned coincident faces)
# ---------------------------------------------------------------------------


def test_kissing_cubes_union():
    a = js.cuboid(10.0, 10.0, 10.0)
    b = js.cuboid(10.0, 10.0, 10.0).translate(10.0, 0.0, 0.0)
    result = js.union(a, b)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    assert mesh.volume() == pytest.approx(2000.0, rel=1e-9)


def test_kissing_cubes_intersection_is_empty():
    a = js.cuboid(10.0, 10.0, 10.0)
    b = js.cuboid(10.0, 10.0, 10.0).translate(10.0, 0.0, 0.0)
    result = js.intersection(a, b)
    assert result.num_solids() == 0
    with pytest.raises(RuntimeError):
        result.mesh()


# ---------------------------------------------------------------------------
# Contained outline: the flush-pocket shape the old rule handled
# ---------------------------------------------------------------------------


def test_flush_pocket_contained_outline():
    """Cube 20^3 minus a 6x6x3 pocket whose top face is flush with the top."""
    cube = js.cuboid(20.0, 20.0, 20.0)
    pocket = js.cuboid(6.0, 6.0, 3.0).translate(7.0, 7.0, 17.0)
    result = js.difference(cube, pocket)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    assert mesh.volume() == pytest.approx(8000.0 - 108.0, rel=1e-9)
    assert not result.contains((10.0, 10.0, 19.0)), "pocket must be void"
    assert result.contains((9.0, 9.0, 5.0))


def test_union_contained_outline():
    """Small cube sitting on the big cube's top face: they only touch."""
    big = js.cuboid(20.0, 20.0, 20.0)
    small = js.cuboid(6.0, 6.0, 6.0).translate(7.0, 7.0, 20.0)
    mesh = js.union(big, small).mesh()
    assert mesh.is_watertight()
    assert mesh.volume() == pytest.approx(8000.0 + 216.0, rel=1e-9)


def test_nested_region_island_in_hole():
    """Cube minus a square annulus: the footprint has an island in a hole.

    Region = square \\ (outer \\ inner) = (square \\ outer) + inner, i.e. three
    loops at depths 0, 1 and 2. The island must be emitted as its own face.
    """
    ring = (
        js.Path2D()
        .start_contour(-3, -3).line_to(3, -3).line_to(3, 3).line_to(-3, 3).close()
        .start_contour(-1, -1).line_to(-1, 1).line_to(1, 1).line_to(1, -1).close()
        .finish()
    )
    tool = js.extrude(ring, 3.0).translate(10.0, 10.0, 17.0)
    result = js.difference(js.cuboid(20.0, 20.0, 20.0), tool)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    removed = ring.area() * 3.0
    assert mesh.volume() == pytest.approx(8000.0 - removed, rel=1e-9)
    assert result.contains((10.0, 10.0, 19.99)), "island top must be solid"
    assert not result.contains((12.0, 12.0, 19.0)), "trench must be void"


# ---------------------------------------------------------------------------
# Contact by dimension (boolean-ops §7.5): curve and point contact
# ---------------------------------------------------------------------------


@pytest.mark.parametrize("offset", [(10.0, 10.0, 0.0), (10.0, 10.0, 10.0)])
def test_curve_and_point_contact(offset):
    """Cubes touching along an edge or at a vertex stay two separate solids."""
    a = js.cuboid(10.0, 10.0, 10.0)
    b = js.cuboid(10.0, 10.0, 10.0).translate(*offset)

    union = js.union(a, b)
    mesh = union.mesh()
    assert mesh.is_watertight()
    assert union.num_solids() == 2
    assert mesh.volume() == pytest.approx(2000.0, rel=1e-9)

    assert js.intersection(a, b).num_solids() == 0

    diff = js.difference(a, b)
    dmesh = diff.mesh()
    assert dmesh.is_watertight()
    assert diff.num_solids() == 1
    assert dmesh.volume() == pytest.approx(1000.0, rel=1e-9)
    # The minuend is untouched: an interior point still hits, the probe set of
    # the far cube is not part of the result.
    assert diff.contains((0.0, 0.0, 0.0))


def test_sphere_sphere_numeric_ssi_lens():
    """Closed curved-curved SSI: two spheres with a small lens intersection."""
    a = js.sphere(8.0)
    b = js.sphere(4.0).translate(1.0, 2.5, 3.0)
    result = js.intersection(a, b)
    assert result.num_solids() == 1
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    d = math.sqrt(16.25)
    expected = (
        math.pi
        * (12.0 - d) ** 2
        * (d * d + 2.0 * d * 12.0 - 3.0 * 16.0)
        / (12.0 * d)
    )
    assert expected == pytest.approx(268.05843877687386, rel=1e-12)
    assert mesh.volume() == pytest.approx(expected, rel=0.01)
    lo, hi = mesh.bounds()
    assert lo == pytest.approx((-3.0, -1.5, -1.0))
    assert hi == pytest.approx((5.0, 6.5, 7.0))
