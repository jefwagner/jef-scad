"""STEP export of numeric intersection edges as ``INTERSECTION_CURVE``s, read back twice.

A curved x curved boolean whose section has no closed form leaves edges on a
``NumericCurve``. The exporter writes each as ``INTERSECTION_CURVE`` with master
representation ``.CURVE_3D.``: a cubic B-spline fitted at export time, and the two surfaces
it lies on (``spec/meshing-export.md`` §6.4). Each part here, at three scales:

- validates in ``step_reader.py``, which also holds every ``INTERSECTION_CURVE`` to its two
  faces' surfaces and samples its B-spline densely (16 points per knot span) against both
  within the file's declared uncertainty;
- reads in OCP as one valid solid, with OCP's volume within 1e-5 relative of the same CSG
  built in OCP (``BRepPrimAPI``, ``BRepAlgoAPI``) and measured by OCP: the oracle of
  decision 6 of the 2026-12-15 goal.

Volumes are integrated adaptively (``VolumeProperties`` with an error bound) on both
sides, so OCP's default integration error isn't measured. Where a closed form exists (the
Steinmetz solid, crossing cylinders by an elliptic integral) the read-back is also held to
it, more tightly: OCP's own boolean of crossing cylinders is the less accurate side.
"""

import functools
import math

import pytest

OCP = pytest.importorskip("OCP")

from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse  # noqa: E402
from OCP.BRepCheck import BRepCheck_Analyzer  # noqa: E402
from OCP.BRepGProp import BRepGProp  # noqa: E402
from OCP.BRepPrimAPI import (  # noqa: E402
    BRepPrimAPI_MakeCone,
    BRepPrimAPI_MakeCylinder,
    BRepPrimAPI_MakeSphere,
)
from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt  # noqa: E402
from OCP.GProp import GProp_GProps  # noqa: E402
from OCP.IFSelect import IFSelect_RetDone  # noqa: E402
from OCP.STEPControl import STEPControl_Reader  # noqa: E402
from OCP.TopAbs import TopAbs_SOLID  # noqa: E402
from OCP.TopExp import TopExp_Explorer  # noqa: E402

import jef_scad as js  # noqa: E402
from step_reader import StepFile, check  # noqa: E402

PI = math.pi
SCALES = [1.0, 1e-3, 1e3]

# ------------------------------------------------------------------ the parts, twice


def cyl_z(r, h=4.0):
    return js.cylinder(radius=r, height=h).translate(0, 0, -h / 2)


def cyl_x(r, h=4.0, y=0.0, z=0.0):
    return js.cylinder(radius=r, height=h).rotate_y(PI / 2).translate(-h / 2, y, z)


def ocp_cyl_z(r, h=4.0, z0=None):
    z0 = -h / 2 if z0 is None else z0
    return BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(0, 0, z0), gp_Dir(0, 0, 1)), r, h).Shape()


def ocp_cyl_x(r, h=4.0, y=0.0, z=0.0):
    return BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(-h / 2, y, z), gp_Dir(1, 0, 0)), r, h).Shape()


def steinmetz_truncated():
    a = js.cylinder(radius=1.0, height=1.0).translate(0.0, 0.0, -0.5)
    b = js.cylinder(radius=1.0, height=4.0).rotate_y(PI / 2).translate(-2.0, 0.0, 0.0)
    return js.intersection(a, b)


