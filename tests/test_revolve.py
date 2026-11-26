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
    "non-uniform-scale": (
        lambda: js.revolve(poly((0, 0), (1, 0), (1, 2), (0, 2))).scale(2, 1, 1),
        "non-uniform",
    ),
}

# Cases that fail today, with the step that fixes them (removed as steps land).
_TORUS = {"torus", "torus-180", "torus-90", "half-torus", "stadium-ring", "torus-rotated", "torus-scaled"}
PENDING = {n: "Step 2: js.revolve does not exist" for n in CASES if n not in _TORUS}
PENDING.update({n: "Step 3: Torus surface" for n in _TORUS})
PENDING.update({n: "Step 2: js.revolve does not exist" for n in MUST_ERROR})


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
