"""Transform-cell probe for notes/state-2026-12.md, item 6.

Run from the repo root:  uv run python notes/probes-2026-12/coverage_probe.py

`notes/coverage/02` marks reflections of cuboids, extrusions and cylinders as
named errors and rotation-then-non-uniform-scale of cylinders as unsupported.
This builds each primitive under the map and prints whether it meshes.
"""

import jefscad as js

FONT = "tests/data/DejaVuSans.ttf"

CASES = {
    "cuboid mirrored": lambda: js.cuboid(2, 1, 1).scale(-1, 1, 1),
    "glyph extrusion mirrored": lambda: js.extrude(js.font_text(FONT, "R", target_size=2.0, margin=0.0), 1.0).scale(
        -1, 1, 1
    ),
    "cylinder mirrored": lambda: js.cylinder(1.0, 2.0).scale(1, -1, 1),
    "cuboid sheared (rotate_z then scale-x)": lambda: js.cuboid(2, 1, 1).rotate_z(0.5).scale(2, 1, 1),
    "cylinder rotate_x then scale-y (oblique)": lambda: js.cylinder(1.0, 2.0).rotate_x(0.3).scale(1, 2, 1),
    "cylinder rotate_z then scale-x (stays elliptic)": lambda: js.cylinder(1.0, 2.0).rotate_z(0.5).scale(2, 1, 1),
}

if __name__ == "__main__":
    for name, build in CASES.items():
        try:
            m = build().mesh()
            print(f"OK   {name}: closed={m.is_watertight()} manifold={m.is_manifold()} vol={m.volume():.4f}")
        except BaseException as e:  # PanicException derives from BaseException
            print(f"FAIL {name}: {type(e).__name__}: {str(e).split('[while computing')[0].strip()[:110]}")
