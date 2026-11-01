# Approval status

**Approved** 
2026-11-01 16:54 local time
jef

Branch: create `agent/run-2026-11-01-viewer-qol` from `main` at `bec8b1c`.
Do not merge to `main`; push the branch.

Proposed spend cap: **$8.00** this session. Summary trigger **$6.50**,
freeze **$7.00**, stop **$7.50**.

# Goal

Bring `MeshViewer` camera controls and lighting up to a predictable orbit-camera
model, and demonstrate the controls in a new example notebook.

The camera must be a standard orbital camera. Replace the current
x-rotation-as-pitch math, which cannot reach the bottom of a solid and makes
`+z` point downward at the default view.

# Starting state

- `/workspace`, `main`, clean tree at `bec8b1c`.
- Baseline: `cargo test` 184 passed / 2 ignored; `cargo test --features
  extension-module --lib` 191 passed / 2 ignored; `pytest` 157 passed;
  fmt/clippy clean. Record actual baseline and spend before starting.
- `python/jefscad/viewers.py` contains two renderers with duplicated local
  camera state:
  - WebGL and canvas both use `yaw=-0.6`, `pitch=0.5`, `zoom=1.0`.
  - The shader treats pitch as an x-axis rotation, not elevation.
  - The light is a fixed world-space vector.
  - Double-click resets the local camera; there is no fit control or camera
    trait.

# Required reading

`notes/remaining-work.md` item 3, `spec/python-api.md` §8.2,
`python/jefscad/viewers.py`, `examples/jefscad-examples.py`,
`tests/test_viewers.py`, `tests/test_viewers_js.py`.

# Camera model

Use a standard orbit camera with `pitch` as elevation above the horizon:

- `pitch = 0` → horizon view.
- `pitch = +π/2` → camera above, looking down; `+z` points toward the camera →
  top view.
- `pitch = -π/2` → camera below, looking up; `+z` points away from the camera →
  bottom view.
- `yaw` is unbounded and periodic. Do not clamp or normalize the stored value;
  use it directly in `sin`/`cos`.
- `zoom` is a multiplier on the fitted scale and clamps to `[0.1, 10]`.
- Drag down increases `pitch` toward the top view; drag up decreases `pitch`
  toward the bottom view.
- Exact `±π/2` is allowed; the basis remains well-defined.

View basis:

```text
right = (-sin(yaw), cos(yaw), 0)
up    = (-sin(pitch)cos(yaw), -sin(pitch)sin(yaw), cos(pitch))
depth =  cos(pitch)cos(yaw)x + cos(pitch)sin(yaw)y + sin(pitch)z
```

Projection:

```text
screen_x = dot(point, right)
screen_y = dot(point, up)
depth    = dot(point, depth_axis)
```

Both WebGL and canvas must use this same math.

Default camera:

```python
DEFAULT_CAMERA = {
    "yaw": -math.pi / 4,
    "pitch": math.atan(1 / math.sqrt(2)),  # ≈ 0.61548 rad, 35.264°
    "zoom": 1.0,
}
```

At this default `+z` projects upward on screen.

# Camera API and semantics

- `camera` is a per-`MeshViewer` synced `traitlets.Dict`.
- Each widget must get its own dict copy. Do not use module-global mutable
  camera state; multiple viewers must keep independent cameras.
- `MeshViewer(..., camera=None)`:
  - `None` uses a copy of `DEFAULT_CAMERA`.
  - A partial dict fills missing keys from `DEFAULT_CAMERA`.
  - Unknown keys raise `ValueError`.
  - Values must be finite numbers.
- `viewer.get_camera() -> dict` returns a copy of the current camera dict.
  After the user interacts, `viewer.get_camera()` must reflect the latest camera,
  so it can be fed back into a new `MeshViewer(..., camera=...)`.
- The frontend updates the `camera` trait automatically on:
  - mouse/pointer release after an orbit drag;
  - the end of a wheel zoom gesture (debounced, not every wheel event);
  - fit button;
  - double-click reset.
- No automatic persistence across notebook re-runs. The example will show the
  explicit `mo.state` + “Save camera” pattern.
- Add `MeshViewer(..., lighting="camera" | "world")`, default `"camera"`.
  Invalid values raise `ValueError`.

# Fit and reset behavior

- Fit uses projected bounds at the current yaw/pitch, canvas aspect ratio, and a
  margin. `zoom = 1.0` means fitted.
- Proposed margin: `pad = max(16 px, 0.08 * min(width, height))`.
- `fit_scale`:
  ```text
  fit_scale = min(
      (width  - 2*pad) / max(projected_width,  eps),
      (height - 2*pad) / max(projected_height, eps),
  )
  ```
- The visible Fit button keeps current yaw/pitch, recomputes `fit_scale`, and
  sets `zoom = 1.0`.
- Double-click resets to the constructor/default camera and recomputes
  `fit_scale`.
- Mesh updates auto-fit only until the first user interaction. After that they
  preserve the camera; the Fit button remains available.
- Keep the fit calculation shared by both renderers.

# Lighting

- Default `lighting="camera"`: view-space light vector `(-0.35, 0.45, 0.82)`
  normalized, transformed into world space with the current camera basis each
  redraw. This gives a headlight/upper-left light that stays readable while
  orbiting.
- `lighting="world"` keeps the same vector fixed in world space.
- WebGL and canvas must use the same lighting rules.

