"""The geometry grid (R5): its shapes, placements, transforms, cell classes and oracles.

A *cell* is one boolean: shape A, shape B, an op, a placement of B against A, and a
transform of both operands. Its id is ``"A:B:op:placement:transform"``, for example
``"cylinder:sphere:union:overlap:rotate"``. The cells of one pair, placement and transform
form a *group*, ``"A:B:placement:transform"``: their volumes are checked together by
inclusion-exclusion (``grid_runner.py``).

Everything here is pure definition: building the nodes needs ``jef_scad``, nothing runs a
boolean. The placements are recorded in ``notes/grid-2026-12.md``.

Shapes are about one unit across and centred on the origin. The ones with an axis
("radial") have it on z, through the origin, and an outer radius of 0.5, so the
equal-radii placement makes their curved faces coincide.
"""

import hashlib
import math

import jef_scad as js
from oracles import outline_area, revolve_volume

PI = math.pi
TAU = 2.0 * PI

# ----------------------------------------------------------------------------- paths


def _poly(*pts):
    p = js.Path2D().start_contour(*pts[0])
    for x, y in pts[1:]:
        p = p.line_to(x, y)
    return p.close().finish()


def _stadium():
    return (
        js.Path2D()
        .start_contour(-0.25, -0.3)
        .line_to(0.25, -0.3)
        .arc_to(0.25, 0.0, 0.3, -PI / 2, PI / 2)
        .line_to(-0.25, 0.3)
        .arc_to(-0.25, 0.0, 0.3, PI / 2, 3 * PI / 2)
        .close()
        .finish()
    )


def _pillow():
    """A square whose four sides bulge out as quadratic Beziers."""
    return (
        js.Path2D()
        .start_contour(-0.4, -0.4)
        .quad_to(0.0, -0.55, 0.4, -0.4)
        .quad_to(0.55, 0.0, 0.4, 0.4)
        .quad_to(0.0, 0.55, -0.4, 0.4)
        .quad_to(-0.55, 0.0, -0.4, -0.4)
        .close()
        .finish()
    )


def _wavy():
    """A square whose four sides are S-shaped cubic Beziers (not convex)."""
    return (
        js.Path2D()
        .start_contour(-0.4, -0.4)
        .cubic_to(-0.1, -0.55, 0.1, -0.25, 0.4, -0.4)
        .cubic_to(0.55, -0.1, 0.25, 0.1, 0.4, 0.4)
        .cubic_to(0.1, 0.55, -0.1, 0.25, -0.4, 0.4)
        .cubic_to(-0.55, 0.1, -0.25, -0.1, -0.4, -0.4)
        .close()
        .finish()
    )


def _pentagon():
    return _poly((-0.5, -0.4), (0.5, -0.5), (0.4, 0.3), (0.0, 0.5), (-0.45, 0.2))


def _circle(cx, r):
    return (
        js.Path2D()
        .start_contour(cx + r, 0.0)
        .arc_to(cx, 0.0, r, 0.0, PI)
        .arc_to(cx, 0.0, r, PI, TAU)
        .close()
        .finish()
    )


def _half_disc(r):
    return js.Path2D().start_contour(0.0, -r).arc_to(0.0, 0.0, r, -PI / 2, PI / 2).close().finish()


def _d_off_axis():
    """A half disc right of the line r = 0.3: a half torus outside a cylinder."""
    return js.Path2D().start_contour(0.3, -0.2).arc_to(0.3, 0.0, 0.2, -PI / 2, PI / 2).close().finish()


def _quad_profile():
    return (
        js.Path2D()
        .start_contour(0.2, -0.5)
        .line_to(0.5, -0.5)
        .quad_to(0.6, 0.0, 0.5, 0.5)
        .line_to(0.2, 0.5)
        .close()
        .finish()
    )


