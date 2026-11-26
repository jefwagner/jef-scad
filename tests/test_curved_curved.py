"""Curved-against-curved booleans in the everyday configurations.

A ball with a hole, a bar with an off-axis bore, a bore beside a cone's axis,
spheres carved by spheres in symmetric positions. Reference volumes are midpoint
integrals of the exact indicator functions (as in ``test_curved_pairs.py``), so
they do not depend on the mesher; the mesh must agree within 1%, be watertight and
manifold, and have the expected solid count. Cases that still fail are ``xfail``
entries in ``KNOWN`` with the observed error; ``notes/run-status.md`` groups them
by root cause.
"""

import functools
import math

import numpy as np
import pytest

import jefscad as js
from test_probes import cone_z, cylinder_x, cylinder_z, integrate, sphere

PI = math.pi


def cylinder_y(r, y0, y1, c=(0.0, 0.0)):
    """Axis along +y through (x, z) = c."""
    node = js.cylinder(radius=r, height=y1 - y0).rotate_x(-PI / 2).translate(c[0], y0, c[1])

    def ind(x, y, z):
        return ((x - c[0]) ** 2 + (z - c[1]) ** 2 <= r * r) & (y >= y0) & (y <= y1)

    return node, ind, ((c[0] - r, c[0] + r), (y0, y1), (c[1] - r, c[1] + r))


def cylinder_axis(r, half, point, direction):
    """A cylinder of half-length ``half`` about ``point`` along ``direction``."""
    d = np.asarray(direction, float)
    d = d / np.linalg.norm(d)
    p = np.asarray(point, float)
    # js.cylinder stands on z in [0, h]: centre it, then rotate z onto d
    axis = np.cross([0.0, 0.0, 1.0], d)
    angle = math.acos(float(np.clip(d[2], -1.0, 1.0)))
    node = js.cylinder(radius=r, height=2 * half).translate(0.0, 0.0, -half)
    if np.linalg.norm(axis) > 1e-12:
        node = node.rotate(tuple(axis), angle)
    node = node.translate(*p)

    def ind(x, y, z):
        rel = np.stack([x - p[0], y - p[1], z - p[2]])
        along = d[0] * rel[0] + d[1] * rel[1] + d[2] * rel[2]
        rad2 = rel[0] ** 2 + rel[1] ** 2 + rel[2] ** 2 - along**2
        return (rad2 <= r * r) & (np.abs(along) <= half)

    reach = half + r
    return node, ind, tuple((p[i] - reach, p[i] + reach) for i in range(3))


def bar(r=1.0, z0=0.0, z1=2.0):
    return cylinder_z(r, z0, z1)


def _pair(op, a, b, solids=1):
    return lambda: (op, a(), b(), solids)


C40 = (0.5 * math.cos(math.radians(40)), 0.5 * math.sin(math.radians(40)))

