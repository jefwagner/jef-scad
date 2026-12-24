"""Repeated queries on one Node must be identical (and, once cached, cheap).

Pins behavior across the compile-cache change: results must not depend on
whether a compiled node was served from the cache.
"""

import numpy as np

import jef_scad as js
from jef_scad import dice

FONT = "tests/data/DejaVuSans.ttf"


def octahedron():
    pts = [(0, 0, -1), (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1)]
    return js.convex_hull(pts)


def square(side):
    h = side / 2.0
    return (
        js.Path2D().start_contour(-h, -h).line_to(h, -h).line_to(h, h).line_to(-h, h).close().finish()
    )


def engraved():
    node = octahedron()
    faces = node.faces()
    tools = [dice.extrude_on_face(square(0.3), faces[i], 0.2, 0.01) for i in (0, 5)]
    return js.difference(node, js.union(*tools))


def mesh_arrays(node):
    m = node.mesh()
    return np.asarray(m.vertices), np.asarray(m.triangles), m.volume()


def test_repeated_faces_identical():
    node = engraved()
    assert node.faces() == node.faces()


def test_repeated_mesh_identical_and_independent():
    node = engraved()
    v1, t1, vol1 = mesh_arrays(node)
    v2, t2, vol2 = mesh_arrays(node)
    assert np.array_equal(v1, v2) and np.array_equal(t1, t2) and vol1 == vol2


def test_faces_then_mesh_then_num_solids():
    node = engraved()
    n_faces = len(node.faces())
    vol = node.mesh().volume()
    assert node.num_solids() == 1
    assert len(node.faces()) == n_faces
    assert node.mesh().volume() == vol


def test_separately_built_equal_nodes_agree():
    a, b = engraved(), engraved()
    assert a.faces() == b.faces()
    assert a.mesh().volume() == b.mesh().volume()


def test_shared_child_in_two_parents():
    base = js.cuboid(dx=2, dy=2, dz=2)
    hole = js.cuboid(dx=1, dy=1, dz=3)
    cut = js.difference(base, hole)
    grown = js.union(cut, js.cuboid(dx=1, dy=1, dz=1).translate(5, 0, 0))
    assert abs(cut.mesh().volume() - 6.0) < 1e-9
    assert abs(grown.mesh().volume() - 7.0) < 1e-9
    assert abs(cut.mesh().volume() - 6.0) < 1e-9


def test_transform_does_not_alias_cached_child():
    box = js.cuboid(dx=1, dy=2, dz=3)
    moved = box.translate(10, 0, 0)
    assert box.mesh().volume() == moved.mesh().volume()
    assert np.asarray(box.mesh().vertices).max(axis=0)[0] < 5
    assert np.asarray(moved.mesh().vertices).min(axis=0)[0] > 5


def test_mesh_params_not_cached_across_calls():
    node = js.sphere(radius=1.0)
    coarse = node.mesh(linear_deflection=0.1)
    fine = node.mesh(linear_deflection=0.001)
    assert len(fine.triangles) > len(coarse.triangles)
    assert len(node.mesh(linear_deflection=0.1).triangles) == len(coarse.triangles)


def test_failed_compile_error_is_stable():
    a = js.cuboid(dx=1, dy=1, dz=1)
    bad = js.difference(a, a.translate(0.5, 0, 0)).scale(2, 2, 2)
    errs = []
    for _ in range(2):
        try:
            bad.mesh()
            errs.append(None)
        except Exception as e:  # noqa: BLE001
            errs.append((type(e), str(e)))
    assert errs[0] == errs[1]
