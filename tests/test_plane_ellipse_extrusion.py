"""Plane-bounded tools against elliptical extrusions, and the reverse.

Same design as ``test_plane_arc_extrusion.py``: the solid is an extrusion of an
ellipse (built from elliptical arcs, or as a non-uniformly scaled cylinder), each case
subtracts a (possibly rotated) box, the expected volume is the midpoint integral of
the exact indicators over the solid's box, and every case also runs at 1e-3 and 1e3.
"""

import functools
import math

import numpy as np
import pytest

import jefscad as js
from test_plane_curved import box, half_space, tool_indicator, tool_node

PI = math.pi
TILT = math.radians(30.0)
STEEP = math.radians(60.0)

RX, RY, H = 1.5, 0.8, 1.0


def ellipse_path(rx=RX, ry=RY, rot=0.0):
    return (
        js.Path2D()
        .start_contour(rx * math.cos(rot), rx * math.sin(rot))
        .ellipse_arc_to(0, 0, rx, ry, rot, 0, PI)
        .ellipse_arc_to(0, 0, rx, ry, rot, PI, 2 * PI)
        .close()
        .finish()
    )


def solid_node(kind):
    if kind == "ellipse":
        return js.extrude(ellipse_path(), H)
    if kind == "rotated":
        return js.extrude(ellipse_path(rot=0.5), H)
    if kind == "scaled-cylinder":
        return js.cylinder(1.0, 1.0).scale(RX, RY, H)
    raise ValueError(kind)


def solid_indicator(kind, x, y, z):
    rot = 0.5 if kind == "rotated" else 0.0
    c, s = math.cos(rot), math.sin(rot)
    a = (x * c + y * s) / RX
    b = (-x * s + y * c) / RY
    return (a * a + b * b <= 1.0) & (z >= 0) & (z <= H)


SOLID_BOX = {
    "ellipse": ((-RX, RX), (-RY, RY), (0, H)),
    "rotated": ((-RX, RX), (-RX, RX), (0, H)),
    "scaled-cylinder": ((-RX, RX), (-RY, RY), (0, H)),
}


def expected_volume(kind, tool, n=520, nz=48):
    (x0, x1), (y0, y1), (z0, z1) = SOLID_BOX[kind]
    xs = x0 + (np.arange(n) + 0.5) * (x1 - x0) / n
    ys = y0 + (np.arange(n) + 0.5) * (y1 - y0) / n
    zs = z0 + (np.arange(nz) + 0.5) * (z1 - z0) / nz
    X, Y = np.meshgrid(xs, ys, indexing="ij")
    cell = (x1 - x0) * (y1 - y0) * (z1 - z0) / (n * n * nz)
    total = 0
    for z in zs:
        Z = np.full_like(X, z)
        keep = solid_indicator(kind, X, Y, Z) & ~tool_indicator(tool, X, Y, Z)
        total += int(keep.sum())
    return total * cell


CASES = {
    "ell-x-side": ("ellipse", box((1.0, 2.0, 2.0), (0.4 + 1.0, 0.0, 0.5)), 1),
    "ell-y-side": ("ellipse", box((3.0, 1.0, 2.0), (0.0, 0.3 + 1.0, 0.5)), 1),
    "ell-through-slab": ("ellipse", box((0.2, 2.0, 2.0), (0.1, 0.0, 0.5)), 2),
    "ell-end": ("ellipse", box((1.0, 2.0, 2.0), (1.2 + 1.0, 0.0, 0.5)), 1),
    "ell-other-end": ("ellipse", box((1.0, 2.0, 2.0), (-1.1 - 1.0, 0.0, 0.5)), 1),
    "ell-top-cut": ("ellipse", half_space((0, 0, 0.5)), 1),
    "ell-cap-corner": ("ellipse", box((1.0, 2.0, 0.5), (0.9 + 1.0, 0.0, 1.0)), 1),
    "ell-tilted": ("ellipse", half_space((0.2, 0, 0.5), TILT), 1),
    "ell-steep-crosses-caps": ("ellipse", half_space((0.3, 0, 0.5), STEEP), 1),
    "ell-pocket": ("ellipse", box((0.2, 0.15, 0.2), (0.5, 0.1, 0.5)), 1),
    "ell-pocket-in-end": ("ellipse", box((0.1, 0.1, 0.2), (1.3, 0.0, 0.5)), 1),
    "ell-tangent-top": ("ellipse", box((3.0, 1.0, 2.0), (0.0, RY + 1.0, 0.5)), 1),
    "rot-x-side": ("rotated", box((1.0, 3.0, 2.0), (0.3 + 1.0, 0.0, 0.5)), 1),
    "rot-y-side": ("rotated", box((3.0, 1.0, 2.0), (0.0, -0.2 + 1.0, 0.5)), 1),
    "rot-tilted": ("rotated", half_space((0.1, 0.1, 0.5), TILT), 1),
    "scy-x-side": ("scaled-cylinder", box((1.0, 2.0, 2.0), (0.4 + 1.0, 0.0, 0.5)), 1),
    "scy-through-slab": ("scaled-cylinder", box((0.2, 2.0, 2.0), (0.1, 0.0, 0.5)), 2),
    "scy-tilted": ("scaled-cylinder", half_space((0.2, 0, 0.5), TILT), 1),
}

