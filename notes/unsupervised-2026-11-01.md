# Unsupervised run 16 — 2026-11-01 (Node/Path2D diagnostics)

**Tier: 2 retained. Diagnostics only; no geometry changes.**

- Branch `agent/run-2026-11-01-node-debug`, start `d062141`.
- Final spend at the last check: **$0.1362** of the **$5.00** cap.
- Commits:
  - `462000f` — store transform commands in the authoring AST.
  - `a767088` — add `Node`/`Path2D` `repr`/`str`, `ryu` floats, tests.

## What landed

- `NodeData::Transform` now stores a `TransformOp` command (`Translate`,
  `RotateX/Y/Z`, `Rotate`, `Scale`). `Mat4` is built only in `compile_node` at the
  AST-to-b-rep boundary. Geometry behavior is unchanged.
- `Node.__repr__` is a complete, copy-pasteable lowercase Python expression. It
  preserves transform call order and is valid as
  `eval(repr(node), vars(jefscad))`.
- `Node.__str__` is a UTF-8 Unicode box-drawing tree. Transform calls are shown
  as a `trans:` chain attached to their node, not as tree levels.
- `Path2D.__repr__` reconstructs the builder chain, including `.close()` for
  closed contours. `Path2D.__str__` summarizes contour count, segment count,
  closed state, and bounds.
- Floats use `ryu` with `-0.0` canonicalized to `0.0`; non-finite values are
  emitted as `float("inf")`, `float("-inf")`, and `float("nan")`.
- The human-readable tree truncates long transform chains (first 4), hull point
  lists (first 4), and boolean child lists (first 8) with `... (+N more)`.
  `repr` stays complete.
- Python `__repr__`/`__str__` map directly to Rust `Debug`/`Display` impls over
  the arena-backed handles. There is no `tree()` or `debug_repr()` method.

## Decisions

- Use lowercase Python API spelling for both outputs so `repr` is copy-paste
  Python.
- Keep `repr` complete and `str` summarized; no truncation in `repr`.
- Store transform commands in the AST rather than matrices; construct matrices
  only for compilation.
- Canonicalize uniform `scale(s)` to one argument and non-uniform scaling to
  three arguments.
- Reconstruct `Path2D` from final stored geometry; no font provenance was added.
- If a `Path2D` ever contains a non-authorable segment type, fall back to a safe
  summary rather than emitting invalid Python.

## Verification

- `cargo test`: 177 passed / 0 failed / 2 ignored.
- `cargo test --features extension-module --lib`: 184 passed / 0 failed /
  2 ignored (7 new diagnostics tests).
- `pytest`: 143 passed.
- `cargo fmt --check`: clean.
- `cargo clippy --all-targets`: clean.
- `cargo clippy --all-targets --features extension-module`: only pre-existing
  `PyObject` deprecation and wrong-self-convention warnings; no new diagnostics
  warnings.
- `maturin develop --features extension-module`: succeeds.

## Known limitations / next steps

- `str` truncation is fixed at 4 transforms, 4 hull points, and 8 boolean
  children; there is no full-tree escape hatch because the approved API is only
  `__repr__`/`__str__`.
- Font paths print their reconstructed geometry rather than a `font_glyph(...)`
  call. Adding provenance would make those `repr`s much shorter.
- PyO3 deprecation warnings remain pre-existing and out of scope.
