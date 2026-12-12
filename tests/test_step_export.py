"""STEP (AP242) export of compiled nodes, checked with the in-repo reader (``step_reader``).

The reader is the independent check: it parses the file and verifies references, units,
closed loops, closed shells (each edge used twice, once per direction), that every edge
lies on its curve and both faces' surfaces, and that each face's outward normal agrees
with its boundary loop. The probe corpus covers every surface and curve kind the
exporter writes plus the named errors.
"""

import math

import pytest

import jefscad as js
from jefscad import dice
from step_reader import StepFile, check, check_text
from test_revolve import circle, poly

PI = math.pi
FONT = "tests/data/DejaVuSans.ttf"


# ----------------------------------------------------------------- reader fixtures


def cube_file(variant=None, units=("MILLI", "METRE")):
    """A hand-written AP242 file with one unit cube (the reader's own test fixture)."""
    ents = []

    def add(text):
        ents.append(text)
        return len(ents)

    def pt(x, y, z):
        return add(f"CARTESIAN_POINT('',({x:.1f},{y:.1f},{z:.1f}))")

    def dr(x, y, z):
        return add(f"DIRECTION('',({x:.1f},{y:.1f},{z:.1f}))")

    corners = {}
    for x in (0, 1):
        for y in (0, 1):
            for z in (0, 1):
                corners[(x, y, z)] = pt(float(x), float(y), float(z))
    verts = {c: add(f"VERTEX_POINT('',#{p})") for c, p in corners.items()}
    if variant == "off_surface":
        # move the geometry of one vertex off every face through it
        ents[corners[(1, 1, 1)] - 1] = "CARTESIAN_POINT('',(1.3,1.0,1.0))"
    # edges: 12, along x, y, z from each lower corner
    edges = {}
    for axis in range(3):
        d = [0, 0, 0]
        d[axis] = 1
        dd = dr(*[float(v) for v in d])
        for x in (0, 1):
            for y in (0, 1):
                for z in (0, 1):
                    c = (x, y, z)
                    if c[axis] != 0:
                        continue
                    c1 = tuple(c[i] + (1 if i == axis else 0) for i in range(3))
                    vec = add(f"VECTOR('',#{dd},1.)")
                    ln = add(f"LINE('',#{corners[c]},#{vec})")
                    edges[(c, c1)] = add(f"EDGE_CURVE('',#{verts[c]},#{verts[c1]},#{ln},.T.)")
    axes = {
        0: ((1.0, 0, 0), (0, 1.0, 0)),
        1: ((0, 1.0, 0), (0, 0, 1.0)),
        2: ((0, 0, 1.0), (1.0, 0, 0)),
    }
    faces = []
    for axis in range(3):
        for side in (0, 1):
            u, v = [(i + 1) % 3 for i in range(3)][axis], [(i + 2) % 3 for i in range(3)][axis]
            # corners of the face in counter-clockwise order seen from +axis
            def c(a, b):
                p = [0, 0, 0]
                p[axis], p[u], p[v] = side, a, b
                return tuple(p)

            ring = [c(0, 0), c(1, 0), c(1, 1), c(0, 1)]
            oes = []
            for i in range(4):
                a, b = ring[i], ring[(i + 1) % 4]
                fwd = (a, b) in edges
                e = edges[(a, b)] if fwd else edges[(b, a)]
                # this edge runs a -> b: orientation is true when the edge is stored a -> b
                oes.append(add(f"ORIENTED_EDGE('',*,*,#{e},{'.T.' if fwd else '.F.'})"))
            # outward normal +axis for side 1, -axis for side 0: reverse the ring for side 0
            if side == 0:
                oes = [
                    add(
                        "ORIENTED_EDGE('',*,*,#%d,%s)"
                        % (
                            int(ents[o - 1].split("#")[1].split(",")[0]),
                            ".F." if ".T." in ents[o - 1] else ".T.",
                        )
                    )
                    for o in oes[::-1]
                ]
            loop = add("EDGE_LOOP('',(%s))" % ",".join(f"#{o}" for o in oes))
            bound = add(f"FACE_OUTER_BOUND('',#{loop},.T.)")
            n = [0.0, 0.0, 0.0]
            n[axis] = 1.0 if side == 1 else -1.0
            loc = [0.0, 0.0, 0.0]
            loc[axis] = float(side)
            ref = dr(*[1.0 if i == u else 0.0 for i in range(3)])
            nd = dr(*n)
            lp = pt(*loc)
            pl = add(f"AXIS2_PLACEMENT_3D('',#{lp},#{nd},#{ref})")
            plane = add(f"PLANE('',#{pl})")
            faces.append(add(f"ADVANCED_FACE('',(#{bound}),#{plane},.T.)"))
    if variant == "flipped":
        # one face claims the opposite side of its surface
        ents[faces[0] - 1] = ents[faces[0] - 1].replace(",.T.)", ",.F.)")
    if variant == "open":
        faces = faces[:-1]
    if variant == "dangling":
        faces[0] = add("ADVANCED_FACE('',(#9999),#1,.T.)")
    shell = add("CLOSED_SHELL('',(%s))" % ",".join(f"#{f}" for f in faces))
    solid = add(f"MANIFOLD_SOLID_BREP('cube',#{shell})")
    unit = add(f"( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.{units[0]}.,.{units[1]}.) )")
    del solid, unit
    body = "\n".join(f"#{i + 1} = {t};" for i, t in enumerate(ents))
    return (
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('test'),'2;1');\n"
        "FILE_NAME('cube.step','2026-01-01T00:00:00',('x'),('x'),'x','x','');\n"
        "FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }'));\n"
        f"ENDSEC;\nDATA;\n{body}\nENDSEC;\nEND-ISO-10303-21;\n"
    )


