"""Booleans of solids that share a face, a surface, or touch along a line.

Each case builds its operands scaled by ``s`` and checks the result against an
analytic volume (1% curved-mesh tolerance), watertightness, manifoldness and the
solid count (0 solids: ``num_solids() == 0`` and ``mesh()`` raises).
Cases that still fail are ``xfail`` entries in ``KNOWN`` with the observed error;
``notes/run-status.md`` groups them by root cause.
"""

import math

import pytest

import jefscad as js
from test_plane_arc_extrusion import rounded_rect_path, stadium_path

PI = math.pi
# stadium (L = 2, r = 0.5): area
STAD = 2 * 2.0 * 0.5 + PI * 0.25


def cyl(r, z0, z1, c=(0.0, 0.0)):
    return js.cylinder(radius=r, height=z1 - z0).translate(c[0], c[1], z0)


def plate():
    return js.cuboid(4.0, 4.0, 1.0).translate(-2.0, -2.0, 0.0)  # volume 16, top at z = 1


def stad(z0, z1, dx=0.0):
    return js.extrude(stadium_path(2.0, 0.5), z1 - z0).translate(dx - 1.0, 0.0, z0)


# --------------------------------------------------------------------- cases
# name -> builder(scale) returning (node, expected volume at scale 1, solids)


def sc(node, s):
    return node.scale(s, s, s)


def case(op, a, b, volume, solids):
    def build(s):
        return getattr(js, op)(sc(a(), s), sc(b(), s)), volume, solids

    return build


