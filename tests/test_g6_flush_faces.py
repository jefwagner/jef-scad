"""Order item 10c: G-6, flush and stacked faces with curved outlines, one test per cause.

The goal is ``notes/goal-2026-12-19-g6-flush-faces.md``; ``notes/g6-causes.md`` names
each cause, its cells and its minimal case. Every case is that minimal case at three
scales, and checks the solid count, ``mesh()`` (watertight, manifold, outward, the
volume within 1%) and OCP's read-back of the STEP file (valid, the solid count, the
volume against a closed form).
"""

import math

import pytest

import jef_scad as js

pytest.importorskip("OCP")

import grid_cells as G  # noqa: E402
from ocp_support import is_valid, read_step  # noqa: E402

PI = math.pi
SCALES = (1e-3, 1.0, 1e3)
REL = 1e-6  # the shapes here are exact: planes, cylinders, Bézier extrusions


def check(node, solids, volume, s, tmp_path):
    """Solid count, mesh (watertight, manifold, outward, within 1%), OCP's read-back."""
    assert node.num_solids() == solids
    if solids == 0:
        return
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert mesh.volume() > 0.0, "the mesh is inward"
    assert mesh.volume() == pytest.approx(volume * s**3, rel=1e-2)
    path = tmp_path / "r.step"
    node.export_step(str(path))
    shape, ocp_solids, ocp_vol = read_step(path)
    assert is_valid(shape)
    assert ocp_solids == solids
    assert ocp_vol == pytest.approx(volume * s**3, rel=REL)


def scaled(node, s):
    return node.scale(s, s, s) if s != 1.0 else node


OPS = {
    "union": js.union,
    "intersection": js.intersection,
    "difference": js.difference,
}


def scaled_op(op, a, b, s):
    return OPS[op](scaled(a, s), scaled(b, s))


def expected(op, va, vb, common):
    return {"union": va + vb - common, "intersection": common, "difference": va - common}[op]


# ------------------------------------------------- cause 1: coplanar rims crossing

# Two faces in one plane, one of each operand, have rims that cross there. No edge
# crosses a plane, so Phase 1 split nothing, and a half-rim ran partly outside the other
# face: "cut pcurve leaves its face uv domain". Phase 1 now splits both rims at their
# in-plane crossings (spec boolean-ops §3.3, edge-edge points).

R, H = 0.5, 1.0
OFFSET = (0.17, 0.11)


def disc_lens(r, d):
    """The area common to two discs of radius r whose centres are d apart."""
    return 2.0 * r * r * math.acos(d / (2.0 * r)) - 0.5 * d * math.sqrt(4.0 * r * r - d * d)


@pytest.mark.parametrize("op", sorted(OPS))
@pytest.mark.parametrize("s", SCALES)
def test_flush_cylinders_split_their_crossing_rims(op, s, tmp_path):
    a = js.cylinder(radius=R, height=H).translate(0.0, 0.0, -0.5 * H)
    b = a.translate(*OFFSET, 0.0)
    v = PI * R * R * H
    common = disc_lens(R, math.hypot(*OFFSET)) * H
    node = OPS[op](scaled(a, s), scaled(b, s))
    check(node, 1, expected(op, v, v, common), s, tmp_path)


# --------------------------------------------- cause 2: a flush Bézier rim on a plane

# A quadratic or cubic extrusion's rim lying in the other operand's plane face (stacked
# on it, or flush with it) was rebuilt as a new cut clipped by bisection, which ended
# just outside the plane face ("cut pcurve leaves its face uv domain"). The rim's own
# edges, split by cause 1, are now the cut, with an exact Bézier pcurve on the plane.


@pytest.mark.parametrize("op", sorted(OPS))
@pytest.mark.parametrize("bezier", ["ex-quad", "ex-cubic"])
@pytest.mark.parametrize("s", SCALES)
def test_a_bezier_extrusion_stacked_on_a_prism(op, bezier, s, tmp_path):
    a, b = G.SHAPES["ex-line"], G.SHAPES[bezier]
    na = a.build()
    nb = G.place(a, b, "touch", b.build())
    node = OPS[op](scaled(na, s), scaled(nb, s))
    if op == "intersection":
        check(node, 0, 0.0, s, tmp_path)
    else:
        check(node, 1, expected(op, a.volume, b.volume, 0.0), s, tmp_path)


# ------------------------------------- cause 3: a ring stacked on a disc of its radius