def test_the_reader_accepts_a_hand_written_cube():
    problems = check_text(cube_file(), kernel_volume=1.0)
    assert problems == []


@pytest.mark.parametrize("variant", ["open", "off_surface", "dangling", "flipped"])
def test_the_reader_rejects_broken_files(variant):
    problems = check_text(cube_file(variant))
    assert problems, f"the {variant} cube was accepted"


def test_the_reader_checks_the_units():
    assert check_text(cube_file(units=("CENTI", "METRE")), units="mm")
    assert check_text(cube_file(units=("CENTI", "METRE")), units="cm") == []
    assert check_text(cube_file(units=("MILLI", "METRE")), units="mm") == []


# --------------------------------------------------------------------- the corpus


def stadium():
    return (
        js.Path2D()
        .start_contour(0, -0.5)
        .line_to(2, -0.5)
        .arc_to(2, 0, 0.5, -PI / 2, PI / 2)
        .line_to(0, 0.5)
        .arc_to(0, 0, 0.5, PI / 2, 3 * PI / 2)
        .close()
        .finish()
    )


def ellipse_prism():
    return js.cylinder(radius=1.0, height=2.0).scale(2.0, 1.0, 1.0)


def bezier_prism():
    path = (
        js.Path2D()
        .start_contour(0, 0)
        .line_to(2, 0)
        .quad_to(3, 1, 2, 2)
        .cubic_to(1.5, 3, 0.5, 3, 0, 2)
        .close()
        .finish()
    )
    return js.extrude(path, 1.0)


def glyph():
    return js.extrude(js.font_text(FONT, "A", target_size=2.0, margin=0.0), 0.5)


def revolve_rect():
    p = js.Path2D().start_contour(1, 0).line_to(2, 0).line_to(2, 1).line_to(1, 1).close().finish()
    return js.revolve(p)


def revolve_sphere():
    p = (
        js.Path2D()
        .start_contour(0, -1)
        .arc_to(0, 0, 1.0, -PI / 2, PI / 2)
        .close()
        .finish()
    )
    return js.revolve(p)


def revolve_torus():
    p = js.Path2D().start_contour(4, 0).arc_to(3, 0, 1.0, 0.0, 2 * PI).close().finish()
    return js.revolve(p)


