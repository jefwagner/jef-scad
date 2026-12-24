"""Angles are radians at every public boundary (goal 2026-12-14, decision 3).

The quality metric is checked against a triangle with known angles: a right
prism over the 3-4-5 triangle, 4 high. Its caps have angles atan(3/4),
atan(4/3) and π/2; its walls are 3×4, 4×4 and 5×4 rectangles whose diagonal
halves have smallest angles atan(3/4), π/4 and atan(4/5). So the mesh's
smallest angle is atan(3/4) and its largest π/2, exactly.
"""

import math

import pytest

import jef_scad as js


def prism_345():
    p = js.Path2D().start_contour(0, 0).line_to(4, 0).line_to(0, 3).close()
    return js.extrude(p, 4.0)


def test_quality_reports_radians_on_a_known_triangle():
    q = prism_345().mesh().quality()
    assert q["min_angle"] == pytest.approx(math.atan(3 / 4), rel=1e-12)
    assert q["max_angle"] == pytest.approx(math.pi / 2, rel=1e-12)
    assert "min_angle_deg" not in q
    assert "max_angle_deg" not in q


def test_refine_takes_min_angle_in_radians():
    # A bound just below atan(3/4) leaves the prism alone; just above it, the
    # 3-4-5 triangles are bad. Locked b-rep edges mean nothing can be inserted
    # on this all-boundary mesh, so "bad" shows up as remaining or rejected.
    ok = prism_345().mesh()
    stats = ok.refine(min_angle=math.atan(3 / 4) - 1e-6, max_radius_edge=1e9)
    assert stats["inserted"] == 0
    assert stats["remaining_bad"] == 0

    bad = prism_345().mesh()
    stats = bad.refine(min_angle=math.atan(3 / 4) + 1e-6, max_radius_edge=1e9)
    assert stats["remaining_bad"] + stats["rejected"] > 0


def test_refine_rejects_the_old_degree_keyword():
    with pytest.raises(TypeError):
        prism_345().mesh().refine(min_angle_deg=25.0)
