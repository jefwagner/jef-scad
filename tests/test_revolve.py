"""``js.revolve(path, angle_rad)``: line and arc profiles about the z axis.

The profile is drawn in (x, y) = (r, z) with r >= 0.  A revolved segment becomes an
existing analytic surface (cylinder, plane, cone, sphere) or a torus (an arc centred
off the axis).  Cases not yet implemented are listed in ``PENDING`` with the step that
fixes them.  Volumes are analytic (Pappus / known solids), tolerance 1% (curved mesh).
"""

import math

import pytest

import jef_scad as js

PI = math.pi
TAU = 2 * PI


def poly(*pts):
    p = js.Path2D().start_contour(*pts[0])
    for x, y in pts[1:]:
        p = p.line_to(x, y)
    return p.close().finish()


def half_disc(cx=0.0, r=1.0):
    """Half disc right of the axis when cx = 0 (a sphere); off the axis a half torus."""
    return (
        js.Path2D()
        .start_contour(cx, -r)
        .arc_to(cx, 0, r, -PI / 2, PI / 2)
        .close()
        .finish()
    )


def circle(cx, r=1.0):
    return (
        js.Path2D()
        .start_contour(cx + r, 0)
        .arc_to(cx, 0, r, 0, PI)
        .arc_to(cx, 0, r, PI, TAU)
        .close()
        .finish()
    )


def stadium_at(ox, length=2.0, r=0.5):
    return (
        js.Path2D()
        .start_contour(ox, -r)
        .line_to(ox + length, -r)
        .arc_to(ox + length, 0, r, -PI / 2, PI / 2)
        .line_to(ox, r)
        .arc_to(ox, 0, r, PI / 2, 3 * PI / 2)
        .close()
        .finish()
    )


STAD = 2 * 2.0 * 0.5 + PI * 0.25

# name -> (builder, expected volume, solids)
CASES = {
    # ---- existing surfaces
    "cylinder": (lambda: js.revolve(poly((0, 0), (1, 0), (1, 2), (0, 2))), 2 * PI, 1),
    "cone": (lambda: js.revolve(poly((0, 0), (1, 0), (0, 2))), 2 * PI / 3, 1),
    "frustum": (
        lambda: js.revolve(poly((0, 0), (2, 0), (1, 2), (0, 2))),
        14 * PI / 3,
        1,
    ),
    "sphere": (lambda: js.revolve(half_disc()), 4 * PI / 3, 1),
    "tube": (lambda: js.revolve(poly((1, 0), (2, 0), (2, 1), (1, 1))), 3 * PI, 1),
    "cylinder-90": (
        lambda: js.revolve(poly((0, 0), (1, 0), (1, 2), (0, 2)), PI / 2),
        PI / 2,
        1,
    ),
    "cylinder-180": (
        lambda: js.revolve(poly((0, 0), (1, 0), (1, 2), (0, 2)), PI),
        PI,
        1,
    ),
    "cylinder-270": (
        lambda: js.revolve(poly((0, 0), (1, 0), (1, 2), (0, 2)), 1.5 * PI),
        3 * PI / 2,
        1,
    ),
    "tube-90": (
        lambda: js.revolve(poly((1, 0), (2, 0), (2, 1), (1, 1)), PI / 2),
        3 * PI / 4,
        1,
    ),
    "cone-180": (lambda: js.revolve(poly((0, 0), (1, 0), (0, 2)), PI), PI / 3, 1),
    "sphere-180": (lambda: js.revolve(half_disc(), PI), 2 * PI / 3, 1),
    "cylinder-rotated": (
        lambda: js.revolve(poly((0, 0), (1, 0), (1, 2), (0, 2))).rotate_x(0.7),
        2 * PI,
        1,
    ),
    "cylinder-translated": (
        lambda: js.revolve(poly((0, 0), (1, 0), (1, 2), (0, 2))).translate(5, -2, 3),
        2 * PI,
        1,
    ),
    "tube-scaled": (
        lambda: js.revolve(poly((1, 0), (2, 0), (2, 1), (1, 1))).scale(2.0),
        24 * PI,
        1,
    ),
    # ---- torus
    "torus": (lambda: js.revolve(circle(3.0)), 6 * PI * PI, 1),
    "torus-180": (lambda: js.revolve(circle(3.0), PI), 3 * PI * PI, 1),
    "torus-90": (lambda: js.revolve(circle(3.0), PI / 2), 1.5 * PI * PI, 1),
    "half-torus": (
        lambda: js.revolve(half_disc(3.0)),
        PI * PI * (3 + 4 / (3 * PI)),
        1,
    ),
    "stadium-ring": (lambda: js.revolve(stadium_at(2.0)), STAD * TAU * 3.0, 1),
    "torus-rotated": (lambda: js.revolve(circle(3.0)).rotate_y(0.4), 6 * PI * PI, 1),
    "torus-scaled": (lambda: js.revolve(circle(3.0)).scale(0.5), 6 * PI * PI / 8, 1),
}

