"""Run the geometry grid: evaluate groups of cells, isolated in worker processes.

A *group* is one pair of shapes, one placement and one transform (``grid_cells.py``). A
worker builds each of the group's booleans, exports every non-empty result to STEP and
reads it back with OCP, then judges the whole group's volumes together (decision 7):

- every op gives an estimate of vol(A n B): the intersection itself, A + B - union,
  A - (A - B), B - (B - A); A's and B's volumes are closed forms (times the transform's
  |det|), never jefscad's own ``volume()``;
- where the placement has a closed form for vol(A n B), each op's estimate is held to it;
  otherwise an op passes when its estimate agrees with another op's;
- the bar is 1e-6 of the larger operand's volume, 1e-5 when the op's file has an
  ``INTERSECTION_CURVE`` (as in the intersection-curve goal);
- every non-empty result is also meshed with ``mesh()``'s defaults, and must be
  watertight, manifold and outward (a positive signed volume): a cell whose volume
  passes but whose mesh doesn't is a ``mesh`` failure, with the mesher's message. The
  mesh's volume against the oracle is recorded (``mesh_off``), not judged.

Workers run in subprocesses. A crash (a segfault, an abort) or a timeout kills only the
worker: its group's cells are recorded as ``crash`` or ``timeout``, and a fresh worker takes
the next group.

Usage (from ``tests/``)::

    python grid_runner.py run --all --out /tmp/grid.json     # the full grid
    python grid_runner.py run --sample --out /tmp/sample.json
    python grid_runner.py propose /tmp/grid.json             # xfail lines for failing cells
    python grid_runner.py report                             # counts from the xfail file
"""

import argparse
import json
import math
import os
import queue
import subprocess
import sys
import tempfile
import threading
import time
import tomllib
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
XFAIL_FILE = HERE / "grid_xfail.toml"
GROUP_TIMEOUT = 300.0

# --------------------------------------------------------------------------- outcomes
#
# Each cell's record: {"kind": ..., "msg": ..., "pass": bool, "why": ...}
#   kind: "ok"         a non-empty result, read back by OCP
#         "empty"      a clean empty result (no solids)
#         "error"      a readable jefscad error: ValueError or RuntimeError with a message
#         "panic"      a Rust panic surfaced as pyo3's PanicException
#         "unexpected" any other exception
#         "bad-step"   the STEP file OCP can't read, finds invalid, or reads with another
#                      solid count than the kernel's
#         "mesh"       read back by OCP, but mesh() fails or gives a mesh that isn't
#                      watertight, manifold and outward (judged after the volume)
#         "crash"      the worker process died in this group
#         "timeout"    the group took longer than GROUP_TIMEOUT seconds


def _evaluate_op(node_fn, path):
    """Build one boolean and read its STEP file back: a partial record."""
    from ocp_support import is_valid, read_step

    try:
        node = node_fn()
        solids = node.num_solids()
        if solids == 0:
            return {"kind": "empty", "volume": 0.0, "solids": 0}
        node.export_step(str(path))
    except (ValueError, RuntimeError) as err:
        msg = str(err).strip()
        if not msg:
            return {"kind": "unexpected", "msg": f"{type(err).__name__} without a message"}
        return {"kind": "error", "msg": f"{type(err).__name__}: {msg}"}
    except BaseException as err:  # noqa: BLE001 - a panic is a BaseException in pyo3
        if type(err).__name__ == "PanicException":
            return {"kind": "panic", "msg": str(err)[:500]}
        if isinstance(err, KeyboardInterrupt):
            raise
        return {"kind": "unexpected", "msg": f"{type(err).__name__}: {err}"[:500]}
    text = path.read_text()
    has_ic = "INTERSECTION_CURVE" in text
    try:
        shape, ocp_solids, volume = read_step(path)
    except ValueError as err:
        return {"kind": "bad-step", "msg": str(err), "solids": solids}
    if not is_valid(shape):
        return {"kind": "bad-step", "msg": "OCP finds the shape invalid", "solids": solids}
    if ocp_solids != solids:
        return {"kind": "bad-step", "msg": f"OCP reads {ocp_solids} solids, the kernel has {solids}", "solids": solids}
    rec = {"kind": "ok", "volume": volume, "solids": solids, "ic": has_ic}
    mesh_error, mesh_volume = _mesh_check(node)
    if mesh_volume is not None:
        rec["mesh_volume"] = mesh_volume
    if mesh_error:
        rec["kind"] = "mesh"
        rec["msg"] = mesh_error
    return rec


