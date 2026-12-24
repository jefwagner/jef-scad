"""One focused case per kernel cause fixed from the geometry grid (backlog G-1 to G-3).

Each case is the grid's minimal failing cell for that cause, built here outside the grid
(``tests/grid_cells.py`` stays the grid's own). It is checked the way the grid checks a
group (decision 7 of the 2026-12-15 geometry-grid goal), never with jef-scad's own
``volume()``: every op's result is exported to STEP and read back by OCP, valid, with the
kernel's solid count, and each op's estimate of vol(A n B) (the intersection itself,
A + B - union, A - (A - B), B - (B - A)) is held to the others within 1e-6 of the larger
operand's volume, 1e-5 when the file carries an ``INTERSECTION_CURVE``; to a closed form
too when there is one. A and B's volumes are closed forms.
"""

import math

import pytest

OCP = pytest.importorskip("OCP")

import jef_scad as js  # noqa: E402
from ocp_support import is_valid, read_step  # noqa: E402
from oracles import outline_area, revolve_volume  # noqa: E402

PI = math.pi
OBLIQUE = ((1.0, 2.0, 3.0), 0.7)  # the grid's "rotate" transform


def oblique(node):
    return node.rotate(*OBLIQUE)


def check_ops(a, b, va, vb, closed_form=None, tmp_path=None):
    """Run the four ops of A and B and hold their estimates of vol(A n B) together."""
    ops = {
        "intersection": lambda: js.intersection(a(), b()),
        "union": lambda: js.union(a(), b()),
        "a-b": lambda: js.difference(a(), b()),
        "b-a": lambda: js.difference(b(), a()),
    }
    scale = max(va, vb)
    est, bar = {}, {}
    for name, fn in ops.items():
        node = fn()
        solids = node.num_solids()
        if solids == 0:
            volume, ic = 0.0, False
        else:
            path = tmp_path / f"{name}.step"
            node.export_step(str(path))
            ic = "INTERSECTION_CURVE" in path.read_text()
            shape, ocp_solids, volume = read_step(path)
            assert is_valid(shape), f"{name}: OCP finds the shape invalid"
            assert ocp_solids == solids, f"{name}: OCP reads {ocp_solids} solids, the kernel {solids}"
        est[name] = {"intersection": volume, "union": va + vb - volume, "a-b": va - volume, "b-a": vb - volume}[name]
        bar[name] = (1e-5 if ic else 1e-6) * scale
    for name, e in est.items():
        if closed_form is not None:
            assert abs(e - closed_form) <= bar[name], f"{name}: {e} vs the closed form {closed_form}"
        for other, f in est.items():
            assert abs(e - f) <= max(bar[name], bar[other]), f"{name} ({e}) vs {other} ({f})"


def unit_box():
    return js.cuboid(1.0, 1.0, 1.0).translate(-0.5, -0.5, -0.5)


# ---------------------------------------------------------------- G-1, cause 1
#
# A plane perpendicular to a sphere's (or a cone's) axis cuts it in a circle whose
# in-plane direction was `n x axis`, with a fallback only for an exact zero. In a frame
# that isn't aligned with the axis the cross product is rounding noise, and normalized
# it pointed out of the plane: the circle missed the box's edges by ~5e-6, its ends
# didn't weld to the wall's sections, and the result was open
# (``box:sphere:*:overlap:rotate``).


def test_box_and_sphere_under_an_oblique_rotation(tmp_path):
    check_ops(
        lambda: oblique(unit_box()),
        lambda: oblique(js.sphere(0.5).translate(0.31, 0.23, 0.17)),
        1.0,
        4.0 / 3.0 * PI * 0.125,
        tmp_path=tmp_path,
    )


# ---------------------------------------------------------------- G-1, cause 2
#
# A flat face that contains an extrusion's direction meets its wall in rulings along
# that direction. The flat face went into the ruled-wall section as its own surface,
# and a box's side is itself a wall, swept along the box's height: its direction was
# taken for the rulings', so the section across it was empty and the cut missing
# (``box:ex-quad:*:cross:none``: a pillow lying across the box, its corner poking
# 0.01 past one side).


def pillow():
    """A square whose sides bulge out as quadratic Beziers (the grid's ``ex-quad``)."""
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


def test_box_and_a_quadratic_extrusion_lying_across_it(tmp_path):
    check_ops(
        unit_box,
        lambda: js.extrude(pillow(), 1.0).translate(0.0, 0.0, -0.5).rotate_x(PI / 2).translate(0.11, 0.07, 0.13),
        1.0,
        outline_area(pillow()),
        tmp_path=tmp_path,
    )


