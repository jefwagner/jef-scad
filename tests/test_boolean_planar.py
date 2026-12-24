"""M2 acceptance: planar boolean operations on boxes."""

import math

import pytest

import jef_scad as js


def cube_minus_box(rotate_z=0.0):
    cube = js.cuboid(20, 20, 20)
    box = js.cuboid(5, 5, 10).rotate_z(rotate_z).translate(7.5, 7.5, 15)
    return js.difference(cube, box), cube, box


def test_cube_minus_box_volume_and_manifoldness():
    result, cube, box = cube_minus_box()
    m = result.mesh()
    assert m.is_watertight()
    assert m.is_manifold()
    assert m.volume() == pytest.approx(7875.0, rel=1e-6)
    assert m.signed_volume() > 0
    assert result.num_solids() == 1
    # Operands are untouched and still usable.
    assert cube.num_solids() == 1
    assert cube.mesh().volume() == pytest.approx(8000.0, rel=1e-9)
    assert box.num_solids() == 1


def test_cube_minus_rotated_box():
    result, _, _ = cube_minus_box(rotate_z=math.pi / 6)
    m = result.mesh()
    assert m.is_watertight()
    assert m.is_manifold()
    assert m.volume() == pytest.approx(7875.0, rel=1e-5)
    assert result.num_solids() == 1


def test_containment_probes():
    result, _, _ = cube_minus_box()
    # Inside the removed pocket.
    assert not result.contains((10.0, 10.0, 17.5))
    # Die material, and the untouched lower half.
    assert result.contains((9.0, 9.0, 0.0))
    assert result.contains((0.0, 0.0, 5.0))


def test_difference_stl_round_trip(tmp_path):
    result, _, _ = cube_minus_box()
    path = tmp_path / "cut.stl"
    result.export_stl(str(path))
    m = js.read_stl(str(path))
    assert m.is_watertight()
    assert m.volume() == pytest.approx(7875.0, rel=1e-5)


def test_difference_of_disjoint_boxes_is_unchanged():
    a = js.cuboid(10, 10, 10)
    b = js.cuboid(2, 2, 2).translate(100, 0, 0)
    m = js.difference(a, b).mesh()
    assert m.is_watertight()
    assert m.volume() == pytest.approx(1000.0, rel=1e-6)


def test_intersection_of_disjoint_boxes_is_empty():
    a = js.cuboid(10, 10, 10)
    b = js.cuboid(2, 2, 2).translate(100, 0, 0)
    result = js.intersection(a, b)
    assert result.num_solids() == 0
    with pytest.raises(RuntimeError):
        result.mesh()
