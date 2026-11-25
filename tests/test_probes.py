"""Probes for the cells of ``notes/coverage/`` that were marked unverified.

Each probe asserts the *desired* behaviour; the ones that fail today are
``xfail`` with the observed error (``KNOWN`` below) and a one-line diagnosis.
Reference volumes are analytic where easy and otherwise the midpoint integral
of the exact indicator functions (as in ``test_curved_pairs.py``), so they do
not depend on the mesher. Tolerance: the 1% curved-mesh tolerance.
"""

import math

import numpy as np
import pytest

import jefscad as js

PI = math.pi

# ---------------------------------------------------------------- helpers


def check(node, volume, solids=1, rel=0.01):
    if solids == 0:
        assert node.num_solids() == 0
        return
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == solids
    assert mesh.volume() == pytest.approx(volume, rel=rel)


def integrate(op, a, b, n=180):
    """Midpoint integral of op(indicator_a, indicator_b) over the joint box."""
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


def sphere(r, c=(0.0, 0.0, 0.0)):
    node = js.sphere(radius=r).translate(*c)

    def ind(x, y, z):
        return (x - c[0]) ** 2 + (y - c[1]) ** 2 + (z - c[2]) ** 2 <= r * r

    return node, ind, tuple((c[i] - r, c[i] + r) for i in range(3))


def cylinder_z(r, z0, z1, c=(0.0, 0.0)):
    node = js.cylinder(radius=r, height=z1 - z0).translate(c[0], c[1], z0)

    def ind(x, y, z):
        return ((x - c[0]) ** 2 + (y - c[1]) ** 2 <= r * r) & (z >= z0) & (z <= z1)

    return node, ind, ((c[0] - r, c[0] + r), (c[1] - r, c[1] + r), (z0, z1))


def cylinder_x(r, x0, x1, c=(0.0, 0.0)):
    node = js.cylinder(radius=r, height=x1 - x0).rotate_y(PI / 2).translate(x0, c[0], c[1])

    def ind(x, y, z):
        return ((y - c[0]) ** 2 + (z - c[1]) ** 2 <= r * r) & (x >= x0) & (x <= x1)

    return node, ind, ((x0, x1), (c[0] - r, c[0] + r), (c[1] - r, c[1] + r))


def cone_z(r, h, c=(0.0, 0.0, 0.0), flip=False):
    """Base radius ``r`` at z=c[2], apex at z=c[2]+h (``flip``: apex down, base at
    z=c[2]+h)."""
    node = js.cone(radius=r, height=h)
    if flip:
        node = node.rotate_x(PI).translate(c[0], c[1], c[2] + h)
    else:
        node = node.translate(*c)

    def ind(x, y, z):
        rr = np.sqrt((x - c[0]) ** 2 + (y - c[1]) ** 2)
        t = (z - c[2]) / h
        if flip:
            t = 1.0 - t
        return (t >= 0.0) & (t <= 1.0) & (rr <= r * (1.0 - t))

    return node, ind, ((c[0] - r, c[0] + r), (c[1] - r, c[1] + r), (c[2], c[2] + h))


def cube(lo, hi):
    node = js.cuboid(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]).translate(*lo)

    def ind(x, y, z):
        return (
            (x >= lo[0]) & (x <= hi[0]) & (y >= lo[1]) & (y <= hi[1]) & (z >= lo[2]) & (z <= hi[2])
        )

    return node, ind, tuple((lo[i], hi[i]) for i in range(3))


def square_path(h=1.0):
    return (
        js.Path2D()
        .start_contour(-h, -h)
        .line_to(h, -h)
        .line_to(h, h)
        .line_to(-h, h)
        .close()
        .finish()
    )


def pyramid_shape(h=1.0, height=2.0, c=(0.0, 0.0, 0.0)):
    """Square pyramid, base half-width ``h`` at z=c[2], apex at z=c[2]+height."""
    node = js.pyramid(square_path(h), height).translate(*c)

    def ind(x, y, z):
        t = (z - c[2]) / height
        w = h * (1.0 - t)
        return (t >= 0.0) & (t <= 1.0) & (np.abs(x - c[0]) <= w) & (np.abs(y - c[1]) <= w)

    return node, ind, ((c[0] - h, c[0] + h), (c[1] - h, c[1] + h), (c[2], c[2] + height))


