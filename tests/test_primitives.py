"""M1 acceptance: Path2D value semantics, primitives, and volumes."""

import math

import pytest

import jef_scad as js


def square(lo=-5.0, hi=5.0):
    return (
        js.Path2D()
        .start_contour(lo, lo)
        .line_to(hi, lo)
        .line_to(hi, hi)
        .line_to(lo, hi)
        .close()
        .finish()
    )


def test_path2d_value_semantics():
    p0 = js.Path2D()
    p1 = p0.start_contour(0, 0)
    p2 = p1.line_to(10, 0)
    p3 = p2.line_to(10, 10)
    p4 = p3.line_to(0, 10)

    assert p0.contours() == []
    assert len(p1.contours()) == 1
    assert p1.contours()[0]["closed"] is False
    assert len(p2.contours()[0]["segments"]) == 1

    with pytest.raises(RuntimeError):
        p1.start_contour(0, 0)
    with pytest.raises(RuntimeError):
        p2.area()

    p5 = p4.close().finish()
    assert abs(p5.area() - 100.0) < 1e-9
    assert p4.contours()[0]["closed"] is False


def test_path2d_area_and_bounds():
    p = square(0.0, 10.0)
    assert abs(p.area() - 100.0) < 1e-9
    assert p.bounds() == ((0.0, 0.0), (10.0, 10.0))


def test_cuboid_mesh():
    m = js.cuboid(20, 20, 20).mesh()
    assert m.is_watertight()
    assert m.is_manifold()
    assert abs(m.volume() - 8000) < 1e-6 * 8000
    assert m.bounds() == ((0.0, 0.0, 0.0), (20.0, 20.0, 20.0))


def test_extruded_square():
    m = js.extrude(square(), 5.0).mesh()
    assert m.is_watertight()
    assert abs(m.volume() - 500.0) < 1e-6 * 500


def test_extruded_annulus():
    path = (
        square()
        .start_contour(-2.0, -2.0)
        .line_to(-2.0, 2.0)
        .line_to(2.0, 2.0)
        .line_to(2.0, -2.0)
        .close()
        .finish()
    )
    m = js.extrude(path, 5.0).mesh()
    assert m.is_watertight()
    assert m.is_manifold()
    assert abs(m.volume() - 420.0) < 1e-6 * 420


def test_extruded_circle_quadratic_area():
    # A quadratic bulge is analytic; volume should match the exact footprint.
    p = (
        js.Path2D()
        .start_contour(0.0, 0.0)
        .line_to(10.0, 0.0)
        .quad_to(12.0, 5.0, 10.0, 10.0)
        .line_to(0.0, 10.0)
        .close()
        .finish()
    )
    m = js.extrude(p, 4.0).mesh(linear_deflection=0.002, angular_deflection=math.pi / 36)
    assert m.is_watertight()
    expected = abs(p.area()) * 4.0
    assert abs(m.volume() - expected) < 1e-4 * expected


def test_node_immutability_and_reuse():
    a = js.cuboid(20, 20, 20)
    b = a.translate(0, 0, 5)
    assert a.num_solids() == 1
    assert b.num_solids() == 1
    lo, hi = a.mesh().bounds()
    assert hi[2] == pytest.approx(20.0)
    lo_b, hi_b = b.mesh().bounds()
    assert lo_b[2] == pytest.approx(5.0)
    assert hi_b[2] == pytest.approx(25.0)


def test_rotation_and_uniform_scale():
    n = js.cuboid(20, 10, 4).rotate_z(math.pi / 2).scale(2.0)
    m = n.mesh()
    assert m.is_watertight()
    assert m.volume() == pytest.approx(20 * 10 * 4 * 8, rel=1e-9)
    lo, hi = m.bounds()
    # 20x10 footprint rotated by π/2 radians becomes 10x20, scaled by 2.
    assert hi[0] - lo[0] == pytest.approx(20.0)
    assert hi[1] - lo[1] == pytest.approx(40.0)


def test_open_path_is_rejected_at_extrude():
    p = js.Path2D().start_contour(0, 0).line_to(1, 0)
    with pytest.raises(ValueError):
        js.extrude(p, 1.0)
