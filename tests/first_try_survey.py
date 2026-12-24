"""A survey of the models a new user types first (goal of 2026-12-24, step 4).

Every ordered pair of seven plain shapes, at their default positions and with the second
one moved by (1, 0, 0) and (1, 1, 1), through all four operations. Unlike the grid, which
places its shapes to overlap clearly or to coincide by design, these meet wherever round
numbers put them: corners on spheres, faces tangent to walls, equal radii.

Each result is checked as a grid cell is (`grid_runner.py`): no unexpected error, a STEP
file OCP reads back as valid, a watertight, manifold, outward mesh, and volumes that agree
by inclusion-exclusion. The intersection is also compared with OCP's own boolean of the
two operands ("OCP differs"), which is a hint, not a verdict: OCP can be wrong here too.

    python first_try_survey.py [--workers N] [--out results.json] [--scale S]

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

    a_name, b_name, move, scale = job
    s3 = scale**3
    (fa, aa, va), (fb, ab, vb) = SHAPES[a_name], SHAPES[b_name]

    def operands():
        a = getattr(js, fa)(*aa)
        b = getattr(js, fb)(*ab).translate(*MOVES[move])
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
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--scale", type=float, default=1)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    jobs = [(a, b, m, args.scale) for m in MOVES for a in SHAPES for b in SHAPES]
    results = {}
    with ProcessPoolExecutor(args.workers) as pool:
        for (a, b, m, _), ops in pool.map(run_group, jobs):
            for op, rec in ops.items():
                results[f"{a} | {b} | {m} | {op}"] = rec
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
