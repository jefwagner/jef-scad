# Unsupervised run 17 — 2026-11-01 (per-face color)

**Tier: 2 retained. Appearance metadata only; geometry unchanged.**

- Branch `agent/run-2026-11-01-colors`, start `ceb304b`.
- Final spend at the last check: **$0.3886** of the **$8.00** cap.
- Commits: Color type, b-rep propagation, mesh propagation, Python/viewer API,
  docs/state.

## What landed

- Opaque `jefscad.Color` value type with private tagged-component storage and
  accessor-only use:
  - `Color(r, g, b)` 8-bit sRGB
  - `Color.from_hex("#RRGGBB")`
  - `Color.from_oklab(l, a, b)`
  - `Color.from_oklch(l, c, h_rad)`
  - `space()`, `components()`, `rgb()`, `rgb01()`, `hex()`
  - canonical `repr` expressions that round-trip through `eval`
- sRGB, OKLab, and OKLCh authoring/display conversion. Out-of-gamut results
  clamp only in display sRGB; original components are retained.
- Color is metadata on authored node entries:
  `NodeEntry { data: NodeData, color: Option<Color> }`. There is no color-only
  AST node. `Node.color(...)` clones the operation data, replaces/sets the
  color, and appends a new entry.
- `Face.color` and `MeshFace.color`, copied through:
  - `Context::import_context`
  - boolean candidates and face emission
  - coincident-face merging and the legacy keep/drop path
  - mesh `split_face` / `split_edge`
  - refinement and legalization
- Strict left/first-operand color for coincident-face merges, including `None`.
- `Mesh.face_colors` returns one `Color | None` per triangle.
- `to_viewer_payload` v3 adds a flat RGBA array, one RGBA per triangle:
  alpha `0` means default blue, alpha `1` means explicit color; an uncolored
  mesh emits `[]`.
- WebGL gets an `a_color` attribute and per-face color shading. The canvas
  fallback uses per-triangle color. Uncolored faces keep the existing default
  blue formula exactly.
- `Node.__repr__` places `.color(Color...)` at the node carrying the metadata;
  `Node.__str__` shows a `color:` line inside the node block.

## Decisions

- Per-face color, with node-level `color(...)` as the authoring helper.
- `Color` internals are private and component-vector-backed so OKHSV, OKHLS,
  CMYK, and CMYKW can be added later without changing `Face`, `Mesh`, or viewer
  APIs. Those spaces are not authorable yet.
- Color is node metadata, not an AST node kind.
- Strict left color rule; left `None` beats a right explicit color.
- Default viewer blue is preserved; alpha is out of scope.
- No Path2D colors and no STEP color export in this run.

## Verification

- `cargo test`: 184 passed / 0 failed / 2 ignored.
- `cargo test --features extension-module --lib`: 191 passed / 0 failed /
  2 ignored.
- `pytest`: 157 passed.
- `cargo fmt --check`: clean.
- `cargo clippy --all-targets`: clean.
- `cargo clippy --all-targets --features extension-module`: only the
  pre-existing `wrong_self_convention` warning; no new color warnings.
- `maturin develop --features extension-module`: succeeds.
- `node --check` for both viewer modules passes through the JS tests.

## Known limitations / next steps

- OKHSV, OKHLS, CMYK, and CMYKW authoring/conversion remain future work.
- Alpha/opacity, gradients, textures, Path2D colors, and STEP styled items are
  out of scope.
- Viewer color rendering is covered by payload/shader-source tests and manual
  inspection; there is no headless-browser pixel test.
- The next viewer work can build on payload v3 and the per-face color attribute.
