"""Gap 4, run 2: the elliptic cone and the elliptic torus.

Spec ``geometry.md`` §3.8 and §5; the goal is ``notes/goal-2026-12-18-gap4-cone-torus.md``.
An affine map that is not a similarity makes a cone an elliptic cone and a ring torus an
elliptic torus: both are the constrained rational surface kind of run 1 (a rational
B-spline in STEP), each with its implicit equation in its local frame.

The maps are run 1's three (decision 2). Where a pair allows, only one operand is mapped
(decision 5): the box, the prism and the half-space cutters are not. An affinely coaxial
pair has both operands under the same map, which is what makes it coaxial.

The expected volumes are closed forms where there is one (a cone, a torus) and otherwise
OCP's volume of the *unmapped* shapes built from its own exact primitives (a cone, a torus,
a cylinder, a sphere, a half-space box), times the map's determinant: an affine map
multiplies every volume by it, and OCP's primitives share no code with the kernel. Each
case checks the solid count, ``mesh()`` (watertight, manifold, outward, the volume within
1%) and OCP's read-back of the STEP file (valid, the solid count, the volume) at three
scales.
"""

import math

import pytest

import jef_scad as js

pytest.importorskip("OCP")
from ocp_support import is_valid, read_step  # noqa: E402
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse  # noqa: E402
from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform  # noqa: E402
from OCP.BRepGProp import BRepGProp  # noqa: E402
from OCP.BRepPrimAPI import (  # noqa: E402
    BRepPrimAPI_MakeBox,
    BRepPrimAPI_MakeCone,
    BRepPrimAPI_MakeCylinder,
    BRepPrimAPI_MakeSphere,
    BRepPrimAPI_MakeTorus,
)
from OCP.GProp import GProp_GProps  # noqa: E402
from OCP.gp import gp_Ax2, gp_Ax3, gp_Dir, gp_Pnt, gp_Trsf, gp_Vec  # noqa: E402
from step_reader import StepFile  # noqa: E402
from step_reader import check as check_step  # noqa: E402
from test_gap4_ellipsoid import (  # noqa: E402
    BOX_VOLUME,
    MAPS,
    PRISM_PLANE,
    PRISM_VOLUME,
    REL,
    SCALES,
    Z0,
    apply_map,
    box,
    combine,
    det3,
    expected,
    map_matrix,
    prism,
    scaled,
)

PI = math.pi
OPS = ["union", "difference", "intersection"]
# Every map and every op, each once (decision 2's maps, the three ops): the full product
# at three scales measured ~7 s a case and would take the suite past its 15 minutes.
MAP_OPS = [("scale", "union"), ("rotate-scale", "difference"), ("shear", "intersection")]
CENTER = (0.1, -0.2, 0.05)  # where a mapped shape is moved to

# ------------------------------------------------------------------ the oracle (OCP)


def ocp_volume(shape):
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props, 1e-10, False)
    return props.Mass()


def ocp_op(op, a, b):
    return {"union": BRepAlgoAPI_Fuse, "difference": BRepAlgoAPI_Cut, "intersection": BRepAlgoAPI_Common}[op](
        a, b
    ).Shape()


def ocp_halfspace(n, d, big=20.0):
    """A box of side 2*big below the plane n . y = d (n unit), its top face on the plane."""
    box_ = BRepPrimAPI_MakeBox(gp_Pnt(-big, -big, -2.0 * big), 2.0 * big, 2.0 * big, 2.0 * big).Shape()
    t = gp_Trsf()
    t.SetTransformation(gp_Ax3(gp_Pnt(*(c * d for c in n)), gp_Dir(*n)), gp_Ax3())
    return BRepBuilderAPI_Transform(box_, t, True).Shape()


def ocp_moved(shape, z):
    t = gp_Trsf()
    t.SetTranslation(gp_Vec(0.0, 0.0, z))
    return BRepBuilderAPI_Transform(shape, t, True).Shape()


def inv3(m):
    d = det3(m)

    def cof(i, j):
        a, b = (j + 1) % 3, (j + 2) % 3
        c, e = (i + 1) % 3, (i + 2) % 3
        return m[a][c] * m[b][e] - m[a][e] * m[b][c]

    return [[cof(i, j) / d for j in range(3)] for i in range(3)]


