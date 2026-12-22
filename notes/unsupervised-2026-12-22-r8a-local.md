# R8a, the local half: license, metadata, a fast test set and the wheel

Status: **done**. Unsupervised run of `goal-2026-12-22-r8a-local.md`, 2026-12-22, on
`agent/2026-12-22-r8a-local` from `dev` at `93f00b0`. Order item 12.

jefscad can now be built and installed as a proper package. `pip install` of the wheel
brings in nothing else, one wheel per platform serves Python 3.12 and later, and the
license and third-party notices ship inside it. There are no license questions: no crate
compiled into the wheel is copyleft, unlicensed or unclear.

**For jef, in this order:**

1. Review and merge this PR.
2. In any older checkout, delete `python/jefscad/_jefscad.cpython-*.so` before
   rebuilding. Python loads that file ahead of the new `abi3` one, so rebuilds would
   silently have no effect. `/workspace` has two of them (3.10 and 3.12). A new test
   fails while the 3.12 one is there.
3. Install the CI workflow: `notes/ci/README.md`. That is R8a's other half.

## Results

| Check | Result |
|---|---|
| `cargo test --release` | 281 passed, 2 ignored, as the base |
| clippy with `-D warnings`, `cargo fmt --check` | clean |
| `pytest` | 3700 passed, 23 skipped, 0 failed; 12 min 28 s |
| `pytest -m grid` | 8383 passed, 5 xfailed, every cell as the base; 13 min 41 s |
| `pytest -m "not slow and not grid"` | 1317 passed, 1 skipped; 1 min 27 s |
| collected ids | every base test and cell still collected; 5 new tests, `tests/test_packaging.py` |
| changes to existing tests | the `slow` marker only |
| the wheel | `jefscad-0.1.0-cp312-abi3-manylinux_2_35_x86_64.whl`, with both license files, the stub and `py.typed`; no required dependencies |
| `smoke_wheel.py` | passes on that wheel with Python 3.12, 3.13, 3.14 and 3.15, and on a wheel built from the unpacked sdist |
| `smoke_wheel.py` on broken copies | fails on all three: extension cut in half, extension missing, a dependency added |
| `notes/ci/wheels.yml` | `actionlint` clean; nothing under `.github/` |
| version number | unchanged, 0.1.0 |

## What was done

- **License.** `LICENSE` (MIT) and `THIRD-PARTY-LICENSES`, declared in `pyproject.toml`
  and named in the README. The notices cover the crates from `Cargo.lock` and the ones
  inside the Rust standard library, which is also compiled in
  (`notes/third-party-licenses.md`).
- **Dependencies.** None required; a `viewer` extra (`anywidget`, `msgpack`).
  `click`, `ipykernel`, `jupyter`, `matplotlib` and `plotly` were used nowhere and are
  dropped. `uv.lock` lost 77 packages and changed no version. The container's setup
  script installs the notebook tools itself, so notebooks there still work; `uv sync`
  removes them, as before.
- **Metadata.** Summary, author, keywords, classifiers and project URLs.
- **The fast set.** 58 test functions carry `slow`, and `test_scale_curved` marks its
  cases at every scale but 1. Every test file still has a test in the set. It has all
  three booleans, STEP read back through OCP, mesh checks, and the grid's sample.
- **The wheel.** `pyo3`'s `abi3-py312` feature, the only change to `Cargo.toml`; `src/` is
  untouched.
- **The draft workflow,** with Rust pinned to 1.100.1 so that the wheels match the
  notices.

## What was learned

- The classifiers name Python 3.13 to 3.15 on the strength of the smoke test only. The
  test suite ran on 3.12.
- `smoke_wheel.py` needs a Python with `ensurepip`, and the container's system Python has
  none. `AGENTS.md` gives the `uv run --managed-python` form.
- Test files run 6 at a time take about 2.5 times as long each as they do alone, so the
  durations in `notes/r8a-base.md` are a ranking, not times.

## Not verified

The macOS, Windows and Linux aarch64 wheels, the manylinux 2_28 build, and the workflow
itself. Only a real CI run can test them (`notes/ci/README.md`).

## Next steps

R8a's CI half, then R8b. Two new backlog items to settle before the first upload: the
sdist carries the whole repo (`notes/`, `.devcontainer/` and so on), and
`THIRD-PARTY-LICENSES` is made by hand, so nothing notices when it goes stale.

## For the catalog

- jefscad is MIT licensed and packaged for PyPI, not yet published. Still 0.1.0.
- `pip install jefscad` will need no other packages; the notebook viewers are
  `jefscad[viewer]`.
- R8a is half done. Waiting on jef to install the CI workflow.

Spend: not tracked (Claude Code, jef's plan).
