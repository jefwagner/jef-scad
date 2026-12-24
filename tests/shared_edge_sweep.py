"""Random models whose operands share edges, rims, seams or a point of contact (goal of
2026-12-24, shared edges).

Each family draws sizes and turns the round solids about their own axes, keeping the contact
it is about; then the whole model is scaled by 1e-3 to 1e3, rotated and moved. Every model goes
through all four operations and is judged as a grid cell is (`grid_runner.py`), against the
closed form of the operands' common volume where there is one.

    python shared_edge_sweep.py [--families rod,base-circle] [--count 200] [--workers N]

pytest doesn't collect this file; `test_shared_edges.py` runs a few seeds of each family.
"""

import argparse
import math
import random
import sys
import tempfile
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

PI = math.pi


def cylinder_volume(r, h):
    return PI * r * r * h


def cone_volume(r, h):
    return PI * r * r * h / 3


def ball_volume(r):
    return 4 / 3 * PI * r**3


def turned(node, rng):
    """About its own (z) axis: the same solid with its seam elsewhere."""
    return node.rotate_z(rng.choice([0, 0.7, PI / 2, PI, rng.uniform(0, 2 * PI)]))


def any_way_round(ball, rng):
    """A ball turned about any axis: the same solid with its poles and equator elsewhere."""
    kind = rng.randrange(4)
    if kind == 0:
        return ball
    if kind == 1:
        return turned(ball, rng)
    if kind == 2:
        return ball.rotate_x(PI / 2)
    return ball.rotate((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1)), rng.uniform(0, 2 * PI))


def rod(js, rng):
    """A cylinder and a ball of its radius centred on one of its ends."""
    r, h = rng.uniform(0.2, 2), rng.uniform(0.2, 5)
    z = rng.choice([0, h])
    reach = min(h, r)
    common = PI * (r * r * reach - reach**3 / 3)
    ball = any_way_round(js.sphere(r), rng).translate(0, 0, z)
    return turned(js.cylinder(r, h), rng), ball, cylinder_volume(r, h), ball_volume(r), common


def equator_plane(js, rng):
    """A cylinder or cone standing off centre in the plane of a ball's equator."""
    r = rng.uniform(0.5, 2)
    a, h = r * rng.uniform(0.2, 1.3), rng.uniform(0.3, 3)
    d = rng.uniform(max(abs(r - a), 0) + 0.05 * r, r + a - 0.05 * r)
    make, volume = rng.choice([(js.cylinder, cylinder_volume), (js.cone, cone_volume)])
    solid = turned(make(a, h), rng).translate(d, 0, 0)
    return solid, turned(js.sphere(r), rng), volume(a, h), ball_volume(r), None


def base_circle(js, rng):
    """Two cylinders or cones on one base circle, on the same side of it."""
    r = rng.uniform(0.2, 2)
    kinds = [(js.cylinder, cylinder_volume), (js.cone, cone_volume)]
    (ma, va), (mb, vb) = rng.choice(kinds), rng.choice(kinds)
    ha = rng.uniform(0.2, 3)
    hb = ha * rng.choice([rng.uniform(0.3, 0.8), rng.uniform(1.25, 3)])
    if ma is mb:
        common = min(va(r, ha), vb(r, hb))
    else:
        cone_h, cyl_h = (ha, hb) if ma is js.cone else (hb, ha)
        top = r * max(0.0, 1 - cyl_h / cone_h)
        cut = min(cyl_h, cone_h)
        common = PI * cut * (r * r + r * top + top * top) / 3
    return turned(ma(r, ha), rng), turned(mb(r, hb), rng), va(r, ha), vb(r, hb), common


def same_wall(js, rng):
    """Two cylinders of one radius and axis, end to end or overlapping."""
    r, ha, hb = rng.uniform(0.2, 2), rng.uniform(0.3, 3), rng.uniform(0.3, 3)
    z = rng.choice([ha, 0, ha * rng.uniform(0.1, 0.9), -hb])
    common = cylinder_volume(r, max(0.0, min(ha, z + hb) - max(0.0, z)))
    b = turned(js.cylinder(r, hb), rng).translate(0, 0, z)
    return turned(js.cylinder(r, ha), rng), b, cylinder_volume(r, ha), cylinder_volume(r, hb), common


