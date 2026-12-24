"""Draws a part as a PNG with numpy alone: no display, GPU or browser.

Smooth shading from the mesh's corner normals, a depth buffer, and the part's own edges as
dark lines, hidden where the part covers them. The background is transparent and the default
color a mid blue, so one picture works on furo's light and dark pages.
"""

import math
import struct
import zlib
from pathlib import Path
from typing import Any

import numpy as np

VIEW = (-60.0, 30.0)  # yaw and pitch, degrees: from the front, a little right, and above
SIZE = (1200, 800)  # the largest picture, in pixels; pages show it at half that
SAMPLES = 2  # per pixel, each way
MARGIN = 0.04
PART = (0.36, 0.58, 0.82)
LINE = (0.07, 0.10, 0.16)
CURVES = 0.12  # radians between the facets of a `Node`'s curved faces


def _axes(yaw: float, pitch: float) -> np.ndarray:
    """Rows: right, up, and toward the viewer. At yaw -90 the viewer looks along +y."""
    y, p = math.radians(yaw), math.radians(pitch)
    toward = np.array([math.cos(p) * math.cos(y), math.cos(p) * math.sin(y), math.sin(p)])
    right = np.array([-math.sin(y), math.cos(y), 0.0])
    return np.array([right, np.cross(toward, right), toward])


class _Canvas:
    def __init__(self, lo: np.ndarray, hi: np.ndarray):
        size = np.maximum(hi - lo, 1e-12)
        room = np.array(SIZE) * (1 - 2 * MARGIN)
        self.scale = float(min(room / size)) * SAMPLES
        shape = np.ceil(size * self.scale / (1 - 2 * MARGIN) / SAMPLES).astype(int) * SAMPLES
        self.width, self.height = (int(n) for n in np.minimum(shape, np.array(SIZE) * SAMPLES))
        self.middle = (lo + hi) / 2
        self.color = np.zeros((self.height, self.width, 3))
        self.alpha = np.zeros((self.height, self.width))
        self.depth = np.full((self.height, self.width), -np.inf)

    def place(self, points: np.ndarray) -> np.ndarray:
        """View coordinates to pixels (x right, y down); the depth keeps its unit."""
        out = points.copy()
        out[:, 0] = (points[:, 0] - self.middle[0]) * self.scale + self.width / 2
        out[:, 1] = self.height / 2 - (points[:, 1] - self.middle[1]) * self.scale
        return out

    def triangle(self, p: np.ndarray, colors: np.ndarray) -> None:
        """One triangle, row by row, if it faces the viewer."""
        (ax, ay, _), (bx, by, _), (cx, cy, _) = p
        area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
        if area > -1e-12:  # y points down, so a triangle that faces the viewer is clockwise
            return
        rows = np.arange(
            max(math.ceil(p[:, 1].min() - 0.5), 0),
            min(math.floor(p[:, 1].max() - 0.5), self.height - 1) + 1,
        )
        if not len(rows):
            return
        # Where each row enters and leaves: the least and greatest crossing of the three sides.
        left, right = np.full(len(rows), np.inf), np.full(len(rows), -np.inf)
        for q, r in ((p[0], p[1]), (p[1], p[2]), (p[2], p[0])):
            if q[1] == r[1]:
                continue
            t = (rows + 0.5 - q[1]) / (r[1] - q[1])
            x = q[0] + (r[0] - q[0]) * t
            on = (t >= 0) & (t <= 1)
            left[on], right[on] = np.minimum(left[on], x[on]), np.maximum(right[on], x[on])
        good = right >= left
        rows, left, right = rows[good], left[good], right[good]
        first = np.maximum(np.ceil(left - 0.5 - 1e-6).astype(int), 0)
        last = np.minimum(np.floor(right - 0.5 + 1e-6).astype(int), self.width - 1)
        counts = np.maximum(last - first + 1, 0)
        y = np.repeat(rows, counts)
        x = np.repeat(first - (np.cumsum(counts) - counts), counts) + np.arange(counts.sum())
        px, py = x + 0.5 - ax, y + 0.5 - ay
        wb = (px * (cy - ay) - (cx - ax) * py) / area
        wc = ((bx - ax) * py - px * (by - ay)) / area
        weights = np.stack([1 - wb - wc, wb, wc], axis=1)
        z = weights @ p[:, 2]
        hit = z > self.depth[y, x]
        y, x = y[hit], x[hit]
        self.depth[y, x] = z[hit]
        self.alpha[y, x] = 1.0
        self.color[y, x] = weights[hit] @ colors

    def lines(self, a: np.ndarray, b: np.ndarray, width: float, slack: float) -> None:
        """Lines `width` output pixels wide, where at most `slack` behind the surface."""
        if not len(a):
            return
        steps = np.maximum((np.abs(b - a)[:, :2].max(1) * 1.5).astype(int), 1) + 1
        which = np.repeat(np.arange(len(a)), steps)
        first = np.repeat(np.cumsum(steps) - steps, steps)
        t = ((np.arange(len(which)) - first) / (steps[which] - 1))[:, None]
        points = a[which] + (b - a)[which] * t
        cells = np.floor(points[:, :2]).astype(int)
        r = width * SAMPLES / 2
        reach = range(-math.ceil(r), math.ceil(r) + 1)
        marked = np.zeros_like(self.depth, dtype=bool)
        for dx, dy in ((dx, dy) for dx in reach for dy in reach if math.hypot(dx, dy) <= r):
            x, y = cells[:, 0] + dx, cells[:, 1] + dy
            ok = (x >= 0) & (x < self.width) & (y >= 0) & (y < self.height)
            x, y, z = x[ok], y[ok], points[ok, 2]
            seen = z >= self.depth[y, x] - slack
            marked[y[seen], x[seen]] = True
        self.color[marked] = LINE
        self.alpha[marked] = 1.0

    def png(self) -> bytes:
        n, h, w = SAMPLES, self.height // SAMPLES, self.width // SAMPLES
        alpha = self.alpha.reshape(h, n, w, n).mean((1, 3))
        color = (self.color * self.alpha[..., None]).reshape(h, n, w, n, 3).mean((1, 3))
        color = color / np.maximum(alpha, 1e-9)[..., None]
        pixels = np.dstack([color, alpha]).clip(0, 1)
        data = (pixels * 255 + 0.5).astype(np.uint8)
        rows = b"".join(b"\0" + row.tobytes() for row in data)

        def chunk(kind: bytes, body: bytes) -> bytes:
            return (
                struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
            )

        head = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
        return (
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", head)
            + chunk(b"IDAT", zlib.compress(rows, 9))
            + chunk(b"IEND", b"")
        )


