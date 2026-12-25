"""A real d4: per-vertex labels (goal 2026-12-14, decision 6).

Each of the four vertices carries a number. On each face, three glyphs sit
near that face's three vertices, each with its top toward its vertex, so the
three faces meeting at a vertex show that vertex's number and the number at
the top is the roll. Layout in ``jef_scad.dice`` (``engrave_vertex_labels``),
not a kernel change.
"""

import math

import pytest

from jef_scad import dice
from test_dice_standard_set import FONT, _die

FLOOR = math.pi / 180
TARGET = math.pi / 9


def _labels(node):
    return {i: str(i + 1) for i in range(len(dice.polytope_vertices(node)))}


def _size(node, labels, small):
    """None (auto), or 0.4 x the smallest auto size of the die's slots."""
    if not small:
        return None
    return 0.4 * min(s.size for s in dice.vertex_label_layout(node, labels, FONT))


def _cases():
    return [
        pytest.param(oblique, small, id=f"{'oblique' if oblique else 'regular'}-{'small' if small else 'auto'}")
        for oblique in (False, True)
        for small in (False, True)
    ]


def _engraved(oblique, small):
    node, _, _, depth = _die("d4", oblique)
    labels = _labels(node)
    size = _size(node, labels, small)
    slots = dice.vertex_label_layout(node, labels, FONT, size=size)
    result = dice.engrave_vertex_labels(node, labels, FONT, size=size, depth=depth)
    expected = node.mesh().volume() - sum(s.path.area() for s in slots) * depth
    return node, labels, slots, result, expected


@pytest.mark.slow
@pytest.mark.parametrize("oblique,small", _cases())
def test_d4_engraves_three_glyphs_per_face(oblique, small):
    node, labels, slots, result, expected = _engraved(oblique, small)
    assert len(dice.polytope_vertices(node)) == 4
    per_face = {}
    for s in slots:
        per_face.setdefault(s.face, []).append(s)
    assert sorted(per_face) == [0, 1, 2, 3]
    for face_slots in per_face.values():
        # Three glyphs, one per vertex of the face, all different numbers.
        assert len(face_slots) == 3
        assert len({s.vertex for s in face_slots}) == 3
        assert len({s.text for s in face_slots}) == 3
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    assert mesh.signed_volume() > 0
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


@pytest.mark.parametrize("oblique", [False, True], ids=["regular", "oblique"])
def test_d4_glyphs_point_at_their_vertex(oblique):
    node, labels, slots, _, _ = _engraved(oblique, False)
    vertices = dice.polytope_vertices(node)
    by_vertex = {}
    for s in slots:
        vertex = vertices[s.vertex]
        # The vertex is straight up from the glyph in its own frame: on the +v
        # axis, so the glyph's top points at it.
        x, y = s.frame.to_local(vertex)
        assert y > 0
        assert abs(x) <= 1e-9 * y
        # The glyph (its path's bounds) sits between the face center and the
        # vertex, inside the face, and does not reach the vertex.
        lo, hi = s.path.bounds()
        assert hi[1] < y
        assert all(dice._point_in_polygon(
            (px, py), [s.frame.to_local(p) for p in s.frame.loops[0]]
        ) for px, py in ((lo[0], lo[1]), (hi[0], lo[1]), (lo[0], hi[1]), (hi[0], hi[1])))
        by_vertex.setdefault(s.vertex, []).append(s)
    # The three faces around a vertex all show that vertex's number.
    assert sorted(by_vertex) == [0, 1, 2, 3]
    for index, around in by_vertex.items():
        assert len(around) == 3
        assert {s.text for s in around} == {labels[index]}
        assert len({s.face for s in around}) == 3


@pytest.mark.slow
@pytest.mark.parametrize("oblique,small", _cases())
def test_refined_d4_meets_the_floor_and_target(oblique, small):
    _, _, _, result, expected = _engraved(oblique, small)
    mesh = dice.print_mesh(result)
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert mesh.volume() == pytest.approx(expected, rel=0.01)
    q = mesh.quality(sharp_corner=TARGET)
    assert q["min_angle"] > FLOOR
    assert q["min_angle_away_from_sharp_corners"] >= TARGET


def test_vertex_labels_reject_an_unknown_vertex():
    node, _, _, _ = _die("d4", False)
    with pytest.raises(ValueError):
        dice.vertex_label_layout(node, {4: "5"}, FONT)


def test_face_labels_still_work_on_a_d4():
    """The one-label-per-face API is unchanged."""
    node, faces, labels, depth = _die("d4", False)
    result = dice.engrave_labels(node, dict(enumerate(labels)), FONT, depth=depth)
    mesh = result.mesh()
    assert mesh.is_watertight() and mesh.is_manifold() and result.num_solids() == 1
