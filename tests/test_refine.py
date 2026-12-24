"""R5 acceptance: Python refinement API, quality metrics, and viewer payload."""

import math

import msgpack
import pytest

import jef_scad as js


def sphere_mesh():
    return js.sphere(radius=5.0).mesh()


def test_quality_metrics_are_exposed():
    m = js.cuboid(2, 2, 2).mesh()
    q = m.quality()
    assert q["triangle_count"] == len(m.triangles)
    assert q["degenerate_triangles"] == 0
    assert q["min_angle"] == pytest.approx(math.pi / 4)
    assert q["max_angle"] == pytest.approx(math.pi / 2)
    assert q["total_area"] == pytest.approx(24.0, rel=1e-9)
    assert q["max_aspect_ratio"] > 1.0
    assert q["max_edge_length"] == pytest.approx(2.0 * 2.0**0.5)


def test_legalize_returns_stats_and_preserves_mesh():
    m = js.cuboid(2, 2, 2).mesh()
    before = (len(m.vertices), len(m.triangles))
    stats = m.legalize()
    assert stats["flips"] >= 0
    assert stats["skipped_patches"] == 0
    assert (len(m.vertices), len(m.triangles)) == before
    assert m.is_watertight()
    assert m.is_manifold()


def test_surface_aware_refine_and_payload():
    m = sphere_mesh()
    q0 = m.quality()
    stats = m.refine(
        target_size=q0["max_edge_length"] * 0.8,
        min_angle=0.0,
        max_radius_edge=1000.0,
        max_insertions=20,
        planar_only=False,
    )
    assert stats["inserted"] > 0
    assert stats["skipped_patches"] == 0
    assert m.is_watertight()
    assert m.is_manifold()

    q1 = m.quality()
    assert q1["triangle_count"] > q0["triangle_count"]
    assert m.corner_normals is not None
    assert len(m.corner_normals) == 3 * len(m.triangles)

    from jef_scad.viewers import MeshViewer

    w = MeshViewer(m)
    payload = msgpack.unpackb(w._mesh_msgpack, raw=False)
    assert payload["version"] == 3
    assert len(payload["corner_normals"]) == 9 * len(m.triangles)


def test_refine_rejects_nonpositive_target():
    m = sphere_mesh()
    with pytest.raises(ValueError):
        m.refine(target_size=0.0)


def test_imported_mesh_cannot_do_surface_refinement(tmp_path):
    path = tmp_path / "cube.stl"
    js.cuboid(2, 2, 2).export_stl(str(path))
    m = js.read_stl(str(path))
    with pytest.raises(ValueError, match="surface-aware"):
        m.refine(target_size=1.0, planar_only=False)


def test_node_mesh_delaunay_flag():
    import math

    m = js.cylinder(radius=3.0, height=10.0).mesh(delaunay=True)
    assert m.is_watertight()
    assert m.is_manifold()
    assert m.volume() == pytest.approx(math.pi * 9.0 * 10.0, rel=0.01)
    assert m.corner_normals is not None
    assert len(m.corner_normals) == 3 * len(m.triangles)
