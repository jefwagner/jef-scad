# AGENTS.md — jefscad2

## Project summary

jefscad2 is a from-scratch second implementation of jefscad: an analytic
boundary-representation (b-rep) solid-modeling kernel in Rust, exposed to Python
through maturin + PyO3. CSG is authored in Python (primitives, `Path2D`
extrusions/revolutions, transforms, union/intersection/difference, selection) and
compiled to a b-rep that is meshed only at export time, so a circle stays an
analytic circle (or an exact ellipse) under non-uniform scaling. It targets
OpenSCAD’s delayed-meshing faceting and its coincident-face slivers, with a
STEP-mappable surface taxonomy (STEP export itself is a later track). The target
application is a 3D-printable D&D die face with a font glyph engraved into one
cuboid face.

The experiment answers two questions: (1) how far can a single unsupervised
agent, starting from a standalone spec and no existing implementation, get
toward the full jefscad design within one fixed-budget run; and (2) does a
from-scratch, single-agent codebase stay coherent enough to be preferable to
continuing the hand-written original? It is deliberately a capability probe,
not a claim that the full system fits in one run. Success is measured by which
acceptance tier the run reaches, reported honestly — not by optimistic
completion claims.

The key shaping decision is **vertical-slice-first**: get one thin end-to-end
path working early (cuboid minus a bezier-extruded glyph, including plane/ruled
surface intersection and coincident-face handling), then mesh + STL + font +
dice script, and only then broaden toward cylinders, general curved SSI,
multi-solid output, and the full primitive/surface set. The Python authoring API
is immutable-value-based: `Node` and `Path2D` are handles over a hidden
append-only arena, and every operation returns a new handle, so marimo tracks
changes without a user-visible context. The spec in `spec/` is the normative,
self-contained design; the original `~/projects/jefscad` repo is not mounted in
this container and must not be relied on. Booleans (splitting, coincidence,
classification, shell reassembly) are the risk concentration, so `pip2d`,
ray-surface intersection, point-in-solid, and DCEL cycle enumeration are built
and tested standalone before being assembled.

**Status:** `spec/` and `goal.md` are drafted; no implementation code exists
yet. Next: review/approve the spec and goal, then run the tiered unsupervised
build and record which tier was reached.

## System layout

- `.devcontainer/` — devcontainer definition (Rust + Python environment). Also the
  containment: scoped mounts, lab-bot credential, read-only wiki, spend script.
- `spec/` — **normative design**, the sole source of truth for the run. Read
  `spec/index.md` first. Self-contained: do not assume the original jefscad repo
  is available.
- `goal.md` — the approved prompt for the current unsupervised run (see
  Unsupervised mode below). Only exists while such work is underway or recently
  completed.
- `notes/` — working scratch: run status, brainstorming, discoveries. Volatile;
  freely edited during work. Ingested into `~/wiki/` only via the ingestion
  procedure when the content has settled — see `~/wiki/AGENTS.md`. Keep
  `notes/remaining-work.md` updated as items are completed, deferred, or newly
  discovered.
- `Cargo.toml` + `src/` — the single Rust crate created by the run; see
  `spec/index.md` for the module map. `python/jefscad/`, `tests/`, and `examples/`
  are the thin Python wrapper, black-box acceptance tests, and dice example.
  The test font is vendored at `tests/data/DejaVuSans.ttf` with a license note.
- Pi auth: a lab-specific OpenRouter key (distinct from the host key) is mounted
  read-only at `~/.pi/agent/auth.json` from host `~/.config/lab-bot/pi-auth.json`.
  If that host file is edited, restart the container — single-file bind mounts
  pin the inode, so the container keeps serving the old content until it is
  restarted (`docker restart <container>` or a fresh `devcontainer up`).

## Build and test

Planned commands once the crate exists (the run creates them in M0):

```bash
cargo check                  # type-check, no linking
cargo test                   # Rust unit + integration tests
cargo clippy                 # lint
cargo fmt --check            # format check
maturin develop --features extension-module   # rebuild + install the Python extension
pytest -v                    # Python acceptance tests
uv run python examples/dice.py --font tests/data/DejaVuSans.ttf --char A --out /tmp/a.stl
```

`cargo check`, `cargo test`, `cargo clippy`, `cargo fmt --check` and `pytest -v`
are read-only checks and may be run freely. `maturin develop` reinstalls the
compiled extension into `.venv`, so in pair mode it needs approval; in
tdd/unsupervised mode the task-level gate covers it.

