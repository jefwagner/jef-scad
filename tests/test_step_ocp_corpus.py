"""The STEP corpus of ``test_step_export.py`` read back by OCP, the OpenCascade kernel.

Every corpus part, at the three scales of that file, is exported by jef-scad and read by
OCP's ``STEPControl_Reader``. The shape must be valid (``BRepCheck_Analyzer``), hold the
part's number of solids, and have OCP's volume within 1e-6 relative of an oracle.

Oracles (decision 6 of the 2026-12-15 goal; never jef-scad's ``volume()``, which measures a
mesh): every part's volume is a closed form written out in ``ORACLES``. The parts with
glyphs or Bezier outlines are a closed form too: an extrusion's volume is its height times
its outline's area, and the area comes from Green's theorem over the outline's own segments
(lines, arcs and Bezier curves, integrated exactly here, not by jef-scad's ``Path2D.area``).
An engraving removes depth times the label's area from the box, since the label is placed
by a rigid frame.
"""

import math

import pytest

OCP = pytest.importorskip("OCP")

from OCP.BRepCheck import BRepCheck_Analyzer  # noqa: E402
from OCP.BRepGProp import BRepGProp  # noqa: E402
from OCP.GProp import GProp_GProps  # noqa: E402
from OCP.IFSelect import IFSelect_RetDone  # noqa: E402
from OCP.STEPControl import STEPControl_Reader  # noqa: E402
from OCP.TopAbs import TopAbs_SOLID  # noqa: E402
from OCP.TopExp import TopExp_Explorer  # noqa: E402

import jef_scad as js  # noqa: E402
from oracles import outline_area  # noqa: E402
from test_step_export import CORPUS, FONT, stadium  # noqa: E402

PI = math.pi

def _bezier_outline():
    return (
        js.Path2D()
        .start_contour(0, 0)
        .line_to(2, 0)
        .quad_to(3, 1, 2, 2)
        .cubic_to(1.5, 3, 0.5, 3, 0, 2)
        .close()
        .finish()
    )


def _label(ch, size):
    return js.font_text(FONT, ch, target_size=size, margin=0.1)


# ---------------------------------------------------------------------- the oracles

# name -> (closed-form volume at scale 1, number of solids); the parts are in
# test_step_export.py
ORACLES = {
    "box-with-a-bore": (lambda: 32.0 - PI * 0.25 * 2.0, 1),
    "cone": (lambda: PI * 1.0 * 2.0 / 3.0, 1),
    # the cone of radius 2, height 3 above z = 1.5: a cone of radius 1, height 1.5
    "cone-frustum": (lambda: PI * 1.0 * 1.5 / 3.0, 1),
    # the tetrahedron (0, 2e_i) and a tetrahedron from (1,1,1) over its slanted face
    "convex-hull": (lambda: 8.0 / 6.0 + 2.0 / 3.0, 1),
    "cuboid": (lambda: 6.0, 1),
    "cylinder": (lambda: 2.0 * PI, 1),
    "engraved-die": (lambda: 32.0 - 0.3 * outline_area(_label("A", 1.5)), 1),
    "extruded-bezier": (lambda: outline_area(_bezier_outline()), 1),
    "extruded-ellipse": (lambda: PI * 2.0 * 1.0 * 2.0, 1),
    "extruded-polygon": (lambda: 2.0, 1),
    "extruded-stadium": (lambda: outline_area(stadium()), 1),
    "glyph": (lambda: 0.5 * outline_area(js.font_text(FONT, "A", target_size=2.0, margin=0.0)), 1),
    # a disc of radius 3, height 1, less the part of the groove ring 2.8..3.2 inside it
    "grooved-disc": (lambda: 9.0 * PI - PI * (9.0 - 2.8**2) * 0.4, 1),
    "half-disc-notch": (lambda: 16.0 - PI * 0.25 / 2.0, 1),
    # a cylinder of radius 1, height 2, less a quarter of its lower half
    "mirrored": (lambda: 2.0 * PI - PI / 4.0, 1),
    "revolve-half-disc": (lambda: 4.0 * PI / 3.0, 1),
    "revolve-partial": (lambda: 0.75 * PI * (4.0 - 1.0), 1),
    "revolve-rectangle": (lambda: PI * (4.0 - 1.0), 1),
    "revolve-torus": (lambda: 2.0 * PI**2 * 3.0 * 1.0, 1),
    "rotated-boolean": (lambda: 2.0 + 2.0 - 1.0, 1),
    "rotated-revolve": (lambda: 0.75 * PI * (4.0 - 1.0), 1),
    "rotated-stretched-bore": (lambda: 2.0 * PI * (4.0 - 0.25) * 3.0, 1),
    "solid-with-a-void": (lambda: 64.0 - 1.0, 1),
    "sphere": (lambda: 4.0 * PI / 3.0, 1),
    "sphere-minus-box": (lambda: 7.0 / 8.0 * 4.0 * PI / 3.0, 1),
    # three quarters of a ball, less the half x > 0: half a ball
    "sphere-sweep-cut-through-the-axis": (lambda: 2.0 * PI / 3.0, 1),
    "stadium-with-a-hole": (lambda: outline_area(stadium()) - PI * 0.2**2, 1),
    "stretched": (lambda: 2.0 * (2.0 * PI - PI / 4.0), 1),
    "torus-halved": (lambda: PI**2 * 3.0, 1),
    # a torus swept through 1.83 pi, less the half y > 0: a sweep of 0.83 pi
    "torus-sweep-cut-through-the-axis": (lambda: 2.0 * PI**2 * 3.0 * 0.83 / 2.0, 1),
    "two-glyph-die": (
        lambda: 216.0 - 0.4 * (outline_area(_label("A", 3.0)) + outline_area(_label("B", 3.0))),
        1,
    ),
    "two-solids": (lambda: 2.0, 2),
}


def test_every_corpus_part_has_an_oracle():
    assert sorted(ORACLES) == sorted(CORPUS)


def test_the_outline_area_is_exact_on_known_shapes():
    assert outline_area(stadium()) == pytest.approx(2.0 + PI / 4.0, rel=1e-14)
    square = js.Path2D().start_contour(0, 0).line_to(2, 0).line_to(2, 2).line_to(0, 2).close().finish()
    assert outline_area(square) == pytest.approx(4.0, rel=1e-14)
    # a quadratic from (0,0) through control (1,2) to (2,0), closed by a line: 4/3 * 2 * 2 / 2
    hump = js.Path2D().start_contour(0, 0).quad_to(1, 2, 2, 0).close().finish()
    assert outline_area(hump) == pytest.approx(4.0 / 3.0, rel=1e-14)


# ------------------------------------------------------------------- reading in OCP


def read_ocp(path):
    """Read a STEP file with OCP: (shape, number of solids, volume)."""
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
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props)
    return shape, solids, props.Mass()


@pytest.mark.slow
@pytest.mark.parametrize("s", [1.0, 1e-3, 1e3])
@pytest.mark.parametrize("name", sorted(CORPUS))
def test_ocp_reads_the_corpus(name, s, tmp_path):
    volume, n_solids = ORACLES[name]
    node = CORPUS[name]()
    if s != 1.0:
        node = node.scale(s, s, s)
    path = tmp_path / "part.step"
    node.export_step(str(path))
    shape, solids, ocp_volume = read_ocp(path)
    assert BRepCheck_Analyzer(shape).IsValid()
    assert solids == n_solids
    assert ocp_volume == pytest.approx(volume() * s**3, rel=1e-6)
