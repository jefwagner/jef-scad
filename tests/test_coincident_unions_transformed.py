"""Unions of boxes that share coplanar faces, built in a rotated or mirrored frame.

The minimal cases behind the transform test's `lshape` and `three-boxes` under a rotation
or a mirror (`tests/test_boolean_transform.py`, `notes/state-2026-12.md` §1d): each part
is built from primitives that are already transformed, then unioned, so the coincident
faces are found and merged in the transformed frame. The same parts built in the
authoring frame are the reference.
"""

import pytest

import jefscad as js

OBLIQUE = ((1.0, 2.0, 3.0), 0.9)


def oblique(n):
    return n.rotate(*OBLIQUE)


def mirror_x(n):
    return n.scale(-1.0, 1.0, 1.0)


def box(t, x0, x1, y0, y1, z0, z1):
    return t(js.cuboid(x1 - x0, y1 - y0, z1 - z0).translate(x0, y0, z0))


def check(node, volume, faces, solids=1):
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert mesh.volume() == pytest.approx(volume, rel=1e-9)
    assert node.num_solids() == solids
    assert len(node.faces()) == faces


# ----------------------------------------------------------------- a rotated frame

_ROTATED = pytest.mark.xfail(
    strict=True, reason="a corner at the plane chart's origin comes back as 1e-17: the loop keeps it twice"
)


@_ROTATED
def test_a_rotated_box_unioned_with_itself():
    check(js.union(oblique(js.cuboid(2, 1, 1)), oblique(js.cuboid(2, 1, 1))), 2.0, 6)


@_ROTATED
def test_rotated_boxes_side_by_side():
    check(js.union(box(oblique, 0, 1, 0, 1, 0, 1), box(oblique, 1, 2, 0, 1, 0, 1)), 2.0, 6)


@_ROTATED
def test_a_rotated_lshape():
    """`lshape` under `rotate-oblique`: "face loop 0 has a zero-length edge"."""
    check(js.union(box(oblique, 0, 2, 0, 1, 0, 1), box(oblique, 0, 1, 0, 2, 0, 1)), 3.0, 8)


@pytest.mark.xfail(
    strict=True, reason="the merged wall snaps to a vertex the first union welded away (an orphan)"
)
@pytest.mark.parametrize("nest", ["(ab)c", "a(bc)"])
def test_a_rotated_stack_of_three_boxes(nest):
    """`three-boxes` under `rotate-translate`: "open result". The three share the x = 0
    wall; the union that merges a wall which an earlier union already merged fails."""

    def t(n):
        return n.rotate_x(0.4).translate(2.0, 0.0, 1.0)

    a, b, c = box(t, 0, 3, 0, 1, 0, 1), box(t, 0, 2, 0, 1, 1, 2), box(t, 0, 1, 0, 1, 2, 3)
    node = js.union(js.union(a, b), c) if nest == "(ab)c" else js.union(a, js.union(b, c))
    check(node, 6.0, 10)


# ----------------------------------------------------------------- mirrored primitives

_MIRRORED = pytest.mark.xfail(strict=True, reason="open result: edge 2 has 1 coedges")


@_MIRRORED
def test_a_union_of_mirrored_boxes():
    """The minimal case: mirroring the union afterwards works, and so does one mirrored box."""
    check(js.union(js.cuboid(2, 1, 1).scale(-1, 1, 1), js.cuboid(1, 2, 1).scale(-1, 1, 1)), 3.0, 8)
