import marimo

__generated_with = "0.25.1"
app = marimo.App(width="medium")


@app.cell
def _():
    import math

    import marimo as mo

    import jef_scad as js
    from jef_scad.viewers import DEFAULT_CAMERA, MeshViewer

    return DEFAULT_CAMERA, MeshViewer, js, math, mo


@app.cell
def _(js, math):
    a = (
        js.cylinder(radius=1.0, height=4.0)
        .translate(0.0, 0.0, -2.0)
        .color(js.Color.from_hex("#ff0000"))
    )
    b = (
        js.cylinder(radius=1.0, height=4.0)
        .rotate_y(math.pi / 2)
        .translate(-2.0, 0.0, 0.0)
        .color(js.Color.from_hex("#00ff00"))
    )
    mesh = js.intersection(a, b).mesh()
    return (mesh,)


@app.cell
def _(mo):
    get_saved_camera, set_saved_camera = mo.state(None)
    return get_saved_camera, set_saved_camera


@app.cell
def _(
    DEFAULT_CAMERA,
    MeshViewer,
    get_saved_camera,
    mesh,
    mo,
    set_saved_camera,
):
    viewer = MeshViewer(mesh, camera=get_saved_camera() or DEFAULT_CAMERA)

    def save_current_camera(_value):
        set_saved_camera(viewer.get_camera())

    save_camera = mo.ui.button(
        label="Save current camera",
        on_click=save_current_camera,
    )
    mo.vstack(
        [
            mo.md(
                "## MeshViewer camera controls\n\n"
                "- Drag to orbit. Drag all the way down for the top view; "
                "drag all the way up for the bottom view.\n"
                "- Wheel to zoom.\n"
                "- **Fit** fits the mesh to the current canvas.\n"
                "- Double-click to reset to the constructor camera.\n"
                "- Lighting is camera-relative by default.\n\n"
                "Interact with the viewer, then press **Save current camera** "
                "to persist it in `mo.state`. Re-running this notebook restores "
                "the saved camera."
            ),
            mo.ui.anywidget(viewer),
            mo.hstack([save_camera], justify="start"),
        ]
    )
    return (viewer,)


@app.cell
def _(get_saved_camera, mo):
    mo.md(f"""
    Saved camera: `{get_saved_camera()}`
    """)
    return


@app.cell
def _(MeshViewer, mesh, mo, viewer):
    current = viewer.get_camera()
    roundtrip_viewer = MeshViewer(mesh, camera=current)
    mo.vstack(
        [
            mo.md(
                "## Camera round-trip\n\n"
                "`viewer.get_camera()` is fed directly into a new `MeshViewer`:\n\n"
                f"`{current}`"
            ),
            mo.ui.anywidget(roundtrip_viewer),
        ]
    )
    return


@app.cell
def _(MeshViewer, math, mesh, mo):
    left = MeshViewer(
        mesh,
        camera={"yaw": -math.pi / 4, "pitch": 0.6155, "zoom": 1.0},
    )
    right = MeshViewer(
        mesh,
        camera={"yaw": math.pi / 4, "pitch": -0.4, "zoom": 1.8},
        lighting="world",
    )
    mo.vstack(
        [
            mo.md(
                "## Independent cameras\n\n"
                "Each MeshViewer owns its own camera and lighting settings. "
                "The right viewer uses world-fixed lighting."
            ),
            mo.hstack(
                [mo.ui.anywidget(left), mo.ui.anywidget(right)],
                justify="start",
            ),
        ]
    )
    return


if __name__ == "__main__":
    app.run()
