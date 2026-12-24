"""Random flat-faced models that add sloped parts to a flush union (goal of 2026-12-24, flush unions).

Each base is two or three boxes that line up flush. One to three convex parts with sloped faces
(wedges, pyramids, hulls of random points) are added: clear of the base, touching it, or sunk into
it. Every model goes through unions in several orders, differences both ways and an intersection.

The truth doesn't come from a boolean. Every part is convex, so a union's volume is an
inclusion-exclusion sum over intersections of convex parts, each clipped here plane by plane. A
result is right when its mesh is watertight, manifold, faces outward and has that volume; an
error is counted apart from a wrong result. Parts that meet only along an edge or at a point are
no exception: the kernel gives each solid its own copy of the edge.

    python flush_union_sweep.py [--bases L,T] [--count 60] [--first 0] [--workers N]

pytest doesn't collect this file; `test_flush_unions.py` runs a few seeds of each base.
"""

import argparse
import itertools
import math
import random
import sys
from collections import Counter
from concurrent.futures import ProcessPoolExecutor

EPS = 1e-9


# ── the truth: convex polyhedra as lists of face polygons ───────────────────────────────────


def _sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def _dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def planes_of(points):
    """The outward planes (n, d), n·x <= d, of the convex hull of a few points."""
    planes = []
    for a, b, c in itertools.combinations(points, 3):
        n = _cross(_sub(b, a), _sub(c, a))
        size = math.sqrt(_dot(n, n))
        if size < 1e-9:
            continue
        n = tuple(x / size for x in n)
        d = _dot(n, a)
        side = [_dot(n, p) - d for p in points]
        if max(side) > EPS and min(side) < -EPS:
            continue
        if max(side) > EPS:
            n, d = tuple(-x for x in n), -d
        if not any(_dot(n, m) > 1 - 1e-12 and abs(d - e) < EPS for m, e in planes):
            planes.append((n, d))
    return planes


BOX = 100.0


def clipped_volume(planes):
    """The volume of the points inside every plane, by clipping a big cube."""
    b = BOX
    v = [(x, y, z) for x in (-b, b) for y in (-b, b) for z in (-b, b)]
    faces = [[v[i] for i in f] for f in ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3))]
    for n, d in planes:
        kept, rim = [], []
        for face in faces:
            out = []
            for p, q in zip(face, face[1:] + face[:1]):
                a, c = (0.0 if abs(s) < EPS else s for s in (_dot(n, p) - d, _dot(n, q) - d))
                if a <= 0:
                    out.append(p)
                if (a < 0 < c) or (c < 0 < a):
                    t = a / (a - c)
                    cut = tuple(p[i] + t * (q[i] - p[i]) for i in range(3))
                    out.append(cut)
                    rim.append(cut)
                elif a == 0:
                    rim.append(p)
            if len(out) >= 3 and _area(out) > 1e-12:
                kept.append(out)
        if not kept:
            return 0.0
        # a face that already lies in the plane is the cap
        if not any(all(abs(_dot(n, p) - d) < EPS for p in face) for face in kept):
            cap = _cap(rim, n)
            if len(cap) >= 3:
                kept.append(cap)
        faces = kept
    centre = faces[0][0]
    total = 0.0
    for face in faces:
        for p, q in zip(face[1:], face[2:]):
            total += abs(_dot(_sub(face[0], centre), _cross(_sub(p, centre), _sub(q, centre))))
    return total / 6


def _area(face):
    total = (0.0, 0.0, 0.0)
    for p, q in zip(face[1:], face[2:]):
        c = _cross(_sub(p, face[0]), _sub(q, face[0]))
        total = tuple(a + b for a, b in zip(total, c))
    return math.sqrt(_dot(total, total)) / 2


