"""STEP pcurves: every edge carries its curve in the parameters of each face's surface.

Goal ``notes/goal-2026-12-18-step-pcurves.md``, decisions 1, 2 and 9; spec
``meshing-export.md`` §6.4, "Pcurves". Each edge is a ``SURFACE_CURVE`` (a
``SEAM_CURVE`` when both sides are one face) with master representation ``.CURVE_3D.``
and one ``PCURVE`` per face, or an ``INTERSECTION_CURVE`` whose associated geometry is
the two faces' ``PCURVE``s. A pcurve is exact (a line, a circle, an ellipse or a Bézier
segment) where its image is one, and otherwise a cubic B-spline fitted for the file.

Every part is read back three ways at three scales:

- the file's form: every non-degenerate edge has one ``PCURVE`` per face that uses it, on
  that face's surface;
- ``step_reader.py``, which holds every pcurve to its 3D curve;
- OCP: a valid solid whose volume is the closed form's within 1e-6 (1e-5 when the file
  carries an ``INTERSECTION_CURVE``, as the grid judges it), and whose pcurves are the
  ones written (the written pcurves' types and pole counts are those OCP holds: a pcurve
  OCP rebuilt by projection would be a 25-pole B-spline or another kind). Two kinds are
  left out because OCP recomputes them whatever the file says: a pcurve on a planar face
  (OCP projects onto a plane itself, exactly) and an edge ending at a pole or an apex
  (rebuilt when OCP adds its degenerate edge there; both measured 2026-12-18).

The parts: one per surface kind (plane, cylinder, cone, sphere, torus, the extrusion
walls, the B-spline surface from each source), each cut by a tilted plane so that its
pcurves include fitted ones; a seam; G-5's lens; run 1's revolved ellipsoid against the
prism.
"""

import math
from collections import Counter

import pytest

import jef_scad as js

pytest.importorskip("OCP")
from OCP.BRep import BRep_Tool  # noqa: E402
from OCP.Geom2d import Geom2d_BSplineCurve  # noqa: E402
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE  # noqa: E402
from OCP.Geom import Geom_Plane  # noqa: E402
from OCP.TopExp import TopExp, TopExp_Explorer  # noqa: E402
from OCP.TopoDS import TopoDS  # noqa: E402

from ocp_support import is_valid, read_step  # noqa: E402
from step_reader import StepFile, check  # noqa: E402

PI = math.pi
SCALES = (1e-3, 1.0, 1e3)

# ------------------------------------------------------------------ the half space


def above(n, d, size=20.0):
    """The half space `n . x >= d` near the origin, `n` made unit, as a large box."""
    nx, ny, nz = n
    length = math.sqrt(nx * nx + ny * ny + nz * nz)
    nx, ny, nz = nx / length, ny / length, nz / length
    box = js.cuboid(size, size, size).translate(-size / 2, -size / 2, 0.0)
    # turn +z to n: about the axis z x n by the angle between them
    axis = (-ny, nx, 0.0)
    angle = math.acos(max(-1.0, min(1.0, nz)))
    if math.hypot(*axis) > 1e-12:
        box = box.rotate(axis, angle)
    return box.translate(nx * d, ny * d, nz * d)


TILT = (0.3, 0.2, 1.0)  # a generic plane normal


def through(center, n=TILT):
    """The half space above the plane of normal `n` through `center`."""
    length = math.sqrt(sum(x * x for x in n))
    d = sum(c * x for c, x in zip(center, n)) / length
    return above(n, d)


# ------------------------------------------------------------------ the parts


def _polygon():
    # a centrally symmetric hexagon about (0, 0)
    p = js.Path2D().start_contour(*HEXAGON[0])
    for q in HEXAGON[1:]:
        p = p.line_to(*q)
    return p.close().finish()


def _stadium():
    # two arcs and two lines, symmetric about (0, 0)
    return (
        js.Path2D()
        .start_contour(-0.5, -0.4)
        .line_to(0.5, -0.4)
        .arc_to(0.5, 0.0, 0.4, -PI / 2, PI / 2)
        .line_to(-0.5, 0.4)
        .arc_to(-0.5, 0.0, 0.4, PI / 2, 3 * PI / 2)
        .close()
        .finish()
    )


