# Unsupervised run 15 — 2026-10-20 (R1 landed; face splitting blocked)

**Tier: 2 retained. Steinmetz not green.**

- Branch `agent/run-2026-10-20`, start `6771702`, final spend **$1.9** of the
  $12.00 cap.

## What landed

- R1 exactness/determinism: canonical march node spacing independent of the
  requested step; eval corrects to `eps_rel * 1e-3 * scale`; step-count sweep
  and 100-interleaved-eval tests pass.
- `cargo test` 92 passed / 0 ignored; `pytest` 68 passed / 0 xfailed.

## What did not land

- The face-splitting strategy ladder (noded graph, DCEL region extraction, cap
  closure) was not completed. Open numeric SSI remains Unsupported; Steinmetz
  A/B not green.

## Next step

Continue Option 1/2 from the goal with R1 now proven: local planar DCEL from the
canonical uv graph, then cap closure.