def _cap(rim, n):
    if not rim:
        return []
    c = tuple(sum(p[i] for p in rim) / len(rim) for i in range(3))
    u = _cross(n, (1, 0, 0) if abs(n[0]) < 0.8 else (0, 1, 0))
    w = _cross(n, u)
    return sorted(rim, key=lambda p: math.atan2(_dot(_sub(p, c), w), _dot(_sub(p, c), u)))


class Truth:
    """Volumes of booleans of convex parts, by inclusion-exclusion."""

    def __init__(self, parts):
        self.planes = [planes_of(p) for p in parts]
        self.memo = {}

    def common(self, ids):
        key = frozenset(ids)
        if key not in self.memo:
            # nothing is left of a larger set when a smaller one is already empty
            smaller = any(self.memo.get(key - {i}) == 0.0 for i in key)
            volume = 0.0 if smaller else clipped_volume([p for i in sorted(key) for p in self.planes[i]])
            self.memo[key] = volume if volume > 1e-10 else 0.0
        return self.memo[key]

    def union(self, ids, within=()):
        """The volume of the union of `ids`, or of its part inside every one of `within`."""
        total = 0.0
        for k in range(1, len(ids) + 1):
            for some in itertools.combinations(ids, k):
                total += (-1) ** (k + 1) * self.common([*some, *within])
        return total

    def both(self, a, b):
        """The volume common to union(a) and union(b)."""
        return self.union(a) + self.union(b) - self.union([*a, *b])


# ── the models ───────────────────────────────────────────────────────────────────────────────


def box(size, at=(0, 0, 0)):
    return [tuple(at[i] + size[i] * k[i] for i in range(3)) for k in itertools.product((0, 1), repeat=3)]


BASES = {
    "one box": [box((6, 4, 1))],
    "floor and wall": [box((6, 4, 1)), box((6, 1, 4), (0, 3, 0))],
    "not flush": [box((6, 4, 1)), box((5, 2, 4), (0.5, 3, -0.5))],
    "stacked": [box((6, 4, 1)), box((6, 4, 1), (0, 0, 1))],
    "end to end": [box((3, 4, 1)), box((3, 4, 1), (3, 0, 0))],
    "wall on floor": [box((6, 4, 1)), box((6, 1, 3), (0, 3, 1))],
    "T": [box((6, 4, 1)), box((6, 1, 3), (0, 1.5, 1))],
    "box corner": [box((6, 4, 1)), box((6, 1, 4), (0, 3, 0)), box((1, 4, 4))],
}


def added_part(rng, grid):
    """A convex part near the base: a wedge, a pyramid or a hull of random points."""

    def at(lo, hi):
        return rng.randint(2 * lo, 2 * hi) / 2 if grid else rng.uniform(lo, hi)

    while True:
        kind = rng.randrange(3)
        if kind == 0:
            x, d = at(-1, 5), at(1, 2)
            profile = [(at(-1, 4), at(-1, 4)) for _ in range(3)]
            pts = [(X, y, z) for X in (x, x + d) for y, z in profile]
        elif kind == 1:
            x, y, z, s = at(-1, 5), at(-1, 3), at(-1, 3), at(1, 2)
            pts = [(x, y, z), (x + s, y, z), (x + s, y + s, z), (x, y + s, z), (at(0, 6), at(0, 4), z + at(1, 3))]
        else:
            pts = [(at(-1, 7), at(-1, 5), at(-1, 4)) for _ in range(rng.randint(4, 6))]
        pts = sorted(set(pts))
        if len(pts) < 4:
            continue
        planes = planes_of(pts)
        if len(planes) >= 4 and clipped_volume(planes) > 0.3:
            return pts


def model(base, seed):
    """(the base's parts, the added parts), as lists of points, and how the whole is turned."""
    rng = random.Random(f"{base}/{seed}")
    grid = rng.random() < 0.5
    stretch = [1.0, 1.0, 1.0] if grid else [rng.uniform(0.7, 1.4) for _ in range(3)]
    parts = [[tuple(c * s for c, s in zip(p, stretch)) for p in part] for part in BASES[base]]
    added = [added_part(rng, grid) for _ in range(rng.choice((1, 1, 2, 3)))]
    turn = None
    if rng.random() < 0.5:
        turn = (tuple(rng.gauss(0, 1) for _ in range(3)), rng.uniform(0, 2 * math.pi))
    return parts, added, turn, rng


