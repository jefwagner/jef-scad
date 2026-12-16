"""R2: results that touch along a curve or at a point are split into manifold solids.

Spec ``boolean-ops.md`` §7.5, "Contact made by the operation"; the cases and their
kinds are ``notes/r2-non-manifold-options.md``. Each case checks the solid count,
OCP's read-back of the STEP file (valid, the same solid count, the volume) and a
closed-form volume.
"""

import math

import pytest

import jefscad as js

pytest.importorskip("OCP")
from ocp_support import is_valid, read_step  # noqa: E402

PI = math.pi


def box(x0, x1, y0, y1, z0, z1):
    return js.cuboid(x1 - x0, y1 - y0, z1 - z0).translate(x0, y0, z0)


def cyl(r, z0, z1, cx=0.0, cy=0.0):
    return js.cylinder(radius=r, height=z1 - z0).translate(cx, cy, z0)


def check(node, solids, volume, tmp_path, rel=1e-6):
    assert node.num_solids() == solids
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    path = tmp_path / "r.step"
    node.export_step(str(path))
    shape, ocp_solids, ocp_volume = read_step(path)
    assert is_valid(shape)
    assert ocp_solids == solids
    assert ocp_volume == pytest.approx(volume, rel=rel)


# ---- kind 1: a difference leaves two pieces touching along a curve


def test_kind1_two_cubes_left_touching_along_a_line(tmp_path):
    """A 2x2x1 plate minus two opposite quarter blocks: two unit cubes along x = y = 1."""
    tool = js.union(box(0, 1, 0, 1, -1, 2), box(1, 2, 1, 2, -1, 2))
    check(js.difference(box(0, 2, 0, 2, 0, 1), tool), 2, 2.0, tmp_path)


def test_kind1_slab_and_ring_left_touching_along_a_circle(tmp_path):
    """A cylinder (r 1, z 0..2) minus a cone whose base (r 1, z = 1) lies on its wall.

    Left: the slab below the cone (pi) and the ring around it (pi minus the frustum
    from r 1 at z = 1 to r 1/2 at z = 2, 7 pi / 12), touching along the base circle.
    """
    cone = js.cone(radius=1.0, height=2.0).translate(0.0, 0.0, 1.0)
    check(js.difference(cyl(1.0, 0.0, 2.0), cone), 2, PI + PI - 7 * PI / 12, tmp_path)


# ---- kind 3: a tangent contact cuts the other operand's face


def half_torus_on_a_tube():
    """A half disc right of r = 0.3 (radius 0.2), revolved: a half torus on a tube.

    Its top and bottom circles (r 0.3, z = +-0.2) are edges where the torus is
    tangent to the horizontal planes.
    """
    d = js.Path2D().start_contour(0.3, -0.2).arc_to(0.3, 0.0, 0.2, -PI / 2, PI / 2).close().finish()
    return js.revolve(d)


def test_kind3_half_torus_standing_on_a_box_touches_it_along_a_tangent_circle(tmp_path):
    """The grid's box:rv-arc-off:union:touch: the torus is tangent to the box's top
    along its bottom circle, which the section cuts into the top face. The faces
    there tie at first order; the second-order tie-break pairs them (§7.5)."""
    area, centroid_r = PI * 0.2**2 / 2, 0.3 + 4 * 0.2 / (3 * PI)
    torus = 2 * PI * centroid_r * area
    cube = js.cuboid(1.0, 1.0, 1.0).translate(-0.5, -0.5, -0.5)
    check(js.union(cube, half_torus_on_a_tube().translate(0.0, 0.0, 0.7)), 2, 1.0 + torus, tmp_path)


# ---- kind 2: a difference leaves one solid touching itself along a curve


def test_kind2_plate_whose_two_square_holes_meet_at_a_corner_line(tmp_path):
    """A 3x3x1 plate minus two unit square holes meeting along x = y = 1.5: one solid
    touching itself there; its hole loop is a figure eight with distinct vertices at
    the touch."""
    plate = box(0, 3, 0, 3, 0, 1)
    tool = js.union(box(0.5, 1.5, 0.5, 1.5, -1, 2), box(1.5, 2.5, 1.5, 2.5, -1, 2))
    check(js.difference(plate, tool), 1, 7.0, tmp_path)


def test_kind2_plate_whose_two_round_holes_are_tangent(tmp_path):
    """A 4x2x1 plate minus two holes of radius 1/2 tangent along x = 1, y = 0."""
    plate = box(-1, 3, -1, 1, 0, 1)
    holes = js.union(cyl(0.5, -1, 2, 0.5, 0), cyl(0.5, -1, 2, 1.5, 0))
    check(js.difference(plate, holes), 1, 8.0 - PI / 2, tmp_path)


# ---- kind 4: a face whose loops touch at a point


@pytest.mark.parametrize("op,volume", [("difference", 6 * PI), ("union", 9 * PI)])
def test_kind4_cylinder_inside_a_cylinder_gives_a_valid_solid(op, volume, tmp_path):
    """A cylinder internally tangent to a larger one pinches each cap: the hole's
    circle touches the outer circle at one point, where each loop gets its own vertex
    (§7.5). The b-rep is checked through OCP; meshing it is not: the cap's crescent
    passes that point twice through two distinct vertices, which the mesher can't
    triangulate without a zero-area triangle (test_coincident's cylinder-in-cylinder
    cases stay xfail; notes/unsupervised-2026-12-16-r2-split.md)."""
    node = getattr(js, op)(cyl(2.0, 0.0, 2.0), cyl(1.0, -0.5, 2.5, 0.0, 1.0))
    assert node.num_solids() == 1
    path = tmp_path / "r.step"
    node.export_step(str(path))
    shape, ocp_solids, ocp_volume = read_step(path)
    assert is_valid(shape)
    assert ocp_solids == 1
    assert ocp_volume == pytest.approx(volume, rel=1e-6)