def _beziers():
    # quadratic and cubic sides, symmetric under a half turn about (0, 0)
    return (
        js.Path2D()
        .start_contour(-1.0, -0.5)
        .quad_to(0.0, -1.0, 1.0, -0.5)
        .cubic_to(1.3, -0.2, 1.3, 0.2, 1.0, 0.5)
        .quad_to(0.0, 1.0, -1.0, 0.5)
        .cubic_to(-1.3, 0.2, -1.3, -0.2, -1.0, -0.5)
        .close()
        .finish()
    )


def _torus(major, minor):
    path = js.Path2D().start_contour(major + minor, 0.0).arc_to(major, 0.0, minor, 0.0, 2 * PI).close().finish()
    return js.revolve(path)


def _halved(node, center, volume, n=TILT):
    """A centrally symmetric part less the half above a plane through its centre."""
    return (lambda: js.difference(node(), through(center, n)), volume / 2.0)


H = 1.2  # the extrusions' height


def _ex(path, area):
    return _halved(lambda: js.extrude(path(), H).translate(0.0, 0.0, -H / 2), (0.0, 0.0, 0.0), area * H)


# the cone of radius 0.5, height 1.2 (apex at z = 1.2) above the plane z = Z0 + M x: an
# oblique cone over the elliptic section, of volume pi k^2 c^3 / (3 (1 - k^2 m^2)^1.5)
# with k = r / h, c the apex's height above the plane along the axis, m the slope
CONE_R, CONE_H, Z0, M = 0.5, 1.2, 0.5, 0.4


def _cone_above():
    k = CONE_R / CONE_H
    c = CONE_H - Z0
    return PI * k * k * c**3 / (3.0 * (1.0 - k * k * M * M) ** 1.5)


MAJOR, MINOR = 0.6, 0.25


def _torus_less_half_space():
    # gap 2's ring torus (two half-arc faces) less its half space below a tilted plane,
    # whose volume `below` integrates exactly by slices. (A torus revolved from one full
    # circle, cut by a plane through its centre, fails in the kernel: backlog.)
    import test_gap2_torus_plane as G

    make, slices, zrange, v = G.KINDS["convex"]
    theta, d = G.GENERAL["convex-two-curves"][1:3]
    return (lambda: js.difference(make(), G.half_space(theta, d)), v - G.below(slices, zrange, theta, d))


def _shoelace(pts):
    return 0.5 * sum(pts[i][0] * pts[(i + 1) % len(pts)][1] - pts[(i + 1) % len(pts)][0] * pts[i][1] for i in range(len(pts)))


def _bezier_area():
    # Green's theorem over each side, exactly: the integral of x dy - y dx over a Bezier
    # is a polynomial in t; integrate it with Gauss-Legendre (exact for these degrees)
    sides = [
        [(-1.0, -0.5), (0.0, -1.0), (1.0, -0.5)],
        [(1.0, -0.5), (1.3, -0.2), (1.3, 0.2), (1.0, 0.5)],
        [(1.0, 0.5), (0.0, 1.0), (-1.0, 0.5)],
        [(-1.0, 0.5), (-1.3, 0.2), (-1.3, -0.2), (-1.0, -0.5)],
    ]
    nodes = [(-0.9061798459386640, 0.2369268850561891), (-0.5384693101056831, 0.4786286704993665),
             (0.0, 0.5688888888888889), (0.5384693101056831, 0.4786286704993665),
             (0.9061798459386640, 0.2369268850561891)]
    area = 0.0
    for pts in sides:
        n = len(pts) - 1
        for x, w in nodes:
            t = 0.5 * (x + 1.0)
            p = [0.0, 0.0]
            d = [0.0, 0.0]
            for i, q in enumerate(pts):
                b = math.comb(n, i) * t**i * (1 - t) ** (n - i)
                db = math.comb(n, i) * (i * t ** (i - 1) * (1 - t) ** (n - i) if i else 0.0) - math.comb(n, i) * (
                    (n - i) * t**i * (1 - t) ** (n - i - 1) if n - i else 0.0
                )
                for k in range(2):
                    p[k] += b * q[k]
                    d[k] += db * q[k]
            area += 0.5 * w * 0.5 * (p[0] * d[1] - p[1] * d[0])
    return area


