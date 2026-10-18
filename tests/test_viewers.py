"""M4 acceptance: offline anywidget viewers construct with real payloads."""

import json

import jefscad as js


def glyph():
    return js.font_glyph("tests/data/DejaVuSans.ttf", "A", target_size=20, margin=0.15)


def test_path_viewer_payload():
    from jefscad.viewers import Path2DViewer

    path = glyph()
    w = Path2DViewer(path)
    assert w._esm
    assert len(w._path["contours"]) == len(path.contours()) == 2
    assert w._path["contours"][0]["segments"]
    json.dumps(w._path)  # serializable for the front end
    assert w._path["bounds"][1][0] > 0


def test_mesh_viewer_payload():
    from jefscad.viewers import MeshViewer

    mesh = js.cuboid(20, 20, 20).mesh()
    w = MeshViewer(mesh)
    assert w._esm
    assert len(w._mesh["vertices"]) == len(mesh.vertices)
    assert len(w._mesh["triangles"]) == len(mesh.triangles)
    json.dumps(w._mesh)


def test_mesh_viewer_accepts_stl_path(tmp_path):
    from jefscad.viewers import MeshViewer

    p = tmp_path / "cube.stl"
    js.cuboid(2, 2, 2).export_stl(str(p))
    w = MeshViewer(str(p))
    assert len(w._mesh["triangles"]) == 12


def test_viewers_import_without_browser():
    import jefscad.viewers as v

    assert v.Path2DViewer is not None
    assert v.MeshViewer is not None
    assert "<svg" in v._PATH_JS or "toSvgPath" in v._PATH_JS
    assert "canvas" in v._MESH_JS


def test_marimo_anywidget_constructs():
    import marimo as mo

    from jefscad.viewers import MeshViewer

    w = mo.ui.anywidget(MeshViewer(js.cuboid(2, 2, 2).mesh()))
    assert w is not None
