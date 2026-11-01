# Approval status

**Aprooved**
2026-11-01 15:33 local time
jef

Branch: create `agent/run-2026-11-01-colors` from `main` at `ceb304b`.
Do not merge to `main`; push the branch.

Proposed spend cap: **$8.00** this session. Summary trigger **$6.50**,
freeze **$7.00**, stop **$7.50**.

# Goal

Carry authored per-face color through the b-rep, mesh, and both viewers.

- Add an opaque concrete `Color` value type. Consumers interact only through
  accessors; no b-rep, mesh, or viewer code depends on its internal
  representation.
- Add `Node.color(Color)` as metadata on an authored node. It returns a new
  handle to the same operation with the color set; applying it after a boolean
  overrides the whole result.
- Preserve per-face colors through booleans, coincident-face merges, transforms,
  selection, meshing, refinement, and viewer payloads.
- Keep the current default blue for uncolored faces.

# Starting state

- `/workspace`, `main`, clean tree at `ceb304b`.
- Baseline: `cargo test` 177 passed / 2 ignored; `cargo test --features
  extension-module --lib` 184 passed / 2 ignored; `pytest` 143 passed;
  fmt/clippy clean. Record actual baseline and spend before starting.
- `Face` has no color. `MeshFace` has no color. The viewer shader has a fixed
  default blue and no per-face color attribute.
- `NodeData::Transform` stores commands; `Node.__repr__` is copy-paste Python
  and `Node.__str__` is the Unicode tree.

# Required reading

`notes/remaining-work.md` item 2, `spec/python-api.md` §1–3/§6/§8,
`spec/architecture.md` §3/§8, `src/brep.rs`, `src/boolean.rs`, `src/mesh.rs`,
`src/mesher.rs`, `src/refine.rs`, `src/py.rs`, `python/jefscad/viewers.py`.

# Step 1 — opaque `Color`

## Representation

- Add `src/color.rs` with a concrete `Color` value type.
- The internals must be private and extensible: store a color-space tag plus a
  component vector, not a fixed RGB triple. This must allow adding OKHSV, OKHLS,
  CMYK, CMYKW, or other spaces later without changing `Face`, `Mesh`, the viewer
  payload, or the Python `Node.color` API.
- `Color` is `Clone` and `PartialEq`; it need not be `Copy`.
- Consumers use only:
  - `space() -> &'static str`
  - `components() -> &[f64]`
  - `rgb() -> [u8; 3]` (display sRGB, clamped)
  - `rgb01() -> [f64; 3]` (display sRGB, clamped)
  - `hex() -> String`
  - `to_expression() -> String` for canonical `repr`
- Do not expose internal variants/fields. Do not match on color-space internals
  outside `color.rs`.

## Color spaces in this run

Implement authoring and display conversion for:

- sRGB: `Color(r, g, b)` with 0–255 components and
  `Color.from_hex("#RRGGBB")`.
- OKLab: `Color.from_oklab(l, a, b)`.
- OKLCh: `Color.from_oklch(l, c, h_rad)`.

Hues are radians, consistent with the rest of the API. sRGB display conversion
clamps out-of-gamut results to `[0, 1]` but does not discard the original
components. OKHSV, OKHLS, CMYK, and CMYKW are representable by the design but
their constructors/conversions are deferred; adding them must not require
changing the storage or consumer APIs.

## Python surface

- Add `jefscad.Color` with:
  - `Color(r, g, b)` — 8-bit sRGB components
  - `Color.from_hex("#RRGGBB")`
  - `Color.from_oklab(l, a, b)`
  - `Color.from_oklch(l, c, h_rad)`
  - `.space()`, `.components()`, `.rgb()`, `.rgb01()`, `.hex()`
- `repr(color)` must be a valid canonical constructor expression, for example
  `Color.from_hex("#ff8800")`, `Color.from_oklab(0.5, 0.1, -0.1)`, or
  `Color.from_oklch(0.5, 0.1, 1.2)`. `eval(repr(color), vars(jefscad))` must
  recreate an equal color.
- Export `Color` from `python/jefscad/__init__.py`.

# Step 2 — b-rep face color and boolean propagation

- Add `Face.color: Option<Color>`.
- Keep `Context::add_face(...)` as the default-`None` helper; add
  `add_face_with_color(...)` for internal propagation.
- Copy color in `Context::import_context`.
- Add `color` to the boolean `Candidate`; copy it from the parent face.
- Emit boolean faces and split pieces with the candidate color.
- Coincident straight-face merge: use the left/first operand face's color
  (`fa`), including `None`. This is the strict deterministic left-operand rule.
  If the left face is uncolored and the right is colored, the merged face stays
  uncolored/default blue.
- Keep the legacy keep/drop coincident path color-correct as well.
- Add Rust/Python tests for color through union, intersection, difference,
  face splitting, and coincident merge.

# Step 3 — `Node.color` metadata

- Color is metadata on an authored node, not a color-only AST node. Do not add a
  `NodeData::Color` variant.
- Store each authored entry as `NodeEntry { data: NodeData, color: Option<Color> }`
  (or an equivalent entry struct). `push_node` stores `color: None`.
