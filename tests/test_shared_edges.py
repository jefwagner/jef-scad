"""Operands that share an edge, a rim, a seam or a point of contact (goal of 2026-12-24).

Every result must be a valid solid of the closed form's volume when OCP reads its STEP file
back, and its mesh watertight, manifold and outward.
"""

import math

import pytest

import jef_scad as js

pytest.importorskip("OCP")

import shared_edge_sweep as sweep  # noqa: E402
from ocp_support import is_valid, read_step  # noqa: E402

PI = math.pi
BALL = 4 * PI / 3

TURNS = {
    "as-is": lambda n: n,
    "about-z": lambda n: n.rotate_z(0.7),
    "quarter-about-z": lambda n: n.rotate_z(PI / 2),
    "about-x": lambda n: n.rotate_x(0.7),
    "quarter-about-x": lambda n: n.rotate_x(PI / 2),
}
ABOUT_Z = {k: TURNS[k] for k in ("as-is", "about-z", "quarter-about-z")}


def check(node, volume, tmp_path, solids=1):
    assert node.num_solids() == solids
    path = tmp_path / "part.step"
    node.export_step(str(path))
    shape, read_solids, read_volume = read_step(path)
    assert is_valid(shape)
    assert read_solids == solids
    assert read_volume == pytest.approx(volume, rel=1e-5)
    mesh = node.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    assert mesh.signed_volume() == pytest.approx(volume, rel=0.05)


def check_operations(a, b, volume_a, volume_b, tmp_path):
    """All four operations: valid files whose volumes add up, closed meshes. Returns the
    common volume."""
    volume = {}
    for name, node in {
        "union": js.union(a, b),
        "common": js.intersection(a, b),
        "a-b": js.difference(a, b),
        "b-a": js.difference(b, a),
    }.items():
        if node.num_solids() == 0:
            volume[name] = 0
            continue
        path = tmp_path / f"{name}.step"
        node.export_step(str(path))
        shape, _, volume[name] = read_step(path)
        assert is_valid(shape)
        mesh = node.mesh()
        assert mesh.is_watertight() and mesh.is_manifold() and mesh.signed_volume() > 0
    common = volume["common"]
    assert volume["union"] == pytest.approx(volume_a + volume_b - common, rel=1e-5, abs=1e-9)
    assert volume["a-b"] == pytest.approx(volume_a - common, rel=1e-5, abs=1e-9)
    assert volume["b-a"] == pytest.approx(volume_b - common, rel=1e-5, abs=1e-9)
    return common


def placed(node, scale):
    """Scaled, turned about a skew axis and moved."""
    return node.scale(scale).rotate((1, 2, 3), 0.8).translate(2 * scale, -scale, 3 * scale)


# ------------------------------------------------------------------- round-ended rods


@pytest.mark.slow
@pytest.mark.parametrize("turn", TURNS)
@pytest.mark.parametrize("z", [0, 3], ids=["base", "top"])
def test_a_rod_with_one_dome(z, turn, tmp_path):
    rod, ball = js.cylinder(1, 3), TURNS[turn](js.sphere(1)).translate(0, 0, z)
    half = BALL / 2
    check(js.union(rod, ball), 3 * PI + half, tmp_path)
    check(js.union(ball, rod), 3 * PI + half, tmp_path)
    check(js.intersection(rod, ball), half, tmp_path)
    check(js.difference(rod, ball), 3 * PI - half, tmp_path)
    check(js.difference(ball, rod), half, tmp_path)


@pytest.mark.parametrize("turn", TURNS)
def test_a_rod_with_two_domes(turn, tmp_path):
    rod = js.cylinder(0.5, 3)
    low, high = (TURNS[turn](js.sphere(0.5)).translate(0, 0, z) for z in (0, 3))
    volume = 0.75 * PI + BALL / 8
    check(js.union(js.union(rod, low), high), volume, tmp_path)
    check(js.union(high, js.union(low, rod)), volume, tmp_path)