def filleted_puck():
    return (
        js.Path2D()
        .start_contour(0, 0)
        .line_to(2, 0)
        .line_to(2, 0.6)
        .arc_to(1.6, 0.6, 0.4, 0, PI / 2)
        .line_to(0, 1.0)
        .close()
        .finish()
    )


def grooved_disc():
    return (
        js.Path2D()
        .start_contour(0, 0)
        .line_to(2, 0)
        .line_to(2, 0.2)
        .arc_to(2, 0.5, 0.3, 3 * PI / 2, PI / 2)
        .line_to(2, 1.0)
        .line_to(0, 1.0)
        .close()
        .finish()
    )


_FILLET = TAU * (
    0.4**2 * (1.6 + 0.2) - (PI * 0.4**2 / 4) * (1.6 + 4 * 0.4 / (3 * PI))
)
_GROOVE = TAU * (PI * 0.3**2 / 2) * (2 - 4 * 0.3 / (3 * PI))

CASES.update(
    {
        "filleted-puck": (
            lambda: js.revolve(filleted_puck()),
            PI * 4 * 1.0 - _FILLET,
            1,
        ),
        "filleted-puck-270": (
            lambda: js.revolve(filleted_puck(), 1.5 * PI),
            0.75 * (PI * 4 * 1.0 - _FILLET),
            1,
        ),
        "grooved-disc": (
            lambda: js.revolve(grooved_disc()),
            PI * 4 * 1.0 - _GROOVE,
            1,
        ),
        "grooved-disc-120": (
            lambda: js.revolve(grooved_disc(), TAU / 3),
            (PI * 4 * 1.0 - _GROOVE) / 3,
            1,
        ),
    }
)

MUST_ERROR = {
    "bezier-profile": (
        lambda: js.revolve(
            js.Path2D()
            .start_contour(1, 0)
            .cubic_to(2, 0, 2, 1, 1, 1)
            .line_to(1, 0)
            .close()
            .finish()
        ),
        "bezier",
    ),
    "elliptical-profile": (
        lambda: js.revolve(
            js.Path2D()
            .start_contour(3, 0)
            .ellipse_arc_to(2, 0, 1, 0.5, 0, 0, PI)
            .ellipse_arc_to(2, 0, 1, 0.5, 0, PI, TAU)
            .close()
            .finish()
        ),
        "ellip",
    ),
    "crosses-axis": (
        lambda: js.revolve(poly((-1, 0), (1, 0), (1, 1), (-1, 1))),
        "axis",
    ),
    "horn-torus": (
        lambda: js.revolve(circle(1.0)),
        "torus",
    ),
    # a puck (a revolved rectangle) scales to an elliptic one since gap 4 run 1, a
    # revolved frustum to an elliptic cone since run 2; a revolved ring cut by a box (its
    # cylinder faces are left) under a map that shears its axis stays the error
    "non-uniform-scale": (
        lambda: js.difference(
            js.revolve(poly((0.5, 0), (1, 0), (1, 2), (0.5, 2))), js.cuboid(2, 2, 3).translate(0.2, 0.2, -0.5)
        )
        .rotate_x(0.3)
        .scale(1, 2, 1),
        "non-uniform",
    ),
}

# Cases that fail today, with the step that fixes them (removed as steps land).
_TORUS = {"torus", "torus-180", "torus-90", "half-torus", "stadium-ring", "torus-rotated", "torus-scaled"}
PENDING = {}


def _params(table):
    out = []
    for name in table:
        marks = []
        if name in PENDING:
            marks.append(pytest.mark.xfail(reason=PENDING[name], strict=False))
        out.append(pytest.param(name, marks=marks, id=name))
    return out


