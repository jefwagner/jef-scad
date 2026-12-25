"""Every letter of the test font, as a solid (goal of 2026-12-24, flush unions and letters)."""

import string
from pathlib import Path

import pytest

import jef_scad as js

FONT = str(Path(__file__).parent / "data" / "DejaVuSans.ttf")

# drawn as two outlines that overlap, the letter's and its mark's
OVERLAPPING = set("ÇçęŞşŲƠơƯưǪǫǬǭȩ")
A_FEW = "aàªąuiıšBg8%&@"


def characters():
    """The font's characters from U+0021 to U+024F that have an outline."""
    found = []
    for code in range(0x21, 0x250):
        try:
            js.font_glyph(FONT, chr(code))
        except ValueError as e:
            assert "glyph not found" in str(e) or "empty outline" in str(e), chr(code)
        else:
            found.append(chr(code))
    return found


def check_letter(character):
    glyph = js.font_glyph(FONT, character, target_size=10)
    for outline in glyph.components():
        mesh = js.extrude(outline, 1).mesh()
        assert mesh.is_watertight() and mesh.is_manifold(), character
        # the mesh's chords may leave up to the deflection along the outline
        assert mesh.signed_volume() == pytest.approx(outline.area(), rel=5e-3), character


@pytest.mark.parametrize("character", A_FEW)
def test_a_letter_is_a_solid_of_its_outlines_area(character):
    check_letter(character)


@pytest.mark.slow
def test_every_letter_is_a_solid_or_says_that_its_outlines_overlap():
    every = characters()
    assert len(every) == 525
    refused = set()
    for character in every:
        try:
            check_letter(character)
        except ValueError as e:
            assert "overlap" in str(e), character
            refused.add(character)
    assert refused == OVERLAPPING


@pytest.mark.parametrize("size", [1, 10, 100])
@pytest.mark.parametrize("deflection", [0.001, 0.05, 1])
def test_the_letter_a_meshes_at_any_size_and_deflection(size, deflection):
    a = js.extrude(js.font_glyph(FONT, "a", target_size=size), 1)
    assert a.mesh(deflection).is_watertight()


@pytest.mark.parametrize("side", [1, -1])
def test_a_hole_whose_side_points_at_a_corner_of_the_outline_meshes(side):
    # The letter "a" cut down to the least that failed: the hole's right side, prolonged, ends in
    # the outline's lowest corner, so the way there from its upper end runs through its lower one.
    shape = js.Path2D()
    for contour in ([(3.0, 3.9), (-3.3, 4.3), (2.5, -3.3)], [(0.9, 0), (2.5, 0), (2.5, -0.3)]):
        first, *others = [(side * u, v) for u, v in contour][::side]
        shape = shape.start_contour(*first)
        for corner in others:
            shape = shape.line_to(*corner)
        shape = shape.close()
    mesh = js.extrude(shape.finish(), 1).mesh()
    assert mesh.is_watertight()
    assert mesh.volume() == pytest.approx(22.78 - 0.24, abs=1e-9)


def test_text_may_hold_letters_with_an_anchor():
    text = js.font_text(FONT, "quiz", target_size=20)
    # q, u, i and its dot, z
    assert len(text.components()) == 5


def test_a_contour_without_area_that_a_user_draws_is_still_refused():
    square = js.Path2D().start_contour(0, 0).line_to(4, 0).line_to(4, 4).line_to(0, 4).close()
    flat = square.start_contour(1, 1).line_to(2, 2).close()
    with pytest.raises(ValueError, match="contour 1 has zero area"):
        flat.finish()


@pytest.mark.parametrize("use", ["mesh", "export_step", "num_solids", "difference", "revolve"])
def test_overlapping_outlines_are_a_clear_error(use, tmp_path):
    path = js.font_glyph(FONT, "Ç", target_size=10)
    letter = js.extrude(path, 1)
    file = tmp_path / "letter.step"
    uses = {
        "mesh": letter.mesh,
        "export_step": lambda: letter.export_step(file),
        "num_solids": letter.num_solids,
        "difference": lambda: js.difference(js.cuboid(20, 20, 1), letter).mesh(),
        "revolve": js.revolve(path.translated(20, 0)).mesh,
    }
    with pytest.raises(ValueError, match="contours 0 and 1 overlap"):
        uses[use]()
    assert not file.exists()


@pytest.mark.slow
def test_every_plain_letter_and_digit_can_be_engraved():
    for character in string.ascii_letters + string.digits:
        glyph = js.font_glyph(FONT, character, target_size=10)
        tools = [js.extrude(o, 2).translate(8, 8, 2) for o in glyph.components()]
        plate = js.difference(js.cuboid(16, 16, 3), *tools)
        assert plate.mesh().is_watertight(), character
        cut = 16 * 16 * 3 - plate.mesh().volume()
        assert cut == pytest.approx(sum(o.area() for o in glyph.components()), rel=5e-3), character
