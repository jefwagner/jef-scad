"""``js.revolve(path, angle_rad)``: line and arc profiles about the z axis.

The profile is drawn in (x, y) = (r, z) with r >= 0.  A revolved segment becomes an
existing analytic surface (cylinder, plane, cone, sphere) or a torus (an arc centred
off the axis).  Cases not yet implemented are listed in ``PENDING`` with the step that
fixes them.  Volumes are analytic (Pappus / known solids), tolerance 1% (curved mesh).
"""

import math

import pytest

import jefscad as js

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
    "non-uniform-scale": (
        lambda: js.revolve(poly((0, 0), (1, 0), (1, 2), (0, 2))).scale(2, 1, 1),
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
    ring = js.revolve(circle(3.0)).scale(s)
    tilted = js.cuboid(10.0, 10.0, 10.0).translate(-5.0, -5.0, 0.0).rotate_x(0.4).scale(s)
    with pytest.raises((RuntimeError, ValueError)) as exc:
        js.difference(ring, tilted).mesh()
    assert "unsupported" in str(exc.value).lower()
