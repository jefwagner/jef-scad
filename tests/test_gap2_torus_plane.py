"""Gap 2: a torus against a tilted plane.

Spec ``boolean-ops.md`` §3.2 ("Torus and coaxial revolved pairs"); the goal is
``notes/goal-2026-12-17-gap2-torus-plane.md``. A plane that is neither perpendicular to
a torus's axis nor contains it cuts it in a spiric section (one or two closed curves,
or a curve that crosses itself where the plane is tangent at a saddle point), traced
by the numeric marcher and written to STEP as an ``INTERSECTION_CURVE``.

Two kinds of torus face: a convex one (a ring torus, the outer and inner halves of a
circle revolved off its axis) and a concave one (a washer with a half-round groove cut
into its outer wall, so the torus face is the inner half of a tube and bends away from
the material). Each meets a box whose top face lies on the plane, so that the box is
the half space below the plane near the solid. The volume of a solid of revolution
below a plane is a 2D integral over its profile (``below``), the oracle for every op.

Each case checks the solid count, ``mesh()`` (watertight and manifold), and OCP's
read-back of the STEP file (valid, the same solid count, the volume) at three scales.
"""

import functools
import math

import pytest
from scipy.integrate import quad

import jef_scad as js

pytest.importorskip("OCP")
from ocp_support import is_valid, read_step  # noqa: E402

PI = math.pi
TAU = 2.0 * PI
SCALES = (1.0, 1e-3, 1e3)
# The relative volume bar: OCP integrates the faces bounded by an INTERSECTION_CURVE
# through its B-spline approximation (gap 5's bar is 1e-5 of the larger operand).
REL = 1e-5

# ------------------------------------------------------------------ the two kinds

# convex: a ring torus about z, centre radius 1, tube radius 0.4
BIG, SMALL = 1.0, 0.4
# concave: a washer r 0.3..1.2, z -0.5..0.5, with a half-round groove (radius 0.35,
# centred on the outer wall at z = 0) cut into its outer wall
W_IN, W_OUT, W_H, GROOVE = 0.3, 1.2, 0.5, 0.35


def ring_torus():
    path = (
        js.Path2D()
        .start_contour(BIG + SMALL, 0.0)
        .arc_to(BIG, 0.0, SMALL, 0.0, PI)
        .arc_to(BIG, 0.0, SMALL, PI, TAU)
        .close()
        .finish()
    )
    return js.revolve(path)


def grooved_washer():
    path = (
        js.Path2D()
        .start_contour(W_IN, -W_H)
        .line_to(W_OUT, -W_H)
        .line_to(W_OUT, -GROOVE)
        .arc_to(W_OUT, 0.0, GROOVE, 3 * PI / 2, PI / 2)
        .line_to(W_OUT, W_H)
        .line_to(W_IN, W_H)
        .close()
        .finish()
    )
    return js.revolve(path)


def ring_torus_slices(z):
    if abs(z) >= SMALL:
        return []
    s = math.sqrt(SMALL * SMALL - z * z)
    return [(BIG - s, BIG + s)]


def grooved_washer_slices(z):
    s = math.sqrt(GROOVE * GROOVE - z * z) if abs(z) < GROOVE else 0.0
    return [(W_IN, W_OUT - s)]


KINDS = {
    "convex": (ring_torus, ring_torus_slices, (-SMALL, SMALL), 2 * PI * PI * BIG * SMALL**2),
    "concave": (
        grooved_washer,
        grooved_washer_slices,
        (-W_H, W_H),
        PI * (W_OUT**2 - W_IN**2) * 2 * W_H
        - TAU * (PI * GROOVE**2 / 2) * (W_OUT - 4 * GROOVE / (3 * PI)),
    ),
}

# ------------------------------------------------------------------ the oracle