# A tube stacked on a cylinder of its outer radius: the union removes the contact
# annulus from both faces, and the two outer rims, one circle, were separate edges with
# one coedge each ("open result"). The touching union now welds the rim pieces the two
# faces share when one outline is inside the other, as it did for equal outlines.


def tube(r_in, r_out, h):
    p = (
        js.Path2D()
        .start_contour(r_in, 0.0)
        .line_to(r_out, 0.0)
        .line_to(r_out, h)
        .line_to(r_in, h)
        .close()
        .finish()
    )
    return js.revolve(p)


@pytest.mark.parametrize("op", ["union", "difference"])
@pytest.mark.parametrize("s", SCALES)
def test_a_tube_stacked_on_a_cylinder_welds_the_outer_rim(op, s, tmp_path):
    a = js.cylinder(radius=R, height=H)
    b = tube(0.25, R, H).translate(0.0, 0.0, H)
    va = PI * R * R * H
    vb = PI * (R * R - 0.25**2) * H
    node = OPS[op](scaled(a, s), scaled(b, s))
    check(node, 1, expected(op, va, vb, 0.0), s, tmp_path)


# ------------------------------------------- cause 4: two rims sharing their corners

# The grid's pillow (quadratic sides) stacked on its wavy square (cubic sides): the two
# outlines share their four corners and cross once on each side. The corners were two
# vertices each, one per operand, so the rim pieces from a corner to a crossing didn't
# connect ("open result", a mesh with an isolated vertex). A corner of both rims, where
# they cross, is now one vertex.


@pytest.mark.parametrize("op", sorted(OPS))
@pytest.mark.parametrize("s", SCALES)
def test_a_pillow_stacked_on_a_wavy_square_shares_its_corners(op, s, tmp_path):
    a, b = G.SHAPES["ex-quad"], G.SHAPES["ex-cubic"]
    nb = G.place(a, b, "touch", b.build())
    node = OPS[op](scaled(a.build(), s), scaled(nb, s))
    if op == "intersection":
        check(node, 0, 0.0, s, tmp_path)
    else:
        check(node, 1, expected(op, a.volume, b.volume, 0.0), s, tmp_path)


# ------------------------------------ cause 5: mapped tubes on one elliptic wall

# Two tubes scaled by (1, 1.3, 0.7), B moved up the axis: their walls are elliptic
# extrusions on one surface, and A's top crosses B's inner wall along A's own inner rim.
# The plane section was clipped against A's top, whose boundary is that same ellipse, and
# came out as 16 pieces whose ends missed the other operand's ("open result"). A section
# that is a rim of the plane face itself is now that rim's edges.


@pytest.mark.parametrize("op", sorted(OPS))
@pytest.mark.parametrize("s", SCALES)
def test_mapped_tubes_on_one_wall_take_the_rim_as_the_section(op, s, tmp_path):
    t = tube(0.25, R, H).translate(0.0, 0.0, -0.5 * H)
    a = t.scale(1.0, 1.3, 0.7)
    b = t.translate(0.0, 0.0, 0.3).scale(1.0, 1.3, 0.7)
    det = 1.3 * 0.7
    v = PI * (R * R - 0.25**2) * H * det
    common = PI * (R * R - 0.25**2) * (H - 0.3) * det
    check(scaled_op(op, a, b, s), 1, expected(op, v, v, common), s, tmp_path)


# --------------------------- G-7: coincident quadratic and cubic extrusion walls

# A quadratic or cubic extrusion against itself, or a copy stacked on it: its walls lie on
# one surface, which was a named error ("coincident walls with curved profiles are not
# implemented"). Walls swept from the same Bézier along parallel directions are now one
# surface, resolved by the coincident-face rules as arc walls are, and a Bézier rim has an
# exact trace on a plane and on such a wall.


@pytest.mark.parametrize("op", sorted(OPS))
@pytest.mark.parametrize("placement", ["same", "touch"])
@pytest.mark.parametrize("bezier", ["ex-quad", "ex-cubic"])
@pytest.mark.parametrize("s", SCALES)
def test_a_bezier_extrusion_against_itself(op, placement, bezier, s, tmp_path):
    a = G.SHAPES[bezier]
    nb = G.place(a, a, placement, a.build())
    node = scaled_op(op, a.build(), nb, s)
    v = a.volume
    common = v if placement == "same" else 0.0
    want = expected(op, v, v, common)
    check(node, 0 if want == 0.0 else 1, want, s, tmp_path)
