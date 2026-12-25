"""Node and Path2D debug/pretty-print diagnostics."""

import math

import pytest

import jef_scad as js


def square_path():
    return (
        js.Path2D()
        .start_contour(0.0, 0.0)
        .line_to(10.0, 0.0)
        .line_to(10.0, 10.0)
        .line_to(0.0, 10.0)
        .close()
        .finish()
    )


def roundtrip(node):
    clone = eval(repr(node), vars(js))
    assert repr(clone) == repr(node)
    assert str(clone) == str(node)


def test_node_repr_primitives():
    assert repr(js.cuboid(1, 2, 3)) == "cuboid(dx=1.0, dy=2.0, dz=3.0)"
    assert repr(js.sphere(0.5)) == "sphere(radius=0.5)"
    assert repr(js.cylinder(0.5, 2)) == "cylinder(radius=0.5, height=2.0)"
    assert repr(js.cone(0.5, 2)) == "cone(radius=0.5, height=2.0)"


def test_node_repr_transform_chain_preserves_commands():
    node = (
        js.cuboid(1, 2, 3)
        .translate(1, 2, 3)
        .rotate_x(0.1)
        .rotate_y(0.2)
        .rotate_z(0.3)
        .rotate((1, 2, 3), 0.4)
        .scale(2)
    )
    assert repr(node) == (
        "cuboid(dx=1.0, dy=2.0, dz=3.0)"
        ".translate(1.0, 2.0, 3.0)"
        ".rotate_x(0.1)"
        ".rotate_y(0.2)"
        ".rotate_z(0.3)"
        ".rotate((1.0, 2.0, 3.0), 0.4)"
        ".scale(2.0)"
    )
    assert repr(js.cuboid(1, 2, 3).scale(2, 3, 4)).endswith(
        ".scale(2.0, 3.0, 4.0)"
    )


def test_node_repr_booleans_and_selects():
    a = js.sphere(1)
    b = js.cylinder(1, 2).translate(0, 0, 1)
    assert repr(js.union(a, b)) == (
        "union(sphere(radius=1.0), cylinder(radius=1.0, height=2.0)"
        ".translate(0.0, 0.0, 1.0))"
    )
    assert repr(js.intersection(a, b)) == (
        "intersection(sphere(radius=1.0), cylinder(radius=1.0, height=2.0)"
        ".translate(0.0, 0.0, 1.0))"
    )
    assert repr(js.difference(a, b)) == (
        "difference(sphere(radius=1.0), cylinder(radius=1.0, height=2.0)"
        ".translate(0.0, 0.0, 1.0))"
    )
    assert repr(js.select_largest(js.union(a, b))) == (
        "select_largest(union(sphere(radius=1.0), "
        "cylinder(radius=1.0, height=2.0).translate(0.0, 0.0, 1.0)))"
    )
    assert repr(js.select_closest_to(a, (1, 2, 3))) == (
        "select_closest_to(sphere(radius=1.0), (1.0, 2.0, 3.0))"
    )
    assert repr(js.select_contains(a, (1, 2, 3))) == (
        "select_contains(sphere(radius=1.0), (1.0, 2.0, 3.0))"
    )


def test_node_repr_path_primitives_and_roundtrip():
    path = square_path()
    extrude = js.extrude(path, 5.0)
    assert repr(extrude).startswith(
        "extrude(path=Path2D().start_contour(0.0, 0.0)"
    )
    assert repr(extrude).endswith(", height=5.0)")
    assert repr(js.pyramid(path, 3.0)).startswith("pyramid(path=Path2D()")
    roundtrip(extrude)
    roundtrip(js.pyramid(path, 3.0))


def test_node_repr_hull_is_complete():
    points = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1), (1, 1, 1)]
    node = js.convex_hull(points)
    text = repr(node)
    assert text.startswith("convex_hull(points=[")
    assert "(1.0, 1.0, 1.0)" in text
    assert "more" not in text
    roundtrip(node)


def test_node_repr_roundtrips_representative_graph():
    path = square_path()
    base = js.cuboid(10, 10, 10)
    tool = js.sphere(1).translate(2, 3, 4)
    graph = js.difference(base, js.union(tool, js.extrude(path, 2))).rotate_z(0.25)
    roundtrip(graph)


def test_node_str_tree_associates_transforms_with_their_node():
    a = js.sphere(0.5).translate(0, 0, 0.5)
    b = js.cylinder(0.5, 0.0)
    node = js.union(a, b).translate(2, 3, -0.5).rotate((1, 1, 1), 0.7413)
    assert str(node) == (
        "union\n"
        "    trans: translate(2.0, 3.0, -0.5)\n"
        "           rotate((1.0, 1.0, 1.0), 0.7413)\n"
        "    ├── sphere(radius=0.5)\n"
        "    │   trans: translate(0.0, 0.0, 0.5)\n"
        "    └── cylinder(radius=0.5, height=0.0)"
    )


