"""A box whose corners lie on a sphere, and whose edges are tangent to the section there.

`cuboid(1, 1, 1)` has corners on the unit sphere at (1, 0, 0), (0, 1, 0) and (0, 0, 1), which
are also vertices of the sphere. Several causes made booleans of the pair fail:

- each such point was two vertices, one per operand, and a cut ending there connected to
  only one operand's edges (`difference(sphere(1), cuboid(1, 2, 3))` has just this one);
- a section circle ending tangent to the box's edge had its end off by the square root of
  roundoff (`cuboid(0.6, 1, 0.8)`, where no face is tangent to the sphere, has this one);
- for some rotations, a cut's end at the sphere's pole wasn't recognised as the pole;
- away from the origin, the result could be dropped as a void, without an error.

Neither a corner on the sphere away from its vertices nor a tangent face alone ever failed.
"""

import math
import random

import pytest

import jef_scad as js

PI = math.pi
SPHERE = 4 / 3 * PI
OPS = ["union", "intersection", "a-b", "b-a"]
# (axis, angle): none; the grid's; one that moves the box's corners off every axis
ROTATIONS = {"plain": None, "rotated": ((1, 2, 3), 0.7), "oblique": ((-3, 1, 0.5), 2.1)}


def _run(op, a, b):
    if op == "a-b":
        return js.difference(a, b)
    if op == "b-a":
        return js.difference(b, a)
    return getattr(js, op)(a, b)


def _expected(op, va, vb, common):
    return {"union": va + vb - common, "intersection": common, "a-b": va - common, "b-a": vb - common}[op]


def _octant_box_volume(x, y, z):
    """The volume of the unit ball inside the box (0, 0, 0)..(x, y, z), integrated in z."""

    def disc_in_rectangle(r2):
        if r2 <= 0:
            return 0.0
        r = math.sqrt(r2)
        if x * x + y * y <= r2:
            return x * y
        # the area under y = min(y, sqrt(r^2 - s^2)) for s in 0..min(x, r)
        hi = min(x, r)
        lo = math.sqrt(r2 - y * y) if r > y else 0.0

        def under(s):
            return 0.5 * (s * math.sqrt(max(r2 - s * s, 0.0)) + r2 * math.asin(min(s / r, 1.0)))

        return y * lo + under(hi) - under(lo)

    # split where the disc's shape changes, substituting so that the ends are smooth
    top = min(z, 1.0)
    breaks = {0.0, top}
    for c in (1 - x * x, 1 - y * y, 1 - x * x - y * y):
        if 0 < c < top * top:
            breaks.add(math.sqrt(c))
    ks = sorted(breaks)
    total, n = 0.0, 400
    for z0, z1 in zip(ks, ks[1:]):
        for i in range(n + 1):  # Simpson in t, z = z0 + (z1 - z0) (1 - cos(pi t)) / 2
            t = i / n
            weight = (1 if i in (0, n) else 4 if i % 2 else 2) / (3 * n)
            zz = z0 + (z1 - z0) * (1 - math.cos(PI * t)) / 2
            total += weight * disc_in_rectangle(1 - zz * zz) * (z1 - z0) * PI * math.sin(PI * t) / 2
    return total


def _check(node, volume, size, tmp_path):
    pytest.importorskip("OCP")
    from ocp_support import is_valid, read_step

    assert node.num_solids() == 1
    mesh = node.mesh(linear_deflection=1e-3 * size)
    assert mesh.is_watertight() and mesh.is_manifold()
    assert mesh.signed_volume() == pytest.approx(volume, rel=5e-3)
    path = tmp_path / "part.step"
    node.export_step(path)
    shape, solids, ocp_volume = read_step(path)
    assert is_valid(shape) and solids == 1
    assert ocp_volume == pytest.approx(volume, rel=1e-6)


