"""`THIRD-PARTY-LICENSES` names what the wheel links: the crates and the Rust version.

`notes/third-party-licenses.md` says how the file is made. This check reads only files in
the repo, so it needs neither cargo nor the network.
"""

import re
import tomllib
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
LOCK = "Cargo.lock"
NOTICES = "THIRD-PARTY-LICENSES"
WORKFLOW = ".github/workflows/wheels.yml"
HOW = "Update THIRD-PARTY-LICENSES as notes/third-party-licenses.md describes."

# In Cargo.lock, but run only while building: they leave no code in the extension. A
# version change here needs no new notice. `Cargo.lock` doesn't mark them, so a new crate
# fails the check until it gets a notice or, if `cargo tree` shows it is one of these, a
# place in this set.
BUILD_ONLY = {
    "autocfg",
    "heck",
    "indoc",
    "proc-macro2",
    "pyo3-build-config",
    "pyo3-macros",
    "pyo3-macros-backend",
    "quote",
    "rustversion",
    "syn",
    "target-lexicon",
    "unicode-ident",
}


def crate_problems(lock: str, notices: str) -> list[str]:
    """What differs between the linked crates and the crates with a notice."""
    # our own package is the one with no source
    packages = [p for p in tomllib.loads(lock)["package"] if "source" in p]
    linked = {(p["name"], p["version"]) for p in packages if p["name"] not in BUILD_ONLY}
    # the contents list, "  libc 0.2.191: MIT", then a heading over each notice
    listed = set(re.findall(r"^  ([\w-]+) (\d\S*): ", notices, re.M))
    headed = set(re.findall(r"^=+\n([\w-]+) (\d\S*)\nLicense: ", notices, re.M))
    problems = [f"{n} {v} is linked but has no notice" for n, v in sorted(linked - headed)]
    problems += [f"{n} {v} has a notice but isn't linked" for n, v in sorted(headed - linked)]
    problems += [
        f"{n} {v} is in only one of the contents list and the notices"
        for n, v in sorted(listed ^ headed)
    ]
    return problems


def rust_problems(workflow: str, notices: str) -> list[str]:
    """Whether CI builds the wheels with the Rust the notices were made for."""
    built = re.findall(r"^\s*RUST_VERSION:\s*[\"']?([\w.-]+)", workflow, re.M)
    noticed = re.findall(r"^  Rust standard library (\S+): ", notices, re.M)
    if len(built) != 1 or len(noticed) != 1:
        return [f"expected one Rust version in each file, found {built} and {noticed}"]
    if built != noticed:
        return [f"the wheels are built with Rust {built[0]}; the notices are for {noticed[0]}"]
    return []


def _read(name: str) -> str:
    path = ROOT / name
    if not path.is_file():
        pytest.skip(f"{name} isn't here (it isn't in the sdist)")
    return path.read_text(encoding="utf-8")


def test_each_linked_crate_has_its_notice():
    problems = crate_problems(_read(LOCK), _read(NOTICES))
    assert not problems, "\n".join([*problems, HOW])


def test_the_notices_are_for_the_rust_that_builds_the_wheels():
    problems = rust_problems(_read(WORKFLOW), _read(NOTICES))
    assert not problems, "\n".join([*problems, HOW])


def _swap(text: str, old: str, new: str) -> str:
    assert text.count(old) == 1, f"{old!r} is there {text.count(old)} times"
    return text.replace(old, new)


NEW_CRATE = '\n[[package]]\nname = "newcrate"\nversion = "1.2.3"\nsource = "registry"\n'
RYU = 'name = "ryu"\nversion = "1.0.23"'


@pytest.mark.parametrize(
    "change, expected",
    [
        (lambda lock: lock + NEW_CRATE, ["newcrate 1.2.3 is linked but has no notice"]),
        (
            lambda lock: re.sub(r'\[\[package\]\]\nname = "ryu"\n(?:.+\n)+', "", lock),
            ["ryu 1.0.23 has a notice but isn't linked"],
        ),
        (
            lambda lock: _swap(lock, RYU, 'name = "ryu"\nversion = "1.0.24"'),
            [
                "ryu 1.0.24 is linked but has no notice",
                "ryu 1.0.23 has a notice but isn't linked",
            ],
        ),
    ],
    ids=["added", "removed", "version"],
)
def test_a_changed_crate_is_found(change, expected):
    lock, notices = _read(LOCK), _read(NOTICES)
    assert crate_problems(change(lock), notices) == expected


def test_a_changed_rust_version_is_found():
    workflow, notices = _read(WORKFLOW), _read(NOTICES)
    changed = re.sub(r'RUST_VERSION: ".*"', 'RUST_VERSION: "1.999.0"', workflow)
    assert changed != workflow
    (problem,) = rust_problems(changed, notices)
    assert "Rust 1.999.0" in problem
