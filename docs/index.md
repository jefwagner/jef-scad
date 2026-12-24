# jef-scad

```{include} ../README.md
:start-after: "<!-- docs:intro -->"
:end-before: "<!-- docs:end-intro -->"
```

## Install

```{include} ../README.md
:start-after: "<!-- docs:install -->"
:end-before: "<!-- docs:end-install -->"
```

## Quickstart

A plate with a round boss, a through hole and a slot, written as STEP for CAD and as STL for a
printer:

```{example}
:file: README.md 1
:output:
:show: part
:alt: A flat rectangular plate with a round boss, a hole through the boss, and a rounded slot
```

Two things to know from the start. **Angles are in radians.** And **lengths have no unit**: `40` is
just 40 until you write a STEP file, which calls it 40 mm unless you say otherwise.

## Where next

- New here? [Make a bracket](tutorials/bracket.md), the first of four
  [tutorials](tutorials/index.md), builds one part step by step.
- Looking something up? The [guides](guides/index.md) are short, one for each subject.
- Before a big model, look at [what isn't supported](limits.md) yet.
- The [API reference](reference/index.md) lists every function.

```{toctree}
:hidden:

tutorials/index
guides/index
limits
reference/index
```