def solid(js, points, turn):
    lo = [min(p[i] for p in points) for i in range(3)]
    hi = [max(p[i] for p in points) for i in range(3)]
    is_box = len(points) == 8 and all(p[i] in (lo[i], hi[i]) for p in points for i in range(3))
    node = js.cuboid(*(h - l for h, l in zip(hi, lo))).translate(*lo) if is_box else js.convex_hull(points)
    return node.rotate(*turn) if turn else node


def operations(js, parts, added, turn, rng):
    """name -> (the boolean, the true volume)."""
    n, every = len(parts), parts + added
    truth = Truth(every)
    ids, tools = list(range(n)), list(range(n, len(every)))
    nodes = [solid(js, p, turn) for p in every]
    everything = truth.union(ids + tools)
    mixed = ids + tools
    rng.shuffle(mixed)

    def base():
        return js.union(*nodes[:n]) if n > 1 else nodes[0]

    def cutter():
        return js.union(*nodes[n:]) if len(tools) > 1 else nodes[n]

    return {
        "union, base first": (lambda: js.union(*nodes), everything),
        "union, base last": (lambda: js.union(*nodes[n:], *nodes[:n]), everything),
        "union, shuffled": (lambda: js.union(*(nodes[i] for i in mixed)), everything),
        "base - parts": (lambda: js.difference(base(), *nodes[n:]), everything - truth.union(tools)),
        "parts - base": (lambda: js.difference(cutter(), base()), everything - truth.union(ids)),
        "intersection": (lambda: js.intersection(base(), cutter()), truth.both(ids, tools)),
    }


def judge(js, make, want):
    """None if the result is right, or what is wrong with it."""
    try:
        node = make()
        solids = node.num_solids()
        if want < 1e-9:
            return None if solids == 0 else f"wrong: {solids} solids where nothing is left"
        mesh = node.mesh()
    except (RuntimeError, ValueError) as e:
        return "error: " + str(e)[:150]
    if not mesh.is_watertight() or not mesh.is_manifold():
        return "wrong: the mesh is not closed and manifold"
    got = mesh.signed_volume()
    if abs(got - want) > 1e-6 * max(want, 1.0):
        return f"wrong: volume {got:.9f}, not {want:.9f}"
    return None


def run(base, seed):
    import jef_scad as js

    parts, added, turn, rng = model(base, seed)
    return {name: judge(js, *op) for name, op in operations(js, parts, added, turn, rng).items()}


def _job(args):
    return args, run(*args)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bases", default=",".join(BASES))
    parser.add_argument("--count", type=int, default=60)
    parser.add_argument("--first", type=int, default=0)
    parser.add_argument("--workers", type=int, default=6)
    parser.add_argument("--quiet", action="store_true", help="only the totals")
    args = parser.parse_args()
    jobs = [(b, s) for b in args.bases.split(",") for s in range(args.first, args.first + args.count)]
    total, bad, wrong = Counter(), Counter(), Counter()
    with ProcessPoolExecutor(args.workers) as pool:
        for (base, seed), ops in pool.map(_job, jobs, chunksize=4):
            for op, why in ops.items():
                for key in (base, op):
                    total[key] += 1
                    bad[key] += why is not None
                    wrong[key] += why is not None and why.startswith("wrong")
                if why and not args.quiet:
                    print(f"{base} {seed} {op}: {why}")
    for key in total:
        print(f"{key}: {total[key] - bad[key]} of {total[key]} right, {wrong[key]} wrong without an error")
    sys.exit(1 if any(wrong.values()) else 0)


if __name__ == "__main__":
    main()