def _cubic_profile():
    return (
        js.Path2D()
        .start_contour(0.2, -0.5)
        .line_to(0.5, -0.5)
        .cubic_to(0.65, -0.2, 0.35, 0.2, 0.5, 0.5)
        .line_to(0.2, 0.5)
        .close()
        .finish()
    )


def _path_points(path, n=64):
    """Points along a path's outline, `n` per segment."""
    out = []
    for c in path.to_payload()["contours"]:
        for s in c["segments"]:
            for k in range(n):
                t = k / n
                if s["type"] == "line":
                    (x0, y0), (x1, y1) = s["p0"], s["p1"]
                    out.append((x0 + (x1 - x0) * t, y0 + (y1 - y0) * t))
                elif s["type"] == "arc":
                    (cx, cy), r = s["center"], s["radius"]
                    a = s["t0"] + (s["t1"] - s["t0"]) * t
                    out.append((cx + r * math.cos(a), cy + r * math.sin(a)))
                else:
                    ps = [s["p0"], s["p1"], s["p2"]] + ([s["p3"]] if s["type"] == "cubic" else [])
                    while len(ps) > 1:
                        ps = [((1 - t) * a[0] + t * b[0], (1 - t) * a[1] + t * b[1]) for a, b in zip(ps, ps[1:])]
                    out.append(ps[0])
    return out


def _inradius_2d(path, p, axis=False):
    """The distance from `p` to the outline; for a revolve profile (`axis`) a segment
    on the axis r = 0 isn't a boundary of the solid, so its points are left out."""
    pts = _path_points(path, 256)
    if axis:
        pts = [q for q in pts if q[0] > 1e-9]
    return min(math.dist(p, q) for q in pts)


# ---------------------------------------------------------------------------- shapes


class Shape:
    """One operand of the grid.

    - ``build()``: the jef-scad node, centred on the origin.
    - ``volume``: its closed-form volume.
    - ``surfaces``: the coverage tables' surface codes it carries (``PL`` plane, ``CY``
      cylinder, ``CO`` cone, ``SP`` sphere, ``TO`` torus, ``EXA``/``EXQ``/``EXC`` arc,
      quadratic and cubic extrusion walls, ``REV`` a general surface of revolution).
    - ``bbox``: its exact bounding box.
    - ``radial``: it has the z axis as an axis of symmetry and an outer radius of 0.5.
    - ``flat_bottom``: its lowest points form a plane face; ``flat_top`` its highest.
    - ``interior``: a point inside it and the radius of a ball about that point that it
      contains.
    """

    def __init__(self, name, family, build, volume, surfaces, bbox, radial, flat_bottom, interior):
        self.name = name
        self.family = family
        self.build = build
        self.volume = volume
        self.surfaces = frozenset(surfaces)
        self.bbox = bbox
        self.radial = radial
        self.flat_bottom = flat_bottom
        self.flat_top = flat_bottom and name != "cone"
        self.interior = interior


def _extrusion(name, path, surfaces):
    pts = _path_points(path, 64)
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    r_in = min(_inradius_2d(path, (0.0, 0.0)), 0.5)
    return Shape(
        name,
        "extrude",
        lambda: js.extrude(path, 1.0).translate(0.0, 0.0, -0.5),
        outline_area(path),
        surfaces,
        ((min(xs), min(ys), -0.5), (max(xs), max(ys), 0.5)),
        radial=False,
        flat_bottom=True,
        interior=((0.0, 0.0, 0.0), r_in),
    )


def _revolve(name, path, surfaces, interior_rz, flat_bottom, radial=True):
    pts = _path_points(path, 64)
    rmax = max(p[0] for p in pts)
    zs = [p[1] for p in pts]
    r_in = _inradius_2d(path, interior_rz, axis=True)
    return Shape(
        name,
        "revolve",
        lambda: js.revolve(path),
        revolve_volume(path),
        surfaces,
        ((-rmax, -rmax, min(zs)), (rmax, rmax, max(zs))),
        radial=radial,
        flat_bottom=flat_bottom,
        interior=((interior_rz[0], 0.0, interior_rz[1]), r_in),
    )


