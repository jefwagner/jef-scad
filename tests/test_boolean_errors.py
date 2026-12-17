"""Boolean failures must say what was being combined and where.

These use inputs that currently fail. If a kernel improvement makes one of them
succeed, the test is skipped (the diagnostics are still covered by the other
case); it must never be silently weakened to pass.
"""

import math

import pytest

import jefscad as js


def failure(build):
    try:
        build().mesh()
    except RuntimeError as exc:
        return str(exc)
    pytest.skip("input no longer fails; pick a new failing example")


@pytest.mark.skip(
    reason="no input fails with 'open result' by design, and none found reaches R2's named "
    "'non-manifold result' fallback (spec boolean-ops.md §7.5): the second-order tie-break "
    "pairs every tangent contact in the grid and the tests. Both message formats are tested "
    "in Rust (boolean::tests::an_open_result_names_the_edge_its_location_and_its_faces, "
    "boolean::tests::an_unpairable_edge_is_a_named_non_manifold_result)"
)
def test_open_result_names_edge_location_and_faces():
    # A cylinder whose rim is tangent to the sphere's equator: the section touches a face
    # boundary at one point (a known unsupported configuration).
    message = failure(
        lambda: js.difference(
            js.sphere(radius=1),
            js.cylinder(radius=0.3, height=4).rotate_y(math.pi / 2).translate(-2, 0.2, 0.3),
        )
    )
    assert message.startswith("open result: edge ")
    assert "the edge runs from (" in message
    assert "used by FaceId(" in message
    assert "Common causes" in message


def _cone_and_apex_bore():
    """A bore whose surface passes through the cone's apex (a known unsupported case)."""
    cone = js.cone(radius=1, height=2)
    bore = js.cylinder(radius=0.1, height=4).translate(0.1, 0.0, -1.0)
    return cone, bore


def test_classification_failure_names_operation_and_operands():
    cone, bore = _cone_and_apex_bore()
    message = failure(lambda: js.difference(cone, bore))
    assert "[while computing Difference" in message
    # Operand extents locate the offending tool in model coordinates.
    assert "operand A (1 solid(s)) spans (-1.000000e0, -1.000000e0, 0.000000e0)" in message
    assert "operand B (1 solid(s)) spans (0.000000e0, -1.000000e-1, -1.000000e0)" in message


def test_uv_domain_failure_has_operand_context():
    cone, bore = _cone_and_apex_bore()
    message = failure(lambda: js.union(cone, bore))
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
