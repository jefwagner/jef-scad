"""Extrusion-versus-quadric probe for notes/state-2026-12.md, item 3.

Run from the repo root:  uv run python notes/probes-2026-12/ssi_probe.py

A glyph "O" (quadratic/cubic profile, curved extrusion walls) against a sphere,
a crossing cylinder, a cone and a parallel cylinder. Track 4 lists extrusion x
cylinder/cone/sphere as missing; each case should fail with a named
"unsupported surface pair". (Elliptical walls against quadrics are covered by
tests/test_ellipse_pairs.py::test_unsupported_pair_is_a_clear_error.)
"""

import math

import jefscad as js

FONT = "tests/data/DejaVuSans.ttf"
o = js.extrude(js.font_text(FONT, "O", target_size=2.0, margin=0.0), 1.0)

CASES = {
    "glyph-O extrusion - sphere": lambda: js.difference(o, js.sphere(0.4).translate(0.7, 1.0, 1.0)),
    "glyph-O extrusion - crossing cylinder": lambda: js.difference(
        o, js.cylinder(radius=0.2, height=4).rotate_y(math.pi / 2).translate(-2, 1.0, 0.5)
    ),
    "glyph-O extrusion - cone": lambda: js.difference(o, js.cone(radius=0.4, height=2).translate(0.7, 1.0, 0.5)),
    "glyph-O extrusion - parallel cylinder": lambda: js.difference(
        o, js.cylinder(radius=0.3, height=3).translate(0.2, 1.0, -1)
    ),
}

if __name__ == "__main__":
    for name, build in CASES.items():
        try:
            m = build().mesh()
            print(f"OK   {name}: closed={m.is_watertight()} manifold={m.is_manifold()}")
        except BaseException as e:  # PanicException derives from BaseException
            print(f"FAIL {name}: {type(e).__name__}: {str(e).split('[while computing')[0].strip()[:120]}")
