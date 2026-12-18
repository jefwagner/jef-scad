"""A small ISO 10303-21 (Part 21) reader and an AP242 B-rep checker, for the tests.

No STEP library is available, so this is the independent reader the STEP export is checked
against. It parses the exchange structure, evaluates the geometry entities the exporter
writes (points, lines, circles, ellipses, B-splines, planes, cylinders, cones, spheres,
tori, linear extrusions) and checks the B-rep:

* references resolve, the schema is AP242, the units are the requested ones;
* every edge loop is closed in 3D (with the orientation flags taken into account);
* every closed shell uses each edge exactly twice, once in each direction (a seam: both
  uses in one loop);
* the sampled points of every edge lie on its curve and on both faces' surfaces;
* every face's outward normal (the surface normal times ``same_sense``) agrees with its
  boundary loops: the vector area of the outer loop, oriented counter-clockwise seen from
  outside, points along the average surface normal;
* for planar solids the volume by the divergence theorem.

``check(step)`` returns a list of problems; an empty list is a pass.
"""

import math
import re

# ------------------------------------------------------------------------ parsing


class Ref:
    def __init__(self, n):
        self.n = n

    def __repr__(self):
        return f"#{self.n}"

    def __eq__(self, other):
        return isinstance(other, Ref) and other.n == self.n

    def __hash__(self):
        return hash(("ref", self.n))


class Enum(str):
    pass


class Real(float):
    """A number written with a decimal point or exponent (a STEP REAL)."""


class Typed:
    def __init__(self, name, args):
        self.name = name
        self.args = args

    def __repr__(self):
        return f"{self.name}{self.args}"


_TOKEN = re.compile(
    r"""\s*(?:
    (?P<str>'(?:[^']|'')*')
  | (?P<ref>\#\d+)
  | (?P<enum>\.[A-Za-z_][A-Za-z_0-9]*\.)
  | (?P<num>[+-]?(?:\d+\.\d*|\.\d+|\d+)(?:[eE][+-]?\d+)?)
  | (?P<kw>[A-Za-z_][A-Za-z_0-9\-]*)
  | (?P<sym>[(),=;$*])
    )""",
    re.X,
)


def _tokens(text):
    text = re.sub(r"/\*.*?\*/", " ", text, flags=re.S)
    pos = 0
    out = []
    n = len(text)
    while pos < n:
        m = _TOKEN.match(text, pos)
        if not m:
            if text[pos:].strip() == "":
                break
            raise ValueError(f"cannot tokenize at {text[pos:pos + 30]!r}")
        pos = m.end()
        kind = m.lastgroup
        out.append((kind, m.group(kind)))
    return out


class Entity:
    def __init__(self, n, parts):
        self.n = n
        self.parts = parts  # list of (TYPE, args)

    @property
    def type(self):
        return self.parts[0][0]

    @property
    def args(self):
        return self.parts[0][1]

    def part(self, name):
        for t, a in self.parts:
            if t == name:
                return a
        return None

    def types(self):
        return [t for t, _ in self.parts]


class StepFile:
    def __init__(self, text):
        self.text = text
        self.header = {}
        self.entities = {}
        self._parse(text)

    # -- parse
    def _parse(self, text):
        toks = _tokens(text)
        i = 0

        def expect(kind, val=None):
            nonlocal i
            k, v = toks[i]
            if k != kind or (val is not None and v != val):
                raise ValueError(f"expected {kind} {val}, got {k} {v} at token {i}")
            i += 1
            return v

        def value():
            nonlocal i
            k, v = toks[i]
            if k == "sym" and v == "(":
                i += 1
                items = []
                if toks[i] == ("sym", ")"):
                    i += 1
                    return items
                while True:
                    items.append(value())
                    if toks[i] == ("sym", ","):
                        i += 1
                        continue
                    expect("sym", ")")
                    return items
            i += 1
            if k == "str":
                return v[1:-1].replace("''", "'")
            if k == "ref":
                return Ref(int(v[1:]))
            if k == "enum":
                return Enum(v.strip("."))
            if k == "num":
                return Real(v) if re.search(r"[.eE]", v) else int(v)
            if k == "kw":
                if toks[i] == ("sym", "("):
                    args = value()
                    return Typed(v, args)
                return Typed(v, [])
            if (k, v) == ("sym", "$"):
                return None
            if (k, v) == ("sym", "*"):
                return "*"
            raise ValueError(f"unexpected token {k} {v}")

        expect("kw", "ISO-10303-21")
        expect("sym", ";")
        expect("kw", "HEADER")
        expect("sym", ";")
        while toks[i] != ("kw", "ENDSEC"):
            name = expect("kw")
            args = value()
            expect("sym", ";")
            self.header[name] = args
        i += 1
        expect("sym", ";")
        expect("kw", "DATA")
        expect("sym", ";")
        while toks[i] != ("kw", "ENDSEC"):
            n = int(expect("ref")[1:])
            expect("sym", "=")
            parts = []
            if toks[i] == ("sym", "("):
                i += 1
                while toks[i] != ("sym", ")"):
                    name = expect("kw")
                    args = value() if toks[i] == ("sym", "(") else []
                    parts.append((name, args))
                i += 1
            else:
                name = expect("kw")
                args = value()
                parts.append((name, args))
            expect("sym", ";")
            if n in self.entities:
                raise ValueError(f"duplicate entity #{n}")
            self.entities[n] = Entity(n, parts)
        i += 1
        expect("sym", ";")
        expect("kw", "END-ISO-10303-21")
        expect("sym", ";")

    # -- access
    def get(self, ref):
        return self.entities[ref.n]

    def of_type(self, name):
        return [e for e in self.entities.values() if name in e.types()]


