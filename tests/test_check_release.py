"""scripts/check_release.py stops a release that is the wrong commit, tag or set of files."""

import importlib.util
import subprocess
import sys
import tomllib
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "check_release.py"
if not SCRIPT.exists():
    pytest.skip("an unpacked sdist leaves scripts/ out", allow_module_level=True)

_spec = importlib.util.spec_from_file_location("check_release", SCRIPT)
check_release = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(check_release)

WHEELS = {
    "Linux x86_64": "jef_scad-0.1.0-cp312-abi3-manylinux_2_28_x86_64.whl",
    "Linux aarch64": "jef_scad-0.1.0-cp312-abi3-manylinux_2_28_aarch64.whl",
    "macOS x86_64": "jef_scad-0.1.0-cp312-abi3-macosx_10_12_x86_64.whl",
    "macOS arm64": "jef_scad-0.1.0-cp312-abi3-macosx_11_0_arm64.whl",
    "Windows amd64": "jef_scad-0.1.0-cp312-abi3-win_amd64.whl",
}
FILES = {**WHEELS, "sdist": "jef_scad-0.1.0.tar.gz"}


def _git(root, *args):
    identity = ["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"]
    subprocess.run(["git", *identity, *args], cwd=root, check=True, capture_output=True)


def _versions(root, python="0.1.0", rust="0.1.0"):
    root.mkdir(exist_ok=True)
    (root / "pyproject.toml").write_text(f'[project]\nname = "jef-scad"\nversion = "{python}"\n')
    (root / "Cargo.toml").write_text(f'[package]\nname = "jef_scad"\nversion = "{rust}"\n')
    return root


@pytest.fixture
def repo(tmp_path):
    root = _versions(tmp_path / "repo")
    _git(root, "init", "-b", "main")
    _git(root, "add", ".")
    _git(root, "commit", "-m", "release")
    return root


@pytest.fixture
def dist(tmp_path):
    folder = tmp_path / "dist"
    folder.mkdir()
    for name in FILES.values():
        (folder / name).touch()
    return folder


@pytest.fixture
def source(tmp_path):
    return _versions(tmp_path / "source")


# The commit


def test_a_release_commit_passes(repo):
    assert check_release.check_source(repo, "v0.1.0", "main") == []


def test_a_rehearsal_needs_no_tag(repo):
    assert check_release.check_source(repo, None, "main") == []


def test_an_older_commit_on_main_passes(repo):
    _git(repo, "commit", "--allow-empty", "-m", "later")
    _git(repo, "checkout", "--detach", "HEAD~1")
    assert check_release.check_source(repo, "v0.1.0", "main") == []


def test_the_versions_must_agree(repo):
    _versions(repo, rust="0.1.1")
    (problem,) = check_release.check_source(repo, "v0.1.0", "main")
    assert "0.1.0" in problem and "0.1.1" in problem


@pytest.mark.parametrize("tag", ["v0.1.1", "0.1.0", "v0.1.0rc1"])
def test_the_tag_must_be_the_version(repo, tag):
    (problem,) = check_release.check_source(repo, tag, "main")
    assert repr(tag) in problem and "v0.1.0" in problem


def _leave_main(repo):
    _git(repo, "checkout", "-b", "other")
    _git(repo, "commit", "--allow-empty", "-m", "not on main")


def test_the_commit_must_be_on_main(repo):
    _leave_main(repo)
    (problem,) = check_release.check_source(repo, "v0.1.0", "main")
    assert "isn't on main" in problem


def test_every_problem_is_reported(repo):
    _leave_main(repo)
    assert len(check_release.check_source(repo, "v0.1.1", "main")) == 2


# The files


def test_five_wheels_and_the_sdist_pass(source, dist):
    assert check_release.check_files(source, dist) == []


@pytest.mark.parametrize("which", FILES)
def test_a_missing_file_is_named(source, dist, which):
    (dist / FILES[which]).unlink()
    (problem,) = check_release.check_files(source, dist)
    assert which in problem


@pytest.mark.parametrize(
    "name", ["jef_scad-0.1.0-cp312-abi3-manylinux_2_35_x86_64.whl", "notes.txt"]
)
def test_an_extra_file_is_refused(source, dist, name):
    (dist / name).touch()
    (problem,) = check_release.check_files(source, dist)
    assert name in problem


def test_another_version_is_refused(source, dist):
    (dist / FILES["sdist"]).rename(dist / "jef_scad-0.0.9.tar.gz")
    problems = check_release.check_files(source, dist)
    assert len(problems) == 2
    assert any("jef_scad-0.0.9.tar.gz" in p for p in problems)
    assert any("sdist" in p for p in problems)


@pytest.mark.parametrize("tags", ["cp312-cp312-manylinux_2_28_x86_64", "cp312-abi3-linux_x86_64"])
def test_only_abi3_manylinux_wheels_count(source, dist, tags):
    wrong = f"jef_scad-0.1.0-{tags}.whl"
    (dist / WHEELS["Linux x86_64"]).rename(dist / wrong)
    problems = check_release.check_files(source, dist)
    assert len(problems) == 2
    assert any(wrong in p for p in problems)
    assert any("Linux x86_64" in p for p in problems)


# The command, and this repo


def _run(root, dist):
    command = [sys.executable, str(SCRIPT), "--root", str(root), "files", str(dist)]
    return subprocess.run(command, capture_output=True, text=True)


def test_the_command_exits_with_1_and_prints_the_problems(source, dist):
    good = _run(source, dist)
    assert good.returncode == 0, good.stderr
    (dist / FILES["sdist"]).unlink()
    bad = _run(source, dist)
    assert bad.returncode == 1
    assert "sdist" in bad.stderr


def test_this_repo_has_one_version():
    python = tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))
    rust = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    assert python["project"]["version"] == rust["package"]["version"]
