"""Helpers for placing geometry on convex-polytope faces.

The face descriptor comes from ``Node.faces()``. A ``FaceFrame`` supplies a
right-handed local frame ``(u, v, n)`` with ``u x v = n`` and helpers to map
points and nodes between face-local coordinates and world coordinates.
"""

from __future__ import annotations

import math
from dataclasses import dataclass, field
from typing import Any, Sequence

from ._jefscad import Node, Path2D, difference, extrude

Vec2 = tuple[float, float]
Vec3 = tuple[float, float, float]


def _add(a: Vec3, b: Vec3) -> Vec3:
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def _sub(a: Vec3, b: Vec3) -> Vec3:
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def _mul(a: Vec3, s: float) -> Vec3:
    return (a[0] * s, a[1] * s, a[2] * s)


def _dot(a: Vec3, b: Vec3) -> float:
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def _cross(a: Vec3, b: Vec3) -> Vec3:
    return (
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    )


def _length(a: Vec3) -> float:
    return math.sqrt(_dot(a, a))


def _unit(a: Vec3) -> Vec3:
    length = _length(a)
    if length <= 0.0:
        raise ValueError("cannot normalize a zero vector")
    return _mul(a, 1.0 / length)


def _project_on_plane(v: Vec3, normal: Vec3) -> Vec3:
    return _sub(v, _mul(normal, _dot(v, normal)))


def _perp(normal: Vec3) -> Vec3:
    candidate = (1.0, 0.0, 0.0) if abs(normal[0]) < 0.8 else (0.0, 1.0, 0.0)
    return _unit(_cross(candidate, normal))


def _axis_angle(u: Vec3, v: Vec3, n: Vec3) -> tuple[Vec3, float]:
    """Axis and angle of the rotation whose columns are ``u, v, n``."""
    trace = u[0] + v[1] + n[2]
    if trace > 3.0 - 1e-12:
        return (1.0, 0.0, 0.0), 0.0
    if trace < -1.0 + 1e-9:
        xx = max(0.0, 0.5 * (u[0] + 1.0))
        yy = max(0.0, 0.5 * (v[1] + 1.0))
        zz = max(0.0, 0.5 * (n[2] + 1.0))
        if xx >= yy and xx >= zz:
            x = math.sqrt(xx)
            if x > 1e-9:
                y = (v[0] + u[1]) / (4.0 * x)
                z = (n[0] + u[2]) / (4.0 * x)
            else:
                y = math.sqrt(yy)
                z = math.sqrt(zz)
        elif yy >= zz:
            y = math.sqrt(yy)
            x = (v[0] + u[1]) / (4.0 * y)
            z = (n[1] + v[2]) / (4.0 * y)
        else:
            z = math.sqrt(zz)
            x = (n[0] + u[2]) / (4.0 * z)
            y = (n[1] + v[2]) / (4.0 * z)
        return _unit((x, y, z)), math.pi
    angle = math.acos(max(-1.0, min(1.0, 0.5 * (trace - 1.0))))
    axis = (
        (v[2] - n[1]) / (2.0 * math.sin(angle)),
        (n[0] - u[2]) / (2.0 * math.sin(angle)),
        (u[1] - v[0]) / (2.0 * math.sin(angle)),
    )
    return _unit(axis), angle


@dataclass(frozen=True)
class FaceFrame:
    """A right-handed local frame on a planar face."""

    origin: Vec3
    u: Vec3
    v: Vec3
    n: Vec3
    index: int = -1
    loops: tuple[tuple[Vec3, ...], ...] = field(default=(), repr=False, compare=False)

    @classmethod
    def from_face(
        cls,
        face: dict[str, Any],
        *,
        up: Vec3 = (0.0, 0.0, 1.0),
        rotate: float = 0.0,
    ) -> "FaceFrame":
        return face_frame(face, up=up, rotate=rotate)

    @property
    def axis_angle(self) -> tuple[Vec3, float]:
        return _axis_angle(self.u, self.v, self.n)

    def to_local(self, point: Vec3) -> Vec2:
        d = _sub(tuple(point), self.origin)
        return (_dot(d, self.u), _dot(d, self.v))

    def to_world(self, uv: Vec2, z: float = 0.0) -> Vec3:
        return _add(
            self.origin,
            _add(_mul(self.u, float(uv[0])), _add(_mul(self.v, float(uv[1])), _mul(self.n, z))),
        )

    def place(self, node: Node, local_origin: Vec3 = (0.0, 0.0, 0.0)) -> Node:
        """Map a node from local frame coordinates into world coordinates."""
        axis, angle = self.axis_angle
        origin = self.to_world((local_origin[0], local_origin[1]), local_origin[2])
        return node.rotate(axis, angle).translate(*origin)

    def localize(self, node: Node) -> Node:
        """Map a world-space node into this face's local frame."""
        axis, angle = self.axis_angle
        ox, oy, oz = self.origin
        return node.translate(-ox, -oy, -oz).rotate(axis, -angle)

    def outline(self) -> Path2D:
        if not self.loops:
            raise ValueError("face frame has no boundary loops")
        path = Path2D()
        for loop in self.loops:
            if len(loop) < 3:
                raise ValueError("face loop has fewer than 3 points")
            start = self.to_local(loop[0])
            path = path.start_contour(*start)
            for point in loop[1:]:
                path = path.line_to(*self.to_local(point))
            path = path.close()
        return path.finish()

    def bounds(self) -> tuple[Vec2, Vec2]:
        return self.outline().bounds()