# ------------------------------------------------------------------------ vectors


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def mul(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return (
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    )


def norm(a):
    return math.sqrt(dot(a, a))


def unit(a):
    n = norm(a)
    return (a[0] / n, a[1] / n, a[2] / n) if n > 0 else a


def dist(a, b):
    return norm(sub(a, b))


# ----------------------------------------------------------------------- geometry


class Geometry:
    """Evaluate the geometry entities of a parsed file."""

    def __init__(self, step):
        self.step = step
        self._cache = {}

    def point(self, ref):
        e = self.step.get(ref)
        if e.type != "CARTESIAN_POINT":
            raise ValueError(f"#{ref.n} is {e.type}, not a point")
        coords = e.args[1]
        if not all(isinstance(c, float) for c in coords):
            raise ValueError(f"#{ref.n}: coordinates must be written as REALs: {coords}")
        return tuple(coords)

    def direction(self, ref):
        e = self.step.get(ref)
        r = e.args[1]
        if not all(isinstance(c, float) for c in r):
            raise ValueError(f"#{ref.n}: direction ratios must be REALs")
        return unit(tuple(r))

    def placement(self, ref):
        """(location, axis, ref_direction, y) of an AXIS2_PLACEMENT_3D."""
        e = self.step.get(ref)
        loc = self.point(e.args[1])
        axis = self.direction(e.args[2]) if e.args[2] is not None else (0.0, 0.0, 1.0)
        if e.args[3] is not None:
            rd = self.direction(e.args[3])
        else:
            rd = unit(cross(axis, (1.0, 0.0, 0.0) if abs(axis[0]) < 0.9 else (0.0, 1.0, 0.0)))
        # make the reference direction orthogonal to the axis
        rd = unit(sub(rd, mul(axis, dot(rd, axis))))
        y = cross(axis, rd)
        return loc, axis, rd, y

    # -- curves: a callable t -> point and the natural parameter period (None if open)
    def curve(self, ref):
        if ref.n in self._cache:
            return self._cache[ref.n]
        e = self.step.get(ref)
        t = e.type
        if t == "LINE":
            p = self.point(e.args[1])
            v = self.step.get(e.args[2])
            d = self.direction(v.args[1])
            mag = v.args[2]
            res = ("line", (p, mul(d, mag)))
        elif t in ("CIRCLE", "ELLIPSE"):
            loc, axis, rd, y = self.placement(e.args[1])
            a = e.args[2]
            b = e.args[3] if t == "ELLIPSE" else a
            res = ("conic", (loc, rd, y, float(a), float(b), axis))
        elif "B_SPLINE_CURVE_WITH_KNOTS" in e.types():
            res = ("bspline", self._bspline(e))
        elif t in ("INTERSECTION_CURVE", "SURFACE_CURVE", "SEAM_CURVE"):
            # evaluated as its 3D curve; `check` holds it to its two surfaces
            res = self.curve(e.args[1])
        else:
            raise ValueError(f"unsupported curve #{ref.n}: {t}")
        self._cache[ref.n] = res
        return res

    def _bspline(self, e):
        main = e.part("B_SPLINE_CURVE") if len(e.parts) > 1 else None
        deg = main[0] if main else e.args[1]
        pts_refs = main[1] if main else e.args[2]
        pts = [self.point(r) for r in pts_refs]
        complex_form = len(e.parts) > 1
        kn = e.part("B_SPLINE_CURVE_WITH_KNOTS") if complex_form else e.args
        mult, knots = (kn[0], kn[1]) if complex_form else (kn[-3], kn[-2])
        full = []
        for m, k in zip(mult, knots):
            full += [float(k)] * m
        return (deg, pts, full)

    def eval_curve(self, c, t):
        kind, data = c
        if kind == "line":
            p, v = data
            return add(p, mul(v, t))
        if kind == "conic":
            loc, rd, y, a, b, _ = data
            return add(loc, add(mul(rd, a * math.cos(t)), mul(y, b * math.sin(t))))
        deg, pts, knots = data
        return _de_boor(deg, pts, knots, t)

    def sample_edge(self, edge_ref, n=24):
        """Points along an EDGE_CURVE from its start vertex to its end vertex."""
        return self.sample_edge_t(edge_ref, n)[1]

    def sample_edge_t(self, edge_ref, n=24):
        """`sample_edge`, with each point's parameter on the edge's curve: (ts, points).

        A closed conic's parameters start in [0, 2 pi), as the exporter's pcurves do
        (`meshing-export.md` §6.4, "Pcurves")."""
        e = self.step.get(edge_ref)
        v0 = self.vertex(e.args[1])
        v1 = self.vertex(e.args[2])
        c = self.curve(e.args[3])
        same = e.args[4] == "T"
        kind, data = c
        if kind == "line":
            p, v = data
            vv = dot(v, v)
            t0 = dot(sub(v0, p), v) / vv
            t1 = dot(sub(v1, p), v) / vv
            if same:
                ts = [t0 + (t1 - t0) * k / n for k in range(n + 1)]
            else:
                ts = [t1 + (t0 - t1) * k / n for k in range(n + 1)][::-1]
            return ts, [self.eval_curve(c, t) for t in ts]
        if kind == "conic":
            loc, rd, y, a, b, _ = data

            def ang(p):
                q = sub(p, loc)
                return math.atan2(dot(q, y) / b, dot(q, rd) / a)

            a0, a1 = ang(v0), ang(v1)
            if same:
                lo, hi = a0, a1
            else:
                lo, hi = a1, a0
            while hi <= lo + 1e-12:
                hi += 2 * math.pi
            shift = -2 * math.pi * math.floor(lo / (2 * math.pi))
            lo, hi = lo + shift, hi + shift
            ts = [lo + (hi - lo) * k / n for k in range(n + 1)]
            pts = [self.eval_curve(c, t) for t in ts]
            return (ts, pts) if same else (ts[::-1], pts[::-1])
        # b-spline: parameter of the vertices by nearest sample
        deg, pts, knots = data
        lo, hi = knots[0], knots[-1]
        ts = [lo + (hi - lo) * k / 400 for k in range(401)]
        poly = [self.eval_curve(c, t) for t in ts]
        i0 = min(range(401), key=lambda i: dist(poly[i], v0))
        i1 = min(range(401), key=lambda i: dist(poly[i], v1))
        a, b = (i0, i1) if same else (i1, i0)
        if b <= a:
            a, b = (0, 400) if dist(v0, v1) < 1e-9 else (min(a, b), max(a, b))
        idx = [a + (b - a) * k // n for k in range(n + 1)]
        sel = [poly[i] for i in idx]
        sel_t = [ts[i] for i in idx]
        return (sel_t, sel) if same else (sel_t[::-1], sel[::-1])

    def vertex(self, ref):
        e = self.step.get(ref)
        if e.type != "VERTEX_POINT":
            raise ValueError(f"#{ref.n} is {e.type}, not a vertex")
        return self.point(e.args[1])

    # -- surfaces
    def surface(self, ref):
        e = self.step.get(ref)
        t = e.type
        if t == "PLANE":
            loc, axis, rd, y = self.placement(e.args[1])
            return ("plane", dict(loc=loc, n=axis, rd=rd, y=y))
        if t == "CYLINDRICAL_SURFACE":
            loc, axis, rd, y = self.placement(e.args[1])
            return ("cylinder", dict(loc=loc, axis=axis, rd=rd, y=y, r=float(e.args[2])))
        if t == "CONICAL_SURFACE":
            loc, axis, rd, y = self.placement(e.args[1])
            return (
                "cone",
                dict(loc=loc, axis=axis, rd=rd, y=y, r=float(e.args[2]), ang=float(e.args[3])),
            )
        if t == "SPHERICAL_SURFACE":
            loc, axis, rd, y = self.placement(e.args[1])
            return ("sphere", dict(loc=loc, axis=axis, rd=rd, y=y, r=float(e.args[2])))
        if t == "TOROIDAL_SURFACE":
            loc, axis, rd, y = self.placement(e.args[1])
            return (
                "torus",
                dict(loc=loc, axis=axis, rd=rd, y=y, R=float(e.args[2]), r=float(e.args[3])),
            )
        if t == "SURFACE_OF_LINEAR_EXTRUSION":
            curve = self.curve(e.args[1])
            v = self.step.get(e.args[2])
            d = self.direction(v.args[1])
            return ("extrusion", dict(curve=curve, dir=d))
        if "B_SPLINE_SURFACE_WITH_KNOTS" in e.types():
            if ref.n not in self._cache:
                self._cache[ref.n] = ("bspline_surface", self._bspline_surface(e, ref))
            return self._cache[ref.n]
        raise ValueError(f"unsupported surface #{ref.n}: {t}")

    def _bspline_surface(self, e, ref):
        """A (rational) B-spline surface: its degrees, homogeneous control net and full knot
        vectors, checked well formed (a malformed one is a ValueError, so a problem)."""
        main = e.part("B_SPLINE_SURFACE")
        kn = e.part("B_SPLINE_SURFACE_WITH_KNOTS")
        if main is None or kn is None:
            raise ValueError(f"#{ref.n}: a B-spline surface needs B_SPLINE_SURFACE")
        du, dv, rows = main[0], main[1], main[2]
        pts = [[self.point(r) for r in row] for row in rows]
        if not pts or any(len(row) != len(pts[0]) for row in pts):
            raise ValueError(f"#{ref.n}: the control net is not rectangular")
        rat = e.part("RATIONAL_B_SPLINE_SURFACE")
        if rat is not None:
            weights = [[float(w) for w in row] for row in rat[0]]
            if len(weights) != len(pts) or any(len(a) != len(b) for a, b in zip(weights, pts)):
                raise ValueError(f"#{ref.n}: the weights do not match the control net")
            if any(w <= 0.0 for row in weights for w in row):
                raise ValueError(f"#{ref.n}: a weight is not positive")
        else:
            weights = [[1.0] * len(row) for row in pts]
        full = []
        for mult, knots in ((kn[0], kn[2]), (kn[1], kn[3])):
            f = []
            for m, k in zip(mult, knots):
                f += [float(k)] * m
            full.append(f)
        for deg, n, knots, name in ((du, len(pts), full[0], "u"), (dv, len(pts[0]), full[1], "v")):
            why = _knot_problem(deg, [None] * n, knots)
            if why:
                raise ValueError(f"#{ref.n}: {name}: {why}")
        hom = [[(p[0] * w, p[1] * w, p[2] * w, w) for p, w in zip(prow, wrow)] for prow, wrow in zip(pts, weights)]
        return dict(du=du, dv=dv, net=hom, uk=full[0], vk=full[1])

    def eval_surface(self, s, u, v):
        """The surface at its ISO 10303-42 parameters (u, v)."""
        kind, d = s
        if kind == "bspline_surface":
            return self.eval_bspline_surface(d, u, v)
        if kind == "extrusion":
            return add(self.eval_curve(d["curve"], u), mul(d["dir"], v))
        if kind == "plane":
            return add(d["loc"], add(mul(d["rd"], u), mul(d["y"], v)))
        radial = add(mul(d["rd"], math.cos(u)), mul(d["y"], math.sin(u)))
        if kind == "cylinder":
            return add(d["loc"], add(mul(radial, d["r"]), mul(d["axis"], v)))
        if kind == "cone":
            return add(d["loc"], add(mul(radial, d["r"] + v * math.tan(d["ang"])), mul(d["axis"], v)))
        if kind == "sphere":
            r = d["r"]
            return add(d["loc"], add(mul(radial, r * math.cos(v)), mul(d["axis"], r * math.sin(v))))
        if kind == "torus":
            return add(
                d["loc"],
                add(mul(radial, d["R"] + d["r"] * math.cos(v)), mul(d["axis"], d["r"] * math.sin(v))),
            )
        raise ValueError(f"no parameters for a {kind}")

    def _point2(self, ref):
        e = self.step.get(ref)
        c = e.args[1]
        if e.type != "CARTESIAN_POINT" or len(c) != 2 or not all(isinstance(x, float) for x in c):
            raise ValueError(f"#{ref.n}: not a 2D point of REALs")
        return (c[0], c[1])

    def _direction2(self, ref):
        e = self.step.get(ref)
        c = e.args[1]
        if e.type != "DIRECTION" or len(c) != 2 or not all(isinstance(x, float) for x in c):
            raise ValueError(f"#{ref.n}: not a 2D direction of REALs")
        length = math.hypot(c[0], c[1])
        return (c[0] / length, c[1] / length)

    def pcurve(self, ref):
        """A PCURVE: (its surface's ref, its 2D curve: ("line", p, v) | ("conic", c, x, y,
        a, b) | ("bspline", deg, pts, knots)). A malformed one is a ValueError."""
        key = ("pcurve", ref.n)
        if key in self._cache:
            return self._cache[key]
        pc = self.step.get(ref)
        if pc.type != "PCURVE":
            raise ValueError(f"#{ref.n} is {pc.type}, not a PCURVE")
        rep = self.step.get(pc.args[2])
        if rep.type != "DEFINITIONAL_REPRESENTATION" or len(rep.args[1]) != 1:
            raise ValueError(f"#{ref.n}: a pcurve needs one curve in a DEFINITIONAL_REPRESENTATION")
        e = self.step.get(rep.args[1][0])
        if e.type == "LINE":
            vec = self.step.get(e.args[2])
            d = self._direction2(vec.args[1])
            c2 = ("line", self._point2(e.args[1]), (d[0] * vec.args[2], d[1] * vec.args[2]))
        elif e.type in ("CIRCLE", "ELLIPSE"):
            pl = self.step.get(e.args[1])
            if pl.type != "AXIS2_PLACEMENT_2D":
                raise ValueError(f"#{e.n}: a 2D conic needs an AXIS2_PLACEMENT_2D")
            x = self._direction2(pl.args[2]) if pl.args[2] is not None else (1.0, 0.0)
            a = float(e.args[2])
            b = float(e.args[3]) if e.type == "ELLIPSE" else a
            c2 = ("conic", self._point2(pl.args[1]), x, (-x[1], x[0]), a, b)
        elif "B_SPLINE_CURVE_WITH_KNOTS" in e.types():
            if len(e.parts) > 1:
                raise ValueError(f"#{e.n}: a rational 2D B-spline is not one the exporter writes")
            pts = [self._point2(r) for r in e.args[2]]
            mult, knots = e.args[-3], e.args[-2]
            full = []
            for m, k in zip(mult, knots):
                full += [float(k)] * m
            why = _knot_problem(e.args[1], pts, full)
            if why:
                raise ValueError(f"#{e.n}: {why}")
            c2 = ("bspline", e.args[1], [(x, y, 0.0) for x, y in pts], full)
        else:
            raise ValueError(f"#{e.n}: a pcurve's curve is {e.type}")
        res = (pc.args[1], c2)
        self._cache[key] = res
        return res

    @staticmethod
    def eval_pcurve(c2, t):
        kind = c2[0]
        if kind == "line":
            _, p, v = c2
            return (p[0] + v[0] * t, p[1] + v[1] * t)
        if kind == "conic":
            _, c, x, y, a, b = c2
            ca, sb = a * math.cos(t), b * math.sin(t)
            return (c[0] + x[0] * ca + y[0] * sb, c[1] + x[1] * ca + y[1] * sb)
        _, deg, pts, knots = c2
        q = _de_boor(deg, pts, knots, t)
        return (q[0], q[1])

    def pcurves_of(self, curve_ref):
        """The PCURVE refs an edge's curve carries (none for a bare curve)."""
        e = self.step.get(curve_ref)
        if e.type in ("SURFACE_CURVE", "SEAM_CURVE", "INTERSECTION_CURVE"):
            return [r for r in e.args[2] if self.step.get(r).type == "PCURVE"]
        return []

    @staticmethod
    def eval_bspline_surface(d, s, t):
        rows = [_de_boor_n(d["dv"], row, d["vk"], t) for row in d["net"]]
        h = _de_boor_n(d["du"], rows, d["uk"], s)
        return (h[0] / h[3], h[1] / h[3], h[2] / h[3])

    def _bspline_foot(self, d, p):
        """The parameters and point of the surface nearest `p`: the nearest of a cached grid
        of samples, then Gauss-Newton on the rational surface."""
        du_, dv_ = d["du"], d["dv"]
        s0, s1 = d["uk"][du_], d["uk"][len(d["net"])]
        t0, t1 = d["vk"][dv_], d["vk"][len(d["net"][0])]
        if "grid" not in d:
            ns = 16 * (len(set(d["uk"])) - 1)
            nt = 16 * (len(set(d["vk"])) - 1)
            d["grid"] = [
                (s, t, self.eval_bspline_surface(d, s, t))
                for s in (s0 + (s1 - s0) * i / ns for i in range(ns + 1))
                for t in (t0 + (t1 - t0) * j / nt for j in range(nt + 1))
            ]
        hs, ht = 1e-7 * (s1 - s0), 1e-7 * (t1 - t0)
        ev = self.eval_bspline_surface

        def newton(s, t):
            out = None
            for _ in range(40):
                q = ev(d, s, t)
                if out is None or dist(q, p) < out[0]:
                    out = (dist(q, p), s, t, q)
                sa, sb = max(s - hs, s0), min(s + hs, s1)
                ta, tb = max(t - ht, t0), min(t + ht, t1)
                ps = mul(sub(ev(d, sb, t), ev(d, sa, t)), 1.0 / (sb - sa))
                pt = mul(sub(ev(d, s, tb), ev(d, s, ta)), 1.0 / (tb - ta))
                r = sub(p, q)
                a, b, c = dot(ps, ps), dot(ps, pt), dot(pt, pt)
                det = a * c - b * b
                if det <= 1e-24 * max(a * c, 1e-300):
                    # a degenerate row (a pole): step off it, towards the inside
                    t = min(max(t, t0 + 1e-4 * (t1 - t0)), t1 - 1e-4 * (t1 - t0))
                    continue
                ds = (c * dot(ps, r) - b * dot(pt, r)) / det
                dt = (a * dot(pt, r) - b * dot(ps, r)) / det
                s, t = min(max(s + ds, s0), s1), min(max(t + dt, t0), t1)
                if abs(ds) <= 1e-15 * (s1 - s0) and abs(dt) <= 1e-15 * (t1 - t0):
                    break
            q = ev(d, s, t)
            if dist(q, p) < out[0]:
                out = (dist(q, p), s, t, q)
            return out

        # several seeds: the nearest sample can sit on a pole row or across the seam
        seeds = sorted(d["grid"], key=lambda g: dist(g[2], p))[:4]
        best = min((newton(s, t) for s, t, _ in seeds), key=lambda o: o[0])
        if best[0] > 1e-9 * max(1.0, norm(p)):
            # Near a degenerate row (an elliptic cone's apex, gap 4 run 2) every sample of
            # the row's neighbourhood is near, whatever its `s`: the nearest few can all
            # have the wrong `s`. Seed from the nearest sample of each `s` column too.
            rows = {}
            for s, t, q in d["grid"]:
                rows.setdefault(t, []).append(q)
            # a degenerate row (the apex itself) is equally near in every column
            flat = {t for t, qs in rows.items() if max(dist(q, qs[0]) for q in qs) <= 1e-12 * max(1.0, norm(qs[0]))}
            columns = {}
            for s, t, q in d["grid"]:
                if t in flat:
                    continue
                dq = dist(q, p)
                if s not in columns or dq < columns[s][0]:
                    columns[s] = (dq, t)
            more = sorted((dq, s, t) for s, (dq, t) in columns.items())[:8]
            best = min([best] + [newton(s, t) for _, s, t in more], key=lambda o: o[0])
        return best

    def surface_distance(self, s, p):
        """Distance of `p` from the (unbounded) surface."""
        kind, d = s
        if kind == "plane":
            return abs(dot(sub(p, d["loc"]), d["n"]))
        q = sub(p, d["loc"]) if "loc" in d else None
        if kind == "cylinder":
            h = dot(q, d["axis"])
            rad = norm(sub(q, mul(d["axis"], h)))
            return abs(rad - d["r"])
        if kind == "cone":
            h = dot(q, d["axis"])
            rad = norm(sub(q, mul(d["axis"], h)))
            return abs(rad - (d["r"] + h * math.tan(d["ang"]))) * math.cos(d["ang"])
        if kind == "sphere":
            return abs(norm(q) - d["r"])
        if kind == "torus":
            h = dot(q, d["axis"])
            rad = norm(sub(q, mul(d["axis"], h)))
            return abs(math.hypot(rad - d["R"], h) - d["r"])
        if kind == "bspline_surface":
            return self._bspline_foot(d, p)[0]
        if kind == "extrusion":
            # remove the extrusion component: the point must lie on the swept curve's plane image
            ck, cd = d["curve"]
            lo, hi = (0.0, 1.0)
            ex = d["dir"]
            best = float("inf")
            if ck == "conic":
                loc, rd, y, a, b, axis = cd
                # distance in the plane of the ellipse after removing the extrusion direction
                q2 = sub(p, loc)
                # project along `ex` onto the curve's plane
                denom = dot(ex, axis)
                if abs(denom) < 1e-12:
                    return float("inf")
                q2 = sub(q2, mul(ex, dot(q2, axis) / denom))
                u, w = dot(q2, rd) / a, dot(q2, y) / b
                # distance to the ellipse by sampling + refinement in the plane (coordinates in length)
                th = math.atan2(w, u)
                for _ in range(40):
                    # Newton on the foot point angle
                    px, py = a * math.cos(th), b * math.sin(th)
                    dx, dy = -a * math.sin(th), b * math.cos(th)
                    ddx, ddy = -a * math.cos(th), -b * math.sin(th)
                    ex_, ey_ = px - dot(q2, rd), py - dot(q2, y)
                    f = ex_ * dx + ey_ * dy
                    fp = dx * dx + dy * dy + ex_ * ddx + ey_ * ddy
                    if abs(fp) < 1e-14:
                        break
                    th -= f / fp
                px, py = a * math.cos(th), b * math.sin(th)
                best = math.hypot(px - dot(q2, rd), py - dot(q2, y))
                # in-plane distance is a lower bound of the perpendicular one (oblique extrusion)
                return best * abs(denom)
            deg, pts, knots = cd
            lo, hi = knots[0], knots[-1]
            for k in range(0, 801):
                c = _de_boor(deg, pts, knots, lo + (hi - lo) * k / 800)
                v = sub(p, c)
                v = sub(v, mul(ex, dot(v, ex)))
                best = min(best, norm(v))
            return best
        raise ValueError(kind)

    def surface_normal(self, s, p):
        kind, d = s
        if kind == "plane":
            return d["n"]
        if kind == "bspline_surface":
            # the natural normal, d/ds x d/dt, at the foot point (a step inside the domain at a
            # degenerate row, a pole, where d/ds vanishes)
            _, s_, t_, _ = self._bspline_foot(d, p)
            s0, s1 = d["uk"][d["du"]], d["uk"][len(d["net"])]
            t0, t1 = d["vk"][d["dv"]], d["vk"][len(d["net"][0])]
            hs, ht = 1e-6 * (s1 - s0), 1e-6 * (t1 - t0)
            t_ = min(max(t_, t0 + 2 * ht), t1 - 2 * ht)
            ev = self.eval_bspline_surface
            ps = sub(ev(d, min(s_ + hs, s1), t_), ev(d, max(s_ - hs, s0), t_))
            pt = sub(ev(d, s_, t_ + ht), ev(d, s_, t_ - ht))
            n = cross(ps, pt)
            if norm(n) == 0.0:
                raise ValueError("a degenerate B-spline surface normal")
            return unit(n)
        if kind in ("cylinder", "cone"):
            q = sub(p, d["loc"])
            h = dot(q, d["axis"])
            radial = unit(sub(q, mul(d["axis"], h)))
            if kind == "cylinder":
                return radial
            ca, sa = math.cos(d["ang"]), math.sin(d["ang"])
            return unit(sub(mul(radial, ca), mul(d["axis"], sa)))
        if kind == "sphere":
            return unit(sub(p, d["loc"]))
        if kind == "torus":
            q = sub(p, d["loc"])
            h = dot(q, d["axis"])
            radial = unit(sub(q, mul(d["axis"], h)))
            tube = add(mul(radial, d["R"]), d["loc"])
            return unit(sub(p, tube))
        if kind == "extrusion":
            ck, cd = d["curve"]
            ex = d["dir"]
            # the tangent of the swept curve at the nearest point, crossed with the extrusion axis
            best, bt = float("inf"), None
            if ck == "conic":
                loc, rd, y, a, b, axis = cd
                for k in range(720):
                    t = 2 * math.pi * k / 720
                    c = self.eval_curve(d["curve"], t)
                    v = sub(p, c)
                    v = sub(v, mul(ex, dot(v, ex)))
                    if norm(v) < best:
                        best, bt = norm(v), t
                tang = add(mul(rd, -a * math.sin(bt)), mul(y, b * math.cos(bt)))
            else:
                deg, pts, knots = cd
                lo, hi = knots[0], knots[-1]
                eps = 1e-6 * (hi - lo)
                for k in range(0, 801):
                    t = lo + (hi - lo) * k / 800
                    c = _de_boor(deg, pts, knots, t)
                    v = sub(p, c)
                    v = sub(v, mul(ex, dot(v, ex)))
                    if norm(v) < best:
                        best, bt = norm(v), t
                t2 = min(bt + eps, hi)
                t1 = max(bt - eps, lo)
                tang = sub(_de_boor(deg, pts, knots, t2), _de_boor(deg, pts, knots, t1))
            return unit(cross(tang, ex))
        raise ValueError(kind)


def _knot_problem(deg, pts, knots):
    """Why a B-spline's full knot vector is malformed, or None."""
    if len(knots) != len(pts) + deg + 1:
        return f"{len(knots)} knots for {len(pts)} control points of degree {deg}"
    if any(b < a for a, b in zip(knots, knots[1:])):
        return "the knots decrease"
    if knots[deg] >= knots[len(pts)]:
        return "the knot vector has no span"
    return None


def _de_boor_n(deg, pts, knots, t):
    """De Boor on points of any dimension (homogeneous coordinates)."""
    n = len(pts) - 1
    t = min(max(t, knots[deg]), knots[n + 1])
    k = deg
    while k < n and t >= knots[k + 1]:
        k += 1
    d = [pts[j + k - deg] for j in range(deg + 1)]
    for r in range(1, deg + 1):
        for j in range(deg, r - 1, -1):
            den = knots[j + 1 + k - r] - knots[j + k - deg]
            a = 0.0 if den == 0 else (t - knots[j + k - deg]) / den
            d[j] = tuple(x * (1 - a) + y * a for x, y in zip(d[j - 1], d[j]))
    return d[deg]


def _de_boor(deg, pts, knots, t):
    n = len(pts) - 1
    t = min(max(t, knots[deg]), knots[n + 1])
    k = deg
    while k < n and t >= knots[k + 1]:
        k += 1
    d = [pts[j + k - deg] for j in range(deg + 1)]
    for r in range(1, deg + 1):
        for j in range(deg, r - 1, -1):
            den = knots[j + 1 + k - r] - knots[j + k - deg]
            a = 0.0 if den == 0 else (t - knots[j + k - deg]) / den
            d[j] = add(mul(d[j - 1], 1 - a), mul(d[j], a))
    return d[deg]


# ---------------------------------------------------------------------- the checker

UNIT_PREFIX = {"mm": ("MILLI", "METRE"), "cm": ("CENTI", "METRE"), "m": (None, "METRE")}


def _refs(value, out):
    if isinstance(value, Ref):
        out.append(value)
    elif isinstance(value, list):
        for v in value:
            _refs(v, out)
    elif isinstance(value, Typed):
        _refs(value.args, out)


def check(step, units="mm", kernel_faces=None, kernel_solids=None, kernel_bounds=None, kernel_volume=None):
    """Return a list of problems found in a parsed STEP file (empty means valid)."""
    problems = []
    add_problem = problems.append

    # header and schema
    schema = step.header.get("FILE_SCHEMA")
    if not schema or "AP242" not in str(schema):
        add_problem(f"FILE_SCHEMA is not AP242: {schema}")

    # references resolve
    for e in step.entities.values():
        refs = []
        for _, args in e.parts:
            _refs(args, refs)
        for r in refs:
            if r.n not in step.entities:
                add_problem(f"#{e.n} {e.type}: dangling reference {r}")
    if problems:
        return problems

    # units
    if units == "in":
        if not any(
            e.part("CONVERSION_BASED_UNIT") and e.part("CONVERSION_BASED_UNIT")[0] == "INCH"
            for e in step.of_type("CONVERSION_BASED_UNIT")
        ):
            add_problem("no INCH length unit")
    elif units in UNIT_PREFIX:
        prefix, base = UNIT_PREFIX[units]
        found = False
        for e in step.of_type("SI_UNIT"):
            if "LENGTH_UNIT" in e.types():
                a = e.part("SI_UNIT")
                if (a[0].upper() if a[0] else None) == prefix and a[1] == base:
                    found = True
        if not found:
            add_problem(f"no length unit {units}")

    geo = Geometry(step)
    solids = step.of_type("MANIFOLD_SOLID_BREP") + step.of_type("BREP_WITH_VOIDS")
    solid_entities = {e.n: e for e in solids}
    if not solids:
        add_problem("no solid in the file")
        return problems

    step_faces = []
    edge_surfaces = {}  # EDGE_CURVE id -> the surface ids of the faces using it
    has_void = any("BREP_WITH_VOIDS" in e.types() for e in solids)
    total_volume = 0.0
    all_points = []
    planar_only = True
    # the declared uncertainty: how far a vertex may be from its edge's curve and its
    # faces' surfaces (the kernel's vertex snap, `meshing-export.md` §6.4)
    unc = step.of_type("UNCERTAINTY_MEASURE_WITH_UNIT")
    uncertainty = float(unc[0].args[0].args[0]) if unc else None

    def vertex_tolerance(p):
        return uncertainty if uncertainty is not None else max(1.0, norm(p)) * 1e-6

    def shells_of(e):
        if "BREP_WITH_VOIDS" in e.types():
            a = e.part("BREP_WITH_VOIDS")
            outer = a[1]
            voids = [step.get(r).args[2] for r in a[2]]  # ORIENTED_CLOSED_SHELL(name, *, shell, orient)
            return [(outer, True)] + [(v, False) for v in voids]
        return [(e.args[1], True)]

    for sol in solids:
        for shell_ref, is_outer in shells_of(sol):
            shell = step.get(shell_ref)
            if shell.type != "CLOSED_SHELL":
                add_problem(f"#{shell.n}: shell is {shell.type}")
                continue
            use = {}
            for fref in shell.args[1]:
                face = step.get(fref)
                if face.type != "ADVANCED_FACE":
                    add_problem(f"#{face.n}: face is {face.type}")
                    continue
                surf_ent = step.get(face.args[2])
                try:
                    surf = geo.surface(face.args[2])
                except ValueError as err:
                    add_problem(str(err))
                    continue
                same = face.args[3] == "T"
                outers = [b for b in face.args[1] if step.get(b).type == "FACE_OUTER_BOUND"]
                if len(outers) != 1:
                    add_problem(f"#{face.n}: {len(outers)} outer bounds")
                    continue
                loops_pts = []
                for bref in face.args[1]:
                    bound = step.get(bref)
                    loop = step.get(bound.args[1])
                    bsense = bound.args[2] == "T"
                    if loop.type == "VERTEX_LOOP":
                        continue
                    if loop.type != "EDGE_LOOP":
                        add_problem(f"#{loop.n}: loop is {loop.type}")
                        continue
                    seq = []
                    for oref in loop.args[1]:
                        oe = step.get(oref)
                        if oe.type != "ORIENTED_EDGE":
                            add_problem(f"#{oe.n}: {oe.type} in a loop")
                            continue
                        edge = step.get(oe.args[3])
                        if edge.type != "EDGE_CURVE":
                            add_problem(f"#{edge.n}: {edge.type} in a loop")
                            continue
                        forward = oe.args[4] == "T"
                        edge_surfaces.setdefault(edge.n, []).append(face.args[2].n)
                        v0, v1 = edge.args[1], edge.args[2]
                        start, end = (v0, v1) if forward else (v1, v0)
                        seq.append((start, end, oe.args[3], forward))
                    if not bsense:
                        # a bound with orientation .F. is traversed the other way round
                        seq = [(e_, s_, er, not fw_) for s_, e_, er, fw_ in seq[::-1]]
                        use_flip = True
                    else:
                        use_flip = False
                    del use_flip
                    # closure
                    for i, (s, e_, eref, fw) in enumerate(seq):
                        nxt = seq[(i + 1) % len(seq)]
                        if e_ != nxt[0]:
                            add_problem(f"#{loop.n}: loop is not closed between #{eref.n} and #{nxt[2].n}")
                    for _s, _e, eref, fw in seq:
                        use.setdefault(eref.n, []).append(fw)
                    # sample the loop in traversal order and check the points lie on both
                    pts = []
                    for s, e_, eref, fw in seq:
                        try:
                            ts, pp = geo.sample_edge_t(eref)
                        except (ValueError, ZeroDivisionError) as err:
                            add_problem(f"#{eref.n}: {err}")
                            continue
                        if not fw:
                            ts, pp = ts[::-1], pp[::-1]
                        pts += pp[:-1]
                        edge_ent = step.get(eref)
                        # the edge's pcurves on this face's surface (a seam has two): the
                        # surface on each is within half the declared uncertainty of the
                        # curve at the same parameter (`meshing-export.md` §6.4, "Pcurves")
                        gaps = None
                        for pref in geo.pcurves_of(edge_ent.args[3]):
                            try:
                                sref, c2 = geo.pcurve(pref)
                                if sref.n != face.args[2].n:
                                    continue
                                g = [dist(geo.eval_surface(surf, *geo.eval_pcurve(c2, t)), p) for t, p in zip(ts, pp)]
                                if geo.curve(edge_ent.args[3])[0] == "conic" and max(g) > 0.0:
                                    # a closed conic's range may start a period over: a
                                    # vertex at the period's end is at 0 or 2 pi
                                    for turn in (2 * math.pi, -2 * math.pi):
                                        g2 = [
                                            dist(geo.eval_surface(surf, *geo.eval_pcurve(c2, t + turn)), p)
                                            for t, p in zip(ts, pp)
                                        ]
                                        if max(g2) < max(g):
                                            g = g2
                            except (ValueError, ZeroDivisionError, OverflowError) as err:
                                add_problem(f"edge #{eref.n}: pcurve #{pref.n}: {err}")
                                continue
                            bar = 0.5 * (uncertainty if uncertainty is not None else vertex_tolerance(pp[0]))
                            if max(g) > bar:
                                add_problem(
                                    f"face #{face.n}: edge #{eref.n}'s pcurve #{pref.n} is {max(g):.3g} off "
                                    f"its curve, beyond half the uncertainty {bar:.3g}"
                                )
                            gaps = g if gaps is None else [min(x, y) for x, y in zip(gaps, g)]
                        # the vertices themselves must lie on the face's surface and on the curve
                        for vr in (edge_ent.args[1], edge_ent.args[2]):
                            vp = geo.vertex(vr)
                            vd = geo.surface_distance(surf, vp)
                            if vd > vertex_tolerance(vp) and surf[0] != "extrusion":
                                add_problem(
                                    f"face #{face.n}: vertex #{vr.n} is {vd:.3g} off its {surf[0]}"
                                )
                            ends = (pp[0], pp[-1])
                            if min(dist(vp, q) for q in ends) > vertex_tolerance(vp):
                                add_problem(f"edge #{eref.n}: vertex #{vr.n} is off the edge curve")
                        for i, p in enumerate(pp):
                            all_points.append(p)
                            scale = max(1.0, norm(p)) * 1e-6
                            bound = scale if surf[0] != "extrusion" else 1e-4 * max(1.0, norm(p))
                            # the surface on a pcurve is a point of the surface: within the
                            # bound of `p`, the projection would be too
                            if gaps is not None and gaps[i] <= bound:
                                continue
                            d = geo.surface_distance(surf, p)
                            if d > scale and surf[0] != "extrusion":
                                add_problem(
                                    f"face #{face.n}: edge #{eref.n} point {tuple(round(x, 6) for x in p)} "
                                    f"is {d:.3g} off its {surf[0]}"
                                )
                                break
                            if d > 1e-4 * max(1.0, norm(p)) and surf[0] == "extrusion":
                                add_problem(f"face #{face.n}: edge #{eref.n} off the extrusion by {d:.3g}")
                                break
                    loops_pts.append((bound.type if hasattr(bound, "type") else "", pts, step.get(bref).type))
                if surf[0] == "bspline_surface":
                    # the kernel writes only its fixed rational forms (gap 4): the
                    # ellipsoid's, the elliptic cone's and the elliptic torus's
                    d = surf[1]
                    form = (d["du"], d["dv"], len(d["net"]), len(d["net"][0]))
                    if form not in BSPLINE_FORMS:
                        add_problem(f"face #{face.n}: a B-spline surface of degrees and net {form}, not a kernel form")
                step_faces.append((face.n, surf[0], same))
                if surf[0] != "plane":
                    planar_only = False
                # orientation: the outer loop's vector area against the surface normals
                for _, pts, btype in loops_pts:
                    if btype != "FACE_OUTER_BOUND" or len(pts) < 3:
                        continue
                    va = (0.0, 0.0, 0.0)
                    o = pts[0]
                    for i in range(1, len(pts) - 1):
                        va = add(va, cross(sub(pts[i], o), sub(pts[i + 1], o)))
                    va = mul(va, 0.5)
                    perimeter = sum(dist(pts[i], pts[(i + 1) % len(pts)]) for i in range(len(pts)))
                    if norm(va) > 1e-6 * perimeter**2:
                        avg = (0.0, 0.0, 0.0)
                        for p in pts[:: max(1, len(pts) // 12)]:
                            try:
                                n = geo.surface_normal(surf, p)
                            except (ValueError, ZeroDivisionError):
                                continue
                            avg = add(avg, n)
                        if norm(avg) > 1e-9:
                            outward = avg if same else mul(avg, -1.0)
                            if dot(va, outward) <= 0:
                                add_problem(
                                    f"face #{face.n} ({surf[0]}): outward normal disagrees with its boundary loop"
                                )
                # planar volume contribution
                if surf[0] == "plane":
                    for _, pts, btype in loops_pts:
                        if len(pts) < 3:
                            continue
                        # signed tetrahedra to the origin; the loop orientation already carries
                        # the hole sign (inner loops run clockwise)
                        vol = 0.0
                        for i in range(len(pts)):
                            vol += dot(pts[0], cross(pts[i], pts[(i + 1) % len(pts)]))
                        total_volume += vol / 6.0
            # shell closure: each edge used twice, once per direction
            for en, uses in use.items():
                if len(uses) != 2 or uses[0] == uses[1]:
                    add_problem(f"shell #{shell.n}: edge #{en} used {uses}")

    # intersection curves: `.CURVE_3D.`, the two surfaces of the faces the edge joins, and
    # the B-spline within the fit tolerance of both at dense samples: 1e-9 of the part's
    # diagonal (its edges' extent), twice what the exporter fits to
    if all_points:
        lo = tuple(min(p[i] for p in all_points) for i in range(3))
        hi = tuple(max(p[i] for p in all_points) for i in range(3))
        fit_tolerance = 1e-9 * dist(lo, hi)
    else:
        fit_tolerance = 0.0
    for edge in step.of_type("EDGE_CURVE"):
        ic = step.get(edge.args[3])
        if ic.type != "INTERSECTION_CURVE":
            continue
        where = f"edge #{edge.n}: INTERSECTION_CURVE #{ic.n}"
        if ic.args[3] != "CURVE_3D":
            add_problem(f"{where}: master representation {ic.args[3]}, not CURVE_3D")
        # the associated geometry: the two faces' pcurves, or their bare surfaces
        assoc = [step.get(r).args[1] if step.get(r).type == "PCURVE" else r for r in ic.args[2]]
        try:
            pcs = [geo.pcurve(r)[1] if step.get(r).type == "PCURVE" else None for r in ic.args[2]]
        except ValueError as err:
            add_problem(f"{where}: {err}")
            continue
        if len(assoc) != 2 or assoc[0].n == assoc[1].n:
            add_problem(f"{where}: needs two distinct associated surfaces, has {assoc}")
            continue
        try:
            surfs = [geo.surface(r) for r in assoc]
        except ValueError as err:
            add_problem(f"{where}: associated geometry is not a surface: {err}")
            continue
        sides = sorted(edge_surfaces.get(edge.n, []))
        if sorted(r.n for r in assoc) != sides:
            add_problem(f"{where}: surfaces {[r.n for r in assoc]} are not its faces' {sides}")
        c3 = step.get(ic.args[1])
        if "B_SPLINE_CURVE_WITH_KNOTS" not in c3.types():
            add_problem(f"{where}: curve_3d #{c3.n} is {c3.type}, not a B-spline")
            continue
        deg, pts, knots = geo._bspline(c3)
        why = _knot_problem(deg, pts, knots)
        if why:
            add_problem(f"{where}: {why}")
            continue
        if uncertainty is None:
            add_problem("no UNCERTAINTY_MEASURE_WITH_UNIT for the intersection curves")
            continue
        spans = sorted(set(knots[deg : len(pts) + 1]))
        worst = 0.0
        worst_pc = 0.0
        for a, b in zip(spans, spans[1:]):
            for k in range(17):
                t = a + (b - a) * k / 16
                p = _de_boor(deg, pts, knots, t)
                for sf, c2 in zip(surfs, pcs):
                    # the surface on the pcurve bounds the distance from above: the
                    # projection only where that bound is not enough
                    g = dist(geo.eval_surface(sf, *geo.eval_pcurve(c2, t)), p) if c2 is not None else math.inf
                    worst_pc = max(worst_pc, g) if c2 is not None else worst_pc
                    worst = max(worst, g if g <= fit_tolerance else geo.surface_distance(sf, p))
        if worst > fit_tolerance:
            add_problem(f"{where}: the B-spline is {worst:.3g} off a surface, beyond {fit_tolerance:.3g}")
        if worst_pc > 0.5 * uncertainty:
            add_problem(f"{where}: a pcurve is {worst_pc:.3g} off the curve, beyond half the uncertainty")

    if kernel_faces is not None:
        if len(step_faces) != len(kernel_faces):
            add_problem(f"{len(step_faces)} STEP faces, the kernel has {len(kernel_faces)}")
        else:
            counts = {}
            for _, k, _ in step_faces:
                counts[k] = counts.get(k, 0) + 1
            for k, kind in (
                (("cylinder",), "cylinder"),
                (("cone",), "cone"),
                (("sphere",), "sphere"),
                (("torus",), "torus"),
                (tuple(BSPLINE_FORMS.values()), "bspline_surface"),
            ):
                want = sum(1 for f in kernel_faces if f["surface"] in k)
                k = " or ".join(k)
                if counts.get(kind, 0) < want:
                    add_problem(f"{counts.get(kind, 0)} {kind} faces in the file, the kernel has {want} {k}")
    if kernel_solids is not None and len(solids) != kernel_solids:
        add_problem(f"{len(solids)} solids in the file, the kernel has {kernel_solids}")
    if kernel_bounds is not None and all_points:
        lo, hi = kernel_bounds
        diag = dist(lo, hi)
        flo = tuple(min(p[i] for p in all_points) for i in range(3))
        fhi = tuple(max(p[i] for p in all_points) for i in range(3))
        for a, b in zip(lo + hi, flo + fhi):
            if abs(a - b) > 0.02 * diag:
                add_problem(f"bounding box differs: kernel {lo, hi}, file {flo, fhi}")
                break
    if kernel_volume is not None and planar_only and not has_void:
        if abs(total_volume - kernel_volume) > 1e-6 * max(abs(kernel_volume), 1e-300):
            add_problem(f"planar volume {total_volume} differs from the kernel's {kernel_volume}")
    return problems


# The rational B-spline forms the kernel writes (`nurbs::NurbsSurface::rational_form`):
# (u degree, v degree, rows, columns) -> the kernel's surface kind.
BSPLINE_FORMS = {
    (2, 2, 9, 5): "ellipsoid",
    (2, 1, 9, 2): "elliptic cone",
    (2, 2, 9, 9): "elliptic torus",
}


def check_text(text, **kw):
    return check(StepFile(text), **kw)
