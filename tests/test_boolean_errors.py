"""Boolean failures must say what was being combined and where.

These use inputs that currently fail. If a kernel improvement makes one of them
succeed, the test is skipped (the diagnostics are still covered by the other
case); it must never be silently weakened to pass.
"""

import pytest

import jefscad as js


def failure(build):
    try:
        build().mesh()
    except RuntimeError as exc:
        return str(exc)
    pytest.skip("input no longer fails; pick a new failing example")


def test_open_result_names_edge_location_and_faces():
    message = failure(
        lambda: js.difference(js.sphere(radius=5), js.sphere(radius=3).translate(4, 0, 0))
    )
    assert message.startswith("open result: edge ")
    assert "the edge runs from (" in message
    assert "used by FaceId(" in message
    assert "Common causes" in message


def test_classification_failure_names_operation_and_operands():
    message = failure(
        lambda: js.difference(
            js.cylinder(radius=5, height=10),
            js.cylinder(radius=5, height=10).translate(0, 0, 5),
        )
    )
    assert "[while computing Difference" in message
    # Operand extents locate the offending tool in model coordinates.
    assert "operand A (1 solid(s)) spans (-5.000000e0, -5.000000e0, 0.000000e0)" in message
    assert "operand B (1 solid(s)) spans (-5.000000e0, -5.000000e0, 5.000000e0)" in message


def test_uv_domain_failure_has_operand_context():
    message = failure(
        lambda: js.union(
            js.cylinder(radius=5, height=10),
            js.cylinder(radius=5, height=10).translate(10, 0, 0),
        )
    )
    assert "[while computing Union" in message
    assert "operand B" in message


def test_multi_tool_engraving_failure_has_operand_context():
    """A failing many-tool engraving reports the operation and operand extents."""
    from jefscad import dice

    # Currently fails: eight tools cut deeper than the part is thick overlap in the
    # middle (was a 1e-7-scale case before the small-scale thresholds were fixed).
    s = 1.0
    node = js.convex_hull(
        [(x * s, y * s, z * s) for x, y, z in [(0, 0, -1), (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1)]]
    )
    h = 0.15 * s

    def square():
        return js.Path2D().start_contour(-h, -h).line_to(h, -h).line_to(h, h).line_to(-h, h).close().finish()

    def build():
        tools = [
            dice.extrude_on_face(square(), node.faces()[i], 1.3 * s, 0.01 * s)
            for i in range(8)
        ]
        return js.difference(node, js.union(*tools))

    message = failure(build)
    assert "[while computing" in message
    assert "operand A" in message and "operand B" in message