HEXAGON = [(1.0, 0.0), (0.6, 0.7), (-0.5, 0.8), (-1.0, 0.0), (-0.6, -0.7), (0.5, -0.8)]

PARTS = {
    # name -> (build, closed-form volume)
    "plane": _halved(lambda: js.cuboid(1.0, 1.4, 0.8).translate(-0.5, -0.7, -0.4), (0.0, 0.0, 0.0), 1.0 * 1.4 * 0.8),
    "cylinder": _halved(
        lambda: js.cylinder(0.5, 1.2).translate(0.0, 0.0, -0.6), (0.0, 0.0, 0.0), PI * 0.25 * 1.2
    ),
    "cone": (
        lambda: js.intersection(js.cone(CONE_R, CONE_H), above((-M, 0.0, 1.0), Z0 / math.sqrt(1.0 + M * M))),
        _cone_above(),
    ),
    "sphere": _halved(lambda: js.sphere(0.7), (0.0, 0.0, 0.0), 4.0 / 3.0 * PI * 0.7**3),
    "torus": _torus_less_half_space(),
    "ex-line": _ex(_polygon, _shoelace(HEXAGON)),
    "ex-arc": _ex(_stadium, 1.0 * 0.8 + PI * 0.4**2),
    # a scaled cylinder, as the corpus builds an elliptic prism (an extruded closed
    # ellipse path cut through its centre fails in the kernel: backlog)
    "ex-ellipse": _halved(
        lambda: js.cylinder(0.5, H).translate(0.0, 0.0, -H / 2).scale(1.8, 1.0, 1.0), (0.0, 0.0, 0.0), PI * 0.9 * 0.5 * H
    ),
    "ex-bezier": _ex(_beziers, _bezier_area()),
}



# the parts whose pcurves include fitted ones: a plane section of a curved surface
FITTED = {"cylinder", "cone", "sphere", "torus", "ex-arc", "ex-ellipse"}

# the STEP surface each part must carry
SURFACE_OF = {
    "plane": "PLANE",
    "cylinder": "CYLINDRICAL_SURFACE",
    "cone": "CONICAL_SURFACE",
    "sphere": "SPHERICAL_SURFACE",
    "torus": "TOROIDAL_SURFACE",
    "ex-line": "PLANE",
    "ex-arc": "CYLINDRICAL_SURFACE",
    "ex-ellipse": "SURFACE_OF_LINEAR_EXTRUSION",
    "ex-bezier": "SURFACE_OF_LINEAR_EXTRUSION",
}

# ------------------------------------------------------------------ the checks


def export(node, tmp_path):
    path = tmp_path / "part.step"
    node.export_step(str(path))
    return path, path.read_text()


