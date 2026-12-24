"""Elliptical walls against other curved solids and against themselves.

Walls with parallel axes (circular or elliptical) meet in rulings and work; coincident
equal walls follow the quadric rules; an elliptical wall against a torus is an
unsupported surface pair with a clear error (against a sphere, a cone or a cylinder
with a crossing axis it works since gap 1: ``test_gap1_extrusion.py``).
Reference volumes are midpoint integrals of the exact indicators.
"""

import functools
import math

import numpy as np
import pytest

import jef_scad as js
from test_probes import cylinder_x, cylinder_z, integrate, sphere

PI = math.pi


def oval(rx, ry, z0, z1, dx=0.0, dy=0.0, rot=0.0):
    path = (
        js.Path2D()
        .start_contour(rx * math.cos(rot), rx * math.sin(rot))
        .ellipse_arc_to(0, 0, rx, ry, rot, 0, PI)
        .ellipse_arc_to(0, 0, rx, ry, rot, PI, 2 * PI)
        .close()
        .finish()
    )
    node = js.extrude(path, z1 - z0).translate(dx, dy, z0)
    c, s = math.cos(rot), math.sin(rot)
    reach = max(rx, ry)

    def ind(x, y, z):
        px, py = x - dx, y - dy
        a = (px * c + py * s) / rx
        b = (-px * s + py * c) / ry
        return (a * a + b * b <= 1.0) & (z >= z0) & (z <= z1)

    return node, ind, ((dx - reach, dx + reach), (dy - reach, dy + reach), (z0, z1))


def _case(op, a, b, solids=1):
    return lambda: (op, a(), b(), solids)


CASES = {
    "oval-minus-parallel-cylinder": _case(
        "difference", lambda: oval(1.5, 0.8, 0, 1), lambda: cylinder_z(0.3, -1.0, 2.0, (0.4, 0.0))
    ),
    "oval-minus-parallel-cylinder-breaking-out": _case(
        "difference", lambda: oval(1.5, 0.8, 0, 1), lambda: cylinder_z(0.4, -1.0, 2.0, (1.3, 0.0))
    ),
    "oval-minus-crossing-oval": _case(
        "difference", lambda: oval(1.5, 0.8, 0, 1), lambda: oval(0.8, 1.5, -1, 2), 2
    ),
    "oval-minus-smaller-oval-offset": _case(
        "difference", lambda: oval(1.5, 0.8, 0, 1), lambda: oval(0.6, 0.3, -1, 2, 0.5, 0.1)
    ),
    "oval-minus-rotated-oval": _case(
        # the rotated tool cuts the oval in two
        "difference", lambda: oval(1.5, 0.8, 0, 1), lambda: oval(1.0, 0.4, -1, 2, 0.3, 0.0, 0.9), 2
    ),
    "oval-union-small-oval-on-top": _case(
        "union", lambda: oval(1.5, 0.8, 0, 1), lambda: oval(0.8, 0.4, 1, 1.5)
    ),
    "stacked-equal-ovals-union": _case(
        "union", lambda: oval(1.5, 0.8, 0, 1), lambda: oval(1.5, 0.8, 1, 2)
    ),
    "stacked-equal-ovals-intersection": _case(
        "intersection", lambda: oval(1.5, 0.8, 0, 1), lambda: oval(1.5, 0.8, 1, 2), 0
    ),
    "stacked-equal-ovals-difference": _case(
        "difference", lambda: oval(1.5, 0.8, 0, 1), lambda: oval(1.5, 0.8, 1, 2)
    ),
    "identical-ovals-union": _case("union", lambda: oval(1.5, 0.8, 0, 1), lambda: oval(1.5, 0.8, 0, 1)),
    "oval-minus-coaxial-slice": _case(
        "difference", lambda: oval(1.5, 0.8, 0, 1), lambda: oval(1.5, 0.8, 0.3, 0.7), 2
    ),
    "oval-minus-coaxial-lower-half": _case(
        "difference", lambda: oval(1.5, 0.8, 0, 1), lambda: oval(1.5, 0.8, -1, 0.5)
    ),
}

KNOWN: dict = {}

def torus_z(major, minor, centre):
    """A torus about the z axis: the oval's caps cut it in circles, its wall doesn't."""
    path = (
        js.Path2D()
        .start_contour(major + minor, 0.0)
        .arc_to(major, 0.0, minor, 0.0, PI)
        .arc_to(major, 0.0, minor, PI, 2 * PI)
        .close()
        .finish()
    )
    return js.revolve(path).translate(*centre)


# unsupported pairs: they must say so. An elliptical wall against a sphere, a cone or
# a crossing cylinder works since gap 1 (2026-12-17); a wall against a torus stays a
# named error through the beta (R6).
UNSUPPORTED = {
    "oval-minus-torus": lambda: js.difference(oval(1.5, 0.8, 0, 1)[0], torus_z(0.5, 0.15, (1.4, 0.0, 0.5))),
    "oval-union-torus": lambda: js.union(oval(1.5, 0.8, 0, 1)[0], torus_z(0.5, 0.15, (1.4, 0.0, 0.5))),
    "oval-intersection-torus": lambda: js.intersection(
        oval(1.5, 0.8, 0, 1)[0], torus_z(0.5, 0.15, (1.4, 0.0, 0.5))
    ),
}


SCALES = (1.0, 1e-3, 1e3)


@functools.lru_cache(maxsize=None)
def reference_volume(name):
    op, a, b, _ = CASES[name]()
    return integrate(op, a, b, n=240)


def _params():
    out = []
    for name in CASES:
        for s in SCALES:
            marks = []
            key = name if s == 1.0 else (name, s)
            if key in KNOWN:
                marks.append(pytest.mark.xfail(reason=KNOWN[key], strict=False))
            out.append(pytest.param(name, s, marks=marks, id=name if s == 1.0 else f"{name}-{s:g}"))
    return out


@pytest.mark.slow
@pytest.mark.parametrize("name,s", _params())
def test_elliptical_wall_pair(name, s):
    op, a, b, solids = CASES[name]()
    node = getattr(js, op)(a[0].scale(s, s, s), b[0].scale(s, s, s))
    if solids == 0:
        assert node.num_solids() == 0
        return
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == solids
    assert mesh.volume() / s**3 == pytest.approx(reference_volume(name), rel=0.01)


@pytest.mark.parametrize("name", list(UNSUPPORTED))
def test_unsupported_pair_is_a_clear_error(name):
    with pytest.raises((RuntimeError, ValueError), match="unsupported surface pair"):
        UNSUPPORTED[name]().mesh()