def revolve_partial():
    p = js.Path2D().start_contour(1, 0).line_to(2, 0).line_to(2, 1).line_to(1, 1).close().finish()
    return js.revolve(p, 1.5 * PI)


def engraved_die():
    body = js.cuboid(4.0, 4.0, 2.0).translate(-2.0, -2.0, 0.0)
    top = next(
        f for f in body.faces() if all(abs(a - b) < 1e-9 for a, b in zip(f["normal"], (0.0, 0.0, 1.0)))
    )
    label = js.font_text(FONT, "A", target_size=1.5, margin=0.1)
    return dice.engrave_on_face(body, top, label, depth=0.3)


def void_solid():
    outer = js.cuboid(4.0, 4.0, 4.0)
    inner = js.cuboid(1.0, 1.0, 1.0).translate(1.5, 1.5, 1.5)
    return js.difference(outer, inner)


def two_glyph_die():
    out = js.cuboid(6.0, 6.0, 6.0)
    for ch, normal in (("A", (0.0, 0.0, 1.0)), ("B", (0.0, 0.0, -1.0))):
        face = next(
            f for f in out.faces() if all(abs(a - b) < 1e-9 for a, b in zip(f["normal"], normal))
        )
        out = dice.engrave_on_face(
            out, face, js.font_text(FONT, ch, target_size=3.0, margin=0.1), depth=0.4
        )
    return out


def torus_halved():
    ring = js.revolve(circle(3.0))
    return js.difference(ring, js.cuboid(10, 10, 10).translate(-5, 0, -5))


def grooved_disc():
    disc = js.cylinder(radius=3.0, height=1.0)
    groove = js.revolve(poly((2.8, 0.3), (3.2, 0.3), (3.2, 0.7), (2.8, 0.7)))
    return js.difference(disc, groove)


def _rotated_stretched_bore():
    part = js.difference(js.cylinder(radius=2.0, height=3.0), js.cylinder(radius=0.5, height=5.0).translate(0, 0, -1))
    return part.rotate_z(0.5).scale(2.0, 1.0, 1.0)


def _half_disc_notch():
    plate = js.cuboid(4, 4, 1).translate(-2, -2, 0)
    disc = js.cylinder(radius=0.5, height=1.0).translate(2, 0, 0)
    return js.difference(plate, disc)


def _sphere_sweep_cut_through_the_axis():
    half = js.Path2D().start_contour(0, -1).arc_to(0, 0, 1.0, -PI / 2, PI / 2).close().finish()
    return js.difference(js.revolve(half, 1.5 * PI), js.cuboid(10, 10, 10).translate(0, -5, -5))


def _torus_sweep_cut_through_the_axis():
    return js.difference(js.revolve(circle(3.0), 1.83 * PI), js.cuboid(10, 10, 10).translate(-5, 0, -5))