CASES = {
    # ---- bar (r = 1, z in [0, 2]) with a parallel cylinder
    "bar-hole-inside": _pair("difference", bar, lambda: cylinder_z(0.3, -1.0, 3.0, (0.4, 0.1))),
    "bar-hole-off-axis-existing": _pair(
        "difference", bar, lambda: cylinder_z(0.4, -1.0, 3.0, (0.8, 0.1))
    ),
    "bar-hole-breaking-out": _pair(
        "difference", bar, lambda: cylinder_z(0.5, -1.0, 3.0, (0.9, 0.0))
    ),
    "bar-hole-rotated": _pair("difference", bar, lambda: cylinder_z(0.3, -1.0, 3.0, C40)),
    "bar-hole-other-radius": _pair(
        "difference", bar, lambda: cylinder_z(0.2, -1.0, 3.0, (0.6, 0.3))
    ),
    "bar-blind-hole-from-top": _pair(
        "difference", bar, lambda: cylinder_z(0.3, 1.0, 3.0, (0.4, 0.1))
    ),
    "bar-blind-hole-from-bottom": _pair(
        "difference", bar, lambda: cylinder_z(0.3, -1.0, 1.0, (0.4, 0.1))
    ),
    "bar-cavity": _pair("difference", bar, lambda: cylinder_z(0.3, 0.5, 1.5, (0.4, 0.1))),
    "bar-hole-intersection": _pair(
        "intersection", bar, lambda: cylinder_z(0.4, -1.0, 3.0, (0.8, 0.1))
    ),
    "bar-hole-union": _pair("union", bar, lambda: cylinder_z(0.4, -1.0, 3.0, (0.8, 0.1))),
    # ---- ball (r = 1) with a cylinder
    "ball-hole-x-centre": _pair(
        "difference", lambda: sphere(1.0), lambda: cylinder_x(0.3, -2.0, 2.0, (0.0, 0.0))
    ),
    "ball-hole-z-centre": _pair(
        "difference", lambda: sphere(1.0), lambda: cylinder_z(0.3, -2.0, 2.0, (0.0, 0.0))
    ),
    "ball-hole-x-offset": _pair(
        "difference", lambda: sphere(1.0), lambda: cylinder_x(0.3, -2.0, 2.0, (0.2, 0.35))
    ),
    "ball-hole-x-tangent-to-equator": _pair(
        # the loop touches the equator z = 0 (hemisphere boundary) at one point
        "difference", lambda: sphere(1.0), lambda: cylinder_x(0.3, -2.0, 2.0, (0.2, 0.3))
    ),
    "ball-hole-y-offset": _pair(
        "difference", lambda: sphere(1.0), lambda: cylinder_y(0.3, -2.0, 2.0, (0.2, 0.3))
    ),
    "ball-hole-z-offset": _pair(
        "difference", lambda: sphere(1.0), lambda: cylinder_z(0.3, -2.0, 2.0, (0.25, 0.35))
    ),
    "ball-hole-z-tangent-to-seam": _pair(
        # the loop touches the seam meridian y = 0 at one point
        "difference", lambda: sphere(1.0), lambda: cylinder_z(0.3, -2.0, 2.0, (0.2, 0.3))
    ),
    "ball-hole-oblique": _pair(
        "difference",
        lambda: sphere(1.0),
        lambda: cylinder_axis(0.25, 2.0, (0.1, 0.0, 0.1), (1.0, 1.0, 1.0)),
    ),
    "ball-blind-hole": _pair(
        "difference", lambda: sphere(1.0), lambda: cylinder_x(0.3, 0.0, 2.0, (0.2, 0.35))
    ),
    "ball-side-clip": _pair(
        "difference", lambda: sphere(1.0), lambda: cylinder_x(0.3, -2.0, 2.0, (0.0, 0.9))
    ),
    "ball-hole-intersection": _pair(
        "intersection", lambda: sphere(1.0), lambda: cylinder_x(0.3, -2.0, 2.0, (0.2, 0.35))
    ),
    "ball-hole-union": _pair(
        "union", lambda: sphere(1.0), lambda: cylinder_x(0.3, -2.0, 2.0, (0.2, 0.35))
    ),
    # ---- cone (base radius 1 at z = 0, apex at z = 2) with a cylinder
    "cone-bore-parallel-existing": _pair(
        "difference", lambda: cone_z(1.0, 2.0), lambda: cylinder_z(0.2, -1.0, 3.0, (0.3, 0.1))
    ),
    "cone-bore-low": _pair(
        "difference", lambda: cone_z(1.0, 2.0), lambda: cylinder_z(0.15, -1.0, 3.0, (0.5, 0.0))
    ),
    "cone-bore-near-axis": _pair(
        "difference", lambda: cone_z(1.0, 2.0), lambda: cylinder_z(0.1, -1.0, 3.0, (0.15, 0.05))
    ),
    "cone-bore-through-apex": _pair(
        # the tool's surface passes through the apex (offset equals the radius)
        "difference", lambda: cone_z(1.0, 2.0), lambda: cylinder_z(0.1, -1.0, 3.0, (0.1, 0.0))
    ),
    "cone-bore-beside-apex": _pair(
        # the tool misses the axis by 2% of the cone's height: the loop hugs the apex
        "difference", lambda: cone_z(1.0, 2.0), lambda: cylinder_z(0.1, -1.0, 3.0, (0.12, 0.0))
    ),
    "cone-blind-bore": _pair(
        "difference", lambda: cone_z(1.0, 2.0), lambda: cylinder_z(0.15, -1.0, 0.8, (0.4, 0.1))
    ),
    "cone-cross-bore-control": _pair(
        "difference", lambda: cone_z(1.0, 2.0), lambda: cylinder_x(0.2, -1.5, 1.5, (0.1, 0.7))
    ),
    "cone-apex-clip": _pair(
        "difference", lambda: cone_z(1.0, 2.0), lambda: cylinder_x(0.15, -1.5, 1.5, (0.0, 1.8))
    ),
    # ---- sphere with a sphere
    "spheres-5-3-on-axis": _pair(
        "difference", lambda: sphere(5.0), lambda: sphere(3.0, (4.0, 0.0, 0.0))
    ),
    "spheres-5-3-diagonal": _pair(
        "difference", lambda: sphere(5.0), lambda: sphere(3.0, (2.5, 2.5, 2.5))
    ),
    "spheres-equal-on-axis": _pair(
        "difference", lambda: sphere(2.0), lambda: sphere(2.0, (2.0, 0.0, 0.0))
    ),
    "spheres-equal-diagonal": _pair(
        "difference", lambda: sphere(2.0), lambda: sphere(2.0, (1.5, 1.5, 1.5))
    ),
    "spheres-5-3-on-axis-union": _pair(
        "union", lambda: sphere(5.0), lambda: sphere(3.0, (4.0, 0.0, 0.0))
    ),
    "spheres-5-3-on-axis-intersection": _pair(
        "intersection", lambda: sphere(5.0), lambda: sphere(3.0, (4.0, 0.0, 0.0))
    ),
    "spheres-5-3-generic-control": _pair(
        "difference", lambda: sphere(5.0), lambda: sphere(3.0, (3.7, 0.4, 0.3))
    ),
    "ball-offset-z-hole-control": _pair(
        "difference", lambda: sphere(1.0), lambda: cylinder_z(0.3, -2.0, 2.0, (0.4, 0.1))
    ),
}