@pytest.mark.parametrize("name", _params(CASES))
def test_revolve(name):
    build, volume, solids = CASES[name]
    node = build()
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == solids
    assert mesh.volume() == pytest.approx(volume, rel=0.01)


@pytest.mark.parametrize("name", _params(MUST_ERROR))
def test_revolve_unsupported_names_the_missing_piece(name):
    build, fragment = MUST_ERROR[name]
    with pytest.raises((RuntimeError, ValueError, AttributeError)) as exc:
        build().mesh()
    assert fragment in str(exc.value).lower(), str(exc.value)


# ---------------------------------------------------------------- booleans

SCALES = (1.0, 1e-3, 1e3)


def _rect_profile():
    return poly((0, 0), (1, 0), (1, 2), (0, 2))


def _vol(node):
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    return mesh.volume()


# (revolve builder, primitive builder, cutter box (dx,dy,dz) and its offset)
PAIRS = {
    "cylinder": (
        lambda: js.revolve(_rect_profile()),
        lambda: js.cylinder(1.0, 2.0),
        (1.0, 1.0, 1.0, 0.3, -0.2, 0.9),
    ),
    "cone": (
        lambda: js.revolve(poly((0, 0), (1, 0), (0, 2))),
        lambda: js.cone(1.0, 2.0),
        (1.0, 1.0, 1.0, -0.5, -0.5, 0.4),
    ),
    "sphere": (
        lambda: js.revolve(half_disc()),
        lambda: js.sphere(1.0),
        (1.0, 1.0, 1.0, 0.1, 0.2, 0.3),
    ),
}


@pytest.mark.slow
@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("name", sorted(PAIRS))
def test_revolve_matches_primitive_under_a_box_cut(name, s):
    rev, prim, (bx, by, bz, ox, oy, oz) = PAIRS[name]
    cutter = js.cuboid(bx, by, bz).translate(ox, oy, oz).scale(s)
    a = js.difference(rev().scale(s), cutter)
    b = js.difference(prim().scale(s), cutter)
    assert _vol(a) == pytest.approx(_vol(b), rel=2e-3)
    assert a.num_solids() == b.num_solids()


@pytest.mark.parametrize("s", SCALES)
def test_partial_tube_cut_by_a_box(s):
    tube = js.revolve(poly((1, 0), (2, 0), (2, 1), (1, 1)), 1.5 * PI).scale(s)
    cutter = js.cuboid(1.3, 4.0, 4.0).translate(0.35, 0.25, 0.5).scale(s)
    result = js.difference(tube, cutter)
    assert _vol(result) < _vol(tube)
    assert _vol(result) > 0.0


@pytest.mark.parametrize("s", SCALES)
def test_hollowed_revolved_cylinder(s):
    outer = js.revolve(_rect_profile()).scale(s)
    bore = js.cylinder(0.4, 3.0).translate(0, 0, -0.5).scale(s)
    result = js.difference(outer, bore)
    assert _vol(result) == pytest.approx(PI * (1 - 0.16) * 2.0 * s**3, rel=0.01)


@pytest.mark.parametrize("s", (1e-6, 1e-3, 1e3, 1e6))
@pytest.mark.parametrize("name", ["torus", "half-torus", "grooved-disc", "filleted-puck-270"])
def test_revolved_torus_family_at_scale(name, s):
    build, volume, solids = CASES[name]
    node = build().scale(s)
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == solids
    assert mesh.volume() == pytest.approx(volume * s**3, rel=0.01)


# ------------------------------------------------------------ plane x torus


def torus_below(h, big=3.0, small=1.0):
    """Volume of a torus below the plane z = h (a slab integral)."""

    def prim(z):
        s = math.sqrt(max(small * small - z * z, 0.0))
        return 0.5 * (z * s + small * small * math.asin(max(-1.0, min(1.0, z / small))))

    return 4 * PI * big * (prim(h) - prim(-small))


def half_space_x(s, y0=-5.0):
    """Remove x > 0 (a plane containing the z axis)."""
    return js.cuboid(10.0, 10.0, 10.0).translate(0.0, -5.0, -5.0).scale(s)


