"""Every example on the documentation site runs, and does what its page says.

`docs/_ext/examples.py` finds and runs the `{example}` blocks; the site's build uses the same
code. Drawing them is the build's part (`tests/test_docs_site.py`).
"""

import re
import sys
from pathlib import Path

import pytest

DOCS = Path(__file__).resolve().parents[1] / "docs"
if not DOCS.is_dir():
    pytest.skip("no docs/ here: the sdist leaves it out", allow_module_level=True)
sys.path.insert(0, str(DOCS / "_ext"))

import examples  # noqa: E402

SLOW = {"tutorials/knob.md", "tutorials/nameplate.md"}  # over 2 s


def _pages():
    for page in examples.pages():
        if examples.read_page(page):
            name = page.relative_to(DOCS).as_posix()
            yield pytest.param(page, id=name, marks=[pytest.mark.slow] * (name in SLOW))


@pytest.mark.parametrize("page", list(_pages()))
def test_the_examples_of_a_page_run(page, tmp_path):
    for example in examples.run_page(page, tmp_path):
        if "show" in example.options:
            assert type(example.shown).__name__ in ("Node", "Mesh", "Path2D"), example.where


def test_no_page_has_python_that_is_not_an_example():
    untested = [
        f"{page.relative_to(DOCS).as_posix()}: {fence}"
        for page in examples.pages()
        for fence in re.findall(r"^\s*(?:```|~~~|:::)\s*\{?(?:python|py|code|code-block)\b.*", page.read_text(encoding="utf-8"), re.M | re.I)
    ]
    assert not untested, "write it as an {example}, which the tests run"


def test_a_wrong_example_is_an_error(tmp_path, monkeypatch):
    monkeypatch.setattr(examples, "DOCS", tmp_path)
    page = tmp_path / "page.md"
    for number, (block, message) in enumerate({
        "1 / 0": "ZeroDivisionError",
        ":raises: ValueError\n1 / 0": "ZeroDivisionError",
        ":raises: ValueError\nx = 1": "no ValueError",
        "print(1)": "don't match",
        ":show: 1": "alt text",
        ":shw: 1": "unknown options",
    }.items()):
        page.write_text(f"```{{example}}\n{block}\n```\n", encoding="utf-8")
        folder = tmp_path / str(number)
        folder.mkdir()
        with pytest.raises(examples.ExampleError, match=message):
            examples.run_page(page, folder)
