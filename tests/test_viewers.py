"""M4 acceptance: offline anywidget viewers construct with real payloads."""

import json
import math

import msgpack
import pytest

import jef_scad as js


def glyph():
    return js.font_glyph("tests/data/DejaVuSans.ttf", "A", target_size=20, margin=0.15)


def test_path_viewer_payload():
    from jef_scad.viewers import Path2DViewer

    path = glyph()
    w = Path2DViewer(path)
    assert w._esm
    assert len(w._path["contours"]) == len(path.contours()) == 2
    assert w._path["contours"][0]["segments"]
    json.dumps(w._path)  # serializable for the front end
    assert w._path["bounds"][1][0] > 0


def test_mesh_viewer_payload():
    from jef_scad.viewers import MeshViewer

    mesh = js.cuboid(20, 20, 20).mesh()
    w = MeshViewer(mesh)
    assert w._esm
    assert w._mesh_msgpack
    assert w._mesh_json == ""
    payload = msgpack.unpackb(w._mesh_msgpack, raw=False)
    assert payload["version"] == 3
    assert payload["closed"] is True
    assert len(payload["vertices"]) == 3 * len(mesh.vertices)
    assert len(payload["triangles"]) == 3 * len(mesh.triangles)
    assert len(payload["face_normals"]) == 3 * len(mesh.triangles)
    corner_normals = payload["corner_normals"]
    assert len(corner_normals) == 9 * len(mesh.triangles)
    for i in range(0, len(corner_normals), 3):
        nx, ny, nz = corner_normals[i : i + 3]
        assert abs((nx * nx + ny * ny + nz * nz) - 1.0) < 1e-9
    assert len(payload["feature_edges"]) == 2 * 12
    assert payload["colors"] == []
    assert payload["bbox"] == [0.0, 0.0, 0.0, 20.0, 20.0, 20.0]
    json.dumps(payload)


def test_mesh_viewer_can_force_canvas_fallback():
    from jef_scad.viewers import MeshViewer

    w = MeshViewer(js.cuboid(2, 2, 2), force_canvas=True)
    assert w.force_canvas is True


def test_mesh_viewer_json_fallback(monkeypatch):
    from jef_scad import viewers

    monkeypatch.setattr(viewers, "msgpack", None)
    mesh = js.cuboid(2, 2, 2).mesh()
    w = viewers.MeshViewer(mesh)
    assert w._mesh_msgpack == b""
    payload = json.loads(w._mesh_json)
    assert len(payload["triangles"]) == 3 * len(mesh.triangles)
    assert len(payload["corner_normals"]) == 9 * len(mesh.triangles)
    assert payload["colors"] == []
    assert len(payload["feature_edges"]) == 2 * 12


def test_mesh_viewer_accepts_node():
    from jef_scad.viewers import MeshViewer

    w = MeshViewer(js.cuboid(2, 2, 2))
    payload = msgpack.unpackb(w._mesh_msgpack, raw=False)
    assert len(payload["triangles"]) == 3 * 12


def test_mesh_viewer_accepts_stl_path(tmp_path):
    from jef_scad.viewers import MeshViewer

    p = tmp_path / "cube.stl"
    js.cuboid(2, 2, 2).export_stl(str(p))
    w = MeshViewer(str(p))
    payload = msgpack.unpackb(w._mesh_msgpack, raw=False)
    assert len(payload["triangles"]) == 3 * 12


def test_mesh_viewer_camera_defaults_and_get_camera():
    from jef_scad.viewers import DEFAULT_CAMERA, MeshViewer

    mesh = js.cuboid(2, 2, 2).mesh()
    viewer = MeshViewer(mesh)
    camera = viewer.get_camera()
    assert camera["yaw"] == pytest.approx(DEFAULT_CAMERA["yaw"])
    assert camera["pitch"] == pytest.approx(DEFAULT_CAMERA["pitch"])
    assert camera["zoom"] == pytest.approx(1.0)
    assert viewer.camera == camera

    partial = MeshViewer(mesh, camera={"yaw": 0.25})
    assert partial.get_camera()["yaw"] == pytest.approx(0.25)
    assert partial.get_camera()["pitch"] == pytest.approx(DEFAULT_CAMERA["pitch"])

    copied = viewer.get_camera()
    copied["yaw"] = 99.0
    assert viewer.get_camera()["yaw"] != 99.0


def test_mesh_viewer_camera_validation_and_independence():
    from jef_scad.viewers import MeshViewer

    mesh = js.cuboid(2, 2, 2).mesh()
    with pytest.raises(ValueError):
        MeshViewer(mesh, camera={"bogus": 1})
    with pytest.raises(ValueError):
        MeshViewer(mesh, camera={"yaw": math.nan})
    with pytest.raises(ValueError):
        MeshViewer(mesh, camera=[1, 2, 3])
    with pytest.raises(ValueError):
        MeshViewer(mesh, lighting="sideways")

    left = MeshViewer(mesh, camera={"yaw": -0.2})
    right = MeshViewer(mesh, camera={"yaw": 0.7})
    assert left.get_camera()["yaw"] == pytest.approx(-0.2)
    assert right.get_camera()["yaw"] == pytest.approx(0.7)
    left.camera = {"yaw": 1.5, "pitch": 0.0, "zoom": 2.0}
    assert left.get_camera()["yaw"] == pytest.approx(1.5)
    assert right.get_camera()["yaw"] == pytest.approx(0.7)


def test_mesh_viewer_accepts_frontend_camera_messages():
    from jef_scad.viewers import MeshViewer

    viewer = MeshViewer(js.cuboid(2, 2, 2).mesh())
    viewer._handle_camera_message(
        None,
        {"type": "camera", "camera": {"yaw": 1.25, "pitch": 0.3, "zoom": 2.0}},
        [],
    )
    camera = viewer.get_camera()
    assert camera["yaw"] == pytest.approx(1.25)
    assert camera["pitch"] == pytest.approx(0.3)
    assert camera["zoom"] == pytest.approx(2.0)


def test_mesh_viewer_lighting_trait():
    from jef_scad.viewers import MeshViewer

    mesh = js.cuboid(2, 2, 2).mesh()
    assert MeshViewer(mesh).lighting == "camera"
    assert MeshViewer(mesh, lighting="world").lighting == "world"


def test_viewers_import_without_browser():
    import jef_scad.viewers as v

    assert v.Path2DViewer is not None
    assert v.MeshViewer is not None
    assert "<svg" in v._PATH_JS or "toSvgPath" in v._PATH_JS
    assert "canvas" in v._MESH_JS


def test_marimo_anywidget_constructs():
    import marimo as mo

    from jef_scad.viewers import MeshViewer

    w = mo.ui.anywidget(MeshViewer(js.cuboid(2, 2, 2).mesh()))
    assert w is not None
