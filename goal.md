# Approval status

**Approved**
2026-11-01
jef (approved in chat)

Amended 2026-11-01: use `ryu` for float formatting; use UTF-8 Unicode
box-drawing characters for tree connectors.

Branch: create `agent/run-2026-11-01-node-debug` from `main` at `d062141`.
Do not merge to `main`; push the branch.

Proposed spend cap: **$5.00** this session. Summary trigger **$4.00**,
freeze **$4.25**, stop **$4.75**.

# Goal

Implement diagnostics for authored CSG with a strict split:

- `repr(node)` / `Node.__repr__` — a complete, valid, copy-pasteable Python
  expression using the current lowercase API. It must be usable as
  `eval(repr(node), vars(jefscad))`.
- `str(node)` / `Node.__str__` — a human-readable Unicode box-drawing tree
  summarizing the CSG structure. Transforms are shown as chains attached to
  their node, not as tree levels. Long chains and payloads are truncated.
- `repr(path)` / `Path2D.__repr__` — a complete, valid, copy-pasteable
  `Path2D` builder expression.
- `str(path)` / `Path2D.__str__` — a contour/segment summary.

This is diagnostics only. Do not add `node.tree()`, `debug_repr()`, or other
public Python methods. The Python dunders correspond directly to Rust
`Debug`/`Display`-style formatting: `__repr__` is the debug expression,
`__str__` is the display tree. Formatting must live in Rust, not Python.

# Starting state

- `/workspace`, `main`, clean tree at `d062141`.
- Baseline: `cargo test` 177 passed / 2 ignored; `pytest` 126 passed;
  fmt/clippy clean. Record the actual baseline and spend before starting.
- Current `Node.__repr__` is `Node(id=N)`; `Path2D.__repr__` is
  `Path2D(id=N)`.
- `NodeData::Transform` currently stores `Mat4`; the authoring arena already
  contains the full immutable DAG.
- The Python API has no `tree()` or other diagnostic methods.

# Required reading

`notes/remaining-work.md` item 1, `spec/python-api.md` §1–3,
`spec/architecture.md` §8/§11, `src/py.rs`, `src/path.rs`, `src/linalg.rs`.

# Step 0 — transform AST refactor

This is a prerequisite and must be committed before formatting work.

- Replace `NodeData::Transform { child, xform: Mat4 }` with
  `NodeData::Transform { child, op: TransformOp }`.
- `TransformOp` variants:
  - `Translate { dx, dy, dz }`
  - `RotateX { angle }`, `RotateY { angle }`, `RotateZ { angle }`
  - `Rotate { axis: Point3, angle }`
  - `Scale { sx, sy, sz }`
- Construct `Mat4` only at the compile boundary:
  `compile_node(child, xform * op.to_matrix())`.
- No `Mat4` in the AST. No behavior change.
- Add regression tests proving representative primitive/transform/boolean
  bounds and volumes are unchanged from the pre-refactor baseline.
- Keep this commit mechanical and green.

# Step 1 — formatter

## Expression (`repr`)

- Lowercase Python API names and actual keyword names:
  `cuboid(dx=..., dy=..., dz=...)`, `sphere(radius=...)`,
  `cylinder(radius=..., height=...)`, `cone(radius=..., height=...)`,
  `convex_hull(points=[...])`, `extrude(path=..., height=...)`,
  `pyramid(path=..., height=...)`.
- Transforms as fluent calls in authored order:
  `.translate(...)`, `.rotate_x(...)`, `.rotate_y(...)`, `.rotate_z(...)`,
  `.rotate((x, y, z), angle)`, `.scale(s)` or `.scale(sx, sy, sz)`.
- Booleans: `union(a, b, ...)`, `intersection(a, b, ...)`,
  `difference(base, a, ...)`.
- Selects: `select_largest(child)`,
  `select_closest_to(child, (x, y, z))`,
  `select_contains(child, (x, y, z))`.
- `Path2D` expression: reconstruct the builder chain from stored path data,
  including `.close()` for closed contours. Do not call `.finish()` unless
  needed; it is validation, not construction.
- Complete output, no truncation.
- Stable float formatting with `ryu` (add `ryu` to `Cargo.toml`): shortest
  round-trip decimal with concise output in the style `0.5`, `1.0`, `1e-7`;
  canonicalize `-0.0` to `0.0`; non-finite values as `float("inf")`,
  `float("-inf")`, `float("nan")`. Do not use the standard library's float
  formatting for finite values.
- No arena ids in the output.
- Formatting must not compile or mesh; it must work even for nodes that would
  fail compilation (e.g. transform of a boolean).
- If a `Path2D` contains a non-authorable segment type, do not emit invalid
  Python; fall back to a safe summary for that path.