# case (or (case, scale)) -> reason for cases that still fail.
_TANGENT = (
    "RuntimeError: open result: a box face exactly tangent to the ellipse's end (a plane "
    "touching the wall along a ruling): whether the contact counts as touching or crossing "
    "depends on roundoff, which changes with scale (same family as cyl-tangent-box)"
)
KNOWN: dict = {
    "ell-tangent-top": _TANGENT,
    ("ell-tangent-top", 1e3): _TANGENT,
    ("ell-tangent-top", 1e-3): _TANGENT,
}


@functools.lru_cache(maxsize=None)
def reference_volume(name):
    kind, tool, _ = CASES[name]
    return expected_volume(kind, tool)


def _params(table, scales=(1.0,)):
    out = []
    for name in table:
        for s in scales:
            marks = []
            key = name if s == 1.0 else (name, s)
            if key in KNOWN:
                marks.append(pytest.mark.xfail(reason=KNOWN[key], strict=False))
            out.append(pytest.param(name, s, marks=marks, id=name if s == 1.0 else f"{name}-{s:g}"))
    return out


def _check(result, expected, solids, s=1.0):
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == solids
    assert mesh.volume() / s**3 == pytest.approx(expected, rel=0.01)


@pytest.mark.parametrize("name,s", _params(CASES, (1.0, 1e-3, 1e3)))
def test_plane_tool_on_elliptical_extrusion(name, s):
    kind, tool, solids = CASES[name]
    result = js.difference(solid_node(kind).scale(s, s, s), tool_node(tool).scale(s, s, s))
    _check(result, reference_volume(name), solids, s)


# ------------------------------------------------ elliptical extrusions as tools

PLATE = (4.0, 3.0, 1.0)  # x in [-1, 3], y in [-1.5, 1.5], z in [0, 1]
PLATE_VOLUME = 12.0
OVAL = PI * 1.0 * 0.5  # area of the oval below (rx = 1, ry = 0.5)


def oval_path(rx=1.0, ry=0.5, rot=0.0):
    return ellipse_path(rx, ry, rot)


def tool_case(name, s):
    def sc(node):
        return node.scale(s, s, s)

    plate = sc(js.cuboid(*PLATE).translate(-1.0, -1.5, 0.0))

    def tool(path, z0, z1, dx=0.0, dy=0.0):
        return sc(js.extrude(path, z1 - z0).translate(dx, dy, z0))

    return {
        "oval-hole-through": (
            js.difference(plate, tool(oval_path(), -0.5, 1.5, dx=1.0)),
            PLATE_VOLUME - OVAL * 1.0,
            1,
        ),
        "oval-blind": (
            js.difference(plate, tool(oval_path(), 0.4, 1.5, dx=1.0)),
            PLATE_VOLUME - OVAL * 0.6,
            1,
        ),
        "oval-flush-top": (
            js.difference(plate, tool(oval_path(), 0.4, 1.0, dx=1.0)),
            PLATE_VOLUME - OVAL * 0.6,
            1,
        ),
        "oval-rotated-hole": (
            js.difference(plate, tool(oval_path(rot=0.6), -0.5, 1.5, dx=1.0)),
            PLATE_VOLUME - OVAL * 1.0,
            1,
        ),
        "oval-boss-overlapping": (
            js.union(plate, tool(oval_path(), 0.6, 1.6, dx=1.0)),
            PLATE_VOLUME + OVAL * 0.6,
            1,
        ),
        "oval-boss-on-top": (
            js.union(plate, tool(oval_path(), 1.0, 1.6, dx=1.0)),
            PLATE_VOLUME + OVAL * 0.6,
            1,
        ),
    }[name]


TOOL_NAMES = [
    "oval-hole-through",
    "oval-blind",
    "oval-flush-top",
    "oval-rotated-hole",
    "oval-boss-overlapping",
    "oval-boss-on-top",
]
TOOL_KNOWN: dict = {}


def _tool_params():
    out = []
    for name in TOOL_NAMES:
        for s in (1.0, 1e-3, 1e3):
            marks = []
            if (name, s) in TOOL_KNOWN:
                marks.append(pytest.mark.xfail(reason=TOOL_KNOWN[(name, s)], strict=False))
            out.append(pytest.param(name, s, marks=marks, id=f"{name}-{s:g}"))
    return out


@pytest.mark.parametrize("name,s", _tool_params())
def test_elliptical_extrusion_as_tool(name, s):
    node, expected, solids = tool_case(name, s)
    _check(node, expected, solids, s)
