# Choosing faces

`faces()` describes each face of a part, as a list of dicts. Use it to find where to put something.

```{example}
:output:
import jef_scad as js
from jef_scad import dice

block = js.cuboid(20, 14, 8)
for face in block.faces():
    print(face["index"], face["center"], [round(x) for x in face["normal"]])
```

`normal` is the direction the face points, out of the part. `center` is its middle. Both are for flat
faces only: on a curved face they mean nothing. `surface` tells you the kind. It is `"plane"` for a
flat face, or `"extrusion"` for a side made by pulling a line up, such as the four sides of this box.

## Pick one

Choose by a property, not by a number you read off once. The indices change when the part does.

```{example}
:output:
def facing(node, direction):
    """The flat face that points most nearly in the direction."""
    flat = [f for f in node.faces() if f["surface"] in ("plane", "extrusion")]
    return max(flat, key=lambda f: sum(a * b for a, b in zip(f["normal"], direction)))

front = facing(block, (0, -1, 0))
print(front["index"], front["center"])
```

`"extrusion"` can also be the wall of an extruded curve. If a part has some, check that the outline,
`face["loops"][0]`, lies in a plane.

## Work on a face

The functions in `jef_scad.dice` put a profile on any flat face, drawn as you see it from outside, with
its origin at the face's center. `engrave_on_face` cuts it in:

```{example}
:show: marked
:alt: A box with a square pocket in the front and a triangle in the right side
square = js.Path2D().start_contour(-2, -2).line_to(2, -2).line_to(2, 2).line_to(-2, 2).close()
triangle = js.Path2D().start_contour(-3, -2).line_to(3, -2).line_to(0, 3).close()
marked = dice.engrave_on_face(block, front, square, depth=3)
marked = dice.engrave_on_face(marked, facing(marked, (1, 0, 0)), triangle, depth=1)
```

`engrave_labels` does the same with text, for several faces at once: see [the die](../tutorials/die.md).

`face_frame` gives the face's own directions: `u` to the right, `v` up, `n` out. Its `place` method puts
any solid there, with its z axis pointing out of the face:

```{example}
:show: studded
:alt: The box with a round peg standing out of its front face
peg = js.cylinder(2, 6)
studded = js.union(block, dice.face_frame(front).place(peg))
```

`up` is z unless you say otherwise. On a face that is level, it is y.

Every function is in the reference: [Dice](../reference/dice.md).
