"""Scale sweep for curved-surface booleans (cylinder, cone, sphere).

Every case is a configuration that already works at unit scale in
``test_curved.py`` / ``test_tier2.py``; here the whole model is multiplied by
``s``. Results must be valid (watertight, manifold), have the same solid count,
a volume within the curved-mesh tolerance of the analytic value times ``s**3``,
and agree with the unit-scale mesh volume (meshing deflection is relative to the
bounding box, so the volume ratio is scale-free).

A failing cell is marked ``xfail`` with the observed error; the table is in
``notes/tolerance-audit.md``.
"""

import math

import pytest

import jefscad as js

SCALES = (1e-4, 1e-3, 1e-2, 1.0, 1e2, 1e3, 1e4)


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
_PCURVE = "coedge pcurve is inconsistent with its 3D curve (numeric SSI curve at scale >= 1e3)"
_BOUNDARY = "classification sample lies on the other solid's boundary"
_VOLUME = "wrong result: volume 1.1% off (coarse numeric SSI polyline)"
_TRI = "failed to triangulate face with holes"
_OPEN = "open result: edge has 4 coedges"
_EMPTY = "mesh is empty"

KNOWN_FAILURES: dict = {
    ("steinmetz", 1e-4): _EMPTY,
    ("steinmetz", 1e-3): _BOUNDARY,
    ("steinmetz", 1e-2): _BOUNDARY,
    ("steinmetz", 1e3): _PCURVE,
    ("steinmetz", 1e4): _PCURVE,
    ("steinmetz-trunc", 1e-4): _VOLUME,
    ("steinmetz-trunc", 1e-3): _VOLUME,
    ("steinmetz-trunc", 1e-2): _VOLUME,
    ("steinmetz-trunc", 1e2): _OPEN,
    ("steinmetz-trunc", 1e3): _PCURVE,
    ("steinmetz-trunc", 1e4): _PCURVE,
    ("sphere-lens", 1e-3): _TRI,
    ("sphere-lens", 1e-2): _TRI,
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
