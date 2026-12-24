"""Convex-hull primitive acceptance tests."""

import math

import pytest

import jef_scad as js


def cube_points(size=1.0, offset=(0.0, 0.0, 0.0)):
    ox, oy, oz = offset
    return [
        (ox + x * size, oy + y * size, oz + z * size)
        for x in (0.0, 1.0)
        for y in (0.0, 1.0)
        for z in (0.0, 1.0)
    ]


def test_hull_cube_mesh():
    m = js.convex_hull(cube_points()).mesh()
    assert m.is_watertight()
    assert m.is_manifold()
    assert m.volume() == pytest.approx(1.0, rel=1e-12)
    assert m.bounds() == ((0.0, 0.0, 0.0), (1.0, 1.0, 1.0))


def test_hull_tetrahedron_volume():
    pts = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)]
    m = js.convex_hull(pts).mesh()
    assert m.is_watertight()
    assert m.volume() == pytest.approx(1.0 / 6.0, rel=1e-12)


def test_hull_octahedron_volume():
    pts = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ]
    m = js.convex_hull(pts).mesh()
    assert m.is_watertight()
    assert m.is_manifold()
    assert m.volume() == pytest.approx(4.0 / 3.0, rel=1e-12)


def test_hull_ignores_interior_duplicate_and_edge_points():
    pts = cube_points()
    pts += [
        (0.5, 0.5, 0.5),  # interior
        (0.5, 0.0, 0.0),  # on an edge
        (0.0, 0.0, 0.0),  # duplicate corner
    ]
    m = js.convex_hull(pts).mesh()
    assert m.is_watertight()
    assert m.volume() == pytest.approx(1.0, rel=1e-12)
    assert m.bounds() == ((0.0, 0.0, 0.0), (1.0, 1.0, 1.0))


def test_hull_respects_node_transforms():
    m = js.convex_hull(cube_points()).scale(2.0).translate(10, 0, 0).mesh()
    assert m.is_watertight()
    assert m.volume() == pytest.approx(8.0, rel=1e-12)
    assert m.bounds() == ((10.0, 0.0, 0.0), (12.0, 2.0, 2.0))


def test_hull_rotation_preserves_volume():
    m = (
        js.convex_hull(cube_points())
        .scale(2.0)
        .rotate((1, 1, 0), math.pi / 3)
        .mesh()
    )
    assert m.is_watertight()
    assert m.volume() == pytest.approx(8.0, rel=1e-10)


def test_hull_is_one_solid():
    assert js.convex_hull(cube_points()).num_solids() == 1


def test_hull_rejects_fewer_than_four_points():
    with pytest.raises(ValueError):
        js.convex_hull([(0, 0, 0), (1, 0, 0), (0, 1, 0)]).mesh()


def test_hull_rejects_coincident_points():
    with pytest.raises(ValueError):
        js.convex_hull([(0, 0, 0)] * 5).mesh()


def test_hull_rejects_coplanar_points():
    pts = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0)]
    with pytest.raises(ValueError):
        js.convex_hull(pts).mesh()
