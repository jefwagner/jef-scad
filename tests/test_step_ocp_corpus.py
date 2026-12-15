"""The STEP corpus of ``test_step_export.py`` read back by OCP, the OpenCascade kernel.

Every corpus part, at the three scales of that file, is exported by jefscad and read by
OCP's ``STEPControl_Reader``. The shape must be valid (``BRepCheck_Analyzer``), hold the
part's number of solids, and have OCP's volume within 1e-6 relative of an oracle.

Oracles (decision 6 of the 2026-12-15 goal; never jefscad's ``volume()``, which measures a
mesh): every part's volume is a closed form written out in ``ORACLES``. The parts with
glyphs or Bezier outlines are a closed form too: an extrusion's volume is its height times
its outline's area, and the area comes from Green's theorem over the outline's own segments
(lines, arcs and Bezier curves, integrated exactly here, not by jefscad's ``Path2D.area``).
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

import jefscad as js  # noqa: E402
from test_step_export import CORPUS, FONT, stadium  # noqa: E402

PI = math.pi

# ------------------------------------------------------------- exact outline areas

# Gauss-Legendre, 5 points: exact for polynomials up to degree 9 (a cubic Bezier's
# x y' - y x' has degree 5)
_GL = [
    (0.0, 128.0 / 225.0),
    (-math.sqrt(5.0 - 2.0 * math.sqrt(10.0 / 7.0)) / 3.0, (322.0 + 13.0 * math.sqrt(70.0)) / 900.0),
    (math.sqrt(5.0 - 2.0 * math.sqrt(10.0 / 7.0)) / 3.0, (322.0 + 13.0 * math.sqrt(70.0)) / 900.0),
    (-math.sqrt(5.0 + 2.0 * math.sqrt(10.0 / 7.0)) / 3.0, (322.0 - 13.0 * math.sqrt(70.0)) / 900.0),
    (math.sqrt(5.0 + 2.0 * math.sqrt(10.0 / 7.0)) / 3.0, (322.0 - 13.0 * math.sqrt(70.0)) / 900.0),
]


def _bezier_green(pts):
    """The integral of (x dy - y dx) / 2 along a Bezier curve, exact by quadrature."""
    n = len(pts) - 1

    def at(t, ps):
        ps = list(ps)
        while len(ps) > 1:
            ps = [((1 - t) * a[0] + t * b[0], (1 - t) * a[1] + t * b[1]) for a, b in zip(ps, ps[1:])]
        return ps[0]

    deriv = [(n * (b[0] - a[0]), n * (b[1] - a[1])) for a, b in zip(pts, pts[1:])]
    total = 0.0
    for x, w in _GL:
        t = 0.5 * (x + 1.0)
        p = at(t, pts)
        d = at(t, deriv)
        total += 0.5 * w * (p[0] * d[1] - p[1] * d[0])
    return 0.5 * total


def _segment_green(s):
    if s["type"] == "line":
        return _bezier_green([s["p0"], s["p1"]])
    if s["type"] == "quad":
        return _bezier_green([s["p0"], s["p1"], s["p2"]])
    if s["type"] == "cubic":
        return _bezier_green([s["p0"], s["p1"], s["p2"], s["p3"]])
    if s["type"] == "arc":
        (cx, cy), r, t0, t1 = s["center"], s["radius"], s["t0"], s["t1"]
        return 0.5 * (
            r * r * (t1 - t0) + cx * r * (math.sin(t1) - math.sin(t0)) - cy * r * (math.cos(t1) - math.cos(t0))
        )
    raise ValueError(f"no exact area for a {s['type']} segment")


def outline_area(path):
    """The area enclosed by a closed Path2D (holes subtracted), by Green's theorem."""
    total = sum(_segment_green(s) for c in path.to_payload()["contours"] for s in c["segments"])
    return abs(total)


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
