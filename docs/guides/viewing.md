# Looking at parts

`jef_scad.viewers` shows parts in a notebook: Jupyter, marimo, or anything else that runs
[anywidget](https://anywidget.dev). It needs an extra:

```sh
pip install "jef-scad[viewer]"
```

End a cell with a viewer to see it.

```{example}
import jef_scad as js
from jef_scad.viewers import MeshViewer, Path2DViewer

part = js.difference(js.cuboid(20, 20, 8), js.sphere(7).translate(10, 10, 8))
MeshViewer(part)
```

Drag to turn the part, use the wheel to zoom, and double-click to go back. Click the picture and press
`w` to hide the part's edges, or `W` to see every triangle.

`MeshViewer` takes a solid, a mesh, or the path of an STL file. A solid is shown with its default
mesh; pass a mesh to see a finer one:

```{example}
MeshViewer(part.mesh(linear_deflection=0.005), width=900, height=600)
```

`Path2DViewer` shows a profile:

```{example}
circle = js.Path2D().start_contour(5, 0).arc_to(0, 0, 5, 0, 6.283185307179586).close()
Path2DViewer(circle)
```

In marimo, wrap the viewer: `mo.ui.anywidget(MeshViewer(part))`.

## Without a notebook

Write a file and open it: STL in a slicer, STEP in a CAD program such as FreeCAD.

Every option is in the reference: [Viewers](../reference/viewers.md).