CASES = {
    # ---- touching faces with a curved outline (boss on a plate)
    "boss-union": case("union", plate, lambda: cyl(0.5, 1.0, 1.6, (0.3, 0.2)), 16 + PI * 0.25 * 0.6, 1),
    "boss-intersection": case("intersection", plate, lambda: cyl(0.5, 1.0, 1.6, (0.3, 0.2)), 0, 0),
    "boss-difference": case("difference", plate, lambda: cyl(0.5, 1.0, 1.6, (0.3, 0.2)), 16, 1),
    "boss-overhanging-union": case(
        "union", plate, lambda: cyl(0.5, 1.0, 1.6, (1.8, 0.0)), 16 + PI * 0.25 * 0.6, 1
    ),
    "boss-below-union": case("union", plate, lambda: cyl(0.5, -0.6, 0.0, (0.3, 0.2)), 16 + PI * 0.25 * 0.6, 1),
    "stadium-boss-union": case("union", plate, lambda: stad(1.0, 1.6), 16 + STAD * 0.6, 1),
    "stadium-boss-intersection": case("intersection", plate, lambda: stad(1.0, 1.6), 0, 0),
    "stacked-equal-cylinders-union": case(
        "union", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, 2.0, 4.0), 4 * PI, 1
    ),
    "stacked-equal-cylinders-intersection": case(
        "intersection", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, 2.0, 4.0), 0, 0
    ),
    "stacked-equal-cylinders-difference": case(
        "difference", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, 2.0, 4.0), 2 * PI, 1
    ),
    "stacked-smaller-cylinder-union": case(
        "union", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(0.5, 2.0, 3.0, (0.2, 0.0)), 2 * PI + 0.25 * PI, 1
    ),
    "stacked-larger-cylinder-union": case(
        "union", lambda: cyl(0.5, 0.0, 1.0), lambda: cyl(1.0, 1.0, 2.0, (0.2, 0.0)), 0.25 * PI + PI, 1
    ),
    "stacked-stadiums-shifted-union": case(
        "union", lambda: stad(0.0, 1.0), lambda: stad(1.0, 2.0, dx=1.0), 2 * STAD, 1
    ),
    "stacked-stadiums-shifted-intersection": case(
        "intersection", lambda: stad(0.0, 1.0), lambda: stad(1.0, 2.0, dx=1.0), 0, 0
    ),
    "round-rect-boss-union": case(
        "union",
        plate,
        lambda: js.extrude(rounded_rect_path(), 0.6).translate(-0.5, -0.5, 1.0),
        16 + (1.6 - (4 - PI) * 0.09) * 0.6,
        1,
    ),
    # ---- coincident quadric surfaces: identical operands
    "cylinder-identical-difference": case(
        "difference", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, 0.0, 2.0), 0, 0
    ),
    "cylinder-identical-union": case(
        "union", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, 0.0, 2.0), 2 * PI, 1
    ),
    "cylinder-identical-intersection": case(
        "intersection", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, 0.0, 2.0), 2 * PI, 1
    ),
    "sphere-identical-difference": case(
        "difference", lambda: js.sphere(1.0), lambda: js.sphere(1.0), 0, 0
    ),
    "sphere-identical-union": case(
        "union", lambda: js.sphere(1.0), lambda: js.sphere(1.0), 4 / 3 * PI, 1
    ),
    "sphere-identical-intersection": case(
        "intersection", lambda: js.sphere(1.0), lambda: js.sphere(1.0), 4 / 3 * PI, 1
    ),
    "cone-identical-difference": case(
        "difference", lambda: js.cone(1.0, 2.0), lambda: js.cone(1.0, 2.0), 0, 0
    ),
    "cone-identical-union": case(
        "union", lambda: js.cone(1.0, 2.0), lambda: js.cone(1.0, 2.0), 2 * PI / 3, 1
    ),
    "cone-identical-intersection": case(
        "intersection", lambda: js.cone(1.0, 2.0), lambda: js.cone(1.0, 2.0), 2 * PI / 3, 1
    ),
    # ---- coincident quadric surfaces: coaxial equal-radius cylinders
    "cylinder-minus-longer": case(
        "difference", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, -1.0, 3.0), 0, 0
    ),
    "cylinder-minus-middle": case(
        "difference", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, 0.5, 1.5), PI, 2
    ),
    "cylinder-minus-lower-half": case(
        "difference", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, 0.0, 1.0), PI, 1
    ),
    "cylinder-minus-lower-overshoot": case(
        "difference", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, -1.0, 1.0), PI, 1
    ),
    "overlapping-cylinders-union": case(
        "union", lambda: cyl(1.0, 0.0, 1.5), lambda: cyl(1.0, 1.0, 3.0), 3 * PI, 1
    ),
    "overlapping-cylinders-intersection": case(
        "intersection", lambda: cyl(1.0, 0.0, 1.5), lambda: cyl(1.0, 1.0, 3.0), 0.5 * PI, 1
    ),
    "cylinder-minus-half-of-itself": lambda s: (
        js.difference(
            sc(cyl(1.0, 0.0, 2.0), s),
            js.intersection(
                sc(cyl(1.0, 0.0, 2.0), s), sc(js.cuboid(3.0, 3.0, 3.0).translate(0.0, -1.5, -0.5), s)
            ),
        ),
        PI,
        1,
    ),
    # ---- tangent contact along a line
    "cylinder-in-cylinder-difference": case(
        "difference", lambda: cyl(2.0, 0.0, 2.0), lambda: cyl(1.0, -0.5, 2.5, (0.0, 1.0)), 6 * PI, 1
    ),
    "cylinder-in-cylinder-intersection": case(
        "intersection", lambda: cyl(2.0, 0.0, 2.0), lambda: cyl(1.0, -0.5, 2.5, (0.0, 1.0)), 2 * PI, 1
    ),
    "cylinder-in-cylinder-union": case(
        "union", lambda: cyl(2.0, 0.0, 2.0), lambda: cyl(1.0, -0.5, 2.5, (0.0, 1.0)), 9 * PI, 1
    ),
    "cylinders-external-union": case(
        "union", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, 0.0, 2.0, (2.0, 0.0)), 4 * PI, 2
    ),
    "cylinders-external-intersection": case(
        "intersection", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, 0.0, 2.0, (2.0, 0.0)), 0, 0
    ),
    "cylinders-external-difference": case(
        "difference", lambda: cyl(1.0, 0.0, 2.0), lambda: cyl(1.0, 0.0, 2.0, (2.0, 0.0)), 2 * PI, 1
    ),
    "cylinder-tangent-to-box-face-difference": case(
        "difference",
        lambda: js.cuboid(4.0, 6.0, 4.0).translate(-1.0, -3.0, -1.0),
        lambda: cyl(1.0, 0.0, 2.0),
        96 - 2 * PI,
        1,
    ),
    "sphere-on-cap-union": case(
        "union", lambda: cyl(1.0, 0.0, 2.0), lambda: js.sphere(1.0).translate(0.0, 0.0, 3.0), 2 * PI + 4 / 3 * PI, 2
    ),
    "cylinder-tangent-to-box-face-union": case(
        "union",
        lambda: js.cuboid(2.0, 6.0, 4.0).translate(-3.0, -3.0, -1.0),
        lambda: cyl(1.0, 0.0, 2.0),
        48 + 2 * PI,
        2,
    ),
    "cylinder-tangent-to-box-face-intersection": case(
        "intersection",
        lambda: js.cuboid(2.0, 6.0, 4.0).translate(-3.0, -3.0, -1.0),
        lambda: cyl(1.0, 0.0, 2.0),
        0,
        0,
    ),
    # ---- controls that already work
    "control-cubes-stacked-union": case(
        "union",
        lambda: js.cuboid(2.0, 2.0, 1.0),
        lambda: js.cuboid(2.0, 2.0, 1.0).translate(0.0, 0.0, 1.0),
        8,
        1,
    ),
    "control-cubes-partial-overlap-union": case(
        "union",
        lambda: js.cuboid(2.0, 2.0, 1.0),
        lambda: js.cuboid(2.0, 2.0, 1.0).translate(1.0, 0.0, 1.0),
        8,
        1,
    ),
    "control-cubes-stacked-difference": case(
        "difference",
        lambda: js.cuboid(2.0, 2.0, 1.0),
        lambda: js.cuboid(2.0, 2.0, 1.0).translate(0.0, 0.0, 1.0),
        4,
        1,
    ),
    "control-spheres-tangent-union": case(
        "union", lambda: js.sphere(1.0), lambda: js.sphere(1.0).translate(2.0, 0.0, 0.0), 8 / 3 * PI, 2
    ),
    "control-sphere-in-sphere-tangent-difference": case(
        "difference",
        lambda: js.sphere(2.0),
        lambda: js.sphere(1.0).translate(1.0, 0.0, 0.0),
        4 / 3 * PI * 7,
        1,
    ),
}