@pytest.mark.parametrize("scale", [1e-3, 1, 1e3])
def test_a_rod_with_domes_scaled_and_placed(scale, tmp_path):
    rod, ball = js.cylinder(1, 3), js.sphere(1)
    top = ball.translate(0, 0, 3)
    one, two = 3 * PI + BALL / 2, 3 * PI + BALL
    check(js.union(rod.scale(scale), ball.scale(scale)), one * scale**3, tmp_path)
    check(js.union(placed(rod, scale), placed(ball, scale)), one * scale**3, tmp_path)
    check(placed(js.union(js.union(rod, ball), top), scale), two * scale**3, tmp_path)
    check(js.union(js.union(placed(rod, scale), placed(ball, scale)), placed(top, scale)), two * scale**3, tmp_path)


# -------------------------------------------------- cavities that touch the outside, in STEP


def box(x=2, y=2, z=2):
    return js.cuboid(x, y, z)


TOUCHING = {
    "ball-in-box": (lambda: js.difference(box(), js.sphere(1).translate(1, 1, 1)), 8 - BALL),
    "tilted-ball-in-box": (
        lambda: js.difference(box(), js.sphere(1).rotate_x(0.7).rotate_z(0.5).translate(1, 1, 1)),
        8 - BALL,
    ),
    "cone-in-box": (lambda: js.difference(box(), js.cone(1, 1).translate(1, 1, 1)), 8 - PI / 3),
    "cone-in-ball": (lambda: js.difference(js.sphere(1), js.cone(1, 1)), PI),
    "turned-cone-in-ball": (lambda: js.difference(js.sphere(1), js.cone(1, 1).rotate_z(0.7)), PI),
    "one-point-at-a-pole": (
        lambda: js.difference(box(4, 4, 2), js.sphere(0.5).translate(2, 2, 1.5)),
        32 - BALL / 8,
    ),
    "one-point-off-the-poles": (
        lambda: js.difference(box(4, 4, 2), js.sphere(0.5).rotate_x(0.7).translate(2, 2, 1.5)),
        32 - BALL / 8,
    ),
    "one-point-on-a-ball": (lambda: js.difference(js.sphere(2), js.sphere(1).translate(1, 0, 0)), 7 * BALL),
    "circle-on-a-wall": (
        lambda: js.difference(js.cylinder(2, 6), js.sphere(2).translate(0, 0, 3)),
        24 * PI - 8 * BALL,
    ),
    "tilted-circle-on-a-wall": (
        lambda: js.difference(js.cylinder(2, 6), js.sphere(2).rotate_x(0.7).translate(0, 0, 3)),
        24 * PI - 8 * BALL,
    ),
    "line-on-a-wall": (
        lambda: js.difference(js.cylinder(2, 3), js.cylinder(1, 1).translate(1, 0, 1)),
        11 * PI,
    ),
    "box-corners-on-a-ball": (
        lambda: js.difference(js.sphere(3**0.5), box().translate(-1, -1, -1)),
        BALL * 3**1.5 - 8,
    ),
}


def pieces(name):
    """Contact along a whole circle leaves two pieces that meet in it."""
    return 2 if "cone-in-ball" in name or "circle-on-a-wall" in name else 1


@pytest.mark.parametrize("name", TOUCHING)
def test_a_cavity_that_touches_the_outside(name, tmp_path):
    make, volume = TOUCHING[name]
    check(make(), volume, tmp_path, pieces(name))


@pytest.mark.parametrize("scale", [1e-3, 1e3])
@pytest.mark.parametrize("name", ["ball-in-box", "cone-in-box", "cone-in-ball", "one-point-off-the-poles", "circle-on-a-wall"])
def test_a_touching_cavity_scaled_and_placed(name, scale, tmp_path):
    make, volume = TOUCHING[name]
    check(placed(make(), scale), volume * scale**3, tmp_path, pieces(name))


def test_a_cavity_near_the_wall_is_one_solid_with_a_void(tmp_path):
    r = 0.99
    check(js.difference(box(), js.sphere(r).translate(1, 1, 1)), 8 - BALL * r**3, tmp_path)
    assert "BREP_WITH_VOIDS" in (tmp_path / "part.step").read_text()


