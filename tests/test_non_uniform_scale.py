"""Non-uniform ``scale(sx, sy, sz)`` of extrusions and cylinders.

A non-uniformly scaled cylinder is an extrusion of an ellipse; a scaled polygon or
rounded profile is the extrusion of the scaled profile. Cases that still fail are
``xfail`` entries in ``KNOWN`` with the observed error; ``notes/run-status.md``
groups them by root cause. Volumes are analytic (``|det|`` times the unscaled
volume), tolerance 1% (curved mesh).
"""

import math

import pytest

import jefscad as js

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
    "sphere-scaled": (lambda: js.sphere(1.0).scale(2, 1, 1), "sphere"),
    "cone-scaled": (lambda: js.cone(1.0, 2.0).scale(2, 1, 1), "cone"),
    "oblique-scale-of-a-tilted-cylinder": (
        # S * R with the scale not along the rotation axis: an oblique prism
        lambda: js.cylinder(1.0, 2.0).rotate_x(0.3).scale(1, 2, 1),
        "oblique",
    ),
    "reflected-extrusion": (lambda: js.extrude(stadium(), 1.0).scale(-1, 1, 1), "reflect"),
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
}

_EXTRUSION = "ValueError: non-uniform scale of an extrusion is not supported before Tier 3. Step 3"
_CURVED = "ValueError: non-uniform scale of a curved primitive is not supported before Tier 3. Step 3"
_SHEAR = "ValueError: sheared cuboid transform (a rotation before the scale breaks the orthogonal frame). Step 3"
KNOWN: dict = {
    "square-prism-2-1-3": _EXTRUSION,
    "square-prism-1-2-1": _EXTRUSION,
    "stadium-2-1-1": _EXTRUSION,
    "stadium-1-3-2": _EXTRUSION,
    "rounded-rect-2-1-1": _EXTRUSION,
    "rounded-rect-1-2-3": _EXTRUSION,
    "stadium-rotated-then-scaled": _EXTRUSION,
    "prism-translated-then-scaled": _EXTRUSION,
    "glyph-scaled": _EXTRUSION,
    "cylinder-2-1-1": _CURVED,
    "cylinder-1-3-1": _CURVED,
    "cylinder-1-1-2": _CURVED,
    "cylinder-2-3-4": _CURVED,
    "cylinder-scaled-then-rotated-z": _CURVED,
    "cylinder-scaled-then-rotated-x": _CURVED,
    "cylinder-lying-along-y-scaled-along-y": _CURVED,
    "cylinder-rotated-z-then-scaled": _SHEAR,
}
KNOWN_ERRORS: dict = {
    "sphere-scaled": "the message says 'a curved primitive', not 'sphere'. Step 3",
    "cone-scaled": "the message says 'a curved primitive', not 'cone'. Step 3",
    "oblique-scale-of-a-tilted-cylinder": "the message is 'sheared cuboid transform'. Step 3",
    "reflected-extrusion": "an asymmetric reflected extrusion fails validation (edge endpoints). Step 3",
}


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
