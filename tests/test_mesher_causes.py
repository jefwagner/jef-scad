"""Order item 10b: G-8's last cells and the mesher's other causes, one test per cause.

The goal is ``notes/goal-2026-12-18-mesher-causes.md``; the run's summary,
``notes/unsupervised-2026-12-18-mesher-causes.md``, names each cause and its fix. Every
case is its backlog minimal case at three scales, and checks the solid count, ``mesh()``
(watertight, manifold, outward, the volume within 1%) and OCP's read-back of the STEP
file (valid, the solid count, the volume). The expected volumes are closed forms, OCP's
own primitives, or inclusion-exclusion against a closed form (the grid's oracle), and
union and difference are both checked where both apply.
"""

import math

import pytest

import jef_scad as js

pytest.importorskip("OCP")

import grid_cells as G  # noqa: E402
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common  # noqa: E402
from ocp_support import is_valid, read_step  # noqa: E402
from test_gap4_cone_torus import (  # noqa: E402
    CENTER,
    RB,
    RS,
    cutter,
    det,
    elliptic_torus,
    ocp_halfspace,
    ocp_torus,
    ocp_volume,
    pull_back,
    push_forward,
    torus,
)

PI = math.pi
SCALES = (1e-3, 1.0, 1e3)
REL = 1e-5  # OCP integrates the exact surfaces


def check(node, solids, volume, s, tmp_path, rel=REL):
    """Solid count, mesh (watertight, manifold, outward, within 1%), OCP's read-back."""
    assert node.num_solids() == solids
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
    assert ocp_vol == pytest.approx(volume * s**3, rel=rel)
    return ocp_vol / s**3


def scaled(node, s):
    return node.scale(s, s, s) if s != 1.0 else node


def ocp_of(node, s, tmp_path, name):
    path = tmp_path / f"{name}.step"
    node.export_step(str(path))
    shape, _, vol = read_step(path)
    assert is_valid(shape)
    return vol / s**3


# ------------------------------------------------------------------ (a) a hole's neck

# G-8's last cells: the pentagon prism's corner line pierces the sphere twice, and the
# straight edge between the two points is one mesh segment, of the prism's cap and wall.
# The sphere's face has one point on its outer loop and the other on a hole, and bridged
# the hole along that segment: a third triangle on it. The bridge now goes through a
# vertex at its middle when another face owns the segment.


def g8_pair(tname):
    a, b = G.SHAPES["ex-line"], G.SHAPES["rv-arc-on"]
    move, factor = G.TRANSFORMS[tname]
    na = move(a.build())
    nb = move(G.place(a, b, "cross", b.build()))
    return na, nb, b.volume * factor


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("tname", ["none", "rotate", "scale"])
def test_a_bridge_along_another_faces_segment_is_split(tname, s, tmp_path):
    prism, sphere, v_sphere = g8_pair(tname)
    prism, sphere = scaled(prism, s), scaled(sphere, s)
    inter = ocp_of(js.intersection(sphere, prism), s, tmp_path, "i")
    # inclusion-exclusion against the sphere's closed form
    check(js.difference(sphere, prism), 1, v_sphere - inter, s, tmp_path)
    v_prism = ocp_of(prism, s, tmp_path, "p")
    check(js.union(sphere, prism), 1, v_sphere + v_prism - inter, s, tmp_path)


# ------------------------------------------------------------------ (b) crossing cylinders


def cyl_z(r, h=4.0):
    return js.cylinder(radius=r, height=h).translate(0, 0, -h / 2)


def cyl_x(r, h=4.0):
    return js.cylinder(radius=r, height=h).rotate_y(PI / 2).translate(-h / 2, 0, 0)


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
def test_crossing_cylinders_of_different_radii(s, tmp_path):
    big, small = scaled(cyl_z(1.0), s), scaled(cyl_x(0.6), s)
    inter = ocp_of(js.intersection(big, small), s, tmp_path, "i")
    v_big, v_small = PI * 1.0 * 4.0, PI * 0.36 * 4.0
    check(js.difference(big, small), 1, v_big - inter, s, tmp_path)
    check(js.union(big, small), 1, v_big + v_small - inter, s, tmp_path)


# ------------------------------------------------------------------ (c) a pole's pcurve


def sphere_excubic(op):
    a, b = G.SHAPES["sphere"], G.SHAPES["ex-cubic"]
    move, _ = G.TRANSFORMS["rotate"]
    na = move(a.build())
    nb = move(G.place(a, b, "cross", b.build()))
    return {"a-b": js.difference, "union": js.union, "intersection": js.intersection}[op](na, nb), a, b


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
def test_a_pole_pcurve_is_judged_in_3d(s, tmp_path):
    inter_node, a, b = sphere_excubic("intersection")
    inter = ocp_of(scaled(inter_node, s), s, tmp_path, "i")
    diff, _, _ = sphere_excubic("a-b")
    union, _, _ = sphere_excubic("union")
    check(scaled(diff, s), 2, a.volume - inter, s, tmp_path)
    check(scaled(union, s), 1, a.volume + b.volume - inter, s, tmp_path)


# ------------------------------------------------------------------ (d) a near-tangent plane

# Offsets in the unmapped torus's frame along (0.3, 0.2, 1): its inner tangent planes are
# at +-0.0496, so +-0.05 cut a section with a narrow neck. The marcher stopped there as at
# a singular point.
NEAR_TANGENT = (-0.05, -0.0497, 0.0497, 0.05)
N_LOCAL = (0.3, 0.2, 1.0)