def _shapes():
    out = [
        Shape(
            "box",
            "solid",
            lambda: js.cuboid(1.0, 1.0, 1.0).translate(-0.5, -0.5, -0.5),
            1.0,
            {"PL"},
            ((-0.5, -0.5, -0.5), (0.5, 0.5, 0.5)),
            radial=False,
            flat_bottom=True,
            interior=((0.0, 0.0, 0.0), 0.5),
        ),
        Shape(
            "sphere",
            "solid",
            lambda: js.sphere(0.5),
            4.0 / 3.0 * PI * 0.125,
            {"SP"},
            ((-0.5, -0.5, -0.5), (0.5, 0.5, 0.5)),
            radial=True,
            flat_bottom=False,
            interior=((0.0, 0.0, 0.0), 0.5),
        ),
        Shape(
            "cylinder",
            "solid",
            lambda: js.cylinder(radius=0.5, height=1.0).translate(0.0, 0.0, -0.5),
            PI * 0.25,
            {"CY", "PL"},
            ((-0.5, -0.5, -0.5), (0.5, 0.5, 0.5)),
            radial=True,
            flat_bottom=True,
            interior=((0.0, 0.0, 0.0), 0.5),
        ),
        Shape(
            "cone",
            "solid",
            lambda: js.cone(radius=0.5, height=1.0).translate(0.0, 0.0, -0.5),
            PI * 0.25 / 3.0,
            {"CO", "PL"},
            ((-0.5, -0.5, -0.5), (0.5, 0.5, 0.5)),
            radial=True,
            flat_bottom=True,
            # 0.25 above the base, 0.375 * cos(atan(0.5)) = 0.335 from the side
            interior=((0.0, 0.0, -0.25), 0.25),
        ),
        Shape(
            "torus",
            "solid",
            lambda: js.revolve(_circle(0.35, 0.15)),
            2.0 * PI * PI * 0.35 * 0.15**2,
            {"TO"},
            ((-0.5, -0.5, -0.15), (0.5, 0.5, 0.15)),
            radial=True,
            flat_bottom=False,
            interior=((0.35, 0.0, 0.0), 0.15),
        ),
        _extrusion("ex-line", _pentagon(), {"PL"}),
        _extrusion("ex-arc", _stadium(), {"PL", "EXA"}),
        _extrusion("ex-quad", _pillow(), {"PL", "EXQ"}),
        _extrusion("ex-cubic", _wavy(), {"PL", "EXC"}),
        # lines parallel to the axis (a tube's walls) and perpendicular (its ends)
        _revolve(
            "rv-par", _poly((0.25, -0.5), (0.5, -0.5), (0.5, 0.5), (0.25, 0.5)), {"CY", "PL"}, (0.375, 0.0), True
        ),
        # lines perpendicular to the axis through it (a puck's faces)
        _revolve("rv-perp", _poly((0.0, -0.25), (0.5, -0.25), (0.5, 0.25), (0.0, 0.25)), {"CY", "PL"}, (0.0, 0.0), True),
        # an angled line (a frustum's cone, off its apex) with a parallel and two
        # perpendicular ones
        _revolve(
            "rv-angled",
            _poly((0.15, -0.5), (0.5, -0.5), (0.25, 0.5), (0.15, 0.5)),
            {"CO", "CY", "PL"},
            (0.27, -0.2),
            True,
        ),
        # an arc centred on the axis: a sphere
        _revolve("rv-arc-on", _half_disc(0.5), {"SP"}, (0.0, 0.0), False),
        # an arc off the axis, closed by a line parallel to it: half a torus on a tube
        _revolve("rv-arc-off", _d_off_axis(), {"TO", "CY"}, (0.4, 0.0), False),
        # Bezier profiles: the general surface of revolution (gap 3, out of the beta)
        _revolve("rv-quad", _quad_profile(), {"REV", "PL", "CY"}, (0.35, 0.0), True),
        _revolve("rv-cubic", _cubic_profile(), {"REV", "PL", "CY"}, (0.35, 0.0), True),
    ]
    return {s.name: s for s in out}


