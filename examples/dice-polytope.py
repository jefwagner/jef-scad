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

    return MeshViewer, Path2DViewer, dice, js, mo


@app.cell
def _(js):
    points = [
        (0,0,-10),
        (10,0,0),
        (-10,0,0),
        (0,10,0),
        (0,-10,0),
        (0,0,10),
    ]
    octohedron = js.convex_hull(points)
    octohedron_mesh = octohedron.mesh()
    return octohedron, octohedron_mesh


@app.cell
def _(MeshViewer, mo, octohedron_mesh):
    mo.ui.anywidget(MeshViewer(octohedron_mesh))
    return


@app.cell
def _():
    my_font = "tests/data/DejaVuSans.ttf"
    my_labels = {0:"1",1:"5",2:"3",3:"7",4:"2",5:"6",6:"4",7:"8"}
    return my_font, my_labels


@app.cell
def _(Path2DViewer, dice, mo, my_font, my_labels, octohedron):
    mo.vstack([
        mo.ui.anywidget(Path2DViewer(dice.face_preview(octohedron, index, number, my_font, size=8))) for index, number in my_labels.items()
            ])
    return


@app.cell
def _(dice, my_font, my_labels, octohedron):
    d8 = dice.engrave_labels(octohedron, my_labels, my_font, size=8, depth=0.5)
    d8_mesh = d8.mesh(delaunay=True)
    return (d8_mesh,)


@app.cell
def _(MeshViewer, d8_mesh, mo):
    mo.ui.anywidget(MeshViewer(d8_mesh))
    return


@app.cell
def _():
    return


if __name__ == "__main__":
    app.run()