def box_edge(js, rng):
    """A box with a corner on a cylinder's axis and an edge or two along its wall."""
    r, h = rng.uniform(0.3, 2), rng.uniform(0.3, 2)
    y = rng.choice([r, r * rng.uniform(0.3, 0.9), r * rng.uniform(1.1, 2)])
    hb = h * rng.choice([1, 1, rng.uniform(0.3, 0.9), rng.uniform(1.1, 2)])
    side = min(y, r)
    area = 0.5 * (side * math.sqrt(r * r - side * side) + r * r * math.asin(side / r))
    common = area * min(h, hb)
    return js.cuboid(r, y, hb), turned(js.cylinder(r, h), rng), r * y * hb, cylinder_volume(r, h), common


def inscribed(js, rng):
    """A round solid that just fits inside a box, a ball or a cylinder."""
    r = rng.uniform(0.3, 2)
    kind = rng.randrange(6)
    if kind == 0:  # a ball in a box, touching two to six walls
        x, y, z = (2 * r * rng.choice([1, 1, rng.uniform(1.1, 2)]) for _ in range(3))
        ball = any_way_round(js.sphere(r), rng).translate(r, r, r)
        return js.cuboid(x, y, z), ball, x * y * z, ball_volume(r), ball_volume(r)
    if kind == 1:  # a cone in a box, its tip on the top
        h, z = rng.uniform(0.3, 2), rng.uniform(0.3, 1)
        cone = turned(js.cone(r, h), rng).translate(r, r, z)
        return js.cuboid(2 * r, 2 * r, z + h), cone, 4 * r * r * (z + h), cone_volume(r, h), cone_volume(r, h)
    if kind == 2:  # a cone in a ball, its base circle and its tip on it
        big = r * rng.choice([1, rng.uniform(1.05, 2)])
        z = -math.sqrt(max(big * big - r * r, 0))
        cone = turned(js.cone(r, big - z), rng).translate(0, 0, z)
        return js.sphere(big), cone, ball_volume(big), cone_volume(r, big - z), cone_volume(r, big - z)
    if kind == 3:  # a cylinder in a ball
        half = r * rng.uniform(0.3, 2)
        big = math.hypot(r, half)
        rod_ = turned(js.cylinder(r, 2 * half), rng).translate(0, 0, -half)
        return js.sphere(big), rod_, ball_volume(big), cylinder_volume(r, 2 * half), cylinder_volume(r, 2 * half)
    if kind == 4:  # a box in a ball, every corner on it
        x, y, z = (r * rng.uniform(0.4, 1.5) for _ in range(3))
        big = math.sqrt(x * x + y * y + z * z) / 2
        box = js.cuboid(x, y, z).translate(-x / 2, -y / 2, -z / 2)
        return any_way_round(js.sphere(big), rng), box, ball_volume(big), x * y * z, x * y * z
    # a ball in a cylinder, touching the wall all round, and maybe the ends
    h = 2 * r * rng.choice([1, rng.uniform(1.1, 2)])
    ball = any_way_round(js.sphere(r), rng).translate(0, 0, r)
    return js.cylinder(r, h), ball, cylinder_volume(r, h), ball_volume(r), ball_volume(r)


def cone_tip(js, rng):
    """A box with a corner exactly on a cone's tip.

    Its other sides stay 2% of the radius clear of the base circle: nearer than the circle's
    own chord error, the coarse mesh of the check can't fit between them."""
    r, h = rng.uniform(0.3, 2), rng.uniform(0.3, 2)
    x, y, z = (rng.uniform(0.3, 2) for _ in range(3))
    while min(abs(d - r) for d in (x, y, math.hypot(x, y))) < 0.02 * r:
        x, y = rng.uniform(0.3, 2), rng.uniform(0.3, 2)
    dx, dy = rng.choice([0, -x]), rng.choice([0, -y])
    dz = h - z if rng.random() < 0.7 else h
    cone = turned(js.cone(r, h), rng)
    return js.cuboid(x, y, z).translate(dx, dy, dz), cone, x * y * z, cone_volume(r, h), None