@pytest.mark.slow
@pytest.mark.parametrize("scale", [1e-3, 1.0, 1e3])
@pytest.mark.parametrize("rotation", ROTATIONS)
@pytest.mark.parametrize("op", OPS)
def test_unit_sphere_and_unit_box(tmp_path, op, rotation, scale):
    a, b = js.sphere(1), js.cuboid(1, 1, 1)
    if ROTATIONS[rotation]:
        a, b = (n.rotate(*ROTATIONS[rotation]) for n in (a, b))
    if scale != 1:
        a, b = a.scale(scale), b.scale(scale)
    volume = _expected(op, SPHERE, 1.0, PI / 6) * scale**3
    _check(_run(op, a, b), volume, scale, tmp_path)


@pytest.mark.slow
@pytest.mark.parametrize("scale", [1e-3, 1e3])
@pytest.mark.parametrize("op", OPS)
def test_built_at_that_size(tmp_path, op, scale):
    a, b = js.sphere(scale), js.cuboid(scale, scale, scale)
    _check(_run(op, a, b), _expected(op, SPHERE, 1.0, PI / 6) * scale**3, scale, tmp_path)


@pytest.mark.slow
@pytest.mark.parametrize("op", OPS)
@pytest.mark.parametrize("box", [(1, 2, 3), (1, 1, 2), (0.6, 1, 0.8), (0.6, 0.8, 1), (1, 0.6, 0.8)])
def test_other_boxes_with_corners_on_the_sphere(tmp_path, box, op):
    volume = _expected(op, SPHERE, math.prod(box), _octant_box_volume(*box))
    _check(_run(op, js.sphere(1), js.cuboid(*box)), volume, 1.0, tmp_path)


def test_unit_sphere_minus_unit_box(tmp_path):
    _check(js.difference(js.sphere(1), js.cuboid(1, 1, 1)), SPHERE - PI / 6, 1.0, tmp_path)


@pytest.mark.parametrize("move", [(0, 0, 0), (10, 10, 10), (-10, -10, -10), (300, -200, 50)])
def test_a_sphere_octant_is_not_lost_away_from_the_origin(move):
    """The sign of a shell's volume was estimated from the world origin with one point per
    face; far from it a small curved solid could come out negative, and was dropped as a void
    without an error."""
    a, b = js.sphere(1).translate(*move), js.cuboid(2, 2, 2).translate(*move)
    node = js.intersection(a, b)
    assert node.num_solids() == 1
    assert node.mesh().signed_volume() == pytest.approx(PI / 6, rel=1e-2)


@pytest.mark.slow
@pytest.mark.parametrize("seed", range(20))
def test_random_placements_of_the_pair(seed):
    rng = random.Random(seed)
    axis, angle = [rng.gauss(0, 1) for _ in range(3)], rng.uniform(0, 2 * PI)
    size = 10 ** rng.uniform(-3, 3)
    move = [rng.uniform(-5, 5) * size for _ in range(3)]
    a, b = (
        n.rotate(tuple(axis), angle).scale(size).translate(*move)
        for n in (js.sphere(1), js.cuboid(1, 1, 1))
    )
    for op in OPS:
        node = _run(op, a, b)
        assert node.num_solids() == 1, op
        mesh = node.mesh()
        assert mesh.is_watertight(), op
        assert mesh.signed_volume() / size**3 == pytest.approx(_expected(op, SPHERE, 1.0, PI / 6), rel=2e-2)


@pytest.mark.parametrize("op, solids, volume", [("union", 2, 2 * PI + 1), ("a-b", 1, 2 * PI)])
def test_a_box_standing_on_a_cylinders_seam(op, solids, volume):
    """The box's edge lies on the cylinder's seam, and welding the two must leave the seam
    at u = 2 pi on the cylinder's second half."""
    node = _run(op, js.cylinder(1, 2), js.cuboid(1, 1, 1).translate(1, 0, 0))
    assert node.num_solids() == solids
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.signed_volume() == pytest.approx(volume, rel=1e-2)


def test_the_integral_used_above():
    assert _octant_box_volume(1, 1, 1) == pytest.approx(PI / 6, rel=1e-8)
    assert _octant_box_volume(0.5, 0.5, 0.5) == pytest.approx(0.125, rel=1e-8)
