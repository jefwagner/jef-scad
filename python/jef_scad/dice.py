"""Text and shapes on the flat faces of a part, and meshes for printing.

Made for dice, but any flat face will do. The face descriptor comes from ``Node.faces()``.
A ``FaceFrame`` supplies a right-handed local frame ``(u, v, n)`` with ``u x v = n`` and
helpers to map points and nodes between face-local coordinates and world coordinates.
"""

from __future__ import annotations

import math
import os
import warnings
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from typing import Any

from ._jef_scad import Node, Path2D, difference, extrude, font_text, union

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
    """A right-handed local frame on a planar face, from :func:`face_frame`.

    ``origin`` is the face's center, a point ``(x, y, z)``. ``u``, ``v`` and ``n`` are unit
    vectors: to the right, up, and out of the solid, as seen by someone looking at the face.
    ``index`` is the face's index in ``Node.faces()``, and ``loops`` its outline and holes.
    """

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
        """The same as :func:`face_frame`."""
        return face_frame(face, up=up, rotate=rotate)

    @property
    def axis_angle(self) -> tuple[Vec3, float]:
        """The axis and angle (radians) of the rotation from x, y, z to u, v, n."""
        return _axis_angle(self.u, self.v, self.n)

    def to_local(self, point: Vec3) -> Vec2:
        """The ``(u, v)`` coordinates of a point in space."""
        d = _sub(tuple(point), self.origin)
        return (_dot(d, self.u), _dot(d, self.v))

    def to_world(self, uv: Vec2, z: float = 0.0) -> Vec3:
        """The point in space at ``(u, v)`` on the face, ``z`` above it."""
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
        """The face's outline and holes, in ``(u, v)`` coordinates."""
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
        """The bounds of :meth:`outline`, ``((umin, vmin), (umax, vmax))``."""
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


# Minimum tool overcut as a fraction of the cut depth. It must be relative: an
# absolute overcut is a large fraction of a small part and negligible on a big
# one, and the coplanar-cap case it avoids is itself scale-independent.
_MIN_TOOL_OVERCUT_FRACTION = 1e-3


def _extrude_parts_on_face(
    path: Path2D,
    frame: FaceFrame,
    depth: float,
    overcut: float,
) -> list[Node]:
    if not depth > 0.0:
        raise ValueError("depth must be positive")
    if not overcut >= 0.0:
        raise ValueError("overcut must be non-negative")
    parts = path.components()
    if not parts:
        raise ValueError("path has no closed contours")
    height = depth + overcut
    return [
        frame.place(extrude(part, height), local_origin=(0.0, 0.0, -depth))
        for part in parts
    ]


