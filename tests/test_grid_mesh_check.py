"""Regression tests for the grid's mesh check (backlog G-8): one per cause fixed.

Each is a minimal case at three scales, meshed with ``mesh()``'s defaults and held to
the grid's mesh criterion (``notes/grid-2026-12.md``, "How a cell is judged"): watertight,
manifold and outward, with its volume near the closed form.
"""

import math

import pytest

import jef_scad as js

SCALES = [1e-3, 1.0, 1e3]


def check_mesh(node, expected, s):
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    volume = mesh.signed_volume()
    assert volume > 0.0
    assert volume == pytest.approx(expected * s**3, rel=1e-2)


def unit_box():
    return js.cuboid(1.0, 1.0, 1.0).translate(-0.5, -0.5, -0.5)


# Cause 1: a planar face's loop touches itself inside two of its edges. A cylinder of
# radius 0.5 stood on a unit box: its bottom circle is inscribed in the box's top
# square, so the square minus the disc is pinched at the four tangent points.
@pytest.mark.parametrize("s", SCALES, ids=lambda s: f"{s:g}")
@pytest.mark.parametrize("op", ["union", "a-b"])
def test_a_circle_inscribed_in_a_coplanar_square(op, s):
    box = unit_box().scale(s, s, s)
    cyl = js.cylinder(radius=0.5, height=1.0).translate(0.0, 0.0, 0.5).scale(s, s, s)
    if op == "union":
        node, expected = js.union(box, cyl), 1.0 + math.pi / 4.0
    else:
        node, expected = js.difference(box, cyl), 1.0
    assert node.num_solids() == 1
    check_mesh(node, expected, s)


def wavy():
    """A square whose sides are S-shaped cubics, of area 0.64 (the grid's ex-cubic)."""
    return (
        js.Path2D()
        .start_contour(-0.4, -0.4)
        .cubic_to(-0.1, -0.55, 0.1, -0.25, 0.4, -0.4)
        .cubic_to(0.55, -0.1, 0.25, 0.1, 0.4, 0.4)
        .cubic_to(0.1, 0.55, -0.1, 0.25, -0.4, 0.4)
        .cubic_to(-0.55, 0.1, -0.25, -0.1, -0.4, -0.4)
        .close()
        .finish()
    )


# Cause 2: an S-shaped cubic edge sampled as its chord. Its midpoint lies on the chord
# and its end tangents are parallel, so the sampler took it as straight. The top side
# bulges to y = 0.442 at x = 0.19; a cylinder of radius 0.13 at (0.19, 0.3) cuts the
# cap inside the true outline but across the chord (y = 0.4).
@pytest.mark.parametrize("s", SCALES, ids=lambda s: f"{s:g}")
@pytest.mark.parametrize("op", ["union", "a-b"])
def test_an_s_shaped_cubic_side_is_sampled(op, s):
    prism = js.extrude(wavy(), 1.0).translate(0.0, 0.0, -0.5).scale(s, s, s)
    cyl = js.cylinder(radius=0.13, height=1.0).translate(0.19, 0.3, 0.0).scale(s, s, s)
    above = math.pi * 0.13**2 * 0.5
    if op == "union":
        node, expected = js.union(prism, cyl), 0.64 + above
    else:
        node, expected = js.difference(prism, cyl), 0.64 - above
    assert node.num_solids() == 1
    check_mesh(node, expected, s)


def stadium():
    """A 0.5 x 0.6 rectangle with half discs of radius 0.3 on its ends (the grid's ex-arc)."""
    return (
        js.Path2D()
        .start_contour(-0.25, -0.3)
        .line_to(0.25, -0.3)
        .arc_to(0.25, 0.0, 0.3, -math.pi / 2, math.pi / 2)
        .line_to(-0.25, 0.3)
        .arc_to(-0.25, 0.0, 0.3, math.pi / 2, 3 * math.pi / 2)
        .close()
        .finish()
    )


# Cause 3: a slit. A stadium prism stood on a cylinder's cap (wider than the cap, so its
# arcs cross the cap's circle): the sections along its flat walls' bottom edges end
# inside the cap and became inner loops that run along one edge and back. The cylinder
# minus the prism keeps its cap whole.
@pytest.mark.parametrize("s", SCALES, ids=lambda s: f"{s:g}")
def test_a_prism_stood_on_a_cap_leaves_no_slit(s):
    cyl = js.cylinder(radius=0.5, height=1.0).translate(0.0, 0.0, -0.5).scale(s, s, s)
    prism = js.extrude(stadium(), 1.0).translate(0.0, 0.0, 0.5).scale(s, s, s)
    node = js.difference(cyl, prism)
    assert node.num_solids() == 1
    check_mesh(node, math.pi / 4.0, s)