@pytest.mark.parametrize("s", SCALES)
def test_torus_halved_by_a_plane_containing_the_axis(s):
    ring = js.revolve(circle(3.0)).scale(s)
    result = js.difference(ring, half_space_x(s))
    assert _vol(result) == pytest.approx(3 * PI * PI * s**3, rel=0.01)
    assert result.num_solids() == 1


@pytest.mark.parametrize("s", SCALES)
@pytest.mark.parametrize("h", (0.5, -0.3, 0.9))
def test_torus_cut_by_a_plane_perpendicular_to_the_axis(h, s):
    ring = js.revolve(circle(3.0)).scale(s)
    top = js.cuboid(10.0, 10.0, 5.0).translate(-5.0, -5.0, h).scale(s)
    result = js.difference(ring, top)
    assert _vol(result) == pytest.approx(torus_below(h) * s**3, rel=0.01)


@pytest.mark.parametrize("s", SCALES)
def test_torus_cut_into_a_slab_by_two_planes(s):
    ring = js.revolve(circle(3.0)).scale(s)
    slab = js.cuboid(10.0, 10.0, 1.0).translate(-5.0, -5.0, -0.5).scale(s)
    result = js.intersection(ring, slab)
    assert _vol(result) == pytest.approx((torus_below(0.5) - torus_below(-0.5)) * s**3, rel=0.01)


@pytest.mark.parametrize("s", SCALES)
def test_grooved_disc_halved(s):
    disc = js.revolve(grooved_disc()).scale(s)
    result = js.difference(disc, half_space_x(s))
    assert _vol(result) == pytest.approx(0.5 * (PI * 4 - _GROOVE) * s**3, rel=0.01)


@pytest.mark.parametrize("s", SCALES)
def test_block_with_a_ring_groove(s):
    """A torus cut out of a block along its axis plane: tool minus block pieces."""
    block = js.cuboid(10.0, 10.0, 1.0).translate(-5.0, -5.0, -0.5).scale(s)
    ring = js.revolve(circle(3.0)).scale(s)
    result = js.difference(block, ring)
    assert _vol(result) == pytest.approx((100.0 - (torus_below(0.5) - torus_below(-0.5))) * s**3, rel=0.01)


@pytest.mark.parametrize("s", SCALES)
def test_tilted_plane_through_a_torus_is_a_named_error(s):
    # A tilted plane cuts a torus since gap 2 (test_gap2_torus_plane.py); a torus
    # against a non-coaxial cylinder stays a named error through the beta.
    ring = js.revolve(circle(3.0)).scale(s)
    tilted = (
        js.cylinder(radius=1.0, height=10.0).translate(0.0, 0.0, -5.0).rotate_x(PI / 2).translate(3.0, 0.0, 0.0).scale(s)
    )
    with pytest.raises((RuntimeError, ValueError)) as exc:
        js.difference(ring, tilted).mesh()
    assert "unsupported" in str(exc.value).lower()


# ---------------------------------------------------- partial sweeps and cuts


def _partial_tube(a):
    return js.revolve(poly((1, 0), (2, 0), (2, 1), (1, 1)), a)


@pytest.mark.parametrize("s", SCALES)
def test_partial_torus_cut_by_a_perpendicular_plane(s):
    part = js.revolve(circle(3.0), 1.5 * PI).scale(s)
    top = js.cuboid(10.0, 10.0, 5.0).translate(-5.0, -5.0, 0.5).scale(s)
    result = js.difference(part, top)
    assert _vol(result) == pytest.approx(0.75 * torus_below(0.5) * s**3, rel=0.012)


@pytest.mark.parametrize("s", SCALES)
def test_partial_tube_cut_by_an_axis_plane_off_the_caps(s):
    tube = _partial_tube(1.5 * PI).scale(s)
    cutter = js.cuboid(10.0, 10.0, 10.0).translate(0.3, -5.0, -5.0).scale(s)
    result = js.difference(tube, cutter)
    full = _vol(js.revolve(poly((1, 0), (2, 0), (2, 1), (1, 1))).scale(s))
    # x < 0.3 of the 270-degree tube: everything in quadrants II and III plus a sliver of I
    assert 0.5 * full < _vol(result) < 0.75 * full


