"""Curved-versus-curved booleans in generic (non-symmetric) positions.

Same approach as ``test_plane_curved.py``: the reference volume is the midpoint
integral of the exact indicator functions; the mesh must agree within 1% and be
watertight, manifold and have the expected solid count. Symmetric alignments that
put the section exactly through several face seams at once (two spheres of radius
5 and 3 centred on the x axis, say) are a separate known gap, see the notes.
"""

import math

import numpy as np
import pytest

import jefscad as js

# ----------------------------------------------------------------- shapes
# Each shape: (node, indicator(x, y, z), bounding box)


def sphere(r, c=(0.0, 0.0, 0.0)):
    node = js.sphere(radius=r).translate(*c)

    def ind(x, y, z):
        return (x - c[0]) ** 2 + (y - c[1]) ** 2 + (z - c[2]) ** 2 <= r * r

    box = tuple((c[i] - r, c[i] + r) for i in range(3))
    return node, ind, box


def cylinder_z(r, z0, z1, c=(0.0, 0.0)):
    node = js.cylinder(radius=r, height=z1 - z0).translate(c[0], c[1], z0)

    def ind(x, y, z):
        return ((x - c[0]) ** 2 + (y - c[1]) ** 2 <= r * r) & (z >= z0) & (z <= z1)

    return node, ind, ((c[0] - r, c[0] + r), (c[1] - r, c[1] + r), (z0, z1))


def cylinder_x(r, x0, x1, c=(0.0, 0.0)):
    """Axis along +x through (y, z) = c."""
    node = js.cylinder(radius=r, height=x1 - x0).rotate_y(math.pi / 2).translate(x0, c[0], c[1])

    def ind(x, y, z):
        return ((y - c[0]) ** 2 + (z - c[1]) ** 2 <= r * r) & (x >= x0) & (x <= x1)

    return node, ind, ((x0, x1), (c[0] - r, c[0] + r), (c[1] - r, c[1] + r))


def volume(op, a, b, n=200):
    boxes = [a[2], b[2]]
    lo = [min(bx[i][0] for bx in boxes) for i in range(3)]
    hi = [max(bx[i][1] for bx in boxes) for i in range(3)]
    xs, ys, zs = (lo[i] + (np.arange(n) + 0.5) * (hi[i] - lo[i]) / n for i in range(3))
    X, Y = np.meshgrid(xs, ys, indexing="ij")
    cell = (hi[0] - lo[0]) * (hi[1] - lo[1]) * (hi[2] - lo[2]) / n**3
    total = 0
    for z in zs:
        Z = np.full_like(X, z)
        ia, ib = a[1](X, Y, Z), b[1](X, Y, Z)
        keep = {"difference": ia & ~ib, "intersection": ia & ib, "union": ia | ib}[op]
        total += int(keep.sum())
    return total * cell


CASES = {
    "sphere-cap-cylinder": ("intersection", lambda: (sphere(1.0), cylinder_z(0.5, -1.5, 1.5)), 1),
    "sphere-minus-offset-hole": (
        "difference",
        lambda: (sphere(1.0), cylinder_z(0.3, -2.0, 2.0, (0.4, 0.1))),
        1,
    ),
    "sphere-minus-sphere": (
        "difference",
        lambda: (sphere(5.0), sphere(3.0, (3.7, 0.4, 0.3))),
        1,
    ),
    "sphere-lens": ("intersection", lambda: (sphere(8.0), sphere(4.0, (1.0, 2.5, 3.0))), 1),
    "cylinder-minus-parallel-cylinder": (
        "difference",
        lambda: (cylinder_z(1.0, 0.0, 2.0), cylinder_z(0.4, -1.0, 3.0, (0.8, 0.1))),
        1,
    ),
    "cylinder-minus-crossing-cylinder": (
        "difference",
        lambda: (cylinder_z(1.0, 0.0, 2.0), cylinder_x(0.5, -2.0, 2.0, (0.1, 1.0))),
        1,
    ),
    "sphere-minus-crossing-cylinder": (
        "difference",
        lambda: (sphere(1.0), cylinder_x(0.3, -2.0, 2.0, (0.2, 0.3))),
        1,
    ),
}

KNOWN_FAILURES: dict = {
    "cylinder-minus-parallel-cylinder": (
        "open result: after the tool's lateral/cap-plane arcs are added, the cap "
        "face's loop traverses two of them twice (dangling arcs; an edge with the "
        "wrong endpoint pair is reused)"
    ),
    "cylinder-minus-crossing-cylinder": (
        "pcurve inconsistent with its 3D curve at the seam crossing (pcurve v is 0 "
        "where the curve is at the tool's tangent height)"
    ),
    "sphere-minus-crossing-cylinder": "open result: edge with 3 coedges at the crossing of the sections",
}


def params():
    out = []
    for name in CASES:
        marks = []
        if name in KNOWN_FAILURES:
            marks.append(pytest.mark.xfail(reason=KNOWN_FAILURES[name], strict=False))
        out.append(pytest.param(name, marks=marks, id=name))
    return out


@pytest.mark.parametrize("name", params())
def test_curved_pair(name):
    op, build, solids = CASES[name]
    a, b = build()
    node = getattr(js, op)(a[0], b[0])
    expected = volume(op, a, b)
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == solids
    assert mesh.volume() == pytest.approx(expected, rel=0.01)