def edge_forms(step, skip_points=()):
    """Check decision 1's form; return the kinds of the written pcurves that OCP is
    compared on (a Counter: not on planes, not of edges ending at `skip_points`) and the
    number of fitted ones."""
    from step_reader import Geometry

    geo = Geometry(step)
    faces_of = {}  # EDGE_CURVE id -> the ADVANCED_FACEs using it (with repeats)
    for face in step.of_type("ADVANCED_FACE"):
        for bref in face.args[1]:
            loop = step.get(step.get(bref).args[1])
            if loop.type != "EDGE_LOOP":
                continue
            for oref in loop.args[1]:
                faces_of.setdefault(step.get(oref).args[3].n, []).append(face)
    kinds = Counter()
    fitted = 0
    for n, faces in faces_of.items():
        edge = step.get(js_ref(n))
        geom = step.get(edge.args[3])
        assert geom.type in ("SURFACE_CURVE", "SEAM_CURVE", "INTERSECTION_CURVE"), (n, geom.type)
        assert geom.args[3] == "CURVE_3D", (n, geom.args[3])
        pcs = [step.get(r) for r in geom.args[2]]
        assert [p.type for p in pcs] == ["PCURVE", "PCURVE"], (n, [p.type for p in pcs])
        assert len(faces) == 2, (n, len(faces))
        seam = faces[0].n == faces[1].n
        assert (geom.type == "SEAM_CURVE") == seam, (n, geom.type)
        # each face's surface carries one of the edge's pcurves (a seam's both)
        assert sorted(p.args[1].n for p in pcs) == sorted(f.args[2].n for f in faces), n
        ends = [geo.vertex(edge.args[1]), geo.vertex(edge.args[2])]
        at_pole = any(math.dist(e, q) <= 1e-9 * max(1.0, math.hypot(*q)) for e in ends for q in skip_points)
        for p in pcs:
            rep = step.get(p.args[2])
            assert rep.type == "DEFINITIONAL_REPRESENTATION"
            c2 = step.get(rep.args[1][0])
            if "B_SPLINE_CURVE_WITH_KNOTS" in c2.types() and len(c2.args[2]) > 4:
                fitted += 1
            if at_pole or step.get(p.args[1]).type == "PLANE":
                continue
            if c2.type == "LINE":
                kinds["Geom2d_Line"] += 1
            elif c2.type == "CIRCLE":
                kinds["Geom2d_Circle"] += 1
            elif c2.type == "ELLIPSE":
                kinds["Geom2d_Ellipse"] += 1
            else:
                assert "B_SPLINE_CURVE_WITH_KNOTS" in c2.types(), c2.type
                poles = len(c2.args[2])
                assert poles <= 1000
                kinds[("Geom2d_BSplineCurve", poles)] += 1
    return kinds, fitted


def js_ref(n):
    from step_reader import Ref

    return Ref(n)


def _point(v):
    p = BRep_Tool.Pnt_s(v)
    return (p.X(), p.Y(), p.Z())


def degenerate_points(shape):
    """Where OCP has degenerate edges: the poles and apexes."""
    pts = []
    ex = TopExp_Explorer(shape, TopAbs_EDGE)
    while ex.More():
        edge = TopoDS.Edge(ex.Current())
        if BRep_Tool.Degenerated_s(edge):
            pts.append(_point(TopExp.FirstVertex_s(edge)))
        ex.Next()
    return pts


def ocp_pcurves(shape, skip_points=()):
    """The kinds of the pcurves OCP holds, per edge use: not on planes, not of degenerate
    edges or edges ending at `skip_points`."""
    kinds = Counter()
    fx = TopExp_Explorer(shape, TopAbs_FACE)
    while fx.More():
        face = TopoDS.Face(fx.Current())
        if isinstance(BRep_Tool.Surface_s(face), Geom_Plane):
            fx.Next()
            continue
        ex = TopExp_Explorer(face, TopAbs_EDGE)
        while ex.More():
            edge = TopoDS.Edge(ex.Current())
            ends = [_point(TopExp.FirstVertex_s(edge)), _point(TopExp.LastVertex_s(edge))]
            at_pole = any(math.dist(e, q) <= 1e-9 * max(1.0, math.hypot(*q)) for e in ends for q in skip_points)
            if not BRep_Tool.Degenerated_s(edge) and not at_pole:
                c2 = BRep_Tool.CurveOnSurface_s(edge, face, 0.0, 0.0)
                name = type(c2).__name__
                if isinstance(c2, Geom2d_BSplineCurve):
                    kinds[(name, c2.NbPoles())] += 1
                else:
                    kinds[name] += 1
            ex.Next()
        fx.Next()
    return kinds


