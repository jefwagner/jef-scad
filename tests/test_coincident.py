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
        "difference", lambda: cyl(2.0, 0.0, 2.0), lambda: cyl(1.0, -0.5, 2.5, (1.0, 0.0)), 6 * PI, 1
    ),
    "cylinder-in-cylinder-intersection": case(
        "intersection", lambda: cyl(2.0, 0.0, 2.0), lambda: cyl(1.0, -0.5, 2.5, (1.0, 0.0)), 2 * PI, 1
    ),
    "cylinder-in-cylinder-union": case(
        "union", lambda: cyl(2.0, 0.0, 2.0), lambda: cyl(1.0, -0.5, 2.5, (1.0, 0.0)), 9 * PI, 1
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
_TOUCH_UNION = (
    "ValueError: boolean: coincident faces in union/intersection are not implemented "
    "(touching coplanar faces with a curved outline; the coplanar-group pass handles "
    "straight outlines only). Step 2"
)
_TOUCH_DIFF = (
    "RuntimeError: classification sample lies on the other solid's boundary (touching "
    "coplanar curved-outline faces in a difference: the sample lies on the contact face). Step 2"
)
_COQUAD = (
    "RuntimeError: classification sample lies on the other solid's boundary (the two "
    "operands share a quadric surface; every sample of the shared face is on the other "
    "boundary). Step 3"
)
_PARTIAL = (
    "RuntimeError: edge has two Reverse coedges (straight outlines that overlap only "
    "partly in a union: the coplanar-group pass does not resolve the partial overlap). Step 2"
)
_OPEN_COAXIAL = (
    "RuntimeError: open result: edge with 1 coedge (coaxial equal-radius cylinders with "
    "overlapping axial ranges: the shared lateral surface is cut by the other's cap circles "
    "but the seam/overlap is not merged). Step 3"
)
_TANGENT = (
    "RuntimeError: open or unclassified result at a tangent contact line (the surfaces "
    "touch along a line; no cut, samples on the contact). Step 4"
)
KNOWN: dict = {
    "boss-union": _TOUCH_UNION,
    "boss-intersection": _TOUCH_UNION,
    "boss-difference": _TOUCH_DIFF,
    "boss-overhanging-union": (
        "RuntimeError: open result: edge with 1 coedge (boss base partly outside the plate "
        "top; partial curved overlap of coplanar faces). Step 2"
    ),
    "boss-below-union": _TOUCH_UNION,
    "stadium-boss-union": _TOUCH_UNION,
    "stadium-boss-intersection": _TOUCH_UNION,
    "stacked-equal-cylinders-union": _TOUCH_UNION,
    "stacked-equal-cylinders-intersection": _TOUCH_UNION,
    "stacked-equal-cylinders-difference": _TOUCH_DIFF,
    "stacked-smaller-cylinder-union": _TOUCH_UNION,
    "stacked-larger-cylinder-union": _TOUCH_UNION,
    "stacked-stadiums-shifted-union": _TOUCH_UNION,
    "stacked-stadiums-shifted-intersection": _TOUCH_UNION,
    "round-rect-boss-union": _TOUCH_UNION,
    "cylinder-identical-difference": _COQUAD,
    "cylinder-identical-union": _COQUAD,
    "cylinder-identical-intersection": _COQUAD,
    "sphere-identical-difference": _COQUAD,
    "sphere-identical-union": _COQUAD,
    "sphere-identical-intersection": _COQUAD,
    "cone-identical-difference": _COQUAD,
    "cone-identical-union": _COQUAD,
    "cone-identical-intersection": _COQUAD,
    "cylinder-minus-longer": _COQUAD,
    "cylinder-minus-middle": _COQUAD,
    "cylinder-minus-lower-half": _COQUAD,
    "cylinder-minus-lower-overshoot": _COQUAD,
    "overlapping-cylinders-union": _OPEN_COAXIAL,
    "overlapping-cylinders-intersection": _OPEN_COAXIAL,
    "cylinder-minus-half-of-itself": _COQUAD,
    "cylinder-in-cylinder-difference": _TANGENT,
    "cylinder-in-cylinder-intersection": _TANGENT,
    "cylinder-in-cylinder-union": _TANGENT,
    "cylinders-external-union": _TANGENT,
    "cylinder-tangent-to-box-face-difference": _TANGENT,
    "control-cubes-partial-overlap-union": _PARTIAL,
}


def _params():
    out = []
    for name in CASES:
        marks = []
        if name in KNOWN:
            marks.append(pytest.mark.xfail(reason=KNOWN[name], strict=False))
        out.append(pytest.param(name, marks=marks, id=name))
    return out


@pytest.mark.parametrize("name", _params())
def test_coincident(name):
    node, volume, solids = CASES[name](1.0)
    if solids == 0:
        assert node.num_solids() == 0
        with pytest.raises(RuntimeError):
            node.mesh()
        return
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == solids
    assert mesh.volume() == pytest.approx(volume, rel=0.01)
