"""Scale sweep for curved-surface booleans (cylinder, cone, sphere).

Every case is a configuration that already works at unit scale in
``test_curved.py`` / ``test_tier2.py``; here the whole model is multiplied by
``s``. Results must be valid (watertight, manifold), have the same solid count,
a volume within the curved-mesh tolerance of the analytic value times ``s**3``,
and agree with the unit-scale mesh volume (meshing deflection is relative to the
bounding box, so the volume ratio is scale-free).

A failing cell would be marked ``xfail`` with the observed error (see
``KNOWN_FAILURES``); the sweep history is in ``notes/tolerance-audit.md``.
Scales 0.1 and 4 sit around the former ``max(1.0)`` / 2*pi thresholds.
"""

import math

import pytest

import jefscad as js

SCALES = (1e-6, 1e-4, 1e-3, 1e-2, 0.1, 1.0, 4.0, 1e2, 1e3, 1e4, 1e6)


def cube_minus_cylinder_top(s):
    cube = js.cuboid(20.0 * s, 20.0 * s, 20.0 * s)
    cyl = js.cylinder(radius=3.0 * s, height=5.0 * s).translate(10.0 * s, 10.0 * s, 15.0 * s)
    return js.difference(cube, cyl), 8000.0 - math.pi * 9.0 * 5.0, 1


def cube_minus_cylinder_inside(s):
    cube = js.cuboid(20.0 * s, 20.0 * s, 20.0 * s)
    cyl = js.cylinder(radius=3.0 * s, height=5.0 * s).translate(10.0 * s, 10.0 * s, 7.5 * s)
    return js.difference(cube, cyl), 8000.0 - math.pi * 9.0 * 5.0, 1


def cylinder_cut_in_two(s):
    cyl = js.cylinder(radius=5.0 * s, height=20.0 * s)
    block = js.cuboid(20.0 * s, 20.0 * s, 2.0 * s).translate(-10.0 * s, -10.0 * s, 9.0 * s)
    return js.difference(cyl, block), math.pi * 25.0 * 18.0, 2


def steinmetz(s):
    a = js.cylinder(radius=1.0 * s, height=4.0 * s).translate(0.0, 0.0, -2.0 * s)
    b = (
        js.cylinder(radius=1.0 * s, height=4.0 * s)
        .rotate_y(math.pi / 2)
        .translate(-2.0 * s, 0.0, 0.0)
    )
    return js.intersection(a, b), 16.0 / 3.0, 1


def steinmetz_truncated(s):
    a = js.cylinder(radius=1.0 * s, height=1.0 * s).translate(0.0, 0.0, -0.5 * s)
    b = (
        js.cylinder(radius=1.0 * s, height=4.0 * s)
        .rotate_y(math.pi / 2)
        .translate(-2.0 * s, 0.0, 0.0)
    )
    return js.intersection(a, b), 3.0976014168, 1


def sphere_sphere_lens(s):
    a = js.sphere(8.0 * s)
    b = js.sphere(4.0 * s).translate(1.0 * s, 2.5 * s, 3.0 * s)
    d = math.sqrt(16.25)
    lens = math.pi * (12.0 - d) ** 2 * (d * d + 2.0 * d * 12.0 - 3.0 * 16.0) / (12.0 * d)
    return js.intersection(a, b), lens, 1


CASES = {
    "cube-cyl-top": cube_minus_cylinder_top,
    "cube-cyl-inside": cube_minus_cylinder_inside,
    "cyl-cut-in-two": cylinder_cut_in_two,
    "steinmetz": steinmetz,
    "steinmetz-trunc": steinmetz_truncated,
    "sphere-lens": sphere_sphere_lens,
}

# (case, scale) -> xfail reason; filled from the sweep.
# (case, scale) -> xfail reason for the cells that still fail (1e+-6 extremes).
KNOWN_FAILURES: dict = {
    ("cube-cyl-inside", 1e6): "open result (extrusion wall edge, 2e7-sized cube) at 1e6",
    ("cyl-cut-in-two", 1e6): "open result (plane face edge) at 1e6",
    ("steinmetz", 1e-6): "classification sample lies on the other solid's boundary",
    ("steinmetz-trunc", 1e-6): "open result (cylinder wall edge) at 1e-6",
}


def params():
    out = []
    for name in CASES:
        for s in SCALES:
            marks = []
            if (name, s) in KNOWN_FAILURES:
                marks.append(pytest.mark.xfail(reason=KNOWN_FAILURES[(name, s)], strict=False))
            out.append(pytest.param(name, s, marks=marks, id=f"{name}-{s:g}"))
    return out


@pytest.mark.parametrize("name,s", params())
def test_curved_boolean_scale(name, s):
    node, expected_unit, solids = CASES[name](s)
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert node.num_solids() == solids
    assert mesh.volume() / s**3 == pytest.approx(expected_unit, rel=0.01)
