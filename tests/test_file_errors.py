"""A file that can't be read or written: `RuntimeError`, and the message names the path."""

import pytest

import jef_scad as js

READERS = {
    "read_stl": js.read_stl,
    "read_obj": js.read_obj,
    "font_glyph": lambda p: js.font_glyph(p, "A"),
    "font_text": lambda p: js.font_text(p, "A"),
}
WRITERS = {
    "Node.export_step": lambda p: js.cuboid(1, 1, 1).export_step(p),
    "Node.export_stl": lambda p: js.cuboid(1, 1, 1).export_stl(p),
    "Node.export_stl, ASCII": lambda p: js.cuboid(1, 1, 1).export_stl(p, binary=False),
    "Node.export_obj": lambda p: js.cuboid(1, 1, 1).export_obj(p),
    "Mesh.export_stl": lambda p: js.cuboid(1, 1, 1).mesh().export_stl(p),
    "Mesh.export_obj": lambda p: js.cuboid(1, 1, 1).mesh().export_obj(p),
}


def _message(call, path):
    with pytest.raises(RuntimeError) as caught:
        call(path)
    return str(caught.value)


@pytest.mark.parametrize("name", READERS)
def test_a_missing_file_is_named(tmp_path, name):
    missing = tmp_path / "no such file é"
    message = _message(READERS[name], missing)
    assert message.startswith("cannot read ") and str(missing) in message


@pytest.mark.parametrize("name", WRITERS)
def test_a_missing_folder_is_named(tmp_path, name):
    target = tmp_path / "no such folder" / "part"
    assert _message(WRITERS[name], target).startswith(f"cannot write {target}: ")


@pytest.mark.parametrize("name", READERS | WRITERS)
def test_a_folder_in_place_of_the_file_is_named(tmp_path, name):
    assert str(tmp_path) in _message((READERS | WRITERS)[name], tmp_path)
