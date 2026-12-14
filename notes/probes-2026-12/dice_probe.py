"""Dice MVP probe for notes/state-2026-12.md, item 2.

Run from the repo root:  uv run python notes/probes-2026-12/dice_probe.py [mode ...]

Modes: `one` (the current path: one difference per die, auto-fit and small
explicit size), `seq` (sequential engraving: per face forwards and reversed,
per glyph forwards and reversed, auto-fit size). Default: both.

Blanks: d4, d6, d8, d10 (0-9), d12, d20, d100 (00-90), each regular and
oblique (the vertices through one fixed shear + rotation, then hulled). For
each run it prints: closed (watertight), manifold (2-manifold and consistently
oriented: every edge used once each way), signed volume > 0, volume against
blank - text area x depth, and the smallest triangle angle of the default and
the Delaunay mesh, in radians. With refinement (the default; goal
2026-12-14), also the refined mesh's smallest angle, triangle counts before and
after, closed / manifold / volume after refinement, the refine stats and the
wall times of the boolean, the mesh and the refinement.

Options: `--refine=<radians>` (default pi/9; `pi` may appear in the
expression), `--no-refine`, `--locked-edges` (the per-patch refiner that
never splits a b-rep edge, as before `split_brep_edges`), `--dice=d4,d20`. Every exception, panics
included, is caught and printed.
"""

import math
import sys
import time
import warnings

import jefscad as js
from jefscad import dice

FONT = "tests/data/DejaVuSans.ttf"
# Refinement of each `one` result (decision 4 of goal 2026-12-14: opt-in).
# `--refine=<min angle, radians>` sets the bound; `--no-refine` skips it.
REFINE = math.pi / 9
REFINE_MAX_INSERTIONS = 200_000
# Ruppert refinement that may split b-rep edges (`--locked-edges` turns it off
# and uses the per-patch refiner of R2-R4, which keeps them locked).
SPLIT_BREP_EDGES = True
PHI = (1 + 5**0.5) / 2


def trapezohedron(n=5, h=0.1):
    """Pentagonal trapezohedron with exactly planar kites (apex height solved)."""
    up = [(math.cos(2 * math.pi * k / n), math.sin(2 * math.pi * k / n), h) for k in range(n)]
    lo = [(math.cos(2 * math.pi * (k + 0.5) / n), math.sin(2 * math.pi * (k + 0.5) / n), -h) for k in range(n)]

    def off_plane(H):
        a, u0, u1, l0 = (0.0, 0.0, H), up[0], up[1], lo[0]
        e1 = [u0[i] - a[i] for i in range(3)]
        e2 = [u1[i] - a[i] for i in range(3)]
        nrm = (e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0])
        return sum(nrm[i] * (l0[i] - a[i]) for i in range(3))

    lo_h, hi_h = h + 1e-6, 50.0
    f_lo = off_plane(lo_h)
    for _ in range(200):
        mid = 0.5 * (lo_h + hi_h)
        if (off_plane(mid) > 0) == (f_lo > 0):
            lo_h, f_lo = mid, off_plane(mid)
        else:
            hi_h = mid
    H = 0.5 * (lo_h + hi_h)
    return up + lo + [(0.0, 0.0, H), (0.0, 0.0, -H)]


def signs(*axes):
    out = [()]
    for vals in axes:
        out = [p + (v,) for p in out for v in vals]
    return out


VERTS = {
    "d4": [(1, 1, 1), (1, -1, -1), (-1, 1, -1), (-1, -1, 1)],
    "d6": signs((-1, 1), (-1, 1), (-1, 1)),
    "d8": [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)],
    "d10": trapezohedron(),
    "d12": signs((-1, 1), (-1, 1), (-1, 1))
    + [(0, y / PHI, z * PHI) for y, z in signs((-1, 1), (-1, 1))]
    + [(x / PHI, y * PHI, 0) for x, y in signs((-1, 1), (-1, 1))]
    + [(x * PHI, 0, z / PHI) for x, z in signs((-1, 1), (-1, 1))],
    "d20": [(0, y, z * PHI) for y, z in signs((-1, 1), (-1, 1))]
    + [(x, y * PHI, 0) for x, y in signs((-1, 1), (-1, 1))]
    + [(x * PHI, 0, z) for x, z in signs((-1, 1), (-1, 1))],
}
VERTS["d100"] = VERTS["d10"]