def pull_back(name, n, d):
    """The world half space n . x <= d, as n' . y <= d' in the unmapped frame (x = M y + C)."""
    m = map_matrix(name)
    nn = [sum(m[i][j] * n[i] for i in range(3)) for j in range(3)]
    dd = d - sum(a * b for a, b in zip(n, CENTER))
    length = math.sqrt(sum(x * x for x in nn))
    return [x / length for x in nn], dd / length


def push_forward(name, n_local, d_local):
    """The plane n_local . y = d_local of the unmapped frame, in the world (unit normal)."""
    mi = inv3(map_matrix(name))
    n = [sum(mi[j][i] * n_local[j] for j in range(3)) for i in range(3)]
    length = math.sqrt(sum(x * x for x in n))
    n = [x / length for x in n]
    return n, d_local / length + sum(a * b for a, b in zip(n, CENTER))


def cutter(n, d, b=6.0):
    """The kernel's half space n . x <= d: a cube below a plane through (n d)."""
    node = js.cuboid(2 * b, 2 * b, 2 * b).translate(-b, -b, -2 * b)
    ax = (-n[1], n[0], 0.0)  # z x n
    s = math.hypot(n[0], n[1])
    if s > 1e-12:
        node = node.rotate(ax, math.atan2(s, n[2]))
    return node.translate(*(c * d for c in n))


def check(node, solids, volume, s, v_ref, tmp_path, rel=REL):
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
    # OCP's integration is relative to the solid it measures (run 1's reference)
    assert ocp_vol == pytest.approx(volume * s**3, abs=rel * max(v_ref, volume) * s**3)


def det(name):
    return abs(det3(map_matrix(name)))


# ------------------------------------------------------------------ the elliptic cone

CR, CH = 0.5, 1.2  # the cone's base radius and height: base z = 0, apex (0, 0, CH)


def elliptic_cone(name):
    return apply_map(js.cone(radius=CR, height=CH), name).translate(*CENTER)


def ocp_cone():
    return BRepPrimAPI_MakeCone(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), CR, 0.0, CH).Shape()


def cone_volume(name):
    return det(name) * PI * CR * CR * CH / 3.0


def cone_below(name, n, d):
    nn, dd = pull_back(name, n, d)
    return det(name) * ocp_volume(BRepAlgoAPI_Common(ocp_cone(), ocp_halfspace(nn, dd)).Shape())


@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name", sorted(MAPS))
def test_an_elliptic_cone_alone(name, s, tmp_path):
    node = scaled(elliptic_cone(name), s)
    kinds = [f["surface"] for f in node.faces()]
    assert "elliptic cone" in kinds, kinds
    v = cone_volume(name)
    check(node, 1, v, s, v, tmp_path)


@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name,op", MAP_OPS)
def test_an_elliptic_cone_and_an_unscaled_box(name, op, s, tmp_path):
    v = cone_volume(name)
    v_in = cone_below(name, (0.0, 0.0, 1.0), Z0)
    node = combine(op, scaled(elliptic_cone(name), s), scaled(box(), s))
    check(node, 1, expected(op, v, BOX_VOLUME, v_in), s, v, tmp_path)


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name,op", MAP_OPS)
def test_an_elliptic_cone_and_an_unscaled_extrusion(name, op, s, tmp_path):
    v = cone_volume(name)
    v_in = cone_below(name, *PRISM_PLANE)
    node = combine(op, scaled(elliptic_cone(name), s), scaled(prism(), s))
    check(node, 1, expected(op, v, PRISM_VOLUME, v_in), s, v, tmp_path)


K = CR / CH
# Planes in the unmapped cone's frame, n . y = d (decision 3's conics), pushed forward
# through the map so that each section stays the same kind.
CONE_PLANES = {
    # through the apex: two generators, exact lines
    "apex": ((1.0, 0.0, 0.3 * K), 0.3 * K * CH),
    # parallel to a generator: a parabola, marched
    "parabola": ((1.0, 0.0, K), K * CH - 0.15),
    # steeper than a generator: a hyperbola, marched
    "hyperbola": ((1.0, 0.0, 0.3 * K), 0.3 * K * CH + 0.1),
}


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name,op", MAP_OPS)
@pytest.mark.parametrize("plane", sorted(CONE_PLANES))
def test_an_elliptic_cone_cut_by_a_plane(name, plane, op, s, tmp_path):
    n_local, d_local = CONE_PLANES[plane]
    length = math.sqrt(sum(x * x for x in n_local))
    n, d = push_forward(name, [x / length for x in n_local], d_local / length)
    v = cone_volume(name)
    v_in = cone_below(name, n, d)
    node = combine(op, scaled(elliptic_cone(name), s), scaled(cutter(n, d), s))
    check(node, 1, expected(op, v, 8 * 6.0**3, v_in), s, v, tmp_path)


