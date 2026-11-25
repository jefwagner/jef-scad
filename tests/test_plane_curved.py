"""Plane-bounded tools against curved solids: the everyday cuts.

Each case subtracts a (possibly rotated) box from a cylinder, sphere or cone.
The expected volume is computed by midpoint integration of the exact indicator
functions of the solid and the tool, so it does not depend on the mesher; the
mesh volume must agree within the 1% curved-mesh tolerance used elsewhere. The
result must be watertight, manifold and have the expected solid count.

Cases that still fail are ``xfail`` entries in ``KNOWN_FAILURES`` with the
observed error; ``notes/run-status.md`` groups them by root cause.

Conventions: ``js.cylinder`` / ``js.cone`` stand on z in [0, h] (the cone has its
base radius at z=0 and the apex at z=h), ``js.sphere`` is centred at the origin.
The tool is ``cuboid(2a, 2b, 2c)`` centred at the origin, rotated about y by
``theta`` (``js.Node.rotate_y``) and moved to ``center``.
"""

import math

import numpy as np
import pytest

import jefscad as js

# ----------------------------------------------------------------- solids


def solid_node(kind):
    if kind == "cyl":
        return js.cylinder(radius=1.0, height=2.0)
    if kind == "sph":
        return js.sphere(radius=1.0)
    if kind == "cone":
        return js.cone(radius=1.0, height=2.0)
    raise ValueError(kind)


def solid_indicator(kind, x, y, z):
    r2 = x * x + y * y
    if kind == "cyl":
        return (r2 <= 1.0) & (z >= 0.0) & (z <= 2.0)
    if kind == "sph":
        return r2 + z * z <= 1.0
    if kind == "cone":
        return (z >= 0.0) & (z <= 2.0) & (np.sqrt(r2) <= 1.0 - 0.5 * z)
    raise ValueError(kind)


SOLID_BOX = {
    "cyl": ((-1, 1), (-1, 1), (0, 2)),
    "sph": ((-1, 1), (-1, 1), (-1, 1)),
    "cone": ((-1, 1), (-1, 1), (0, 2)),
}

# ------------------------------------------------------------------ tools


def tool_node(tool):
    (a, b, c), theta, center = tool["half"], tool.get("theta", 0.0), tool["center"]
    node = js.cuboid(2 * a, 2 * b, 2 * c).translate(-a, -b, -c)
    if theta:
        node = node.rotate_y(theta)
    return node.translate(*center)


def tool_indicator(tool, x, y, z):
    (a, b, c), theta, (cx, cy, cz) = tool["half"], tool.get("theta", 0.0), tool["center"]
    px, py, pz = x - cx, y - cy, z - cz
    # inverse of rotate_y(theta): x' = x cos + z sin, z' = -x sin + z cos
    s, co = math.sin(theta), math.cos(theta)
    lx = px * co - pz * s
    lz = px * s + pz * co
    return (np.abs(lx) <= a) & (np.abs(py) <= b) & (np.abs(lz) <= c)


def expected_volume(kind, tool, n=240):
    (x0, x1), (y0, y1), (z0, z1) = SOLID_BOX[kind]
    xs = x0 + (np.arange(n) + 0.5) * (x1 - x0) / n
    ys = y0 + (np.arange(n) + 0.5) * (y1 - y0) / n
    zs = z0 + (np.arange(n) + 0.5) * (z1 - z0) / n
    X, Y = np.meshgrid(xs, ys, indexing="ij")
    cell = (x1 - x0) * (y1 - y0) * (z1 - z0) / n**3
    total = 0
    for z in zs:
        Z = np.full_like(X, z)
        keep = solid_indicator(kind, X, Y, Z) & ~tool_indicator(tool, X, Y, Z)
        total += int(keep.sum())
    return total * cell


def box(half, center, theta=0.0):
    return {"half": half, "center": center, "theta": theta}


BIG = 4.0
TILT = math.radians(30.0)
STEEP = math.radians(60.0)