def label(n):
    s = str(n)
    return s + "." if s in ("6", "9") else s


LABELS = {
    "d4": [label(i) for i in range(1, 5)],
    "d6": [label(i) for i in range(1, 7)],
    "d8": [label(i) for i in range(1, 9)],
    "d10": [label(i) for i in range(0, 10)],
    "d12": [label(i) for i in range(1, 13)],
    "d20": [label(i) for i in range(1, 21)],
    "d100": [f"{10 * i:02d}" for i in range(10)],
}


def oblique_map(p):
    """A fixed shear, then a rotation about (1, 2, 3) by 0.6 rad."""
    x, y, z = p
    x, y = x + 0.35 * y + 0.2 * z, y + 0.25 * z
    ax = (1 / 14**0.5, 2 / 14**0.5, 3 / 14**0.5)
    c, s = math.cos(0.6), math.sin(0.6)
    dot = ax[0] * x + ax[1] * y + ax[2] * z
    cr = (ax[1] * z - ax[2] * y, ax[2] * x - ax[0] * z, ax[0] * y - ax[1] * x)
    return tuple((x, y, z)[i] * c + cr[i] * s + ax[i] * dot * (1 - c) for i in range(3))


def blank(die, oblique):
    pts = [tuple(float(v) for v in p) for p in VERTS[die]]
    if oblique:
        pts = [oblique_map(p) for p in pts]
    return js.convex_hull(pts), pts


def inradius(node, pts):
    c = tuple(sum(p[i] for p in pts) / len(pts) for i in range(3))
    return min(
        sum(f["normal"][i] * (f["center"][i] - c[i]) for i in range(3)) for f in node.faces()
    )