SHAPES = _shapes()
SHAPE_ORDER = list(SHAPES)

# The surface each shape is known by in the coverage tables' pair ids (03, S-PL-CY
# and so on): EX is a curved extrusion wall, REV the general surface of revolution.
COVERAGE_CODE = {
    "box": "PL",
    "sphere": "SP",
    "cylinder": "CY",
    "cone": "CO",
    "torus": "TO",
    "ex-line": "PL",
    "ex-arc": "EX",
    "ex-quad": "EX",
    "ex-cubic": "EX",
    "rv-par": "CY",
    "rv-perp": "CY",
    "rv-angled": "CO",
    "rv-arc-on": "SP",
    "rv-arc-off": "TO",
    "rv-quad": "REV",
    "rv-cubic": "REV",
}
_CODE_ORDER = ["PL", "EX", "CO", "SP", "CY", "TO", "REV"]  # as the tables spell them: S-CO-SP, S-SP-CY


def pair_coverage_id(a, b):
    """The coverage tables' pair id for two shapes, such as ``S-PL-CY``."""
    x, y = sorted((COVERAGE_CODE[a], COVERAGE_CODE[b]), key=_CODE_ORDER.index)
    return f"S-{x}-{y}"

# ------------------------------------------------------------------------ transforms

ROTATE_AXIS = (1.0, 2.0, 3.0)
ROTATE_ANGLE = 0.7
SCALE = (1.0, 1.3, 0.7)

# name -> (map a node, |det| of the map)
TRANSFORMS = {
    "none": (lambda n: n, 1.0),
    "rotate": (lambda n: n.rotate(ROTATE_AXIS, ROTATE_ANGLE), 1.0),
    "scale": (lambda n: n.scale(*SCALE), SCALE[0] * SCALE[1] * SCALE[2]),
}

# ------------------------------------------------------------------------ placements

OVERLAP_OFFSET = (0.31, 0.23, 0.17)
CROSS_OFFSET = (0.11, 0.07, 0.13)
COINCIDENT_OFFSET = (0.17, 0.11)
EQUAL_RADII_SHIFT = 0.3
CONTAINED_FILL = 0.5


def _bbox_radius(shape, p):
    """The largest distance from `p` to a corner of the shape's box: a bound on how far
    the shape reaches from `p`."""
    (x0, y0, z0), (x1, y1, z1) = shape.bbox
    return max(math.dist(p, (x, y, z)) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1))


def contained_scale(a, b):
    """The factor `b` is scaled by, about its interior point, to fit inside `a`'s ball."""
    pa, ra = a.interior
    pb, _ = b.interior
    return CONTAINED_FILL * ra / _bbox_radius(b, pb)


def placements(a, b):
    """The placements that make sense for the pair (a, b), by shape class:

    - ``same``: B is A (self pairs only).
    - ``overlap``: B moved by a generic offset, axes parallel: a clear overlap.
    - ``cross``: B turned a quarter about x, then moved: its axis crosses A's (not for
      two boxes, where it is ``overlap`` again).
    - ``touch``: B stacked on A's top, on A's axis: they touch (a face, a circle or a
      point, by shape) and share no volume.
    - ``coincident``: B moved sideways with its bottom face flush with A's (both flat
      bottoms): coplanar faces on the same side.
    - ``equal-radii``: B moved up A's axis by 0.3 (both radial, outer radius 0.5): curved
      faces of equal radius coincide or touch.
    - ``contained``: B shrunk about its interior point into A's interior ball.
    """
    out = []
    if a.name == b.name:
        out.append("same")
    out.append("overlap")
    if not (a.name == "box" and b.name == "box"):
        out.append("cross")
    out.append("touch")
    if a.flat_bottom and b.flat_bottom:
        out.append("coincident")
    if a.radial and b.radial:
        out.append("equal-radii")
    out.append("contained")
    return out


