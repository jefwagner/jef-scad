# Solids

The shapes to start from, and `Node`, the type of every solid. Import the package as
`import jef_scad as js`, and these are `js.cuboid`, `js.Node` and so on.

## Basic shapes

```{eval-rst}
.. autoapifunction:: jef_scad.cuboid

.. autoapifunction:: jef_scad.cylinder

.. autoapifunction:: jef_scad.cone

.. autoapifunction:: jef_scad.sphere

.. autoapifunction:: jef_scad.convex_hull
```

## From a profile

The profile is a [`Path2D`](profiles.md).

```{eval-rst}
.. autoapifunction:: jef_scad.extrude

.. autoapifunction:: jef_scad.revolve

.. autoapifunction:: jef_scad.pyramid
```

## The type of a solid

```{eval-rst}
.. autoapiclass:: jef_scad.Node
```

Its methods are listed by what they do: those that move, turn, scale and color it are in
[Transforms and color](transforms.md), those that mesh and write files in [Output](output.md).

## Asking about a solid

```{eval-rst}
.. autoapimethod:: jef_scad.Node.faces

.. autoapimethod:: jef_scad.Node.num_solids

.. autoapimethod:: jef_scad.Node.contains
```