# --------------------------------------------------------- arc profiles
# Cells P-AR-EX. Arc segments run counter-clockwise from start to end angle.


def stadium_path(length=2.0, r=0.5):
    return (
        js.Path2D()
        .start_contour(0, -r)
        .line_to(length, -r)
        .arc_to(length, 0, r, -PI / 2, PI / 2)
        .line_to(0, r)
        .arc_to(0, 0, r, PI / 2, 3 * PI / 2)
        .close()
        .finish()
    )


def d_path(r=1.0):
    return js.Path2D().start_contour(0, -r).arc_to(0, 0, r, -PI / 2, PI / 2).close().finish()


def circle2_path(r=1.0):
    return (
        js.Path2D()
        .start_contour(r, 0)
        .arc_to(0, 0, r, 0, PI)
        .arc_to(0, 0, r, PI, 2 * PI)
        .close()
        .finish()
    )


def arc_annulus_path():
    """Outer circle (ccw, two arcs) with an inner circle (cw, two arcs)."""
    return (
        js.Path2D()
        .start_contour(2, 0)
        .arc_to(0, 0, 2, 0, PI)
        .arc_to(0, 0, 2, PI, 2 * PI)
        .close()
        .start_contour(1, 0)
        .arc_to(0, 0, 1, 2 * PI, PI)
        .arc_to(0, 0, 1, PI, 0)
        .close()
        .finish()
    )


ARC_BUILDS = {
    "stadium": (lambda: js.extrude(stadium_path(), 1.0), 2.0 * 1.0 + PI * 0.25),
    "d-shape": (lambda: js.extrude(d_path(), 1.0), PI / 2),
    "circle-two-arcs": (lambda: js.extrude(circle2_path(), 1.0), PI),
    "arc-annulus": (lambda: js.extrude(arc_annulus_path(), 1.0), PI * 3.0),
    "stadium-rotated": (
        lambda: js.extrude(stadium_path(), 1.0).rotate_x(0.3).translate(1, 2, 3),
        2.0 + PI * 0.25,
    ),
    "stadium-scaled": (lambda: js.extrude(stadium_path(), 1.0).scale(2.0), 8.0 * (2.0 + PI * 0.25)),
}

# ------------------------------------------------------- other probes
# Each case: name -> (builder returning (node, expected volume, solids)).


def _pair(op, a, b, solids=1):  # noqa: D103
    return getattr(js, op)(a[0], b[0]), integrate(op, a, b), solids


def _pyr_minus_cube():
    # the slab removes the part of the pyramid between z=0.5 and 1.5 that lies
    # inside the cube; the apex above z=1.5 is cut loose: two solids
    return _pair("difference", pyramid_shape(), cube((-0.5, -0.5, 0.5), (0.5, 0.5, 1.5)), 2)


def _pyr_minus_offcenter_cube():
    return _pair("difference", pyramid_shape(), cube((-0.4, -0.3, 0.5), (0.6, 0.7, 1.5)), 2)