# ---------------------------------------------------------------- G-1, cause 3
#
# A flat face against an extrusion's wall: the cut is the profile's own curve, clipped
# where it leaves either face. The clip finds that point by point-in-face, which tests
# a curved boundary (a cylinder cap's rim) as a polygon, so the end sat up to the
# polygon's sagitta (~2e-4 here) off the rim, where the ruling of the same wall
# against the cylinder ends exactly: the two didn't weld and the result was open
# (``cylinder:ex-quad:*:overlap:none``). The ends are now refined onto the exact
# boundary edge, as for a conic.


def test_cylinder_and_a_quadratic_extrusion_overlapping(tmp_path):
    check_ops(
        lambda: js.cylinder(radius=0.5, height=1.0).translate(0.0, 0.0, -0.5),
        lambda: js.extrude(pillow(), 1.0).translate(0.0, 0.0, -0.5).translate(0.31, 0.23, 0.17),
        PI * 0.25,
        outline_area(pillow()),
        tmp_path=tmp_path,
    )


def polygon(*pts):
    p = js.Path2D().start_contour(*pts[0])
    for x, y in pts[1:]:
        p = p.line_to(x, y)
    return p.close().finish()


def unit_cone():
    return js.cone(radius=0.5, height=1.0).translate(0.0, 0.0, -0.5)


CONE_VOLUME = PI * 0.25 / 3.0
# the grid's revolved shapes: a tube, a puck and a frustum (with a bore)
TUBE = polygon((0.25, -0.5), (0.5, -0.5), (0.5, 0.5), (0.25, 0.5))
PUCK = polygon((0.0, -0.25), (0.5, -0.25), (0.5, 0.25), (0.0, 0.25))
FRUSTUM = polygon((0.15, -0.5), (0.5, -0.5), (0.25, 0.5), (0.15, 0.5))


def crossing(node):
    """The grid's ``cross`` placement: turned a quarter about x, then moved."""
    return node.rotate_x(PI / 2).translate(0.11, 0.07, 0.13)


# ---------------------------------------------------------------- G-3: a wall's own uv
#
# A flat face against an extrusion's wall: the cut's pcurve on the flat face was built in
# the plane's frame, in world units. A flat face that is itself a wall (a line extruded)
# has its own uv, the segment parameter and the height, which agree with the plane's only
# for a wall of unit length: on a pentagon's side the pcurve was off its curve, and left
# the face's domain (``ex-line:ex-quad:*:cross:scale``).

PENTAGON = polygon((-0.5, -0.4), (0.5, -0.5), (0.4, 0.3), (0.0, 0.5), (-0.45, 0.2))
SCALE = (1.0, 1.3, 0.7)


def test_pentagon_prism_and_a_crossing_quadratic_extrusion_scaled(tmp_path):
    det = SCALE[0] * SCALE[1] * SCALE[2]
    check_ops(
        lambda: js.extrude(PENTAGON, 1.0).translate(0.0, 0.0, -0.5).scale(*SCALE),
        lambda: crossing(js.extrude(pillow(), 1.0).translate(0.0, 0.0, -0.5)).scale(*SCALE),
        outline_area(PENTAGON) * det,
        outline_area(pillow()) * det,
        tmp_path=tmp_path,
    )


# ---------------------------------------------------------------- G-4: a cone's apex
#
# A face's domain is tested against a polygon through its pcurves, each sampled without
# its end. At a cone's apex the two seams meet in 3D but not in uv ((2*pi, 0) and (pi, 0)),
# so the polygon closed the gap with a chord and lost a wedge of the face next to the
# apex: a small loop of the section around the apex (a frustum's wall passing close to a
# cone's tip) was traced only in part, and STEP export found its pieces between two faces
# of one surface (``cone:rv-angled:*:cross:*``).


@pytest.mark.slow
def test_cone_tip_cut_off_by_a_crossing_frustum(tmp_path):
    check_ops(
        unit_cone,
        lambda: crossing(js.revolve(FRUSTUM)),
        CONE_VOLUME,
        revolve_volume(FRUSTUM),
        tmp_path=tmp_path,
    )


# ---------------------------------------------------------------- G-1: short pieces
#
# A piece of a section shorter than the sampling step, in a corner of a face pair (a
# cone's seam and a tube's cap, 0.015 apart; a cap's circle between the seam and the
# tube's bore, 0.003 long), was missed: numeric sections were seeded from a grid over one
# face, conic ones clipped on 720 samples. The ends of every piece are where a boundary
# edge of one face crosses the other surface; those crossings now seed the march, add
# samples to the clip, and are where a numeric branch's ends go (the polygon test left
# them up to its sagitta off).