def _combine_tools(tools: list[Node]) -> Node:
    if len(tools) == 1:
        return tools[0]
    return union(*tools)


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
    boolean. Multi-island paths are returned as a union of their components.
    """
    frame = _coerce_frame(face, up, rotate)
    return _combine_tools(_extrude_parts_on_face(path, frame, depth, overcut))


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
    """Engrave ``path`` into one face of ``node`` and return the result.

    ``path`` is drawn in the face's local frame: its origin lands on the face's center. The
    groove is ``depth`` deep. An :class:`EngravingWarning` is issued when that is more than
    the part's thickness there (checked against planar faces only).
    """
    frame = _coerce_frame(face, up, rotate)
    # Compiled node results are cached, so reading the faces here for the
    # thickness check does not cost a second compile.
    _warn_if_too_deep(node.faces(), frame, depth)
    # A tiny positive overcut keeps the tool caps off the die face. This is
    # still visually flush, but avoids the coplanar multi-solid case for text
    # with several disconnected glyphs.
    tools = _extrude_parts_on_face(
        path,
        frame,
        depth,
        max(overcut, _MIN_TOOL_OVERCUT_FRACTION * abs(depth)),
    )
    return difference(node, _combine_tools(tools))


def _per_face(value: float | Mapping[int, float], index: int, default: float) -> float:
    if isinstance(value, Mapping):
        return float(value.get(index, default))
    return float(value)


def _per_face_size(
    value: float | Mapping[int, float] | None,
    index: int,
) -> float | None:
    if value is None:
        return None
    if isinstance(value, Mapping):
        item = value.get(index)
        return None if item is None else float(item)
    return float(value)


def _label_text(value: Any) -> str:
    if isinstance(value, str):
        return value
    if isinstance(value, Sequence):
        return "\n".join(str(item) for item in value)
    raise TypeError("label must be a string or a sequence of strings")


def _normalize_labels(labels: Any) -> list[tuple[int, Any]]:
    if isinstance(labels, Mapping):
        items = list(labels.items())
    else:
        items = []
        for item in labels:
            if not isinstance(item, Sequence) or len(item) != 2:
                raise ValueError("labels must be a mapping or a sequence of (face_index, text) pairs")
            items.append((item[0], item[1]))

    seen: set[int] = set()
    out: list[tuple[int, Any]] = []
    for index, text in items:
        if not isinstance(index, int):
            raise ValueError(f"face index must be an int, got {index!r}")
        if index in seen:
            raise ValueError(f"duplicate face index {index}")
        seen.add(index)
        out.append((index, text))
    return out


class EngravingWarning(UserWarning):
    """An engraving request is likely to cut or draw outside where intended."""


def _point_in_polygon(point: Vec2, poly: Sequence[Vec2]) -> bool:
    x, y = point
    inside = False
    for i, (x0, y0) in enumerate(poly):
        x1, y1 = poly[(i + 1) % len(poly)]
        if (y0 > y) != (y1 > y) and x < x0 + (y - y0) * (x1 - x0) / (y1 - y0):
            inside = not inside
    return inside


def _ray_boundary_distance(poly: Sequence[Vec2], direction: Vec2) -> float | None:
    """Distance from the origin along ``direction`` to the polygon boundary."""
    dx, dy = direction
    best: float | None = None
    for i, (ax, ay) in enumerate(poly):
        bx, by = poly[(i + 1) % len(poly)]
        ex, ey = bx - ax, by - ay
        denom = dx * ey - dy * ex
        if abs(denom) <= 1e-300:
            continue
        t = (ax * ey - ay * ex) / denom
        s = (ax * dy - ay * dx) / denom
        if t > 0.0 and -1e-12 <= s <= 1.0 + 1e-12 and (best is None or t < best):
            best = t
    return best


def _text_fit(frame: FaceFrame, font: str | os.PathLike[str], text: Any) -> float | None:
    """Largest slot size at which the text block fits inside the face outline.

    The slot is the ``target_size`` of ``font_text`` with ``margin=0``: the text
    block is centered on the face origin and its longest side equals the slot.
    The block is a rectangle, so this is the largest ``k`` such that the
    rectangle with half extents ``k * (hw, hh)`` lies inside the outer loop,
    found by casting rays from the origin through points along its perimeter.
    The result is a pure ratio, so it does not depend on units.

    Returns ``None`` when the face has no loops or the origin is not inside the
    outer loop (a non-convex face), in which case no shape-aware size is known.
    """
    if not frame.loops:
        return None
    poly = [frame.to_local(p) for p in frame.loops[0]]
    if len(poly) < 3 or not _point_in_polygon((0.0, 0.0), poly):
        return None
    lo, hi = font_text(font, _label_text(text), target_size=1.0, margin=0.0).bounds()
    hw = 0.5 * (hi[0] - lo[0])
    hh = 0.5 * (hi[1] - lo[1])
    if not (hw > 0.0 or hh > 0.0):
        return None
    samples: list[Vec2] = []
    n = 8
    for i in range(n + 1):
        f = -1.0 + 2.0 * i / n
        samples += [(f * hw, -hh), (f * hw, hh), (-hw, f * hh), (hw, f * hh)]
    fit: float | None = None
    for sx, sy in samples:
        if sx == 0.0 and sy == 0.0:
            continue
        # The ray direction is the sample itself, so the hit parameter ``t`` is
        # the factor by which the block can grow before this point leaves.
        t = _ray_boundary_distance(poly, (sx, sy))
        if t is None:
            continue
        fit = t if fit is None else min(fit, t)
    return fit


def _fitted_face_text(
    face: dict[str, Any],
    font: str | os.PathLike[str],
    text: Any,
    size: float | None,
    margin: float,
    rotate: float,
    up: Vec3,
) -> tuple[FaceFrame, Path2D]:
    frame = face_frame(face, up=up, rotate=rotate)
    fit = _text_fit(frame, font, text)
    target = size
    if target is None:
        (lo, hi) = face_outline(face, frame).bounds()
        target = min(hi[0] - lo[0], hi[1] - lo[1])
        if not target > 0.0:
            raise ValueError("face has zero local extent")
        # The bounding box over-estimates the usable area of non-rectangular
        # faces (a triangle's bbox is far larger than its inscribed area), so
        # never exceed the size at which the text block fits the face outline.
        if fit is not None:
            target = min(target, fit)
    elif fit is not None and size * (1.0 - 2.0 * margin) > fit * (1.0 + 1e-9):
        warnings.warn(
            f"size {size:g} is larger than the {fit / (1.0 - 2.0 * margin):.3g} that fits "
            f"inside face {frame.index} with margin {margin:g}; the text will extend past "
            "the face edge",
            EngravingWarning,
            stacklevel=3,
        )
    path = font_text(font, _label_text(text), target_size=target, margin=margin)
    return frame, path


def _ray_depth(faces: Sequence[dict[str, Any]], frame: FaceFrame) -> float | None:
    """Distance from the face origin, into the solid, to its next planar face.

    Only planar faces are considered, so the answer is ``None`` (unknown) when
    the ray might leave through a curved face.
    """
    direction = _mul(frame.n, -1.0)
    best: float | None = None
    for face in faces:
        if face.get("index") == frame.index:
            continue
        if face.get("surface") != "plane":
            return None
        normal = _unit(tuple(face["normal"]))
        denom = _dot(direction, normal)
        if abs(denom) <= 1e-12:
            continue
        loops = face.get("loops") or ()
        if not loops:
            continue
        t = _dot(_sub(tuple(loops[0][0]), frame.origin), normal) / denom
        if t <= 0.0:
            continue
        hit = _add(frame.origin, _mul(direction, t))
        base = tuple(loops[0][0])
        u = _perp(normal)
        v = _cross(normal, u)

        def local(p: Vec3) -> Vec2:
            d = _sub(tuple(p), base)
            return (_dot(d, u), _dot(d, v))

        if _point_in_polygon(local(hit), [local(p) for p in loops[0]]) and (
            best is None or t < best
        ):
            best = t
    return best


def _warn_if_too_deep(
    faces: Sequence[dict[str, Any]], frame: FaceFrame, depth: float
) -> None:
    thickness = _ray_depth(faces, frame)
    if thickness is not None and depth > thickness * (1.0 + 1e-9):
        warnings.warn(
            f"depth {depth:g} exceeds the part thickness {thickness:.3g} under face "
            f"{frame.index}; the tool will cut through the opposite side",
            EngravingWarning,
            stacklevel=3,
        )


def engrave_labels(
    node: Node,
    labels: Mapping[int, Any] | Sequence[tuple[int, Any]],
    font: str | os.PathLike[str],
    *,
    size: float | Mapping[int, float] | None = None,
    depth: float = 1.0,
    overcut: float = 0.0,
    margin: float | Mapping[int, float] = 0.15,
    up: Vec3 = (0.0, 0.0, 1.0),
    rotate: float | Mapping[int, float] = 0.0,
) -> Node:
    """Engrave one or more strings into explicitly selected faces.

    ``labels`` maps zero-based face indices to a string, or to a sequence of
    strings which are stacked as lines. All text is fitted to the face and
    placed upright from the same local frame used by ``face_preview``.

    With ``size=None`` the text is sized to the face outline, never larger than
    fits inside it (a triangle gets smaller text than its bounding box would
    allow). An :class:`EngravingWarning` is issued when an explicit ``size``
    would extend past the face edge, or when ``depth`` exceeds the part
    thickness under a face (checked against planar faces only).
    """
    faces = node.faces()
    tools = []
    for index, text in _normalize_labels(labels):
        if not 0 <= index < len(faces):
            raise ValueError(f"face index {index} is out of range for {len(faces)} faces")
        face = faces[index]
        face_margin = _per_face(margin, index, 0.15)
        face_rotate = _per_face(rotate, index, 0.0)
        face_size = _per_face_size(size, index)
        frame, path = _fitted_face_text(
            face,
            font,
            text,
            face_size,
            face_margin,
            face_rotate,
            up,
        )
        _warn_if_too_deep(faces, frame, depth)
        tools.extend(
            _extrude_parts_on_face(
                path,
                frame,
                depth,
                max(overcut, _MIN_TOOL_OVERCUT_FRACTION * abs(depth)),
            )
        )
    if not tools:
        return node
    return difference(node, _combine_tools(tools))


def polytope_vertices(node: Node, *, tol: float = 1e-9) -> list[Vec3]:
    """The distinct corners of ``node``'s faces, in first-seen order.

    Corners are read from the outer loops of ``node.faces()`` in face order;
    two corners closer than ``tol`` times the bounding-box diagonal are one.
    The index into this list is the key of :func:`engrave_vertex_labels`.
    """
    points = [tuple(float(c) for c in p) for f in node.faces() for p in f["loops"][0]]
    if not points:
        return []
    lo = [min(p[i] for p in points) for i in range(3)]
    hi = [max(p[i] for p in points) for i in range(3)]
    eps = tol * max(math.dist(lo, hi), 1e-300)
    out: list[Vec3] = []
    for p in points:
        if all(math.dist(p, q) > eps for q in out):
            out.append(p)
    return out


def _vertex_index(point: Vec3, vertices: Sequence[Vec3], eps: float) -> int | None:
    for i, q in enumerate(vertices):
        if math.dist(point, q) <= eps:
            return i
    return None


@dataclass(frozen=True)
class VertexLabelSlot:
    """One vertex label on one face: where it goes and what it says.

    ``frame.origin`` is the text's center, ``frame.v`` (text up) points at the
    vertex, ``size`` is the ``font_text`` target size used, and ``path`` is
    the fitted text in that frame.
    """

    face: int
    vertex: int
    text: str
    frame: FaceFrame
    size: float
    path: Path2D = field(repr=False)


def _slot_fit(poly: Sequence[Vec2], hw: float, hh: float) -> float | None:
    """Largest ``k`` with the box of half extents ``k * (hw, hh)`` (centered on
    the origin) inside the convex polygon ``poly``."""
    fit: float | None = None
    n = 8
    for i in range(n + 1):
        f = -1.0 + 2.0 * i / n
        for sx, sy in ((f * hw, -hh), (f * hw, hh), (-hw, f * hh), (hw, f * hh)):
            if sx == 0.0 and sy == 0.0:
                continue
            t = _ray_boundary_distance(poly, (sx, sy))
            if t is None:
                return None
            fit = t if fit is None else min(fit, t)
    return fit


def vertex_label_layout(
    node: Node,
    labels: Mapping[int, Any],
    font: str | os.PathLike[str],
    *,
    size: float | None = None,
    margin: float = 0.15,
) -> list[VertexLabelSlot]:
    """Lay out per-vertex labels: a real d4's numbering, for any polytope.

    ``labels`` maps an index into :func:`polytope_vertices` to its text. On
    every face that has a labelled vertex, that vertex's text is placed in
    the face's corner region at the vertex (the quadrilateral spanned by the
    vertex, the midpoints of its two face edges and the face center), with its
    top pointing at the vertex. So every face around a vertex shows the
    vertex's text, upright when that vertex is up: on a d4 the number at the
    top is the roll.

    With ``size=None`` each text is as large as fits its corner region (less
    ``margin``, as in :func:`engrave_labels`); an explicit ``size`` is the
    ``font_text`` target size. Angles are not inputs here: orientation comes
    from the geometry.
    """
    vertices = polytope_vertices(node)
    lo = [min(p[i] for p in vertices) for i in range(3)]
    hi = [max(p[i] for p in vertices) for i in range(3)]
    eps = 1e-9 * max(math.dist(lo, hi), 1e-300)
    for key in labels:
        if not isinstance(key, int) or not 0 <= key < len(vertices):
            raise ValueError(f"vertex index {key!r} is out of range for {len(vertices)} vertices")
    slots: list[VertexLabelSlot] = []
    for face in node.faces():
        loop = [tuple(float(c) for c in p) for p in face["loops"][0]]
        normal = _unit(tuple(face["normal"]))
        center = tuple(face.get("center") or _polygon_centroid(loop, normal))
        n = len(loop)
        for k, corner in enumerate(loop):
            index = _vertex_index(corner, vertices, eps)
            if index is None or index not in labels:
                continue
            text = _label_text(labels[index])
            up = _project_on_plane(_sub(corner, center), normal)
            if _length(up) <= 0.0:
                raise ValueError(f"face {face.get('index')} has its center on a corner")
            v = _unit(up)
            u = _unit(_cross(v, normal))
            prev_mid = _mul(_add(loop[k - 1], corner), 0.5)
            next_mid = _mul(_add(loop[(k + 1) % n], corner), 0.5)
            kite = [corner, next_mid, center, prev_mid]
            origin = _mul(_add(_add(kite[0], kite[1]), _add(kite[2], kite[3])), 0.25)
            frame = FaceFrame(
                origin=origin,
                u=u,
                v=v,
                n=normal,
                index=int(face.get("index", -1)),
                loops=(tuple(loop),),
            )
            target = size
            if target is None:
                poly = [frame.to_local(p) for p in kite]
                lo2, hi2 = font_text(font, text, target_size=1.0, margin=0.0).bounds()
                fit = _slot_fit(poly, 0.5 * (hi2[0] - lo2[0]), 0.5 * (hi2[1] - lo2[1]))
                if fit is None or not fit > 0.0:
                    raise ValueError(f"no room for vertex {index}'s label on face {frame.index}")
                target = fit
            path = font_text(font, text, target_size=target, margin=margin)
            slots.append(VertexLabelSlot(frame.index, index, text, frame, target, path))
    return slots


def engrave_vertex_labels(
    node: Node,
    labels: Mapping[int, Any],
    font: str | os.PathLike[str],
    *,
    size: float | None = None,
    depth: float = 1.0,
    overcut: float = 0.0,
    margin: float = 0.15,
) -> Node:
    """Engrave per-vertex labels (:func:`vertex_label_layout`): a real d4.

    One difference for all glyphs, as :func:`engrave_labels` does; each face
    around a labelled vertex carries that vertex's text, top towards it.
    """
    slots = vertex_label_layout(node, labels, font, size=size, margin=margin)
    tools: list[Node] = []
    faces = node.faces()
    for slot in slots:
        _warn_if_too_deep(faces, slot.frame, depth)
        tools.extend(
            _extrude_parts_on_face(
                slot.path,
                slot.frame,
                depth,
                max(overcut, _MIN_TOOL_OVERCUT_FRACTION * abs(depth)),
            )
        )
    if not tools:
        return node
    return difference(node, _combine_tools(tools))


# The quality target of goal 2026-12-14. Every die of the standard set reaches it
# except the small-text d100s, which stay above the π/180 floor.
PRINT_MIN_ANGLE = math.pi / 9
"""The smallest triangle angle :func:`print_mesh` accepts by default: π/9 rad, 20°."""


def print_mesh(
    node: Node,
    *,
    min_angle: float = PRINT_MIN_ANGLE,
    linear_deflection: float | None = None,
    angular_deflection: float | None = None,
    max_insertions: int = 200_000,
):
    """Mesh ``node`` for printing: ``node.mesh()``, then quality refinement.

    ``Node.mesh()`` leaves slivers on engraved faces (minimum angles near 0),
    and a slicer follows every short edge of a sliver. This refines the mesh
    in place with ``Mesh.refine(split_brep_edges=True)``: Delaunay refinement
    that may split b-rep edges (on both of their faces at once, so the mesh
    stays watertight) until no triangle on a flat face has an angle below
    ``min_angle`` (radians), apart from triangles in an input corner sharper than
    that. The long triangles of a round wall or a ball may stay thinner.
    Returns the refined ``Mesh`` (call ``Mesh.refine`` yourself for the
    refinement's stats).
    """
    if not 0.0 < min_angle < math.pi / 3:
        raise ValueError("min_angle must be in (0, π/3) radians")
    mesh = node.mesh(linear_deflection=linear_deflection, angular_deflection=angular_deflection)
    mesh.refine(
        min_angle=min_angle,
        max_radius_edge=1.0 / (2.0 * math.sin(min_angle)),
        max_insertions=max_insertions,
        planar_only=False,
        split_brep_edges=True,
    )
    return mesh


def face_preview(
    node: Node,
    face_index: int,
    text: Any,
    font: str | os.PathLike[str],
    *,
    size: float | None = None,
    margin: float = 0.15,
    up: Vec3 = (0.0, 0.0, 1.0),
    rotate: float = 0.0,
) -> Path2D:
    """Return the face outline plus the fitted text in face-local coordinates."""
    faces = node.faces()
    if not 0 <= face_index < len(faces):
        raise ValueError(f"face index {face_index} is out of range for {len(faces)} faces")
    face = faces[face_index]
    frame, glyph = _fitted_face_text(face, font, text, size, margin, rotate, up)
    return face_outline(face, frame).appended(glyph)


__all__ = [
    "EngravingWarning",
    "FaceFrame",
    "engrave_labels",
    "engrave_vertex_labels",
    "engrave_on_face",
    "extrude_on_face",
    "face_frame",
    "face_outline",
    "face_preview",
    "faces",
    "print_mesh",
    "PRINT_MIN_ANGLE",
    "polytope_vertices",
    "vertex_label_layout",
    "VertexLabelSlot",
]
