# A die

You will make an eight-sided die, engrave its numbers so that opposite sides add up to nine, refine
its mesh for printing, and write an STL file.

The numbers need a font: any TrueType file will do. These examples expect `DejaVuSans.ttf` in the
folder you run them from.

## The shape

`convex_hull` makes the smallest convex solid around a set of points. Six points on the axes make
an eight-sided die, about 15 between opposite sides.

```{example}
:show: blank
:alt: An octahedron
import jef_scad as js
from jef_scad import dice

r = 13
blank = js.convex_hull([(r, 0, 0), (-r, 0, 0), (0, r, 0), (0, -r, 0), (0, 0, r), (0, 0, -r)])
```

## Which side gets which number

Numbers are given by face. `faces()` lists the faces, and each has an `index` and a `normal`, the
direction it points. Two sides are opposite when their normals point opposite ways.

```{example}
:output:
labels = {}
number = 1
for face in blank.faces():
    if face["index"] in labels:
        continue
    opposite = min(
        blank.faces(),
        key=lambda other: sum(a * b for a, b in zip(face["normal"], other["normal"])),
    )
    labels[face["index"]] = str(number)
    labels[opposite["index"]] = str(9 - number)
    number += 1
print(labels)
```

## Engrave

`engrave_labels` places each text in the middle of its face, as large as fits, with its top toward
z. `depth` is how deep it cuts.

```{example}
:show: die
:alt: The eight-sided die with a number engraved in each side
die = dice.engrave_labels(blank, labels, "DejaVuSans.ttf", depth=0.6)
```

To see how one side will look before you cut, ask for a flat preview:

```{example}
:show: dice.face_preview(blank, 0, labels[0], "DejaVuSans.ttf")
:alt: A triangle with the number 1 in it
```

On a real die, `6` and `9` need a mark to tell them apart. A label can be any text, so `"6."` works.

## Refine the mesh and print

An STL file is made of triangles. The plain mesh of an engraved face has long, thin ones, which some
slicers handle badly. `print_mesh` adds points until the triangles are close to even.

```{example}
:output:
plain = die.mesh()
fine = dice.print_mesh(die)
for name, mesh in (("plain", plain), ("fine", fine)):
    quality = mesh.quality()
    print(name, quality["triangle_count"], "triangles, smallest angle", round(quality["min_angle"], 3))
```

The angle is in radians: 0.349 is 20°. Here are the two meshes, the plain one first:

```{example}
:show: plain
:alt: The die's plain mesh, with long thin triangles around the numbers
:edges: mesh
```

```{example}
:show: fine
:alt: The refined mesh, with many small, even triangles around the numbers
:edges: mesh
```

```{example}
fine.export_stl("d8.stl")
```

STL has no unit. Most slicers read the numbers as millimetres, which makes this die about 15 mm
across.

## Other dice

Any convex solid works the same way: `cuboid(16, 16, 16)` is a six-sided die, and the corners of a
dodecahedron give you twelve. A four-sided die has no side on top, so its numbers go by its corners,
three on each side:

```{example}
:show: d4
:alt: A four-sided die, with three numbers on each side, one at each corner
:view: -10, 15
corners = [(9, 9, 9), (9, -9, -9), (-9, 9, -9), (-9, -9, 9)]
tetrahedron = js.convex_hull(corners)
d4 = dice.engrave_vertex_labels(
    tetrahedron, {0: "1", 1: "2", 2: "3", 3: "4"}, "DejaVuSans.ttf", depth=0.6
)
```

**Next:** the guides to [choosing faces](../guides/faces.md) and
[mesh quality](../guides/mesh-quality.md).