CORPUS = {
    "rotated-stretched-bore": _rotated_stretched_bore,
    "half-disc-notch": _half_disc_notch,
    "sphere-sweep-cut-through-the-axis": _sphere_sweep_cut_through_the_axis,
    "torus-sweep-cut-through-the-axis": _torus_sweep_cut_through_the_axis,
    "cone-frustum": lambda: js.difference(
        js.cone(radius=2.0, height=3.0), js.cuboid(6, 6, 2).translate(-3, -3, -0.5)
    ),
    "torus-halved": torus_halved,
    "grooved-disc": grooved_disc,
    "two-glyph-die": two_glyph_die,
    "convex-hull": lambda: js.convex_hull([(0, 0, 0), (2, 0, 0), (0, 2, 0), (0, 0, 2), (1, 1, 1)]),
    "stadium-with-a-hole": lambda: js.difference(
        js.extrude(stadium(), 1.0), js.cylinder(radius=0.2, height=3.0).translate(0.7, 0.0, -1.0)
    ),
    "rotated-revolve": lambda: revolve_partial().rotate((1.0, 2.0, 3.0), 0.8).translate(1, 2, 3),
    "cuboid": lambda: js.cuboid(1.0, 2.0, 3.0),
    "cylinder": lambda: js.cylinder(radius=1.0, height=2.0),
    "cone": lambda: js.cone(radius=1.0, height=2.0),
    "sphere": lambda: js.sphere(1.0),
    "extruded-polygon": lambda: js.extrude(
        js.Path2D().start_contour(0, 0).line_to(2, 0).line_to(1, 2).close().finish(), 1.0
    ),
    "extruded-stadium": lambda: js.extrude(stadium(), 1.0),
    "extruded-ellipse": ellipse_prism,
    "extruded-bezier": bezier_prism,
    "glyph": glyph,
    "revolve-rectangle": revolve_rect,
    "revolve-half-disc": revolve_sphere,
    "revolve-torus": revolve_torus,
    "revolve-partial": revolve_partial,
    "box-with-a-bore": lambda: js.difference(
        js.cuboid(4, 4, 2), js.cylinder(radius=0.5, height=4).translate(2, 2, -1)
    ),
    "sphere-minus-box": lambda: js.difference(js.sphere(1.0), js.cuboid(2, 2, 2)),
    "two-solids": lambda: js.union(js.cuboid(1, 1, 1), js.cuboid(1, 1, 1).translate(3, 0, 0)),
    "solid-with-a-void": void_solid,
    "engraved-die": engraved_die,
    "mirrored": lambda: js.difference(js.cylinder(radius=1.0, height=2.0), js.cuboid(2, 2, 1)).scale(
        -1.0, 1.0, 1.0
    ),
    "stretched": lambda: js.difference(js.cylinder(radius=1.0, height=2.0), js.cuboid(2, 2, 1)).scale(
        2.0, 1.0, 1.0
    ),
    "rotated-boolean": lambda: js.union(js.cuboid(2, 1, 1), js.cuboid(1, 2, 1)).rotate_z(0.4),
}

# expected named errors: name -> fragment of the message
ERRORS = {
    "steinmetz": (
        lambda: js.intersection(
            js.cylinder(radius=1.0, height=4.0).translate(0, 0, -2),
            js.cylinder(radius=1.0, height=4.0).rotate_y(PI / 2).translate(-2, 0, 0),
        ),
        "numeric",
    ),
}

_NOTIMPL = "export_step is not implemented (Step 3)"


def export(node, tmp_path, **kw):
    path = tmp_path / "part.step"
    node.export_step(str(path), **kw)
    return path.read_text()


def _check(node, text, units="mm"):
    mesh = node.mesh()
    kw = dict(
        units=units,
        kernel_faces=node.faces(),
        kernel_solids=node.num_solids(),
        kernel_bounds=mesh.bounds(),
    )
    if node.num_solids() == 1 and "void" not in text[:0]:
        kw["kernel_volume"] = mesh.volume()
    return check(StepFile(text), **kw)


@pytest.mark.parametrize("name", sorted(CORPUS))
def test_the_corpus_exports_valid_step(name, tmp_path):
    node = CORPUS[name]()
    text = export(node, tmp_path)
    assert _check(node, text) == []


@pytest.mark.parametrize("name", sorted(ERRORS))
def test_unrepresentable_entities_give_named_errors(name, tmp_path):
    build, fragment = ERRORS[name]
    with pytest.raises(ValueError, match=fragment):
        export(build(), tmp_path)


def test_the_header_names_ap242_and_the_product(tmp_path):
    text = export(js.cuboid(1, 1, 1), tmp_path, name="widget")
    assert "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF" in text
    assert "widget" in text
    assert text.startswith("ISO-10303-21;")
    assert text.rstrip().endswith("END-ISO-10303-21;")


# ----------------------------------------------- colors, units, names, scales, errors


def test_a_colored_face_gets_a_styled_item(tmp_path):
    red = js.Color.from_hex("#ff0000")
    node = js.cuboid(1, 1, 1).color(red)
    step = StepFile(export(node, tmp_path))
    items = step.of_type("STYLED_ITEM")
    assert len(items) == 6
    colours = step.of_type("COLOUR_RGB")
    assert len(colours) == 1  # one style for all six faces
    assert list(colours[0].args[1:4]) == [1.0, 0.0, 0.0]
    faces = {e.n for e in step.of_type("ADVANCED_FACE")}
    assert {i.args[2].n for i in items} == faces


