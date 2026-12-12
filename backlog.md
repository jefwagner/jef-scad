# backlog

Raw ideas and mid-session discoveries, triaged in planning (`tdd-plan`). The
roadmap is `notes/remaining-work.md`; this file holds what isn't on it yet.

- [ ] **Rename `jefscad2` → `jefscad`** in crate, package and import names
      (absorb brief, decision 6; a separate item after the merge). Where it
      shows: `Cargo.toml` package `jefscad2`, the `src/lib.rs` doc header,
      `spec/index.md`'s title, and `pyproject.toml`'s project name
      (`workspace`). The Python import is already `jefscad`.
- [ ] **LICENSE, README.md, DEVELOPMENT.md.** v1 had all three; the merged
      tree has none (they are at `archive/v1`). Decide what the merged
      project carries.
- [ ] **Text shaping** (kerning, ligatures) for multi-glyph dice labels,
      e.g. `rustybuzz`. Outline-only today. From
      `archive/v1:architecture/index.md`.
- [ ] **STEP import** would need general NURBS (`b_spline_surface` of
      unknown origin), unlike the engine-only fallback
      (`notes/design-decisions.md`, "NURBS fallback: scope").
- [ ] **A regression test for cubic Bézier signed area** against the exact
      rational coefficients. v1 had a 2× bug there
      (`archive/v1:backlog.md`); `Curve2::signed_area` integrates exactly
      and looks right, but no test covers the cubic case.