@pytest.mark.parametrize("s", SCALES)
def test_full_tube_halved_through_its_seam_plane(s):
    """The plane y = 0 holds the tube's seam edges (cylinder, plane, cylinder)."""
    tube = _partial_tube(TAU).scale(s)
    cutter = js.cuboid(10.0, 10.0, 10.0).translate(-5.0, 0.0, -5.0).scale(s)
    assert _vol(js.difference(tube, cutter)) == pytest.approx(1.5 * PI * s**3, rel=0.01)


@pytest.mark.parametrize("s", SCALES)
def test_cylinder_halved_through_its_axis(s):
    cyl = js.revolve(_rect_profile()).scale(s)
    cutter = js.cuboid(10.0, 10.0, 10.0).translate(-5.0, 0.0, -5.0).scale(s)
    assert _vol(js.difference(cyl, cutter)) == pytest.approx(PI * s**3, rel=0.01)


@pytest.mark.parametrize("name", ["x>0", "y>0", "x<0"])
def test_partial_tube_cut_flush_with_a_cap_plane(name):
    tube = _partial_tube(1.5 * PI)
    boxes = {
        "x>0": js.cuboid(10.0, 10.0, 10.0).translate(0.0, -5.0, -5.0),
        "y>0": js.cuboid(10.0, 10.0, 10.0).translate(-5.0, 0.0, -5.0),
        "x<0": js.cuboid(10.0, 10.0, 10.0).translate(-10.0, -5.0, -5.0),
    }
    remaining = {"x>0": 1.5 * PI, "y>0": 0.75 * PI, "x<0": 0.75 * PI}[name]
    assert _vol(js.difference(tube, boxes[name])) == pytest.approx(remaining, rel=0.01)


@pytest.mark.parametrize("s", SCALES)
def test_cutter_touching_both_caps_changes_nothing(s):
    tube = _partial_tube(1.5 * PI).scale(s)
    cutter = js.cuboid(5.0, 5.0, 3.0).translate(0.0, -5.0, -1.0).scale(s)
    assert _vol(js.difference(tube, cutter)) == pytest.approx(
        _vol(_partial_tube(1.5 * PI).scale(s)), rel=1e-6
    )


# ------------------------------------------------------ coaxial revolved pairs


def rev_rect(r0, r1, z0, z1, a=TAU):
    return js.revolve(poly((r0, z0), (r1, z0), (r1, z1), (r0, z1)), a)


def groove_ring():
    """A torus tool (centre radius 2, tube radius 0.3) at height 0.5."""
    return js.revolve(circle(2.0, 0.3)).translate(0, 0, 0.5)


def torus_volume(big, small):
    return 2 * PI * PI * big * small * small


@pytest.mark.parametrize("s", SCALES)
def test_washer_minus_a_torus_groove(s):
    """A torus whose tube straddles the washer's outer wall: the cut ring is a circle pair."""
    washer = rev_rect(1.0, 2.0, 0.0, 1.0).scale(s)
    tool = js.revolve(circle(2.0, 0.3)).translate(0, 0, 0.5).scale(s)
    result = js.difference(washer, tool)
    inside = _vol(js.intersection(washer, tool))
    assert 0.3 * torus_volume(2.0, 0.3) * s**3 < inside < 0.7 * torus_volume(2.0, 0.3) * s**3
    assert _vol(result) == pytest.approx(3 * PI * s**3 - inside, rel=0.01)


@pytest.mark.parametrize("s", SCALES)
def test_sphere_inside_a_revolved_cylinder_pocket(s):
    """A sphere bite out of a cylinder: coaxial sphere and cylinder, one circle."""
    cyl = js.revolve(_rect_profile()).scale(s)
    ball = js.revolve(half_disc(0.0, 1.5)).translate(0, 0, 2.0).scale(s)
    result = js.difference(cyl, ball)
    # cylinder radius 1, height 2; ball radius 1.5 centred on its top face. The ball
    # swallows the whole cross-section above z = 2 - d0 (d0 = sqrt(1.25)) and a shrinking
    # disc below it.
    d0 = math.sqrt(1.5**2 - 1.0)
    cut = PI * (d0 + (2.25 * 1.5 - 1.5**3 / 3) - (2.25 * d0 - d0**3 / 3))
    assert _vol(result) == pytest.approx((2 * PI - cut) * s**3, rel=0.01)
    assert result.num_solids() == 1