PROBES = {
    # ---- pyramid (cells 02 pyramid)
    "pyramid-volume": lambda: (pyramid_shape()[0], 8.0 / 3.0, 1),
    "pyramid-rotated": (
        lambda: (js.pyramid(square_path(), 2.0).rotate_x(0.4).translate(1, 1, 1), 8.0 / 3.0, 1)
    ),
    "cube-minus-pyramid": lambda: _pair(
        "difference", cube((-2, -2, -1), (2, 2, 3)), pyramid_shape(c=(0, 0, 1.0))
    ),
    "pyramid-minus-cube": _pyr_minus_cube,
    "pyramid-minus-offcenter-cube": _pyr_minus_offcenter_cube,
    # ---- plane tangent to a sphere (S-PL-SP-T)
    "plane-tangent-sphere-above": lambda: (
        js.difference(sphere(1.0)[0], cube((-1, -1, 1.0), (1, 1, 2.0))[0]),
        4.0 / 3.0 * PI,
        1,
    ),
    "plane-tangent-sphere-below": lambda: (
        js.difference(sphere(1.0)[0], cube((-1, -1, -3.0), (1, 1, -1.0))[0]),
        4.0 / 3.0 * PI,
        1,
    ),
    "plane-tangent-sphere-union": lambda: (
        js.union(sphere(1.0)[0], cube((-1, -1, 1.0), (1, 1, 2.0))[0]),
        4.0 / 3.0 * PI + 4.0,
        2,  # point contact only: two components
    ),
    # ---- cone with other curved surfaces (S-CO-*)
    "cone-minus-cylinder-z": lambda: _pair(
        "difference", cone_z(1.0, 2.0), cylinder_z(0.2, -0.5, 2.5, (0.3, 0.1))
    ),
    "cone-minus-cylinder-x": lambda: _pair(
        "difference", cone_z(1.0, 2.0), cylinder_x(0.2, -1.5, 1.5, (0.1, 0.7))
    ),
    "cone-minus-sphere": lambda: _pair(
        "difference", cone_z(1.0, 2.0), sphere(0.5, (0.3, 0.1, 0.8))
    ),
    "sphere-minus-cone": lambda: _pair(
        "difference", sphere(1.0), cone_z(0.6, 1.5, (0.1, 0.1, -0.2))
    ),
    "cone-minus-cone": lambda: _pair(
        "difference", cone_z(1.0, 2.0), cone_z(0.5, 1.0, (0.3, 0.1, 0.2))
    ),
    "cone-meets-inverted-cone": lambda: _pair(
        "intersection", cone_z(1.0, 2.0), cone_z(1.0, 2.0, (0.2, 0.1, 0.0), flip=True)
    ),
    # ---- tangent curved pairs (S-*-T, X-TANG-CC)
    "sphere-in-sphere-internal-tangent": lambda: _pair(
        "difference", sphere(2.0), sphere(1.0, (1.0, 0.0, 0.0))
    ),
    "cylinder-in-cylinder-internal-tangent": lambda: _pair(
        "difference", cylinder_z(2.0, 0.0, 2.0), cylinder_z(1.0, -0.5, 2.5, (1.0, 0.0))
    ),
    "spheres-external-tangent-union": lambda: (
        js.union(sphere(1.0)[0], sphere(1.0, (2.0, 0.0, 0.0))[0]),
        2 * 4.0 / 3.0 * PI,
        2,
    ),
    "cylinders-external-tangent-union": lambda: (
        js.union(cylinder_z(1.0, 0.0, 2.0)[0], cylinder_z(1.0, 0.0, 2.0, (2.0, 0.0))[0]),
        2 * 2.0 * PI,
        2,
    ),
    # ---- coincident curved surfaces (X-COCY)
    "cylinder-minus-identical": lambda: (
        js.difference(cylinder_z(1.0, 0.0, 2.0)[0], cylinder_z(1.0, 0.0, 2.0)[0]),
        0.0,
        0,
    ),
    "cylinder-minus-same-radius-longer": lambda: (
        js.difference(cylinder_z(1.0, 0.0, 2.0)[0], cylinder_z(1.0, -1.0, 3.0)[0]),
        0.0,
        0,
    ),
    "cylinder-minus-same-radius-middle": lambda: (
        js.difference(cylinder_z(1.0, 0.0, 2.0)[0], cylinder_z(1.0, 0.5, 1.5)[0]),
        PI,
        2,
    ),
    "cylinders-stacked-union": lambda: (
        js.union(cylinder_z(1.0, 0.0, 2.0)[0], cylinder_z(1.0, 2.0, 4.0)[0]),
        4.0 * PI,
        1,
    ),
    "sphere-minus-identical": lambda: (
        js.difference(sphere(1.0)[0], sphere(1.0)[0]),
        0.0,
        0,
    ),
    "sphere-union-identical": lambda: (
        js.union(sphere(1.0)[0], sphere(1.0)[0]),
        4.0 / 3.0 * PI,
        1,
    ),
    "sphere-intersect-identical": lambda: (
        js.intersection(sphere(1.0)[0], sphere(1.0)[0]),
        4.0 / 3.0 * PI,
        1,
    ),
    "cone-minus-identical": lambda: (
        js.difference(cone_z(1.0, 2.0)[0], cone_z(1.0, 2.0)[0]),
        0.0,
        0,
    ),
    # ---- hull transforms
    "hull-nonuniform-scale": lambda: (
        js.convex_hull([(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)]).scale(2, 1, 3),
        1.0,
        1,
    ),
    "hull-rotate-then-scale": lambda: (
        js.convex_hull([(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)]).rotate_z(0.5).scale(2, 1, 3),
        1.0,
        1,
    ),
    "hull-reflected": lambda: (
        js.convex_hull([(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)]).scale(-1, 1, 1),
        1.0 / 6.0,
        1,
    ),
}

