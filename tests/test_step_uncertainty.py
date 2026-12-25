"""The uncertainty a STEP file declares is the accuracy of the kernel's vertices.

``spec/meshing-export.md`` §6.4: a file declares, in ``UNCERTAINTY_MEASURE_WITH_UNIT``, the
kernel's vertex snap: its relative tolerance (1e-6) times the reference length of the
booleans that built the model (the diagonal of their operands' bounding box), never the
result's own diagonal alone. A vertex where a cut meets a seam can be that far off one of
its surfaces. The fitted ``INTERSECTION_CURVE`` B-splines stay at their own, tighter
tolerance (half of 1e-9 of the diagonal), which ``step_reader.py`` holds them to.
"""

import math

import pytest

import jef_scad as js
from step_reader import Geometry, Ref, StepFile, check

PI = math.pi
SNAP = 1e-6


def cyl_x(r, h=4.0, y=0.0, z=0.0):
    return js.cylinder(radius=r, height=h).rotate_y(PI / 2).translate(-h / 2, y, z)


def export(node, tmp_path):
    path = tmp_path / "part.step"
    node.export_step(str(path))
    return path.read_text()


def declared(step):
    return float(step.of_type("UNCERTAINTY_MEASURE_WITH_UNIT")[0].args[0].args[0])


def test_the_seam_vertex_is_within_the_declared_uncertainty(tmp_path):
    # the backlog's measured case: the vertex where the cut meets the sphere's seam is
    # exactly on the sphere but about 3.2e-9 off the cylinder, more than 1e-9 of the
    # diagonal (the uncertainty declared before)
    node = js.difference(js.sphere(1.0), cyl_x(0.4, y=0.3))
    step = StepFile(export(node, tmp_path))
    geo = Geometry(step)
    u = declared(step)
    # the kernel's reference box is that of the operands' vertices (a sphere's lie in the
    # plane y = 0), so it is no larger than the operands' geometric box, x in [-2, 2] and
    # y, z in [-1, 1], and no smaller than the result's own vertex box
    assert u <= SNAP * math.sqrt(24.0) * (1 + 1e-9)
    assert u >= SNAP * 4.0

    cylinders = step.of_type("CYLINDRICAL_SURFACE")
    assert len(cylinders) == 1
    cyl = geo.surface(Ref(cylinders[0].n))
    off = []
    for v in step.of_type("VERTEX_POINT"):
        p = geo.vertex(Ref(v.n))
        d = geo.surface_distance(cyl, p)
        if d < 1e-3:  # a vertex of the cut, not of the sphere's own seam
            off.append(d)
    assert off, "no vertex on the cylinder"
    worst = max(off)
    assert worst > 0.0
    assert worst < u, f"a vertex is {worst:.3g} off the cylinder, the file declares {u:.3g}"
    assert check(step) == []


def test_a_primitive_declares_the_snap_of_its_own_diagonal(tmp_path):
    step = StepFile(export(js.cuboid(1.0, 2.0, 2.0), tmp_path))
    assert declared(step) == pytest.approx(SNAP * 3.0, rel=1e-9)


def test_a_small_part_cut_by_a_large_tool_declares_the_tool_scene(tmp_path):
    # the result is a 1-unit cube minus a corner; the boolean snapped against the
    # tool's box as well ([0, 100.5] on each axis), so the file declares that
    tool = js.cuboid(100.0, 100.0, 100.0).translate(0.5, 0.5, 0.5)
    node = js.difference(js.cuboid(1.0, 1.0, 1.0), tool)
    step = StepFile(export(node, tmp_path))
    assert declared(step) == pytest.approx(SNAP * math.sqrt(3.0) * 100.5, rel=1e-9)
    assert check(step) == []


def test_the_reference_length_scales_with_the_result(tmp_path):
    part = js.difference(js.cuboid(2.0, 2.0, 2.0), js.cuboid(1.0, 1.0, 4.0).translate(0.5, 0.5, -1.0))
    base = declared(StepFile(export(part, tmp_path)))
    assert declared(StepFile(export(part.scale(1e3, 1e3, 1e3), tmp_path))) == pytest.approx(1e3 * base, rel=1e-9)
    # a rotation keeps it
    assert declared(StepFile(export(part.rotate_z(0.3), tmp_path))) == pytest.approx(base, rel=1e-9)


def test_a_union_of_imported_results_keeps_the_larger_reference(tmp_path):
    # the first boolean's operands span 10 units; the union with a far, small cube only
    # adds its own box
    big = js.difference(js.cuboid(10.0, 10.0, 10.0), js.cuboid(1.0, 1.0, 20.0).translate(1, 1, -5))
    step = StepFile(export(js.union(big, js.cuboid(1.0, 1.0, 1.0).translate(20, 0, 0)), tmp_path))
    # the union's own operand box: x in [0, 21], y and z in [0, 10]
    assert declared(step) >= SNAP * math.sqrt(21.0**2 + 10.0**2 + 10.0**2) * (1 - 1e-9)