def corner_on_wall(js, rng):
    """A box with a corner on the wall of a cylinder, a cone or a ball, often on its seam."""
    r, h, f = rng.uniform(0.5, 2), rng.uniform(1, 3), rng.uniform(0.2, 0.8)
    kind = rng.randrange(3)
    if kind == 0:
        solid, volume, at, z = js.cylinder(r, h), cylinder_volume(r, h), r, f * h
    elif kind == 1:
        solid, volume, at, z = js.cone(r, h), cone_volume(r, h), r * (1 - f), f * h
    else:
        lat = PI * (f - 0.5)
        solid, volume, at, z = js.sphere(r), ball_volume(r), r * math.cos(lat), r * math.sin(lat)
    around = rng.choice([rng.randrange(8) * PI / 4, rng.uniform(0, 2 * PI)])
    sides = [r * rng.uniform(0.4, 2.5) for _ in range(3)]
    box = js.cuboid(*sides).translate(*(-d * rng.randrange(2) for d in sides))
    if rng.random() < 0.5:
        box = box.rotate_z(rng.uniform(0, 2 * PI)).rotate_x(rng.uniform(-1, 1))
    box = box.translate(at * math.cos(around), at * math.sin(around), z)
    return solid, box, volume, math.prod(sides), None


FAMILIES = {
    "rod": rod,
    "equator-plane": equator_plane,
    "base-circle": base_circle,
    "same-wall": same_wall,
    "box-edge": box_edge,
    "inscribed": inscribed,
    "cone-tip": cone_tip,
    "corner-on-wall": corner_on_wall,
}


def model(family, seed, placed=True):
    """(a, b, volume of a, of b, of the common part or None, scale)."""
    import jef_scad as js

    rng = random.Random(f"{family} {seed}")
    a, b, va, vb, common = FAMILIES[family](js, rng)
    if not placed:
        return a, b, va, vb, common, 1.0
    scale = 10 ** rng.uniform(-3, 3)
    axis, angle = [rng.gauss(0, 1) for _ in range(3)], rng.uniform(0, 2 * PI)
    move = [rng.uniform(-3, 3) * scale for _ in range(3)]
    a, b = (n.scale(scale).rotate(tuple(axis), angle).translate(*move) for n in (a, b))
    s3 = scale**3
    return a, b, va * s3, vb * s3, None if common is None else common * s3, scale


def judge(family, seed, placed=True):
    """{operation: record} for one model, each record as `grid_runner.judge_group` makes it."""
    import grid_runner as R
    import jef_scad as js

    a, b, va, vb, common, _ = model(family, seed, placed)
    ops = {
        "union": lambda: js.union(a, b),
        "intersection": lambda: js.intersection(a, b),
        "a-b": lambda: js.difference(a, b),
        "b-a": lambda: js.difference(b, a),
    }
    with tempfile.TemporaryDirectory(prefix="jef-scad-sweep-") as folder:
        raw = {op: R._evaluate_op(fn, Path(folder) / f"{op}.step") for op, fn in ops.items()}
    cells = R.judge_group("a:b:sweep:none", raw, va, vb, common)
    return {cid.split(":")[2]: rec for cid, rec in cells.items()}


def _job(args):
    return args, judge(*args)


def main():
    import grid_runner as R

    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--families", default=",".join(FAMILIES))
    parser.add_argument("--count", type=int, default=200)
    parser.add_argument("--first", type=int, default=0)
    parser.add_argument("--workers", type=int, default=6)
    parser.add_argument("--in-place", action="store_true", help="don't scale, rotate and move the model")
    args = parser.parse_args()
    seeds = range(args.first, args.first + args.count)
    jobs = [(f, s, not args.in_place) for f in args.families.split(",") for s in seeds]
    wrong, tally, models = Counter(), Counter(), Counter()
    with ProcessPoolExecutor(args.workers) as pool:
        for (family, seed, _), ops in pool.map(_job, jobs, chunksize=4):
            bad = {op: rec for op, rec in ops.items() if not rec["pass"]}
            tally[family] += len(ops)
            models[family] += bool(bad)
            for op, rec in bad.items():
                wrong[family] += 1
                print(f"{family} {seed} {op}: {R.short_message(rec.get('msg', '')) or rec['why']}")
    for family in tally:
        print(f"{family}: {tally[family] - wrong[family]} of {tally[family]} right, {models[family]} models with a failure")


if __name__ == "__main__":
    main()
