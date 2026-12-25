"""M3 acceptance: font outline ingestion and glyph preparation."""

import pytest

import jef_scad as js

FONT = "tests/data/DejaVuSans.ttf"


def test_glyph_a_has_outer_and_hole():
    path = js.font_glyph(FONT, "A", target_size=20, margin=0.15)
    assert len(path.contours()) == 2
    assert path.area() > 0
    areas = [c["signed_area"] for c in path.contours()]
    assert sum(1 for a in areas if a > 0) == 1
    assert sum(1 for a in areas if a < 0) == 1


@pytest.mark.parametrize("ch,count", [("A", 2), ("O", 2), ("B", 3), ("H", 1)])
def test_contour_counts(ch, count):
    path = js.font_glyph(FONT, ch)
    assert len(path.contours()) == count


def test_target_size_and_centering():
    path = js.font_glyph(FONT, "A", target_size=20, margin=0.15)
    (umin, vmin), (umax, vmax) = path.bounds()
    assert max(umax - umin, vmax - vmin) == pytest.approx(20 * (1 - 2 * 0.15))
    assert (umin + umax) / 2 == pytest.approx(0.0, abs=1e-9)
    assert (vmin + vmax) / 2 == pytest.approx(0.0, abs=1e-9)


def test_em_normalization_without_target_size():
    path = js.font_glyph(FONT, "O")
    (umin, vmin), (umax, vmax) = path.bounds()
    assert max(umax - umin, vmax - vmin) <= 1.0


def test_missing_glyph_raises():
    with pytest.raises(ValueError):
        js.font_glyph(FONT, "\ue000")  # private-use, absent
