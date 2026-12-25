"""The beta's required coincident cases (R4), pinned: union and A - B, 100%.

``notes/remaining-work.md``, Beta release, R4: planar (same size, contained, offset,
flush) and cylindrical (an equal-radius peg in a hole, a partial coaxial overlap), each
also under an oblique rotation and a mirror. Each case is checked three ways:

- **Volume** (decision 7 of the 2026-12-15 geometry-grid goal): never jef-scad's own
  ``volume()``. Every result is exported to STEP and read back by OCP, valid, with the
  kernel's solid count, and OCP's volume is held to a closed form within 1e-6 relative.
  The intersection is computed too, and the three ops obey inclusion-exclusion:
  vol(A u B) + vol(A n B) = vol A + vol B, vol(A - B) = vol A - vol(A n B).
- **The coincident-face rules** (decision 7 of the beta): a kissing union joins the solids
  and removes the shared face; A - B with kissing faces keeps A's face whole and discards
  B's; a kissing intersection is a clean empty result; a flush cut leaves no zero-thickness
  skin. Each is checked by OCP's point classifier at a point of the contact, mapped by the
  same frame as the solids: IN where a shared face must be gone, ON where A's face must
  stay, OUT where no skin may remain.
"""

import math

import pytest

OCP = pytest.importorskip("OCP")

from OCP.BRepCheck import BRepCheck_Analyzer  # noqa: E402
from OCP.BRepClass3d import BRepClass3d_SolidClassifier  # noqa: E402
from OCP.gp import gp_Pnt  # noqa: E402
from OCP.TopAbs import TopAbs_IN, TopAbs_ON, TopAbs_OUT  # noqa: E402

import jef_scad as js  # noqa: E402
from ocp_support import read_step  # noqa: E402

PI = math.pi
R = 0.3
H = PI * R * R  # a cylinder of radius R, height 1


def box(x0, y0, z0, x1, y1, z1):
    return js.cuboid(x1 - x0, y1 - y0, z1 - z0).translate(x0, y0, z0)


def cyl_z(z0, z1, r=R):
    return js.cylinder(radius=r, height=z1 - z0).translate(0, 0, z0)


def holed_box():
    return js.difference(box(-1, -1, 0, 1, 1, 1), cyl_z(-1, 2))


# name -> (A, B, vol A, vol B, vol A n B, the rule probes)
# A rule probe is (point, {op: expected classification}).
CASES = {
    # B the same size, standing on A's top: they share the whole face z = 1
    "planar-same-size": (
        lambda: box(0, 0, 0, 1, 1, 1),
        lambda: box(0, 0, 1, 1, 1, 2),
        1.0,
        1.0,
        0.0,
        [((0.5, 0.5, 1.0), {"union": "IN", "a-b": "ON"})],
    ),
    # B smaller, its bottom face contained in A's top face
    "planar-contained": (
        lambda: box(0, 0, 0, 1, 1, 1),
        lambda: box(0.25, 0.25, 1, 0.75, 0.75, 1.5),
        1.0,
        0.125,
        0.0,
        [((0.5, 0.5, 1.0), {"union": "IN", "a-b": "ON"})],
    ),
    # B offset, overhanging A's edge: they share part of the face z = 1
    "planar-offset": (
        lambda: box(0, 0, 0, 1, 1, 1),
        lambda: box(0.5, 0.25, 1, 1.5, 0.75, 1.5),
        1.0,
        0.25,
        0.0,
        [((0.75, 0.5, 1.0), {"union": "IN", "a-b": "ON"})],
    ),
    # B inside A with its top flush with A's top: a pocket with no skin over it
    "planar-flush": (
        lambda: box(0, 0, 0, 1, 1, 1),
        lambda: box(0.25, 0.25, 0.5, 0.75, 0.75, 1),
        1.0,
        0.125,
        0.125,
        [((0.5, 0.5, 1.0), {"union": "ON", "a-b": "OUT"})],
    ),
    # a peg of the hole's radius, its bottom cap flush with the hole's mouth, sticking out
    # of the top: the walls coincide over the box's height
    "cylinder-peg-in-hole": (
        holed_box,
        lambda: cyl_z(0.0, 1.5),
        4.0 - H,
        1.5 * H,
        0.0,
        [
            # the mouth, filled flush: one bottom face
            ((0.0, 0.0, 0.0), {"union": "ON", "a-b": "OUT"}),
            # the coincident walls are gone from the union, kept in A - B
            ((R, 0.0, 0.5), {"union": "IN", "a-b": "ON"}),
        ],
    ),
    # equal coaxial cylinders overlapping over half their length
    "cylinder-coaxial-partial": (
        lambda: cyl_z(0.0, 2.0),
        lambda: cyl_z(1.0, 3.0),
        2.0 * H,
        2.0 * H,
        H,
        [
            ((0.0, 0.0, 1.0), {"union": "IN", "a-b": "ON"}),
            ((0.0, 0.0, 2.0), {"union": "IN", "a-b": "OUT"}),
            ((R, 0.0, 0.5), {"union": "ON", "a-b": "ON"}),
        ],
    ),
}


