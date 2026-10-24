import marimo

__generated_with = "0.25.1"
app = marimo.App(width="medium")


@app.cell
def _():
    import marimo as mo
    import jefscad as js
    from jefscad.viewers import Path2DViewer, MeshViewer

    return MeshViewer, Path2DViewer, js, mo


@app.cell
def _(Path2DViewer, js, mo):
    p = js.font_glyph("tests/data/DejaVuSans.ttf", "Q", target_size=20, margin=0.15)
    mo.ui.anywidget(Path2DViewer(p))
    return (p,)


@app.cell
def _(js, p):
    size = 20.0
    depth = 1.0
    engraving = js.extrude(p, depth).translate(size / 2, size / 2, size - depth)
    die = js.difference(js.cuboid(size, size, size), engraving)
    m = die.mesh()
    return (m,)


@app.cell
def _(MeshViewer, m, mo):
    mo.ui.anywidget(MeshViewer(m))
    return


@app.cell
def _():
    return


if __name__ == "__main__":
    app.run()