def test_a_cavity_in_the_planes_of_far_faces(tmp_path):
    """Every side of the cavity is in the plane of a notch's side, but it touches nothing."""
    part = box(10, 10, 10)
    for tool in (box(4, 4, 1), box(4, 4, 1).translate(6, 6, 0), box().translate(4, 4, 4)):
        part = js.difference(part, tool)
    check(part, 1000 - 32 - 8, tmp_path)


def test_a_failed_export_leaves_the_file_alone(tmp_path):
    nothing = js.difference(box(), box(4, 4, 4).translate(-1, -1, -1))
    old, new = tmp_path / "old.step", tmp_path / "new.step"
    old.write_text("mine")
    for path in (old, new):
        with pytest.raises(Exception):
            nothing.export_step(str(path))
    assert old.read_text() == "mine" and not new.exists()


def test_two_cavities_that_touch_each_other(tmp_path):
    part = js.difference(box(4, 2, 2), js.sphere(1).translate(1, 1, 1))
    check(js.difference(part, js.sphere(1).translate(3, 1, 1)), 16 - 2 * BALL, tmp_path)


def test_a_cavity_of_a_tilted_box_in_a_tilted_ball_is_kept(tmp_path):
    """It was dropped without an error: the solid came back uncut (bounding boxes)."""
    r, x, y, z = 1.6884251614869716, 2.37, 1.29, 1.39
    axis, angle = (0.9417154046806644, -1.3965781047011498, -0.6797144480784211), 1.5535
    tool = js.cuboid(x, y, z).translate(-x / 2, -y / 2, -z / 2)
    for k in range(6):
        ball, cut = (n.rotate(axis, angle + k) for n in (js.sphere(r), tool))
        check(js.difference(ball, cut), BALL * r**3 - x * y * z, tmp_path)


# ------------------------------------------------------- a flat base in the equator's plane


@pytest.mark.slow
@pytest.mark.parametrize("turn", TURNS)
@pytest.mark.parametrize("make, own", [(js.cylinder, PI), (js.cone, PI / 3)], ids=["cylinder", "cone"])
def test_a_round_base_in_the_equator_plane(make, own, turn, tmp_path):
    a, b = make(1, 1).translate(1, 0, 0), TURNS[turn](js.sphere(1))
    assert 0 < check_operations(a, b, own, BALL, tmp_path) < own


# ------------------------------------------- one base circle, stacked walls, equal walls


@pytest.mark.parametrize("turn", ABOUT_Z)
def test_two_round_solids_on_one_base_circle(turn, tmp_path):
    tall, short = js.cylinder(1, 2), ABOUT_Z[turn](js.cylinder(1, 1))
    cone = ABOUT_Z[turn](js.cone(1, 1))
    for union in (js.union(tall, short), js.union(short, tall), js.union(tall, cone), js.union(cone, tall)):
        check(union, 2 * PI, tmp_path)
    check(js.intersection(tall, short), PI, tmp_path)
    check(js.difference(tall, short), PI, tmp_path)
    check(js.difference(tall, cone), 2 * PI - PI / 3, tmp_path)
    check(js.difference(js.cone(1, 2), cone), PI / 3, tmp_path)


@pytest.mark.parametrize("turn", ABOUT_Z)
def test_stacked_and_equal_walls(turn, tmp_path):
    tall, short = js.cylinder(1, 2), ABOUT_Z[turn](js.cylinder(1, 1))
    top, middle = short.translate(0, 0, 2), short.translate(0, 0, 0.5)
    check(js.union(tall, top), 3 * PI, tmp_path)
    check(js.union(top, tall), 3 * PI, tmp_path)
    check(js.union(tall, middle), 2 * PI, tmp_path)
    check(js.intersection(tall, middle), PI, tmp_path)
    check(js.difference(tall, middle), PI, tmp_path, solids=2)


# --------------------------------------------------- a box edge along a wall, a cone's tip


