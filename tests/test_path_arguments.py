"""Every public function that takes a file path accepts `str` and `os.PathLike[str]`.

Spec `python-api.md`, "path argument". Each case writes or reads one file through a path
of either kind; the two must give the same result.
"""

import ast
import re
import shutil
from pathlib import Path

import pytest

import jef_scad as js
from jef_scad import dice

FONT = Path(__file__).parent / "data" / "DejaVuSans.ttf"
ODD_FOLDER = "a folder é 骰子"  # a space and non-ASCII characters


def _box():
    return js.cuboid(1.0, 2.0, 3.0)


def _tetrahedron():
    return js.convex_hull([(10, 10, 10), (10, -10, -10), (-10, 10, -10), (-10, -10, 10)])


def _shape(mesh):
    return mesh.vertices, mesh.triangles


def _written(path):
    data = Path(path).read_bytes()
    assert data
    # the STEP header holds the time of writing
    return re.sub(rb"'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d'", b"'TIME'", data)


def _viewer(path):
    viewers = pytest.importorskip("jef_scad.viewers")
    view = viewers.MeshViewer(path)
    return view._mesh_msgpack, view._mesh_json


# name -> the call, with the path as its only argument
WRITERS = {
    "Node.export_step": lambda p: _box().export_step(p),
    "Node.export_stl": lambda p: _box().export_stl(p),
    "Node.export_obj": lambda p: _box().export_obj(p),
    "Mesh.export_stl": lambda p: _box().mesh().export_stl(p),
    "Mesh.export_obj": lambda p: _box().mesh().export_obj(p),
}
FONT_READERS = {
    "font_glyph": lambda p: repr(js.font_glyph(p, "A")),
    "font_text": lambda p: repr(js.font_text(p, "12")),
    "dice.engrave_labels": lambda p: repr(dice.engrave_labels(_tetrahedron(), {0: "1"}, p)),
    "dice.vertex_label_layout": lambda p: repr(
        [(s, s.path) for s in dice.vertex_label_layout(_tetrahedron(), {0: "1"}, p)]
    ),
    "dice.engrave_vertex_labels": lambda p: repr(
        dice.engrave_vertex_labels(_tetrahedron(), {0: "1"}, p)
    ),
    "dice.face_preview": lambda p: repr(dice.face_preview(_tetrahedron(), 0, "1", p)),
}
MESH_READERS = {
    "read_stl": lambda p: _shape(js.read_stl(p)),
    "read_obj": lambda p: _shape(js.read_obj(p)),
    "viewers.MeshViewer": _viewer,
}
READERS = FONT_READERS | MESH_READERS
ALL = WRITERS | READERS


def _input_file(name, folder):
    """A file in ``folder`` that the reader ``name`` accepts."""
    if name in FONT_READERS:
        return Path(shutil.copy(FONT, folder / "font.ttf"))
    if name == "read_obj":
        _box().export_obj(str(folder / "box.obj"))
        return folder / "box.obj"
    _box().export_stl(str(folder / "box.stl"))
    return folder / "box.stl"


@pytest.mark.parametrize("folder", ["plain", ODD_FOLDER], ids=["plain", "odd"])
@pytest.mark.parametrize("name", WRITERS)
def test_a_writer_takes_str_and_path(tmp_path, name, folder):
    where = tmp_path / folder
    where.mkdir()
    WRITERS[name](str(where / "as str"))
    WRITERS[name](where / "as path")
    assert _written(where / "as path") == _written(where / "as str")


@pytest.mark.parametrize("folder", ["plain", ODD_FOLDER], ids=["plain", "odd"])
@pytest.mark.parametrize("name", READERS)
def test_a_reader_takes_str_and_path(tmp_path, name, folder):
    where = tmp_path / folder
    where.mkdir()
    path = _input_file(name, where)
    assert READERS[name](path) == READERS[name](str(path))


@pytest.mark.parametrize("bad", [7, b"bytes"], ids=["int", "bytes"])
@pytest.mark.parametrize("name", ALL)
def test_another_type_is_a_type_error(name, bad):
    if name == "viewers.MeshViewer":
        pytest.importorskip("jef_scad.viewers")
    with pytest.raises(TypeError):
        ALL[name](bad)


@pytest.mark.parametrize("name", ALL)
def test_a_missing_file_or_folder_is_a_runtime_error(tmp_path, name):
    missing = tmp_path / "missing" / "file"
    messages = []
    for path in (str(missing), missing):
        with pytest.raises(RuntimeError) as caught:
            ALL[name](path)
        messages.append(str(caught.value))
    assert messages[0] == messages[1]
    if name == "Node.export_step":
        assert messages[0].startswith(f"cannot write {missing}: ")


def test_no_stub_path_argument_takes_only_str():
    stub = Path(js.__file__).with_name("_jef_scad.pyi").read_text(encoding="utf-8")
    kinds = {"str": [], "_Path": []}
    for node in ast.walk(ast.parse(stub)):
        if isinstance(node, ast.FunctionDef):
            for arg in node.args.args:
                if arg.arg in ("path", "font_path") and ast.unparse(arg.annotation) in kinds:
                    kinds[ast.unparse(arg.annotation)].append(node.name)
    assert not kinds["str"]
    assert len(kinds["_Path"]) == 9