# name -> observed error / diagnosis for the probes that fail today.
_ARC_PCURVE = (
    "arc-profile extrusion does not build: a cap's pcurve is inconsistent with its 3D "
    "curve (the mirrored arc on the top cap runs on the wrong side; `Curve2::Arc` cannot "
    "express the t -> -t reparameterisation, see design-decisions.md). Step 2."
)
_CLASSIFY = (
    "RuntimeError: classification sample lies on the other solid's boundary: coincident "
    "(or internally tangent) curved surfaces put every sample on the other solid's boundary"
)
KNOWN: dict = {
    "stadium": _ARC_PCURVE,
    "d-shape": _ARC_PCURVE,
    "circle-two-arcs": _ARC_PCURVE,
    "arc-annulus": _ARC_PCURVE,
    "stadium-rotated": _ARC_PCURVE,
    "stadium-scaled": _ARC_PCURVE,
    "pyramid-minus-cube": (
        "RuntimeError: classification sample lies on the other solid's boundary "
        "(the symmetric cube meets the pyramid faces along coincident diagonals)"
    ),
    "cone-minus-cylinder-z": (
        "RuntimeError: open result: edge has 3 coedges (cone seam meets the crossing "
        "section: same defect as sphere-minus-crossing-cylinder)"
    ),
    "cone-minus-cylinder-x": (
        "RuntimeError: coedge pcurve is inconsistent with its 3D curve (face on a cone, "
        "section crossing the cone seam/apex region: same family as "
        "cylinder-minus-crossing-cylinder)"
    ),
    "cylinder-in-cylinder-internal-tangent": _CLASSIFY,
    "cylinders-external-tangent-union": (
        "RuntimeError: open result: edge has 1 coedge (tangent contact line is "
        "a seam-aligned degenerate section)"
    ),
    "cylinder-minus-identical": _CLASSIFY,
    "cylinder-minus-same-radius-longer": _CLASSIFY,
    "cylinder-minus-same-radius-middle": _CLASSIFY,
    "cylinders-stacked-union": (
        "ValueError: boolean: coincident faces in union/intersection are not implemented "
        "(equal circular caps; the coplanar-group pass handles straight outlines only)"
    ),
    "sphere-minus-identical": _CLASSIFY,
    "sphere-union-identical": _CLASSIFY,
    "sphere-intersect-identical": _CLASSIFY,
    "cone-minus-identical": _CLASSIFY,
}


def _params(table):
    out = []
    for name in table:
        marks = []
        if name in KNOWN:
            marks.append(pytest.mark.xfail(reason=KNOWN[name], strict=False))
        out.append(pytest.param(name, marks=marks, id=name))
    return out


@pytest.mark.parametrize("name", _params(ARC_BUILDS))
def test_arc_profile_extrusion_builds(name):
    build, volume = ARC_BUILDS[name]
    check(build(), volume)


@pytest.mark.parametrize("name", _params(PROBES))
def test_probe(name):
    node, volume, solids = PROBES[name]()
    check(node, volume, solids)
