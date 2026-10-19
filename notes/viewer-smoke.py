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
    p = js.font_glyph("tests/data/DejaVuSans.ttf", "Q", target_size=20, margin=0.25)
    mo.ui.anywidget(Path2DViewer(p))
    return (p,)


@app.cell
def _(js, p):
    depth = 3.0
    eng = js.extrude(p, depth).translate(0,0,-depth).translate(0,0,10)
    m = js.difference(js.cuboid(20,20,20), eng).mesh()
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