# name -> (solid kind, tool, expected solid count)
CASES = {
    # ---- cylinder (r=1, z in [0, 2], seam on the +x side)
    "cyl-side-segment-seam": ("cyl", box((BIG / 2, BIG, 2.0), (0.5 + BIG / 2, 0, 1.0)), 1),
    "cyl-side-segment-far": ("cyl", box((BIG / 2, BIG, 2.0), (-0.5 - BIG / 2, 0, 1.0)), 1),
    "cyl-side-segment-y": ("cyl", box((BIG, BIG / 2, 2.0), (0, 0.4 + BIG / 2, 1.0)), 1),
    "cyl-through-slab": ("cyl", box((BIG, 0.3, 2.0), (0, 0, 1.0)), 2),
    "cyl-cap-corner": ("cyl", box((BIG / 2, BIG, 0.5), (0.3 + BIG / 2, 0, 2.0)), 1),
    "cyl-tilted-through-center": ("cyl", box((BIG, BIG, BIG / 2), (0, 0, 1.0), TILT), 1),
    "cyl-steep-crosses-caps": ("cyl", box((BIG, BIG, BIG / 2), (0, 0, 1.0), STEEP), 1),
    "cyl-tangent-box": ("cyl", box((BIG / 2, BIG, 2.0), (1.0 + BIG / 2, 0, 1.0)), 1),
    "cyl-interior-pocket": ("cyl", box((0.3, 0.3, 0.3), (0.2, 0.1, 1.0)), 1),
    # ---- sphere (r=1)
    "sph-half-through-center": ("sph", box((BIG, BIG, BIG / 2), (0, 0, BIG / 2)), 1),
    "sph-cap-offset": ("sph", box((BIG, BIG, BIG / 2), (0, 0, 0.5 + BIG / 2)), 1),
    "sph-cap-near-pole": ("sph", box((BIG, BIG, BIG / 2), (0, 0, 0.9 + BIG / 2)), 1),
    "sph-cap-seam-side": ("sph", box((BIG / 2, BIG, BIG), (0.5 + BIG / 2, 0, 0)), 1),
    "sph-cap-far-side": ("sph", box((BIG / 2, BIG, BIG), (-0.5 - BIG / 2, 0, 0)), 1),
    "sph-box-corner": ("sph", box((1.0, 1.0, 1.0), (1.3, 1.3, 1.3)), 1),
    "sph-tilted-through-center": ("sph", box((BIG, BIG, BIG / 2), (0, 0, 0), TILT), 1),
    "sph-interior-pocket": ("sph", box((0.2, 0.2, 0.2), (0.1, 0.1, 0.1)), 1),
    # ---- cone (base radius 1 at z=0, apex at z=2)
    "cone-perpendicular": ("cone", box((BIG, BIG, BIG / 2), (0, 0, 1.0 + BIG / 2)), 1),
    "cone-parallel-hyperbola": ("cone", box((BIG / 2, BIG, BIG), (0.3 + BIG / 2, 0, 1.0)), 1),
    "cone-through-axis": ("cone", box((BIG / 2, BIG, BIG), (BIG / 2, 0, 1.0)), 1),
    "cone-oblique-ellipse": ("cone", box((BIG, BIG, BIG / 2), (0, 0, 0.9), math.radians(12)), 1),
    "cone-through-base-edge": ("cone", box((BIG, BIG, BIG / 2), (0, 0, 0.3), STEEP), 1),
    "cone-near-apex-cap": ("cone", box((BIG, BIG, BIG / 2), (0, 0, 1.8 + BIG / 2)), 1),
    "cone-interior-pocket": ("cone", box((0.15, 0.15, 0.15), (0.1, 0.0, 0.6)), 1),
}

# case name -> reason (the observed error).
KNOWN_FAILURES: dict = {
    "cyl-tilted-through-center": "mesh is empty",
    "cyl-steep-crosses-caps": "mesh is empty",
    "sph-half-through-center": "boolean: cut pcurve leaves its face uv domain",
    "sph-cap-offset": "boolean: cut pcurve leaves its face uv domain",
    "sph-cap-near-pole": "boolean: cut pcurve leaves its face uv domain",
    "sph-cap-seam-side": "open result (unmatched edge)",
    "sph-cap-far-side": "open result (unmatched edge)",
    "sph-tilted-through-center": "mesh is empty",
    "cone-parallel-hyperbola": "failed to triangulate face with holes",
    "cone-through-axis": "boolean: cut pcurve leaves its face uv domain",
    "cone-oblique-ellipse": "mesh is empty",
    "cone-through-base-edge": "mesh is empty",
}


def params():
    out = []
    for name in CASES:
        marks = []
        if name in KNOWN_FAILURES:
            marks.append(pytest.mark.xfail(reason=KNOWN_FAILURES[name], strict=False))
        out.append(pytest.param(name, marks=marks, id=name))
    return out


def test_tool_indicator_matches_node_bounds():
    """The numeric reference uses the same box placement as the node."""
    for theta in (0.0, TILT, -TILT):
        tool = box((0.5, 0.7, 0.3), (1.0, -2.0, 0.5), theta)
        node = tool_node(tool)
        v = np.asarray(node.mesh().vertices)
        # every vertex of the node lies on the boundary of the indicator box
        for p in v:
            inside = tool_indicator(tool, *(p + 0.0))
            grown = tool_indicator(
                {**tool, "half": tuple(h + 1e-6 for h in tool["half"])}, *p
            )
            assert bool(grown), p
            shrunk = tool_indicator(
                {**tool, "half": tuple(h - 1e-6 for h in tool["half"])}, *p
            )
            assert not bool(shrunk), p
            del inside
        assert node.mesh().volume() == pytest.approx(8 * 0.5 * 0.7 * 0.3, rel=1e-9)


@pytest.mark.parametrize("name", params())
def test_plane_tool_on_curved_solid(name):
    kind, tool, solids = CASES[name]
    result = js.difference(solid_node(kind), tool_node(tool))
    expected = expected_volume(kind, tool)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == solids
    assert mesh.volume() == pytest.approx(expected, rel=0.01)