def fitted(face, text, size):
    """(frame, path) exactly as engrave_labels builds them."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        return dice._fitted_face_text(face, FONT, text, size, 0.15, 0.0, (0.0, 0.0, 1.0))


def auto_size(face, text):
    frame = dice.face_frame(face)
    (lo, hi) = dice.face_outline(face, frame).bounds()
    target = min(hi[0] - lo[0], hi[1] - lo[1])
    fit = dice._text_fit(frame, FONT, text)
    return min(target, fit) if fit is not None else target


def refine_opts(min_angle):
    """Refinement options for a quality bound of `min_angle` radians.

    The radius-edge bound is the one that bound implies, R/e = 1/(2 sin θ), so
    the two criteria agree.
    """
    return dict(
        min_angle=min_angle,
        max_radius_edge=1 / (2 * math.sin(min_angle)),
        max_insertions=REFINE_MAX_INSERTIONS,
        planar_only=False,
        split_brep_edges=SPLIT_BREP_EDGES,
    )


def measure(result, expected):
    """Angles in radians. Times in seconds: the boolean (compile), the default
    mesh, the Delaunay mesh, and the refinement of the default mesh."""
    out = {}
    t = time.perf_counter()
    out["solids"] = result.num_solids()
    out["t_bool"] = round(time.perf_counter() - t, 2)
    t = time.perf_counter()
    m = result.mesh()
    out["t_mesh"] = round(time.perf_counter() - t, 2)
    out["closed"] = m.is_watertight()
    out["manifold"] = m.is_manifold()
    out["svol>0"] = m.signed_volume() > 0
    out["vol_err%"] = round(100 * (m.volume() - expected) / expected, 3)
    q = m.quality()
    out["min_angle"] = round(q["min_angle"], 6)
    out["tris"] = q["triangle_count"]
    md = result.mesh(delaunay=True)
    out["min_angle_dl"] = round(md.quality()["min_angle"], 6)
    out["dl_closed+manifold"] = md.is_watertight() and md.is_manifold()
    if REFINE is not None:
        t = time.perf_counter()
        stats = m.refine(**refine_opts(REFINE))
        out["t_refine"] = round(time.perf_counter() - t, 2)
        qr = m.quality(sharp_corner=REFINE)
        out["min_angle_ref"] = round(qr["min_angle"], 6)
        # Decision 2's measure: away from input corners sharper than the bound.
        out["min_angle_ref_away"] = round(qr["min_angle_away_from_sharp_corners"], 6)
        out["sharp_corners"] = qr["sharp_corners"]
        out["tris_ref"] = qr["triangle_count"]
        out["ref_closed"] = m.is_watertight()
        out["ref_manifold"] = m.is_manifold()
        out["ref_vol_err%"] = round(100 * (m.volume() - expected) / expected, 3)
        out["ref_stats"] = {k: stats.get(k) for k in ("inserted", "boundary_splits", "rejected", "remaining_bad", "exempt")}
    return out


def run(name, build, expected):
    t0 = time.time()
    try:
        with warnings.catch_warnings(record=True) as w:
            warnings.simplefilter("always")
            result = build()
            res = measure(result, expected)
        res["warnings"] = len(w)
        ok = res["closed"] and res["manifold"] and res["solids"] == 1 and res["svol>0"] and abs(res["vol_err%"]) < 1
        if REFINE is not None:
            ok = ok and res["ref_closed"] and res["ref_manifold"] and abs(res["ref_vol_err%"]) < 1
        status = "OK" if ok else "BAD"
        print(f"{status:4} {name:42} {time.time() - t0:6.1f}s {res}", flush=True)
    except BaseException as e:  # PanicException derives from BaseException
        msg = str(e).split("[while computing")[0].strip()[:180]
        print(f"FAIL {name:42} {time.time() - t0:6.1f}s {type(e).__name__}: {msg}", flush=True)


def case(die, oblique):
    node, pts = blank(die, oblique)
    faces = node.faces()
    labels = LABELS[die]
    assert len(faces) == len(labels), (die, len(faces), len(labels))
    depth = 0.04 * inradius(node, pts)
    vol0 = node.mesh().volume()
    return node, faces, labels, depth, vol0


def mode_one(die, oblique):
    node, faces, labels, depth, vol0 = case(die, oblique)
    tag = f"{die} {'oblique' if oblique else 'regular'}"
    for size_name in ("auto", "small"):
        sizes = {}
        removed = 0.0
        for i, text in enumerate(labels):
            size = None if size_name == "auto" else 0.4 * auto_size(faces[i], text)
            sizes[i] = size
            removed += fitted(faces[i], text, size)[1].area()
        expected = vol0 - removed * depth
        size_arg = None if size_name == "auto" else sizes
        run(
            f"{tag} one-diff {size_name}",
            lambda: dice.engrave_labels(node, dict(enumerate(labels)), FONT, depth=depth, size=size_arg),
            expected,
        )


def mode_one_vertex(oblique):
    """The real d4 (goal 2026-12-14, decision 6): a number per vertex, three
    glyphs per face, each top towards its vertex (`engrave_vertex_labels`).
    Small = 0.4 x the smallest auto size of the die's slots."""
    node, _, _, depth, vol0 = case("d4", oblique)
    tag = f"d4v {'oblique' if oblique else 'regular'}"
    labels = {i: str(i + 1) for i in range(len(dice.polytope_vertices(node)))}
    auto = min(sl.size for sl in dice.vertex_label_layout(node, labels, FONT))
    for size_name, size in (("auto", None), ("small", 0.4 * auto)):
        slots = dice.vertex_label_layout(node, labels, FONT, size=size)
        expected = vol0 - sum(sl.path.area() for sl in slots) * depth
        run(
            f"{tag} one-diff {size_name}",
            lambda: dice.engrave_vertex_labels(node, labels, FONT, depth=depth, size=size),
            expected,
        )


