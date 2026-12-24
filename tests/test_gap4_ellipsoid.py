"""Gap 4, run 1: the rational NURBS surface kind and the ellipsoid.

Spec ``geometry.md`` §3.8 and §5; the goal is ``notes/goal-2026-12-18-gap4-ellipsoid.md``.
Any affine map that is not a similarity makes a sphere an ellipsoid, the constrained
rational NURBS surface (a rational B-spline in STEP); a non-uniform scale makes a tube's or
a puck's cylinder face an elliptic extrusion wall.

Only one operand is mapped (decision 5): the box and the extrusion are not. Each of them
is the half space below a plane near the other operand, so every op's volume is a closed
form: an ellipsoid's part below a plane is a cap of the unit sphere below the pulled-back
plane, times the map's determinant; an elliptic tube's part is a segment of two ellipses
times its height. Each case checks the solid count, ``mesh()`` (watertight, manifold,
outward, the volume within 1%) and OCP's read-back of the STEP file (valid, the solid
count, the volume) at three scales.
"""

import math

import pytest

import jef_scad as js

pytest.importorskip("OCP")
from ocp_support import is_valid, read_step  # noqa: E402

PI = math.pi
SCALES = (1.0, 1e-3, 1e3)
# OCP integrates the exact surfaces: the rational B-spline, the elliptic walls.
REL = 1e-5

# ------------------------------------------------------------------ linear algebra


def matmul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]


def scale_m(sx, sy, sz):
    return [[sx, 0.0, 0.0], [0.0, sy, 0.0], [0.0, 0.0, sz]]


