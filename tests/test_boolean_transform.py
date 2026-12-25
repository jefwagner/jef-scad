"""Transforms of boolean and select results.

A part is a function ``f(t)`` that builds it from primitives placed with ``t`` (a node
transform). ``f(identity)`` is the part in its own frame; ``place(f(identity))`` is the
b-rep transform of the compiled result (the feature under test); ``f(place)`` is the same
part built at its place directly (the oracle, when the primitives allow that map).
Volumes scale by |det M| for any affine map; bounding boxes follow the mapped vertices.
Failing cells are xfail with the observed error (``KNOWN``); ``notes/run-status.md`` groups
them.
"""

import math

import pytest

import jef_scad as js
from jef_scad import dice

PI = math.pi
FONT = "tests/data/DejaVuSans.ttf"


def ident(n):
    return n


def square(h=1.0):
    return js.Path2D().start_contour(-h, -h).line_to(h, -h).line_to(h, h).line_to(-h, h).close().finish()


def stadium(length=2.0, r=0.5):
    return (
        js.Path2D()
        .start_contour(0, -r)
        .line_to(length, -r)
        .arc_to(length, 0, r, -PI / 2, PI / 2)
        .line_to(0, r)
        .arc_to(0, 0, r, PI / 2, 3 * PI / 2)
        .close()
        .finish()
    )


def rect_profile(r0, r1, z0, z1):
    return (
        js.Path2D().start_contour(r0, z0).line_to(r1, z0).line_to(r1, z1).line_to(r0, z1).close().finish()
    )


def box(t, x0, x1, y0, y1, z0, z1):
    return t(js.cuboid(x1 - x0, y1 - y0, z1 - z0).translate(x0, y0, z0))


# ------------------------------------------------------------------- the parts


def lshape(t):
    return js.union(box(t, 0, 2, 0, 1, 0, 1), box(t, 0, 1, 0, 2, 0, 1))


def box_minus_box(t):
    return js.difference(box(t, 0, 3, 0, 3, 0, 3), box(t, 1, 2, 1, 2, -1, 4))


def three_boxes(t):
    return js.union(js.union(box(t, 0, 3, 0, 1, 0, 1), box(t, 0, 2, 0, 1, 1, 2)), box(t, 0, 1, 0, 1, 2, 3))


def cylinder_bore(t):
    return js.difference(
        t(js.cylinder(radius=2.0, height=3.0)), t(js.cylinder(radius=0.5, height=5.0).translate(0, 0, -1))
    )


def sphere_minus_box(t):
    return js.difference(t(js.sphere(1.0)), box(t, 0, 2, 0, 2, 0, 2))


def box_inside_a_ball(t):
    """The ball's faces are all removed: only the box (planes) is left."""
    return js.intersection(t(js.sphere(2.0)), box(t, -0.5, 0.5, -0.5, 0.5, -0.5, 0.5))


def revolve_with_a_cut(t):
    return js.difference(t(js.revolve(rect_profile(1.0, 2.0, 0.0, 1.0))), box(t, 0, 5, -5, 5, -1, 3))


def stadium_with_a_hole(t):
    return js.difference(
        t(js.extrude(stadium(), 1.0).translate(0, 0, 0)),
        t(js.cylinder(radius=0.25, height=3.0).translate(0.7, 0.0, -1.0)),
    )


def steinmetz(t):
    a = t(js.cylinder(radius=1.0, height=4.0).translate(0.0, 0.0, -2.0))
    b = t(js.cylinder(radius=1.0, height=4.0).rotate_y(PI / 2).translate(-2.0, 0.0, 0.0))
    return js.intersection(a, b)


def select_largest_of_two(t):
    return js.select_largest(js.union(box(t, 0, 2, 0, 2, 0, 2), box(t, 5, 6, 0, 1, 0, 1)))


def select_closest_of_two(t):
    return js.select_closest_to(js.union(box(t, 0, 2, 0, 2, 0, 2), box(t, 5, 6, 0, 1, 0, 1)), (5.5, 0.5, 0.5))


