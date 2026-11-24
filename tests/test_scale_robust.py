"""Scale-invariance regression suite for booleans and engraving.

Every geometric result at scale ``s`` must equal the result at another scale
scaled by the ratio: the same topology (b-rep face counts, solid counts) and
volumes that scale as ``s**3``. See ``notes/scale-sensitivity-booleans.md``.

The unit-scale failures originally seen here were a units bug in
``edge_face_intersections`` (plane-frame uv tested against natural uv), not a
tolerance problem; ``test_small_tool_side_plane_crossing_outside_face`` pins it.
"""

import functools

import pytest

import jefscad as js
from jefscad import dice

FONT = "tests/data/DejaVuSans.ttf"

SCALES = (1.0, 2.0, 10.0, 20.0, 100.0)
REF_SCALE = 10.0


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


@functools.lru_cache(maxsize=None)
def reference(kind):
    """(signature, volume / s**3) of the REF_SCALE result, computed once."""
    result = {"squares": square_result, "labels": label_result}[kind](REF_SCALE)
    return signature(result), result.mesh().volume() / REF_SCALE**3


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
        1.0,
        2.0,
        10.0,
        20.0,
        100.0,
    ],
)
def test_octahedron_squares_all_faces_scale_invariant(s):
    result = square_result(s)
    mesh = assert_valid(result)
    expected = (4.0 / 3.0) * s**3 - 8 * (0.3 * s) ** 2 * (0.2 * s)
    assert mesh.volume() == pytest.approx(expected, rel=1e-3)
    ref_signature, ref_volume = reference("squares")
    assert signature(result) == ref_signature
    assert mesh.volume() / s**3 == pytest.approx(ref_volume, rel=1e-6)


@pytest.mark.parametrize(
    "s,face",
    [
        (s, face)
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
        1.0,
        2.0,
        10.0,
        20.0,
        100.0,
    ],
)
def test_octahedron_labels_scale_invariant(s):
    result = label_result(s)
    mesh = assert_valid(result)
    assert result.num_solids() == 1
    ref_signature, ref_volume = reference("labels")
    assert signature(result) == ref_signature
    assert mesh.volume() / s**3 == pytest.approx(ref_volume, rel=1e-6)


# ------------------------------------------- 3. orientation sweep (cube + d8)

ORIENTATION_SCALES = (1.0, 10.0)


@pytest.mark.parametrize(
    "shape,face,s",
    [
        (shape, face, s)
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
    [1.0, 10.0],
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


# ------------------------------------------------- pinned root-cause regression


@pytest.mark.parametrize("s", [1.0, 0.5, 2.0, 10.0])
def test_untouched_octahedron_faces_gain_no_vertices(s):
    """A tool inside one face must not split the octahedron's own edges.

    ``edge_face_intersections`` once tested crossings in the plane-frame uv of
    a line-extrusion wall against that wall's *natural* uv (u is the normalized
    segment parameter in [0, 1]). For the 0.3-wide tool walls at unit scale,
    crossings of the octahedron's edges with the wall *planes*, far outside the
    walls, landed inside [0, 1] and were accepted, adding spurious vertices to
    neighbouring faces and breaking the mesher.
    """
    result = engrave_squares(octahedron(s), [1], 0.3 * s, 0.2 * s)
    outer_sizes = sorted(len(f["loops"][0]) for f in result.faces())
    # Eight octahedron faces stay triangles; the tool walls and cap are 4-gons.
    assert outer_sizes == [3] * 8 + [4] * 5


# ------------------------------------------------------- extreme scales
#
# Beyond the 1..100 range of the main sweep. The dice engraving overcut used to
# be an absolute 1e-3, which broke labels at 1e-4 (larger than the die) and at
# 1e3 (a pcurve consistency error equal to the overcut).


@pytest.mark.parametrize("s", [1e-4, 1e-3, 1e3, 1e4])
def test_extreme_scale_labels(s):
    result = label_result(s)
    mesh = assert_valid(result)
    assert result.num_solids() == 1
    ref_signature, ref_volume = reference("labels")
    assert signature(result) == ref_signature
    assert mesh.volume() / s**3 == pytest.approx(ref_volume, rel=1e-6)


@pytest.mark.parametrize(
    "s",
    [
        1e-7,
        1e-6,
        1e-5,
        1e-4,
        1e-3,
        1e3,
        1e4,
        pytest.param(
            1e5,
            marks=pytest.mark.xfail(
                reason="known gap: 'cut pcurve leaves its face uv domain' at 1e5; "
                "see notes/tolerance-audit.md (anisotropic natural-uv tolerances)",
                strict=False,
            ),
        ),
    ],
)
def test_extreme_scale_squares(s):
    mesh = assert_valid(square_result(s))
    expected = (4.0 / 3.0) * s**3 - 8 * (0.3 * s) ** 2 * (0.2 * s)
    assert mesh.volume() == pytest.approx(expected, rel=1e-3)


@pytest.mark.parametrize("s", [1e-8, 1e-9])
def test_tiny_scale_squares_error_instead_of_silently_not_cutting(s):
    """Below ~1e-7 the engraving is not resolvable; it must say so, not return
    the uncut octahedron (volume 4/3 s^3) as it once did at 1e-8."""
    with pytest.raises(RuntimeError):
        mesh = square_result(s).mesh()
        # If a future fix makes this work, it must be a correct result: then
        # delete this test and extend test_extreme_scale_squares.
        assert mesh.volume() < (4.0 / 3.0) * s**3 * 0.99


@pytest.mark.parametrize("s", [3e-8, 1e-8, 1e-9])
def test_tiny_extrusion_meshes(s):
    """Ear clipping used an absolute uv-area floor (1e-16) that rejected whole
    faces a few 1e-9 across ('failed to triangulate face with holes')."""
    tool = js.extrude(square(0.3 * s), 0.2 * s)
    mesh = assert_valid(tool)
    assert mesh.volume() == pytest.approx((0.3 * s) ** 2 * 0.2 * s, rel=1e-6)


# ------------------------------------------------------ flush tool caps
#
# A tool cap exactly flush with the die face (overcut 0). Rotation roundoff puts
# the tool's end walls ~1e-17 off the die plane, so the plane-cut curve lay
# along each wall's own boundary; the duplicate half-edge made the cycle
# enumeration walk the boundary repeatedly and the wall had no sample point.
# Cuts that run entirely along the face's boundary are now ignored.


@pytest.mark.parametrize(
    "shape,face,s",
    [
        (shape, face, s)
        for shape, count in (("cube", 6), ("octa", 8))
        for face in range(count)
        for s in ORIENTATION_SCALES
    ],
)
def test_flush_tool_cap(shape, face, s):
    node = cube(s) if shape == "cube" else octahedron(s)
    base = node.mesh().volume()
    tool = dice.extrude_on_face(square(0.3 * s), node.faces()[face], 0.1 * s, 0.0)
    mesh = assert_valid(js.difference(node, tool))
    assert mesh.volume() == pytest.approx(base - (0.3 * s) ** 2 * 0.1 * s, rel=1e-6)
