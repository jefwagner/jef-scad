"""Sphinx configuration of the jef-scad site. `docs/README.md` says how to build it."""

import re
import sys
import tomllib
from pathlib import Path

from docutils import nodes
from sphinx import addnodes

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "_ext"))

project = "jef-scad"
author = "Jef Wagner"
copyright = "2026, Jef Wagner"
release = tomllib.loads((HERE.parent / "pyproject.toml").read_text(encoding="utf-8"))["project"][
    "version"
]
version = release

extensions = ["myst_parser", "autoapi.extension", "example_directive"]
exclude_patterns = ["README.md", "_ext"]
myst_enable_extensions = ["colon_fence", "deflist"]
myst_heading_anchors = 3

# The reference comes from the stub and the modules' docstrings. The compiled module has no
# docstrings, so nothing here imports it (notes/docs-site-tools.md). Only the names a page
# in reference/ asks for are written out, under the path a user imports them from.
autoapi_type = "python"
autoapi_dirs = ["../python/jef_scad"]
autoapi_file_patterns = ["*.pyi", "*.py"]
autoapi_generate_api_docs = False
autoapi_add_toctree_entry = False
autoapi_python_class_content = "class"
autoapi_member_order = "bysource"
autodoc_member_order = "bysource"
autodoc_typehints = "signature"
toc_object_entries_show_parents = "hide"
default_role = "code"  # the docstrings write code in single backticks


# How the reference writes the types: as a reader would, not as the modules' private names.
_TYPES = {
    "jef_scad._jef_scad.": "~jef_scad.",
    "jef_scad.Path2D": "~jef_scad.Path2D",
    "collections.abc.": "",
    "_Point2": "tuple[float, float]",
    "_Point3": "tuple[float, float, float]",
    "Vec2": "tuple[float, float]",
    "Vec3": "tuple[float, float, float]",
    "_Path": "str | os.PathLike[str]",
    "_Face": "dict",
    "_Contour": "dict",
    "_Quality": "dict",
    "_LegalizeStats": "dict",
    "_RefineStats": "dict",
}


def _readable_types(app, what, name, obj, options, args, returns):
    """The types in a function's signature."""

    def fix(text):
        for private, public in _TYPES.items():
            text = re.sub(rf"(?<![~\w.]){re.escape(private)}" + r"(?!\w)" * (private[-1] != "."), public, text)
        return text

    return (fix(args) if args else args, fix(returns) if returns else returns)


def _readable_property_types(app, doctree):
    """The types of properties and attributes, which that event doesn't see."""
    for signature in doctree.findall(addnodes.desc_signature):
        for text in list(signature.findall(nodes.Text)):
            public = _TYPES.get(text.astext())
            if public:
                text.parent.replace(text, nodes.Text(public.lstrip("~")))


def setup(app):
    app.connect("doctree-read", _readable_property_types)
    app.connect("autodoc-process-signature", _readable_types)


html_theme = "furo"
html_title = "jef-scad"
html_static_path = ["_static"]
html_css_files = ["site.css"]
html_copy_source = False
html_show_sourcelink = False
html_theme_options = {
    "source_repository": "https://github.com/jefwagner/jef-scad/",
    "source_branch": "main",
    "source_directory": "docs/",
}