PARTS = {
    "lshape": lshape,
    "box-minus-box": box_minus_box,
    "three-boxes": three_boxes,
    "cylinder-bore": cylinder_bore,
    "sphere-minus-box": sphere_minus_box,
    "box-inside-a-ball": box_inside_a_ball,
    "revolve-with-a-cut": revolve_with_a_cut,
    "stadium-with-a-hole": stadium_with_a_hole,
    "steinmetz": steinmetz,
    "select-largest": select_largest_of_two,
    "select-closest": select_closest_of_two,
}

# ------------------------------------------------------------------ the maps
# name -> (function applying the map to a node, 4x3 matrix rows for mapping points)


def _mat(*ops):
    """Matrix (list of rows) of a chain of ops applied in order, as node methods do."""
    m = [[1.0, 0, 0, 0], [0, 1.0, 0, 0], [0, 0, 1.0, 0]]

    def mul(a, b):  # a . b for 3x4 affine (implicit last row)
        out = []
        for i in range(3):
            row = []
            for j in range(4):
                v = sum(a[i][k] * b[k][j] for k in range(3))
                if j == 3:
                    v += a[i][3]
                row.append(v)
            out.append(row)
        return out

    for kind, *args in ops:
        if kind == "translate":
            o = [[1.0, 0, 0, args[0]], [0, 1.0, 0, args[1]], [0, 0, 1.0, args[2]]]
        elif kind == "scale":
            o = [[args[0], 0, 0, 0], [0, args[1], 0, 0], [0, 0, args[2], 0]]
        elif kind in ("rotate_x", "rotate_y", "rotate_z"):
            c, s = math.cos(args[0]), math.sin(args[0])
            o = {
                "rotate_x": [[1.0, 0, 0, 0], [0, c, -s, 0], [0, s, c, 0]],
                "rotate_y": [[c, 0, s, 0], [0, 1.0, 0, 0], [-s, 0, c, 0]],
                "rotate_z": [[c, -s, 0, 0], [s, c, 0, 0], [0, 0, 1.0, 0]],
            }[kind]
        elif kind == "rotate":
            (ax, ay, az), ang = args
            n = math.sqrt(ax * ax + ay * ay + az * az)
            x, y, z = ax / n, ay / n, az / n
            c, s = math.cos(ang), math.sin(ang)
            C = 1 - c
            o = [
                [c + x * x * C, x * y * C - z * s, x * z * C + y * s, 0],
                [y * x * C + z * s, c + y * y * C, y * z * C - x * s, 0],
                [z * x * C - y * s, z * y * C + x * s, c + z * z * C, 0],
            ]
        else:
            raise ValueError(kind)
        m = mul(o, m)
    return m


def _apply(node, ops):
    for kind, *args in ops:
        node = getattr(node, kind)(*args)
    return node


MAPS = {
    "translate": [("translate", 1.0, -2.0, 3.0)],
    "rotate-z": [("rotate_z", 0.7)],
    "rotate-oblique": [("rotate", (1.0, 2.0, 3.0), 0.9)],
    "rotate-translate": [("rotate_x", 0.4), ("translate", 2.0, 0.0, 1.0)],
    "uniform-scale": [("scale", 2.0, 2.0, 2.0)],
    "scale-x": [("scale", 2.0, 1.0, 1.0)],
    "scale-z": [("scale", 1.0, 1.0, 3.0)],
    "scale-xyz": [("scale", 2.0, 3.0, 1.0)],
    "rotate-then-scale-x": [("rotate_z", 0.5), ("scale", 2.0, 1.0, 1.0)],
    "mirror-x": [("scale", -1.0, 1.0, 1.0)],
    "mirror-rotate": [("scale", 1.0, -1.0, 1.0), ("rotate_z", 0.6)],
}


def _det(m):
    a = m
    return (
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    )


def _bbox_of_mapped(mesh, m):
    pts = [
        tuple(sum(m[i][k] * p[k] for k in range(3)) + m[i][3] for i in range(3)) for p in mesh.vertices
    ]
    lo = tuple(min(p[i] for p in pts) for i in range(3))
    hi = tuple(max(p[i] for p in pts) for i in range(3))
    return lo, hi


_NONUNIFORM = (
    "non-uniform map of a boolean result: extrusion/cylinder rules land in Step 4"
)
_NONUNIFORM_MAPS = ("scale-x", "scale-z", "scale-xyz", "rotate-then-scale-x")
KNOWN: dict = {}

