"""Gap 1: curved extrusion walls against cylinders, cones and spheres, and crossing
extrusions.

Spec ``boolean-ops.md`` §3.2 ("Curved extrusion walls"); the goal is
``notes/goal-2026-12-17-gap1-extrusion.md``. One extrusion per wall kind (arc, elliptical,
quadratic and cubic Bézier) meets a cylinder, a cone and a sphere whose axes cross the
extrusion direction, each ending inside the extrusion so that its own flat or curved
faces cut the wall too; the crossing cases put two extrusions at right angles.

Each case runs all four ops at three scales and checks the solid count, a watertight
manifold mesh, and OCP's read-back of the STEP file (valid, the same solid count). The
volumes are checked by inclusion-exclusion, as in the geometry grid: every op gives an
estimate of vol(A n B) from OCP's volume and the operands' closed-form volumes, and the
four must agree within 1e-5 of the larger operand (the bar for files with an
``INTERSECTION_CURVE``).
"""

import math

import pytest

import jef_scad as js
from oracles import outline_area

pytest.importorskip("OCP")
from ocp_support import is_valid, read_step  # noqa: E402

PI = math.pi
SCALES = (1.0, 1e-3, 1e3)
OPS = ("union", "intersection", "a-b", "b-a")

# ---------------------------------------------------------------- profiles (2D)


def stadium():
    """Two straight sides and two half-circle arc walls (r 0.4)."""
    return (
        js.Path2D()
        .start_contour(-0.5, -0.4)
        .line_to(0.5, -0.4)
        .arc_to(0.5, 0.0, 0.4, -PI / 2, PI / 2)
        .line_to(-0.5, 0.4)
        .arc_to(-0.5, 0.0, 0.4, PI / 2, 3 * PI / 2)
        .close()
        .finish()
    )


def oval():
    """An ellipse (semi-axes 0.9 and 0.5) from two elliptical arcs."""
    return (
        js.Path2D()
        .start_contour(0.9, 0.0)
        .ellipse_arc_to(0, 0, 0.9, 0.5, 0.0, 0, PI)
        .ellipse_arc_to(0, 0, 0.9, 0.5, 0.0, PI, 2 * PI)
        .close()
        .finish()
    )


def pillow():
    """A rectangle whose four sides bulge out as quadratic Béziers."""
    return (
        js.Path2D()
        .start_contour(-0.8, -0.4)
        .quad_to(0.0, -0.6, 0.8, -0.4)
        .quad_to(1.05, 0.0, 0.8, 0.4)
        .quad_to(0.0, 0.6, -0.8, 0.4)
        .quad_to(-1.05, 0.0, -0.8, -0.4)
        .close()
        .finish()
    )


def wavy():
    """A rectangle whose four sides are S-shaped cubic Béziers (not convex)."""
    return (
        js.Path2D()
        .start_contour(-0.8, -0.4)
        .cubic_to(-0.3, -0.6, 0.3, -0.2, 0.8, -0.4)
        .cubic_to(1.0, -0.1, 0.7, 0.1, 0.8, 0.4)
        .cubic_to(0.3, 0.6, -0.3, 0.2, -0.8, 0.4)
        .cubic_to(-1.0, 0.1, -0.7, -0.1, -0.8, -0.4)
        .close()
        .finish()
    )


PROFILES = {"arc": stadium, "elliptical": oval, "quad": pillow, "cubic": wavy}

# ------------------------------------------------------------------ operands


def extrusion(kind):
    """The profile extruded along z from 0 to 1: (node, closed-form volume)."""
    path = PROFILES[kind]()
    area = PI * 0.9 * 0.5 if kind == "elliptical" else outline_area(path)
    return js.extrude(path, 1.0), area


def cylinder_x():
    """r 0.3 along +x from x = 0.2 (its end disc inside the extrusion) to 1.6."""
    node = js.cylinder(radius=0.3, height=1.4).rotate_y(PI / 2).translate(0.2, 0.05, 0.5)
    return node, PI * 0.09 * 1.4


def cone_x():
    """Base r 0.35 at x = 0.3 (inside), apex at x = 1.5 (outside), axis along +x."""
    node = js.cone(radius=0.35, height=1.2).rotate_y(PI / 2).translate(0.3, 0.05, 0.5)
    return node, PI * 0.35**2 * 1.2 / 3.0


def sphere():
    """r 0.45 about (0.75, 0.1, 0.6): through the side wall and the top cap."""
    return js.sphere(0.45).translate(0.75, 0.1, 0.6), 4.0 / 3.0 * PI * 0.45**3


