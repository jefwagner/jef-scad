"""Non-uniform ``scale(sx, sy, sz)`` of extrusions and cylinders.

A non-uniformly scaled cylinder is an extrusion of an ellipse; a scaled polygon or
rounded profile is the extrusion of the scaled profile. Cases that still fail are
``xfail`` entries in ``KNOWN`` with the observed error; ``notes/run-status.md``
groups them by root cause. Volumes are analytic (``|det|`` times the unscaled
volume), tolerance 1% (curved mesh).
"""

import math

import pytest

import jef_scad as js

PI = math.pi
FONT = "tests/data/DejaVuSans.ttf"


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


def rounded_rect(w=1.6, h=1.0, r=0.3):
    return (
        js.Path2D()
        .start_contour(r, 0)
        .line_to(w - r, 0)
        .arc_to(w - r, r, r, -PI / 2, 0)
        .line_to(w, h - r)
        .arc_to(w - r, h - r, r, 0, PI / 2)
        .line_to(r, h)
        .arc_to(r, h - r, r, PI / 2, PI)
        .line_to(0, r)
        .arc_to(r, r, r, PI, 3 * PI / 2)
        .close()
        .finish()
    )


STAD_AREA = 2 * 2.0 * 0.5 + PI * 0.25
RR_AREA = 1.6 * 1.0 - (4 - PI) * 0.09

# name -> (builder, expected volume, solids). Builders return nodes whose mesh volume
# is compared with the expected volume.
CASES = {
    # ---- polygon, rounded and glyph extrusions
    "square-prism-2-1-3": (lambda: js.extrude(square(), 1.0).scale(2, 1, 3), 4.0 * 6.0, 1),
    "square-prism-1-2-1": (lambda: js.extrude(square(), 1.0).scale(1, 2, 1), 4.0 * 2.0, 1),
    "stadium-2-1-1": (lambda: js.extrude(stadium(), 1.0).scale(2, 1, 1), STAD_AREA * 2.0, 1),
    "stadium-1-3-2": (lambda: js.extrude(stadium(), 1.0).scale(1, 3, 2), STAD_AREA * 6.0, 1),
    "rounded-rect-2-1-1": (lambda: js.extrude(rounded_rect(), 0.5).scale(2, 1, 1), RR_AREA * 0.5 * 2.0, 1),
    "rounded-rect-1-2-3": (lambda: js.extrude(rounded_rect(), 0.5).scale(1, 2, 3), RR_AREA * 0.5 * 6.0, 1),
    # ---- cylinders
    "cylinder-2-1-1": (lambda: js.cylinder(1.0, 2.0).scale(2, 1, 1), PI * 2.0 * 2.0, 1),
    "cylinder-1-3-1": (lambda: js.cylinder(1.0, 2.0).scale(1, 3, 1), PI * 3.0 * 2.0, 1),
    "cylinder-1-1-2": (lambda: js.cylinder(1.0, 2.0).scale(1, 1, 2), PI * 4.0, 1),
    "cylinder-2-3-4": (lambda: js.cylinder(1.0, 2.0).scale(2, 3, 4), PI * 2.0 * 24.0, 1),
    # ---- cones: an elliptic cone since gap 4 run 2 (2026-12-18)
    "cone-scaled": (lambda: js.cone(1.0, 2.0).scale(2, 1, 1), 2.0 * PI * 2.0 / 3.0, 1),
    "frustum-scaled": (
        lambda: js.revolve(
            js.Path2D().start_contour(0.0, 0.0).line_to(1.0, 0.0).line_to(0.5, 1.0).line_to(0.0, 1.0).close().finish()
        ).scale(2, 1, 1),
        2.0 * PI * 1.75 / 3.0,
        1,
    ),
    # ---- composed with rotations
    "cylinder-rotated-z-then-scaled": (
        lambda: js.cylinder(1.0, 2.0).rotate_z(0.5).scale(2, 1, 1),
        PI * 2.0 * 2.0,
        1,
    ),
    "cylinder-scaled-then-rotated-z": (
        lambda: js.cylinder(1.0, 2.0).scale(2, 1, 1).rotate_z(0.7),
        PI * 2.0 * 2.0,
        1,
    ),
    "cylinder-scaled-then-rotated-x": (
        lambda: js.cylinder(1.0, 2.0).scale(2, 1, 1).rotate_x(0.6),
        PI * 2.0 * 2.0,
        1,
    ),
    "cylinder-lying-along-y-scaled-along-y": (
        lambda: js.cylinder(1.0, 2.0).rotate_x(PI / 2).scale(1, 2, 1),
        PI * 2.0 * 2.0,
        1,
    ),
    "stadium-rotated-then-scaled": (
        lambda: js.extrude(stadium(), 1.0).rotate_z(0.4).scale(2, 1, 1),
        STAD_AREA * 2.0,
        1,
    ),
    "prism-translated-then-scaled": (
        lambda: js.extrude(square(), 1.0).translate(1, 2, 3).scale(2, 1, 3),
        4.0 * 6.0,
        1,
    ),
    "glyph-scaled": (
        lambda: js.extrude(js.font_text(FONT, "A", target_size=2.0, margin=0.0), 0.5).scale(2, 1, 1),
        None,  # 2 * (area * 0.5): computed in the test
        1,
    ),
}

