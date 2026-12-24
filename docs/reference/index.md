# API reference

Every public name, by what it is for. Three things hold everywhere:

- angles are in **radians**;
- lengths are plain numbers, and have no unit until you [write a STEP file](../guides/files.md);
- nothing changes a solid or a profile in place: each call returns a new one. The exceptions are
  `Mesh.legalize` and `Mesh.refine`, which work on the mesh itself.

```{toctree}
:maxdepth: 1

solids
profiles
booleans
transforms
output
dice
viewers
```
