"""Order item 10b: G-8's last cells and the mesher's other causes, one test per cause.

The goal is ``notes/goal-2026-12-18-mesher-causes.md``; the run's summary,
``notes/unsupervised-2026-12-18-mesher-causes.md``, names each cause and its fix. Every
case is its backlog minimal case at three scales, and checks the solid count, ``mesh()``
(watertight, manifold, outward, the volume within 1%) and OCP's read-back of the STEP
file (valid, the solid count, the volume). The expected volumes are closed forms, OCP's
own primitives, or inclusion-exclusion against a closed form (the grid's oracle), and
union and difference are both checked where both apply.
"""

import math

import pytest

import jefscad as js

pytest.importorskip("OCP")

import grid_cells as G  # noqa: E402
from ocp_support import is_valid, read_step  # noqa: E402

PI = math.pi
SCALES = (1e-3, 1.0, 1e3)
REL = 1e-5  # OCP integrates the exact surfaces


def check(node, solids, volume, s, tmp_path, rel=REL):
    """Solid count, mesh (watertight, manifold, outward, within 1%), OCP's read-back."""
    assert node.num_solids() == solids
    mesh = node.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert mesh.volume() > 0.0, "the mesh is inward"
    assert mesh.volume() == pytest.approx(volume * s**3, rel=1e-2)
    path = tmp_path / "r.step"
    node.export_step(str(path))
    shape, ocp_solids, ocp_vol = read_step(path)
    assert is_valid(shape)
    assert ocp_solids == solids
    assert ocp_vol == pytest.approx(volume * s**3, rel=rel)
    return ocp_vol / s**3


def scaled(node, s):
    return node.scale(s, s, s) if s != 1.0 else node


def ocp_of(node, s, tmp_path, name):
    path = tmp_path / f"{name}.step"
    node.export_step(str(path))
    shape, _, vol = read_step(path)
    assert is_valid(shape)
    return vol / s**3


# ------------------------------------------------------------------ (c) a pole's pcurve


def sphere_excubic(op):
    a, b = G.SHAPES["sphere"], G.SHAPES["ex-cubic"]
    move, _ = G.TRANSFORMS["rotate"]
    na = move(a.build())
    nb = move(G.place(a, b, "cross", b.build()))
    return {"a-b": js.difference, "union": js.union, "intersection": js.intersection}[op](na, nb), a, b


@pytest.mark.parametrize("s", SCALES)
def test_a_pole_pcurve_is_judged_in_3d(s, tmp_path):
    inter_node, a, b = sphere_excubic("intersection")
    inter = ocp_of(scaled(inter_node, s), s, tmp_path, "i")
    diff, _, _ = sphere_excubic("a-b")
    union, _, _ = sphere_excubic("union")
    check(scaled(diff, s), 2, a.volume - inter, s, tmp_path)
    check(scaled(union, s), 1, a.volume + b.volume - inter, s, tmp_path)
