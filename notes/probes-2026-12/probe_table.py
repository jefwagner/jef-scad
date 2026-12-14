"""Turn dice_probe.py `one` output (with refinement) into a markdown table.

    python notes/probes-2026-12/probe_table.py probe-output.txt [floor] [target]

Angles in radians, as the probe prints them; `floor` and `target` (radians,
`pi` allowed, default pi/180 and pi/9) mark the refined column.
"""

import ast
import math
import re
import sys


def rows(path):
    for line in open(path):
        m = re.match(r"(\S+)\s+(\S+) (\S+) one-diff (\S+)\s+([\d.]+)s (\{.*\})", line)
        if m:
            yield m.group(1), m.group(2), m.group(3), m.group(4), ast.literal_eval(m.group(6))
        elif line.startswith("FAIL"):
            yield "FAIL", line.split()[1], line.split()[2], "", {"error": line.strip()}


def main():
    path = sys.argv[1]
    env = {"pi": math.pi}
    floor = eval(sys.argv[2], env) if len(sys.argv) > 2 else math.pi / 180
    target = eval(sys.argv[3], env) if len(sys.argv) > 3 else math.pi / 9
    print(
        "| Die | Blank | Size | Status | Closed / manifold / solids (refined) | Vol err % (mesh / refined) "
        "| Min angle (default) | (Delaunay) | (refined) | (refined, away from sharp corners) | Reached "
        "| Tris (before → after) | Inserted / boundary splits / remaining bad / exempt | t bool / mesh / refine (s) |"
    )
    print("|" + "---|" * 14)
    for status, die, blank, size, d in rows(path):
        if "error" in d:
            print(f"| {die} | {blank} | {size} | FAIL | {d['error'][:80]} |" + " |" * 9)
            continue
        ref = d.get("min_angle_ref")
        away = d.get("min_angle_ref_away", ref)
        reached = "—"
        if ref is not None:
            if ref <= floor:
                reached = "**below floor**"
            elif ref >= target:
                reached = "target"
            elif away is not None and away >= target:
                reached = "target (decision 2)"
            else:
                reached = "floor"
        st = d.get("ref_stats", {})
        print(
            f"| {die} | {blank} | {size} | {status} "
            f"| {'yes' if d.get('ref_closed') else 'no'} / {'yes' if d.get('ref_manifold') else 'no'} / {d['solids']} "
            f"| {d['vol_err%']} / {d.get('ref_vol_err%')} "
            f"| {d['min_angle']:.6f} | {d['min_angle_dl']:.6f} | {ref if ref is None else f'{ref:.6f}'} "
            f"| {away if away is None else f'{away:.6f}'} | {reached} "
            f"| {d['tris']} → {d.get('tris_ref')} "
            f"| {st.get('inserted')} / {st.get('boundary_splits')} / {st.get('remaining_bad')} / {st.get('exempt')} "
            f"| {d['t_bool']} / {d['t_mesh']} / {d.get('t_refine')} |"
        )


if __name__ == "__main__":
    main()
