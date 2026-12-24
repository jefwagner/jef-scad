import marimo

__generated_with = "0.25.1"
app = marimo.App(width="medium")


@app.cell
def _():
    import ast

    import marimo as mo

    import jef_scad as js
    from jef_scad import dice
    from jef_scad.viewers import MeshViewer, Path2DViewer

    return MeshViewer, Path2DViewer, dice, js, mo


@app.cell
def _(js):
    # A unit-scale octahedron (vertices at +-1 on the axes). Booleans are
    # scale-independent, so there is no need to model in larger units.
    points = [
        (0,0,-1),
        (1,0,0),
        (-1,0,0),
        (0,1,0),
        (0,-1,0),
        (0,0,1),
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
        mo.ui.anywidget(Path2DViewer(dice.face_preview(octohedron, index, number, my_font))) for index, number in my_labels.items()
            ])
    return


@app.cell
def _(dice, my_font, my_labels, octohedron):
    # size=None fits each label to its triangular face; the depth is a few
    # percent of the 1.155 face-to-face thickness (an EngravingWarning is issued
    # if it would cut through).
    d8 = dice.engrave_labels(octohedron, my_labels, my_font, depth=0.05)
    # For printing, refine away the slivers: print_mesh refines to a smallest
    # triangle angle of pi/9 rad (mesh() alone leaves angles near 0, and a
    # slicer follows every short edge of a sliver).
    d8_mesh = dice.print_mesh(d8)
    return (d8_mesh,)


@app.cell
def _(MeshViewer, d8_mesh, mo):
    mo.ui.anywidget(MeshViewer(d8_mesh))
    return


@app.cell
def _(dice, js, my_font):
    # A real d4: each vertex carries a number, and every face shows the
    # numbers of its three vertices, each with its top towards its vertex.
    # The number at the top is the roll.
    tetrahedron = js.convex_hull([(1, 1, 1), (1, -1, -1), (-1, 1, -1), (-1, -1, 1)])
    d4_labels = {i: str(i + 1) for i in range(len(dice.polytope_vertices(tetrahedron)))}
    d4 = dice.engrave_vertex_labels(tetrahedron, d4_labels, my_font, depth=0.025)
    d4_mesh = dice.print_mesh(d4)
    return (d4_mesh,)


@app.cell
def _(MeshViewer, d4_mesh, mo):
    mo.ui.anywidget(MeshViewer(d4_mesh))
    return


@app.cell
def _():
    return


if __name__ == "__main__":
    app.run()
