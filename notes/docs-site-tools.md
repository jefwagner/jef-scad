# The docs site: which tools, and why

Run `agent/2026-12-24-docs-site`, 2026-12-24 (`goal-2026-12-24-docs-site.md`).

**The reference: `sphinx-autoapi` 3.9.** Tried first on `jef_scad.Node`, `jef_scad.difference` and
`jef_scad.dice`, as decision 2 asks, and it does the job. It reads `_jef_scad.pyi` as it is, follows
the imports in `__init__.py`, so a name is documented as `jef_scad.Node`, and reads the Python
modules beside it. Nothing is imported, so the reference builds without the compiled module.

- Its generated pages (one per module, alphabetical) are off (`autoapi_generate_api_docs = False`).
  The pages in `docs/reference/` ask for each name with an `autoapi…` directive, in the order a
  reader needs. `tests/test_docs_site.py` fails when a public name is missing.
- `docs/conf.py` rewrites the private type names (`_Point3`, `_Face`) for the reader.
- It takes a class's constructor from `__init__`; the stub's classes have `__new__`, so `Color` and
  `Path2D` name their arguments in the page.

**The pictures: `docs/_ext/render.py`, about 200 lines on numpy.** `Mesh.to_viewer_payload()`
already holds the triangles, the smooth normals and the part's own edges, so what was missing is a
depth buffer and lines. Matplotlib sorts whole triangles, which draws holes and engravings wrong; a
VTK or a browser needs system packages or a display. A picture takes about a second.

**The examples: `docs/_ext/examples.py`.** One parser and one runner, used by the build and by the
tests, so the page can't show code that wasn't run. It doesn't need Sphinx, so the examples are
tested wherever the tests run; only building the site needs the `docs` group.