@pytest.mark.parametrize("s", SCALES)
def test_stacked_rings_union_is_a_tube(s):
    a = rev_rect(1.0, 2.0, 0.0, 1.0).scale(s)
    b = rev_rect(1.0, 2.0, 1.0, 2.0).scale(s)
    result = js.union(a, b)
    assert _vol(result) == pytest.approx(6 * PI * s**3, rel=0.01)
    assert result.num_solids() == 1


@pytest.mark.parametrize("s", SCALES)
def test_cone_cut_by_a_coaxial_cylinder(s):
    cone = js.revolve(poly((0, 0), (2, 0), (0, 2))).scale(s)
    bore = js.revolve(poly((0, -1), (0.5, -1), (0.5, 3), (0, 3))).scale(s)
    result = js.difference(cone, bore)
    expected = PI * 4 * 2 / 3 - (PI * 0.25 * 1.5 + PI * 0.25 * 0.5 / 3)
    assert _vol(result) == pytest.approx(expected * s**3, rel=0.01)


@pytest.mark.parametrize("s", SCALES)
def test_torus_with_a_coaxial_cylinder_through_its_hole(s):
    ring = js.revolve(circle(3.0)).scale(s)
    rod = js.revolve(poly((0, -2), (2.5, -2), (2.5, 2), (0, 2))).scale(s)
    result = js.union(ring, rod)
    # the rod's wall r = 2.5 cuts the tube (centre radius 3, tube 1): overlap is a lens
    assert _vol(result) > _vol(ring) and _vol(result) > _vol(rod)
    assert result.num_solids() == 1


def _solid(name):
    if name == "ring3":
        return js.revolve(circle(3.0))
    if name == "ring3.5":
        return js.revolve(circle(3.5))
    if name == "ring-high":
        return js.revolve(circle(3.0)).translate(0, 0, 0.8)
    if name == "ball":
        return js.revolve(half_disc(0.0, 3.5))
    if name == "ball-small":
        return js.revolve(half_disc(0.0, 2.5)).translate(0, 0, 0.5)
    if name == "cone-up":
        return js.revolve(poly((0, -1), (4, -1), (0, 3)))
    if name == "cone-down":
        return js.revolve(poly((0, 2.05), (4, 2.05), (0, -1.95)))
    if name == "drum":
        return js.revolve(poly((0, -0.5), (3.2, -0.5), (3.2, 0.7), (0, 0.7)))
    raise KeyError(name)


COAXIAL_PAIRS = [
    ("ring3", "ring3.5"),
    ("ring3", "ring-high"),
    ("ring3", "ball"),
    ("ring3", "ball-small"),
    ("ring3", "cone-up"),
    ("ring3", "cone-down"),
    ("ring3", "drum"),
    ("ball", "cone-up"),
    ("ball-small", "drum"),
    ("cone-up", "cone-down"),
]


@pytest.mark.slow
@pytest.mark.parametrize("s", (1.0, 1e-3, 1e3))
@pytest.mark.parametrize("pair", COAXIAL_PAIRS, ids=lambda p: "-".join(p))
def test_coaxial_pairs_obey_inclusion_exclusion(pair, s):
    a = _solid(pair[0]).scale(s)
    b = _solid(pair[1]).scale(s)
    va, vb = _vol(a), _vol(b)
    union = _vol(js.union(a, b))
    inter = _vol(js.intersection(a, b))
    diff = _vol(js.difference(a, b))
    tol = 0.012 * (va + vb)
    assert union + inter == pytest.approx(va + vb, abs=tol)
    assert diff == pytest.approx(va - inter, abs=tol)
    assert 0.0 < inter < min(va, vb) * 1.0001


def test_cone_through_a_torus_equator_circle():
    ring = js.revolve(circle(3.0))
    cone = js.revolve(poly((0, 2), (4, 2), (0, -2)))
    union = _vol(js.union(ring, cone))
    inter = _vol(js.intersection(ring, cone))
    assert union + inter == pytest.approx(_vol(ring) + _vol(cone), rel=0.012)


# ------------------------------------------------------------- end to end

FONT = "tests/data/DejaVuSans.ttf"


def _fillet_removed(cx, r):
    """Volume a quarter-round fillet of radius r takes off a rim corner at radius cx + r."""
    return TAU * (r * r * (cx + r / 2) - (PI * r * r / 4) * (cx + 4 * r / (3 * PI)))


