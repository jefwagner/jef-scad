# Approval status

**Approved**
2026-11-24 17:24 local time
jef

Branch: `compile-cache` (jef creates it from `main` before approving; if it does
not exist, stop and report). Work on this branch. Do not merge to `main`; push
the branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **6 ordered steps, at most 12 commits, at most 4 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Make repeated queries on the same `Node` cheap, and make a boolean that silently
does nothing an error. Two parts:

1. **Compile caching.** `Node.faces()`, `.mesh()`, `.num_solids()`, `.volume()`
   etc. each call `compile(self.id)` in `src/py.rs`, which rebuilds the whole
   b-rep tree (every primitive and every boolean) from scratch. For the unit d8
   with eight engraved labels this is ~3–5 s per call, and it makes the pytest
   suite take ~3.5 minutes, because tests call `faces()` then `mesh()` on the
   same node, and booleans re-compile shared children. Nodes are immutable
   handles over an append-only arena, so a node's compiled result never changes
   and can be memoized.
2. **Silent-failure hardening.** At model scale 1e-8 an octahedron with eight
   engraved squares returns the *uncut* solid (volume 4/3) with no error
   (`notes/tolerance-audit.md`, "Practical scale range"). A difference whose
   subtrahend clearly overlaps the minuend must not be a silent no-op.

Also revisit, time-boxed, the flush-tool-cap gap (xfail
`tests/test_scale_robust.py::test_flush_tool_cap_on_cube_faces`).

# Starting state

- `/workspace`, branch `compile-cache` from `main` (merge `c24ac4f` plus the
  goal cleanup commit). Baseline: `cargo test` 188 passed / 2 ignored;
  `cargo test --features extension-module --lib` 195 / 2; `pytest` 295 passed /
  5 xfailed (~3.5 min); fmt and clippy clean. Re-measure and record the numbers
  and the start time (`date`) in `notes/run-status.md`.
- `src/py.rs`: global `arena()` (`Mutex<AuthoringArena>`, nodes append-only),
  `struct CompiledNode { model: Context, set: SolidSetId }`, `compile_node(id,
  xform)` (recursive; boolean children compiled with identity transform and
  merged with `import_context`), `compile(id)`. `Context` derives `Clone`.
  `PyNode::mesh`, `::volume`-style methods, `::num_solids`, `::faces` each call
  `compile(self.id)`. Line numbers drift; search for these names.
- Specs are normative (`spec/`); the original jefscad repo is unavailable.

# Required reading

`AGENTS.md`, `notes/remaining-work.md`, `notes/run-status.md` (latest run),
`notes/unsupervised-2026-11-24-scale-robust-booleans.md` (known gaps),
`notes/tolerance-audit.md`, `spec/python-api.md` (Node semantics),
`src/py.rs` (compile path), `tests/test_scale_robust.py`.

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(existing xfails may stay). Any new test expected to fail until a later step is
marked `xfail`/`#[ignore]` with a reason naming that step.

## Step 1 — Measure and pin equivalence (tests first)

- Add a small timing script under `notes/` or `examples/` (not a test) that
  times `compile`-dependent calls on: cuboid; d8 + 8 square engravings; d8 + 8
  glyph labels (as in `tests/test_scale_robust.py`). Record baseline timings in
  `notes/run-status.md`.
- Add `tests/test_compile_cache.py` asserting that repeated `faces()`,
  `mesh().volume()`, `num_solids()`, `repr`, and mesh vertex/triangle arrays on
  the same node are identical across calls, and that two structurally equal but
  separately built nodes agree. These must pass before and after caching.

## Step 2 — Memoize compilation

- Cache compiled results per node id (and per transform where the transform is
  part of the result; prefer caching the identity-transform compile of each
  node and applying the node's own transform chain over it only if that is
  provably equivalent — otherwise cache keyed by `(id, xform)` and say why).
  Use `Arc<CompiledNode>` or clone-on-use of `Context`; never hand out a
  mutable shared `Context` (booleans mutate contexts: they must work on a
  clone or an import).
- The cache lives next to the arena, is `Send`, never deadlocks with the arena
  lock (do not hold the arena mutex while compiling), and is safe under
  Python threads.
- Errors are not cached (or are cached as errors consistently — pick one and
  document it). Failed compiles must still surface the same message.
- Bound memory sensibly (e.g. cap entry count or total faces) or document why an
  unbounded cache is acceptable for the arena's append-only lifetime.
- Step 1's equivalence tests stay green. Record new timings.

