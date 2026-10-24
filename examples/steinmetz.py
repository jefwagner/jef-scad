import marimo

__generated_with = "0.25.1"
app = marimo.App(width="medium")


@app.cell
def _():
    import marimo as mo
    import jefscad as js
    from jefscad.viewers import MeshViewer

    return MeshViewer, js, mo


@app.cell
def _(js):
    import math

    a = js.cylinder(radius=1.0, height=4.0).translate(0.0,0.0,-2.0)
    b = js.cylinder(radius=1.0, height=4.0).rotate_y(math.pi / 2).translate(-2.0,0.0,0.0)

    solid = js.intersection(a, b)
    mesh = solid.mesh()
    return (mesh,)


@app.cell
def _(MeshViewer, mesh, mo):
    mo.vstack([
        mo.md(
            f'watertight={mesh.is_watertight()} '
            f'manifold={mesh.is_manifold()} '
            f'volume={mesh.volume():.6f}'
        ),
        mo.ui.anywidget(MeshViewer(mesh)),
    ])
    return


@app.cell
def _():
    return


if __name__ == "__main__":
    app.run()