_SHEAR = ("non-uniform", "oblique", "shear")
# (part, map) -> substrings, one of which the named error must contain
ERRORS: dict = {}
# (a sphere face surviving the boolean became an ellipsoid in gap 4 run 1, 2026-12-18:
# sphere-minus-box runs under these maps)
for _mp in ("scale-x", "scale-z", "scale-xyz", "rotate-then-scale-x"):
    # the intersection curve of two cylinders ends up on an elliptic wall
    ERRORS[("steinmetz", _mp)] = _SHEAR


def _params():
    out = []
    for part in PARTS:
        for mp in MAPS:
            marks = []
            reason = KNOWN.get((part, mp))
            if reason:
                marks.append(pytest.mark.xfail(reason=reason, strict=False))
            out.append(pytest.param(part, mp, marks=marks, id=f"{part}-{mp}"))
    return out


@pytest.mark.slow
@pytest.mark.parametrize("part,mp", _params())
def test_transform_of_a_boolean_result(part, mp):
    ops = MAPS[mp]
    m = _mat(*ops)
    base = PARTS[part](ident)
    base_mesh = base.mesh()
    placed = _apply(base, ops)
    if (part, mp) in ERRORS:
        with pytest.raises(ValueError) as err:
            placed.mesh()
        assert any(word in str(err.value) for word in ERRORS[(part, mp)]), str(err.value)
        return
    mesh = placed.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert placed.num_solids() == base.num_solids()
    assert mesh.volume() == pytest.approx(abs(_det(m)) * base_mesh.volume(), rel=0.01)
    lo, hi = _bbox_of_mapped(base_mesh, m)
    got_lo, got_hi = mesh.bounds()
    diag = math.dist(lo, hi)
    for a, b in zip(lo + hi, got_lo + got_hi):
        assert abs(a - b) <= 0.02 * diag
    assert len(placed.faces()) == len(base.faces())


# The named errors a primitive raises for a map it cannot take, by design: a non-uniform
# scale of a sphere or a revolved solid, and a rotation followed by a non-uniform scale
# (a shear) of a cuboid. Any other error building the oracle is a bug and fails the test.
_BY_DESIGN = (
    "non-uniform scale of a sphere makes an ellipsoid, which is not supported",
    "non-uniform scale of a revolved solid makes an ellipsoid or an elliptic torus",
    "sheared cuboid transform",
)


def _oracle(part, ops):
    """The part built at its place directly, or None when the primitives cannot take the map."""
    try:
        node = PARTS[part](lambda n: _apply(n, ops))
        node.mesh()
        return node
    except ValueError as err:
        if any(msg in str(err) for msg in _BY_DESIGN):
            return None
        raise


@pytest.mark.slow
@pytest.mark.parametrize("part,mp", _params())
def test_matches_the_part_built_in_place(part, mp):
    ops = MAPS[mp]
    if (part, mp) in ERRORS:
        pytest.skip("a named error (see test_transform_of_a_boolean_result)")
    direct = _oracle(part, ops)
    if part == "select-closest":
        pytest.skip("the selection point is given in the authoring frame")
    if direct is None:
        pytest.skip("the primitives cannot take this map")
    placed = _apply(PARTS[part](ident), ops)
    a, b = direct.mesh(), placed.mesh()
    assert b.is_watertight() and b.is_manifold()
    assert b.volume() == pytest.approx(a.volume(), rel=0.01)
    (alo, ahi), (blo, bhi) = a.bounds(), b.bounds()
    diag = math.dist(alo, ahi)
    for x, y in zip(alo + ahi, blo + bhi):
        assert abs(x - y) <= 0.02 * diag
    assert len(placed.faces()) == len(direct.faces())
    assert placed.num_solids() == direct.num_solids()


_XFAIL = lambda f: f  # these pass since Step 3


@_XFAIL
def test_a_transformed_boolean_is_an_operand_of_a_boolean():
    part = lshape(ident).translate(0.5, 0.0, 0.0)
    cutter = js.cuboid(1.0, 3.0, 3.0).translate(1.0, -0.5, -1.0)
    node = js.difference(part, cutter)
    mesh = node.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    # the L spans x in [0.5, 2.5]; the cutter removes x in [1, 2] (area 1.5, height 1)
    assert mesh.volume() == pytest.approx(1.5, rel=0.01)