## Step 3 — Share compile across `faces()`, `mesh()`, queries

- Ensure `mesh()` with default params reuses the cached compile and, if cheap
  to do safely, cache the default-parameter mesh per node. A `Mesh` returned to
  Python must remain independent of later calls (copy or immutable).
- Confirm booleans whose children are shared sub-nodes (the 8 label tools in
  `engrave_labels`) compile each distinct child once.
- Target: the d8 + 8 labels `faces()` followed by `mesh()` costs about one
  compile, not two; repeated calls are near-instant. Report actual numbers; do
  not claim a target you did not measure. Record the new total pytest time.

## Step 4 — Make silent no-op differences an error

- Add a post-condition in the boolean path (`boolean` / `boolean_in_context` in
  `src/boolean.rs`): for a difference or intersection whose operands' bounding
  boxes overlap by a clearly positive relative amount and whose operands
  genuinely intersect (e.g. any vertex of one strictly inside the other, or any
  face pair with positive overlap), a result identical in topology to the
  unmodified minuend is an error that names the operation and operand extents
  (use the existing error-context helpers). Choose a cheap, conservative
  predicate; false positives (erroring on a legitimate no-op) are worse than
  false negatives, so cover with unit tests: tangent solids, touching at a
  face/edge/point, tool fully outside, tool fully containing, tool coincident.
- At scale 1e-8 the octahedron/squares case must now raise (or be fixed). Turn
  the documented table entry into a test (`pytest.raises` with the message
  check, or a pass if you fix it). Do not spend more than two attempts trying
  to *fix* 1e-8 numerically — the stall rule applies; the error is the
  deliverable.

## Step 5 — Flush tool caps (time-boxed)

Two attempts maximum at `test_flush_tool_cap_on_cube_faces` (overcut 0 on
rotated cube faces: tool cap exactly coplanar with the die face, ends in `open
result`). Start from the diagnostics already in
`notes/scale-sensitivity-booleans.md` and the run report. If fixed, remove the
xfail and add the octahedron faces. If not, record what was tried and learned in
`notes/` and leave the xfail. Either outcome is acceptable.

## Step 6 — Docs, notes, report

- `spec/python-api.md` (or the appropriate spec): state that compile results are
  memoized per immutable node and what that implies (no observable behaviour
  change; memory note).
- Update `notes/remaining-work.md` (baseline, roadmap, "Other known gaps":
  remove the no-caching gap, update the silent-1e-8 and flush-cap entries),
  `notes/tolerance-audit.md` table, `notes/run-status.md` (new run entry), and a
  run report `notes/unsupervised-<date>-compile-cache.md` (what changed,
  measurements before/after, decisions, stalls, open items).
- Final full green check; push the branch; send the summary email.

# Definition of done

- Repeated `faces()`/`mesh()`/`num_solids()` on one node do not recompile; the
  measured before/after timings and total pytest wall time are recorded.
- No change in any existing test result (other than intentional new tests); all
  295 previous passing tests still pass; xfails only where documented.
- A difference/intersection that silently returns the unmodified operand when
  the operands clearly overlap is now an error with an actionable message, with
  tests for the legitimate no-op cases that must not error.
- Flush-cap gap fixed or documented with what was tried.
- Notes/spec updated; branch pushed; summary email sent.

# Non-goals

- Curved-surface SSI tolerance work (`numeric.rs`, marching steps) — that is the
  next run.
- New primitives, STEP export, viewer changes, or API changes visible to users
  beyond the new error.
- Persistent (on-disk) caching, or incremental recompilation of edited nodes.
- Reworking boolean reassembly into partial/isolating results.

# Constraints

- Follow `AGENTS.md` (unsupervised mode, stall rule: two failed attempts at the
  same sub-problem → record in `notes/` and move on). Keep the tree green and
  commit after each step; commit style is a short summary plus a body, ending
  with the Claude co-author line.
- Do not merge to `main`; do not rewrite history; do not touch `.devcontainer/`.
- If a usage or rate limit message appears, stop starting new work, commit, and
  send the summary email immediately.

# Stop and report

Stop when all steps are done, the budget is exhausted, or work is blocked. Write
`summary-email.txt` (what was done, what was learned, current state, next steps,
budget consumed: steps, commits, wall-clock) and send with
`msmtp -t < summary-email.txt` to jefwagner@gmail.com, subject
`[jefscad2] unsupervised run <date> — compile cache`. Do not commit
`summary-email.txt`.