_TANGENT_SEAM = (
    "RuntimeError: open result: the section loop is tangent to the sphere's equator / seam "
    "meridian (one point of contact between the section and a face boundary): several nodes "
    "coincide (Step 4)"
)
_APEX = (
    "RuntimeError: open result: the tool's surface passes through or within a few percent of "
    "the cone's apex; a wall piece around the apex is classified wrongly (apex is a singular uv point)"
)
KNOWN: dict = {
    "ball-hole-x-tangent-to-equator": _TANGENT_SEAM,
    "ball-hole-z-tangent-to-seam": _TANGENT_SEAM,
    "cone-bore-through-apex": _APEX,
    "cone-bore-beside-apex": _APEX,
}


SCALES = (1.0, 1e-3, 1e3)
# (case, scale) -> reason, for scaled variants that fail although the unit-scale case passes.
KNOWN_SCALED: dict = {}


@functools.lru_cache(maxsize=None)
def reference_volume(name):
    op, a, b, _ = CASES[name]()
    return integrate(op, a, b, n=220)


def _params():
    out = []
    for name in CASES:
        for s in SCALES:
            marks = []
            reason = KNOWN.get(name) or KNOWN_SCALED.get((name, s))
            if reason:
                marks.append(pytest.mark.xfail(reason=reason, strict=False))
            out.append(pytest.param(name, s, marks=marks, id=name if s == 1.0 else f"{name}-{s:g}"))
    return out


@pytest.mark.parametrize("name,s", _params())
def test_curved_curved(name, s):
    op, a, b, solids = CASES[name]()
    node = getattr(js, op)(a[0].scale(s, s, s), b[0].scale(s, s, s))
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == solids
    assert mesh.volume() / s**3 == pytest.approx(reference_volume(name), rel=0.01)


# --------------------------------------------------------- end to end

FONT = "tests/data/DejaVuSans.ttf"


@pytest.mark.parametrize("s", [1.0, 1e-3, 1e3])
def test_ball_with_a_drilled_hole_and_a_flat(s):
    """A ball drilled through off-centre, with a flat cut on top."""
    ball, ball_ind, ball_box = sphere(1.0)
    hole, hole_ind, hole_box = cylinder_x(0.3, -2.0, 2.0, (0.2, 0.35))
    flat = js.cuboid(4.0, 4.0, 2.0).translate(-2.0, -2.0, 0.8)

    def flat_ind(x, y, z):
        return z >= 0.8

    result = js.difference(
        js.difference(ball.scale(s, s, s), hole.scale(s, s, s)), flat.scale(s, s, s)
    )
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    n = 200
    (x0, x1), (y0, y1), (z0, z1) = ball_box
    xs, ys, zs = (lo + (np.arange(n) + 0.5) * (hi - lo) / n for lo, hi in ball_box)
    X, Y = np.meshgrid(xs, ys, indexing="ij")
    count = 0
    for z in zs:
        Z = np.full_like(X, z)
        count += int((ball_ind(X, Y, Z) & ~hole_ind(X, Y, Z) & ~flat_ind(X, Y, Z)).sum())
    expected = count * (x1 - x0) * (y1 - y0) * (z1 - z0) / n**3
    assert mesh.volume() / s**3 == pytest.approx(expected, rel=0.01)


@pytest.mark.parametrize("s", [1.0, 1e-3, 1e3])
def test_round_bar_with_an_off_axis_bore_and_a_label_on_a_flat(s):
    """A bar with a flat milled on one side, an off-axis bore, and a label engraved
    into the flat."""
    from jefscad import dice

    bar_node, _, _ = bar()
    flat_cut = js.cuboid(2.0, 4.0, 4.0).translate(0.7, -2.0, -1.0)  # leaves a flat at x = 0.7
    bore = cylinder_z(0.15, -1.0, 3.0, (-0.3, 0.1))[0]
    part = js.difference(
        js.difference(bar_node.scale(s, s, s), flat_cut.scale(s, s, s)), bore.scale(s, s, s)
    )
    flat = next(
        f
        for f in part.faces()
        if all(abs(a - b) < 1e-9 for a, b in zip(f["normal"], (1.0, 0.0, 0.0)))
    )
    label = js.font_text(FONT, "A", target_size=0.5 * s, margin=0.1)
    depth = 0.05 * s
    result = dice.engrave_on_face(part, flat, label, depth=depth)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    assert (part.mesh().volume() - mesh.volume()) == pytest.approx(label.area() * depth, rel=0.03)
