# Limits

jef-scad builds exact shapes, or says that it can't: a shape it doesn't support is an error, not an
approximation.

## What is supported

```{include} ../README.md
:start-after: "<!-- docs:supported -->"
:end-before: "<!-- docs:end-supported -->"
```

## What isn't, yet

```{include} ../README.md
:start-after: "<!-- docs:limits -->"
:end-before: "<!-- docs:end-limits -->"
```

## What the errors mean

A `ValueError` means the input is wrong, or the shape isn't supported. The message names it. Change the
model.

```{example}
:raises: ValueError
import jef_scad as js

ring = js.revolve(js.Path2D().start_contour(6, 0).arc_to(4, 0, 2, 0, 6.283185307179586).close())
js.difference(ring, js.cylinder(1, 6).translate(4, 0, -3)).mesh()
```

A `RuntimeError` means the shape should have worked but the calculation didn't finish, or a file
couldn't be read or written.

| The message says | Try |
|---|---|
| `mesh is empty` | The result has nothing in it: check positions and sizes. |
| `open result`, `edge endpoints do not match its vertices`, `classification sample` | Two edges or faces almost coincide. Line them up exactly, or move them apart; or unite the parts in another order. |
| `contours … overlap` | Two outlines of one path overlap, as in "Ç" in many fonts. Extrude them apart and unite the solids, or use another letter. |
| `self-intersecting`, `loops … intersect` | An edge is very close to a curved one. Pass a smaller `linear_deflection` to `mesh`. |
| `mesh edge … is on an open boundary` | The solid is fine, but its mesh isn't. Its STEP file can still be written. |

Errors appear where the result is first needed, on the line with `mesh`, `faces` or an export, not
where the boolean was written.

If a plain model fails, [please report it](https://github.com/jefwagner/jef-scad/issues) with the code
that makes it. How the kernel is designed is described in
[the specification](https://github.com/jefwagner/jef-scad/blob/main/spec/index.md).
