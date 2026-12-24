"""STEP files read back by a real CAD kernel: OCP, the OpenCascade kernel behind FreeCAD.

A smoke test for the beta's STEP check (decision 5 in notes/remaining-work.md): two
primitives exported by jef-scad, read by OCP's STEPControl_Reader, must be valid shapes
(BRepCheck_Analyzer) with the exact volume. The corpus read-back is a later goal.

jef-scad's own volume() measures a mesh, so the reference is the solid's closed form.
"""

import math

import pytest

OCP = pytest.importorskip("OCP")

from OCP.BRepCheck import BRepCheck_Analyzer  # noqa: E402
from OCP.BRepGProp import BRepGProp  # noqa: E402
from OCP.GProp import GProp_GProps  # noqa: E402
from OCP.IFSelect import IFSelect_RetDone  # noqa: E402
from OCP.STEPControl import STEPControl_Reader  # noqa: E402

import jef_scad as js  # noqa: E402

CASES = {
    "cuboid": (lambda: js.cuboid(1.0, 2.0, 3.0), 6.0),
    "cylinder": (lambda: js.cylinder(radius=1.0, height=2.0), 2.0 * math.pi),
}


@pytest.mark.parametrize("name", list(CASES))
def test_ocp_reads_step_with_exact_volume(name, tmp_path):
    build, volume = CASES[name]
    path = tmp_path / f"{name}.step"
    build().export_step(str(path))

    reader = STEPControl_Reader()
    assert reader.ReadFile(str(path)) == IFSelect_RetDone
    assert reader.TransferRoots() > 0
    shape = reader.OneShape()
    assert not shape.IsNull()
    assert BRepCheck_Analyzer(shape).IsValid()

    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props)
    assert props.Mass() == pytest.approx(volume, rel=1e-6)
