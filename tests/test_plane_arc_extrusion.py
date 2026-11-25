"""Plane-bounded tools against arc-profile extrusions, and the reverse.

Solids are extrusions of profiles with circular-arc segments: a stadium (two
straight sides and two semicircular ends), a D (a semicircle closed by a
chord) and a ring (an arc-bounded outer circle with an arc-bounded hole). Each
case subtracts a (possibly rotated) box. The expected volume is the midpoint
integral of the exact indicator functions over the solid's bounding box, so it
does not depend on the mesher; the mesh must agree within 1%, be watertight and
manifold, and have the expected solid count.

The second half uses an arc-profile extrusion as the *tool* in a cuboid (a slot
with round ends, a D-shaped hole, a boss) and a label engraved into a D solid.
Every case also runs with all lengths multiplied by 1e-3 and 1e3.
"""

import functools
import math

import numpy as np
import pytest

import jefscad as js
from test_plane_curved import BIG, box, half_space, tool_indicator, tool_node

PI = math.pi
TILT = math.radians(30.0)
STEEP = math.radians(60.0)

# ------------------------------------------------------------------ solids


def stadium_path(length=2.0, r=0.5):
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


def d_path(r=1.0):
    return js.Path2D().start_contour(0, -r).arc_to(0, 0, r, -PI / 2, PI / 2).close().finish()


def ring_path(outer=2.0, inner=1.0):
    return (
        js.Path2D()
        .start_contour(outer, 0)
        .arc_to(0, 0, outer, 0, PI)
        .arc_to(0, 0, outer, PI, 2 * PI)
        .close()
        .start_contour(inner, 0)
        .arc_to(0, 0, inner, 2 * PI, PI)
        .arc_to(0, 0, inner, PI, 0)
        .close()
        .finish()
    )


def rounded_rect_path(w=1.6, h=1.0, r=0.3):
    """A w x h rectangle with corner radius r, lower left corner at the origin."""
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


RR_AREA = 1.6 * 1.0 - (4 - PI) * 0.3 * 0.3

L, R, H = 2.0, 0.5, 1.0  # stadium: straight length, end radius, height


def solid_node(kind):
    if kind == "stadium":
        return js.extrude(stadium_path(L, R), H)
    if kind == "d":
        return js.extrude(d_path(1.0), 1.0)
    if kind == "ring":
        return js.extrude(ring_path(2.0, 1.0), 1.0)
    raise ValueError(kind)


def solid_indicator(kind, x, y, z):
    if kind == "stadium":
        inside = (
            ((x >= 0) & (x <= L) & (np.abs(y) <= R))
            | ((x < 0) & (x * x + y * y <= R * R))
            | ((x > L) & ((x - L) ** 2 + y * y <= R * R))
        )
        return inside & (z >= 0) & (z <= H)
    if kind == "d":
        return (x >= 0) & (x * x + y * y <= 1.0) & (z >= 0) & (z <= 1.0)
    if kind == "ring":
        r2 = x * x + y * y
        return (r2 <= 4.0) & (r2 >= 1.0) & (z >= 0) & (z <= 1.0)
    raise ValueError(kind)


SOLID_BOX = {
    "stadium": ((-R, L + R), (-R, R), (0, H)),
    "d": ((0, 1), (-1, 1), (0, 1)),
    "ring": ((-2, 2), (-2, 2), (0, 1)),
}


def expected_volume(kind, tool, n=170):
    (x0, x1), (y0, y1), (z0, z1) = SOLID_BOX[kind]
    xs = x0 + (np.arange(n) + 0.5) * (x1 - x0) / n
    ys = y0 + (np.arange(n) + 0.5) * (y1 - y0) / n
    zs = z0 + (np.arange(n) + 0.5) * (z1 - z0) / n
    X, Y = np.meshgrid(xs, ys, indexing="ij")
    cell = (x1 - x0) * (y1 - y0) * (z1 - z0) / n**3
    total = 0
    for z in zs:
        Z = np.full_like(X, z)
        keep = solid_indicator(kind, X, Y, Z) & ~tool_indicator(tool, X, Y, Z)
        total += int(keep.sum())
    return total * cell


# ------------------------------------------------------------------- cases
# name -> (solid, tool, expected solid count). Tools are boxes from
# test_plane_curved (``box``/``half_space``); the stadium spans x in [-0.5, 2.5],
# its straight sides end at x = 0 and x = 2, the semicircles are centred there.

