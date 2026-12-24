"""A survey of the models a new user types first (goal of 2026-12-24, step 4).

Every ordered pair of seven plain shapes, at their default positions and with the second
one moved by (1, 0, 0) and (1, 1, 1), through all four operations. Unlike the grid, which
places its shapes to overlap clearly or to coincide by design, these meet wherever round
numbers put them: corners on spheres, faces tangent to walls, equal radii.

Each result is checked as a grid cell is (`grid_runner.py`): no unexpected error, a STEP
file OCP reads back as valid, a watertight, manifold, outward mesh, and volumes that agree
by inclusion-exclusion. The intersection is also compared with OCP's own boolean of the
two operands ("OCP differs"), which is a hint, not a verdict: OCP can be wrong here too.

    python first_try_survey.py [--set first|turned] [--workers N] [--out results.json] [--scale S]

The second set, `--set turned` (goal of 2026-12-24, shared edges), holds what the first can't
see: the round shapes' pairs with the second one turned about its own axis, which changes
where its seam is and nothing else, and round-ended rods and stacked cylinders.

pytest doesn't collect this file. Results: `notes/first-try-survey-2026-12.md`.
"""

import argparse
import json
import math
import sys
import tempfile
from collections import defaultdict
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

PI = math.pi
# name -> (constructor, its arguments, volume)
SHAPES = {
    "cuboid(1,1,1)": ("cuboid", (1, 1, 1), 1.0),
    "cuboid(2,2,2)": ("cuboid", (2, 2, 2), 8.0),
    "sphere(1)": ("sphere", (1,), 4 / 3 * PI),
    "sphere(2)": ("sphere", (2,), 32 / 3 * PI),
    "cylinder(1,1)": ("cylinder", (1, 1), PI),
    "cylinder(1,2)": ("cylinder", (1, 2), 2 * PI),
    "cone(1,1)": ("cone", (1, 1), PI / 3),
}
MOVES = {"default": (0, 0, 0), "x+1": (1, 0, 0), "xyz+1": (1, 1, 1)}

# The second set only.
ROUND = ["sphere(1)", "sphere(2)", "cylinder(1,1)", "cylinder(1,2)", "cone(1,1)"]
TURNS = {"z0.7": ("rotate_z", 0.7), "z90": ("rotate_z", PI / 2)}
MORE_SHAPES = {
    "cylinder(1,3)": ("cylinder", (1, 3), 3 * PI),
    "cylinder(0.5,3)": ("cylinder", (0.5, 3), 0.75 * PI),
    "sphere(0.5)": ("sphere", (0.5,), PI / 6),
}
MORE_MOVES = {"z+3": (0, 0, 3), "z+1": (0, 0, 1), "z+0.5": (0, 0, 0.5)}
MORE_TURNS = {"none": None, **TURNS, "x0.7": ("rotate_x", 0.7), "x90": ("rotate_x", PI / 2)}


def first_jobs(scale):
    return [(a, b, m, "none", scale) for m in MOVES for a in SHAPES for b in SHAPES]


def turned_jobs(scale):
    jobs = [(a, b, m, t, scale) for t in TURNS for m in MOVES for a in ROUND for b in ROUND]
    about_z = ["none", *TURNS]
    for rod, ball in (("cylinder(1,3)", "sphere(1)"), ("cylinder(0.5,3)", "sphere(0.5)")):
        for move in ("default", "z+3"):
            jobs += [(rod, ball, move, t, scale) for t in MORE_TURNS]
            jobs += [(ball, rod, move, t, scale) for t in about_z]
    for a, b, move in (
        ("cylinder(1,1)", "cylinder(1,1)", "z+1"),
        ("cylinder(1,2)", "cylinder(1,1)", "z+0.5"),
        ("cylinder(1,1)", "cone(1,1)", "z+1"),
    ):
        jobs += [(a, b, move, t, scale) for t in about_z]
    return jobs


def ocp_common(a, b, folder):
    """The volume of the operands' intersection by OCP's own boolean."""
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Common
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    from ocp_support import read_step

    shapes = []
    for i, node in enumerate((a, b)):
        path = Path(folder) / f"operand{i}.step"
        node.export_step(str(path))
        shapes.append(read_step(path)[0])
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(BRepAlgoAPI_Common(*shapes).Shape(), props, 1e-10, False)
    return props.Mass()


def run_group(job):
    """One pair at one position: {operation: record}."""
    import grid_runner as R
    import jef_scad as js

    a_name, b_name, move, turn, scale = job
    s3 = scale**3
    shapes = SHAPES | MORE_SHAPES
    (fa, aa, va), (fb, ab, vb) = shapes[a_name], shapes[b_name]
    offset = (MOVES | MORE_MOVES)[move]

    def operands():
        a = getattr(js, fa)(*aa)
        b = getattr(js, fb)(*ab)
        if MORE_TURNS[turn]:
            how, angle = MORE_TURNS[turn]
            b = getattr(b, how)(angle)
        b = b.translate(*offset)
        return [n.scale(scale) if scale != 1 else n for n in (a, b)]

    ops = {
        "union": lambda: js.union(*operands()),
        "intersection": lambda: js.intersection(*operands()),
        "a-b": lambda: js.difference(*operands()),
        "b-a": lambda: js.difference(*reversed(operands())),
    }
    with tempfile.TemporaryDirectory(prefix="jef-scad-survey-") as folder:
        raw = {op: R._evaluate_op(fn, Path(folder) / f"{op}.step") for op, fn in ops.items()}
        cells = R.judge_group(f"{a_name}:{b_name}:{move}:none", raw, va * s3, vb * s3, None)
        out = {cid.split(":")[2]: rec for cid, rec in cells.items()}
        try:
            theirs = ocp_common(*operands(), folder)
        except Exception as err:  # noqa: BLE001 - a hint only
            theirs = None
            print(f"OCP failed on {job}: {err}", file=sys.stderr)
    big = max(va, vb) * s3
    for op, rec in out.items():
        if theirs is not None and "volume" in rec:
            ours = R._estimate(op, rec["volume"], va * s3, vb * s3)
            rec["ocp_off"] = abs(ours - theirs) / big
    return job, out


def cause(rec):
    import grid_runner as R

    return R.short_message(rec.get("msg", "")) or rec["why"]


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--set", choices=["first", "turned"], default="first")
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--scale", type=float, default=1)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    jobs = (first_jobs if args.set == "first" else turned_jobs)(args.scale)
    results = {}
    with ProcessPoolExecutor(args.workers) as pool:
        for (a, b, m, turn, _), ops in pool.map(run_group, jobs):
            place = m if turn == "none" else f"{m} {turn}"
            for op, rec in ops.items():
                results[f"{a} | {b} | {place} | {op}"] = rec
    if args.out:
        args.out.write_text(json.dumps(results, indent=1))
    failed = {k: r for k, r in results.items() if not r["pass"]}
    print(f"{len(results)} results, {len(results) - len(failed)} right, {len(failed)} wrong")
    groups = defaultdict(list)
    for key, rec in failed.items():
        groups[cause(rec)].append(key)
    for why, keys in sorted(groups.items(), key=lambda g: -len(g[1])):
        print(f"\n{len(keys)} x {why}")
        for key in keys:
            print("   ", key)
    off = {k: r["ocp_off"] for k, r in results.items() if r["pass"] and r.get("ocp_off", 0) > 1e-5}
    print(f"\npassed, but OCP differs: {len(off)}")
    for key, value in off.items():
        print(f"    {key}: {value:.3g}")


if __name__ == "__main__":
    main()
