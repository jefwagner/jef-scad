"""M3 acceptance (Tier 1): font glyph engraved into a cuboid face."""

import pytest

import jef_scad as js

FONT = "tests/data/DejaVuSans.ttf"


def make_engraving(ch, mode, size=20.0, depth=1.0, margin=0.15):
    path = js.font_glyph(FONT, ch, target_size=size, margin=margin)
    if mode == "flush":
        solid = js.extrude(path, depth).translate(size / 2, size / 2, size - depth)
    else:
        solid = js.extrude(path, depth + 2.0).translate(size / 2, size / 2, size - depth)
    return path, solid


def find_groove_point(engraving_node, z=19.5):
    for i in range(-17, 18):
        for j in range(-17, 18):
            p = (10.0 + i * 0.5, 10.0 + j * 0.5, z)
            if engraving_node.contains(p):
                return p
    raise AssertionError("no point found inside the engraving")


@pytest.mark.parametrize("mode", ["flush", "poke"])
@pytest.mark.parametrize("ch", ["A", "O", "B", "H"])
def test_glyph_engraving(ch, mode):
    path, engraving_node = make_engraving(ch, mode)
    area = path.area()
    result = js.difference(js.cuboid(20, 20, 20), engraving_node)
    m = result.mesh()

    assert m.is_watertight(), f"{ch}/{mode} not watertight"
    assert m.is_manifold(), f"{ch}/{mode} not manifold"
    assert result.num_solids() == 1

    expected = 8000.0 - area * 1.0
    assert m.volume() == pytest.approx(expected, rel=0.01), f"{ch}/{mode}"

    groove = find_groove_point(engraving_node)
    assert not result.contains(groove)
    assert result.contains((9.0, 9.0, 0.0))


def test_glyph_a_stl_round_trip(tmp_path):
    path, engraving_node = make_engraving("A", "flush")
    result = js.difference(js.cuboid(20, 20, 20), engraving_node)
    out = tmp_path / "a.stl"
    result.export_stl(str(out), binary=True)
    re = js.read_stl(str(out))
    assert re.is_watertight()
    assert re.volume() == pytest.approx(8000.0 - path.area(), rel=0.01)