def place(a, b, placement, node_b):
    """B's node in `placement` against A."""
    if placement == "same":
        return node_b
    if placement == "overlap":
        return node_b.translate(*OVERLAP_OFFSET)
    if placement == "cross":
        return node_b.rotate_x(PI / 2).translate(*CROSS_OFFSET)
    if placement == "touch":
        return node_b.translate(0.0, 0.0, a.bbox[1][2] - b.bbox[0][2])
    if placement == "coincident":
        return node_b.translate(COINCIDENT_OFFSET[0], COINCIDENT_OFFSET[1], a.bbox[0][2] - b.bbox[0][2])
    if placement == "equal-radii":
        return node_b.translate(0.0, 0.0, EQUAL_RADII_SHIFT)
    if placement == "contained":
        pa, _ = a.interior
        pb, _ = b.interior
        k = contained_scale(a, b)
        return node_b.translate(-pb[0], -pb[1], -pb[2]).scale(k, k, k).translate(*pa)
    raise ValueError(placement)


def b_volume(a, b, placement):
    """B's volume after placement, before the transform."""
    if placement == "contained":
        return contained_scale(a, b) ** 3 * b.volume
    return b.volume


def _box_overlap(b0, b1):
    v = 1.0
    for i in range(3):
        d = min(b0[1][i], b1[1][i]) - max(b0[0][i], b1[0][i])
        if d <= 0.0:
            return 0.0
        v *= d
    return v


def _placed_bbox(a, b, placement):
    """B's exact box after placement, for an axis-aligned B (a box)."""
    (x0, y0, z0), (x1, y1, z1) = b.bbox
    if placement == "overlap":
        dx, dy, dz = OVERLAP_OFFSET
        return ((x0 + dx, y0 + dy, z0 + dz), (x1 + dx, y1 + dy, z1 + dz))
    if placement == "cross":
        # (x, y, z) -> (x, -z, y), then the offset
        dx, dy, dz = CROSS_OFFSET
        return ((x0 + dx, -z1 + dy, y0 + dz), (x1 + dx, -z0 + dy, y1 + dz))
    if placement == "coincident":
        dx, dy = COINCIDENT_OFFSET
        dz = a.bbox[0][2] - b.bbox[0][2]
        return ((x0 + dx, y0 + dy, z0 + dz), (x1 + dx, y1 + dy, z1 + dz))
    return None


def _lens(r, d):
    """The volume common to two balls of radius r whose centres are d apart."""
    if d >= 2.0 * r:
        return 0.0
    return PI * (4.0 * r + d) * (2.0 * r - d) ** 2 / 12.0


def intersection_closed_form(a, b, placement):
    """vol(A n B) in closed form before the transform, or None when there is none here."""
    if placement == "same":
        return a.volume
    if placement == "touch":
        return 0.0
    if placement == "contained":
        return b_volume(a, b, placement)
    if a.name == "box" and b.name == "box":
        pb = _placed_bbox(a, b, placement)
        if pb is not None:
            return _box_overlap(a.bbox, pb)
    if {a.name, b.name} <= {"sphere", "rv-arc-on"}:
        if placement == "overlap":
            return _lens(0.5, math.dist((0, 0, 0), OVERLAP_OFFSET))
        if placement == "cross":
            return _lens(0.5, math.dist((0, 0, 0), CROSS_OFFSET))
        if placement == "equal-radii":
            return _lens(0.5, EQUAL_RADII_SHIFT)
    if a.name == "cylinder" and b.name == "cylinder" and placement == "equal-radii":
        return PI * 0.25 * (1.0 - EQUAL_RADII_SHIFT)
    return None


# --------------------------------------------------------------------- cells, groups

OPS = ["union", "intersection", "a-b", "b-a"]
SELF_OPS = ["union", "intersection", "a-b"]