# name -> (the jef-scad part, the same CSG in OCP)
PARTS = {
    "crossing-cylinders-union": (
        lambda: js.union(cyl_z(1.0), cyl_x(0.6)),
        lambda: BRepAlgoAPI_Fuse(ocp_cyl_z(1.0), ocp_cyl_x(0.6)).Shape(),
    ),
    "crossing-cylinders-difference": (
        lambda: js.difference(cyl_z(1.0), cyl_x(0.6)),
        lambda: BRepAlgoAPI_Cut(ocp_cyl_z(1.0), ocp_cyl_x(0.6)).Shape(),
    ),
    "sphere-minus-crossing-cylinder": (
        lambda: js.difference(js.sphere(1.0), cyl_x(0.4, y=0.3)),
        lambda: BRepAlgoAPI_Cut(BRepPrimAPI_MakeSphere(1.0).Shape(), ocp_cyl_x(0.4, y=0.3)).Shape(),
    ),
    "cone-minus-crossing-cylinder": (
        lambda: js.difference(js.cone(radius=1.0, height=2.0), cyl_x(0.3, z=0.7)),
        lambda: BRepAlgoAPI_Cut(
            BRepPrimAPI_MakeCone(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), 1.0, 0.0, 2.0).Shape(),
            ocp_cyl_x(0.3, z=0.7),
        ).Shape(),
    ),
    "steinmetz": (
        lambda: js.intersection(cyl_z(1.0), cyl_x(1.0)),
        lambda: BRepAlgoAPI_Common(ocp_cyl_z(1.0), ocp_cyl_x(1.0)).Shape(),
    ),
    # the +z cylinder is short: the section ends in its caps (decision 5's example of a
    # curve through a singular point, which the fit follows)
    "steinmetz-truncated": (
        steinmetz_truncated,
        lambda: BRepAlgoAPI_Common(ocp_cyl_z(1.0, h=1.0), ocp_cyl_x(1.0)).Shape(),
    ),
}


def _cap(r1, r2, n=4000):
    """Volume common to cylinders of radii r1 >= r2 whose axes cross at right angles:
    the integral of 4 sqrt(r1^2 - y^2) sqrt(r2^2 - y^2) over |y| < r2 (an elliptic integral),
    by the midpoint rule in y = r2 sin(th), which converges geometrically (the integrand
    is smooth and periodic)."""
    h = PI / n
    total = 0.0
    for k in range(n):
        th = -PI / 2 + (k + 0.5) * h
        total += 4 * math.sqrt(r1 * r1 - (r2 * math.sin(th)) ** 2) * r2 * r2 * math.cos(th) ** 2 * h
    return total


CLOSED_FORMS = {
    "steinmetz": lambda: 16.0 / 3.0,
    "crossing-cylinders-union": lambda: PI * 4.0 + PI * 0.36 * 4.0 - _cap(1.0, 0.6),
    "crossing-cylinders-difference": lambda: PI * 4.0 - _cap(1.0, 0.6),
}


def ocp_volume(shape):
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props, 1e-10, True)
    return props.Mass()


@functools.cache
def oracle(name):
    """OCP's volume of the part built in OCP, at scale 1."""
    return ocp_volume(PARTS[name][1]())


def read_ocp(path):
    reader = STEPControl_Reader()
    assert reader.ReadFile(str(path)) == IFSelect_RetDone
    assert reader.TransferRoots() > 0
    shape = reader.OneShape()
    assert not shape.IsNull()
    solids = 0
    ex = TopExp_Explorer(shape, TopAbs_SOLID)
    while ex.More():
        solids += 1
        ex.Next()
    return shape, solids


def export(node, tmp_path):
    path = tmp_path / "part.step"
    node.export_step(str(path))
    return path, path.read_text()


# ------------------------------------------------------------------------- the tests


