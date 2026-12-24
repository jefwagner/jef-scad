"""Engraving a prepared path into one convex-hull face."""

import pytest

import jef_scad as js
from jef_scad import dice

FONT = "tests/data/DejaVuSans.ttf"


def cube_points(size=20.0):
    return [
        (x * size, y * size, z * size)
        for x in (0.0, 1.0)
        for y in (0.0, 1.0)
        for z in (0.0, 1.0)
    ]


def face_with_normal(node, normal):
    return next(
        face
        for face in node.faces()
        if all(abs(a - b) <= 1e-9 for a, b in zip(face["normal"], normal))
    )


def glyph():
    return js.font_text(FONT, "A", target_size=12.0, margin=0.1)


def test_extrude_on_top_face_is_flush_and_inside():
    node = js.convex_hull(cube_points())
    face = face_with_normal(node, (0.0, 0.0, 1.0))
    path = glyph()
    tool = dice.extrude_on_face(path, face, depth=1.5)
    mesh = tool.mesh()

    assert mesh.is_watertight()
    assert mesh.is_manifold()
    lo, hi = mesh.bounds()
    assert lo[2] == pytest.approx(18.5)
    assert hi[2] == pytest.approx(20.0)
    assert mesh.volume() == pytest.approx(path.area() * 1.5, rel=0.01)


def test_extrude_on_side_face_uses_the_face_normal():
    node = js.convex_hull(cube_points())
    face = face_with_normal(node, (1.0, 0.0, 0.0))
    path = glyph()
    tool = dice.extrude_on_face(path, face, depth=2.0)
    mesh = tool.mesh()

    assert mesh.is_watertight()
    lo, hi = mesh.bounds()
    (gu0, gv0), (gu1, gv1) = path.bounds()
    assert lo[0] == pytest.approx(18.0)
    assert hi[0] == pytest.approx(20.0)
    assert lo[1] == pytest.approx(10.0 + gu0)
    assert hi[1] == pytest.approx(10.0 + gu1)
    assert lo[2] == pytest.approx(10.0 + gv0)
    assert hi[2] == pytest.approx(10.0 + gv1)


@pytest.mark.parametrize("normal", [(0.0, 0.0, 1.0), (1.0, 0.0, 0.0)])
def test_engrave_one_face_volume(normal):
    node = js.convex_hull(cube_points())
    face = face_with_normal(node, normal)
    path = glyph()
    depth = 1.5
    result = dice.engrave_on_face(node, face, path, depth=depth)
    mesh = result.mesh()

    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    expected = 20.0**3 - path.area() * depth
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


def test_overcut_stays_outside_the_solid():
    node = js.convex_hull(cube_points())
    face = face_with_normal(node, (0.0, 0.0, 1.0))
    path = glyph()
    depth = 1.5
    result = dice.engrave_on_face(node, face, path, depth=depth, overcut=1.0)
    mesh = result.mesh()

    assert mesh.is_watertight()
    expected = 20.0**3 - path.area() * depth
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


def test_extrude_on_face_accepts_a_frame():
    node = js.convex_hull(cube_points())
    face = face_with_normal(node, (0.0, 0.0, 1.0))
    frame = dice.face_frame(face)
    path = glyph()
    a = dice.extrude_on_face(path, frame, depth=1.0).mesh()
    b = dice.extrude_on_face(path, face, depth=1.0).mesh()
    assert a.volume() == pytest.approx(b.volume())
    assert a.bounds()[0] == pytest.approx(b.bounds()[0])
    assert a.bounds()[1] == pytest.approx(b.bounds()[1])


def test_invalid_depth_and_overcut_are_rejected():
    node = js.convex_hull(cube_points())
    face = face_with_normal(node, (0.0, 0.0, 1.0))
    path = glyph()
    with pytest.raises(ValueError, match="depth"):
        dice.extrude_on_face(path, face, depth=0.0)
    with pytest.raises(ValueError, match="overcut"):
        dice.extrude_on_face(path, face, depth=1.0, overcut=-0.1)