def check_part(node, volume, s, tmp_path, solids=1, surface=None, rel=None):
    node = node.scale(s, s, s) if s != 1.0 else node
    path, text = export(node, tmp_path)
    step = StepFile(text)
    if surface is not None:
        assert step.of_type(surface), f"no {surface} in the file"
    problems = check(step, kernel_faces=node.faces(), kernel_solids=solids)
    assert problems == [], problems
    shape, ocp_solids, ocp_volume = read_step(path)
    assert is_valid(shape)
    assert ocp_solids == solids
    poles = degenerate_points(shape)
    written, fitted = edge_forms(step, poles)
    assert ocp_pcurves(shape, poles) == written
    if rel is None:
        rel = 1e-5 if "INTERSECTION_CURVE" in text else 1e-6
    assert ocp_volume == pytest.approx(volume * s**3, rel=rel)
    return step, fitted


# ------------------------------------------------------------------ the tests


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name", sorted(PARTS))
def test_a_part_per_surface_kind(name, s, tmp_path):
    build, volume = PARTS[name]
    _, fitted = check_part(build(), volume, s, tmp_path, surface=SURFACE_OF[name])
    if name in FITTED:
        assert fitted > 0, "the tilted cut gives no fitted pcurve"
    else:
        # a plane cuts a planar or Bezier wall in a line or an affine image of the profile
        assert fitted == 0


SEAMED = {
    # a torus revolved from one full circle: one face, closed by two seams, one in u and
    # one in v. (An extruded full circle has a seamed wall too; `Node.faces()` describes
    # it since 2026-12-18, but this table holds only the torus.)
    "torus": (lambda: _torus(MAJOR, MINOR), 2.0 * PI**2 * MAJOR * MINOR**2),
}


@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name", sorted(SEAMED))
def test_a_seam_carries_both_sides(name, s, tmp_path):
    build, volume = SEAMED[name]
    step, _ = check_part(build(), volume, s, tmp_path)
    seams = step.of_type("SEAM_CURVE")
    assert seams
    for sc in seams:
        a, b = (step.get(step.get(r).args[2]) for r in sc.args[2])
        # the two sides are one line a period apart: across the seam, one of the
        # surface's parameters differs by 2 pi
        la, lb = step.get(a.args[1][0]), step.get(b.args[1][0])
        assert la.type == lb.type == "LINE"
        pa = step.get(la.args[1]).args[1]
        pb = step.get(lb.args[1]).args[1]
        gaps = sorted(abs(x - y) for x, y in zip(pa, pb))
        assert gaps[0] == pytest.approx(0.0, abs=1e-12 * max(1.0, s)) and gaps[1] == pytest.approx(2.0 * PI, abs=1e-9)


# ------------------------------------------------------------------ the B-spline surface

# Gap 4's rational B-spline surfaces (step 3), under run 1's rotate-scale map (oblique
# semi-diameters) and cut by a plane: every pcurve on them is fitted in the rational
# form's (s, t). The closed forms are gap 4's: the ellipsoid's cap, and the cone's and
# torus's volume below a plane pulled back to their unmapped frame (OCP's own, on
# circular solids it reads exactly).


def _bspline_parts():
    import test_gap4_cone_torus as C
    import test_gap4_ellipsoid as E

    name = "rotate-scale"

    def pushed(n_local, d_local):
        length = math.sqrt(sum(x * x for x in n_local))
        return C.push_forward(name, [x / length for x in n_local], d_local / length)

    def half_disc():
        r = E.R
        return js.Path2D().start_contour(0.0, -r).arc_to(0.0, 0.0, r, -PI / 2, PI / 2).close().finish()

    cone_plane = pushed(*C.CONE_PLANES["hyperbola"])
    torus_plane = pushed(*C.TORUS_PLANES["tilted"])
    return {
        # name -> (build, closed-form volume, the kernel's face kind)
        "ellipsoid": (
            lambda: js.intersection(E.ellipsoid(name), E.prism()),
            E.ellipsoid_below(name, *E.PRISM_PLANE),
            "ellipsoid",
        ),
        # run 1's revolved ellipsoid: a half disc revolved, then mapped
        "revolved-ellipsoid": (
            lambda: js.intersection(E.apply_map(js.revolve(half_disc()), name).translate(*E.CENTER), E.prism()),
            E.ellipsoid_below(name, *E.PRISM_PLANE),
            "ellipsoid",
        ),
        "elliptic-cone": (
            lambda: js.intersection(C.elliptic_cone(name), C.cutter(*cone_plane)),
            C.cone_below(name, *cone_plane),
            "elliptic cone",
        ),
        "elliptic-torus": (
            lambda: js.intersection(C.elliptic_torus(name), C.cutter(*torus_plane)),
            C.torus_below(name, *torus_plane),
            "elliptic torus",
        ),
    }


