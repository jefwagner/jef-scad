"""The site's examples: found in the pages, run, and handed to the tests and to the build.

Every Python example on the site is an `{example}` block in a page under `docs/`:

    ```{example}
    :show: plate
    :alt: A plate with a hole
    plate = js.cuboid(40, 30, 5)
    ```

The blocks of one page run in order and share their names, as a reader would type them, in an
empty folder that holds a font, `DejaVuSans.ttf`. `tests/test_docs_examples.py` runs them, and
the build (`example_directive.py`) runs them again for what it shows. No Sphinx is needed here.

Options, each on a line of its own at the top of the block:

- `show`: a `Node`, `Mesh` or `Path2D` to draw below the code, as a Python expression.
- `alt`: the picture's alt text. Needed with `show`.
- `view`: where the picture is seen from, `yaw, pitch` in degrees (`render.VIEW` by default).
- `edges`: `mesh` draws every triangle's edges, to show how fine a mesh is.
- `output`: show what the block prints. A block that prints needs it.
- `raises`: the error the block ends in; its type and message are shown.
- `file`: run and show the README's nth Python block (`README.md 1`); the block has no code.
"""

import contextlib
import io
import os
import re
import shutil
from collections.abc import Iterator
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

DOCS = Path(__file__).resolve().parents[1]
ROOT = DOCS.parent
FONT = ROOT / "tests" / "data" / "DejaVuSans.ttf"
OPTIONS = {"show", "alt", "view", "edges", "output", "raises", "file"}

_BLOCK = re.compile(r"^```\{example\}[ \t]*\n(.*?)^```[ \t]*$", re.M | re.S)
_OPTION = re.compile(r":([a-z]+):[ \t]*(.*)")


@dataclass
class Example:
    """One `{example}` block, and after `run_page`, what came of it."""

    page: Path
    number: int
    line: int
    code: str
    options: dict[str, str]
    output: str = ""
    error: str = ""
    shown: Any = field(default=None, repr=False)

    @property
    def where(self) -> str:
        return f"{self.page.relative_to(DOCS).as_posix()}:{self.line} (example {self.number})"


class ExampleError(Exception):
    """An example that doesn't do what its page says."""


def pages() -> list[Path]:
    """The site's Markdown pages."""
    return sorted(p for p in DOCS.rglob("*.md") if not p.relative_to(DOCS).parts[0].startswith("_"))


def _included(spec: str) -> str:
    name, number = spec.split()
    blocks = re.findall(
        r"^```python\n(.*?)^```", (ROOT / name).read_text(encoding="utf-8"), re.M | re.S
    )
    return blocks[int(number) - 1]


def read_page(page: Path) -> list[Example]:
    """The page's examples, in order."""
    text = page.read_text(encoding="utf-8")
    found = []
    for number, match in enumerate(_BLOCK.finditer(text), start=1):
        lines = match[1].splitlines(keepends=True)
        options = {}
        while lines and (option := _OPTION.fullmatch(lines[0].rstrip("\n"))):
            options[option[1]] = option[2].strip()
            lines.pop(0)
        code = _included(options["file"]) if "file" in options else "".join(lines).strip("\n") + "\n"
        line = text.count("\n", 0, match.start()) + 1
        example = Example(page, number, line, code, options)
        if unknown := options.keys() - OPTIONS:
            raise ExampleError(f"{example.where}: unknown options {sorted(unknown)}")
        if "show" in options and not options.get("alt"):
            raise ExampleError(f"{example.where}: a picture needs alt text")
        found.append(example)
    return found


@contextlib.contextmanager
def _inside(folder: Path) -> Iterator[None]:
    before = Path.cwd()
    os.chdir(folder)
    try:
        yield
    finally:
        os.chdir(before)


def run_page(page: Path, folder: Path) -> list[Example]:
    """Run the page's examples in the empty `folder`; raise `ExampleError` if one is wrong."""
    examples = read_page(page)
    if not examples:
        return examples
    shutil.copy(FONT, folder / FONT.name)
    names: dict[str, Any] = {"__name__": "example"}
    with _inside(folder):
        for example in examples:
            _run(example, names)
    return examples


def _run(example: Example, names: dict[str, Any]) -> None:
    options, printed = example.options, io.StringIO()
    try:
        with contextlib.redirect_stdout(printed):
            exec(compile(example.code, example.where, "exec"), names)
    except Exception as error:
        if type(error).__name__ != options.get("raises"):
            raise ExampleError(f"{example.where}: {type(error).__name__}: {error}") from error
        example.error = f"{type(error).__name__}: {error}"
    else:
        if "raises" in options:
            raise ExampleError(f"{example.where}: no {options['raises']} was raised")
    example.output = printed.getvalue()
    if bool(example.output) != ("output" in options):
        raise ExampleError(f"{example.where}: `output` and what it prints don't match")
    if "show" in options:
        example.shown = eval(options["show"], names)
