"""The documentation site builds without a warning, and its reference holds every public name."""

import inspect
import re
import subprocess
import sys
from pathlib import Path

import pytest

import jef_scad
from jef_scad import dice

DOCS = Path(__file__).resolve().parents[1] / "docs"
if not DOCS.is_dir():
    pytest.skip("no docs/ here: the sdist leaves it out", allow_module_level=True)
for package in ("sphinx", "furo", "myst_parser", "autoapi"):
    pytest.importorskip(package, reason="needs the docs group: uv sync --group docs")

pytestmark = pytest.mark.slow


@pytest.fixture(scope="module")
def site(tmp_path_factory):
    folder = tmp_path_factory.mktemp("site")
    command = [sys.executable, "-m", "sphinx", "-W", "--keep-going", "-q", "-j", "auto"]
    command += ["-d", str(folder / "doctrees"), str(DOCS), str(folder / "html")]
    run = subprocess.run(command, capture_output=True, text=True)
    assert run.returncode == 0, run.stdout + run.stderr
    return folder / "html"


def _entries(site: Path) -> dict[str, bool]:
    """The reference's names, each with whether a description follows it."""
    found = {}
    for page in (site / "reference").glob("*.html"):
        html = page.read_text(encoding="utf-8")
        for name, rest in re.findall(r'<dt[^>]* id="(jef_scad[^"]*)">(.*?</dt>\s*<dd>.{0,40})', html, re.S):
            found[name] = bool(re.search(r"</dt>\s*<dd><p>\s*\S", rest))
    return found


def _public_names() -> list[str]:
    viewers = pytest.importorskip("jef_scad.viewers", exc_type=ImportError)
    shown = [n for n, value in vars(viewers).items() if _defined_in(viewers, n, value)]
    return (
        [f"jef_scad.{n}" for n in jef_scad.__all__]
        + [f"jef_scad.dice.{n}" for n in dice.__all__]
        + [f"jef_scad.viewers.{n}" for n in shown]
    )


def _defined_in(module, name: str, value: object) -> bool:
    if name.startswith("_") or inspect.ismodule(value):
        return False
    return getattr(value, "__module__", module.__name__) == module.__name__


def test_every_public_name_is_in_the_reference_with_a_description(site):
    names = _public_names()
    assert {"jef_scad.Node", "jef_scad.dice.print_mesh", "jef_scad.viewers.MeshViewer"} <= set(names)
    entries = _entries(site)
    assert not [n for n in names if n not in entries], "not in the reference"
    assert not [n for n in names if not entries[n]], "no description"


def test_every_public_method_is_in_the_reference_with_a_description(site):
    entries = _entries(site)
    classes = {f"jef_scad.{n}": getattr(jef_scad, n) for n in ("Color", "Path2D", "Node", "Mesh")}
    classes["jef_scad.dice.FaceFrame"] = dice.FaceFrame
    fields = {f"jef_scad.dice.FaceFrame.{f}" for f in dice.FaceFrame.__dataclass_fields__}
    names = {f"{c}.{m}" for c, cls in classes.items() for m in vars(cls) if not m.startswith("_")}
    names -= fields  # the class's own description covers them
    assert not sorted(names - entries.keys()), "not in the reference"
    assert not sorted(n for n in names if not entries[n]), "no description"


def test_the_reference_shows_no_private_name(site):
    for page in (site / "reference").glob("*.html"):
        text = re.sub(r"<[^>]+>", "", page.read_text(encoding="utf-8"))
        assert not re.findall(r"_jef_scad|\b_Point\d|\b_Path\b|\b_Face\b|\bVec\d\b", text), page.name


def test_every_page_is_reachable_from_the_home_page(site):
    seen, todo = set(), ["index.html"]
    while todo:
        page = todo.pop()
        if page in seen:
            continue
        seen.add(page)
        body = (site / page).read_text(encoding="utf-8").split('<article', 1)[-1].split("</article")[0]
        for link in re.findall(r'href="([^":#]+\.html)', body):
            todo.append((site / page).parent.joinpath(link).resolve().relative_to(site.resolve()).as_posix())
    pages = {
        p.relative_to(DOCS).with_suffix(".html").as_posix()
        for p in DOCS.rglob("*.md")
        if p != DOCS / "README.md"
    }
    assert not pages - seen, "no link leads to them"