# ------------------------------------------------------------------ the elliptic torus

RB, RS = 0.6, 0.25  # the ring torus's major and minor radii, about z


def torus():
    p = (
        js.Path2D()
        .start_contour(RB + RS, 0.0)
        .arc_to(RB, 0.0, RS, 0.0, PI)
        .arc_to(RB, 0.0, RS, PI, 2 * PI)
        .close()
        .finish()
    )
    return js.revolve(p)


def elliptic_torus(name):
    return apply_map(torus(), name).translate(*CENTER)


def ocp_torus(z=0.0, rb=RB, rs=RS):
    return BRepPrimAPI_MakeTorus(gp_Ax2(gp_Pnt(0, 0, z), gp_Dir(0, 0, 1)), rb, rs).Shape()


def torus_volume(name):
    return det(name) * 2.0 * PI**2 * RB * RS * RS


def torus_below(name, n, d):
    nn, dd = pull_back(name, n, d)
    return det(name) * ocp_volume(BRepAlgoAPI_Common(ocp_torus(), ocp_halfspace(nn, dd)).Shape())


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name", sorted(MAPS))
def test_an_elliptic_torus_alone(name, s, tmp_path):
    node = scaled(elliptic_torus(name), s)
    kinds = [f["surface"] for f in node.faces()]
    assert kinds and all(k == "elliptic torus" for k in kinds), kinds
    v = torus_volume(name)
    check(node, 1, v, s, v, tmp_path)


# The box for the torus: the half space z <= TZ, through the middle of the stretched tube
# (run 1's Z0 leaves a sliver of the tube 0.055 thick, which the default mesh deflection
# cannot hold to 1%).
TZ = 0.07
TORUS_BOX_VOLUME = 36.0 * (TZ + 3.0)


def torus_box():
    return js.cuboid(6.0, 6.0, TZ + 3.0).translate(-3.0, -3.0, -3.0)


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name,op", MAP_OPS)
def test_an_elliptic_torus_and_an_unscaled_box(name, op, s, tmp_path):
    v = torus_volume(name)
    v_in = torus_below(name, (0.0, 0.0, 1.0), TZ)
    node = combine(op, scaled(elliptic_torus(name), s), scaled(torus_box(), s))
    check(node, 1, expected(op, v, TORUS_BOX_VOLUME, v_in), s, v, tmp_path)


# Planes in the unmapped torus's frame: decision 4's marched sections and a special case
# the map keeps (through the axis; the box above is the plane across it). A plane near a
# tangent plane of the tube is not here: the circular torus fails it too (a narrow neck
# in the section; backlog).
TORUS_PLANES = {
    "through-axis": ((1.0, 0.0, 0.0), 0.0),  # two meridian circles: ellipses
    "side": ((1.0, 0.0, 0.0), 0.62),  # a cut off the side of the tube, marched
    "tilted": ((0.3, 0.2, 1.0), 0.1),  # a spiric section, marched
}


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name,op", MAP_OPS)
@pytest.mark.parametrize("plane", sorted(TORUS_PLANES))
def test_an_elliptic_torus_cut_by_a_plane(name, plane, op, s, tmp_path):
    n_local, d_local = TORUS_PLANES[plane]
    length = math.sqrt(sum(x * x for x in n_local))
    n, d = push_forward(name, [x / length for x in n_local], d_local / length)
    v = torus_volume(name)
    v_in = torus_below(name, n, d)
    node = combine(op, scaled(elliptic_torus(name), s), scaled(cutter(n, d), s))
    check(node, 1, expected(op, v, 8 * 6.0**3, v_in), s, v, tmp_path)


# ------------------------------------------------------------------ affinely coaxial pairs

# Each partner is revolved about the torus's axis (z) and takes the same map: the pair is
# the map's image of a coaxial pair, so its sections are the images of circles (decision 4).
# Built unmapped by the kernel and by OCP, as (kernel node, OCP shape, solids per op).


