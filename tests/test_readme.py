"""README.md's examples run, PyPI shows it, and its links name files in the repo."""

import re
import tomllib
import traceback
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
README = ROOT / "README.md"
REPO_LINK = re.compile(r"https://github\.com/jefwagner/jef-scad/(?:blob|tree)/main/([^)\s#\"'>]+)")


def _python_blocks() -> list[str]:
    return re.findall(r"^```python\n(.*?)^```", README.read_text(encoding="utf-8"), re.M | re.S)


def test_every_python_block_in_the_readme_runs(tmp_path, monkeypatch):
    blocks = _python_blocks()
    assert len(blocks) >= 2, f"expected the quickstart's blocks, found {len(blocks)}"
    monkeypatch.chdir(tmp_path)
    namespace: dict[str, object] = {"__name__": "readme"}
    for number, block in enumerate(blocks, start=1):
        try:
            exec(compile(block, f"README.md block {number}", "exec"), namespace)
        except Exception:
            first = block.strip().splitlines()[0]
            raise AssertionError(
                f"README.md block {number} ({first!r}) failed:\n{traceback.format_exc()}"
            ) from None
    for name in ("part.step", "part.stl", "knob.step"):
        written = tmp_path / name
        assert written.is_file() and written.stat().st_size > 0, f"{name} not written"


def test_pyproject_uses_the_readme():
    project = tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))["project"]
    assert project.get("readme") == "README.md"


def test_readme_links_name_files_in_the_repo():
    paths = REPO_LINK.findall(README.read_text(encoding="utf-8"))
    assert paths, "no links into the repo"
    if not (ROOT / "notes").exists():  # an unpacked sdist, which leaves the notes out
        paths = [p for p in paths if not p.startswith("notes/")]
    missing = [p for p in paths if not (ROOT / p.rstrip("/")).exists()]
    assert not missing, f"README links to paths that don't exist: {missing}"
