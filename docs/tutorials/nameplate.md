# A nameplate

You will engrave text in a plate, in a second color, and then make the same plate with raised letters.

You need a font: any TrueType file (`.ttf`) will do. These examples use DejaVu Sans, a free font, and
expect `DejaVuSans.ttf` in the folder you run them from.

## The text as an outline

`font_text` gives the outline of a string. `target_size` is the length of its longer side, here the
width. The outline is centered on (0, 0).

```{example}
:show: text
:alt: The outline of the text ROOM 12
import jef_scad as js

text = js.font_text("DejaVuSans.ttf", "ROOM 12", target_size=50)
```

## The letters as solids

An extrusion takes one outline, with any holes in it. Text has an outline for each letter, so take it
apart with `components()` and extrude the letters one by one.

```{example}
:show: js.union(*letters)
:alt: The letters of ROOM 12 as separate solids, lying flat
:view: -80, 50
letters = [js.extrude(letter, 3) for letter in text.components()]
```

## Engrave

The plate is 60 by 16 by 3. Move the letters to its middle and up, so that they reach 1 deep and stick
out at the top.

```{example}
:show: engraved
:alt: A dark blue plate with ROOM 12 engraved in it, the engraving yellow
:view: -80, 50
blue, yellow = js.Color.from_hex("#2f6f9f"), js.Color.from_hex("#f6ae2d")
plate = js.cuboid(60, 16, 3).color(blue)
tools = [letter.translate(30, 8, 2).color(yellow) for letter in letters]
engraved = js.difference(plate, *tools)
```

## Or raise the letters

Use `union` in place of `difference`. The same tools now stand 2 above the plate, and reach 1 into it.

```{example}
:show: raised
:alt: The same plate with ROOM 12 standing out of it in yellow
:view: -80, 50
raised = js.union(plate, *tools)
```

## Write it

```{example}
:output:
engraved.export_step("nameplate.step")
mesh = engraved.mesh()
mesh.export_stl("nameplate.stl")
print(mesh.is_watertight())
```

Plain letters and digits work in every text font tried. A letter whose mark overlaps it in the font, such
as "Ç", is an error ([Limits](../limits.md)).

**Next:** [a die](die.md), which places text on faces that aren't level.