# Root causes (see notes/run-status.md, "Coincident faces, Step 1").
_PARTIAL_CURVED = (
    "ValueError: boolean: coplanar faces with curved outlines that overlap only partly are not "
    "implemented (neither outline contains the other: needs curved outline algebra)"
)
_PINCHED = (
    "RuntimeError: face loops 0 and 1 intersect: an internally tangent cylinder pinches a cap "
    "face (its hole touches the outer loop at one point) and the difference is a solid "
    "that touches itself along the contact line; neither is representable (non-manifold)"
)
KNOWN: dict = {
    "boss-overhanging-union": _PARTIAL_CURVED,
    "stacked-stadiums-shifted-union": _PARTIAL_CURVED,
    "cylinder-in-cylinder-difference": _PINCHED,
    "cylinder-in-cylinder-union": _PINCHED,
}


SCALES = (1.0, 1e-3, 1e3)


def _params():
    out = []
    for name in CASES:
        for s in SCALES:
            marks = []
            reason = KNOWN.get(name) or KNOWN_SCALED.get((name, s))
            if reason:
                marks.append(pytest.mark.xfail(reason=reason, strict=False))
            out.append(pytest.param(name, s, marks=marks, id=name if s == 1.0 else f"{name}-{s:g}"))
    return out


# (case, scale) -> reason, for scaled variants that fail although the unit-scale case passes.
KNOWN_SCALED: dict = {}


@pytest.mark.parametrize("name,s", _params())
def test_coincident(name, s):
    node, volume, solids = CASES[name](s)
    if solids == 0:
        assert node.num_solids() == 0
        with pytest.raises(RuntimeError):
            node.mesh()
        return
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == solids
    assert mesh.volume() / s**3 == pytest.approx(volume, rel=0.01)


# --------------------------------------------------------- end to end

FONT = "tests/data/DejaVuSans.ttf"


@pytest.mark.parametrize("s", [1.0, 1e-3, 1e3])
def test_plate_with_boss_and_a_hole_through_both(s):
    """A boss on a plate, then a coaxial hole through the boss and the plate."""
    plate_ = sc(plate(), s)
    boss = sc(cyl(0.5, 1.0, 1.6, (0.3, 0.2)), s)
    hole = sc(cyl(0.2, -0.5, 2.1, (0.3, 0.2)), s)
    result = js.difference(js.union(plate_, boss), hole)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    expected = 16 + PI * 0.25 * 0.6 - PI * 0.04 * 1.6
    assert mesh.volume() / s**3 == pytest.approx(expected, rel=0.01)


@pytest.mark.parametrize("s", [1.0, 1e-3, 1e3])
def test_boss_on_a_boss_and_a_label_on_the_top(s):
    """A cube with a cylindrical boss; a label engraved into the boss top."""
    from jefscad import dice

    body = sc(js.cuboid(4.0, 4.0, 2.0).translate(-2.0, -2.0, 0.0), s)
    boss = sc(cyl(1.0, 2.0, 2.8, (0.0, 0.0)), s)
    node = js.union(body, boss)
    top = next(
        f
        for f in node.faces()
        if all(abs(a - b) < 1e-9 for a, b in zip(f["normal"], (0.0, 0.0, 1.0)))
        and abs(f["center"][2] - 2.8 * s) < 1e-6 * s
    )
    label = js.font_text(FONT, "A", target_size=1.0 * s, margin=0.1)
    depth = 0.2 * s
    result = dice.engrave_on_face(node, top, label, depth=depth)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    base = 4.0 * 4.0 * 2.0 + PI * 0.8
    assert (node.mesh().volume() - mesh.volume()) / s**3 == pytest.approx(
        label.area() / s**2 * 0.2, rel=0.03
    )
    assert node.mesh().volume() / s**3 == pytest.approx(base, rel=0.01)