def test_node_str_tree_nests_booleans():
    base = js.cuboid(10, 10, 10)
    inner = js.union(
        js.sphere(1).translate(0, 0, 5),
        js.cylinder(1, 2).translate(2, 0, 0),
    )
    node = js.difference(base, inner)
    assert str(node) == (
        "difference\n"
        "    ├── cuboid(dx=10.0, dy=10.0, dz=10.0)\n"
        "    └── union\n"
        "        ├── sphere(radius=1.0)\n"
        "        │   trans: translate(0.0, 0.0, 5.0)\n"
        "        └── cylinder(radius=1.0, height=2.0)\n"
        "            trans: translate(2.0, 0.0, 0.0)"
    )


def test_node_str_truncates_long_transform_chains_but_repr_does_not():
    node = js.sphere(1)
    for _ in range(6):
        node = node.translate(1, 0, 0)
    tree = str(node)
    assert tree.startswith(
        "sphere(radius=1.0)\n"
        "    trans: translate(1.0, 0.0, 0.0)\n"
        "           translate(1.0, 0.0, 0.0)\n"
        "           translate(1.0, 0.0, 0.0)\n"
        "           translate(1.0, 0.0, 0.0)\n"
        "           ... (+2 more)"
    )
    assert repr(node).count("translate(1.0, 0.0, 0.0)") == 6


def test_node_str_truncates_hull_points():
    points = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1), (1, 1, 1)]
    text = str(js.convex_hull(points))
    assert text == (
        "convex_hull(points=[(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), "
        "(0.0, 1.0, 0.0), (0.0, 0.0, 1.0), ... (+1 more)])"
    )


def test_node_str_truncates_boolean_children():
    nodes = [js.sphere(float(i)) for i in range(10)]
    node = js.union(*nodes)
    tree = str(node)
    assert tree.startswith("union\n    ├── sphere(radius=0.0)")
    assert tree.endswith("    └── ... (+2 more)")
    assert "sphere(radius=7.0)" in tree
    assert "sphere(radius=8.0)" not in tree
    assert repr(node).count("sphere(radius=") == 10


def test_node_str_shows_path_summary_and_repr_shows_expression():
    path = square_path()
    node = js.extrude(path, 5.0)
    assert str(node) == "extrude(path=<Path2D: 1 contours, 4 segments>, height=5.0)"
    assert "Path2D().start_contour" in repr(node)
    assert "<Path2D:" not in repr(node)


def test_path_repr_and_str():
    path = square_path()
    assert repr(path) == (
        "Path2D().start_contour(0.0, 0.0)"
        ".line_to(10.0, 0.0)"
        ".line_to(10.0, 10.0)"
        ".line_to(0.0, 10.0)"
        ".line_to(0.0, 0.0).close()"
    )
    assert str(path) == (
        "Path2D(contours=1, segments=4, closed=True, "
        "bounds=((0.0, 0.0), (10.0, 10.0)))"
    )


def test_empty_path_repr_and_str():
    path = js.Path2D()
    assert repr(path) == "Path2D()"
    assert str(path) == "Path2D(contours=0, segments=0, closed=True, bounds=None)"


def test_path_repr_roundtrips_line_quad_cubic_and_arc():
    path = (
        js.Path2D()
        .start_contour(0.0, 0.0)
        .line_to(10.0, 0.0)
        .quad_to(12.0, 5.0, 10.0, 10.0)
        .cubic_to(7.0, 13.0, 3.0, 13.0, 0.0, 10.0)
        .line_to(0.0, 0.0)
        .close()
        .finish()
    )
    clone = eval(repr(path), vars(js))
    assert repr(clone) == repr(path)
    assert str(clone) == str(path)

    arc_path = (
        js.Path2D()
        .start_contour(1.0, 0.0)
        .arc_to(0.0, 0.0, 1.0, 0.0, math.pi)
        .line_to(1.0, 0.0)
        .close()
        .finish()
    )
    arc_clone = eval(repr(arc_path), vars(js))
    assert repr(arc_clone) == repr(arc_path)
    assert str(arc_clone) == str(arc_path)


def test_formatting_does_not_compile_or_require_geometry():
    a = js.sphere(1)
    b = js.cylinder(1, 2)
    node = js.union(a, b).translate(1, 0, 0)
    assert repr(node).startswith("union(sphere(radius=1.0)")
    assert str(node).startswith("union\n    trans: translate(1.0, 0.0, 0.0)")
    # (a transform of a boolean result used to be an error; it is a b-rep transform now)
    boxes = js.union(js.cuboid(1, 1, 1), js.cuboid(1, 1, 1).translate(0.5, 0, 0))
    assert boxes.translate(1, 0, 0).mesh().volume() == pytest.approx(1.5, rel=1e-6)


def test_transform_ast_refactor_preserves_geometry():
    node = js.cuboid(2, 3, 4).translate(10, 0, 0).rotate_z(math.pi / 2).scale(2)
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.volume() == pytest.approx(2 * 3 * 4 * 8)
    lo, hi = mesh.bounds()
    assert hi[0] - lo[0] == pytest.approx(6.0)
    assert hi[1] - lo[1] == pytest.approx(4.0)
    assert lo == pytest.approx((-6.0, 20.0, 0.0))
    assert hi == pytest.approx((0.0, 24.0, 8.0))
