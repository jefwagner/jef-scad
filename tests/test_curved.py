"""Acceptance tests for curved primitives (Tier 2)."""

import math
import pytest

import jefscad as js


def test_cylinder_volume():
    c = js.cylinder(radius=3.0, height=10.0)
    mesh = c.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    expected = math.pi * 9.0 * 10.0
    assert mesh.volume() == pytest.approx(expected, rel=0.01)
    lo, hi = mesh.bounds()
    assert lo == pytest.approx((-3.0, -3.0, 0.0))
    assert hi == pytest.approx((3.0, 3.0, 10.0))


def test_cone_volume():
    c = js.cone(radius=3.0, height=10.0)
    mesh = c.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    expected = math.pi * 9.0 * 10.0 / 3.0
    assert mesh.volume() == pytest.approx(expected, rel=0.01)
    lo, hi = mesh.bounds()
    assert lo == pytest.approx((-3.0, -3.0, 0.0))
    assert hi == pytest.approx((3.0, 3.0, 10.0))


@pytest.mark.xfail(strict=True, reason="curved SSI not implemented; Tier 2 re-earned on exact surfaces")
def test_cylinder_union_cube_intersection():
    """Cube 20^3 - cylinder r=3 overlapping the top 5 mm."""
    cube = js.cuboid(20.0, 20.0, 20.0)
    cylinder = js.cylinder(radius=3.0, height=5.0).translate(7.5, 7.5, 15.0)
    result = js.difference(cube, cylinder)
    mesh = result.mesh()
    assert mesh.is_watertight()
    removed = math.pi * 9.0 * 5.0
    expected = 8000.0 - removed
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


def test_sphere_volume():
    s = js.sphere(radius=5.0)
    mesh = s.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    expected = 4.0 / 3.0 * math.pi * 125.0
    assert mesh.volume() == pytest.approx(expected, rel=0.01)
    lo, hi = mesh.bounds()
    assert lo == pytest.approx((-5.0, -5.0, -5.0))
    assert hi == pytest.approx((5.0, 5.0, 5.0))


def test_sphere_deflection_sweep():
    s = js.sphere(radius=5.0)
    coarse = s.mesh(linear_deflection=0.04)
    fine = s.mesh(linear_deflection=0.02)
    expected = 4.0 / 3.0 * math.pi * 125.0
    assert len(fine.triangles) > len(coarse.triangles)
    assert abs(fine.volume() - expected) <= abs(coarse.volume() - expected) + 1e-9
