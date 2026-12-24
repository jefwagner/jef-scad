# A bracket

You will make an L-shaped bracket, 60 wide, 40 deep and 40 high, with a rib to stiffen it, two screw
holes and two slots. Then you will write it as a STEP file, which a machine shop can use.

## The L

A shape with the same section all the way along is a flat outline, *extruded*. Draw the L with
`Path2D`: start at a corner, go round it counterclockwise, and close it.

```{example}
:show: outline
:alt: An L-shaped flat outline
import math

import jef_scad as js

outline = (
    js.Path2D()
    .start_contour(0, 0)
    .line_to(40, 0)
    .line_to(40, 40)
    .line_to(34, 40)
    .line_to(34, 6)
    .line_to(0, 6)
    .close()
)
```

`extrude` always pulls an outline straight up, along z. This L should lie on its long leg, so it has
to be turned afterwards. A third of a turn about the line through (0, 0, 0) and (1, 1, 1) sends x to
y, y to z and z to x. What you drew to the right now points back, what you drew up still
points up, and the extrusion runs along x.

```{example}
:show: angle
:alt: An L-shaped angle, one leg flat on the ground and one standing at the back
def along_x(path, length):
    """The outline (y, z), extruded along x."""
    return js.extrude(path, length).rotate((1, 1, 1), 2 * math.pi / 3)

angle = along_x(outline, 60)
```

The angle is `2 * math.pi / 3`, not 120: all angles are in radians.

## The rib

The rib is a triangle, 6 thick, in the middle of the 60. `translate` moves it to x = 27, and `union`
makes it one solid with the L.

```{example}
:show: body
:alt: The angle with a triangular rib between its two legs
triangle = js.Path2D().start_contour(12, 6).line_to(34, 6).line_to(34, 28).close()
rib = along_x(triangle, 6).translate(27, 0, 0)
body = js.union(angle, rib)
```

The rib touches both legs exactly, with no overlap. That is fine here: flush faces are joined.

## The holes and slots

A hole is a cylinder, taken away with `difference`. Make it longer than the leg is thick, so that it
sticks out on both sides. `cylinder(3, 10)` has radius 3, and stands on z = 0.

```{example}
:show: drilled
:alt: The bracket with a round hole on each side of the rib, in the leg on the ground
holes = [js.cylinder(3, 10).translate(x, 14, -2) for x in (12, 48)]
drilled = js.difference(body, *holes)
```

A slot is an outline with two round ends. `arc_to` takes the circle's center and radius, then the
angles where the arc starts and ends. It always turns counterclockwise, and it has to start where the
last line ended.

```{example}
:show: slot
:alt: A slot outline, two straight sides with half circles at the ends
slot = (
    js.Path2D()
    .start_contour(-4, -3)
    .line_to(4, -3)
    .arc_to(4, 0, 3, -math.pi / 2, math.pi / 2)
    .line_to(-4, 3)
    .arc_to(-4, 0, 3, math.pi / 2, 3 * math.pi / 2)
    .close()
)
```

Extruded, the slot points up. A quarter turn about x lays it down, so that it points forward through
the leg at the back.

```{example}
:show: bracket
:alt: The finished bracket, with a horizontal slot on each side of the rib in the upright leg
cutter = js.extrude(slot, 10).rotate_x(math.pi / 2)
slots = [cutter.translate(x, 42, 26) for x in (13, 47)]
bracket = js.difference(drilled, *slots)
```

`cutter` is used twice. Nothing changes it: `translate` returns a new solid each time.

## Check it and write it

```{example}
:output:
print(bracket.num_solids(), "solid,", round(bracket.mesh().volume()), "cubic mm")
bracket.export_step("bracket.step", name="bracket")
```

The STEP file holds the exact shape: the holes are true cylinders, not polygons. The numbers are
labelled as millimetres. If you drew the part in inches, write `units="in"`.

**Next:** [a knob](knob.md), or the guides to [profiles](../guides/profiles.md) and
[files](../guides/files.md).