## Tree (`str`)

Use UTF-8 Unicode box-drawing characters and this grammar:

```
union
    trans: translate(2, 3, -0.5)
           rotate((1, 1, 1), 0.7413)
    ├── sphere(radius=0.5)
    │   trans: translate(0, 0, 0.5)
    └── cylinder(radius=0.5, height=0.0)
```

- Transforms are lines under their node, not tree levels. The node header and
  its transform lines form one visual block.
- Transform lines use the same call spelling as `repr`, but without the
  leading dot, after `trans:`.
- Children use `├──` / `└──`; continuation uses `│   ` / `    `. Output is
  UTF-8; do not add an ASCII fallback.
- No trailing newline.
- Default truncation:
  - transform chains: first 4, then `... (+N more)`
  - `convex_hull` points: first 4, then `... (+N more)`
  - boolean children: first 8, then `... (+N more)`
- `repr` is the complete form; `str` is the summarized form.
- In `str(node)`, `extrude`/`pyramid` show a `<Path2D: N contours, M segments>`
  summary; in `repr(node)`, they show the full path expression.

## `Path2D`

- `repr(path)` — full builder expression, copy-pasteable.
- `str(path)` — summary with contour count, segment count, closed/open state,
  and bounds. Empty path: `Path2D(contours=0, segments=0, closed=True,
  bounds=None)`.
- Do not add font provenance in this run; reconstruct the final geometry.

# Step 2 — tests and docs

Rust unit tests:

- `ryu` float formatting, including `-0.0`, non-finite values, and concise
  exponents;
- transform command preservation and matrix equivalence;
- expression formatting for every current `NodeData` variant;
- tree connectors, nesting, transform chains, and truncation;
- formatting a transform-of-boolean node does not panic or compile.

Python tests in `tests/test_node_debug.py`:

- exact `repr` for primitives, transforms, booleans, selects, and hull;
- transform order preserved through a chain;
- `eval(repr(node), vars(jefscad))` round-trip for representative nodes,
  including an explicit-path `extrude`;
- `str` snapshot for a nested tree with transforms;
- truncation behavior;
- `Path2D` `repr`/`str` and `eval(repr(path), vars(jefscad))` round-trip;
- formatting does not mutate the arena or compile;
- existing suite remains green.

Docs/state:

- Update `spec/python-api.md` §2/§3 with the `repr`/`str` contract and
  examples.
- Tick item 1 in `notes/remaining-work.md` and record decisions.
- Update `notes/run-status.md`; write `notes/unsupervised-2026-11-01.md`.
- Commit, push the branch, email the summary.

# Definition of done

- All current `NodeData` variants are formatted.
- AST stores transform commands; `Mat4` appears only at the compile boundary.
- `repr` is complete and copy-pasteable; `str` is readable and truncated.
- `Path2D` diagnostics are implemented as scoped.
- `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
  `maturin develop --features extension-module`, and `pytest -v` are green.
- No geometry, boolean, meshing, viewer, or export behavior changes.
- No merge to `main`.

# Non-goals

- New geometry, surfaces, booleans, viewers, STEP, or font provenance.
- Changing the Python authoring API beyond `__repr__`/`__str__`.
- Adding `tree()`, `debug_repr()`, or other diagnostic methods.
- Changing tolerances or transform semantics.

# Process guards

- Keep the committed tree green after every step.
- Commit the transform AST refactor separately from formatting.
- Do not change geometry, booleans, or meshing while adding diagnostics.
- Do not edit `goal.md` or `AGENTS.md` except for an outright error, noted.
- Do not merge the branch to `main`.

# Budget and stop rules

- Cap **$5.00**; check with `uv run ~/tools/spend.py --cap 5.00` after each
  step.
- At **$4.00** start the summary alongside the current step; start no new step.
- At **$4.25** freeze; at **$4.75** stop feature work; at **$5.00** or a
  non-zero `spend.py`, stop immediately.

# Stop and report

1. Full suite counts, branch tip, and what landed.
2. Update `notes/run-status.md`; write `notes/unsupervised-2026-11-01.md`
   with steps, decisions, works/does-not-work, counts, spend, and next steps.
3. Commit on `agent/run-2026-11-01-node-debug`, push. Do not merge to `main`.
4. Email jefwagner@gmail.com with subject
   `[jefscad2] unsupervised run 2026-11-01 — node diagnostics`, same content
   plus final spend.

# First action

Confirm the baseline: `cargo test` 177 passed / 2 ignored, `pytest` 126 passed,
fmt/clippy clean. Record start commit and spend in `notes/run-status.md`, then
create the branch and do the transform AST refactor before any formatting work.
