import marimo

__generated_with = "0.25.1"
app = marimo.App(width="medium")


@app.cell
def _():
    import ast

    import marimo as mo

    import jefscad as js
    from jefscad import dice
    from jefscad.viewers import MeshViewer, Path2DViewer

    return MeshViewer, Path2DViewer, ast, dice, js, mo


@app.cell
def _(mo):
    points_input = mo.ui.text_area(
        value="""0, 0, 0
20, 0, 0
3, 18, 0
2, 1, 20
23, 18, 0
22, 1, 20
5, 19, 20
25, 19, 20""",
        label="Convex hull points (one x, y, z per line)",
        rows=10,
        full_width=True,
    )
    labels_input = mo.ui.text_area(
        value='{0: "1", 1: "2", 2: "3", 3: "4", 4: "5", 5: "6"}',
        label="Face labels: zero-based face index -> string or list of strings",
        rows=5,
        full_width=True,
    )
    font_input = mo.ui.text(
        value="tests/data/DejaVuSans.ttf",
        label="TrueType font path",
        full_width=True,
    )
    return font_input, labels_input, points_input


@app.cell
def _(js, mo, points_input):
    def parse_points(text):
        points = []
        for line_number, line in enumerate(text.splitlines(), start=1):
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            parts = [part for part in line.replace(",", " ").split() if part]
            if len(parts) != 3:
                raise ValueError(f"line {line_number}: expected 3 coordinates")
            points.append(tuple(float(part) for part in parts))
        if len(points) < 4:
            raise ValueError("need at least 4 points")
        return points

    try:
        points = parse_points(points_input.value)
        blank = js.convex_hull(points)
        blank_faces = blank.faces()
        blank_mesh = blank.mesh()
        if not blank_mesh.is_watertight() or not blank_mesh.is_manifold():
            raise ValueError("convex hull did not produce a watertight manifold")
    except Exception as error:
        mo.stop(True, mo.md(f"**Could not build the polytope:** `{error}`"))

    face_rows = [
        "| face | surface | center | outward normal |",
        "| ---: | :--- | :--- | :--- |",
    ]
    for face in blank_faces:
        center = ", ".join(f"{value:.2f}" for value in face["center"])
        normal = ", ".join(f"{value:.2f}" for value in face["normal"])
        face_rows.append(
            f"| {face['index']} | {face['surface']} | ({center}) | ({normal}) |"
        )

    mo.vstack(
        [
            mo.md("## 1. Convex-hull die blank"),
            mo.md(
                f"{len(points)} input points -> **{len(blank_faces)} faces**, "
                f"volume **{blank_mesh.volume():.3f}** mm³. "
                "Use the face table to choose label indices."
            ),
            mo.md("\n".join(face_rows)),
        ]
    )
    return blank, blank_faces, blank_mesh, points


@app.cell
def _(MeshViewer, blank_mesh, mo):
    mo.vstack(
        [
            mo.md("### Blank polytope"),
            mo.ui.anywidget(MeshViewer(blank_mesh, width=760, height=520)),
        ]
    )
    return


@app.cell
def _(blank_faces, mo):
    options = {f"face {face['index']}": face["index"] for face in blank_faces}
    preview_face = mo.ui.dropdown(
        options=options,
        value=next(iter(options)),
        label="Preview face",
    )
    preview_text = mo.ui.text(value="6.", label="Preview text")
    depth = mo.ui.slider(
        start=0.1,
        stop=2.0,
        step=0.05,
        value=0.75,
        label="Engraving depth (mm)",
        show_value=True,
    )
    margin = mo.ui.slider(
        start=0.05,
        stop=0.30,
        step=0.01,
        value=0.15,
        label="Text margin fraction",
        show_value=True,
    )
    return depth, margin, preview_face, preview_text


@app.cell
def _(Path2DViewer, blank, dice, font_input, margin, mo, preview_face, preview_text):
    try:
        preview = dice.face_preview(
            blank,
            int(preview_face.value),
            preview_text.value,
            font_input.value,
            margin=margin.value,
        )
    except Exception as error:
        mo.stop(True, mo.md(f"**Could not build the preview:** `{error}`"))

    mo.vstack(
        [
            mo.md(
                "## 2. Face preview\n\n"
                "The face outline and glyph share the same local x-y frame. "
                "The glyph is centered on the face and uses local +y as up."
            ),
            mo.ui.anywidget(Path2DViewer(preview, width=700, height=460)),
        ]
    )
    return


@app.cell
def _(ast, blank, depth, dice, font_input, labels_input, margin, mo):
    try:
        labels = ast.literal_eval(labels_input.value)
        if not isinstance(labels, dict):
            raise ValueError("labels must be a Python dict")
        die = dice.engrave_labels(
            blank,
            labels,
            font_input.value,
            depth=depth.value,
            margin=margin.value,
        )
        die_mesh = die.mesh()
        if not die_mesh.is_watertight() or not die_mesh.is_manifold():
            raise ValueError("result is not a watertight manifold")
    except Exception as error:
        mo.stop(True, mo.md(f"**Could not engrave the die:** `{error}`"))

    mo.vstack(
        [
            mo.md("## 3. Engraved die"),
            mo.md(
                f"labels on **{len(labels)}** faces, "
                f"solids={die.num_solids()}, "
                f"triangles={len(die_mesh.triangles)}, "
                f"watertight={die_mesh.is_watertight()}, "
                f"manifold={die_mesh.is_manifold()}, "
                f"volume={die_mesh.volume():.3f} mm³"
            ),
        ]
    )
    return die, die_mesh, labels


@app.cell
def _(MeshViewer, die_mesh, mo):
    mo.ui.anywidget(MeshViewer(die_mesh, width=800, height=560))
    return


@app.cell
def _(mo):
    stl_path = mo.ui.text(
        value="/tmp/dice-polytope.stl",
        label="STL output path",
        full_width=True,
    )
    export_button = mo.ui.button(label="Export STL")
    mo.hstack([stl_path, export_button])
    return export_button, stl_path


@app.cell
def _(die, export_button, mo, stl_path):
    if export_button.value:
        die.export_stl(stl_path.value, binary=True)
        export_status = mo.md(f"Wrote `{stl_path.value}`")
    else:
        export_status = mo.md("Click **Export STL** to write the current engraved die.")
    export_status
    return


if __name__ == "__main__":
    app.run()
