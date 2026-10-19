"""jefscad — analytic b-rep CSG kernel with an immutable-value Python API."""

from ._jefscad import (
    Mesh,
    Node,
    Path2D,
    __version__,
    cuboid,
    difference,
    extrude,
    font_glyph,
    intersection,
    pyramid,
    read_obj_py as read_obj,
    read_stl_py as read_stl,
    select_closest_to,
    select_contains,
    select_largest,
    sphere,
    union,
)
import math

__all__ = [
    "__version__",
    "Mesh",
    "Node",
    "Path2D",
    "cuboid",
    "cone",
    "cylinder",
    "difference",
    "extrude",
    "font_glyph",
    "intersection",
    "pyramid",
    "read_obj",
    "read_stl",
    "select_closest_to",
    "select_contains",
    "select_largest",
    "sphere",
    "union",
]


def cylinder(radius: float, height: float) -> Node:
    """Right circular cylinder approximated with a 64-gon base."""
    n = 64
    p = Path2D().start_contour(radius, 0.0)
    for i in range(1, n):
        angle = 2.0 * math.pi * i / n
        p = p.line_to(radius * math.cos(angle), radius * math.sin(angle))
    p = p.close()
    return extrude(p, height)


def cone(radius: float, height: float) -> Node:
    """Right circular cone approximated with a 64-gon base."""
    n = 64
    p = Path2D().start_contour(radius, 0.0)
    for i in range(1, n):
        angle = 2.0 * math.pi * i / n
        p = p.line_to(radius * math.cos(angle), radius * math.sin(angle))
    p = p.close()
    return pyramid(p, height)