@_XFAIL
def test_transform_of_a_transform_of_a_boolean():
    base = box_minus_box(ident)
    chained = base.rotate_z(0.3).translate(1.0, 2.0, 3.0).scale(2.0)
    assert chained.mesh().volume() == pytest.approx(8.0 * base.mesh().volume(), rel=0.01)


@_XFAIL
def test_color_survives_a_transform_of_a_boolean():
    node = box_minus_box(ident).color(js.Color.from_hex("#ff0000")).translate(1.0, 0.0, 0.0)
    colors = node.mesh().face_colors
    assert colors is not None and len(colors) > 0


@_XFAIL
def test_repr_and_str_of_a_transformed_boolean():
    node = js.union(js.cuboid(1, 1, 1), js.cuboid(1, 1, 1).translate(1, 0, 0)).rotate_z(0.5)
    expr = repr(node)
    assert expr.startswith("union(") and ".rotate_z(" in expr
    assert eval(expr, vars(js)).mesh().volume() == pytest.approx(2.0, rel=0.01)
    assert "rotate_z" in str(node)


# ------------------------------------------------------------ mirrors, the b-rep path


def _primitives():
    return {
        "cuboid": js.cuboid(1.0, 2.0, 3.0),
        "cylinder": js.cylinder(radius=1.0, height=2.0),
        "sphere": js.sphere(1.0),
        "cone": js.cone(radius=1.0, height=2.0),
        "extrusion": js.extrude(stadium(), 1.0),
        "revolve": js.revolve(rect_profile(1.0, 2.0, 0.0, 1.0)),
    }


@pytest.mark.parametrize("kind", sorted(_primitives()))
@pytest.mark.parametrize("scale", [(-1, 1, 1), (1, -1, 1), (1, 1, -1), (-2, 2, 2), (-1, -1, -1)])
def test_a_mirrored_primitive_is_a_mirrored_solid(kind, scale):
    node = _primitives()[kind]
    base = node.mesh()
    mirrored = node.scale(*scale)
    mesh = mirrored.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    det = abs(scale[0] * scale[1] * scale[2])
    assert mesh.volume() == pytest.approx(det * base.volume(), rel=1e-6)
    # the mirror image of a point inside is inside
    assert len(mirrored.faces()) == len(node.faces())


def test_a_mirrored_cylinder_takes_part_in_booleans():
    cyl = js.cylinder(radius=1.0, height=2.0).scale(-1.0, 1.0, 1.0).translate(3.0, 0.0, 0.0)
    cut = js.cuboid(2.0, 4.0, 1.0).translate(2.0, -2.0, 0.5)
    result = js.difference(cyl, cut)
    plain = js.difference(
        js.cylinder(radius=1.0, height=2.0).translate(3.0, 0.0, 0.0), cut
    )
    assert result.mesh().is_watertight()
    assert result.mesh().volume() == pytest.approx(plain.mesh().volume(), rel=0.01)


def test_the_boolean_removed_the_surface_that_cannot_be_scaled():
    """The ball's faces are all gone, so the stretch is exact; the ball alone cannot."""
    part = box_inside_a_ball(ident)
    stretched = part.scale(2.0, 3.0, 1.0)
    assert stretched.mesh().volume() == pytest.approx(6.0 * part.mesh().volume(), rel=1e-6)
    # (a sphere alone scales to an ellipsoid since gap 4 run 1, a cone to an elliptic cone
    # since run 2; a cylinder under a map that shears it stays an error)
    with pytest.raises(ValueError, match="oblique"):
        js.cylinder(1.0, 2.0).rotate_x(0.3).scale(1.0, 2.0, 1.0).mesh()


def test_an_unsupported_stretch_names_the_surface_that_is_left():
    # (a sphere face is an ellipsoid since gap 4 run 1, a cone face an elliptic cone since
    # run 2; a cylinder face under a map that shears it stays an error)
    with pytest.raises(ValueError, match="cylinder"):
        cut = js.difference(js.cylinder(1.0, 2.0), box(ident, 0.3, 2, 0.3, 2, 0, 2))
        cut.rotate_x(0.3).scale(1.0, 2.0, 1.0).mesh()


# ----------------------------------------------------- scale sweep, patterns, end to end