def near_tangent_case(name, off):
    length = math.sqrt(sum(x * x for x in N_LOCAL))
    if name == "circular":
        n = [x / length for x in N_LOCAL]
        d = off / length + sum(a * b for a, b in zip(n, CENTER))
        t = torus().translate(*CENTER)
        below = ocp_volume(BRepAlgoAPI_Common(ocp_torus(), ocp_halfspace(n, off / length)).Shape())
        return t, cutter(n, d), 2.0 * PI**2 * RB * RS * RS, below
    n, d = push_forward(name, list(N_LOCAL), off)
    nn, dd = pull_back(name, n, d)
    below = det(name) * ocp_volume(BRepAlgoAPI_Common(ocp_torus(), ocp_halfspace(nn, dd)).Shape())
    return elliptic_torus(name), cutter(n, d), det(name) * 2.0 * PI**2 * RB * RS * RS, below


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("off", NEAR_TANGENT)
@pytest.mark.parametrize("name", ["circular", "scale"])
def test_a_torus_cut_near_a_tangent_plane(name, off, s, tmp_path):
    t, c, v, below = near_tangent_case(name, off)
    t, c = scaled(t, s), scaled(c, s)
    check(js.intersection(t, c), 1, below, s, tmp_path)
    check(js.difference(t, c), 1, v - below, s, tmp_path)


# ------------------------------------------------------------------ (e) one full-turn segment


def through(center, n=(0.3, 0.2, 1.0), size=20.0):
    """A cube whose bottom face is the plane through ``center`` with normal ``n``."""
    ln = math.sqrt(sum(x * x for x in n))
    nx, ny, nz = (x / ln for x in n)
    box = js.cuboid(size, size, size).translate(-size / 2, -size / 2, 0.0)
    box = box.rotate((-ny, nx, 0.0), math.acos(max(-1.0, min(1.0, nz))))
    return box.translate(*center)


def one_arc_torus():
    p = js.Path2D().start_contour(0.85, 0.0).arc_to(0.6, 0.0, 0.25, 0.0, 2 * PI).close().finish()
    return js.revolve(p), 2.0 * PI**2 * 0.6 * 0.25**2


def one_segment_ellipse():
    p = js.Path2D().start_contour(0.9, 0.0).ellipse_arc_to(0, 0, 0.9, 0.5, 0.0, 0, 2 * PI).close().finish()
    return js.extrude(p, 1.2).translate(0, 0, -0.6), PI * 0.9 * 0.5 * 1.2


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("build", [one_arc_torus, one_segment_ellipse], ids=["torus", "ellipse"])
def test_a_one_segment_closed_path_cut_through_its_centre(build, s, tmp_path):
    shape, v = build()
    shape, box = scaled(shape, s), scaled(through((0.0, 0.0, 0.0)), s)
    # both solids are symmetric through the origin: a plane through it halves them
    check(js.difference(shape, box), 1, 0.5 * v, s, tmp_path)
    check(js.intersection(shape, box), 1, 0.5 * v, s, tmp_path)


# ------------------------------------------------------------------ (f) Node.faces()

# A face whose outer loop encloses no area in 3D, a wall swept from one closed segment
# (its loop runs each rim and the seam once each way), had no centre: it is described from
# its parameters, a point of the wall with the wall's outward normal. A revolve's face
# from one closed segment (a torus band) already had one, its loops' area centroid, as
# every curved face's.


def one_segment_wall(kind):
    if kind == "circle":
        p = js.Path2D().start_contour(0.5, 0.0).arc_to(0.0, 0.0, 0.5, 0.0, 2 * PI).close().finish()
        return js.extrude(p, 1.2), PI * 0.25 * 1.2
    p = js.Path2D().start_contour(0.9, 0.0).ellipse_arc_to(0, 0, 0.9, 0.5, 0.0, 0, 2 * PI).close().finish()
    return js.extrude(p, 1.2), PI * 0.9 * 0.5 * 1.2


@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("kind", ["circle", "ellipse"])
def test_faces_describes_a_wall_swept_from_one_closed_segment(kind, s, tmp_path):
    shape, v = one_segment_wall(kind)
    shape = scaled(shape, s)
    faces = shape.faces()
    assert sorted(f["surface"] for f in faces) == ["extrusion", "plane", "plane"]
    for f in faces:
        c, n = f["center"], f["normal"]
        assert all(math.isfinite(x) for x in c + n)
        assert math.hypot(*n) == pytest.approx(1.0)
        if f["surface"] == "extrusion":
            # on the wall, halfway up, its normal pointing away from the axis
            assert c[2] == pytest.approx(0.6 * s)
            assert n[2] == pytest.approx(0.0, abs=1e-12)
            assert c[0] * n[0] + c[1] * n[1] > 0.0, f
    check(shape, 1, v, s, tmp_path)


@pytest.mark.parametrize("s", SCALES)
def test_faces_describes_a_revolve_of_one_closed_segment(s, tmp_path):
    shape, v = one_arc_torus()
    shape = scaled(shape, s)
    faces = shape.faces()
    assert [f["surface"] for f in faces] == ["torus", "torus"]
    for f in faces:
        assert all(math.isfinite(x) for x in f["center"] + f["normal"])
        assert math.hypot(*f["normal"]) == pytest.approx(1.0)
    check(shape, 1, v, s, tmp_path)