Python build config (`pyproject.toml`, `uv.lock`) is **tracked** in this project
(unlike the lab template default) so a fresh clone is reproducible. The
`.devcontainer/setup-python.sh` package list and the tracked `pyproject.toml`
must stay in agreement; add `anywidget` and the maturin build config there.

## Modes of work

Mode switches are explicit — say "pair", "tdd", or "unsupervised" to change modes.
The default, when no mode is stated, is **pair**.

Three nested loops, each with a different unit of approval:

| Mode           | Unit of work              | Writes need approval? |
|----------------|---------------------------|-----------------------|
| `pair`         | single command/change     | yes, per command      |
| `tdd`          | task / commit-sized item  | no                    |
| `unsupervised` | feature / whole goal      | no                    |

The nesting widens the unit of work that may be done unattended: a single command
in pair, a task in tdd, a whole feature or goal in unsupervised. Stepping up is
jef's call, not mine — if a task needs many writes, say so and suggest `tdd`
rather than quietly widening the loop.

### Pair mode (default)

Pair-programming at the keyboard. Short back-and-forth, one or two ideas per
interaction — no long essays presenting a pile of options. Every idea and change
gets discussed as we go: a sentence or two saying what I'm about to do and why,
then act. No autopilot — no multi-file refactors or multi-step plans executed
without checking in between steps.

Freely, without asking:

- read files, search the repo (`rg`, `find`, `grep`), read `notes/` and the wiki
- non-destructive inspection: `ls`, `cat`, `head`, `tail`, `wc`, `git status`,
  `git log`, `git diff`, and the project's own read-only checks (type-checks,
  linters, test suites, `--help` output)

Ask for explicit approval, per command, before:

- writing, editing, creating, moving, or deleting any file — including `notes/`,
  `todo.md`, `backlog.md`, and anything outside the repo
- destructive or state-changing commands: `rm`, `mv`, `cp` over an existing file,
  `git commit`/`push`/`checkout`/`reset`, or anything else that changes state on
  disk
- installing packages, editing config outside the repo, sending mail

Approval is per command, not blanket — "yes, go ahead" for one command does not
authorize the next. One approval covers one file: a multi-hunk edit within a
single file is one atomic change, but two files is two approvals. Never commit
unless asked in that same turn, even if every individual write was approved.

Full rules: read `~/tools/llm-instructions/pair.md`.

### TDD mode (interactive)

Structured mode for larger chunks of work. Two sub-modes:

- **Plan** — read `~/tools/llm-instructions/planning.md` first. Produces 1–4
  one-commit-sized items in `todo.md` and triages `backlog.md`.
- **Implement** — read `~/tools/llm-instructions/implementation.md` first. TDD
  loop with hard STOP gates requiring user approval at the task level.

Writes, edits, and commits are **not** gated per command here — the task-level
STOP gates are the approval unit. Commits remain one-item-per-commit, and I still
state intent before each task, but I don't ask before every `edit`.

### Unsupervised mode

For well-scoped work that jef approves up front and then leaves to run
independently (e.g. overnight or long-running jobs).

1. **Goal stage (conversational)**: work with jef to draft `goal.md` at the repo
   root. It must contain: the goal, constraints, a definition of done, and a
   **spend cap in dollars** agreed during the conversation. Write `goal.md` as a
   complete prompt — an agent with no other context should be able to do the work
   from it alone.
2. **Approval gate**: do not start work until jef explicitly approves `goal.md`.
   Revise and re-submit until approved.
3. **Independent work**: once approved, proceed without further check-ins. Track
   spend against the cap with:
   `uv run ~/tools/spend.py --cap <cap from goal.md>`
   (the script prints session spend and exits non-zero once the cap is exceeded).
   Check periodically as you work.
4. **Stop and report**: stop when the goal is met, the cap is exceeded, or the
   work is blocked. In every case, write a summary email — what was done, what
   was learned, current state, and next steps, including the final spend from
   `uv run ~/tools/spend.py` — and send it to jef with:
   `msmtp -t < summary-email.txt`
   (mail is configured via the mounted `~/.msmtprc`; from address is
   jefwagner@gmail.com).

## Git

- Remote is a private repo under the `jefwagner-bot` account; pushes are authorized by
  the mounted bot credential (see `.devcontainer/` — do not embed tokens in URLs).
- Commit identity is the bot account. Commit style: short summary line + longer body.

## Wiki

This is a lab experiment: it has **no** entry in `~/wiki/projects/` until it is
promoted to a project or tool. Knowledge stays in `notes/`. On promotion, add a wiki
pointer here following the pattern in `~/wiki/AGENTS.md`.
