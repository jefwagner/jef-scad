import marimo

__generated_with = "0.25.1"
app = marimo.App(width="medium")


@app.cell
def _():
    import marimo as mo
    import jefscad as js
    from jefscad.viewers import MeshViewer, Path2DViewer

    return MeshViewer, Path2DViewer, js, mo


@app.cell
def _(Path2DViewer, js, mo):
    glyph = js.font_glyph("tests/data/DejaVuSans.ttf", "Q", target_size=20, margin=0.15)
    mo.vstack(
        [
            mo.md("## Path2D and user-space curves"),
            mo.ui.anywidget(Path2DViewer(glyph)),
        ]
    )
    return (glyph,)


@app.cell
def _(glyph, js):
    size = 20.0
    depth = 1.0
    engraving = js.extrude(glyph, depth).translate(size / 2, size / 2, size - depth)
    die = js.difference(js.cuboid(size, size, size), engraving)
    die_mesh = die.mesh(delaunay=True)
    return (die_mesh,)


@app.cell
def _(MeshViewer, die_mesh, mo):
    q = die_mesh.quality()
    mo.vstack(
        [
            mo.md(
                "## Engraved die (b-rep extrusion + boolean)\n\n"
                f"triangles={q['triangle_count']}, "
                f"watertight={die_mesh.is_watertight()}, "
                f"manifold={die_mesh.is_manifold()}, "
                f"volume={die_mesh.volume():.3f}"
            ),
            mo.ui.anywidget(MeshViewer(die_mesh)),
        ]
    )
    return


@app.cell
def _(js):
    sphere = js.sphere(radius=5.0)
    coarse_mesh = sphere.mesh()
    refined_mesh = sphere.mesh()
    before = refined_mesh.quality()
    refine_stats = refined_mesh.refine(
        target_size=before["max_edge_length"] * 0.8,
        min_angle_deg=0.0,
        max_radius_edge=1000.0,
        max_insertions=20,
        planar_only=False,
    )
    after = refined_mesh.quality()
    return after, before, coarse_mesh, refine_stats, refined_mesh


@app.cell
def _(MeshViewer, after, before, coarse_mesh, mo, refine_stats, refined_mesh):
    mo.vstack(
        [
            mo.md(
                "## Mesh refinement\n\n"
                f"inserted={refine_stats['inserted']}, "
                f"triangles {before['triangle_count']} -> {after['triangle_count']}, "
                f"max edge {before['max_edge_length']:.4f} -> "
                f"{after['max_edge_length']:.4f}"
            ),
            mo.hstack(
                [
                    mo.ui.anywidget(MeshViewer(coarse_mesh)),
                    mo.ui.anywidget(MeshViewer(refined_mesh)),
                ]
            ),
        ]
    )
    return


@app.cell
def _(js):
    import math

    a = js.cylinder(radius=1.0, height=4.0).translate(0.0, 0.0, -2.0).color(js.Color.from_hex("#ff0000"))
    b = js.cylinder(radius=1.0, height=4.0).rotate_y(math.pi / 2).translate(-2.0, 0.0, 0.0).color(js.Color.from_hex("#00ff00"))
    steinmetz = js.intersection(a, b)
    steinmetz_mesh = steinmetz.mesh()
    return (steinmetz_mesh,)


@app.cell
def _(MeshViewer, mo, steinmetz_mesh):
    mo.vstack(
        [
            mo.md(
                "## Steinmetz bicylinder\n\n"
                f"triangles={len(steinmetz_mesh.triangles)}, "
                f"watertight={steinmetz_mesh.is_watertight()}, "
                f"manifold={steinmetz_mesh.is_manifold()}, "
                f"volume={steinmetz_mesh.volume():.6f}"
            ),
            mo.ui.anywidget(MeshViewer(steinmetz_mesh)),
        ]
    )
    return


@app.cell
def _(js):
    cone = js.cone(radius=1.0, height=2.0).color(js.Color.from_hex("#0000ff"))
    cone_mesh = cone.mesh()
    return (cone_mesh,)


@app.cell
def _(MeshViewer, cone_mesh, mo):
    mo.vstack(
        [
            mo.md(
                "## Cone (analytic corner normals at the apex)\n\n"
                f"triangles={len(cone_mesh.triangles)}, "
                f"watertight={cone_mesh.is_watertight()}, "
                f"manifold={cone_mesh.is_manifold()}, "
                f"volume={cone_mesh.volume():.6f}"
            ),
            mo.ui.anywidget(MeshViewer(cone_mesh)),
        ]
    )
    return


@app.cell
def _():
    return


if __name__ == "__main__":
    app.run()
