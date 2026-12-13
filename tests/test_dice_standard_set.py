"""A standard dice set, engraved: what holds today and the confirmed gaps.

From the evaluation in ``notes/state-2026-12.md``, item 2 (probe:
``notes/probes-2026-12/dice_probe.py``). Single-glyph dice (d4, d6, d8, d10)
engrave into closed, consistently oriented single solids with the expected
volume, on a regular and an oblique (sheared) blank, at the auto-fit size and a
small explicit size, in any order. Multi-digit labels are the confirmed gaps,
marked ``xfail(strict=True)`` so a fix shows up as a failure to unmark.
"""

import math
import warnings

import pytest

import jefscad as js
from jefscad import dice

FONT = "tests/data/DejaVuSans.ttf"
PHI = (1 + 5**0.5) / 2
REPORT = "notes/state-2026-12.md, item 2"


def _signs(*axes):
    out = [()]
    for vals in axes:
        out = [p + (v,) for p in out for v in vals]
    return out


def _trapezohedron(n=5, h=0.1):
    """A pentagonal trapezohedron (d10) whose kites are exactly planar."""
    up = [(math.cos(2 * math.pi * k / n), math.sin(2 * math.pi * k / n), h) for k in range(n)]
    lo = [
        (math.cos(2 * math.pi * (k + 0.5) / n), math.sin(2 * math.pi * (k + 0.5) / n), -h)
        for k in range(n)
    ]

    def off_plane(apex):
        a, u0, u1, l0 = (0.0, 0.0, apex), up[0], up[1], lo[0]
        e1 = [u0[i] - a[i] for i in range(3)]
        e2 = [u1[i] - a[i] for i in range(3)]
        nrm = (
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        )
        return sum(nrm[i] * (l0[i] - a[i]) for i in range(3))

    a, b = h + 1e-6, 50.0
    fa = off_plane(a)
    for _ in range(200):
        mid = 0.5 * (a + b)
        if (off_plane(mid) > 0) == (fa > 0):
            a, fa = mid, off_plane(mid)
        else:
            b = mid
    apex = 0.5 * (a + b)
    return up + lo + [(0.0, 0.0, apex), (0.0, 0.0, -apex)]


VERTS = {
    "d4": [(1, 1, 1), (1, -1, -1), (-1, 1, -1), (-1, -1, 1)],
    "d6": _signs((-1, 1), (-1, 1), (-1, 1)),
    "d8": [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)],
    "d10": _trapezohedron(),
    "d12": _signs((-1, 1), (-1, 1), (-1, 1))
    + [(0, y / PHI, z * PHI) for y, z in _signs((-1, 1), (-1, 1))]
    + [(x / PHI, y * PHI, 0) for x, y in _signs((-1, 1), (-1, 1))]
    + [(x * PHI, 0, z / PHI) for x, z in _signs((-1, 1), (-1, 1))],
    "d20": [(0, y, z * PHI) for y, z in _signs((-1, 1), (-1, 1))]
    + [(x, y * PHI, 0) for x, y in _signs((-1, 1), (-1, 1))]
    + [(x * PHI, 0, z) for x, z in _signs((-1, 1), (-1, 1))],
}
VERTS["d100"] = VERTS["d10"]


def _label(n):
    s = str(n)
    return s + "." if s in ("6", "9") else s


LABELS = {
    "d4": [_label(i) for i in range(1, 5)],
    "d6": [_label(i) for i in range(1, 7)],
    "d8": [_label(i) for i in range(1, 9)],
    "d10": [_label(i) for i in range(0, 10)],
    "d12": [_label(i) for i in range(1, 13)],
    "d20": [_label(i) for i in range(1, 21)],
    "d100": [f"{10 * i:02d}" for i in range(10)],
}


def _oblique(p):
    """A fixed shear, then a rotation about (1, 2, 3) by 0.6 rad."""
    x, y, z = p
    x, y = x + 0.35 * y + 0.2 * z, y + 0.25 * z
    ax = (1 / 14**0.5, 2 / 14**0.5, 3 / 14**0.5)
    c, s = math.cos(0.6), math.sin(0.6)
    dot = ax[0] * x + ax[1] * y + ax[2] * z
    cr = (ax[1] * z - ax[2] * y, ax[2] * x - ax[0] * z, ax[0] * y - ax[1] * x)
    return tuple((x, y, z)[i] * c + cr[i] * s + ax[i] * dot * (1 - c) for i in range(3))