# name -> expected error text fragment (a clear Unsupported message that names the missing piece)
MUST_ERROR = {
    # a sphere scales to an ellipsoid since gap 4 run 1, a cone (or a revolved frustum)
    # to an elliptic cone and a ring torus to an elliptic torus since run 2
    # (2026-12-18; their cases are in CASES): what stays an error is a shear of a cylinder
    # or an extrusion, and an elliptic torus against a curved surface that is not affinely
    # coaxial with it
    "cut-cylinder-sheared": (
        lambda: js.difference(js.cylinder(1.0, 2.0), js.cuboid(1.7, 1.7, 2.0).translate(0.3, 0.3, 0.0))
        .rotate_x(0.3)
        .scale(1, 2, 1),
        "cylinder",
    ),
    "elliptic-torus-across-a-cylinder": (
        lambda: js.union(
            js.revolve(
                js.Path2D()
                .start_contour(0.85, 0.0)
                .arc_to(0.6, 0.0, 0.25, 0.0, PI)
                .arc_to(0.6, 0.0, 0.25, PI, 2 * PI)
                .close()
                .finish()
            ).scale(1, 1.3, 0.7),
            js.cylinder(0.2, 3.0).translate(0, 0, -1.5).rotate_x(PI / 2).translate(0.6, 0, 0),
        ),
        "unsupported surface pair (elliptic torus and cylinder)",
    ),
    "oblique-scale-of-a-tilted-cylinder": (
        # S * R with the scale not along the rotation axis: an oblique prism
        lambda: js.cylinder(1.0, 2.0).rotate_x(0.3).scale(1, 2, 1),
        "oblique",
    ),
    # (a reflection is a world mirror applied as a b-rep transform since 2026-11-26;
    # tests/test_boolean_transform.py covers it)
}

CONTROLS = {
    "cuboid-2-1-3": (lambda: js.cuboid(1.0, 1.0, 1.0).scale(2, 1, 3), 6.0, 1),
    "hull-2-1-3": (
        lambda: js.convex_hull([(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)]).scale(2, 1, 3),
        1.0,
        1,
    ),
    "cylinder-uniform": (lambda: js.cylinder(1.0, 2.0).scale(2, 2, 2), PI * 16.0, 1),
    "prism-uniform": (lambda: js.extrude(square(), 1.0).scale(2, 2, 2), 4.0 * 8.0, 1),
    "sphere-uniform": (lambda: js.sphere(1.0).scale(2, 2, 2), 4.0 / 3.0 * PI * 8.0, 1),
    # a scale that is the same along both profile axes keeps the cylinder / cone exact
    "cylinder-xy-uniform-z-different": (lambda: js.cylinder(1.0, 2.0).scale(2, 2, 3), PI * 4.0 * 6.0, 1),
    "cone-xy-uniform-z-different": (lambda: js.cone(1.0, 2.0).scale(2, 2, 3), PI * 4.0 * 6.0 / 3.0, 1),
}