@pytest.mark.parametrize("turn", ABOUT_Z)
def test_a_box_edge_along_a_wall_with_flush_ends(turn, tmp_path):
    cube, rod = js.cuboid(1, 1, 1), ABOUT_Z[turn](js.cylinder(1, 1))
    check(js.union(cube, rod), 1 + 3 * PI / 4, tmp_path)
    check(js.intersection(cube, rod), PI / 4, tmp_path)
    check(js.difference(cube, rod), 1 - PI / 4, tmp_path)
    check(js.difference(rod, cube), 3 * PI / 4, tmp_path)


@pytest.mark.parametrize("turn", ABOUT_Z)
def test_a_box_corner_on_a_cones_tip(turn, tmp_path):
    cube, cone = js.cuboid(1, 1, 1), ABOUT_Z[turn](js.cone(1, 1))
    check(js.union(cube, cone), 1 + PI / 4, tmp_path)
    check(js.intersection(cube, cone), PI / 12, tmp_path)
    check(js.difference(cube, cone), 1 - PI / 12, tmp_path)
    check(js.difference(cone, cube), PI / 4, tmp_path)


@pytest.mark.parametrize(
    "node, volume",
    [
        (lambda: js.sphere(1).translate(0, 0, 1), BALL),
        (lambda: js.sphere(1).translate(0, 0, -1), BALL),
        (lambda: js.cone(1, 1).translate(0, 0, -1), PI / 3),
    ],
    ids=["ball-standing-on-it", "ball-hanging-from-it", "cone-tip"],
)
def test_a_pole_or_a_tip_at_the_origin(node, volume, tmp_path):
    check(node(), volume, tmp_path)


# ------------------------------------------------------- round solids at round positions


@pytest.mark.parametrize("make, own", [(js.cylinder, PI), (js.cone, PI / 3)], ids=["cylinder", "cone"])
def test_a_ball_at_one_one_one(make, own, tmp_path):
    """The ball touches the cylinder's wall to a high order: rounding made crossings there."""
    common = check_operations(make(1, 1), js.sphere(1).translate(1, 1, 1), own, BALL, tmp_path)
    assert (common > 0) == (make is js.cylinder)  # it is clear of the cone


def test_a_cylinder_that_just_fits_in_a_box(tmp_path):
    common = check_operations(box(), js.cylinder(1, 2).translate(1, 1, 0), 8, 2 * PI, tmp_path)
    assert common == pytest.approx(2 * PI, rel=1e-6)


def test_a_cones_tip_on_a_cylinders_rim(tmp_path):
    """It took half a minute: the curve was traced round the tip to the step limit."""
    common = check_operations(js.cylinder(1, 1), js.cone(1, 1).translate(1, 0, 0), PI, PI / 3, tmp_path)
    assert 0 < common < PI / 3


# ------------------------------------------------------------------------- random models


@pytest.mark.slow
@pytest.mark.parametrize("family", sweep.FAMILIES)
def test_random_models_that_share_an_edge(family):
    """The first of the sweep's 200 seeds (`notes/shared-edges-sweeps.md`)."""
    bad = [
        f"{seed} {op}: {rec['why']}"
        for seed in range(20)
        for op, rec in sweep.judge(family, seed).items()
        if not rec["pass"]
    ]
    assert not bad, "\n".join(bad)


@pytest.mark.slow
@pytest.mark.parametrize(
    "family, seed",
    [
        ("same-wall", 1022),  # a ray past a rim hit the cap and no wall
        ("inscribed", 1010),  # a section between surfaces that only touch
        ("inscribed", 1019),  # a point of the ball a rounding past its pole
        ("box-edge", 77),  # a line that touches a rim got a false piece
        ("rod", 2007),  # the middle of a great circle's arc is a sample of it
        ("corner-on-wall", 34),  # one curve traced twice
        ("corner-on-wall", 166),  # a cut's end moved to the wrong vertex
        ("corner-on-wall", 1014),  # a piece shorter than a sampling step
        ("corner-on-wall", 1017),  # an ellipse with its axis the wrong way
    ],
)
def test_a_random_model_that_found_a_cause(family, seed):
    bad = {op: rec["why"] for op, rec in sweep.judge(family, seed).items() if not rec["pass"]}
    assert not bad
