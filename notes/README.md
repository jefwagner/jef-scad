# jef-scad — notes

Working scratch: brainstorms, plans, drafts.
Ingested into ~/wiki/ only via the ingestion procedure once settled.

Active roadmap:

- `remaining-work.md` — running inventory of remaining features, QOL work,
  open decisions, and deferred issues.
- `state-2026-12.md` — the 2026-12 evaluation: what works, judged from code
  and tests, with jef's verdicts; probes in `probes-2026-12/`.

How-tos:

- `releasing.md` — how a version gets to PyPI: setup, steps, checks, and what to do
  when something goes wrong.

Active multi-step plans:

- `viewer-plan.md` — WebGL-primary mesh viewer with canvas fallback.

Completed plans:

- `mesh-dcel-plan.md` — internal half-edge mesh plus b-rep `EdgeClass`
  (Phases 0–5 complete; Phase 6 moved to `viewer-plan.md`).
- `mesh-triangulation-slivers.md` — wall shading via per-corner normals and
  planar cap-sliver cleanup; superseded in part: cap slivers remain
  (`state-2026-12.md`, item 2).

Resolved issues:

- `backlog-closed-2026-12.md` — the closed entries of `backlog.md`, whole.
- `scale-sensitivity-booleans.md` — unit-scale engraving booleans failed where
  10×/20× worked; resolved 2026-11-24 (see its "Resolution").
