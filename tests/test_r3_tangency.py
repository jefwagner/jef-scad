"""R3: tangent contact and degenerate sections.

Spec ``boolean-ops.md`` §3.2 ("Tangent sections") and §7.5. Each case is the minimal
form of a group of R3 (``notes/goal-2026-12-17-r3-tangency.md``) and checks the solid
count, a watertight mesh, OCP's read-back of the STEP file (valid, the same solid
count, the volume) and a closed-form volume.
"""

import math

import pytest

import jefscad as js

pytest.importorskip("OCP")
from ocp_support import is_valid, read_step  # noqa: E402

PI = math.pi


def box(x0, x1, y0, y1, z0, z1):
    return js.cuboid(x1 - x0, y1 - y0, z1 - z0).translate(x0, y0, z0)


def cyl(r, z0, z1, cx=0.0, cy=0.0):
    return js.cylinder(radius=r, height=z1 - z0).translate(cx, cy, z0)


def check(node, solids, volume, tmp_path, rel=1e-6):
    assert node.num_solids() == solids
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    path = tmp_path / "r.step"
    node.export_step(str(path))
    shape, ocp_solids, ocp_volume = read_step(path)
    assert is_valid(shape)
    assert ocp_solids == solids
    assert ocp_volume == pytest.approx(volume, rel=rel)


# ---- tangent contact along a line


def half_cylinders_back_to_back():
    """Two upright half-cylinders (r 1, z 0..1), both bulging toward +y: A's crown
    line (0, 1) touches B's flat back, the plane y = 1, along a ruling inside both
    faces."""
    a = js.intersection(cyl(1.0, 0.0, 1.0), box(-2, 2, 0, 2, -1, 2))
    b = js.intersection(cyl(1.0, 0.0, 1.0, 0.0, 1.0), box(-2, 2, 1, 3, -1, 2))
    return a, b


@pytest.mark.xfail(reason="R3: open result: edge has 1 coedges (a tangent contact)", strict=True)
@pytest.mark.parametrize("op,solids,volume", [("union", 2, PI), ("difference", 1, PI / 2)])
def test_half_cylinders_back_to_back_touch_along_a_ruling(op, solids, volume, tmp_path):
    a, b = half_cylinders_back_to_back()
    check(getattr(js, op)(a, b), solids, volume, tmp_path)
