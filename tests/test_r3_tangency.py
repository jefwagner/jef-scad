"""R3: tangent contact and degenerate sections.

Spec ``boolean-ops.md`` §3.2 ("Tangent sections") and §7.5. Each case is the minimal
form of a group of R3 (``notes/goal-2026-12-17-r3-tangency.md``) and checks the solid
count, a watertight mesh, OCP's read-back of the STEP file (valid, the same solid
count, the volume) and a closed-form volume.
"""

import math

import pytest

import jef_scad as js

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


# ---- tangent contact along a line


def half_cylinders_back_to_back():
    """Two upright half-cylinders (r 1, z 0..1), both bulging toward +y: A's crown
    line (0, 1) touches B's flat back, the plane y = 1, along a ruling inside both
    faces."""
    a = js.intersection(cyl(1.0, 0.0, 1.0), box(-2, 2, 0, 2, -1, 2))
    b = js.intersection(cyl(1.0, 0.0, 1.0, 0.0, 1.0), box(-2, 2, 1, 3, -1, 2))
    return a, b


@pytest.mark.parametrize("op,solids,volume", [("union", 2, PI), ("difference", 1, PI / 2)])
def test_half_cylinders_back_to_back_touch_along_a_ruling(op, solids, volume, tmp_path):
    a, b = half_cylinders_back_to_back()
    check(getattr(js, op)(a, b), solids, volume, tmp_path)


def elliptical_extrusion():
    """An elliptical wall (semi-axes 1.5 and 0.8), z 0..1, built from two arcs."""
    p = (
        js.Path2D()
        .start_contour(1.5, 0.0)
        .ellipse_arc_to(0, 0, 1.5, 0.8, 0.0, 0, PI)
        .ellipse_arc_to(0, 0, 1.5, 0.8, 0.0, PI, 2 * PI)
        .close()
        .finish()
    )
    return js.extrude(p, 1.0)


@pytest.mark.parametrize("op,solids,volume", [("difference", 1, 1.2 * PI), ("union", 2, 1.2 * PI + 24.0)])
def test_box_tangent_to_an_elliptical_wall_along_a_ruling(op, solids, volume, tmp_path):
    """A box whose face y = 0.8 touches the wall along the ruling x = 0 (the minimal
    form of test_plane_ellipse_extrusion's ell-tangent-top)."""
    tool = box(-3, 3, 0.8, 2.8, -0.5, 1.5)
    check(getattr(js, op)(elliptical_extrusion(), tool), solids, volume, tmp_path)


# ---- a section along an existing edge of one face


def half_torus_on_a_tube():
    """The grid's rv-arc-off: a half disc right of r = 0.3 (radius 0.2), revolved."""
    d = js.Path2D().start_contour(0.3, -0.2).arc_to(0.3, 0.0, 0.2, -PI / 2, PI / 2).close().finish()
    return js.revolve(d)


def test_cylinder_on_a_half_torus_tube_along_its_corner_circle(tmp_path):
    """A cylinder of the tube's radius (z 0.1..1) in the hole of a half torus on a tube: their
    walls coincide for z 0.1..0.2, and the torus's top corner circle (r 0.3, z 0.2)
    lies on the cylinder, tangent to it. The section there is the torus face's own
    edge; the cylinder's wall is cut along it (the minimal form of the grid's R3
    cells, two such tori at equal radii)."""
    torus = 2 * PI * (0.3 + 4 * 0.2 / (3 * PI)) * (PI * 0.2**2 / 2)
    cylinder = PI * 0.3**2 * 0.9
    node = js.union(half_torus_on_a_tube(), cyl(0.3, 0.1, 1.0))
    check(node, 1, torus + cylinder, tmp_path)


# ---- two cylinders tangent along a line (R2's kind 4)


@pytest.mark.parametrize(
    "op,volume", [("difference", 6 * PI), ("union", 9 * PI), ("intersection", 2 * PI)]
)
def test_cylinder_internally_tangent_to_a_cylinder(op, volume, tmp_path):
    """A cylinder (r 1, centre (0, 1)) inside one of radius 2, touching it along the
    line x = 0, y = 2. The walls are split along that line, a section edge; each cap
    of the difference and the union is a crescent pinched there, a figure eight with
    one vertex per fan (§7.5), and meshes."""
    node = getattr(js, op)(cyl(2.0, 0.0, 2.0), cyl(1.0, -0.5, 2.5, 0.0, 1.0))
    check(node, 1, volume, tmp_path)


# ---- a tool through a cone's apex


@pytest.mark.parametrize("s", [1.0, 1e-3, 1e3])
def test_bore_whose_wall_passes_through_a_cone_apex(s, tmp_path):
    """A cone (base radius 1, apex at z = 2) minus a bore of radius 0.1 whose wall
    passes through the apex (axis at x = 0.1). The section reaches the apex, where
    the cone has no normal; it ends there. The bore takes the integral of the cone's
    height 2 - 2 rho over its disc rho <= 0.2 cos(theta): pi / 50 - 0.064 / 9."""
    cone = js.cone(radius=1.0, height=2.0).scale(s, s, s)
    bore = cyl(0.1, -1.0, 3.0, 0.1, 0.0).scale(s, s, s)
    volume = 2 * PI / 3 - (PI / 50 - 0.064 / 9)
    check(js.difference(cone, bore), 1, volume * s**3, tmp_path)


# ---- extreme scale


@pytest.mark.slow
@pytest.mark.parametrize("s", [1e-5, 1e-6])
def test_truncated_steinmetz_at_a_small_scale(s, tmp_path):
    """A cylinder (r 1, |z| <= 1/2) and a long one along x: each cap plane is
    parallel to the second axis. That test compared a dot product of unit vectors
    with 1e-12 of the radius, a length, so below a radius of 1e-4 the rotated axis's
    roundoff read as oblique and the caps went uncut. Volume
    4 ((1 - 0.75^1.5) / 3 + pi / 6 - sqrt(3) / 2 + 1)."""
    a = js.cylinder(radius=s, height=s).translate(0.0, 0.0, -0.5 * s)
    b = js.cylinder(radius=s, height=4.0 * s).rotate_y(PI / 2).translate(-2.0 * s, 0.0, 0.0)
    volume = 4 * ((1 - 0.75**1.5) / 3 + PI / 6 - math.sqrt(3) / 2 + 1)
    check(js.intersection(a, b), 1, volume * s**3, tmp_path)


@pytest.mark.parametrize("s", [500.0, 1e3, 2e3])
def test_half_ring_rotated_and_stretched(s, tmp_path):
    """Half a ring (r 1..2, z 0..1) rotated by 0.5 and stretched 2x along x, then
    scaled. Two collinear pieces of one cap outline (the cut line) read as crossing
    through roundoff in the mesher's loop check; boxes that are apart are now
    rejected exactly. Volume 1.5 pi x 2 x s^3."""
    ring = js.Path2D().start_contour(1, 0).line_to(2, 0).line_to(2, 1).line_to(1, 1).close().finish()
    half = js.difference(js.revolve(ring), js.cuboid(5, 10, 4).translate(0, -5, -1))
    node = half.rotate_z(0.5).scale(2.0, 1.0, 1.0).scale(s, s, s)
    check(node, 1, 3 * PI * s**3, tmp_path)
