"""Per-face color API and propagation through booleans, meshes, and viewers."""

import msgpack
import pytest

import jef_scad as js


RED = js.Color.from_hex("#ff0000")
BLUE = js.Color.from_hex("#0000ff")
GREEN = js.Color.from_hex("#00ff00")
ORANGE = js.Color.from_hex("#ff8800")


def unique_hex(colors):
    return {c.hex() for c in colors if c is not None}


def test_color_srgb_accessors_and_repr():
    color = js.Color(255, 136, 0)
    assert color.space() == "srgb"
    assert color.rgb() == (255, 136, 0)
    assert color.hex() == "#ff8800"
    assert color.components() == [1.0, 136 / 255, 0.0]
    assert repr(color) == 'Color.from_hex("#ff8800")'
    assert str(color) == "#ff8800"

    clone = eval(repr(color), vars(js))
    assert clone.space() == color.space()
    assert clone.components() == pytest.approx(color.components())
    assert clone.hex() == color.hex()


def test_color_oklab_and_oklch_roundtrip():
    lab = js.Color.from_oklab(0.5, 0.1, -0.1)
    assert lab.space() == "oklab"
    assert lab.components() == pytest.approx([0.5, 0.1, -0.1])
    assert repr(lab) == "Color.from_oklab(0.5, 0.1, -0.1)"
    lab_clone = eval(repr(lab), vars(js))
    assert lab_clone.space() == "oklab"
    assert lab_clone.components() == pytest.approx(lab.components())

    lch = js.Color.from_oklch(0.5, 0.1, 1.2)
    assert lch.space() == "oklch"
    assert repr(lch) == "Color.from_oklch(0.5, 0.1, 1.2)"
    lch_clone = eval(repr(lch), vars(js))
    assert lch_clone.space() == "oklch"
    assert lch_clone.components() == pytest.approx(lch.components())

    red = js.Color.from_oklab(0.627955, 0.224863, 0.125846)
    assert red.hex() == "#ff0000"


def test_color_rejects_invalid_input():
    with pytest.raises(ValueError):
        js.Color.from_hex("ff0000")
    with pytest.raises(ValueError):
        js.Color.from_hex("#ff00")
    with pytest.raises(ValueError):
        js.Color.from_oklab(float("nan"), 0.0, 0.0)


def test_node_color_is_metadata_and_repr_roundtrips():
    node = js.cuboid(10, 10, 10).color(ORANGE)
    assert repr(node) == (
        'cuboid(dx=10.0, dy=10.0, dz=10.0).color(Color.from_hex("#ff8800"))'
    )
    assert "    color: #ff8800" in str(node)
    clone = eval(repr(node), vars(js))
    assert repr(clone) == repr(node)
    assert clone.mesh().face_colors[0].hex() == "#ff8800"

    lab_node = js.cuboid(1, 1, 1).color(js.Color.from_oklab(0.5, 0.1, -0.1))
    assert "color: oklab(0.5, 0.1, -0.1)" in str(lab_node)
    assert "Color.from_oklab(0.5, 0.1, -0.1)" in repr(lab_node)


def test_node_color_repr_preserves_authored_position():
    assert repr(js.cuboid(1, 1, 1).color(RED).translate(1, 0, 0)) == (
        'cuboid(dx=1.0, dy=1.0, dz=1.0).color(Color.from_hex("#ff0000"))'
        ".translate(1.0, 0.0, 0.0)"
    )
    assert repr(js.cuboid(1, 1, 1).translate(1, 0, 0).color(RED)) == (
        'cuboid(dx=1.0, dy=1.0, dz=1.0).translate(1.0, 0.0, 0.0)'
        '.color(Color.from_hex("#ff0000"))'
    )


def test_node_color_replaces_metadata_instead_of_nesting():
    node = js.cuboid(1, 1, 1).color(RED).color(BLUE)
    assert repr(node).count(".color(") == 1
    assert repr(node).endswith('color(Color.from_hex("#0000ff"))')
    assert node.mesh().face_colors[0].hex() == "#0000ff"


def test_color_survives_transform_and_selection():
    node = js.cuboid(2, 3, 4).color(RED).translate(10, 0, 0).rotate_z(0.25)
    mesh = node.mesh()
    assert unique_hex(mesh.face_colors) == {"#ff0000"}

    picked = js.select_largest(node)
    assert unique_hex(picked.mesh().face_colors) == {"#ff0000"}


def test_boolean_inherits_parent_face_colors():
    base = js.cuboid(10, 10, 10).color(RED)
    tool = js.cuboid(2, 2, 5).translate(4, 4, 5).color(BLUE)
    result = js.difference(base, tool)
    colors = result.mesh().face_colors
    assert unique_hex(colors) == {"#ff0000", "#0000ff"}


def test_boolean_node_color_overrides_all_result_faces():
    base = js.cuboid(10, 10, 10).color(RED)
    tool = js.cuboid(2, 2, 5).translate(4, 4, 5).color(BLUE)
    result = js.difference(base, tool).color(GREEN)
    assert unique_hex(result.mesh().face_colors) == {"#00ff00"}


def test_intersection_inherits_parent_face_colors():
    a = js.cuboid(10, 10, 10).color(RED)
    b = js.cuboid(10, 10, 10).translate(5, 0, 0).color(BLUE)
    assert unique_hex(js.intersection(a, b).mesh().face_colors) == {
        "#ff0000",
        "#0000ff",
    }


def test_coincident_face_uses_left_operand_color():
    a = js.cuboid(10, 10, 10).color(RED)
    b = js.cuboid(10, 10, 10).translate(5, 0, 0).color(BLUE)
    mesh = js.union(a, b).mesh()
    verts = mesh.vertices
    tris = mesh.triangles
    colors = mesh.face_colors
    # The y=0 face is a merged coincident face; the left/A color must win.
    front = [
        i
        for i, tri in enumerate(tris)
        if all(abs(verts[vertex][1]) < 1e-9 for vertex in tri)
    ]
    assert front
    assert {colors[i].hex() for i in front} == {"#ff0000"}

    uncolored_left = js.union(
        js.cuboid(10, 10, 10),
        js.cuboid(10, 10, 10).translate(5, 0, 0).color(BLUE),
    ).mesh()
    uncolored_front = [
        i
        for i, tri in enumerate(uncolored_left.triangles)
        if all(abs(uncolored_left.vertices[vertex][1]) < 1e-9 for vertex in tri)
    ]
    assert uncolored_front
    assert all(uncolored_left.face_colors[i] is None for i in uncolored_front)


def test_mesh_face_colors_and_refinement_preserve_color():
    mesh = js.cuboid(10, 10, 10).color(RED).mesh()
    assert len(mesh.face_colors) == len(mesh.triangles)
    assert unique_hex(mesh.face_colors) == {"#ff0000"}

    mesh.legalize()
    assert unique_hex(mesh.face_colors) == {"#ff0000"}


def test_viewer_payload_colors():
    from jef_scad.viewers import MeshViewer

    colored = js.cuboid(2, 2, 2).color(RED).mesh()
    payload = msgpack.unpackb(MeshViewer(colored)._mesh_msgpack, raw=False)
    assert payload["version"] == 3
    assert len(payload["colors"]) == 4 * len(colored.triangles)
    for i in range(0, len(payload["colors"]), 4):
        assert payload["colors"][i : i + 4] == [1.0, 0.0, 0.0, 1.0]

    plain = js.cuboid(2, 2, 2).mesh()
    plain_payload = msgpack.unpackb(MeshViewer(plain)._mesh_msgpack, raw=False)
    assert plain_payload["colors"] == []