# Step 1 — shared camera controller

- Refactor the duplicated WebGL/canvas camera code into shared JS helpers for:
  - camera defaults/clamping;
  - basis/projection;
  - projected-bounds fit;
  - view-space light to world-space conversion;
  - camera-trait synchronization.
- Export the pure camera helpers for Node tests.
- Keep `w`/`W` wireframe toggles and feature-edge behavior unchanged.

# Step 2 — Python widget API

- Add `DEFAULT_CAMERA` and `get_camera()`.
- Add the per-instance `camera` trait and `lighting` trait.
- Validate constructor input as above.
- Ensure two viewers with different cameras do not share state.
- Update `spec/python-api.md` §8.2 with the camera dict schema, defaults, fit
  semantics, reset behavior, lighting values, and `get_camera()`.

# Step 3 — example notebook

Add `examples/mesh-viewer-camera.py` as a marimo notebook:

- A colored mesh (use the Steinmetz or another existing example mesh).
- Visible instructions: drag orbit, wheel zoom, Fit button, double-click reset.
- Construct a viewer with an explicit `camera=` dict.
- Show `viewer.get_camera()` and feed it into a second `MeshViewer` to prove the
  round-trip.
- Show the `mo.state` pattern:
  ```python
  get_camera, set_camera = mo.state(None)
  viewer = MeshViewer(mesh, camera=get_camera())
  mo.ui.button(label="Save camera", on_click=lambda _: set_camera(viewer.get_camera()))
  ```
- Demonstrate that two viewers keep independent cameras.

# Step 4 — tests and docs

Python tests:

- default camera and partial camera dicts;
- unknown keys and invalid values raise `ValueError`;
- `get_camera()` returns a copy, not the live trait object;
- two viewers have independent camera traits;
- `lighting` validation;
- payload/widget construction still works.

JavaScript tests (Node, no browser):

- basis/projection at `pitch=0`, `+π/2`, `-π/2`;
- `+z` projects up at the default isometric camera;
- top/bottom reachability: at `+π/2`, `+z` is toward the camera; at `-π/2`,
  `+z` is away;
- yaw is periodic and unbounded;
- zoom clamp `[0.1, 10]`;
- projected-bounds fit respects the margin and aspect ratio;
- view light converts to world space and remains normalized.

Static/JS tests:

- `node --check` for the viewer module;
- shader/source contains the fit control and camera/lighting hooks;
- no network access.

Manual checklist:

- Open `examples/mesh-viewer-camera.py`.
- Drag to top and bottom views; confirm both are reachable.
- Confirm `+z` points up at the default view.
- Exercise wheel zoom, Fit, and double-click reset.
- Save and restore a camera through `mo.state`.
- Confirm two viewers keep independent cameras.
- Confirm camera-relative lighting remains readable while orbiting.

Docs/state:

- Update `spec/python-api.md` §8.2.
- Tick item 3 in `notes/remaining-work.md`.
- Update `notes/run-status.md`; write
  `notes/unsupervised-2026-11-01-viewer-qol.md`.
- Commit, push the branch, email the summary.

# Definition of done

- Standard orbit math is used by both WebGL and canvas.
- The default is true isometric with `+z` up on screen.
- Top and bottom views are reachable at `pitch = ±π/2`.
- Yaw is unbounded; zoom clamps to `[0.1, 10]`.
- Fit uses projected bounds, aspect ratio, and margin; the Fit button works.
- Double-click reset restores the constructor/default camera.
- `camera` is per-widget, auto-updated, and `get_camera()` returns a current copy.
- `lighting="camera"` and `"world"` both work consistently.
- `examples/mesh-viewer-camera.py` demonstrates the controls and `mo.state`.
- `cargo test`, `cargo test --features extension-module --lib`, `pytest`,
  fmt, clippy, and `maturin develop --features extension-module` are green.
- No merge to `main`.

# Non-goals

- Automatic camera persistence across notebook re-runs.
- An external camera state store or server-side camera sync.
- New mesh/color/geometry features.
- Path2DViewer camera work.
- Headless-browser pixel tests; manual visual verification is acceptable.

# Process guards

- Replace the old camera math in both renderers; do not keep two divergent
  camera implementations.
- Keep camera state per widget instance.
- Preserve existing color, feature-edge, wireframe, and payload behavior.
- Keep the committed tree green after every step.
- Do not merge to `main`; do not edit `goal.md` or `AGENTS.md` except for an
  outright error, noted.

# Budget and stop rules

- Cap **$8.00**; check with `uv run ~/tools/spend.py --cap 8.00` after each step.
- At **$6.50** start the summary alongside the current step; start no new step.
- At **$7.00** freeze; at **$7.50** stop feature work; at **$8.00** or a
  non-zero `spend.py`, stop immediately.

# Stop and report

1. Full suite counts, branch tip, camera behavior status, and known gaps.
2. Update `notes/run-status.md`; write
   `notes/unsupervised-2026-11-01-viewer-qol.md`.
3. Commit on `agent/run-2026-11-01-viewer-qol`, push. Do not merge to `main`.
4. Email jefwagner@gmail.com with subject
   `[jefscad2] unsupervised run 2026-11-01 — viewer QOL`, same content plus final
   spend.

# First action

Confirm the baseline and record start commit/spend, then create the branch and
replace the camera math/controller before adding the Python camera API or
example notebook.
