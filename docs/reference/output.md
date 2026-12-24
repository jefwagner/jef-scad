# Output

STEP files from a `Node`; meshes, and STL and OBJ files, from a `Node` or a `Mesh`.
The guides are
[Files](../guides/files.md) and [Mesh quality](../guides/mesh-quality.md).

## Write a file

```{eval-rst}
.. autoapimethod:: jef_scad.Node.export_step

.. autoapimethod:: jef_scad.Node.export_stl

.. autoapimethod:: jef_scad.Node.export_obj
```

## Meshes

```{eval-rst}
.. autoapimethod:: jef_scad.Node.mesh
```

```{eval-rst}
.. autoapiclass:: jef_scad.Mesh
   :members:
```

## Read a mesh

```{eval-rst}
.. autoapifunction:: jef_scad.read_stl

.. autoapifunction:: jef_scad.read_obj
```

## Version

```{eval-rst}
.. autoapidata:: jef_scad.__version__
```
