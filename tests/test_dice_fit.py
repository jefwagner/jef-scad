"""Shape-aware text fitting and engraving guard rails."""

import warnings

import pytest

import jef_scad as js
from jef_scad import dice

FONT = "tests/data/DejaVuSans.ttf"


def octahedron(s=1.0):
    pts = [(0, 0, -1), (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1)]
    return js.convex_hull([(x * s, y * s, z * s) for x, y, z in pts])


def cube(s=20.0):
    return js.convex_hull(
        [(x * s, y * s, z * s) for x in (0.0, 1.0) for y in (0.0, 1.0) for z in (0.0, 1.0)]
    )


def inside_convex(point, poly):
    """Point inside a convex polygon given in either winding."""
    signs = []
    for i, (x0, y0) in enumerate(poly):
        x1, y1 = poly[(i + 1) % len(poly)]
        signs.append((x1 - x0) * (point[1] - y0) - (y1 - y0) * (point[0] - x0))
    return all(v >= -1e-12 for v in signs) or all(v <= 1e-12 for v in signs)


def local_outline(node, index, text, **kwargs):
    face = node.faces()[index]
    frame, path = dice._fitted_face_text(
        face, FONT, text, kwargs.get("size"), kwargs.get("margin", 0.15), 0.0, (0, 0, 1)
    )
    poly = [frame.to_local(p) for p in frame.loops[0]]
    return poly, path


@pytest.mark.parametrize("s", [1.0, 0.01, 100.0])
@pytest.mark.parametrize("text", ["1", "8", "12"])
def test_auto_sized_text_fits_inside_every_triangle(s, text):
    node = octahedron(s)
    for index in range(8):
        poly, path = local_outline(node, index, text)
        (lo, hi) = path.bounds()
        corners = [(lo[0], lo[1]), (lo[0], hi[1]), (hi[0], lo[1]), (hi[0], hi[1])]
        assert all(inside_convex(c, poly) for c in corners)


def test_auto_size_uses_the_face_not_just_its_bounding_box():
    poly, path = local_outline(octahedron(), 0, "8")
    xs = [p[0] for p in poly]
    ys = [p[1] for p in poly]
    bbox_limit = min(max(xs) - min(xs), max(ys) - min(ys))
    (lo, hi) = path.bounds()
    # The old bounding-box rule would have made the text ~(1 - 2*margin) of the
    # bbox's short side, which is far larger than the triangle's inscribed area.
    assert max(hi[0] - lo[0], hi[1] - lo[1]) < 0.5 * bbox_limit


@pytest.mark.parametrize("text", ["1", "A", "10"])
def test_square_faces_keep_their_bounding_box_size(text):
    node = cube(20.0)
    face = node.faces()[0]
    frame, auto = dice._fitted_face_text(face, FONT, text, None, 0.15, 0.0, (0, 0, 1))
    _, explicit = dice._fitted_face_text(face, FONT, text, 20.0, 0.15, 0.0, (0, 0, 1))
    flat = lambda path: [c for corner in path.bounds() for c in corner]  # noqa: E731
    assert flat(auto) == pytest.approx(flat(explicit), rel=1e-9)


def test_fitted_labels_engrave_at_unit_scale_without_warnings():
    node = octahedron(1.0)
    labels = {i: str(i + 1) for i in range(8)}
    with warnings.catch_warnings():
        warnings.simplefilter("error", dice.EngravingWarning)
        result = dice.engrave_labels(node, labels, FONT, depth=0.05)
    mesh = result.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    assert result.num_solids() == 1
    assert mesh.volume() < node.mesh().volume()


def test_oversized_explicit_size_warns():
    with pytest.warns(dice.EngravingWarning, match="extend past the face edge"):
        dice.engrave_labels(octahedron(1.0), {0: "8"}, FONT, size=2.0, depth=0.05)


def test_reasonable_explicit_size_does_not_warn():
    with warnings.catch_warnings():
        warnings.simplefilter("error", dice.EngravingWarning)
        dice.engrave_labels(octahedron(1.0), {0: "8"}, FONT, size=0.4, depth=0.05)


def test_depth_past_the_opposite_side_warns():
    # Opposite octahedron faces are 2/sqrt(3) = 1.155 apart at unit scale.
    with pytest.warns(dice.EngravingWarning, match="exceeds the part thickness"):
        dice.engrave_labels(octahedron(1.0), {0: "8"}, FONT, size=0.4, depth=1.3)


def test_depth_within_thickness_does_not_warn_on_a_cube():
    with warnings.catch_warnings():
        warnings.simplefilter("error", dice.EngravingWarning)
        dice.engrave_labels(cube(20.0), {0: "A"}, FONT, size=8.0, depth=2.0)


def test_curved_parts_skip_the_thickness_check():
    # Thickness is only known for planar parts; a cylinder must not raise or warn.
    cyl = js.cylinder(radius=5, height=10)
    top = next(f for f in cyl.faces() if f["surface"] == "plane" and f["normal"][2] > 0.9)
    frame = dice.face_frame(top)
    assert dice._ray_depth(cyl.faces(), frame) is None


def test_engrave_on_face_depth_past_the_opposite_side_warns():
    node = octahedron()
    path = js.font_text(FONT, "A", target_size=0.3, margin=0.1)
    with pytest.warns(dice.EngravingWarning, match="exceeds the part thickness"):
        try:
            dice.engrave_on_face(node, node.faces()[0], path, depth=1.3)
        except RuntimeError:
            # Cutting through may also fail in the boolean; the warning is the
            # point of this test.
            pass


def test_engrave_on_face_shallow_depth_does_not_warn():
    node = octahedron()
    path = js.font_text(FONT, "A", target_size=0.3, margin=0.1)
    with warnings.catch_warnings():
        warnings.simplefilter("error", dice.EngravingWarning)
        dice.engrave_on_face(node, node.faces()[0], path, depth=0.05)
