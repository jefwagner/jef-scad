# todo

Session goal: R7, the beta's docs (order item 11), from the brief
`notes/from-control/brief-2026-12-19-r7-docs.md`. These are hand-written `.pyi` stubs
checked by `mypy.stubtest`, and a README whose examples run in the suite. The work is on
branch `agent/r7-docs` from `dev` 01e9546, and ends with a PR into `dev`, which is never
merged here. There are no API changes. Any API warts go to `backlog.md`.

Decided in planning (jef, 2026-12-19):
- Docstrings go in the stubs only, so editors show them. `help()` keeps the module's own
  docstrings, as it does today (10 of 77 names). Rust `///` docstrings are deferred
  until a crates.io release, with a way to keep them consistent with the stubs.
  Record this in `backlog.md`.
- The brief's six suggested items are merged into four. Decision 5's header fix is
  part of item 4.

- [x] **Stubs for the extension module.** Add `python/jefscad/_jefscad.pyi` and
      `python/jefscad/py.typed`, so editors know the API:
      - every public class, method, function and constant of `_jefscad` (77 names,
        plus `__version__`) has a typed signature and a docstring of at least one
        line;
      - the stubs describe the API as it is;
      - `maturin build --release` puts both files in the wheel (list its contents).
- [ ] **The stubtest check.** Add a test that runs `mypy.stubtest` against the built
      `jefscad._jefscad`, so a stub that drifts from the module fails the suite:
      - mypy goes in the dev group only (`pyproject.toml` and `uv.lock`, with jef's
        approval at that step);
      - the test is skipped with `pytest.importorskip("mypy")`;
      - the allowlist holds only what stubtest can't see, each line with a reason;
      - any drift found is fixed in the stub.
- [ ] **The README and its examples test.** Add `README.md` at the root, with
      `readme = "README.md"` in `pyproject.toml`, holding:
      - what jefscad is;
      - install: `pip install jefscad` (live from the beta release, R8b), and from
        source with maturin;
      - a quickstart: primitives and booleans, STEP export, a mesh to STL, `faces()`
        and the volume;
      - the supported matrix, summarized (R6): the grid's result, the named errors
        that remain in the beta, and a link to `notes/grid-2026-12.md`;
      - the beta's status in one line, and links to the spec.

      A test extracts every Python block and runs it, with files written to
      `tmp_path` and no OCP or viewers.
- [ ] **Docs and close:**
      - `notes/remaining-work.md`: R7 and item 11 done;
      - `notes/state-2026-12.md`: the docs rows;
      - `backlog.md`: the README part closed; LICENSE and DEVELOPMENT.md left; the
        Rust-docstrings deferral; any API warts;
      - `AGENTS.md`: Status, and the stubtest check in its test commands;
      - the G-6 and G-7 headers in `tests/grid_xfail.toml` made to match their lines
        (comments only);
      - `close-chunk`: its changelog entry names `brief-2026-12-19-r7-docs.md`, and
        the same commit deletes `notes/from-control/`;
      - the PR via `gh`.

Checks:
- `cargo test --release` (281 passed, 2 ignored), clippy and fmt, as at the base;
- `pytest`: 0 failed, with the two new tests passing;
- `pytest -m grid`: 8383 passed, 5 xfailed;
- both suites under 15 min.