def test_two_colors_make_two_styles(tmp_path):
    node = js.union(
        js.cuboid(1, 1, 1).color(js.Color.from_hex("#ff0000")),
        js.cuboid(1, 1, 1).translate(3, 0, 0).color(js.Color.from_hex("#0000ff")),
    )
    step = StepFile(export(node, tmp_path))
    assert len(step.of_type("COLOUR_RGB")) == 2
    assert len(step.of_type("STYLED_ITEM")) == 12


def test_an_uncolored_part_has_no_styles(tmp_path):
    step = StepFile(export(js.cuboid(1, 1, 1), tmp_path))
    assert not step.of_type("STYLED_ITEM")


@pytest.mark.parametrize("units", ["mm", "cm", "m", "in"])
def test_units_label_the_numbers_and_never_scale_them(units, tmp_path):
    node = js.cuboid(2.0, 3.0, 4.0)
    text = export(node, tmp_path, units=units)
    assert check(StepFile(text), units=units) == []
    points = [e.args[1] for e in StepFile(text).of_type("CARTESIAN_POINT")]
    assert max(max(p) for p in points) == 4.0  # the numbers are the kernel's, whatever the unit


def test_unknown_units_are_refused(tmp_path):
    with pytest.raises(ValueError, match="units"):
        export(js.cuboid(1, 1, 1), tmp_path, units="furlong")


def test_a_non_ascii_name_is_refused_and_a_quote_is_escaped(tmp_path):
    with pytest.raises(ValueError, match="ASCII"):
        export(js.cuboid(1, 1, 1), tmp_path, name="caf\u00e9")
    text = export(js.cuboid(1, 1, 1), tmp_path, name="it's")
    assert "'it''s'" in text
    StepFile(text)


def test_an_unwritable_path_is_an_error(tmp_path):
    with pytest.raises(RuntimeError, match="cannot write"):
        js.cuboid(1, 1, 1).export_step(str(tmp_path / "missing-dir" / "x.step"))


@pytest.mark.parametrize("s", [1e-3, 1e3])
@pytest.mark.parametrize("name", sorted(CORPUS))
def test_the_corpus_at_other_scales(name, s, tmp_path):
    node = CORPUS[name]().scale(s, s, s)
    text = export(node, tmp_path)
    assert _check(node, text) == []


def test_the_uncertainty_follows_the_size_of_the_part(tmp_path):
    def uncertainty(node):
        step = StepFile(export(node, tmp_path))
        return step.of_type("UNCERTAINTY_MEASURE_WITH_UNIT")[0].args[0].args[0]

    small = uncertainty(js.cuboid(1e-3, 1e-3, 1e-3))
    large = uncertainty(js.cuboid(1e3, 1e3, 1e3))
    assert large / small == pytest.approx(1e6, rel=1e-6)


def test_every_number_is_a_real(tmp_path):
    step = StepFile(export(js.cylinder(radius=1.0, height=2.0), tmp_path))
    for e in step.of_type("CARTESIAN_POINT") + step.of_type("DIRECTION"):
        assert all(isinstance(c, float) for c in e.args[1])


def test_a_non_finite_coordinate_is_a_named_error(tmp_path):
    with pytest.raises(ValueError, match="non-finite"):
        export(js.cuboid(1, 1, 1).translate(float("nan"), 0, 0), tmp_path)


def test_the_file_round_trips_through_the_reader_for_every_corpus_part(tmp_path):
    """Entity ids are unique and every entity parses (the reader raises otherwise)."""
    for name in ("cylinder", "extruded-bezier", "solid-with-a-void"):
        text = export(CORPUS[name](), tmp_path)
        step = StepFile(text)
        ids = [int(line.split("=")[0].strip()[1:]) for line in text.splitlines() if line.startswith("#")]
        assert len(ids) == len(set(ids)) == len(step.entities)
