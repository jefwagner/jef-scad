"""M1 acceptance: STL/OBJ export and round-trip through independent readers."""

import pytest

import jef_scad as js


def cube():
    return js.cuboid(20, 20, 20).mesh()


def test_binary_stl_round_trip(tmp_path):
    path = tmp_path / "cube.stl"
    m = cube()
    m.export_stl(str(path), binary=True)
    assert path.stat().st_size == 84 + 50 * len(m.triangles)

    re = js.read_stl(str(path))
    assert re.is_watertight()
    assert re.is_manifold()
    assert re.volume() == pytest.approx(8000.0, rel=1e-5)


def test_ascii_stl_round_trip(tmp_path):
    path = tmp_path / "cube-ascii.stl"
    m = cube()
    m.export_stl(str(path), binary=False)
    text = path.read_text()
    assert text.startswith("solid jef-scad")
    assert "facet normal" in text

    re = js.read_stl(str(path))
    assert re.is_watertight()
    assert re.volume() == pytest.approx(8000.0, rel=1e-9)


def test_obj_round_trip(tmp_path):
    path = tmp_path / "cube.obj"
    m = cube()
    m.export_obj(str(path))
    lines = path.read_text().splitlines()
    assert sum(1 for ln in lines if ln.startswith("v ")) == len(m.vertices)
    assert sum(1 for ln in lines if ln.startswith("f ")) == len(m.triangles)

    re = js.read_obj(str(path))
    assert re.is_watertight()
    assert re.volume() == pytest.approx(8000.0, rel=1e-9)


def test_mesh_accessors_are_copies(tmp_path):
    m = cube()
    verts = m.vertices
    verts[0] = (99.0, 99.0, 99.0)
    # Mutating the returned list must not affect the mesh.
    assert m.vertices[0] != (99.0, 99.0, 99.0)


def test_node_export_stl(tmp_path):
    path = tmp_path / "node.stl"
    js.cuboid(2, 3, 4).export_stl(str(path))
    re = js.read_stl(str(path))
    assert re.is_watertight()
    assert re.volume() == pytest.approx(24.0, rel=1e-5)