def crossing(tool):
    """A tool profile (the stadium, or the pillow) extruded along x (from -1.2 to 1.2),
    centred on (y, z) = (0.13, 0.5) and shrunk to half size in its own plane: its
    curved walls cross the other's walls. At y = 0.1 the pillow's corner line touched
    the pillow wall's apex (y = 0.5) and the stadium's bottom (y = -0.35) left a
    sliver under the wavy wall's bump (y = -0.342); at 0.15 the stadium's flat faces
    ended on the plane of its straight wall (y = 0.4). Every contact is now 0.02 clear."""
    path = PROFILES[tool]()
    node = (
        js.extrude(path, 2.4)
        .scale(0.5, 0.5, 1.0)
        .rotate_y(PI / 2)
        .rotate_x(PI / 2)
        .translate(-1.2, 0.13, 0.5)
    )
    return node, 0.25 * outline_area(path) * 2.4


OTHERS = {"cylinder": cylinder_x, "cone": cone_x, "sphere": sphere}

# The wall kinds, in the goal's order (arc, elliptical, quad, cubic). Each crosses a
# stadium (arc and line walls); the Bézier kinds also cross a pillow (quadratic walls).
WALL_KINDS = ("arc", "elliptical", "quad", "cubic")

CASES = {f"{kind}-wall-x-{other}": (kind, OTHERS[other]) for kind in WALL_KINDS for other in OTHERS}
CASES.update({f"{kind}-wall-x-crossing-stadium": (kind, "arc") for kind in WALL_KINDS})
CASES.update({f"{kind}-wall-x-crossing-pillow": (kind, "quad") for kind in ("quad", "cubic")})


def operands(name):
    kind, other = CASES[name]
    a, va = extrusion(kind)
    b, vb = crossing(other) if isinstance(other, str) else other()
    return a, va, b, vb


def apply(op, a, b):
    return {
        "union": lambda: js.union(a, b),
        "intersection": lambda: js.intersection(a, b),
        "a-b": lambda: js.difference(a, b),
        "b-a": lambda: js.difference(b, a),
    }[op]()


def params():
    return [
        pytest.param(name, s, id=name if s == 1.0 else f"{name}-{s:g}") for name in CASES for s in SCALES
    ]


@pytest.mark.slow
@pytest.mark.parametrize("name,s", params())
def test_curved_wall_against_a_crossing_solid(name, s, tmp_path):
    a, va, b, vb = operands(name)
    a, b = a.scale(s, s, s), b.scale(s, s, s)
    va, vb = va * s**3, vb * s**3
    volumes = {}
    for op in OPS:
        node = apply(op, a, b)
        mesh = node.mesh()
        assert mesh.is_watertight(), op
        assert mesh.is_manifold(), op
        solids = node.num_solids()
        assert solids >= 1, op
        path = tmp_path / f"{op}.step"
        node.export_step(str(path))
        shape, ocp_solids, ocp_volume = read_step(path)
        assert is_valid(shape), op
        assert ocp_solids == solids, op
        volumes[op] = ocp_volume
    estimates = {
        "intersection": volumes["intersection"],
        "union": va + vb - volumes["union"],
        "a-b": va - volumes["a-b"],
        "b-a": vb - volumes["b-a"],
    }
    bar = 1e-5 * max(va, vb)
    common = estimates["intersection"]
    assert common > 1e-3 * min(va, vb), "the operands should overlap"
    for op, est in estimates.items():
        assert est == pytest.approx(common, abs=bar), op


# ------------------------------------------------- extrusion x torus: a named error


def torus_about_z(major, minor):
    path = (
        js.Path2D()
        .start_contour(major + minor, 0.0)
        .arc_to(major, 0.0, minor, 0.0, PI)
        .arc_to(major, 0.0, minor, PI, 2 * PI)
        .close()
        .finish()
    )
    return js.revolve(path)


@pytest.mark.parametrize("kind", list(PROFILES))
def test_a_curved_wall_against_a_torus_is_a_named_error(kind):
    """Out of the beta (R6): the torus's axis is the extrusion direction, so the caps
    cut it in circles (supported) and the error is the wall against the torus."""
    a, _ = extrusion(kind)
    b = torus_about_z(0.5, 0.15).translate(0.6, 0.0, 0.5)
    with pytest.raises(ValueError, match="unsupported surface pair"):
        js.difference(a, b).mesh()
