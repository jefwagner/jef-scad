"""Print-ready dice: the standard set, refined, has no slivers.

Goal 2026-12-14 (decision 2): every triangle of every refined die has a
minimum angle above the floor π/180 rad, and the die stays closed, manifold
and a single solid with the expected volume. Where a die reaches the quality
target π/9 rad (measured away from input corners sharper than π/9, as decision
2 defines it), that is pinned too. Refinement is opt-in (decision 4):
``jef_scad.dice.print_mesh``. Results: ``notes/dice-2026-12-print-ready.md``.
"""

import math

import pytest

from jef_scad import dice
from test_dice_standard_set import _engrave

FLOOR = math.pi / 180
TARGET = math.pi / 9

# The small-text d100s ("00"-"90" at 0.4 x the auto size) stop between the
# floor and the target: a few circumcenters on curved glyph walls cannot be
# located (notes/dice-2026-12-print-ready.md, "Where the target stops").
# The small oblique d12 stops there too, since the grid kernel-bugs run
# (2026-12-16); its fix is the backlog's developed-chart walk.
BELOW_TARGET = {("d100", False, True), ("d100", True, True), ("d12", True, True)}


def _cases():
    out = []
    for name in ("d4", "d6", "d8", "d10", "d12", "d20", "d100"):
        for oblique in (False, True):
            for small in (False, True):
                ident = f"{name}-{'oblique' if oblique else 'regular'}-{'small' if small else 'auto'}"
                out.append(pytest.param(name, oblique, small, id=ident))
    return out


@pytest.mark.slow
@pytest.mark.parametrize("name,oblique,small", _cases())
def test_refined_die_is_above_the_floor(name, oblique, small):
    result, expected = _engrave(name, oblique, small)
    mesh = dice.print_mesh(result)
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    assert mesh.signed_volume() > 0
    assert mesh.volume() == pytest.approx(expected, rel=0.01)
    q = mesh.quality(sharp_corner=TARGET)
    assert q["min_angle"] > FLOOR
    if (name, oblique, small) not in BELOW_TARGET:
        assert q["min_angle_away_from_sharp_corners"] >= TARGET


def test_print_mesh_refines_and_mesh_does_not():
    """Decision 4: ``mesh()`` keeps its behaviour; refinement is opt-in."""
    result, _ = _engrave("d6", False, False)
    plain = result.mesh()
    refined = dice.print_mesh(result)
    assert plain.quality()["min_angle"] < FLOOR
    assert refined.quality()["min_angle"] >= TARGET
    assert len(refined.triangles) > len(plain.triangles)
    assert len(result.mesh().triangles) == len(plain.triangles)


def test_print_mesh_takes_radians():
    result, _ = _engrave("d4", False, False)
    with pytest.raises(ValueError):
        dice.print_mesh(result, min_angle=20.0)
