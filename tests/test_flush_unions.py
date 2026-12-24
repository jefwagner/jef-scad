"""Parts added to a flush union: sloped, crossing or flush in a corner (goal of 2026-12-24).

The volumes are inclusion-exclusion sums over convex parts, worked out in
`flush_union_sweep.py`, not by a boolean.
"""

import itertools

import flush_union_sweep as sweep
import pytest

import jef_scad as js

FLOOR = sweep.box((6, 4, 1))
WALL = sweep.box((6, 1, 4), (0, 3, 0))
SIDE = sweep.box((1, 4, 4))


def wedge(profile, x0=2, x1=3):
    return [(x, y, z) for x in (x0, x1) for y, z in profile]


RIB = wedge(((1, 1), (3, 1), (3, 3)))
ON_THE_FLOOR = wedge(((1, 1), (2.5, 1), (2.5, 3)))

MODELS = {
    "rib": [FLOOR, WALL, RIB],
    "wedge on the floor": [FLOOR, WALL, ON_THE_FLOOR],
    "rib sunk into both": [FLOOR, WALL, wedge(((1, 0.9), (3.1, 0.9), (3.1, 3)))],
    "rib level with the end": [FLOOR, WALL, wedge(((1, 1), (3, 1), (3, 3)), 0, 3)],
    "T": [FLOOR, sweep.box((6, 1, 3), (0, 1.5, 1)), wedge(((2.5, 1), (4, 1), (2.5, 3)))],
    "box corner": [FLOOR, WALL, SIDE, [(1, 1, 1), (3, 3, 1), (1, 3, 1), (1, 3, 3)]],
    # a bar through the end of one block, and a block flush with that end
    "bar between blocks": [sweep.box((3, 4, 1)), sweep.box((2, 1, 0.5), (2, 1, 0.75)), sweep.box((3, 4, 1), (3, 0, 0))],
    "wedge between blocks": [sweep.box((3, 4, 1)), wedge(((1, 0.5), (2, 0.5), (2, 2)), 2, 4), sweep.box((3, 4, 1), (3, 0, 0))],
    # the wedge's section at z = 0 comes closer to the wall than a thousandth of the floor
    "hole near a wall": [wedge(((0, 1.5), (2.5, -1), (3.5, 1.0243))), FLOOR, WALL],
}
TURNS = {"in place": None, "turned": ((0.3, -0.5, 0.8), 0.7)}


def check(make, want):
    assert sweep.judge(js, make, want) is None


@pytest.mark.parametrize("turn", ["in place", pytest.param("turned", marks=pytest.mark.slow)])
@pytest.mark.parametrize("name", MODELS)
def test_a_part_added_to_a_flush_union(name, turn):
    parts = MODELS[name]
    nodes = [sweep.solid(js, p, TURNS[turn]) for p in parts]
    truth = sweep.Truth(parts)
    everything = truth.union(list(range(len(parts))))
    orders = itertools.permutations(nodes) if len(nodes) < 4 else (nodes, nodes[::-1])
    for order in orders:
        check(lambda order=order: js.union(*order), everything)


@pytest.mark.parametrize("turn", TURNS)
@pytest.mark.parametrize("part", [RIB, ON_THE_FLOOR, wedge(((2, -0.5), (3.5, 0.5), (3.5, 3)))])
def test_a_part_cut_from_or_shared_with_a_flush_union(part, turn):
    parts = [FLOOR, WALL, part]
    floor, wall, tool = (sweep.solid(js, p, TURNS[turn]) for p in parts)
    truth = sweep.Truth(parts)
    every = truth.union([0, 1, 2])
    for corner in (js.union(floor, wall), js.union(wall, floor)):
        check(lambda corner=corner: js.difference(corner, tool), every - truth.union([2]))
        check(lambda corner=corner: js.difference(tool, corner), every - truth.union([0, 1]))
        check(lambda corner=corner: js.intersection(corner, tool), truth.both([0, 1], [2]))


def test_the_union_of_two_flush_boxes_keeps_its_faces():
    # one face where the operands' faces are level, as an L drawn as one profile has
    floor, wall = (sweep.solid(js, p, None) for p in (FLOOR, WALL))
    assert len(js.union(floor, wall).faces()) == len(js.union(wall, floor).faces()) == 8


def test_a_tool_that_touches_a_wall_cuts_nothing():
    # its tip is on the wall's inner side: that is not "strictly inside"
    corner = js.union(*(sweep.solid(js, p, None) for p in (FLOOR, WALL)))
    tool = js.convex_hull(wedge(((1, 2), (1, 3.5), (3, 3)), 4, 5))
    assert js.difference(corner, tool).mesh().volume() == pytest.approx(42, abs=1e-9)


@pytest.mark.slow
def test_eight_tools_that_meet_inside_an_octahedron():
    # An error until 2026-12-24: test_multi_tool_engraving_failure_has_operand_context used it as an
    # input that fails, and skips itself now. The volume is an inclusion-exclusion sum.
    from jef_scad import dice

    node = js.convex_hull([(0, 0, -1), (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1)])
    square = js.Path2D().start_contour(-0.15, -0.15).line_to(0.15, -0.15).line_to(0.15, 0.15)
    square = square.line_to(-0.15, 0.15).close().finish()
    tools = [dice.extrude_on_face(square, face, 1.3, 0.01) for face in node.faces()]
    check(lambda: js.difference(node, js.union(*tools)), 1.0143488613514737)


@pytest.mark.slow
@pytest.mark.parametrize("base", sweep.BASES)
def test_random_sloped_parts_on_a_base(base):
    for seed in SEEDS[base]:
        wrong = {op: why for op, why in sweep.run(base, seed).items() if why}
        assert not wrong, f"{base} {seed}"


# Models of the sweep, most of which found a cause (notes/flush-unions.md).
SEEDS = {
    "one box": [1, 2, 3],
    "floor and wall": [2, 129, 142],
    "not flush": [1, 138, 200],
    "stacked": [125, 128, 135],
    "end to end": [2, 109, 3],
    "wall on floor": [114, 144, 147],
    "T": [10, 138, 3],
    "box corner": [134, 136, 143],
}
