"""The package's metadata, its extras and its license files.

`pip install jef-scad` installs jef-scad alone; `jef_scad.viewers` needs the `viewer` extra
and says so when it is missing.
"""

import importlib
import sys
import tomllib
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]


def _project() -> dict:
    return tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))["project"]


def test_the_package_has_no_required_dependencies():
    project = _project()
    assert project["dependencies"] == []
    extra = project["optional-dependencies"]["viewer"]
    assert {d.split(">")[0] for d in extra} == {"anywidget", "msgpack"}


def test_the_license_files_exist():
    project = _project()
    assert project["license"] == "MIT"
    assert set(project["license-files"]) == {"LICENSE", "THIRD-PARTY-LICENSES"}
    for name in project["license-files"]:
        assert (ROOT / name).read_text(encoding="utf-8").strip(), f"{name} is empty"


@pytest.mark.parametrize("missing", ["anywidget", "traitlets"])
def test_viewers_without_the_extra_name_it(monkeypatch, missing):
    import jef_scad

    # monkeypatch puts the module and the package's attribute back afterwards
    monkeypatch.setitem(sys.modules, missing, None)  # makes `import <missing>` fail
    if hasattr(jef_scad, "viewers"):
        monkeypatch.delattr(jef_scad, "viewers")
    monkeypatch.delitem(sys.modules, "jef_scad.viewers", raising=False)
    with pytest.raises(ImportError, match=r'pip install "jef-scad\[viewer\]"'):
        importlib.import_module("jef_scad.viewers")


def test_the_loaded_extension_is_the_abi3_build():
    # An extension built for one Python version, left over from before abi3, is imported
    # ahead of the abi3 one, so a rebuild would have no effect.
    import jef_scad._jef_scad as ext

    name = Path(ext.__file__).name
    assert "cpython-" not in name and ".cp3" not in name, f"delete the stale {ext.__file__}"
