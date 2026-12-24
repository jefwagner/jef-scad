"""The `{example}` directive: a page's code, then its output, error and picture.

`examples.py` describes the block and runs it; `render.py` draws the picture. Pictures are
written beside Sphinx's doctrees, in the build folder, never in the source.
"""

import os
import tempfile
from pathlib import Path

import examples
import render
from docutils import nodes
from sphinx.application import Sphinx
from sphinx.util.docutils import SphinxDirective


def _results(env, page: Path) -> list[examples.Example]:
    """The page's examples, run once when its first block is read."""
    results = env.temp_data.get("examples")
    if results is None:
        with tempfile.TemporaryDirectory() as folder:
            results = examples.run_page(page, Path(folder))
        env.temp_data["examples"] = results
    return results


class ExampleDirective(SphinxDirective):
    has_content = True

    def run(self) -> list[nodes.Node]:
        page = Path(self.env.doc2path(self.env.docname))
        count = self.env.temp_data.get("examples_seen", 0)
        self.env.temp_data["examples_seen"] = count + 1
        try:
            example = _results(self.env, page)[count]
        except (examples.ExampleError, IndexError) as error:
            raise self.error(f"example failed: {error}") from error
        for name in ("examples.py", "render.py", "example_directive.py"):
            self.env.note_dependency(str(Path(__file__).with_name(name)))
        if "file" in example.options:
            self.env.note_dependency(str(examples.ROOT / example.options["file"].split()[0]))

        out: list[nodes.Node] = [nodes.literal_block(example.code, example.code, language="python")]
        for text, kind in ((example.output, "output"), (example.error, "error")):
            if text:
                block = nodes.literal_block(text, text.rstrip("\n"), language="text")
                out.append(nodes.container("", block, classes=["example-result", kind]))
        if example.shown is not None:
            out.append(self._picture(example))
        return out

    def _picture(self, example: examples.Example) -> nodes.Node:
        name = f"{self.env.docname.replace('/', '-')}-{example.number}.png"
        target = Path(self.env.doctreedir) / "pictures" / name
        options = example.options
        try:
            render.draw(example.shown, target, options.get("view", ""), options.get("edges", ""))
        except Exception as error:
            raise self.error(f"{example.where}: no picture: {error}") from error
        uri = Path(os.path.relpath(target, Path(self.env.doc2path(self.env.docname)).parent))
        image = nodes.image(uri=uri.as_posix(), alt=options["alt"], classes=["part"])
        return image


def setup(app: Sphinx) -> dict[str, object]:
    app.add_directive("example", ExampleDirective)
    return {"version": "1", "parallel_read_safe": True, "parallel_write_safe": True}
