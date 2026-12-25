"""Exporting an empty result raises, as meshing one does, and writes nothing."""

import pytest

import jef_scad as js

EMPTY = {
    "intersection": lambda: js.intersection(js.sphere(1), js.sphere(1).translate(9, 0, 0)),
    "difference": lambda: js.difference(
        js.cuboid(1, 1, 1), js.cuboid(3, 3, 3).translate(-1, -1, -1)
    ),
}
EXPORTS = ["export_step", "export_stl", "export_obj"]


@pytest.mark.parametrize("export", EXPORTS)
@pytest.mark.parametrize("name", EMPTY)
def test_an_empty_result_is_not_exported(tmp_path, name, export):
    node = EMPTY[name]()
    assert node.num_solids() == 0
    with pytest.raises(RuntimeError, match="empty"):
        node.mesh()
    new, old = tmp_path / "new", tmp_path / "old"
    old.write_bytes(b"keep me")
    for path in (new, old):
        with pytest.raises(RuntimeError, match="empty"):
            getattr(node, export)(path)
    assert not new.exists()
    assert old.read_bytes() == b"keep me"
