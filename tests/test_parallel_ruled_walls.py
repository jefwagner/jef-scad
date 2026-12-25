"""Booleans between parallel extrusions with curved walls.

Two walls swept along the same direction meet only in rulings through the
crossings of their cross-sections (``spec/boolean-ops.md`` §3.2, "Parallel
ruled walls"). These cases cross a parabolic wall (a quadratic profile, and the
same parabola as a degree-elevated cubic) with:

- planes parallel to the extrusion direction (a box's side faces), S-PL-EXP;
- line walls and another parabolic wall (a second dome), S-EX-EX;
- a cylinder and a circular arc wall, S-EX-CY and S-EX-EX (arc).

Operand A is extruded over z in [0, 1]; operand B over [-0.5, 1.5], so no caps
are coplanar and every volume is an area times a height. The areas are exact
(parabola) or integrated numerically per x (a disc against the parabola), at
scales 1e-3, 1 and 1e3. Before this, each case was "boolean: plane parallel to
extrusion direction" or "boolean: unsupported surface pair".
"""

import math

import numpy as np
import pytest

import jef_scad as js

FONT = "tests/data/DejaVuSans.ttf"
SCALES = [1e-3, 1.0, 1e3]
DOME_AREA = 4.0 / 3.0  # the region 0 <= y <= 1 - x^2


def _dome(k, dx=0.0, dy=0.0, cubic=False):
    """y <= 1 - (x - dx)^2 + dy over y >= dy, scaled by k."""
    p = js.Path2D().start_contour(k * (dx - 1), k * dy).line_to(k * (dx + 1), k * dy)
    if cubic:
        # The parabola's exact degree elevation.
        p = p.cubic_to(
            k * (dx + 1 / 3), k * (dy + 4 / 3), k * (dx - 1 / 3), k * (dy + 4 / 3), k * (dx - 1), k * dy
        )
    else:
        p = p.quad_to(k * dx, k * (dy + 2), k * (dx - 1), k * dy)
    return p.close()


def _circle(k, cx, cy, r):
    return (
        js.Path2D()
        .start_contour(k * (cx + r), k * cy)
        .arc_to(k * cx, k * cy, k * r, 0.0, math.pi)
        .arc_to(k * cx, k * cy, k * r, math.pi, 2 * math.pi)
        .close()
    )


def _a(k, cubic=False):
    return js.extrude(_dome(k, cubic=cubic), k * 1.0)


def _tall(k, node):
    return node.translate(0.0, 0.0, -0.5 * k)


def _parabola_parabola_area():
    # Dome A and dome B = A shifted by (0.5, -0.25): tops cross at x = 0.5.
    x0 = 0.5 - math.sqrt(0.75)
    left = 0.75 * (0.5 - x0) - (0.5 - x0) ** 3 / 3  # int_{x0}^{0.5} 0.75 - (x - .5)^2
    right = 0.5 - (1 - 0.125) / 3  # int_{0.5}^{1} 1 - x^2
    return left + right


def _disc_dome_area(cx, cy, r):
    x = np.linspace(cx - r, cx + r, 400001)
    s = np.sqrt(np.clip(r * r - (x - cx) ** 2, 0.0, None))
    top = np.where(np.abs(x) <= 1.0, 1.0 - x * x, -np.inf)
    overlap = np.clip(np.minimum(top, cy + s) - np.maximum(0.0, cy - s), 0.0, None)
    return float(np.trapezoid(overlap, x))


# name -> (B builder at scale k (2D profile extruded over [-0.5, 1.5]), B's area,
#          the area of A ∩ B, A is cubic)
CASES = {
    # S-PL-EXP: the box's side planes x = 0 and y = 0.5 are parallel to z and
    # cross the parabolic wall.
    "dome-box": (
        lambda k: js.cuboid(2 * k, 1.5 * k, 2 * k).translate(0.0, -1.0 * k, 0.0),
        3.0,
        0.5 * math.sqrt(0.5) + (2 / 3 - (math.sqrt(0.5) - math.sqrt(0.5) ** 3 / 3)),
        False,
    ),
    # S-EX-EX: parabolic wall against parabolic wall and against line walls.
    "dome-dome": (
        lambda k: js.extrude(_dome(k, 0.5, -0.25), 2 * k),
        DOME_AREA,
        _parabola_parabola_area(),
        False,
    ),
    "cubic-dome-dome": (
        lambda k: js.extrude(_dome(k, 0.5, -0.25, cubic=True), 2 * k),
        DOME_AREA,
        _parabola_parabola_area(),
        True,
    ),
    # Parabolic wall against a cylinder (S-EX-CY, parallel axes).
    "dome-cylinder": (
        lambda k: js.cylinder(0.5 * k, 2 * k).translate(0.0, 1.0 * k, 0.0),
        math.pi * 0.25,
        _disc_dome_area(0.0, 1.0, 0.5),
        False,
    ),
    # Parabolic wall against a circular arc wall (two arcs).
    "dome-arc-wall": (
        lambda k: js.extrude(_circle(k, 0.8, 0.5, 0.4), 2 * k),
        math.pi * 0.16,
        _disc_dome_area(0.8, 0.5, 0.4),
        False,
    ),
}

OPS = {
    "difference": (js.difference, lambda a, b, i: a - i),
    "union": (js.union, lambda a, b, i: a + 2 * b - i),
    "intersection": (js.intersection, lambda a, b, i: i),
}


@pytest.mark.parametrize("scale", SCALES)
@pytest.mark.parametrize("op", list(OPS))
@pytest.mark.parametrize("case", list(CASES))
def test_parallel_curved_walls(case, op, scale):
    build_b, b_area, i_area, cubic = CASES[case]
    fn, volume = OPS[op]
    k = scale
    result = fn(_a(k, cubic), _tall(k, build_b(k)))
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    expected = volume(DOME_AREA, b_area, i_area) * k**3
    assert mesh.volume() == pytest.approx(expected, rel=1e-2)


@pytest.mark.parametrize("scale", SCALES)
@pytest.mark.parametrize("label", ["10", "60", "00", "69"])
def test_union_of_two_glyph_tools(label, scale):
    """The dice case: two glyphs' tools, disjoint, with overlapping boxes."""
    path = js.font_text(FONT, label, target_size=scale, margin=0.15)
    depth = 0.1 * scale
    parts = path.components()
    assert len(parts) == 2
    union = js.union(*[js.extrude(p, depth) for p in parts])
    mesh = union.mesh()
    assert mesh.is_watertight() and mesh.is_manifold()
    assert union.num_solids() == 2
    assert mesh.volume() == pytest.approx(path.area() * depth, rel=1e-2)
