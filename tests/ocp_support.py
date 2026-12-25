"""Reading jef-scad's STEP files back with OCP, the OpenCascade kernel, for the tests.

Import it after ``pytest.importorskip("OCP")``: it imports OCP at load time.
"""

from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer

# the relative error bound of OCP's adaptive volume integration: OCP's default
# integration alone can be off by about 2e-7 on curved faces
VOLUME_EPS = 1e-10


def read_step(path):
    """Read a STEP file with OCP: (shape, number of solids, volume).

    The volume is integrated adaptively, to `VOLUME_EPS`. Raises `ValueError` when OCP
    cannot read or transfer the file.
    """
    reader = STEPControl_Reader()
    if reader.ReadFile(str(path)) != IFSelect_RetDone:
        raise ValueError("OCP cannot read the file")
    if reader.TransferRoots() <= 0:
        raise ValueError("OCP transfers no shape from the file")
    shape = reader.OneShape()
    if shape.IsNull():
        raise ValueError("OCP reads a null shape")
    solids = 0
    ex = TopExp_Explorer(shape, TopAbs_SOLID)
    while ex.More():
        solids += 1
        ex.Next()
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props, VOLUME_EPS, False)
    return shape, solids, props.Mass()


def is_valid(shape):
    return BRepCheck_Analyzer(shape).IsValid()
