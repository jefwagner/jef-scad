"""Closed-form volume and area oracles shared by the OCP read-back tests and the grid.

Never jef-scad's own ``volume()`` or ``Path2D.area``: every value here is computed from a
path's own segments (lines, arcs and Bezier curves), exactly.
"""

import math

# ------------------------------------------------------------- exact outline areas

# Gauss-Legendre, 5 points: exact for polynomials up to degree 9 (a cubic Bezier's
# x y' - y x' has degree 5)
_GL = [
    (0.0, 128.0 / 225.0),
    (-math.sqrt(5.0 - 2.0 * math.sqrt(10.0 / 7.0)) / 3.0, (322.0 + 13.0 * math.sqrt(70.0)) / 900.0),
    (math.sqrt(5.0 - 2.0 * math.sqrt(10.0 / 7.0)) / 3.0, (322.0 + 13.0 * math.sqrt(70.0)) / 900.0),
    (-math.sqrt(5.0 + 2.0 * math.sqrt(10.0 / 7.0)) / 3.0, (322.0 - 13.0 * math.sqrt(70.0)) / 900.0),
    (math.sqrt(5.0 + 2.0 * math.sqrt(10.0 / 7.0)) / 3.0, (322.0 - 13.0 * math.sqrt(70.0)) / 900.0),
]


def _bezier_green(pts):
    """The integral of (x dy - y dx) / 2 along a Bezier curve, exact by quadrature."""
    n = len(pts) - 1

    def at(t, ps):
        ps = list(ps)
        while len(ps) > 1:
            ps = [((1 - t) * a[0] + t * b[0], (1 - t) * a[1] + t * b[1]) for a, b in zip(ps, ps[1:])]
        return ps[0]

    deriv = [(n * (b[0] - a[0]), n * (b[1] - a[1])) for a, b in zip(pts, pts[1:])]
    total = 0.0
    for x, w in _GL:
        t = 0.5 * (x + 1.0)
        p = at(t, pts)
        d = at(t, deriv)
        total += 0.5 * w * (p[0] * d[1] - p[1] * d[0])
    return 0.5 * total


def _segment_green(s):
    if s["type"] == "line":
        return _bezier_green([s["p0"], s["p1"]])
    if s["type"] == "quad":
        return _bezier_green([s["p0"], s["p1"], s["p2"]])
    if s["type"] == "cubic":
        return _bezier_green([s["p0"], s["p1"], s["p2"], s["p3"]])
    if s["type"] == "arc":
        (cx, cy), r, t0, t1 = s["center"], s["radius"], s["t0"], s["t1"]
        return 0.5 * (
            r * r * (t1 - t0) + cx * r * (math.sin(t1) - math.sin(t0)) - cy * r * (math.cos(t1) - math.cos(t0))
        )
    raise ValueError(f"no exact area for a {s['type']} segment")


def outline_area(path):
    """The area enclosed by a closed Path2D (holes subtracted), by Green's theorem."""
    total = sum(_segment_green(s) for c in path.to_payload()["contours"] for s in c["segments"])
    return abs(total)


def _bezier_revolve(pts):
    """The integral of r^2 dz along a Bezier curve in (r, z), exact by quadrature."""
    n = len(pts) - 1

    def at(t, ps):
        ps = list(ps)
        while len(ps) > 1:
            ps = [((1 - t) * a[0] + t * b[0], (1 - t) * a[1] + t * b[1]) for a, b in zip(ps, ps[1:])]
        return ps[0]

    deriv = [(n * (b[0] - a[0]), n * (b[1] - a[1])) for a, b in zip(pts, pts[1:])]
    total = 0.0
    # r^2 z' has degree at most 3n - 1 = 8 for a cubic: the 5-point rule is exact
    for x, w in _GL:
        t = 0.5 * (x + 1.0)
        p = at(t, pts)
        d = at(t, deriv)
        total += w * p[0] * p[0] * d[1]
    return 0.5 * total


def _segment_revolve(s):
    if s["type"] == "line":
        return _bezier_revolve([s["p0"], s["p1"]])
    if s["type"] == "quad":
        return _bezier_revolve([s["p0"], s["p1"], s["p2"]])
    if s["type"] == "cubic":
        return _bezier_revolve([s["p0"], s["p1"], s["p2"], s["p3"]])
    if s["type"] == "arc":
        # r = cx + R cos t, dz = R cos t dt
        (cx, _cy), r, t0, t1 = s["center"], s["radius"], s["t0"], s["t1"]

        def f(t):
            c2 = 0.5 * t + 0.25 * math.sin(2.0 * t)
            c3 = math.sin(t) - math.sin(t) ** 3 / 3.0
            return r * (cx * cx * math.sin(t) + 2.0 * cx * r * c2 + r * r * c3)

        return f(t1) - f(t0)
    raise ValueError(f"no exact volume of revolution for a {s['type']} segment")


def revolve_volume(path, angle=2.0 * math.pi):
    """The volume swept by a closed Path2D drawn as (r, z), r >= 0, turned by `angle`
    about z: by Pappus and Green's theorem, angle / 2 times the contour integral of r^2 dz."""
    total = sum(_segment_revolve(s) for c in path.to_payload()["contours"] for s in c["segments"])
    return abs(0.5 * angle * total)