def test_cone_and_an_overlapping_tube(tmp_path):
    check_ops(
        unit_cone,
        lambda: js.revolve(TUBE).translate(0.31, 0.23, 0.17),
        CONE_VOLUME,
        revolve_volume(TUBE),
        tmp_path=tmp_path,
    )


@pytest.mark.slow
def test_cone_and_a_crossing_puck(tmp_path):
    check_ops(
        unit_cone,
        lambda: crossing(js.revolve(PUCK)),
        CONE_VOLUME,
        revolve_volume(PUCK),
        tmp_path=tmp_path,
    )


def prism(profile):
    return js.extrude(profile, 1.0).translate(0.0, 0.0, -0.5)


# ---------------------------------------------------------------- G-2: a shallow crossing
#
# An edge crossing a plane was found by bisecting its distance widened by a tolerance
# band: the bisection stopped at the band's edge, which a shallow crossing moves along
# the edge by the band over the sine of the crossing angle. A pentagon's side meeting the
# end cap of a crossing stadium got a vertex 7e-10 off the exact line where the two
# planes meet, outside the validator's end tolerance for that line
# (``ex-line:ex-arc:*:cross:*``, "endpoints do not match its vertices").

STADIUM = (
    js.Path2D()
    .start_contour(-0.25, -0.3)
    .line_to(0.25, -0.3)
    .arc_to(0.25, 0.0, 0.3, -PI / 2, PI / 2)
    .line_to(-0.25, 0.3)
    .arc_to(-0.25, 0.0, 0.3, PI / 2, 3 * PI / 2)
    .close()
    .finish()
)


def test_pentagon_prism_and_a_crossing_stadium(tmp_path):
    check_ops(
        lambda: prism(PENTAGON),
        lambda: crossing(prism(STADIUM)),
        outline_area(PENTAGON),
        outline_area(STADIUM),
        tmp_path=tmp_path,
    )


# ---------------------------------------------------------------- G-1: a corner piece
#
# A flat face against a curved wall was clipped on 256 even samples of the profile, and
# the distance used to find where a boundary edge crosses another surface had no case for
# a curved wall: a crossing wavy wall cut 1e-4 past a pentagon's corner, and the piece of
# the section on the pentagon's side there (1e-4 long) was missed
# (``ex-line:ex-cubic:*:cross:*``, "open result"). The edges' crossings with a curved wall
# are now found too, and they add samples to the clip.

WAVY = (
    js.Path2D()
    .start_contour(-0.4, -0.4)
    .cubic_to(-0.1, -0.55, 0.1, -0.25, 0.4, -0.4)
    .cubic_to(0.55, -0.1, 0.25, 0.1, 0.4, 0.4)
    .cubic_to(0.1, 0.55, -0.1, 0.25, -0.4, 0.4)
    .cubic_to(-0.55, 0.1, -0.25, -0.1, -0.4, -0.4)
    .close()
    .finish()
)


def test_pentagon_prism_and_a_crossing_wavy_extrusion(tmp_path):
    check_ops(
        lambda: prism(PENTAGON),
        lambda: crossing(prism(WAVY)),
        outline_area(PENTAGON),
        outline_area(WAVY),
        tmp_path=tmp_path,
    )


# ---------------------------------------------------------------- the size of a section
#
# A numeric section was seeded and traced at a scale taken from the box around both
# faces, and a seed within 0.03 of that scale of a traced branch was taken as covered. A
# cylinder 100 long through a sphere set the scale to 100, the first loop "covered" the
# whole sphere and the second loop was never traced (backlog: "Sphere minus a long
# crossing cylinder"). The scale is now the box the faces share.


def long_rod(h):
    return js.cylinder(radius=0.4, height=h).rotate_y(PI / 2).translate(-h / 2, 0.3, 0.0)


@pytest.mark.slow
def test_sphere_and_a_long_crossing_cylinder(tmp_path):
    short = tmp_path / "short.step"
    js.intersection(js.sphere(1.0), long_rod(4.0)).export_step(str(short))
    _, _, lens = read_step(short)
    for h in (100.0, 1e4):
        sub = tmp_path / f"h{h:g}"
        sub.mkdir()
        check_ops(
            lambda: js.sphere(1.0),
            lambda h=h: long_rod(h),
            4.0 / 3.0 * PI,
            PI * 0.16 * h,
            closed_form=lens,
            tmp_path=sub,
        )
