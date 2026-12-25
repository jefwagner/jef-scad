"""Elliptical-arc profile segments: build, mesh, validate."""

import math

import pytest

import jef_scad as js

PI = math.pi


def ellipse(rx, ry, rot=0.0, c=(0.0, 0.0)):
    x0 = c[0] + rx * math.cos(rot)
    y0 = c[1] + rx * math.sin(rot)
    return (
        js.Path2D()
        .start_contour(x0, y0)
        .ellipse_arc_to(c[0], c[1], rx, ry, rot, 0, PI)
        .ellipse_arc_to(c[0], c[1], rx, ry, rot, PI, 2 * PI)
        .close()
        .finish()
    )


def half_ellipse(rx, ry):
    return js.Path2D().start_contour(0, -ry).ellipse_arc_to(0, 0, rx, ry, 0, -PI / 2, PI / 2).close().finish()


def elliptical_ring():
    return (
        js.Path2D()
        .start_contour(2, 0)
        .ellipse_arc_to(0, 0, 2, 1, 0, 0, PI)
        .ellipse_arc_to(0, 0, 2, 1, 0, PI, 2 * PI)
        .close()
        .start_contour(1, 0)
        .ellipse_arc_to(0, 0, 1, 0.5, 0, 2 * PI, PI)
        .ellipse_arc_to(0, 0, 1, 0.5, 0, PI, 0)
        .close()
        .finish()
    )


CASES = {
    "full": (lambda: js.extrude(ellipse(2, 1), 1.0), 2 * PI),
    "full-rotated": (lambda: js.extrude(ellipse(2, 1, 0.5), 1.0), 2 * PI),
    "full-off-centre": (lambda: js.extrude(ellipse(2, 1, 0.9, (3, -1)), 2.0), 4 * PI),
    "half": (lambda: js.extrude(half_ellipse(2, 1), 1.0), PI),
    "ring": (lambda: js.extrude(elliptical_ring(), 1.0), 2 * PI - 0.5 * PI),
    "moved-and-rotated": (lambda: js.extrude(ellipse(2, 1), 1.0).rotate_x(0.3).translate(1, 2, 3), 2 * PI),
    "uniform-scale": (lambda: js.extrude(ellipse(2, 1), 1.0).scale(2.0), 16 * PI),
}


@pytest.mark.parametrize("name", list(CASES))
def test_elliptical_extrusion(name):
    build, volume = CASES[name]
    node = build()
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == 1
    assert mesh.volume() == pytest.approx(volume, rel=0.01)


def test_ellipse_path_area_and_repr():
    p = ellipse(2, 1, 0.5)
    assert p.area() == pytest.approx(2 * PI, rel=1e-12)
    assert "ellipse_arc_to" in repr(p)
    q = eval(repr(p), vars(js))
    assert q.area() == pytest.approx(p.area(), rel=1e-12)


def test_bad_ellipse_arcs_are_rejected():
    with pytest.raises(ValueError):
        js.Path2D().start_contour(1, 0).ellipse_arc_to(0, 0, 2, 1, 0, 0, PI)  # start does not match
    with pytest.raises(ValueError):
        js.Path2D().start_contour(2, 0).ellipse_arc_to(0, 0, 2, -1, 0, 0, PI)
