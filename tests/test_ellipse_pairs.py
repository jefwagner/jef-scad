"""Elliptical walls against other curved solids and against themselves.

Walls with parallel axes (circular or elliptical) meet in rulings and work; coincident
equal walls follow the quadric rules; an elliptical wall against a sphere, a cone or a
cylinder with a crossing axis is an unsupported surface pair with a clear error.
Reference volumes are midpoint integrals of the exact indicators.
"""

import functools
import math

import numpy as np
import pytest

import jefscad as js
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

# unsupported pairs: they must say so
UNSUPPORTED = {
    "oval-minus-sphere": lambda: js.difference(oval(1.5, 0.8, 0, 1)[0], sphere(0.5, (0.3, 0.0, 0.5))[0]),
    "oval-minus-crossing-cylinder": lambda: js.difference(
        oval(1.5, 0.8, 0, 1)[0], cylinder_x(0.2, -2.0, 2.0, (0.0, 0.5))[0]
    ),
    "oval-minus-cone": lambda: js.difference(oval(1.5, 0.8, 0, 1)[0], js.cone(0.5, 2.0).translate(0.3, 0, -0.5)),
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
