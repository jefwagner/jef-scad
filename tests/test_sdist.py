"""The source distribution holds what building and testing need, and nothing else.

`[tool.maturin] exclude` in `pyproject.toml` leaves out the notes, the container, CI and
the agent and planning files. The list below is exact, so a new top-level file in the repo
fails here until someone decides whether the sdist should carry it.
"""

import shutil
import subprocess
import tarfile
import tomllib
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]

# maturin writes PKG-INFO; the rest are the repo's own
TOP_LEVEL = {
    "Cargo.lock",
    "Cargo.toml",
    "LICENSE",
    "PKG-INFO",
    "README.md",
    "THIRD-PARTY-LICENSES",
    "examples",
    "pyproject.toml",
    "python",
    "spec",
    "src",
    "tests",
}


@pytest.fixture(scope="module")
def sdist_names(tmp_path_factory):
    maturin = shutil.which("maturin")
    if maturin is None or shutil.which("cargo") is None:
        pytest.skip("building the sdist needs maturin and cargo")
    out = tmp_path_factory.mktemp("sdist")
    run = subprocess.run(
        [maturin, "sdist", "--out", str(out)], cwd=ROOT, capture_output=True, text=True
    )
    assert run.returncode == 0, run.stderr
    (archive,) = out.glob("*.tar.gz")
    with tarfile.open(archive) as tar:
        names = [m.name for m in tar.getmembers() if m.isfile()]
    prefixes = {n.split("/", 1)[0] for n in names}
    assert prefixes == {archive.name.removesuffix(".tar.gz")}
    return {n.split("/", 1)[1] for n in names}


def test_the_sdist_holds_exactly_the_chosen_top_level(sdist_names):
    top = {n.split("/", 1)[0] for n in sdist_names}
    assert not top - TOP_LEVEL, f"not meant for the sdist: {sorted(top - TOP_LEVEL)}"
    assert not TOP_LEVEL - top, f"missing from the sdist: {sorted(TOP_LEVEL - top)}"


def test_the_sdist_holds_every_source_and_test_file(sdist_names):
    skip = {"__pycache__", ".mypy_cache", ".pytest_cache"}
    built = {".so", ".pyd", ".pyc"}
    for folder in ("src", "python", "tests", "spec", "examples"):
        wanted = {
            p.relative_to(ROOT).as_posix()
            for p in (ROOT / folder).rglob("*")
            if p.is_file() and p.suffix not in built and not skip & set(p.parts)
        }
        missing = wanted - sdist_names
        assert not missing, f"missing from the sdist: {sorted(missing)}"


def test_the_sdist_carries_no_build_output(sdist_names):
    built = [n for n in sdist_names if n.endswith((".so", ".pyd", ".pyc"))]
    assert not built


def test_the_exclusions_are_for_the_sdist_only():
    # an exclusion without `format` would also apply to the wheel
    config = tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))
    for entry in config["tool"]["maturin"]["exclude"]:
        assert entry["format"] == "sdist", entry
