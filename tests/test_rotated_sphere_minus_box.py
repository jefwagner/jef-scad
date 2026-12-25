"""A sphere minus a box, both built in the same rotated frame.

The box's faces lie in the sphere's seam and equator planes. Rotated
together, they still do, up to roundoff, and the structured-patch mesher used
to index past the end of a side column that was sampled differently from the
other side: a panic at ``src/mesher.rs:765`` (``notes/state-2026-12.md``
item 1d, bug 1). Unrotated, the same part always meshed.
"""

import math

import pytest

import jef_scad as js

# The box covers the first octant of the sphere: 7/8 of the ball is left.
EXPECTED = 7 / 8 * 4 / 3 * math.pi


@pytest.mark.parametrize("angle", [0.7, 0.3, 2.0])
def test_sphere_minus_box_in_a_rotated_frame(angle):
    part = js.difference(js.sphere(1.0).rotate_z(angle), js.cuboid(2, 2, 2).rotate_z(angle))
    mesh = part.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert mesh.volume() == pytest.approx(EXPECTED, rel=1e-2)