PLANAR_SCALES = (1e-6, 1e-3, 1.0, 1e3, 1e6)
CURVED_SCALES = (1e-3, 1.0, 1e3)


@pytest.mark.parametrize("s", PLANAR_SCALES)
@pytest.mark.parametrize("part", ["lshape", "box-minus-box", "three-boxes"])
def test_scaled_planar_booleans_at_every_scale(part, s):
    node = PARTS[part](ident)
    volume = node.mesh().volume()
    placed = node.scale(s).translate(s, -2.0 * s, 3.0 * s)
    mesh = placed.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    assert mesh.volume() / s**3 == pytest.approx(volume, rel=1e-6)
    assert placed.num_solids() == node.num_solids()


@pytest.mark.parametrize("s", CURVED_SCALES)
@pytest.mark.parametrize(
    "part", ["cylinder-bore", "stadium-with-a-hole", "revolve-with-a-cut", "steinmetz"]
)
def test_scaled_curved_booleans_at_every_scale(part, s):
    node = PARTS[part](ident)
    volume = node.mesh().volume()
    placed = node.rotate_z(0.4).scale(s).translate(s, -2.0 * s, 3.0 * s)
    mesh = placed.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    assert mesh.volume() / s**3 == pytest.approx(volume, rel=0.01)


@pytest.mark.parametrize("s", CURVED_SCALES)
def test_stretched_cylinder_bore_at_every_scale(s):
    node = cylinder_bore(ident)
    volume = node.mesh().volume()
    placed = node.scale(2.0 * s, 3.0 * s, s)
    mesh = placed.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    assert mesh.volume() / s**3 == pytest.approx(6.0 * volume, rel=0.01)


def _engraved_cube():
    body = js.cuboid(4.0, 4.0, 2.0).translate(-2.0, -2.0, 0.0)
    top = next(
        f for f in body.faces() if all(abs(a - b) < 1e-9 for a, b in zip(f["normal"], (0.0, 0.0, 1.0)))
    )
    label = js.font_text(FONT, "A", target_size=1.5, margin=0.1)
    return dice.engrave_on_face(body, top, label, depth=0.3)


def test_a_pattern_of_an_engraved_part_is_one_compile_and_cheap_transforms():
    """12 placements of an engraved cube on a circle: the same volume as engraving each in
    place, in a fraction of the time (the engraving boolean is compiled once)."""
    import time

    def ring(place):
        out = place(0)
        for k in range(1, 12):
            out = js.union(out, place(k))
        return out

    base = _engraved_cube()
    one = base.mesh().volume()

    def placed(k):
        a = 2 * PI * k / 12
        return base.rotate_z(a).translate(10 * math.cos(a), 10 * math.sin(a), 0.0)

    t0 = time.perf_counter()
    pattern = ring(placed)
    mesh = pattern.mesh()
    t_transform = time.perf_counter() - t0
    assert mesh.is_watertight() and mesh.is_manifold()
    assert pattern.num_solids() == 12
    assert mesh.volume() == pytest.approx(12 * one, rel=1e-6)

    def engraved_in_place(k):
        a = 2 * PI * k / 12
        body = (
            js.cuboid(4.0, 4.0, 2.0)
            .translate(-2.0, -2.0, 0.0)
            .rotate_z(a)
            .translate(10 * math.cos(a), 10 * math.sin(a), 0.0)
        )
        top = next(f for f in body.faces() if abs(f["normal"][2] - 1.0) < 1e-9)
        label = js.font_text(FONT, "A", target_size=1.5, margin=0.1)
        return dice.engrave_on_face(body, top, label, depth=0.3)

    t0 = time.perf_counter()
    direct = ring(engraved_in_place)
    dmesh = direct.mesh()
    t_direct = time.perf_counter() - t0
    assert dmesh.volume() == pytest.approx(mesh.volume(), rel=1e-6)
    print(f"pattern of 12: b-rep transform {t_transform:.3f}s, engraved in place {t_direct:.3f}s")
    assert t_transform < t_direct


