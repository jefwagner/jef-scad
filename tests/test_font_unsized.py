"""`font_glyph` and `font_text` without `target_size`: ready to extrude, size unchanged.

Spec `python-api.md` §3: outer contours run counterclockwise and holes clockwise, with or
without `target_size`. TrueType fonts store them the other way round.
"""

import pytest

import jef_scad as js

FONT = "tests/data/DejaVuSans.ttf"
MAKERS = {"font_glyph": js.font_glyph, "font_text": js.font_text}

# character -> (holes, bounds of the unsized glyph as it was before its winding was
# normalized, in em); font_text centres the same outline horizontally
GLYPHS = {
    "I": (0, ((0.09814453125, 0.0), (0.19677734375, 0.72900390625))),
    "O": (1, ((0.05615234375, -0.01416015625), (0.73095703125, 0.7421875))),
    "8": (2, ((0.06787109375, -0.01416015625), (0.56787109375, 0.7421875))),
}


def _size(path):
    (u0, v0), (u1, v1) = path.bounds()
    return max(u1 - u0, v1 - v0)


@pytest.mark.parametrize("ch", GLYPHS)
@pytest.mark.parametrize("maker", MAKERS)
def test_an_unsized_glyph_extrudes_like_a_sized_one(maker, ch):
    holes, _ = GLYPHS[ch]
    unsized, sized = MAKERS[maker](FONT, ch), MAKERS[maker](FONT, ch, target_size=1.0)
    assert sorted(c["signed_area"] > 0 for c in unsized.contours()) == [False] * holes + [True]
    volumes = []
    for path in (unsized, sized):
        node = js.extrude(path, 0.25)
        assert node.num_solids() == 1
        mesh = node.mesh(linear_deflection=1e-4 * _size(path))
        assert mesh.is_watertight() and mesh.is_manifold()
        volumes.append(mesh.volume() / _size(path) ** 2)
    assert volumes[0] == pytest.approx(volumes[1], rel=1e-6)
    assert unsized.area() / _size(unsized) ** 2 == pytest.approx(sized.area(), rel=1e-12)


@pytest.mark.parametrize("ch", GLYPHS)
@pytest.mark.parametrize("maker", MAKERS)
def test_the_unsized_bounds_are_unchanged(maker, ch):
    ((u0, v0), (u1, v1)) = GLYPHS[ch][1]
    if maker == "font_text":
        mid = 0.5 * (u0 + u1)
        u0, u1 = u0 - mid, u1 - mid
    lo, hi = MAKERS[maker](FONT, ch).bounds()
    assert (*lo, *hi) == pytest.approx((u0, v0, u1, v1), abs=1e-15)


def test_each_letter_of_an_unsized_word_extrudes():
    word = js.font_text(FONT, "R8\nIO")
    parts = word.components()
    assert len(parts) == 4
    for part in parts:
        assert js.extrude(part, 0.1).num_solids() == 1