CASES = {
    # ---- stadium
    "stad-straight-side": ("stadium", box((0.5, 1.0, 1.0), (1.0, 0.3 + 1.0, 0.5)), 1),
    "stad-through-slab": ("stadium", box((0.2, 2.0, 2.0), (1.0, 0.0, 0.5)), 2),
    "stad-round-end-right": ("stadium", box((0.9, 2.0, 2.0), (2.2 + 0.9, 0.0, 0.5)), 1),
    "stad-round-end-left": ("stadium", box((0.9, 2.0, 2.0), (0.2 - 0.9, 0.0, 0.5)), 1),
    "stad-across-the-join": ("stadium", box((1.0, 2.0, 2.0), (1.7 + 1.0, 0.0, 0.5)), 1),
    "stad-top-cut": ("stadium", half_space((0, 0, 0.5)), 1),
    "stad-cap-corner-end": ("stadium", box((1.0, 2.0, 0.5), (2.2 + 1.0, 0.0, 1.0)), 1),
    "stad-cap-corner-join": ("stadium", box((1.0, 2.0, 0.5), (1.8 + 1.0, 0.0, 1.0)), 1),
    "stad-tilted": ("stadium", half_space((1.0, 0, 0.5), TILT), 1),
    "stad-steep-crosses-caps": ("stadium", half_space((1.2, 0, 0.5), STEEP), 1),
    "stad-tilted-through-end": ("stadium", half_space((2.0, 0, 0.5), TILT), 1),
    "stad-pocket-in-end": ("stadium", box((0.1, 0.1, 0.2), (2.2, 0.0, 0.5)), 1),
    "stad-pocket-straight": ("stadium", box((0.25, 0.2, 0.2), (0.9, 0.0, 0.5)), 1),
    "stad-tangent-side": ("stadium", box((0.5, 1.0, 1.0), (1.0, 0.5 + 1.0, 0.5)), 1),
    # ---- D shape (arc end, straight back)
    "d-chord-side": ("d", box((0.5, 2.0, 2.0), (-0.5 + 0.2, 0.0, 0.5)), 1),
    "d-round-side": ("d", box((0.5, 2.0, 2.0), (0.7 + 0.5, 0.0, 0.5)), 1),
    "d-across-the-corner": ("d", box((1.0, 1.0, 1.0), (0.0, 1.0 - 0.1, 0.5)), 1),
    "d-oblique": ("d", half_space((0.5, 0, 0.5), TILT), 1),
    # ---- ring (outer arcs, hole arcs swept the other way)
    "ring-through-slab": ("ring", box((0.2, 3.0, 3.0), (0.0, 0.0, 0.5)), 2),
    "ring-half": ("ring", box((3.0, 1.5, 3.0), (0.0, 0.3 - 1.5, 0.5)), 1),
    "ring-top-cut": ("ring", half_space((0, 0, 0.5)), 1),
    "ring-pocket-in-wall": ("ring", box((0.2, 0.2, 0.2), (1.5, 0.0, 0.5)), 1),
}

# case -> reason (the observed error / diagnosis) for cases that still fail.
KNOWN_FAILURES: dict = {}


@functools.lru_cache(maxsize=None)
def reference_volume(name):
    kind, tool, _ = CASES[name]
    return expected_volume(kind, tool)


def _params(table, extra=()):
    out = []
    for name in table:
        for s in extra or (1.0,):
            marks = []
            key = name if s == 1.0 else (name, s)
            if key in KNOWN_FAILURES:
                marks.append(pytest.mark.xfail(reason=KNOWN_FAILURES[key], strict=False))
            out.append(pytest.param(name, s, marks=marks, id=name if s == 1.0 else f"{name}-{s:g}"))
    return out


def _check(result, expected, solids, s=1.0):
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == solids
    assert mesh.volume() / s**3 == pytest.approx(expected, rel=0.01)


@pytest.mark.parametrize("name,s", _params(CASES, extra=(1.0, 1e-3, 1e3)))
def test_plane_tool_on_arc_extrusion(name, s):
    kind, tool, solids = CASES[name]
    result = js.difference(solid_node(kind).scale(s, s, s), tool_node(tool).scale(s, s, s))
    _check(result, reference_volume(name), solids, s)


# ----------------------------------------------- arc extrusions as tools

PLATE = (4.0, 3.0, 1.0)  # cuboid x in [-1, 3], y in [-1.5, 1.5], z in [0, 1]
STAD_AREA = 2 * L * R + PI * R * R
D_AREA = PI / 2
PLATE_VOLUME = PLATE[0] * PLATE[1] * PLATE[2]