def _token_profile():
    return (
        js.Path2D()
        .start_contour(0, 0)
        .line_to(18, 0)
        .arc_to(18, 2, 2, -PI / 2, 0)
        .line_to(20, 4)
        .arc_to(18, 4, 2, 0, PI / 2)
        .line_to(0, 6)
        .close()
        .finish()
    )


@pytest.mark.parametrize("s", SCALES)
def test_rounded_token_with_a_label_engraved_on_its_flat_face(s):
    from jef_scad import dice

    token = js.revolve(_token_profile()).scale(s)
    expected = PI * 400 * 6 - 2 * _fillet_removed(18, 2)
    assert _vol(token) == pytest.approx(expected * s**3, rel=0.01)
    top = next(
        f
        for f in token.faces()
        if all(abs(a - b) < 1e-6 for a, b in zip(f["normal"], (0.0, 0.0, 1.0)))
        and abs(f["center"][2] - 6.0 * s) < 1e-6 * s
    )
    label = js.font_text(FONT, "A", target_size=8.0 * s, margin=0.1)
    depth = 0.6 * s
    result = dice.engrave_on_face(token, top, label, depth=depth)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    assert _vol(token) - mesh.volume() == pytest.approx(label.area() * depth, rel=0.03)


@pytest.mark.parametrize("s", SCALES)
def test_ring_with_a_groove_cut_into_its_outer_wall(s):
    ring = rev_rect(8.0, 10.0, 0.0, 3.0).scale(s)
    tool = js.revolve(circle(10.0, 0.8)).translate(0, 0, 1.5).scale(s)
    result = js.difference(ring, tool)
    groove = TAU * (PI * 0.8**2 / 2) * (10 - 4 * 0.8 / (3 * PI))
    assert _vol(result) == pytest.approx((PI * 36 * 3 - groove) * s**3, rel=0.01)
    assert result.num_solids() == 1


@pytest.mark.parametrize("s", SCALES)
def test_knob_with_a_flat_tab_on_top(s):
    knob = js.revolve(poly((0, 0), (10, 0), (10, 3), (6, 12), (0, 12))).scale(s)
    tab_path = (
        js.Path2D().start_contour(-4, -1).line_to(4, -1).line_to(4, 1).line_to(-4, 1).close().finish()
    )
    tab = js.extrude(tab_path, 2.0).translate(0, 0, 12.0).scale(s)
    result = js.union(knob, tab)
    assert _vol(result) == pytest.approx((888 * PI + 16 * 2) * s**3, rel=0.01)
    assert result.num_solids() == 1


@pytest.mark.parametrize("fraction", [0.3, 0.6, 0.75, 0.9, 1.0, 1.3, 1.6, 1.7, 1.83, 1.95])
@pytest.mark.parametrize("what", ["torus", "frustum"])
def test_partial_sweep_volumes_do_not_depend_on_the_angle(what, fraction):
    """The two rims of a torus or frustum face have different radii: their edges must still be
    sampled with the same number of segments, or the face is not meshed as a grid and the
    volume is silently wrong (a torus swept 0.6 pi came out at half its volume)."""
    angle = fraction * PI
    if what == "torus":
        node = js.revolve(circle(3.0), angle)
        full = 2 * PI * PI * 3.0
    else:
        node = js.revolve(poly((1, 0), (3, 0), (2, 2), (1, 2)), angle)
        full = _frustum_ring_volume()
    mesh = node.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    assert mesh.volume() == pytest.approx(full * fraction / 2.0, rel=0.02)


def _frustum_ring_volume():
    """Revolve of the quadrilateral (1,0), (3,0), (2,2), (1,2): by Pappus."""
    area = 0.5 * abs(1 * 0 + 3 * 2 + 2 * 2 + 1 * 0 - (0 * 3 + 0 * 2 + 2 * 1 + 2 * 1))
    cx = (
        sum(
            (x0 + x1) * (x0 * y1 - x1 * y0)
            for (x0, y0), (x1, y1) in zip(
                [(1, 0), (3, 0), (2, 2), (1, 2)], [(3, 0), (2, 2), (1, 2), (1, 0)]
            )
        )
        / (6.0 * area)
    )
    return 2 * PI * cx * area
