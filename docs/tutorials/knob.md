# A knob

You will turn a knob on a virtual lathe, cut six flat grips, stretch it, bore a D-shaped hole for the
shaft, and mark it with a colored line.

## Turn the profile

`revolve` spins an outline about the z axis. Draw half of the knob's section: x is the distance from
the axis, y is the height. An arc rounds the top edge.

```{example}
:show: profile
:alt: Half of the knob's section, a rectangle with its upper right corner rounded
import math

import jef_scad as js

profile = (
    js.Path2D()
    .start_contour(0, 0)
    .line_to(14, 0)
    .line_to(14, 8)
    .arc_to(10, 8, 4, 0, math.pi / 2)
    .line_to(0, 12)
    .close()
)
```

```{example}
:show: blank
:alt: A round disc with a rounded upper edge
blank = js.revolve(profile)
```

## Cut the grips

Each grip is a big box that cuts a slice off the side. Make one, 12.5 from the axis, then turn copies
of it about z.

```{example}
:show: gripped
:alt: The disc with six flat sides
box = js.cuboid(10, 40, 20).translate(12.5, -20, -1)
grips = [box.rotate_z(k * math.pi / 3) for k in range(6)]
gripped = js.difference(blank, *grips)
```

The calls apply in the order you write them: `box` is moved out first, then swung round the axis.
Turned first and then moved, all six would be on the same side.

## Stretch it

`scale` takes a factor for each axis. This makes the knob 1.4 times as tall. The rounded edge becomes
an exact quarter of an ellipse.

```{example}
:show: tall
:alt: The knob, taller, with the same six flat sides
tall = gripped.scale(1, 1, 1.4)
```

Stretch before you cut the hole. The hole then keeps the size you give it.

## Bore the hole

The shaft is round with one flat side, so the hole is a cylinder with a slice cut off. This is the
knob from below:

```{example}
:show: bored
:alt: The knob from below, with a D-shaped hole in the middle
:view: -60, -35
shaft = js.difference(js.cylinder(3, 11), js.cuboid(6, 6, 13).translate(2, -3, -1))
bored = js.difference(tall, shaft.translate(0, 0, -1))
```

The hole starts 1 below the knob and ends 10 above its base, so it doesn't come out at the top.

## Color it

`color` colors every face of a solid. What a tool cuts gets the tool's color, so a white box cuts a
white line.

```{example}
:show: knob
:alt: An orange knob with a white line on top that points outward
:view: -75, 62
line = js.cuboid(9, 1.2, 2).translate(3, -0.6, 15.8)
orange, white = js.Color.from_hex("#d08030"), js.Color(245, 245, 245)
knob = js.difference(bored.color(orange), line.color(white))
```

```{example}
knob.export_step("knob.step")
```

A STEP file keeps the colors. STL has none.

**Next:** [a nameplate](nameplate.md), or the guide to [transforms and color](../guides/transforms.md).
