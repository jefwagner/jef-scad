# Dice

`from jef_scad import dice`. Text and shapes on the flat faces of a part, and meshes for printing.
The tutorial
is [A die](../tutorials/die.md), and the guide [Choosing faces](../guides/faces.md).

## Engrave

```{eval-rst}
.. autoapifunction:: jef_scad.dice.engrave_labels

.. autoapifunction:: jef_scad.dice.engrave_on_face

.. autoapifunction:: jef_scad.dice.extrude_on_face
```

```{eval-rst}
.. autoapiexception:: jef_scad.dice.EngravingWarning
```

## Number the corners

A four-sided die has no face on top, so its numbers go by its corners.

```{eval-rst}
.. autoapifunction:: jef_scad.dice.engrave_vertex_labels

.. autoapifunction:: jef_scad.dice.polytope_vertices

.. autoapifunction:: jef_scad.dice.vertex_label_layout
```

```{eval-rst}
.. autoapiclass:: jef_scad.dice.VertexLabelSlot
```

## Print

```{eval-rst}
.. autoapifunction:: jef_scad.dice.print_mesh
```

```{eval-rst}
.. autoapidata:: jef_scad.dice.PRINT_MIN_ANGLE
```

## Faces and their frames

```{eval-rst}
.. autoapifunction:: jef_scad.dice.faces

.. autoapifunction:: jef_scad.dice.face_frame

.. autoapifunction:: jef_scad.dice.face_outline

.. autoapifunction:: jef_scad.dice.face_preview
```

```{eval-rst}
.. autoapiclass:: jef_scad.dice.FaceFrame
   :members:
```