def _draw_mesh(mesh: Any, view: tuple[float, float], all_edges: bool) -> bytes:
    payload = mesh.to_viewer_payload()
    axes = _axes(*view)
    points = np.array(payload["vertices"], float).reshape(-1, 3) @ axes.T
    triangles = np.array(payload["triangles"], int).reshape(-1, 3)
    normals = np.array(payload["corner_normals"], float).reshape(-1, 3, 3) @ axes.T
    light = np.array([-0.35, 0.65, 0.68])
    light /= np.linalg.norm(light)
    diffuse = np.clip(normals @ light, 0, 1)
    shade = 0.5 + 0.55 * diffuse

    colors = np.tile(np.array(PART), (len(triangles), 1))
    for k, color in enumerate(mesh.face_colors):
        if color is not None:
            colors[k] = color.rgb01()

    canvas = _Canvas(points[:, :2].min(0), points[:, :2].max(0))
    placed = canvas.place(points)
    for k, corners in enumerate(triangles):
        canvas.triangle(placed[corners], (colors[k] * shade[k][:, None]).clip(0, 1))

    slack = 0.004 * float(np.linalg.norm(points.max(0) - points.min(0)))
    if all_edges:
        pairs = np.sort(triangles[:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2), axis=1)
        a, b = np.unique(pairs, axis=0).T
        canvas.lines(placed[a], placed[b], 0.8, slack)
    a, b = np.array(payload["feature_edges"], int).reshape(-1, 2).T
    canvas.lines(placed[a], placed[b], 2.2, slack)
    return canvas.png()


def _draw_path(path: Any) -> bytes:
    """A profile, filled, from above: a thin extrusion of each of its parts."""
    import jef_scad as js

    if all(c["signed_area"] > 0 for c in path.contours()):
        # `dice.face_preview`: text on a face's outline. Cut the text out.
        for k in range(1, len(path.contours())):
            path = path.reverse(k)
    (x0, y0), (x1, y1) = path.bounds()
    height = 1e-3 * max(x1 - x0, y1 - y0)
    solids = [js.extrude(part, height) for part in path.components()]
    return _draw_mesh(js.union(*solids).mesh(angular_deflection=CURVES), (-90.0, 90.0), False)


def draw(shown: Any, target: Path, view: str = "", edges: str = "") -> None:
    """Write the picture of a `Node`, `Mesh` or `Path2D` to `target`."""
    if hasattr(shown, "start_contour"):
        data = _draw_path(shown)
    else:
        yaw, pitch = (float(x) for x in view.split(",")) if view else VIEW
        mesh = shown.mesh(angular_deflection=CURVES) if hasattr(shown, "mesh") else shown
        data = _draw_mesh(mesh, (yaw, pitch), edges == "mesh")
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(data)