def _rx(a, p):
    c, s = math.cos(a), math.sin(a)
    return (p[0], c * p[1] - s * p[2], s * p[1] + c * p[2])


def _ry(a, p):
    c, s = math.cos(a), math.sin(a)
    return (c * p[0] + s * p[2], p[1], -s * p[0] + c * p[2])


def _rz(a, p):
    c, s = math.cos(a), math.sin(a)
    return (c * p[0] - s * p[1], s * p[0] + c * p[1], p[2])


# name -> (map a node, map a point); every frame has |det| = 1
FRAMES = {
    "none": (lambda n: n, lambda p: p),
    "oblique": (
        lambda n: n.rotate_x(0.3).rotate_y(0.5).rotate_z(0.7),
        lambda p: _rz(0.7, _ry(0.5, _rx(0.3, p))),
    ),
    "mirror": (lambda n: n.scale(-1.0, 1.0, 1.0), lambda p: (-p[0], p[1], p[2])),
}

OPS = {"union": js.union, "a-b": js.difference, "intersection": js.intersection}


def expected_volume(case, op):
    _, _, va, vb, vi, _ = CASES[case]
    return {"union": va + vb - vi, "a-b": va - vi, "intersection": vi}[op]


def measured(case, frame, op, tmp_path):
    """(kernel solid count, OCP shape or None, OCP volume) of one op in one frame."""
    a, b = CASES[case][0](), CASES[case][1]()
    move = FRAMES[frame][0]
    node = OPS[op](move(a), move(b))
    solids = node.num_solids()
    if solids == 0:
        return 0, None, 0.0
    path = tmp_path / f"{case}-{frame}-{op}.step"
    node.export_step(str(path))
    shape, ocp_solids, volume = read_step(path)
    assert BRepCheck_Analyzer(shape).IsValid(), "OCP finds the shape invalid"
    assert ocp_solids == solids, f"OCP reads {ocp_solids} solids, the kernel has {solids}"
    return solids, shape, volume


def classify(shape, p):
    c = BRepClass3d_SolidClassifier(shape, gp_Pnt(*p), 1e-7)
    return {TopAbs_IN: "IN", TopAbs_ON: "ON", TopAbs_OUT: "OUT"}[c.State()]


@pytest.mark.parametrize("frame", sorted(FRAMES))
@pytest.mark.parametrize("op", ["union", "a-b"])
@pytest.mark.parametrize("case", sorted(CASES))
def test_required_coincident_case(case, op, frame, tmp_path):
    solids, shape, volume = measured(case, frame, op, tmp_path)
    assert solids == 1
    want = expected_volume(case, op)
    assert volume == pytest.approx(want, rel=1e-6)
    to_frame = FRAMES[frame][1]
    for point, rules in CASES[case][5]:
        if op in rules:
            assert classify(shape, to_frame(point)) == rules[op], f"at {point}"


@pytest.mark.slow
@pytest.mark.parametrize("frame", sorted(FRAMES))
@pytest.mark.parametrize("case", sorted(CASES))
def test_inclusion_exclusion(case, frame, tmp_path):
    _, _, va, vb, vi, _ = CASES[case]
    vol = {op: measured(case, frame, op, tmp_path)[2] for op in OPS}
    scale = max(va, vb)
    assert abs(vol["union"] + vol["intersection"] - (va + vb)) <= 1e-6 * scale
    assert abs(vol["a-b"] - (va - vol["intersection"])) <= 1e-6 * scale
    assert vol["intersection"] == pytest.approx(vi, abs=1e-6 * scale)


@pytest.mark.parametrize("frame", sorted(FRAMES))
@pytest.mark.parametrize("case", ["planar-same-size", "planar-contained", "planar-offset", "cylinder-peg-in-hole"])
def test_a_kissing_intersection_is_cleanly_empty(case, frame, tmp_path):
    a, b = CASES[case][0](), CASES[case][1]()
    move = FRAMES[frame][0]
    assert js.intersection(move(a), move(b)).num_solids() == 0