def faces(node: Node) -> list[dict[str, Any]]:
    """Return the zero-indexed face descriptors for ``node``."""
    return node.faces()


def face_frame(
    face: dict[str, Any],
    *,
    up: Vec3 = (0.0, 0.0, 1.0),
    rotate: float = 0.0,
) -> FaceFrame:
    """Build a local frame on a face.

    ``v`` (local +y / text up) is the projection of ``up`` onto the face. For a
    horizontal face where that projection vanishes, world +y is used. ``rotate``
    spins the frame counter-clockwise in the face plane (radians).
    """
    normal = _unit(tuple(face["normal"]))
    center = tuple(face.get("center") or _polygon_centroid(face["loops"][0], normal))
    up_vec = _project_on_plane(tuple(up), normal)
    if _length(up_vec) <= 1e-12:
        up_vec = _project_on_plane((0.0, 1.0, 0.0), normal)
    if _length(up_vec) <= 1e-12:
        up_vec = _perp(normal)
    v = _unit(up_vec)
    u = _unit(_cross(v, normal))
    if rotate:
        c = math.cos(rotate)
        s = math.sin(rotate)
        u, v = (
            _unit(_add(_mul(u, c), _mul(v, s))),
            _unit(_sub(_mul(v, c), _mul(u, s))),
        )
    loops = tuple(tuple(tuple(p) for p in loop) for loop in face.get("loops", ()))
    return FaceFrame(
        origin=center,
        u=u,
        v=v,
        n=normal,
        index=int(face.get("index", -1)),
        loops=loops,
    )


def face_outline(
    face: dict[str, Any],
    frame: FaceFrame | None = None,
    *,
    up: Vec3 = (0.0, 0.0, 1.0),
    rotate: float = 0.0,
) -> Path2D:
    """Project a face's boundary loops into the local x-y plane."""
    if frame is None:
        frame = face_frame(face, up=up, rotate=rotate)
    if frame.loops:
        return frame.outline()
    loops = tuple(tuple(tuple(p) for p in loop) for loop in face.get("loops", ()))
    if not loops:
        raise ValueError("face has no boundary loops")
    frame = FaceFrame(frame.origin, frame.u, frame.v, frame.n, frame.index, loops)
    return frame.outline()


def _polygon_centroid(points: Sequence[Vec3], normal: Vec3) -> Vec3:
    if len(points) < 3:
        raise ValueError("face loop has fewer than 3 points")
    u = _perp(normal)
    v = _cross(normal, u)
    origin = tuple(points[0])
    area2 = 0.0
    cx = 0.0
    cy = 0.0
    for i, point in enumerate(points):
        a = _sub(tuple(point), origin)
        b = _sub(tuple(points[(i + 1) % len(points)]), origin)
        x0, y0 = _dot(a, u), _dot(a, v)
        x1, y1 = _dot(b, u), _dot(b, v)
        cross = x0 * y1 - x1 * y0
        area2 += cross
        cx += (x0 + x1) * cross
        cy += (y0 + y1) * cross
    if abs(area2) <= 1e-30:
        raise ValueError("face loop has zero area")
    return _add(origin, _add(_mul(u, cx / (3.0 * area2)), _mul(v, cy / (3.0 * area2))))


def _coerce_frame(
    face: dict[str, Any] | FaceFrame,
    up: Vec3,
    rotate: float,
) -> FaceFrame:
    if isinstance(face, FaceFrame):
        return face
    return face_frame(face, up=up, rotate=rotate)


def extrude_on_face(
    path: Path2D,
    face: dict[str, Any] | FaceFrame,
    depth: float = 1.0,
    overcut: float = 0.0,
    *,
    up: Vec3 = (0.0, 0.0, 1.0),
    rotate: float = 0.0,
) -> Node:
    """Extrude ``path`` into the solid, flush with a face.

    The local extrusion spans from ``-depth`` to ``+overcut`` along the face
    normal, so the top is exactly on the face by default and the groove is
    ``depth`` deep. The returned node is the subtractor, not the result of the
    boolean.
    """
    if not depth > 0.0:
        raise ValueError("depth must be positive")
    if not overcut >= 0.0:
        raise ValueError("overcut must be non-negative")
    frame = _coerce_frame(face, up, rotate)
    return frame.place(
        extrude(path, depth + overcut),
        local_origin=(0.0, 0.0, -depth),
    )


def engrave_on_face(
    node: Node,
    face: dict[str, Any] | FaceFrame,
    path: Path2D,
    depth: float = 1.0,
    overcut: float = 0.0,
    *,
    up: Vec3 = (0.0, 0.0, 1.0),
    rotate: float = 0.0,
) -> Node:
    """Engrave ``path`` into one face of ``node`` and return the result."""
    return difference(
        node,
        extrude_on_face(path, face, depth, overcut, up=up, rotate=rotate),
    )


__all__ = [
    "FaceFrame",
    "engrave_on_face",
    "extrude_on_face",
    "face_frame",
    "face_outline",
    "faces",
]