def mode_seq(die, oblique):
    node, faces, labels, depth, vol0 = case(die, oblique)
    tag = f"{die} {'oblique' if oblique else 'regular'}"
    overcut = 0.001 * depth
    tools = []  # (face index, [component tools])
    removed = 0.0
    for i, text in enumerate(labels):
        frame, path = fitted(faces[i], text, None)
        removed += path.area()
        tools.append((i, dice._extrude_parts_on_face(path, frame, depth, overcut)))
    expected = vol0 - removed * depth

    def per_face(order):
        def build():
            n = node
            for i in order:
                n = js.difference(n, dice._combine_tools(tools[i][1]))
            return n
        return build

    def per_glyph(order):
        def build():
            n = node
            for i in order:
                for t in tools[i][1]:
                    n = js.difference(n, t)
            return n
        return build

    fwd = list(range(len(labels)))
    rev = fwd[::-1]
    run(f"{tag} seq per-face fwd", per_face(fwd), expected)
    run(f"{tag} seq per-face rev", per_face(rev), expected)
    run(f"{tag} seq per-glyph fwd", per_glyph(fwd), expected)
    run(f"{tag} seq per-glyph rev", per_glyph(rev), expected)


ISOLATE = [("d12", True), ("d20", False), ("d20", True), ("d100", False), ("d100", True)]


def mode_isolate(die, oblique):
    """Engrave one face at a time; report the face, label and step that fails."""
    node, faces, labels, depth, _ = case(die, oblique)
    tag = f"{die} {'oblique' if oblique else 'regular'}"
    for size_name in ("auto", "small"):
        ok = 0
        for i, text in enumerate(labels):
            step = "text"
            try:
                size = None if size_name == "auto" else 0.4 * auto_size(faces[i], text)
                frame, path = fitted(faces[i], text, size)
                step = "tools"
                tools = dice._extrude_parts_on_face(path, frame, depth, 0.001 * depth)
                step = "boolean"
                result = js.difference(node, dice._combine_tools(tools))
                step = "mesh"
                m = result.mesh()
                if not (m.is_watertight() and m.is_manifold()):
                    raise RuntimeError("mesh not closed/manifold")
                ok += 1
            except BaseException as e:
                msg = str(e).split("[while computing")[0].strip()[:150]
                print(f"FAIL {tag} {size_name} face {i} {text!r} at {step}: {type(e).__name__}: {msg}", flush=True)
        print(f"     {tag} {size_name}: {ok}/{len(labels)} faces engrave alone", flush=True)


if __name__ == "__main__":
    args = []
    only = None
    for a in sys.argv[1:]:
        if a.startswith("--refine="):
            REFINE = float(eval(a.split("=", 1)[1], {"pi": math.pi}))
        elif a == "--no-refine":
            REFINE = None
        elif a == "--locked-edges":
            SPLIT_BREP_EDGES = False
        elif a.startswith("--dice="):
            only = a.split("=", 1)[1].split(",")
        else:
            args.append(a)
    if args == ["isolate"]:
        for die, oblique in ISOLATE:
            mode_isolate(die, oblique)
        sys.exit(0)
    modes = args or ["one", "seq"]
    for mode in modes:
        for die in LABELS:
            if only and die not in only:
                continue
            for oblique in (False, True):
                try:
                    (mode_one if mode == "one" else mode_seq)(die, oblique)
                except BaseException as e:
                    print(f"FAIL {die} {'oblique' if oblique else 'regular'} setup ({mode}): {type(e).__name__}: {e}", flush=True)
        if mode == "one" and (not only or "d4v" in only):
            for oblique in (False, True):
                try:
                    mode_one_vertex(oblique)
                except BaseException as e:
                    print(f"FAIL d4v {'oblique' if oblique else 'regular'} setup: {type(e).__name__}: {e}", flush=True)
