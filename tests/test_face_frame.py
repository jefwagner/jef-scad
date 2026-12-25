"""Face descriptors and Python face-frame helpers."""

import math

import pytest

import jef_scad as js
from jef_scad import dice


def cube_points():
    return [
        (x, y, z)
        for x in (0.0, 1.0)
        for y in (0.0, 1.0)
        for z in (0.0, 1.0)
    ]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return (
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    )


def norm(a):
    return math.sqrt(dot(a, a))


def approx(a, b, tol=1e-9):
    assert len(a) == len(b)
    assert all(abs(x - y) <= tol for x, y in zip(a, b)), (a, b)


def face_with_normal(faces, normal):
    return next(f for f in faces if all(abs(x - y) <= 1e-9 for x, y in zip(f["normal"], normal)))


def test_cube_faces_are_zero_indexed_quads():
    faces = js.convex_hull(cube_points()).faces()
    assert len(faces) == 6
    assert [f["index"] for f in faces] == list(range(6))
    assert all(f["solid"] == 0 for f in faces)
    assert all(f["surface"] == "plane" for f in faces)
    assert {tuple(round(c) for c in f["normal"]) for f in faces} == {
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    }
    for face in faces:
        assert len(face["loops"]) == 1
        assert len(face["loops"][0]) == 4
        normal = face["normal"]
        center = face["center"]
        for axis in range(3):
            other = [i for i in range(3) if i != axis]
            if abs(normal[axis]) > 0.5:
                assert center[axis] == pytest.approx(1.0 if normal[axis] > 0 else 0.0)
                for i in other:
                    assert center[i] == pytest.approx(0.5)
        assert norm(normal) == pytest.approx(1.0)


def test_tetrahedron_faces_are_triangles():
    faces = js.convex_hull(
        [(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)]
    ).faces()
    assert len(faces) == 4
    assert all(len(f["loops"]) == 1 and len(f["loops"][0]) == 3 for f in faces)
    assert all(norm(f["normal"]) == pytest.approx(1.0) for f in faces)


def test_frame_is_right_handed_and_round_trips_points():
    face = face_with_normal(js.convex_hull(cube_points()).faces(), (1.0, 0.0, 0.0))
    frame = dice.face_frame(face)
    approx(cross(frame.u, frame.v), frame.n)
    assert dot(frame.u, frame.v) == pytest.approx(0.0)
    assert dot(frame.u, frame.n) == pytest.approx(0.0)
    assert dot(frame.v, frame.n) == pytest.approx(0.0)
    assert frame.to_local(frame.origin) == pytest.approx((0.0, 0.0))

    for point in face["loops"][0]:
        uv = frame.to_local(point)
        back = frame.to_world(uv)
        approx(back, point)


def test_default_up_is_projected_world_z_with_y_fallback():
    faces = js.convex_hull(cube_points()).faces()

    side = dice.face_frame(face_with_normal(faces, (1.0, 0.0, 0.0)))
    approx(side.v, (0.0, 0.0, 1.0))
    approx(side.u, (0.0, 1.0, 0.0))

    top = dice.face_frame(face_with_normal(faces, (0.0, 0.0, 1.0)))
    approx(top.v, (0.0, 1.0, 0.0))
    approx(top.u, (1.0, 0.0, 0.0))


def test_explicit_rotation_spins_the_local_axes():
    face = face_with_normal(js.convex_hull(cube_points()).faces(), (1.0, 0.0, 0.0))
    frame = dice.face_frame(face, rotate=math.pi / 2)
    approx(frame.u, (0.0, 0.0, 1.0))
    approx(frame.v, (0.0, -1.0, 0.0))
    approx(cross(frame.u, frame.v), frame.n)


def test_face_outline_is_the_projected_face():
    faces = js.convex_hull(cube_points()).faces()
    for face in faces:
        outline = dice.face_outline(face)
        assert outline.area() == pytest.approx(1.0)
        (umin, vmin), (umax, vmax) = outline.bounds()
        assert umax - umin == pytest.approx(1.0)
        assert vmax - vmin == pytest.approx(1.0)


def test_place_and_localize_round_trip_for_every_cube_face():
    faces = js.convex_hull(cube_points()).faces()
    for face in faces:
        frame = dice.face_frame(face)
        node = js.cuboid(0.2, 0.3, 0.4)
        moved = frame.place(node, local_origin=(0.0, 0.0, -0.5))
        back = frame.localize(moved).mesh()
        assert back.volume() == pytest.approx(0.2 * 0.3 * 0.4)
        lo, hi = back.bounds()
        approx(lo, (0.0, 0.0, -0.5), tol=1e-9)
        approx(hi, (0.2, 0.3, -0.1), tol=1e-9)


def test_dice_faces_wrapper_matches_node_faces():
    node = js.convex_hull(cube_points())
    assert dice.faces(node) == node.faces()
