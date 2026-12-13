"""Oracle probe for notes/state-2026-12.md, item 1d.

Run from the repo root:  uv run python notes/probes-2026-12/oracle_probe.py

`tests/test_boolean_transform.py::test_matches_the_part_built_in_place` skips 22
(part, map) pairs as "the primitives cannot take this map": its `_oracle` swallows
ValueError, RuntimeError and panics. Part 1 builds the skipped pairs in place
without the `try` and prints the real error. Part 2 reduces the failures to
minimal cases.
"""

import sys

sys.path.insert(0, "tests")

import jefscad as js  # noqa: E402
import test_boolean_transform as t  # noqa: E402

PAIRS = [
    ("lshape", "mirror-rotate"),
    ("lshape", "mirror-x"),
    ("lshape", "rotate-oblique"),
    ("three-boxes", "mirror-rotate"),
    ("three-boxes", "mirror-x"),
    ("three-boxes", "rotate-translate"),
    ("sphere-minus-box", "mirror-rotate"),
    ("sphere-minus-box", "rotate-oblique"),
    ("sphere-minus-box", "rotate-translate"),
    ("sphere-minus-box", "rotate-z"),
    ("box-minus-box", "rotate-then-scale-x"),
    ("select-largest", "rotate-then-scale-x"),
]

MINIMAL = {
    "sphere and box both rotated (panic)": lambda: js.difference(
        js.sphere(1.0).rotate_z(0.7), js.cuboid(2, 2, 2).rotate_z(0.7)
    ),
    "only the sphere rotated": lambda: js.difference(js.sphere(1.0).rotate_z(0.7), js.cuboid(2, 2, 2)),
    "only the box rotated": lambda: js.difference(js.sphere(1.0), js.cuboid(2, 2, 2).rotate_z(0.7)),
    "neither rotated": lambda: js.difference(js.sphere(1.0), js.cuboid(2, 2, 2)),
    "union of two mirrored boxes": lambda: js.union(
        js.cuboid(2, 1, 1).scale(-1, 1, 1), js.cuboid(1, 2, 1).scale(-1, 1, 1)
    ),
    "union mirrored afterwards": lambda: js.union(js.cuboid(2, 1, 1), js.cuboid(1, 2, 1)).scale(-1, 1, 1),
    "one mirrored box": lambda: js.cuboid(2, 1, 1).scale(-1, 1, 1),
}


def report(name, build):
    try:
        m = build().mesh()
        print(f"OK      {name}: watertight={m.is_watertight()} manifold={m.is_manifold()} vol={m.volume():.4f}")
    except BaseException as e:  # PanicException derives from BaseException
        print(f"{type(e).__name__:7} {name}: {str(e).split('[while computing')[0].strip()[:170]}")


if __name__ == "__main__":
    print("# the skipped (part, map) pairs, built in place")
    for part, mp in PAIRS:
        ops = t.MAPS[mp]
        report(f"{part} / {mp}", lambda part=part, ops=ops: t.PARTS[part](lambda n: t._apply(n, ops)))
    print("# minimal cases")
    for name, build in MINIMAL.items():
        report(name, build)