def _mesh_check(node):
    """Mesh a non-empty result with the defaults: (the failure or "", its volume)."""
    try:
        mesh = node.mesh()
    except BaseException as err:  # noqa: BLE001 - a panic is a BaseException in pyo3
        if isinstance(err, KeyboardInterrupt):
            raise
        msg = str(err).strip() or type(err).__name__
        return f"mesh() failed: {type(err).__name__}: {msg}"[:500], None
    signed = mesh.signed_volume()
    if not mesh.is_watertight():
        return "the mesh is not watertight", signed
    if not mesh.is_manifold():
        return "the mesh is not manifold", signed
    if not signed > 0.0:
        return f"the mesh is inward (signed volume {signed:.6g})", signed
    return "", signed


def evaluate_group(gid, workdir):
    """Evaluate one group in this process: {cell id: record}."""
    import grid_cells as G

    a_name, b_name, placement, tname = G.parse_group(gid)
    a, b = G.SHAPES[a_name], G.SHAPES[b_name]
    move, det = G.TRANSFORMS[tname]
    va = a.volume * det
    vb = G.b_volume(a, b, placement) * det
    cf = G.intersection_closed_form(a, b, placement)
    if cf is not None:
        cf *= det

    def operands():
        na = move(a.build())
        nb = move(G.place(a, b, placement, b.build()))
        return na, nb

    import jefscad as js

    fns = {
        "union": lambda: js.union(*operands()),
        "intersection": lambda: js.intersection(*operands()),
        "a-b": lambda: js.difference(*operands()),
        "b-a": lambda: js.difference(*reversed(operands())),
    }
    ops = G.ops_of(placement)
    raw = {}
    for op in ops:
        path = Path(workdir) / f"{op}.step"
        raw[op] = _evaluate_op(fns[op], path)
        if path.exists():
            path.unlink()
    return judge_group(gid, raw, va, vb, cf)


def _expected(op, cf, va, vb):
    """The op's own volume from vol(A n B)'s closed form."""
    return {"intersection": cf, "union": va + vb - cf, "a-b": va - cf, "b-a": vb - cf}[op]


def _estimate(op, volume, va, vb):
    return {"intersection": volume, "union": va + vb - volume, "a-b": va - volume, "b-a": vb - volume}[op]


def judge_group(gid, raw, va, vb, cf):
    """Turn a group's raw op records into cell records (decision 6 and 7)."""
    import grid_cells as G

    a, b, p, t = G.parse_group(gid)
    scale = max(abs(va), abs(vb))
    est = {}
    bar = {}
    for op, r in raw.items():
        if r["kind"] in ("ok", "empty", "mesh"):
            est[op] = _estimate(op, r["volume"], va, vb)
            bar[op] = (1e-5 if r.get("ic") else 1e-6) * scale
    cells = {}
    for op, r in raw.items():
        cid = f"{a}:{b}:{op}:{p}:{t}"
        rec = {"kind": r["kind"], "msg": r.get("msg", ""), "pass": False, "why": ""}
        if "volume" in r:
            rec["volume"] = r["volume"]
        if r.get("ic"):
            rec["ic"] = True
        if "mesh_volume" in r:
            rec["mesh_volume"] = r["mesh_volume"]
            # the mesh's volume off the op's expected volume (the closed form, else
            # OCP's), as a fraction of the larger operand: recorded, not judged
            ref = _expected(op, cf, va, vb) if cf is not None else r["volume"]
            rec["mesh_off"] = abs(r["mesh_volume"] - ref) / scale
        if r["kind"] not in ("ok", "empty", "mesh"):
            rec["why"] = f"{r['kind']}: {r.get('msg', '')}"
        else:
            e = est[op]
            if cf is not None:
                off = abs(e - cf)
                if off <= bar[op]:
                    rec["pass"] = True
                else:
                    rec["why"] = f"wrong volume: off the closed form by {off / scale:.3g} of the operands"
            else:
                others = [o for o in est if o != op]
                agree = [o for o in others if abs(est[o] - e) <= max(bar[o], bar[op])]
                if agree:
                    rec["pass"] = True
                elif others:
                    worst = min(abs(est[o] - e) for o in others) / scale
                    rec["why"] = (
                        f"wrong volume: disagrees with {', '.join(others)} by {worst:.3g} of the operands "
                        "(inclusion-exclusion)"
                    )
                else:
                    rec["why"] = "unverified: no other op of the group succeeded and there is no closed form"
            if r["kind"] == "mesh" and rec["pass"]:
                rec["pass"] = False
                rec["why"] = f"mesh: {r['msg']}"
        cells[cid] = rec
    return cells


