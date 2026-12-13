# todo

Session goal: Part 3 of `notes/from-control/brief-2026-12-12-rename-and-evaluate.md`,
the docs refresh from `notes/state-2026-12.md` with jef's verdicts, on
`agent/state-evaluation`, closing the brief in one PR into `dev`.

- [x] **Bring the contract in line with the code**: drop the `KNOWN` xfail
      entries whose tests now pass (`test_coincident.py`: boss-overhanging-union,
      stacked-stadiums-shifted-union; `test_curved_pairs.py`:
      sphere-minus-crossing-cylinder), and fix `spec/boolean-ops.md` §7.6's
      "partial overlap of curved outlines is unsupported". Done when `pytest`
      gives 2402 passed, 42 skipped, 29 xfailed, 1 xpassed (only
      `ell-tangent-top-0.001` left).
- [x] **Rewrite the roadmap and the backlog from the report**:
      `notes/remaining-work.md` with done items in the completed section and
      their evidence, open items with what's known, and the agreed Suggested
      order (1 small exact bugs … 10 docs); `backlog.md` with the rename entry
      removed, the cubic-area entry turned into a bug, and new entries for the
      mesher panic, mirrored-primitive unions, coincident unions in a rotated
      frame, the "11" nesting, the transform test's oracle swallowing panics
      and `test_boolean_errors`' lost example — each citing the report.
- [ ] **Correct the coverage matrices and mark superseded notes**: the 16 stale
      cells and two caveats in `notes/coverage/02`–`05`, the README's "Biggest
      gaps" rewritten from the report; a dated "superseded by
      `notes/state-2026-12.md`" line on the dice section of
      `design-decisions.md`, `mesh-triangulation-slivers.md` and any other note
      the report contradicts (decision 5: history not rewritten).
- [ ] **Close the brief**: AGENTS.md Status and Next refreshed
      (`project-summary`), a `changelog.md` entry naming the brief, and in the
      same commit `notes/from-control/` deleted and `todo.md` cleared
      (`close-chunk`); push and open the PR into `dev` (by the compare link:
      no `gh` in the container).