- `Node.color(color)` clones the entry's `data`, replaces/sets `color`, appends a
  new `NodeEntry`, and returns a new handle. The original handle is unchanged.
- Compile the entry's `data` normally, then apply `entry.color` to every face in
  the result set. Child colors already propagated through booleans; a color on a
  boolean, transform, or select node overrides the faces in its own result.
- Add `Node.color(color: Color) -> Node`.
- `repr` must reproduce the command exactly, e.g.
  `union(...).color(Color.from_hex("#ff8800"))`; round-trip with
  `eval(repr(node), vars(jefscad))`. The `.color(...)` call appears at the node
  that carries the metadata, preserving authored order.
- `str` shows a `color: ...` line inside the node block, before transform lines.
  It is appearance metadata, not a tree level. Use `#rrggbb` for sRGB colors and
  a compact space expression for non-sRGB colors.
- Add transform/selection/boolean-override tests, including applying color twice
  to confirm replacement rather than nesting.

# Step 4 — mesh and viewer

- Add `MeshFace.color: Option<Color>`; copy it in `split_face`, `split_edge`,
  refinement, and legalization. `Mesh::from_indexed` and imports use `None`.
  If `Color` is not `Copy`, adjust `MeshFace` to `Clone` and fix any copy
  assumptions.
- Add `Mesh.face_colors` as a read-only per-triangle list of `Color | None`.
- Extend `to_viewer_payload` to version 3 with a flat RGBA `colors` array:
  - one RGBA per triangle;
  - alpha `0.0` means “uncolored/default blue”;
  - alpha `1.0` means an explicit color;
  - emit an empty array when the mesh has no colors.
- WebGL: add an `a_color` attribute and `v_color` varying. Uncolored fragments
  keep the exact existing base/additive blue formula; explicit colors use the
  color multiplied by the existing shade factor.
- Canvas fallback: use per-triangle color when present, otherwise the current
  default blue formula.
- Keep feature-edge/wire rendering unchanged.
- Add payload tests for colored, uncolored, boolean, override, and refined meshes.
  Keep `node --check` and the no-network JS checks green. Actual pixel rendering
  remains a manual check.

# Step 5 — docs and state

- Update `spec/python-api.md`: `Color`, `Node.color`, `Mesh.face_colors`, and
  the viewer payload color array.
- Update `spec/architecture.md`: `Face.color`, color-space opacity, and the
  strict left-operand merge rule.
- Tick item 2 in `notes/remaining-work.md`.
- Update `notes/run-status.md`; write `notes/unsupervised-2026-11-01-colors.md`.
- Commit, push the branch, email the summary.

# Definition of done

- `Color` is opaque and accessor-only; internal representation is not a fixed
  RGB tuple.
- Color is stored as metadata on authored node entries; there is no color-only
  AST node.
- sRGB, OKLab, and OKLCh authoring/display conversions work and round-trip
  through `repr`.
- Per-face colors survive union, intersection, difference, coincident merge,
  transforms, selection, meshing, refinement, and legalization.
- A color applied to a boolean/select node overrides all faces in that result.
- `Mesh.face_colors` reports the original per-triangle colors.
- Viewer payload carries per-triangle colors; WebGL and canvas both use them.
- Uncolored meshes keep the existing default-blue look.
- `cargo test`, `cargo test --features extension-module --lib`, `pytest`,
  fmt, clippy, and `maturin develop --features extension-module` are green.
- No merge to `main`.

# Non-goals

- Alpha/opacity, gradients, per-vertex colors, textures, or materials.
- OKHSV, OKHLS, CMYK, and CMYKW constructors/conversions in this run. The type
  must be able to add them later without changing consumers; do not add fake or
  lossy placeholders.
- `Path2D` colors or `Path2DViewer` color work.
- STEP `COLOUR_RGB` / styled items.
- Changing geometry, boolean topology, or default mesh appearance.

# Process guards

- Keep geometry and boolean behavior unchanged except for color metadata.
- Commit in coherent steps: Color API, b-rep propagation, Node API, mesh/viewer,
  docs.
- Preserve the strict left-operand coincidence rule.
- Do not depend on `Color` internals outside `src/color.rs`; use accessors.
- Keep the committed tree green after every step.
- Do not merge to `main`; do not edit `goal.md` or `AGENTS.md` except for an
  outright error, noted.

# Budget and stop rules

- Cap **$8.00**; check with `uv run ~/tools/spend.py --cap 8.00` after each step.
- At **$6.50** start the summary alongside the current step; start no new step.
- At **$7.00** freeze; at **$7.50** stop feature work; at **$8.00** or a
  non-zero `spend.py`, stop immediately.

# Stop and report

1. Full suite counts, branch tip, color propagation status, and known gaps.
2. Update `notes/run-status.md`; write
   `notes/unsupervised-2026-11-01-colors.md`.
3. Commit on `agent/run-2026-11-01-colors`, push. Do not merge to `main`.
4. Email jefwagner@gmail.com with subject
   `[jefscad2] unsupervised run 2026-11-01 — colors`, same content plus final
   spend.

# First action

Confirm the baseline and record start commit/spend, then create the branch and
implement the `Color` type before touching `Face`, booleans, meshes, or viewers.
