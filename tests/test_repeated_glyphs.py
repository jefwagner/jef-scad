"""A label with a repeated glyph splits into one component per glyph.

The nesting test casts a ray from a point next to each contour's start. A
"1" starts on a vertical edge, so that ray runs exactly level with the
matching vertex of the next "1" (the same outline, translated), and the
sampled outline used to be open there by an ulp: the ray counted one crossing
too many and "11" became an outer with a hole (``backlog.md``; fixed by
closing the sampled outline by construction).
"""

import pytest

import jef_scad as js

FONT = "tests/data/DejaVuSans.ttf"
SIZES = [0.05, 0.1, 0.3, 1.0]


@pytest.mark.parametrize("size", SIZES)
@pytest.mark.parametrize("text", ["11", "111", "1111"])
def test_repeated_glyphs_are_separate_components(text, size):
    path = js.font_text(FONT, text, target_size=size, margin=0.15)
    parts = path.components()
    assert len(parts) == len(text)
    areas = [p.area() for p in parts]
    assert all(a > 0 for a in areas)
    assert sum(areas) == pytest.approx(path.area(), rel=1e-12)
    # The copies are the same outline: equal areas.
    assert max(areas) == pytest.approx(min(areas), rel=1e-9)


@pytest.mark.parametrize("size", [0.05, 0.3, 1.0])
@pytest.mark.parametrize("text", ["11", "1111"])
def test_each_repeated_glyph_extrudes_to_a_closed_solid(text, size):
    depth = 0.1 * size
    for part in js.font_text(FONT, text, target_size=size, margin=0.15).components():
        mesh = js.extrude(part, depth).mesh()
        assert mesh.is_watertight() and mesh.is_manifold()
        assert mesh.volume() == pytest.approx(part.area() * depth, rel=1e-2)