def tool_case(name, s):
    """The case's expression with every operand scaled by ``s``; returns
    ``(node, expected volume at s = 1, expected solid count)``."""

    def sc(node):
        return node.scale(s, s, s)

    plate = sc(js.cuboid(*PLATE).translate(-1.0, -1.5, 0.0))

    def tool(path, z0, z1, dx=0.0, turn=0.0, dy=0.0):
        node = js.extrude(path, z1 - z0)
        if turn:
            node = node.rotate_z(turn)
        return sc(node.translate(dx, dy, z0))

    stad = stadium_path(L, R)
    return {
        "slot-through": (
            js.difference(plate, tool(stad, -0.5, 1.5)),
            PLATE_VOLUME - STAD_AREA * 1.0,
            1,
        ),
        "slot-blind": (
            js.difference(plate, tool(stad, 0.4, 1.5)),
            PLATE_VOLUME - STAD_AREA * 0.6,
            1,
        ),
        "slot-flush-top": (
            js.difference(plate, tool(stad, 0.4, 1.0)),
            PLATE_VOLUME - STAD_AREA * 0.6,
            1,
        ),
        "d-hole-through": (
            js.difference(plate, tool(d_path(1.0), -0.5, 1.5)),
            PLATE_VOLUME - D_AREA * 1.0,
            1,
        ),
        "d-hole-at-edge": (
            js.difference(plate, tool(d_path(1.0), -0.5, 1.5, dx=-1.0)),
            # the D's chord lies on the plate's x = -1 face: the half disc is
            # cut out of the plate edge
            PLATE_VOLUME - D_AREA * 1.0,
            1,
        ),
        "boss-on-top": (
            js.union(plate, tool(stad, 1.0, 1.6)),
            PLATE_VOLUME + STAD_AREA * 0.6,
            1,
        ),
        "boss-overlapping": (
            js.union(plate, tool(stad, 0.6, 1.6)),
            PLATE_VOLUME + STAD_AREA * 0.6,
            1,
        ),
        "roundrect-pocket": (
            js.difference(plate, tool(rounded_rect_path(), 0.4, 1.5, dx=0.2, dy=-0.5)),
            PLATE_VOLUME - RR_AREA * 0.6,
            1,
        ),
        "roundrect-boss-overlapping": (
            js.union(plate, tool(rounded_rect_path(), 0.6, 1.6, dx=0.2, dy=-0.5)),
            PLATE_VOLUME + RR_AREA * 0.6,
            1,
        ),
        "slot-turned-25-degrees": (
            js.difference(plate, tool(stad, -0.5, 1.5, turn=math.radians(25))),
            PLATE_VOLUME - STAD_AREA * 1.0,
            1,
        ),
        "stadium-intersect-plate": (
            js.intersection(sc(js.cuboid(*PLATE).translate(-0.2, -1.5, 0.0)), tool(stad, 0.2, 0.8)),
            # plate x in [-0.2, 3.8]: the stadium without the end cap beyond x < -0.2
            # (a circular segment of height 0.3: r^2 acos(d/r) - d sqrt(r^2 - d^2))
            (STAD_AREA - (R * R * math.acos(0.2 / R) - 0.2 * math.sqrt(R * R - 0.04))) * 0.6,
            1,
        ),
    }[name]


TOOL_NAMES = [
    "slot-through",
    "slot-blind",
    "slot-flush-top",
    "d-hole-through",
    "d-hole-at-edge",
    "boss-on-top",
    "boss-overlapping",
    "roundrect-pocket",
    "roundrect-boss-overlapping",
    "slot-turned-25-degrees",
    "stadium-intersect-plate",
]
_COINCIDENT_CURVED = (
    "ValueError: boolean: coincident faces in union/intersection are not implemented: the "
    "boss base is coplanar with the plate top and its outline is curved; the coplanar-group "
    "pass (spec 7.3) handles straight outlines only (same cause as probe cylinders-stacked-union)"
)
TOOL_KNOWN_FAILURES: dict = {
    ("boss-on-top", 1.0): _COINCIDENT_CURVED,
    ("boss-on-top", 1e-3): _COINCIDENT_CURVED,
    ("boss-on-top", 1e3): _COINCIDENT_CURVED,
    ("d-hole-at-edge", 1e-3): (
        "RuntimeError: face loop has a zero-length edge: the tool's chord wall is flush with "
        "the plate side and its arc ends lie on the plate edge; a sliver cut arc survives the "
        "absolute 1e-12 zero-length test at this scale (passes at 1 and 1e3)"
    ),
}


def _tool_params():
    out = []
    for name in TOOL_NAMES:
        for s in (1.0, 1e-3, 1e3):
            marks = []
            if (name, s) in TOOL_KNOWN_FAILURES:
                marks.append(pytest.mark.xfail(reason=TOOL_KNOWN_FAILURES[(name, s)], strict=False))
            out.append(pytest.param(name, s, marks=marks, id=f"{name}-{s:g}"))
    return out


@pytest.mark.parametrize("name,s", _tool_params())
def test_arc_extrusion_as_tool(name, s):
    node, expected, solids = tool_case(name, s)
    _check(node, expected, solids, s)


# -------------------------------------------------------- end to end

FONT = "tests/data/DejaVuSans.ttf"


@pytest.mark.parametrize("s", [1.0, 1e-3, 1e3])
def test_label_engraved_into_the_flat_face_of_a_d_solid(s):
    """A text label engraved into the chord face of a D-profile solid."""
    from jefscad import dice

    base = js.extrude(d_path(1.0), 1.0)
    face = next(f for f in base.faces() if all(abs(a - b) < 1e-9 for a, b in zip(f["normal"], (-1.0, 0.0, 0.0))))
    label = js.font_text(FONT, "A", target_size=0.5, margin=0.1)
    depth = 0.1
    result = dice.engrave_on_face(base, face, label, depth=depth)
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    assert base.mesh().volume() - mesh.volume() == pytest.approx(label.area() * depth, rel=0.02)
