"""Multi-face label engraving and face previews."""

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


def irregular_points():
    a = (20.0, 0.0, 0.0)
    b = (3.0, 18.0, 0.0)
    c = (2.0, 1.0, 20.0)
    return [
        (0.0, 0.0, 0.0),
        a,
        b,
        c,
        (a[0] + b[0], a[1] + b[1], a[2] + b[2]),
        (a[0] + c[0], a[1] + c[1], a[2] + c[2]),
        (b[0] + c[0], b[1] + c[1], b[2] + c[2]),
        (
            a[0] + b[0] + c[0],
            a[1] + b[1] + c[1],
            a[2] + b[2] + c[2],
        ),
    ]


def text_area(text, size, margin=0.15):
    return js.font_text(FONT, text, target_size=size, margin=margin).area()


def expected_engraved_volume(node, labels, size, depth, margin=0.15):
    return node.mesh().volume() - sum(
        text_area(text, size, margin) * depth for text in labels.values()
    )


def test_engrave_all_cube_faces():
    node = js.convex_hull(cube_points())
    labels = {i: str(i + 1) for i in range(6)}
    size = 4.0
    depth = 0.75
    result = dice.engrave_labels(
        node,
        labels,
        FONT,
        size=size,
        depth=depth,
        margin=0.15,
    )
    mesh = result.mesh()

    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    expected = expected_engraved_volume(node, labels, size, depth)
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


def test_engrave_all_irregular_hull_faces():
    node = js.convex_hull(irregular_points())
    faces = node.faces()
    assert len(faces) == 6
    labels = {i: str(i + 1) for i in range(len(faces))}
    size = 2.5
    depth = 0.5
    result = dice.engrave_labels(
        node,
        labels,
        FONT,
        size=size,
        depth=depth,
        margin=0.15,
    )
    mesh = result.mesh()

    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    expected = expected_engraved_volume(node, labels, size, depth)
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


def test_engrave_multi_character_label():
    node = js.convex_hull(cube_points())
    size = 4.0
    depth = 0.5
    result = dice.engrave_labels(
        node,
        {0: "12"},
        FONT,
        size=size,
        depth=depth,
        margin=0.15,
    )
    mesh = result.mesh()
    assert mesh.is_watertight()
    expected = node.mesh().volume() - text_area("12", size) * depth
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


def test_engrave_labels_accepts_pairs_and_stacked_text():
    node = js.convex_hull(cube_points())
    labels = [(0, "1"), (1, ["6.", "9."])]
    size = 4.0
    depth = 0.5
    result = dice.engrave_labels(node, labels, FONT, size=size, depth=depth)
    mesh = result.mesh()
    assert mesh.is_watertight()
    expected = node.mesh().volume() - (
        text_area("1", size) + text_area("6.\n9.", size)
    ) * depth
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


def test_auto_fitted_text_stays_inside_every_face_outline():
    node = js.convex_hull(cube_points())
    text = "20"
    for face in node.faces():
        frame = dice.face_frame(face)
        outline = dice.face_outline(face, frame)
        (flo, fhi) = outline.bounds()
        target = min(fhi[0] - flo[0], fhi[1] - flo[1])
        glyph = js.font_text(FONT, text, target_size=target, margin=0.15)
        (glo, ghi) = glyph.bounds()
        assert glo[0] >= flo[0] - 1e-9
        assert ghi[0] <= fhi[0] + 1e-9
        assert glo[1] >= flo[1] - 1e-9
        assert ghi[1] <= fhi[1] + 1e-9


def test_face_preview_is_outline_plus_glyph():
    node = js.convex_hull(cube_points())
    face = node.faces()[0]
    text = ["6.", "9."]
    size = 6.0
    preview = dice.face_preview(node, 0, text, FONT, size=size, margin=0.15)
    outline = dice.face_outline(face)
    glyph = js.font_text(FONT, "6.\n9.", target_size=size, margin=0.15)

    assert len(preview.contours()) == len(outline.contours()) + len(glyph.contours())
    assert preview.area() == pytest.approx(outline.area() + glyph.area())


def test_face_preview_auto_size_matches_engrave_fit():
    node = js.convex_hull(cube_points())
    face = node.faces()[0]
    frame = dice.face_frame(face)
    outline = dice.face_outline(face, frame)
    (lo, hi) = outline.bounds()
    target = min(hi[0] - lo[0], hi[1] - lo[1])
    glyph = js.font_text(FONT, "12", target_size=target, margin=0.15)
    preview = dice.face_preview(node, 0, "12", FONT)
    assert len(preview.contours()) == len(outline.contours()) + len(glyph.contours())
    assert preview.area() == pytest.approx(outline.area() + glyph.area())


def test_label_input_validation():
    node = js.convex_hull(cube_points())
    with pytest.raises(ValueError, match="out of range"):
        dice.engrave_labels(node, {99: "1"}, FONT)
    with pytest.raises(ValueError, match="duplicate"):
        dice.engrave_labels(node, [(0, "1"), (0, "2")], FONT)
    with pytest.raises(ValueError, match="out of range"):
        dice.face_preview(node, 99, "1", FONT)
    with pytest.raises(ValueError, match="pairs"):
        dice.engrave_labels(node, [1, 2, 3], FONT)
    with pytest.raises(TypeError, match="label"):
        dice.engrave_labels(node, {0: 123}, FONT)
