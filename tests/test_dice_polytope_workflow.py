"""End-to-end acceptance for the polytope dice workflow."""

import pytest

import jef_scad as js
from jef_scad import dice

FONT = "tests/data/DejaVuSans.ttf"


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


def label_text(value):
    return value if isinstance(value, str) else "\n".join(value)


def test_irregular_polytope_engraving_and_stl_round_trip(tmp_path):
    blank = js.convex_hull(irregular_points())
    labels = {
        0: "20",
        1: "12",
        2: ["6.", "9."],
        3: "1",
        4: "2",
        5: "3",
    }
    depth = 0.5
    margin = 0.15
    result = dice.engrave_labels(
        blank,
        labels,
        FONT,
        depth=depth,
        margin=margin,
    )
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1

    faces = blank.faces()
    removed = 0.0
    for index, text in labels.items():
        outline = dice.face_outline(faces[index])
        (lo, hi) = outline.bounds()
        target = min(hi[0] - lo[0], hi[1] - lo[1])
        removed += js.font_text(
            FONT,
            label_text(text),
            target_size=target,
            margin=margin,
        ).area()
    expected = blank.mesh().volume() - removed * depth
    assert mesh.volume() == pytest.approx(expected, rel=0.01)

    out = tmp_path / "polytope-die.stl"
    result.export_stl(str(out), binary=True)
    reimported = js.read_stl(str(out))
    assert reimported.is_watertight()
    assert reimported.is_manifold()
    assert reimported.volume() == pytest.approx(expected, rel=0.01)