BSPLINE_PARTS = _bspline_parts()


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name", sorted(BSPLINE_PARTS))
def test_a_part_on_the_bspline_surface(name, s, tmp_path):
    """Within 1e-5 of the closed form (run 1's bar for the revolved ellipsoid)."""
    build, volume, kind = BSPLINE_PARTS[name]
    node = build()
    assert kind in [f["surface"] for f in node.faces()]
    step, fitted = check_part(node, volume, s, tmp_path, surface="RATIONAL_B_SPLINE_SURFACE", rel=1e-5)
    assert fitted > 0


OFFSET = (0.31, 0.23, 0.17)  # the grid's overlap


def _lens_volume(r, d):
    return PI * (4.0 * r + d) * (2.0 * r - d) ** 2 / 12.0


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("op", ["intersection", "union", "a-b"])
def test_g5_lens(op, s, tmp_path):
    """G-5: two spheres in the grid's overlap; OCP read 2.8e-5 off without pcurves."""
    a = js.sphere(0.5)
    b = js.sphere(0.5).translate(*OFFSET)
    lens = _lens_volume(0.5, math.dist((0, 0, 0), OFFSET))
    ball = 4.0 / 3.0 * PI * 0.125
    node, volume = {
        "intersection": (js.intersection(a, b), lens),
        "union": (js.union(a, b), 2 * ball - lens),
        "a-b": (js.difference(a, b), ball - lens),
    }[op]
    check_part(node, volume, s, tmp_path)


# ------------------------------------------------------------------ the reader


def _moved_pcurve(text, edge_type, curve_type):
    """The file with one pcurve moved: the first 2D point of a `curve_type` pcurve, on a
    curved surface, of an edge of `edge_type`, shifted by 0.01 in u."""
    import re

    step = StepFile(text)
    for e in step.of_type(edge_type):
        for r in e.args[2]:
            pc = step.get(r)
            if step.get(pc.args[1]).type == "PLANE":
                continue
            c2 = step.get(step.get(pc.args[2]).args[1][0])
            if curve_type not in c2.types():
                continue
            pt = c2.args[1] if c2.type == "LINE" else c2.args[2][len(c2.args[2]) // 2]
            u, v = step.get(pt).args[1]
            line = re.compile(rf"^#{pt.n} = CARTESIAN_POINT\('[^']*',\([^)]*\)\);$", re.M)
            assert len(line.findall(text)) == 1
            return line.sub(f"#{pt.n} = CARTESIAN_POINT('',({u + 0.01!r},{v!r}));", text)
    raise AssertionError(f"no {curve_type} pcurve of a {edge_type}")


@pytest.mark.parametrize(
    "part,edge_type,curve_type",
    [
        ("sphere", "SURFACE_CURVE", "LINE"),  # an exact pcurve: a meridian
        ("sphere", "SURFACE_CURVE", "B_SPLINE_CURVE_WITH_KNOTS"),  # a fitted one: the cut
        ("torus", "INTERSECTION_CURVE", "B_SPLINE_CURVE_WITH_KNOTS"),  # a numeric edge's
    ],
)
def test_the_reader_finds_a_wrong_pcurve(part, edge_type, curve_type, tmp_path):
    """Step 4: the reader holds every pcurve to its 3D curve, within half the declared
    uncertainty; a pcurve moved by 0.01 is reported."""
    build, _ = PARTS[part]
    node = build()
    _, text = export(node, tmp_path)
    assert check(StepFile(text), kernel_faces=node.faces(), kernel_solids=1) == []
    bad = _moved_pcurve(text, edge_type, curve_type)
    problems = check(StepFile(bad), kernel_faces=node.faces(), kernel_solids=1)
    assert any("pcurve" in p for p in problems), problems
