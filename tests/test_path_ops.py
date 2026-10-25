"""Path2D value helpers: translate, scale, and append."""

import pytest

import jefscad as js


def square(lo=0.0, hi=10.0):
    return (
        js.Path2D()
        .start_contour(lo, lo)
        .line_to(hi, lo)
        .line_to(hi, hi)
        .line_to(lo, hi)
        .close()
        .finish()
    )


def test_translated_returns_a_new_path():
    p = square(0.0, 10.0)
    q = p.translated(5.0, -2.0)
    assert p.area() == pytest.approx(100.0)
    assert q.area() == pytest.approx(100.0)
    assert q.bounds() == ((5.0, -2.0), (15.0, 8.0))


def test_scaled_scales_area_and_bounds():
    p = square(0.0, 10.0)
    q = p.scaled(2.0)
    assert p.area() == pytest.approx(100.0)
    assert q.area() == pytest.approx(400.0)
    assert q.bounds() == ((0.0, 0.0), (20.0, 20.0))


def test_appended_combines_closed_contours():
    a = square(0.0, 10.0)
    b = a.translated(20.0, 0.0)
    c = a.appended(b)
    assert len(a.contours()) == 1
    assert len(c.contours()) == 2
    assert c.area() == pytest.approx(200.0)
    assert c.bounds() == ((0.0, 0.0), (30.0, 10.0))


def test_appended_accepts_glyph_paths():
    square_path = square(-10.0, 10.0)
    glyph = js.font_glyph("tests/data/DejaVuSans.ttf", "A", target_size=10)
    combined = square_path.appended(glyph)
    assert len(combined.contours()) == len(square_path.contours()) + len(glyph.contours())
    assert combined.area() == pytest.approx(square_path.area() + glyph.area())


def test_appended_rejects_open_paths():
    open_path = js.Path2D().start_contour(0.0, 0.0).line_to(1.0, 0.0)
    with pytest.raises(RuntimeError, match="open contours"):
        square().appended(open_path)
    with pytest.raises(RuntimeError, match="open contours"):
        open_path.appended(square())