@functools.lru_cache(maxsize=None)
def below(slices, zrange, theta, d):
    """Volume of the solid of revolution about z below the plane n . p = d, where
    n = (0, -sin theta, cos theta). `slices(z)` gives its profile's r intervals at
    height z.

    At (r, z) the circle of radius r is below the plane where r a cos(u) < d - n_z z
    (a = sin theta, u measured from -y), an arc of length L(r, z); the volume is the
    integral of r L(r, z) over the profile."""
    a, nz = math.sin(theta), math.cos(theta)

    def arc(r, z):
        c = d - nz * z
        if a * r <= 0.0:
            return TAU if c > 0.0 else 0.0
        t = c / (a * r)
        if t >= 1.0:
            return TAU
        if t <= -1.0:
            return 0.0
        return TAU - 2.0 * math.acos(t)

    def at_height(z):
        c = d - nz * z
        total = 0.0
        for r0, r1 in slices(z):
            kink = abs(c) / a if a > 0.0 else None
            pts = [kink] if kink is not None and r0 < kink < r1 else None
            total += quad(lambda r: r * arc(r, z), r0, r1, points=pts, epsabs=1e-13, epsrel=1e-12, limit=200)[0]
        return total

    z0, z1 = zrange
    breaks = [z for z in (-GROOVE, GROOVE, -SMALL, SMALL) if z0 < z < z1]
    return quad(at_height, z0, z1, points=breaks or None, epsabs=1e-12, epsrel=1e-11, limit=400)[0]


# ------------------------------------------------------------------ the tool

TOOL = 4.0  # the box's side: it holds every point of both kinds within 2 of the origin


def half_space(theta, d):
    """A cube of side TOOL whose top face lies on n . p = d, n = (0, -sin theta, cos
    theta), centred on the foot of the origin's perpendicular: the half space below
    the plane near the origin."""
    n = (0.0, -math.sin(theta), math.cos(theta))
    return (
        js.cuboid(TOOL, TOOL, TOOL)
        .translate(-TOOL / 2, -TOOL / 2, -TOOL)
        .rotate_x(theta)
        .translate(n[0] * d, n[1] * d, n[2] * d)
    )


def apply(op, a, b):
    return {
        "union": lambda: js.union(a, b),
        "intersection": lambda: js.intersection(a, b),
        "a-b": lambda: js.difference(a, b),
        "b-a": lambda: js.difference(b, a),
    }[op]()


def expected_volume(op, v_solid, v_below):
    return {
        "intersection": v_below,
        "a-b": v_solid - v_below,
        "union": v_solid + TOOL**3 - v_below,
        "b-a": TOOL**3 - v_below,
    }[op]


def check(node, solids, volume, s, v_solid, tmp_path):
    """Solid count, mesh, and OCP's read-back; `volume` at unit scale."""
    assert node.num_solids() == solids
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    path = tmp_path / "r.step"
    node.export_step(str(path))
    shape, ocp_solids, ocp_volume = read_step(path)
    assert is_valid(shape)
    assert ocp_solids == solids
    assert ocp_volume == pytest.approx(volume * s**3, abs=REL * v_solid * s**3)


def run_case(kind, theta, d, op, solids, s, tmp_path):
    make, slices, zrange, v_solid = KINDS[kind]
    v_below = below(slices, zrange, theta, d)
    node = apply(op, make().scale(s, s, s), half_space(theta, d).scale(s, s, s))
    check(node, solids, expected_volume(op, v_solid, v_below), s, v_solid, tmp_path)


def test_the_oracle_matches_closed_forms():
    """below() against the slab integral (a plane perpendicular to the axis), a plane
    through the centre (half, by symmetry) and Pappus."""
    _, slices, zrange, v = KINDS["convex"]
    h = 0.15
    prim = lambda z: 0.5 * (z * math.sqrt(max(SMALL**2 - z * z, 0.0)) + SMALL**2 * math.asin(z / SMALL))  # noqa: E731
    assert below(slices, zrange, 0.0, h) == pytest.approx(4 * PI * BIG * (prim(h) - prim(-SMALL)), rel=1e-10)
    for kind in KINDS:
        _, slices, zrange, v = KINDS[kind]
        assert below(slices, zrange, 0.7, 0.0) == pytest.approx(v / 2, rel=1e-10)
        assert below(slices, zrange, 0.3, 5.0) == pytest.approx(v, rel=1e-10)


# --------------------------------------------- regression: the general tilted plane