KNOWN: dict = {}
KNOWN_ERRORS: dict = {}


def _params(table, known=KNOWN):
    out = []
    for name in table:
        marks = []
        if name in known:
            marks.append(pytest.mark.xfail(reason=known[name], strict=False))
        out.append(pytest.param(name, marks=marks, id=name))
    return out


def _check(node, volume, solids):
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == solids
    assert mesh.volume() == pytest.approx(volume, rel=0.01)


@pytest.mark.parametrize("name", _params(CASES))
def test_non_uniform_scale(name):
    build, volume, solids = CASES[name]
    if volume is None:
        glyph = js.font_text(FONT, "A", target_size=2.0, margin=0.0)
        volume = glyph.area() * 0.5 * 2.0
    _check(build(), volume, solids)


@pytest.mark.parametrize("name", _params(CONTROLS, {}))
def test_scale_controls(name):
    build, volume, solids = CONTROLS[name]
    _check(build(), volume, solids)


@pytest.mark.parametrize("name", _params(MUST_ERROR, KNOWN_ERRORS))
def test_unsupported_scale_names_the_missing_piece(name):
    build, fragment = MUST_ERROR[name]
    with pytest.raises((RuntimeError, ValueError)) as exc:
        build().mesh()
    assert fragment in str(exc.value).lower(), str(exc.value)


# --------------------------------------------------------- end to end

SCALES = (1.0, 1e-3, 1e3)


@pytest.mark.parametrize("s", SCALES)
def test_stretched_plate_with_rounded_ends_and_an_oval_hole(s):
    """A rounded rectangle extruded, stretched (3, 2, 1), with an oval hole."""
    plate = js.extrude(rounded_rect(), 0.5).scale(3 * s, 2 * s, s)
    hole = js.cylinder(1.0, 2.0).scale(1.0 * s, 0.5 * s, s).translate(2.4 * s, 1.0 * s, -0.5 * s)
    result = js.difference(plate, hole)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    expected = (RR_AREA * 6.0 - PI * 0.5) * 0.5
    assert mesh.volume() / s**3 == pytest.approx(expected, rel=0.01)


@pytest.mark.parametrize("s", SCALES)
def test_flattened_boss_on_a_block_and_a_label_on_its_side(s):
    """A cylinder flattened to an oval standing on a block; a label engraved in the
    block's side face."""
    from jef_scad import dice

    block = js.cuboid(4.0 * s, 4.0 * s, 1.0 * s).translate(-2.0 * s, -2.0 * s, 0.0)
    boss = js.cylinder(0.8, 1.0).scale(1.0 * s, 0.5 * s, 0.6 * s).translate(0.0, 0.0, 0.7 * s)
    part = js.union(block, boss)
    side = next(
        f
        for f in part.faces()
        if all(abs(a - b) < 1e-9 for a, b in zip(f["normal"], (1.0, 0.0, 0.0)))
    )
    label = js.font_text(FONT, "A", target_size=0.6 * s, margin=0.1)
    depth = 0.05 * s
    result = dice.engrave_on_face(part, side, label, depth=depth)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    oval_above = PI * 0.8 * 1.0 * 0.5 * 0.5 * 0.6  # boss area x the part above the block
    assert part.mesh().volume() / s**3 == pytest.approx(16.0 + oval_above, rel=0.01)
    assert part.mesh().volume() - mesh.volume() == pytest.approx(label.area() * depth, rel=0.03)


@pytest.mark.parametrize("s", SCALES)
def test_oval_boss_on_a_die_body(s):
    """A cube-shaped convex hull with an oval boss unioned onto its top face."""
    cube = [(x, y, z) for x in (0.0, 20.0) for y in (0.0, 20.0) for z in (0.0, 20.0)]
    body = js.convex_hull([(x * s, y * s, z * s) for x, y, z in cube])
    boss = js.cylinder(1.0, 1.0).scale(6.0 * s, 3.0 * s, 2.0 * s).translate(10.0 * s, 10.0 * s, 20.0 * s)
    result = js.union(body, boss)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    assert mesh.volume() / s**3 == pytest.approx(8000.0 + PI * 6.0 * 3.0 * 2.0, rel=0.01)