def pairs():
    """Unordered pairs in shape order, each with itself."""
    for i, a in enumerate(SHAPE_ORDER):
        for b in SHAPE_ORDER[i:]:
            yield a, b


def all_groups():
    out = []
    for a, b in pairs():
        for p in placements(SHAPES[a], SHAPES[b]):
            for t in TRANSFORMS:
                out.append(f"{a}:{b}:{p}:{t}")
    return out


def parse_group(gid):
    a, b, p, t = gid.split(":")
    return a, b, p, t


def ops_of(placement):
    return SELF_OPS if placement == "same" else OPS


def cells_of_group(gid):
    a, b, p, t = parse_group(gid)
    return [f"{a}:{b}:{op}:{p}:{t}" for op in ops_of(p)]


def group_of_cell(cid):
    a, b, _op, p, t = cid.split(":")
    return f"{a}:{b}:{p}:{t}"


def all_cells():
    return [c for g in all_groups() for c in cells_of_group(g)]


# ------------------------------------------------------------------- cell classes

CURVED = {"SP", "CY", "CO", "TO", "REV"}
CURVED_WALLS = {"EXA", "EXQ", "EXC"}
COAXIAL_PLACEMENTS = {"same", "touch", "equal-radii"}


def coaxial(a, b, placement):
    if not (a.radial and b.radial):
        return False
    if placement in COAXIAL_PLACEMENTS:
        return True
    if placement == "contained":
        return a.interior[0][:2] == (0.0, 0.0) and b.interior[0][:2] == (0.0, 0.0)
    return False


def cell_class(cid):
    """Decision 8's class of a cell: ``out`` (outside the supported matrix: must raise a
    named error), ``clear`` (in the matrix, a clear overlap: must pass) or ``other`` (in
    the matrix, another placement: pass, or a pinned xfail)."""
    a_name, b_name, _op, placement, _t = cid.split(":")
    return group_class(f"{a_name}:{b_name}:{placement}:{_t}")


def out_of_matrix_reason(gid):
    """Why the group is outside the supported matrix (R6), or None when it is inside."""
    a_name, b_name, placement, _t = parse_group(gid)
    a, b = SHAPES[a_name], SHAPES[b_name]
    if "REV" in a.surfaces | b.surfaces:
        return "gap 3: a quadratic or cubic revolve (the general Revolution surface)"
    for x, y in ((a, b), (b, a)):
        if "TO" in x.surfaces and y.surfaces & CURVED_WALLS:
            return "extrusion x torus"
        if "TO" in x.surfaces and y.surfaces & CURVED and not coaxial(a, b, placement):
            return "a torus against a non-coaxial curved surface"
    return None


def group_class(gid):
    if out_of_matrix_reason(gid) is not None:
        return "out"
    placement = parse_group(gid)[2]
    return "clear" if placement in ("overlap", "cross") else "other"


# ------------------------------------------------------------------------- sample


def _key(s):
    return hashlib.sha1(s.encode()).hexdigest()


def sample_groups():
    """A fixed, deterministic sample of the groups for the default ``pytest`` run: every
    shape under every transform, and every placement and class, at least once.

    Groups are taken in a stable hash order, each only if it covers a feature not yet
    covered, so the sample depends only on the grid's definition.
    """
    want = set()
    for s in SHAPE_ORDER:
        for t in TRANSFORMS:
            want.add(("shape-transform", s, t))
    groups = all_groups()
    for g in groups:
        a, b, p, t = parse_group(g)
        want.add(("placement", p))
        want.add(("class", group_class(g)))
        want.add(("placement-transform", p, t))
    chosen = []
    covered = set()
    for g in sorted(groups, key=_key):
        a, b, p, t = parse_group(g)
        feats = {
            ("shape-transform", a, t),
            ("shape-transform", b, t),
            ("placement", p),
            ("class", group_class(g)),
            ("placement-transform", p, t),
        }
        if feats - covered:
            chosen.append(g)
            covered |= feats
        if covered >= want:
            break
    return sorted(chosen, key=groups.index)