# (kind, theta, d, solids of a-b): two closed curves (a gentle tilt near the centre),
# one closed curve (a steep plane through one side of the ring). The steep plane cuts
# the washer's rim off across the groove, in an upper and a lower lip: two solids.
GENERAL = {
    "convex-two-curves": ("convex", 0.25, 0.1, 1),
    "convex-one-curve": ("convex", 1.2, 0.9, 1),
    "concave-two-curves": ("concave", 0.25, 0.1, 1),
    "concave-one-curve": ("concave", 1.2, 0.95, 2),
}
OPS = ("union", "intersection", "a-b", "b-a")


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES, ids=lambda s: f"{s:g}")
@pytest.mark.parametrize("op", OPS)
@pytest.mark.parametrize("name", list(GENERAL))
def test_tilted_plane_against_a_torus(name, op, s, tmp_path):
    kind, theta, d, cut_off = GENERAL[name]
    run_case(kind, theta, d, op, cut_off if op == "a-b" else 1, s, tmp_path)



# ------------------------------------------------------- the special cases (decision 4)
#
# The ring torus against a plane where the section degenerates, each at three scales,
# with the box on either side of the plane. A section that is only contact gives no
# cut: an op whose result is that contact alone is empty, and the torus and a box
# touching it from outside stay two solids (R2: solids that touch share geometry, not
# topology).


def touching(theta):
    """The largest n . p over the ring torus, for n at angle theta to its axis."""
    return BIG * math.sin(theta) + SMALL


SPECIAL = {
    # The bitangent plane through the centre: the section is two Villarceau circles,
    # crossing at the plane's two points of tangency.
    "villarceau": (math.asin(SMALL / BIG), 0.0),
    # Perpendicular to the axis, tangent along the top parallel (radius R), where the
    # outer and inner halves meet.
    "top-parallel": (0.0, SMALL),
    # Parallel to the axis, tangent at a point of the outer equator (an elliptic
    # point, on the edge between the torus's two faces): contact only.
    "outer-equator": (PI / 2, BIG + SMALL),
    # Parallel to the axis, tangent at a point of the inner equator (a saddle): the
    # section is a figure eight crossing there.
    "inner-equator": (PI / 2, BIG - SMALL),
    # Tilted, tangent at one point of the outer half: contact only.
    "tilted-point": (0.6, touching(0.6)),
}
# Results of contact alone (no shared volume): empty.
CONTACT_ONLY = {"top-parallel", "outer-equator", "tilted-point"}


def special_solids(name, side, op):
    if name not in CONTACT_ONLY:
        return 1
    # below: the box holds the torus, touching it; above: the box touches it outside
    if side == "below":
        return 0 if op == "a-b" else 1
    return {"union": 2, "intersection": 0}.get(op, 1)


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES, ids=lambda s: f"{s:g}")
@pytest.mark.parametrize("op", OPS)
@pytest.mark.parametrize("side", ["below", "above"])
@pytest.mark.parametrize("name", list(SPECIAL))
def test_special_plane_against_a_torus(name, side, op, s, tmp_path):
    theta, d = SPECIAL[name]
    make, slices, zrange, v_solid = KINDS["convex"]
    v_below = below(slices, zrange, theta, d)
    if side == "below":
        tool = half_space(theta, d)
    else:
        tool = half_space(theta + PI, -d)
        v_below = v_solid - v_below
    node = apply(op, make().scale(s, s, s), tool.scale(s, s, s))
    solids = special_solids(name, side, op)
    volume = expected_volume(op, v_solid, v_below)
    if solids == 0:
        assert node.num_solids() == 0
        assert abs(volume) <= 1e-9 * v_solid
        return
    check(node, solids, volume, s, v_solid, tmp_path)


# The grid reads each cell's STEP file back but doesn't mesh it. A box minus a half
# torus (`rv-arc-off`, whose inner wall is a cylinder meshed as a strip) failed to
# mesh: the torus face's ear clipping took the strip's diagonal across the cylinder
# ("mesh edge has more than two incident faces").
GRID_MESH_CELLS = [
    f"box:{b}:{op}:{p}:{t}"
    for b in ("torus", "rv-arc-off")
    for op in OPS
    for p in ("cross", "overlap")
    for t in ("none", "rotate")
]


@pytest.mark.slow
@pytest.mark.parametrize("cell", GRID_MESH_CELLS)
def test_gap2_grid_cell_meshes(cell):
    import grid_cells as G

    a, b, op, placement, transform = cell.split(":")
    A, B = G.SHAPES[a], G.SHAPES[b]
    f = G.TRANSFORMS[transform][0]
    node = apply(op, f(A.build()), f(G.place(A, B, placement, B.build())))
    if node.num_solids() == 0:
        return
    mesh = node.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