def coaxial_partner(kind):
    if kind == "cylinder":  # crosses the tube along the core circle
        return (
            js.cylinder(radius=RB, height=1.0).translate(0.0, 0.0, 0.1),
            ocp_moved(BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), RB, 1.0).Shape(), 0.1),
        )
    if kind == "cone":  # its wall crosses the tube
        return (
            js.cone(radius=1.0, height=1.2).translate(0.0, 0.0, -0.3),
            BRepPrimAPI_MakeCone(gp_Ax2(gp_Pnt(0, 0, -0.3), gp_Dir(0, 0, 1)), 1.0, 0.0, 1.2).Shape(),
        )
    if kind == "sphere":  # centred on the axis, crosses the tube
        return js.sphere(0.7), BRepPrimAPI_MakeSphere(gp_Pnt(0, 0, 0), 0.7).Shape()
    if kind == "torus":  # the same torus, moved up the axis
        return torus().translate(0.0, 0.0, 0.3), ocp_torus(0.3)
    if kind == "touch":  # a cylinder under the tube, touching it along the circle z = -RS
        return (
            js.cylinder(radius=1.0, height=0.5).translate(0.0, 0.0, -RS - 0.5),
            ocp_moved(BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), 1.0, 0.5).Shape(), -RS - 0.5),
        )
    raise AssertionError(kind)




# A cylinder under a map that tilts its axis against its section (rotate-scale, shear) is
# an oblique extrusion, a named error out of this run's scope: the cylinder partners take
# the axis-aligned scale, with every op; the others every map.
COAXIAL_CASES = [(kind, name, op) for kind in ("cone", "sphere", "torus") for name, op in MAP_OPS] + [
    (kind, "scale", op) for kind in ("cylinder", "touch") for op in OPS
]


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("kind,name,op", COAXIAL_CASES)
def test_an_affinely_coaxial_pair_with_an_elliptic_torus(kind, name, op, s, tmp_path):
    partner, ocp_partner = coaxial_partner(kind)
    a = apply_map(torus(), name).translate(*CENTER)
    b = apply_map(partner, name).translate(*CENTER)
    node = combine(op, scaled(a, s), scaled(b, s))
    unmapped = combine(op, torus(), partner)
    v = det(name) * ocp_volume(ocp_op(op, ocp_torus(), ocp_partner))
    if op == "intersection" and kind == "touch":
        # a contact along a circle: nothing in common
        assert node.num_solids() == 0
        return
    v_ref = det(name) * max(ocp_volume(ocp_torus()), ocp_volume(ocp_partner))
    check(node, unmapped.num_solids(), v, s, v_ref, tmp_path)


# ------------------------------------------------------------------ the STEP forms


@pytest.mark.slow
@pytest.mark.parametrize("name", sorted(MAPS))
def test_the_in_repo_reader_checks_the_new_forms(name, tmp_path):
    """Decision 6: the only new STEP forms are the cone's and the torus's rational B-spline
    surfaces; the reader holds each B-spline face to one of the kernel's fixed forms and
    every edge to its faces. (Not in every case above: the reader projects each edge sample
    onto the surface in Python, minutes for a marched edge on the torus.)"""
    cases = [
        (elliptic_cone(name), "elliptic cone"),
        (combine("difference", elliptic_cone(name), box()), "elliptic cone"),
        (elliptic_torus(name), "elliptic torus"),
    ]
    for node, kind in cases:
        assert kind in [f["surface"] for f in node.faces()]
        path = tmp_path / "r.step"
        node.export_step(str(path))
        text = path.read_text()
        assert "RATIONAL_B_SPLINE_SURFACE" in text
        assert check_step(StepFile(text), kernel_faces=node.faces(), kernel_solids=node.num_solids()) == []


# ------------------------------------------------------------------ what stays an error


def test_an_elliptic_torus_against_a_crossing_cylinder_stays_a_named_error():
    """Not affinely coaxial: an unscaled cylinder across the stretched tube (decision 4)."""
    t = torus().scale(1.0, 1.3, 0.7)
    c = js.cylinder(radius=0.2, height=3.0).translate(0.0, 0.0, -1.5).rotate_x(PI / 2).translate(RB, 0.0, 0.0)
    for op in OPS:
        with pytest.raises(ValueError, match="unsupported surface pair"):
            combine(op, t, c).num_solids()


def test_a_scaled_spindle_torus_stays_a_named_error():
    """A spindle torus (minor radius above the major) stays out under any map (decision 1)."""
    a, r = 0.2, 0.45
    h = math.sqrt(r * r - a * a)
    t0 = math.atan2(h, -a)
    p = js.Path2D().start_contour(0.0, -h).arc_to(a, 0.0, r, -t0, t0).close().finish()
    with pytest.raises(ValueError, match="horn or spindle torus"):
        js.revolve(p).scale(1.0, 1.3, 0.7).mesh()
