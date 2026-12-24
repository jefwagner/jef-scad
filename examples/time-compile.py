"""Time compile-dependent Node queries (baseline for the compile-cache work).

Usage: uv run python examples/time-compile.py
"""

import time

import jef_scad as js
from jef_scad import dice

FONT = "tests/data/DejaVuSans.ttf"
LABELS = {0: "1", 1: "5", 2: "3", 3: "7", 4: "2", 5: "6", 6: "4", 7: "8"}


def octahedron(s=1.0):
    pts = [(0, 0, -1), (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1)]
    return js.convex_hull([(x * s, y * s, z * s) for x, y, z in pts])


def square(side):
    h = side / 2.0
    return (
        js.Path2D().start_contour(-h, -h).line_to(h, -h).line_to(h, h).line_to(-h, h).close().finish()
    )


def squares():
    node = octahedron()
    faces = node.faces()
    tools = [dice.extrude_on_face(square(0.3), faces[i], 0.2, 0.01) for i in range(8)]
    return js.difference(node, js.union(*tools))


def labels():
    return dice.engrave_labels(octahedron(), LABELS, FONT, size=0.4, depth=0.08)


CASES = {
    "cuboid": lambda: js.cuboid(dx=1, dy=1, dz=1),
    "d8 + 8 squares": squares,
    "d8 + 8 labels": labels,
}


def timed(f):
    t = time.perf_counter()
    f()
    return time.perf_counter() - t


if __name__ == "__main__":
    for name, build in CASES.items():
        t_build = timed(build)
        node = build()
        t_faces = timed(node.faces)
        t_faces2 = timed(node.faces)
        t_mesh = timed(node.mesh)
        t_mesh2 = timed(node.mesh)
        t_n = timed(node.num_solids)
        print(
            f"{name:16s} build {t_build:6.2f}s | faces {t_faces:6.2f}s again {t_faces2:6.2f}s"
            f" | mesh {t_mesh:6.2f}s again {t_mesh2:6.2f}s | num_solids {t_n:6.2f}s"
        )
