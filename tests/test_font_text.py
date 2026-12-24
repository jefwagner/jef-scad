"""Multi-glyph text layout on top of font outlines."""

import pytest

import jef_scad as js

FONT = "tests/data/DejaVuSans.ttf"


def test_single_letter_a():
    path = js.font_text(FONT, "A", target_size=20, margin=0.15)
    assert len(path.contours()) == 2
    (umin, vmin), (umax, vmax) = path.bounds()
    assert max(umax - umin, vmax - vmin) == pytest.approx(20 * 0.7)


def test_text_uses_one_contour_per_glyph_part():
    path = js.font_text(FONT, "6.", target_size=20, margin=0.15)
    assert len(path.contours()) == 3  # 6 has an outer + counter, period is one
    assert path.area() > 0


def test_two_glyphs_are_both_present():
    path = js.font_text(FONT, "12", target_size=20, margin=0.15)
    assert len(path.contours()) == 2
    (umin, vmin), (umax, vmax) = path.bounds()
    assert max(umax - umin, vmax - vmin) == pytest.approx(20 * 0.7)
    assert (umin + umax) / 2 == pytest.approx(0.0, abs=1e-9)
    assert (vmin + vmax) / 2 == pytest.approx(0.0, abs=1e-9)


def test_newline_stacks_lines():
    path = js.font_text(FONT, "6.\n9.", target_size=20, margin=0.15)
    assert len(path.contours()) == 6
    (umin, vmin), (umax, vmax) = path.bounds()
    assert max(umax - umin, vmax - vmin) == pytest.approx(20 * 0.7)
    assert (umin + umax) / 2 == pytest.approx(0.0, abs=1e-9)
    assert (vmin + vmax) / 2 == pytest.approx(0.0, abs=1e-9)


def test_advances_widen_multi_character_text():
    one_bounds = js.font_text(FONT, "1").bounds()
    two_bounds = js.font_text(FONT, "12").bounds()
    assert (two_bounds[1][0] - two_bounds[0][0]) > (
        one_bounds[1][0] - one_bounds[0][0]
    )


def test_missing_glyph_and_empty_text_raise():
    with pytest.raises(ValueError):
        js.font_text(FONT, "\ue000")
    with pytest.raises(ValueError):
        js.font_text(FONT, "")
    with pytest.raises(ValueError):
        js.font_text(FONT, "   ")
    with pytest.raises(ValueError):
        js.font_text(FONT, "\n")
