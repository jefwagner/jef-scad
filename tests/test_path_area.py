"""Signed area of closed paths, segment type by segment type.

Lines and quadratic Béziers integrate exactly. The cubic case is a confirmed
bug (``notes/state-2026-12.md``, item 5): wrong magnitude and wrong sign, so a
path with cubic segments (``cubic_to``, CFF/OpenType outlines) can get the
wrong winding. Marked ``xfail(strict=True)`` so a fix shows up as a failure to
unmark.
"""

import pytest

import jefscad as js

REPORT = "notes/state-2026-12.md, item 5"
_CUBIC = f"Curve2::signed_area is wrong for cubic Béziers ({REPORT})"


def test_triangle_area_is_exact():
    tri = js.Path2D().start_contour(0.0, 0.0).line_to(3.0, 0.0).line_to(0.0, 2.0).close()
    assert tri.area() == pytest.approx(3.0, rel=1e-12)


def test_quadratic_area_is_exact():
    # (3, 0) -> (0, 0) over the control (1.5, 2), closed by the base line:
    # a parabolic segment of base 3 and height 1, area 2/3 * 3 * 1.
    quad = js.Path2D().start_contour(3.0, 0.0).quad_to(1.5, 2.0, 0.0, 0.0).close()
    assert quad.area() == pytest.approx(2.0, rel=1e-12)


# (0, 0) -> (3, 0) over the controls (0, 2) and (3, 2), closed by the base line.
# x(t) = 9t^2 - 6t^3, y(t) = 6t(1 - t): the enclosed area is
# integral of y dx = 108 * integral t^2 (1 - t)^2 dt = 108 / 30 = 3.6.


@pytest.mark.xfail(strict=True, reason=_CUBIC)
def test_clockwise_cubic_area_is_exact():
    cw = js.Path2D().start_contour(0.0, 0.0).cubic_to(0.0, 2.0, 3.0, 2.0, 3.0, 0.0).close()
    assert cw.area() == pytest.approx(-3.6, rel=1e-12)


@pytest.mark.xfail(strict=True, reason=_CUBIC)
def test_counter_clockwise_cubic_area_is_exact():
    ccw = js.Path2D().start_contour(3.0, 0.0).cubic_to(3.0, 2.0, 0.0, 2.0, 0.0, 0.0).close()
    assert ccw.area() == pytest.approx(3.6, rel=1e-12)