# --------------------------------------------------------------------------- workers


def worker_main():
    """Read group ids on stdin, write one JSON line per group on stdout."""
    sys.path.insert(0, str(HERE))
    import grid_cells  # noqa: F401 - load the definitions before the first group

    with tempfile.TemporaryDirectory(prefix="jefscad-grid-") as workdir:
        for line in sys.stdin:
            gid = line.strip()
            if not gid:
                continue
            t0 = time.monotonic()
            cells = evaluate_group(gid, workdir)
            out = {"group": gid, "cells": cells, "seconds": time.monotonic() - t0}
            sys.stdout.write(json.dumps(out) + "\n")
            sys.stdout.flush()


class _Worker:
    def __init__(self):
        self.err = tempfile.TemporaryFile(mode="w+")
        self.proc = subprocess.Popen(
            [sys.executable, str(HERE / "grid_runner.py"), "worker"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=self.err,
            text=True,
            cwd=str(HERE),
            env={**os.environ, "PYTHONFAULTHANDLER": "1"},
        )
        self.lines = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.proc.stdout:
            self.lines.put(line)
        self.lines.put(None)

    def send(self, gid):
        self.proc.stdin.write(gid + "\n")
        self.proc.stdin.flush()

    def stderr_tail(self, n=600):
        self.err.flush()
        self.err.seek(0)
        return self.err.read()[-n:]

    def close(self):
        try:
            self.proc.stdin.close()
        except OSError:
            pass
        try:
            self.proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()

    def kill(self):
        self.proc.kill()
        self.proc.wait()


def _failed_group(gid, kind, msg):
    import grid_cells as G

    return {c: {"kind": kind, "msg": msg, "pass": False, "why": f"{kind}: {msg}"} for c in G.cells_of_group(gid)}


def run_groups(gids, workers=None, timeout=GROUP_TIMEOUT, progress=None):
    """Evaluate `gids` in `workers` subprocesses: {cell id: record}."""
    sys.path.insert(0, str(HERE))
    gids = list(gids)
    if workers is None:
        workers = max(1, min(len(gids), (os.cpu_count() or 2) - 1, 10))
    todo = queue.Queue()
    for g in gids:
        todo.put(g)
    results = {}
    lock = threading.Lock()
    done = [0]

    def drive():
        w = _Worker()
        try:
            while True:
                try:
                    gid = todo.get_nowait()
                except queue.Empty:
                    return
                try:
                    w.send(gid)
                except (BrokenPipeError, OSError):
                    w = _Worker()
                    w.send(gid)
                try:
                    line = w.lines.get(timeout=timeout)
                except queue.Empty:
                    w.kill()
                    cells = _failed_group(gid, "timeout", f"the group took over {timeout:.0f} s")
                    w = _Worker()
                else:
                    if line is None:
                        code = w.proc.wait()
                        cells = _failed_group(gid, "crash", f"the worker died (exit {code}): {w.stderr_tail()}")
                        w = _Worker()
                    else:
                        cells = json.loads(line)["cells"]
                with lock:
                    results.update(cells)
                    done[0] += 1
                    if progress:
                        progress(done[0], len(gids), gid)
        finally:
            w.close()

    threads = [threading.Thread(target=drive) for _ in range(workers)]
    for th in threads:
        th.start()
    for th in threads:
        th.join()
    return results


# ------------------------------------------------------------------------ the xfails


def load_xfails(path=XFAIL_FILE):
    """{cell id: reason} from the xfail data file."""
    if not Path(path).exists():
        return {}
    with open(path, "rb") as f:
        data = tomllib.load(f)
    return dict(data.get("xfail", {}))


def cell_passes(cid, rec):
    """The cell's verdict by its class (decision 8): (passes, why not)."""
    import grid_cells as G

    if G.cell_class(cid) == "out":
        if rec["kind"] == "error":
            return True, ""
        if rec["pass"]:
            return True, ""
        return False, f"outside the matrix, but no named error: {rec['why']}"
    return rec["pass"], rec["why"]


# ------------------------------------------------------------------------ proposing
#
# A failing cell's reason names what it waits on (decision 8): an order item of
# notes/remaining-work.md (gap 1, 2, 4; R2, R3) or a backlog entry ("backlog G-n", in
# backlog.md's "From the geometry-grid run"), then the coverage ids it touches and the
# error, with numbers taken out so the line is stable.

GAP1 = "gap 1 (order item 7)"
GAP2 = "gap 2 (order item 8)"
GAP4 = "gap 4 (order items 9, 10)"
# what a gap 4 cell left after run 1 (order item 9) waits on in run 2 (order item 10)
GAP4_RUN2 = "gap 4 run 2 (order item 10)"
GAP4_WAITS = {
    "cone": "the elliptic cone",
    "torus": "the elliptic torus",
    "curved": "ellipsoid x a curved surface",
}
R2 = "R2 (order item 5)"
R3 = "R3 (order item 6)"
BACKLOG = {
    "G-1": "backlog G-1 (open result on a clear overlap)",
    "G-2": "backlog G-2 (edge endpoints off its vertices)",
    "G-3": "backlog G-3 (cut pcurve leaves its face's uv domain)",
    "G-4": "backlog G-4 (cone x cone curve between faces of one surface)",
    "G-5": "backlog G-5 (OCP's sphere-face volumes)",
    "G-6": "backlog G-6 (flush or stacked faces with curved outlines)",
    "G-7": "backlog G-7 (coincident quadratic or cubic walls)",
    "G-8": "backlog G-8 (doesn't mesh)",
}
PLACEMENT_IDS = {
    "same": "X-IDEM",
    "touch": "X-KISS",
    "coincident": "X-COPL-C",
    "equal-radii": "X-COCY",
    "contained": "T-INNER",
}


def short_message(msg, n=110):
    """The error without its numbers, ids and context, for a stable reason."""
    import re

    m = re.sub(r"\s*\[while computing.*", "", msg)
    m = m.split(";")[0]
    m = re.sub(r",? the edge runs from.*", "", m)
    m = re.sub(r"\((?:[^()]|\([^()]*\))*\)", "", m)  # parenthesised details
    m = re.sub(r"\b(?:Edge|Face|CoEdge)Id\b", "", m)
    m = re.sub(r"(?<!has )-?\b\d+(?:\.\d+)?(?:e[-+]?\d+)?\b", "#", m)
    m = re.sub(r"\s+", " ", m).strip(" ;,:")
    return m[:n]


def propose_reason(cid, rec, siblings=None):
    """The reason a failing in-matrix cell is pinned with (decision 8)."""
    import grid_cells as G

    a_name, b_name, op, p, t = cid.split(":")
    a, b = G.SHAPES[a_name], G.SHAPES[b_name]
    s = a.surfaces | b.surfaces
    msg = rec.get("msg", "")
    why = rec.get("why", "")
    cov = G.pair_coverage_id(a_name, b_name)
    if p in PLACEMENT_IDS:
        cov += f", {PLACEMENT_IDS[p]}"
    sm = short_message(msg) if msg else why[:110]

    def r(item):
        return f"{item}: {cov}: {sm}"

    def run2(what):
        return f"{GAP4_RUN2}: {GAP4_WAITS[what]}: {cov}: {sm}"

    if "non-uniform scale" in msg:
        if "cone" in msg:
            return run2("cone")
        if "torus" in msg:
            return run2("torus")
        return r(GAP4)
    ellipsoids = {"sphere", "rv-arc-on"}
    flat = {"box", "ex-line"}
    if t == "scale" and (
        (a_name in ellipsoids and b_name not in flat) or (b_name in ellipsoids and a_name not in flat)
    ):
        # an ellipsoid against a curved surface: run 1 allows it where the marcher handles
        # it through the implicit equation, with no per-pair code; otherwise run 2
        return run2("curved")

    if rec.get("kind") == "mesh" and why.startswith("mesh:"):
        return r(BACKLOG["G-8"])  # exported and judged right, but doesn't mesh
    if "unsupported surface pair" in msg:
        if "torus" in msg:
            return r(GAP2)
        if s & G.CURVED_WALLS:
            return r(GAP1)
        if t == "scale":
            return f"{GAP4}: {cov}: two elliptic cylinders crossing: {sm}"
    if "coincident walls with curved profiles" in msg:
        return r(BACKLOG["G-7"])
    if "wrong volume" in why and s <= {"SP", "PL"} and "SP" in s:
        return f"{BACKLOG['G-5']}: {cov}: {why[:110]}"
    if why.startswith("unverified"):
        # its own op succeeded, every other op of its group failed: cite theirs
        for o in (siblings or {}).values():
            if o.get("kind") == "error":
                return f"{propose_reason_for_error(G, cid, o, cov)}; unverified"
        return f"TRIAGE unverified: {cov}"
    return propose_reason_for_error(G, cid, rec, cov)


def propose_reason_for_error(G, cid, rec, cov):
    a_name, b_name, op, p, t = cid.split(":")
    msg = rec.get("msg", "")
    sm = short_message(msg) if msg else rec.get("why", "")[:110]
    clear = G.cell_class(cid) == "clear"
    non_manifold = "open result" in msg and "coedges" in msg and " 1 coedges" not in msg
    if non_manifold and not clear:
        return f"{R2}: {cov}: {sm}"  # an edge with three or more faces
    if clear:
        if "open result" in msg:
            return f"{BACKLOG['G-1']}: {cov}: {sm}"
        if "endpoints do not match" in msg:
            return f"{BACKLOG['G-2']}: {cov}: {sm}"
        if "uv domain" in msg:
            return f"{BACKLOG['G-3']}: {cov}: {sm}"
        if "STEP export of a numeric" in msg:
            return f"{BACKLOG['G-4']}: {cov}: {sm}"
        return f"TRIAGE clear: {cov}: {sm}"
    if p == "equal-radii":
        return f"{R3}: {cov}: {sm}"  # curved faces tangent or coincident at equal radius
    if p == "touch" and not (G.SHAPES[a_name].flat_top and G.SHAPES[b_name].flat_bottom):
        return f"{R3}: {cov}: {sm}"  # a point or a circle of contact
    if p in ("touch", "coincident", "same", "contained"):
        return f"{BACKLOG['G-6']}: {cov}: {sm}"
    return f"TRIAGE: {cov}: {sm}"


def proposals(results):
    """{cell id: reason} for every failing cell not passing by its class."""
    import grid_cells as G

    by_group = defaultdict(dict)
    for cid, rec in results.items():
        by_group[G.group_of_cell(cid)][cid.split(":")[2]] = rec
    out = {}
    for cid in sorted(results):
        rec = results[cid]
        ok, _why = cell_passes(cid, rec)
        if ok:
            continue
        sib = {o: r for o, r in by_group[G.group_of_cell(cid)].items() if o != cid.split(":")[2]}
        out[cid] = propose_reason(cid, rec, sib)
    return out


def propose(results_path):
    with open(results_path) as f:
        results = json.load(f)
    xf = load_xfails()
    for cid, reason in proposals(results).items():
        if cid not in xf:
            print(f'"{cid}" = {json.dumps(reason)}')
    for c in xf:
        if c in results and cell_passes(c, results[c])[0]:
            print(f"# passes now, remove: {c}", file=sys.stderr)


def _toml_str(s):
    return json.dumps(s, ensure_ascii=False)


def pin(results_path, path=XFAIL_FILE):
    """Write the xfail file from a full run's results: every failing cell, grouped by
    what it waits on. Review the TRIAGE lines before committing."""
    with open(results_path) as f:
        results = json.load(f)
    props = proposals(results)
    groups = defaultdict(list)
    for cid, reason in props.items():
        groups[_order_key(reason)].append((cid, reason))
    lines = [
        "# The geometry grid's pinned failures: cell id -> reason (strict xfails).",
        "#",
        "# Read by tests/test_grid.py. A reason names what the cell waits on: an order item",
        "# of notes/remaining-work.md (gap 1, 2, 4; R2, R3) or a backlog entry (backlog G-n,",
        '# in backlog.md\'s "From the geometry-grid run"), then the coverage ids and the error.',
        "# When later work makes a cell pass, its strict xfail fails: delete its line.",
        "# Written by `python tests/grid_runner.py pin <results.json>`; counts by",
        "# `python tests/grid_runner.py report`. See notes/grid-2026-12.md.",
        "",
        "[xfail]",
    ]
    for key in sorted(groups, key=_order_sort):
        lines.append("")
        lines.append(f"# ---- {key}: {len(groups[key])} cells")
        for cid, reason in sorted(groups[key]):
            lines.append(f"{_toml_str(cid)} = {_toml_str(reason)}")
    Path(path).write_text("\n".join(lines) + "\n")
    print(f"{len(props)} entries written to {path}")
    triage = [c for c, r in props.items() if r.startswith("TRIAGE")]
    if triage:
        print(f"{len(triage)} entries need triage, for example {triage[:5]}")


# --------------------------------------------------------------------------- report

_ORDER = ["gap 1", "gap 2", "gap 4", "R2", "R3", "backlog G-"]


def _order_key(reason):
    """What a reason waits on: its text before the first colon."""
    return reason.split(":")[0].strip()


def _order_sort(key):
    for i, k in enumerate(_ORDER):
        if key.startswith(k):
            return (i, key)
    return (len(_ORDER), key)


def report(out=sys.stdout):
    """Counts per class and per shape pair from the cell list and the xfail file: in a
    green ``pytest -m grid`` run every cell outside the xfail file passes."""
    import grid_cells as G

    xf = load_xfails()
    cells = G.all_cells()
    unknown = sorted(set(xf) - set(cells))
    w = out.write
    w(f"cells: {len(cells)} in {len(G.all_groups())} groups; xfail entries: {len(xf)}\n")
    if unknown:
        w(f"xfail entries naming no cell: {unknown}\n")
    by_class = Counter(G.cell_class(c) for c in cells)
    xf_class = Counter(G.cell_class(c) for c in xf)
    w("\n| class | cells | xfail | passing | rate |\n|---|---|---|---|---|\n")
    for k in ("clear", "other", "out"):
        n, x = by_class[k], xf_class[k]
        w(f"| {k} | {n} | {x} | {n - x} | {100.0 * (n - x) / n:.1f}% |\n")
    n, x = len(cells), len(xf)
    w(f"| all | {n} | {x} | {n - x} | {100.0 * (n - x) / n:.1f}% |\n")
    in_matrix = [c for c in cells if G.cell_class(c) != "out"]
    xin = [c for c in xf if G.cell_class(c) != "out"]
    w(f"\nin the matrix: {len(in_matrix) - len(xin)} of {len(in_matrix)} pass\n")
    # leaving out the cells that wait on a gap (an unsupported pair or transform today)
    w("\nleaving out the cells that wait on gap 1, 2 or 4:\n\n")
    w("| class | cells | xfail | passing | rate |\n|---|---|---|---|---|\n")
    for k in ("clear", "other"):
        ks = [c for c in cells if G.cell_class(c) == k and not xf.get(c, "").startswith("gap")]
        x = sum(c in xf for c in ks)
        w(f"| {k} | {len(ks)} | {x} | {len(ks) - x} | {100.0 * (len(ks) - x) / len(ks):.1f}% |\n")
    w("\n| clear overlaps | cells | xfail | passing |\n|---|---|---|---|\n")
    for t in G.TRANSFORMS:
        ks = [c for c in cells if G.cell_class(c) == "clear" and c.endswith(":" + t)]
        x = sum(c in xf for c in ks)
        w(f"| {t} | {len(ks)} | {x} | {len(ks) - x} |\n")
    # per pair
    pair_n = Counter()
    pair_x = Counter()
    for c in cells:
        a, b = c.split(":")[:2]
        pair_n[(a, b)] += 1
    for c in xf:
        a, b = c.split(":")[:2]
        pair_x[(a, b)] += 1
    w("\n| A | B | cells | xfail | passing |\n|---|---|---|---|---|\n")
    for a, b in G.pairs():
        n, x = pair_n[(a, b)], pair_x[(a, b)]
        if n:
            w(f"| {a} | {b} | {n} | {x} | {100.0 * (n - x) / n:.0f}% |\n")
    # per order item
    w("\n| waits on | cells | clear | other | out |\n|---|---|---|---|---|\n")
    groups = defaultdict(Counter)
    for c, reason in xf.items():
        groups[_order_key(reason)][G.cell_class(c)] += 1
    for k in sorted(groups, key=_order_sort):
        g = groups[k]
        w(f"| {k} | {sum(g.values())} | {g['clear']} | {g['other']} | {g['out']} |\n")
    # per placement and transform
    w("\n| placement | cells | xfail |\n|---|---|---|\n")
    pn = Counter(c.split(":")[3] for c in cells)
    px = Counter(c.split(":")[3] for c in xf)
    for p in pn:
        w(f"| {p} | {pn[p]} | {px[p]} |\n")
    w("\n| transform | cells | xfail |\n|---|---|---|\n")
    tn = Counter(c.split(":")[4] for c in cells)
    tx = Counter(c.split(":")[4] for c in xf)
    for t in tn:
        w(f"| {t} | {tn[t]} | {tx[t]} |\n")


def mesh_report(results, out=sys.stdout):
    """The mesh check of a run (decisions 1 and 2): mesh failures by class, and the
    mesh's volume off the oracle, as a fraction of the larger operand, by class."""
    import grid_cells as G

    w = out.write
    fails = Counter(G.cell_class(c) for c, r in results.items() if r["kind"] == "mesh")
    w("\n| mesh failures | clear | other | out |\n|---|---|---|---|\n")
    w(f"| cells | {fails['clear']} | {fails['other']} | {fails['out']} |\n")
    w("\nmesh volume off the oracle (fraction of the larger operand), cells with a mesh:\n\n")
    w("| class | meshes | median | 95th percentile | max | worst cell |\n|---|---|---|---|---|---|\n")
    for k in ("clear", "other", "out"):
        offs = sorted((r["mesh_off"], c) for c, r in results.items() if "mesh_off" in r and G.cell_class(c) == k)
        if not offs:
            continue
        vals = [o for o, _ in offs]
        med = vals[len(vals) // 2]
        p95 = vals[min(len(vals) - 1, int(0.95 * len(vals)))]
        w(f"| {k} | {len(vals)} | {med:.2g} | {p95:.2g} | {vals[-1]:.2g} | `{offs[-1][1]}` |\n")


def main(argv=None):
    sys.path.insert(0, str(HERE))
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("worker")
    r = sub.add_parser("run")
    r.add_argument("--all", action="store_true")
    r.add_argument("--sample", action="store_true")
    r.add_argument("--groups", nargs="*")
    r.add_argument("--match", help="only groups containing this text")
    r.add_argument("--workers", type=int)
    r.add_argument("--out", required=True)
    pp = sub.add_parser("propose")
    pp.add_argument("results")
    pn = sub.add_parser("pin")
    pn.add_argument("results")
    rp = sub.add_parser("report")
    rp.add_argument("results", nargs="?", help="a run's results: add the mesh-volume summary")
    args = ap.parse_args(argv)
    if args.cmd == "worker":
        worker_main()
        return
    if args.cmd == "propose":
        propose(args.results)
        return
    if args.cmd == "pin":
        pin(args.results)
        return
    if args.cmd == "report":
        report()
        if args.results:
            with open(args.results) as f:
                mesh_report(json.load(f))
        return
    import grid_cells as G

    if args.groups:
        gids = args.groups
    elif args.sample:
        gids = G.sample_groups()
    else:
        gids = G.all_groups()
    if args.match:
        gids = [g for g in gids if args.match in g]
    t0 = time.monotonic()

    def progress(n, total, gid):
        if n % 25 == 0 or n == total:
            print(f"{n}/{total} groups, {time.monotonic() - t0:.0f} s ({gid})", file=sys.stderr, flush=True)

    results = run_groups(gids, workers=args.workers, progress=progress)
    with open(args.out, "w") as f:
        json.dump(results, f, indent=0, sort_keys=True)
    kinds = Counter(r["kind"] for r in results.values())
    verdicts = Counter((G.cell_class(c), cell_passes(c, r)[0]) for c, r in results.items())
    print(f"{len(results)} cells in {time.monotonic() - t0:.0f} s; kinds {dict(kinds)}")
    print(f"verdicts (class, passes): {dict(verdicts)}")


if __name__ == "__main__":
    main()
