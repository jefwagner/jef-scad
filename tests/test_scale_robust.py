"""Scale-invariance regression suite for booleans and engraving.

Every geometric result at scale ``s`` must equal the result at another scale
scaled by the ratio: the same topology (b-rep face counts, solid counts) and
volumes that scale as ``s**3``. See ``notes/scale-sensitivity-booleans.md``.

Tests that are expected to fail until a later step of the scale-robust booleans
run are marked with ``fixed_in(step)``; the marker is removed in that step.
"""

import pytest

import jefscad as js
from jefscad import dice

FONT = "tests/data/DejaVuSans.ttf"

SCALES = (1.0, 2.0, 10.0, 20.0, 100.0)
REF_SCALE = 10.0


def fixed_in(step, **kwargs):
    return pytest.mark.xfail(reason=f"scale-robust booleans: fixed in step {step}", strict=False, **kwargs)


# ---------------------------------------------------------------- helpers


def octahedron(s):
    pts = [(0, 0, -1), (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1)]
    return js.convex_hull([(x * s, y * s, z * s) for x, y, z in pts])


def cube(s):
    return js.convex_hull(
        [(x * s, y * s, z * s) for x in (0.0, 1.0) for y in (0.0, 1.0) for z in (0.0, 1.0)]
    )


def square(side):
    h = side / 2.0
    return (
        js.Path2D()
        .start_contour(-h, -h)
        .line_to(h, -h)
        .line_to(h, h)
        .line_to(-h, h)
        .close()
        .finish()
    )


def overcut_for(depth):
    """Scale-relative overcut, so tool caps are never coplanar with the face.

    ``dice`` currently uses an absolute 1e-3 (a scale bug in itself, see the
    small-part test); the helpers use a relative value to isolate the kernel.
    """
    return 0.05 * depth


def engrave_squares(node, indices, side, depth):
    """Subtract a square tool from each listed face, as one combined boolean."""
    faces = node.faces()
    tools = [
        dice.extrude_on_face(square(side), faces[i], depth, overcut_for(depth))
        for i in indices
    ]
    tool = tools[0] if len(tools) == 1 else js.union(*tools)
    return js.difference(node, tool)


def assert_valid(result):
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    return mesh


def signature(result):
    """Scale-free topology summary of a boolean result."""
    return (len(result.faces()), result.num_solids())


# ------------------------------------------------- 1. octahedron, squares


def square_result(s):
    node = octahedron(s)
    return engrave_squares(node, range(8), 0.3 * s, 0.2 * s)


@pytest.mark.parametrize(
    "s",
    [
        pytest.param(1.0, marks=fixed_in(2)),
        2.0,
        10.0,
        20.0,
        100.0,
    ],
)
def test_octahedron_squares_all_faces_scale_invariant(s):
    mesh = assert_valid(square_result(s))
    expected = (4.0 / 3.0) * s**3 - 8 * (0.3 * s) ** 2 * (0.2 * s)
    assert mesh.volume() == pytest.approx(expected, rel=1e-3)
    ref = square_result(REF_SCALE)
    assert signature(square_result(s)) == signature(ref)
    assert mesh.volume() / s**3 == pytest.approx(ref.mesh().volume() / REF_SCALE**3, rel=1e-6)


@pytest.mark.parametrize(
    "s,face",
    [
        pytest.param(s, face, marks=fixed_in(2) if (s == 1.0 and face in (1, 4, 5, 7)) else ())
        for s in SCALES
        for face in range(8)
    ],
)
def test_octahedron_single_square_each_face(s, face):
    result = engrave_squares(octahedron(s), [face], 0.3 * s, 0.2 * s)
    mesh = assert_valid(result)
    assert mesh.volume() == pytest.approx((4.0 / 3.0) * s**3 - (0.3 * s) ** 2 * (0.2 * s), rel=1e-3)


# ------------------------------------------------ 2. octahedron, labels

LABELS = {0: "1", 1: "5", 2: "3", 3: "7", 4: "2", 5: "6", 6: "4", 7: "8"}


def label_result(s):
    return dice.engrave_labels(octahedron(s), LABELS, FONT, size=0.4 * s, depth=0.08 * s)


@pytest.mark.parametrize(
    "s",
    [
        pytest.param(1.0, marks=fixed_in(2)),
        pytest.param(2.0, marks=fixed_in(2)),
        10.0,
        20.0,
        100.0,
    ],
)
def test_octahedron_labels_scale_invariant(s):
    result = label_result(s)
    mesh = assert_valid(result)
    assert result.num_solids() == 1
    ref = label_result(REF_SCALE)
    assert signature(result) == signature(ref)
    assert mesh.volume() / s**3 == pytest.approx(ref.mesh().volume() / REF_SCALE**3, rel=1e-6)