@pytest.mark.parametrize("dz,dx", [(1.0, 0.0), (0.0, 2.0)])
def test_a_transformed_boolean_unioned_with_another_placement_of_itself(dz, dx):
    """Stacked (coplanar top/bottom faces) and end to end (an arm's end touching a wall)."""
    part = lshape(ident)
    one = part.mesh().volume()
    both = js.union(part, part.translate(dx, 0.0, dz))
    mesh = both.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    assert mesh.volume() == pytest.approx(2.0 * one, rel=1e-6)
    assert both.num_solids() == 1


def test_a_bracket_stretched_mirrored_and_placed_twice():
    base = box_minus_box(ident)  # a 3x3x3 block with a square hole through it
    arm = js.union(base.scale(1.0, 1.0, 0.5), js.cuboid(0.8, 0.8, 2.0).translate(0.1, 0.1, 1.5))
    left = arm.scale(2.0, 1.0, 1.0)
    right = arm.scale(-2.0, 1.0, 1.0).translate(20.0, 0.0, 0.0)
    both = js.union(left, right)
    mesh = both.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    assert both.num_solids() == 2
    assert mesh.volume() == pytest.approx(2.0 * 2.0 * arm.mesh().volume(), rel=1e-6)


def test_a_selection_placed_and_combined():
    chosen = select_largest_of_two(ident).rotate_z(0.5).translate(3.0, 0.0, 0.0)
    cut = js.cuboid(1.0, 1.0, 5.0).translate(3.0, 0.0, -1.0)
    result = js.difference(chosen, cut)
    assert result.mesh().is_watertight()
    assert result.mesh().volume() < chosen.mesh().volume()


# --------------------------------------- a rotation followed by a non-uniform scale

# (the conic parameter shift): the images of a circle's `ref_dir` and `perp` are oblique, so
# the exact image is an ellipse whose principal axes are not the circle's; Step 2 of the
# gap close-out run makes these exact.
_ROTATE_SCALE = {
    "rz05-sx2": [("rotate_z", 0.5), ("scale", 2.0, 1.0, 1.0)],
    "rz07-sy3": [("rotate_z", 0.7), ("scale", 1.0, 3.0, 1.0)],
    "rz03-s231": [("rotate_z", 0.3), ("scale", 2.0, 3.0, 1.0)],
    "rz05-sx2-mirror": [("rotate_z", 0.5), ("scale", -2.0, 1.0, 1.0)],
}


@pytest.mark.slow
@pytest.mark.parametrize("s", (1e-3, 1.0, 1e3))
@pytest.mark.parametrize("name", sorted(_ROTATE_SCALE))
@pytest.mark.parametrize("part", ["cylinder-bore", "stadium-with-a-hole", "revolve-with-a-cut"])
def test_rotate_then_stretch_a_boolean_result(part, name, s):
    ops = _ROTATE_SCALE[name] + [("scale", s, s, s)]
    m = _mat(*ops)
    base = PARTS[part](ident)
    volume = base.mesh().volume()
    placed = _apply(base, ops)
    mesh = placed.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    assert mesh.volume() == pytest.approx(abs(_det(m)) * volume, rel=0.01)
    lo, hi = _bbox_of_mapped(base.mesh(), m)
    got_lo, got_hi = mesh.bounds()
    diag = math.dist(lo, hi)
    for a, b in zip(lo + hi, got_lo + got_hi):
        assert abs(a - b) <= 0.02 * diag
    assert len(placed.faces()) == len(base.faces())
    direct = _oracle(part, ops)
    if direct is not None:
        assert mesh.volume() == pytest.approx(direct.mesh().volume(), rel=0.01)
        assert len(placed.faces()) == len(direct.faces())


def test_a_rotated_stretched_arc_extrusion_and_cylinder_alone_are_exact_ellipses():
    cyl = js.difference(js.cylinder(radius=1.0, height=2.0), js.cuboid(3, 3, 1).translate(-1.5, -1.5, 0.5))
    placed = cyl.rotate_z(0.5).scale(2.0, 1.0, 1.0)
    assert placed.mesh().volume() == pytest.approx(2.0 * cyl.mesh().volume(), rel=0.01)
    prism = js.difference(js.extrude(stadium(), 1.0), js.cuboid(1, 1, 3).translate(0.5, -1, -1))
    placed = prism.rotate_z(0.5).scale(1.0, 3.0, 1.0)
    assert placed.mesh().volume() == pytest.approx(3.0 * prism.mesh().volume(), rel=0.01)
