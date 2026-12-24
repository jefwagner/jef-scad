# The site

Pages in Markdown (MyST), built with Sphinx and the furo theme. From the repo's root, with a Rust
toolchain and [uv](https://docs.astral.sh/uv/):

```sh
uv sync --group docs
uv run --no-sync sphinx-build -W --keep-going -d /tmp/jef-scad-docs/doctrees docs /tmp/jef-scad-docs/html
```

Then open `/tmp/jef-scad-docs/html/index.html` in a browser. Keep the output outside the repo.

- `_ext/examples.py` says how to write an `{example}`: Python that the page shows, the tests run,
  and the build draws. Plain Python fences aren't allowed, so that nothing on the site is untested.
- The API reference is made from `python/jef_scad/_jef_scad.pyi` and the docstrings of
  `dice.py` and `viewers.py`. A new public name needs a line in a page under `reference/`.
- Text that `README.md` already has is included from it, between its `docs:` comments.
- `tests/test_docs_examples.py` runs the examples; `tests/test_docs_site.py` builds the site.