# ------------------------------------------- 3. orientation sweep (cube + d8)

ORIENTATION_SCALES = (1.0, 10.0)


@pytest.mark.parametrize(
    "shape,face,s",
    [
        pytest.param(
            shape,
            face,
            s,
            marks=fixed_in(2) if (shape == "octa" and s == 1.0 and face in (0, 1, 4, 5)) else (),
        )
        for shape, count in (("cube", 6), ("octa", 8))
        for face in range(count)
        for s in ORIENTATION_SCALES
    ],
)
def test_face_orientation_sweep(shape, face, s):
    node = cube(s) if shape == "cube" else octahedron(s)
    base = node.mesh().volume()
    result = js.difference(
        node,
        dice.extrude_on_face(
            square(0.3 * s), node.faces()[face], 0.1 * s, overcut_for(0.1 * s)
        ),
    )
    mesh = assert_valid(result)
    assert mesh.volume() == pytest.approx(base - (0.3 * s) ** 2 * 0.1 * s, rel=1e-3)


# ---------------------------------------------------- 4. disjoint tools


def tool_on_face(node, face, side, depth):
    return dice.extrude_on_face(
        square(side), node.faces()[face], depth, overcut_for(depth)
    )


@pytest.mark.parametrize("s", [1.0, 10.0])
def test_union_of_disjoint_tools(s):
    node = octahedron(s)
    a = tool_on_face(node, 0, 0.3 * s, 0.2 * s)
    b = tool_on_face(node, 7, 0.3 * s, 0.2 * s)
    result = js.union(a, b)
    mesh = assert_valid(result)
    assert result.num_solids() == 2
    assert mesh.volume() == pytest.approx(
        a.mesh().volume() + b.mesh().volume(), rel=1e-6
    )


@pytest.mark.parametrize(
    "s",
    [pytest.param(1.0, marks=fixed_in("2 or 3")), 10.0],
)
def test_difference_with_two_disjoint_subtractors(s):
    node = octahedron(s)
    a = tool_on_face(node, 0, 0.3 * s, 0.2 * s)
    b = tool_on_face(node, 7, 0.3 * s, 0.2 * s)
    both = js.difference(node, js.union(a, b))
    one_by_one = js.difference(js.difference(node, a), b)
    for result in (both, one_by_one):
        mesh = assert_valid(result)
        assert result.num_solids() == 1
        assert mesh.volume() == pytest.approx(
            (4.0 / 3.0) * s**3 - 2 * (0.3 * s) ** 2 * (0.2 * s), rel=1e-3
        )


@pytest.mark.parametrize("s", [1.0, 10.0])
def test_union_of_disjoint_solids_is_component_concatenation(s):
    a = js.cuboid(dx=s, dy=s, dz=s)
    b = js.cuboid(dx=s, dy=s, dz=s).translate(5 * s, 0, 0)
    result = js.union(a, b)
    mesh = assert_valid(result)
    assert result.num_solids() == 2
    assert mesh.volume() == pytest.approx(2 * s**3, rel=1e-9)


@pytest.mark.parametrize("s", [1.0, 10.0])
def test_difference_with_disjoint_subtractor_is_noop(s):
    a = js.cuboid(dx=s, dy=s, dz=s)
    far = js.cuboid(dx=s, dy=s, dz=s).translate(5 * s, 0, 0)
    result = js.difference(a, far)
    mesh = assert_valid(result)
    assert result.num_solids() == 1
    assert mesh.volume() == pytest.approx(s**3, rel=1e-9)


@pytest.mark.parametrize("s", [1.0, 10.0])
def test_intersection_with_disjoint_operand_is_empty(s):
    a = js.cuboid(dx=s, dy=s, dz=s)
    far = js.cuboid(dx=s, dy=s, dz=s).translate(5 * s, 0, 0)
    result = js.intersection(a, far)
    assert result.num_solids() == 0


# --------------------------------------------------------- 5. small parts


@pytest.mark.parametrize("s", [1e-2, 1e-3, 1e3])
def test_small_cube_glyph_engraving(s):
    node = cube(s)
    top = next(f for f in node.faces() if abs(f["normal"][2] - 1.0) < 1e-9)
    path = js.font_text(FONT, "A", target_size=0.5 * s, margin=0.1)
    result = dice.engrave_on_face(node, top, path, depth=0.1 * s)
    mesh = assert_valid(result)
    assert mesh.volume() == pytest.approx(s**3 - path.area() * 0.1 * s, rel=0.02)