def _die(name, oblique):
    """(blank, faces, labels, depth): depth is 4% of the inradius."""
    pts = [tuple(float(v) for v in p) for p in VERTS[name]]
    if oblique:
        pts = [_oblique(p) for p in pts]
    node = js.convex_hull(pts)
    faces = node.faces()
    labels = LABELS[name]
    assert len(faces) == len(labels)
    c = tuple(sum(p[i] for p in pts) / len(pts) for i in range(3))
    inradius = min(sum(f["normal"][i] * (f["center"][i] - c[i]) for i in range(3)) for f in faces)
    return node, faces, labels, 0.04 * inradius


def _fitted(face, text, size):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        return dice._fitted_face_text(face, FONT, text, size, 0.15, 0.0, (0.0, 0.0, 1.0))


def _auto_size(face, text):
    frame = dice.face_frame(face)
    lo, hi = dice.face_outline(face, frame).bounds()
    target = min(hi[0] - lo[0], hi[1] - lo[1])
    fit = dice._text_fit(frame, FONT, text)
    return min(target, fit) if fit is not None else target


def _sizes(faces, labels, small):
    if not small:
        return None
    return {i: 0.4 * _auto_size(faces[i], text) for i, text in enumerate(labels)}


def _expected(node, faces, labels, depth, sizes):
    removed = sum(
        _fitted(faces[i], text, None if sizes is None else sizes[i])[1].area()
        for i, text in enumerate(labels)
    )
    return node.mesh().volume() - removed * depth


def _engrave(name, oblique, small):
    node, faces, labels, depth = _die(name, oblique)
    sizes = _sizes(faces, labels, small)
    result = dice.engrave_labels(node, dict(enumerate(labels)), FONT, depth=depth, size=sizes)
    return result, _expected(node, faces, labels, depth, sizes)


def _check(result, expected):
    mesh = result.mesh()
    assert mesh.is_watertight()
    assert mesh.is_manifold()
    assert result.num_solids() == 1
    assert mesh.signed_volume() > 0
    assert mesh.volume() == pytest.approx(expected, rel=0.01)


def _cases():
    out = []
    for name in ("d4", "d6", "d8", "d10"):
        for oblique in (False, True):
            for small in (False, True):
                ident = f"{name}-{'oblique' if oblique else 'regular'}-{'small' if small else 'auto'}"
                out.append(pytest.param(name, oblique, small, id=ident))
    return out


@pytest.mark.parametrize("name,oblique,small", _cases())
def test_single_glyph_die_engraves(name, oblique, small):
    _check(*_engrave(name, oblique, small))


def test_engraving_order_does_not_matter():
    """Glyph by glyph, forwards and reversed, on the oblique d8: the same solid."""
    node, faces, labels, depth = _die("d8", True)
    tools = []
    for i, text in enumerate(labels):
        frame, path = _fitted(faces[i], text, None)
        tools += dice._extrude_parts_on_face(path, frame, depth, 0.001 * depth)
    expected = _expected(node, faces, labels, depth, None)
    volumes = []
    for order in (tools, tools[::-1]):
        result = node
        for tool in order:
            result = js.difference(result, tool)
        _check(result, expected)
        volumes.append(result.mesh().volume())
    assert volumes[0] == pytest.approx(volumes[1], rel=1e-9)


# ------------------------------------------------------------ confirmed gaps

_PARALLEL = (
    f"boolean between parallel extrusions with curved walls is missing ({REPORT}): "
    "the union of two glyph tools that never touch fails"
)
_NESTING = (
    f"a repeated glyph is nested as a hole at small sizes ({REPORT}): "
    "'contour 1 winding does not match nesting'"
)


@pytest.mark.xfail(strict=True, raises=ValueError, reason=_NESTING)
def test_d20_regular_engraves():
    _check(*_engrave("d20", False, False))


@pytest.mark.xfail(strict=True, raises=ValueError, reason=_PARALLEL)
def test_d100_regular_engraves():
    _check(*_engrave("d100", False, False))


@pytest.mark.xfail(strict=True, raises=ValueError, reason=_PARALLEL)
def test_d12_oblique_engraves():
    _check(*_engrave("d12", True, False))


@pytest.mark.xfail(strict=True, raises=ValueError, reason=_PARALLEL)
def test_union_of_the_glyph_tools_of_a_two_digit_label():
    """d100 face 6, "60": each glyph's tool cuts the die alone; their union fails."""
    node, faces, labels, depth = _die("d100", False)
    frame, path = _fitted(faces[6], labels[6], None)
    tools = dice._extrude_parts_on_face(path, frame, depth, 0.001 * depth)
    assert len(tools) == 2
    mesh = js.union(*tools).mesh()
    assert mesh.is_watertight() and mesh.is_manifold()


@pytest.mark.xfail(strict=True, reason=_NESTING)
def test_repeated_glyph_splits_into_two_components():
    path = js.font_text(FONT, "11", target_size=0.3, margin=0.15)
    assert len(path.components()) == 2