def rotation_m(axis, angle):
    n = math.sqrt(sum(x * x for x in axis))
    x, y, z = (c / n for c in axis)
    c, s = math.cos(angle), math.sin(angle)
    t = 1.0 - c
    return [
        [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
        [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
        [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
    ]


def det3(a):
    return (
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    )


# ------------------------------------------------------------------ the maps (decision 2)

# name -> ops applied in order (node methods), each op also a matrix
MAPS = {
    # an axis-aligned non-uniform scale (the grid's)
    "scale": [("scale", (1.0, 1.3, 0.7))],
    # a rotation, then a non-uniform scale: the semi-diameters are oblique
    "rotate-scale": [("rotate", ((1.0, 2.0, 3.0), 0.7)), ("scale", (1.0, 1.3, 0.7))],
    # a shear: a scale, a rotation, another scale (a general linear map)
    "shear": [
        ("scale", (0.8, 1.1, 1.0)),
        ("rotate", ((1.0, -1.0, 2.0), 0.9)),
        ("scale", (1.3, 0.8, 1.1)),
    ],
}


def apply_map(node, name):
    for op, arg in MAPS[name]:
        node = node.scale(*arg) if op == "scale" else node.rotate(*arg)
    return node


def map_matrix(name):
    m = scale_m(1.0, 1.0, 1.0)
    for op, arg in MAPS[name]:
        step = scale_m(*arg) if op == "scale" else rotation_m(*arg)
        m = matmul(step, m)
    return m


# ------------------------------------------------------------------ the operands

R = 0.9  # the sphere's radius
CENTER = (0.1, -0.2, 0.05)  # where the mapped sphere is moved to


def ellipsoid(name):
    return apply_map(js.sphere(R), name).translate(*CENTER)


def ellipsoid_below(name, n, d):
    """Volume of the ellipsoid on the side `n . x <= d` of a plane (`n` unit)."""
    m = map_matrix(name)
    lt_n = [sum(m[i][j] * n[i] for i in range(3)) * R for j in range(3)]  # (R M)^T n
    delta = (d - sum(a * b for a, b in zip(n, CENTER))) / math.sqrt(sum(x * x for x in lt_n))
    delta = max(-1.0, min(1.0, delta))
    below_unit = PI * (1.0 + delta) ** 2 * (2.0 - delta) / 3.0
    return abs(det3(m)) * R**3 * below_unit


def ellipsoid_volume(name):
    return abs(det3(map_matrix(name))) * 4.0 / 3.0 * PI * R**3


# The box: x and y in [-3, 3], z in [-3, Z0]: the half space z <= Z0 near the ellipsoid.
Z0 = 0.17
BOX_VOLUME = 36.0 * (Z0 + 3.0)


def box():
    return js.cuboid(6.0, 6.0, Z0 + 3.0).translate(-3.0, -3.0, -3.0)


# The extrusion: a right triangle extruded over z in [-3, 3]; its hypotenuse x + y = D0
# cuts the ellipsoid, its other sides are far from it.
D0 = 0.21
PRISM_VOLUME = 0.5 * (D0 + 6.0) ** 2 * 6.0


def prism():
    path = js.Path2D().start_contour(-3.0, -3.0).line_to(D0 + 3.0, -3.0).line_to(-3.0, D0 + 3.0).close().finish()
    return js.extrude(path, 6.0).translate(0.0, 0.0, -3.0)


PRISM_PLANE = ((1.0 / math.sqrt(2.0), 1.0 / math.sqrt(2.0), 0.0), D0 / math.sqrt(2.0))

# ------------------------------------------------------------------ checks


def expected(op, v_mapped, v_other, v_inter):
    return {
        "union": v_mapped + v_other - v_inter,
        "difference": v_mapped - v_inter,
        "intersection": v_inter,
    }[op]


def combine(op, a, b):
    return {"union": js.union, "difference": js.difference, "intersection": js.intersection}[op](a, b)


def check(node, solids, volume, s, v_ref, tmp_path):
    """Solid count, mesh (watertight, manifold, outward, within 1%), OCP's read-back."""
    assert node.num_solids() == solids
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert mesh.volume() > 0.0, "the mesh is inward"
    assert mesh.volume() == pytest.approx(volume * s**3, rel=1e-2)
    path = tmp_path / "r.step"
    node.export_step(str(path))
    shape, ocp_solids, ocp_volume = read_step(path)
    assert is_valid(shape)
    assert ocp_solids == solids
    # OCP's integration is relative to the solid it measures: a union with the large box
    # or prism is measured to ~1e-6 of that
    assert ocp_volume == pytest.approx(volume * s**3, abs=REL * max(v_ref, volume) * s**3)


def scaled(node, s):
    return node.scale(s, s, s)


# ------------------------------------------------------------------ the ellipsoid alone


def test_the_oracle_matches_the_sphere():
    """The cap formula and the map's determinant, against a sphere (no map)."""
    MAPS["identity"] = []
    try:
        assert ellipsoid_volume("identity") == pytest.approx(4.0 / 3.0 * PI * R**3)
        assert ellipsoid_below("identity", (0.0, 0.0, 1.0), CENTER[2]) == pytest.approx(2.0 / 3.0 * PI * R**3)
        h = R - (Z0 - CENTER[2])
        cap = PI * h * h * (3 * R - h) / 3.0
        assert ellipsoid_below("identity", (0.0, 0.0, 1.0), Z0) == pytest.approx(4.0 / 3.0 * PI * R**3 - cap)
    finally:
        del MAPS["identity"]


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name", sorted(MAPS))
def test_an_ellipsoid_alone(name, s, tmp_path):
    node = scaled(ellipsoid(name), s)
    kinds = [f["surface"] for f in node.faces()]
    assert kinds.count("ellipsoid") == 4, kinds
    v = ellipsoid_volume(name)
    check(node, 1, v, s, v, tmp_path)


# ------------------------------------------------------------------ against a box, an extrusion


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("op", ["union", "difference", "intersection"])
@pytest.mark.parametrize("name", sorted(MAPS))
def test_an_ellipsoid_and_an_unscaled_box(name, op, s, tmp_path):
    v_e = ellipsoid_volume(name)
    v_in = ellipsoid_below(name, (0.0, 0.0, 1.0), Z0)
    node = combine(op, scaled(ellipsoid(name), s), scaled(box(), s))
    check(node, 1, expected(op, v_e, BOX_VOLUME, v_in), s, v_e, tmp_path)


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("op", ["union", "difference", "intersection"])
@pytest.mark.parametrize("name", sorted(MAPS))
def test_an_ellipsoid_and_an_unscaled_extrusion(name, op, s, tmp_path):
    v_e = ellipsoid_volume(name)
    v_in = ellipsoid_below(name, *PRISM_PLANE)
    node = combine(op, scaled(ellipsoid(name), s), scaled(prism(), s))
    check(node, 1, expected(op, v_e, PRISM_VOLUME, v_in), s, v_e, tmp_path)


def test_a_reflected_ellipsoid_is_a_mirror_image(tmp_path):
    """A mirror and a non-uniform scale together: the longitude reverses, the faces flip."""
    node = js.sphere(R).scale(-1.0, 1.3, 0.7)
    v = 1.3 * 0.7 * 4.0 / 3.0 * PI * R**3
    check(node, 1, v, 1.0, v, tmp_path)


# ------------------------------------------------------------------ a scaled tube, a puck

# the grid's rv-par (a tube) and rv-perp (a puck), as (r_in, r_out, z_lo, z_hi)
REVOLVES = {"tube": (0.25, 0.5, -0.5, 0.5), "puck": (0.0, 0.5, -0.25, 0.25)}
STRETCH = (1.0, 1.3, 0.7)
X0 = 0.13  # the box below cuts x <= X0


def revolved(kind):
    r0, r1, z0, z1 = REVOLVES[kind]
    p = js.Path2D().start_contour(r0, z0).line_to(r1, z0).line_to(r1, z1).line_to(r0, z1).close().finish()
    return js.revolve(p).scale(*STRETCH)


def ellipse_left_of(a, b, x0):
    """Area of the ellipse x^2/a^2 + y^2/b^2 <= 1 with x <= x0."""
    if a == 0.0:
        return 0.0
    u = max(-1.0, min(1.0, x0 / a))
    return a * b * (u * math.sqrt(1.0 - u * u) + math.asin(u) + PI / 2.0)


def revolved_left_of(kind, x0):
    r0, r1, z0, z1 = REVOLVES[kind]
    sx, sy, sz = STRETCH
    area = ellipse_left_of(sx * r1, sy * r1, x0) - ellipse_left_of(sx * r0, sy * r0, x0)
    return area * (z1 - z0) * sz


def x_box():
    return js.cuboid(X0 + 3.0, 6.0, 6.0).translate(-3.0, -3.0, -3.0)


@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("op", ["union", "difference", "intersection"])
@pytest.mark.parametrize("kind", sorted(REVOLVES))
def test_a_scaled_line_revolve_against_a_box(kind, op, s, tmp_path):
    v = revolved_left_of(kind, 10.0)
    v_in = revolved_left_of(kind, X0)
    node = combine(op, scaled(revolved(kind), s), scaled(x_box(), s))
    kinds = {f["surface"] for f in revolved(kind).faces()}
    assert "cylinder" not in kinds, kinds  # the walls are elliptic extrusions
    check(node, 1, expected(op, v, 36.0 * (X0 + 3.0), v_in), s, v, tmp_path)


def test_an_oblique_map_of_a_tube_stays_a_named_error():
    """A rotation that tilts the axis, then a non-uniform scale: the wall is oblique.

    A tube is built as the scaled cylinder is, an extrusion of an annulus, so it gives
    the extrusion's error, as a cylinder does under the same map."""
    with pytest.raises(ValueError, match="oblique"):
        js.revolve(
            js.Path2D().start_contour(0.25, -0.5).line_to(0.5, -0.5).line_to(0.5, 0.5).line_to(0.25, 0.5).close().finish()
        ).rotate_x(0.3).scale(1.0, 2.0, 1.0).mesh()