def test_the_crossing_cylinder_closed_form_is_converged():
    assert _cap(1.0, 1.0) == pytest.approx(16.0 / 3.0, rel=1e-12)
    assert _cap(1.0, 0.6, n=2000) == pytest.approx(_cap(1.0, 0.6), rel=1e-13)


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name", sorted(PARTS))
def test_numeric_edges_export_as_intersection_curves(name, s, tmp_path):
    node = PARTS[name][0]()
    if s != 1.0:
        node = node.scale(s, s, s)
    path, text = export(node, tmp_path)
    step = StepFile(text)

    # the file: INTERSECTION_CURVEs of B-splines, all valid in the independent reader
    curves = step.of_type("INTERSECTION_CURVE")
    assert curves, "no numeric edge was written"
    for ic in curves:
        assert ic.args[3] == "CURVE_3D"
        spline = step.get(ic.args[1])
        assert "B_SPLINE_CURVE_WITH_KNOTS" in spline.types()
        assert len(spline.args[2]) <= 1000
    # the bounds come from a mesh: every part meshes (crossing-cylinders-difference since
    # the mesher-causes run, item (b))
    problems = check(
        step,
        kernel_faces=node.faces(),
        kernel_solids=node.num_solids(),
        kernel_bounds=node.mesh().bounds(),
    )
    assert problems == []

    # OCP: one valid solid of the oracle's volume
    shape, solids = read_ocp(path)
    assert BRepCheck_Analyzer(shape).IsValid()
    assert solids == 1
    volume = ocp_volume(shape) / s**3
    assert volume == pytest.approx(oracle(name), rel=1e-5)
    if name in CLOSED_FORMS:
        assert volume == pytest.approx(CLOSED_FORMS[name](), rel=1e-8)


def test_a_sphere_sphere_lens_has_no_numeric_edge(tmp_path):
    """The goal's lens case: two spheres meet in an exact circle, so nothing is fitted."""
    node = js.intersection(js.sphere(1.0), js.sphere(1.0).translate(1.0, 0, 0))
    path, text = export(node, tmp_path)
    step = StepFile(text)
    assert not step.of_type("INTERSECTION_CURVE")
    assert check(step, kernel_faces=node.faces(), kernel_solids=1) == []
    shape, solids = read_ocp(path)
    assert BRepCheck_Analyzer(shape).IsValid() and solids == 1
    # the lens of two unit spheres a unit apart: pi (4r + d)(2r - d)^2 / 12
    assert ocp_volume(shape) == pytest.approx(5.0 * PI / 12.0, rel=1e-6)


# ------------------------------------- the reader's INTERSECTION_CURVE checks have teeth


def _crossing_file(tmp_path):
    _, text = export(PARTS["crossing-cylinders-difference"][0](), tmp_path)
    return text


def _entity_line(text, n):
    return next(line for line in text.splitlines() if line.startswith(f"#{n} ="))


def test_the_reader_accepts_the_unaltered_file(tmp_path):
    assert check(StepFile(_crossing_file(tmp_path))) == []


def test_the_reader_rejects_a_b_spline_off_its_surfaces(tmp_path):
    text = _crossing_file(tmp_path)
    step = StepFile(text)
    ic = step.of_type("INTERSECTION_CURVE")[0]
    spline = step.get(ic.args[1])
    # move one interior control point by 1e-6 along each axis: far beyond the declared
    # uncertainty, but within the 1e-6 relative slack of the reader's generic edge checks
    ref = spline.args[2][len(spline.args[2]) // 2]
    line = _entity_line(text, ref.n)
    x, y, z = StepFile(text).get(ref).args[1]
    moved = f"#{ref.n} = CARTESIAN_POINT('',({x + 1e-6!r},{y + 1e-6!r},{z + 1e-6!r}));"
    problems = check(StepFile(text.replace(line, moved)))
    assert any("off a surface" in p for p in problems), problems


def test_the_reader_rejects_the_wrong_surfaces(tmp_path):
    text = _crossing_file(tmp_path)
    step = StepFile(text)
    ics = step.of_type("INTERSECTION_CURVE")
    planes = step.of_type("PLANE")
    ic = ics[0]
    line = _entity_line(text, ic.n)
    wrong = line.replace(f"#{ic.args[2][1].n})", f"#{planes[0].n})")
    assert wrong != line
    problems = check(StepFile(text.replace(line, wrong)))
    assert any("not its faces'" in p or "off a surface" in p for p in problems), problems


def test_the_reader_rejects_a_pcurve_master_representation(tmp_path):
    text = _crossing_file(tmp_path)
    ic = StepFile(text).of_type("INTERSECTION_CURVE")[0]
    line = _entity_line(text, ic.n)
    problems = check(StepFile(text.replace(line, line.replace(".CURVE_3D.", ".PCURVE_S1."))))
    assert any("master representation" in p for p in problems), problems
