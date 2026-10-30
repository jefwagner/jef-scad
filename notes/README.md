# jefscad2 — notes

Working scratch: brainstorms, plans, drafts.
Ingested into ~/wiki/ only via the ingestion procedure once settled.

Active roadmap:

- `remaining-work.md` — running inventory of remaining features, QOL work,
  open decisions, and deferred issues.

Active multi-step plans:

- `viewer-plan.md` — WebGL-primary mesh viewer with canvas fallback.

Completed plans:

- `mesh-dcel-plan.md` — internal half-edge mesh plus b-rep `EdgeClass`
  (Phases 0–5 complete; Phase 6 moved to `viewer-plan.md`).
- `mesh-triangulation-slivers.md` — wall shading via per-corner normals and
  planar cap-sliver cleanup (complete).

Deferred issues:

- `scale-sensitivity-booleans.md` — unit-scale engraving booleans fail where 10×/20× work; hard-coded tolerances, disjoint-tool union/difference, and bbox-based text fitting are the suspected causes.
