# Files

| | STEP | STL | OBJ |
|---|---|---|---|
| Holds | the exact shape | triangles | triangles |
| For | CAD programs, machine shops | 3D printing | other 3D programs |
| Unit | yes | no | no |
| Colors | yes | no | no |

Send STEP to anyone who will measure, change or machine the part. Use STL to print it.

## STEP

```{example}
import jef_scad as js

part = js.difference(js.cuboid(20, 20, 5), js.cylinder(4, 9).translate(10, 10, -2))
part.export_step("part.step")
part.export_step("part-in.step", units="in", name="spacer")
```

`units` says what the numbers mean: `"mm"`, `"cm"`, `"m"` or `"in"`. It never changes them. A 20 is
written as 20 mm in the first file and as 20 inches in the second. `name` is what a CAD program shows.

jef-scad writes STEP files but can't read them.

## STL and OBJ

```{example}
part.export_stl("part.stl")
part.export_obj("part.obj")
```

These two use the default mesh. To choose how fine it is, make the mesh yourself and write that:

```{example}
:output:
mesh = part.mesh(linear_deflection=0.01)
mesh.export_stl("fine.stl")
print(len(part.mesh().triangles), len(mesh.triangles))
```

STL has no unit. Most slicers take the numbers as millimetres, so a part drawn in inches has to be
scaled first: `part.scale(25.4)`.

`export_stl(path, binary=False)` writes the text form of the format.

## Read a mesh back

`read_stl` and `read_obj` give a `Mesh`, which you can measure and write again. It is only triangles:
it can't be used in a boolean.

```{example}
:output:
again = js.read_stl("fine.stl")
print(again.bounds(), again.is_watertight())
```

## Paths

A path is a string or a `pathlib.Path`. An existing file is replaced. If the part is empty or can't be
computed, there is an error and the old file stays as it was.

Every function is in the reference: [Output](../reference/output.md).
