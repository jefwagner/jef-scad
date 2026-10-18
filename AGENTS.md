# AGENTS.md — jefscad2

## Project summary

<One or two paragraphs: what this experiment is, what it is trying to learn or prove,
and its current status. Keep this current — it is the first thing any agent reads.>

## System layout

- `.devcontainer/` — devcontainer definition (rust + python environment)
- `notes/` — working scratch: brainstorming, plans, draft ideas. Volatile; freely edited
  during work. Ingested into the knowledge base (`~/wiki/`) only via the ingestion
  procedure when the content has settled — see `~/wiki/AGENTS.md`.
- `goal.md` — prompt for unsupervised work (see Unsupervised mode below). Only
  exists while such work is underway or recently completed.
- Pi auth: a lab-specific OpenRouter key (distinct from the host key) is mounted
  read-only at `~/.pi/agent/auth.json` from host `~/.config/lab-bot/pi-auth.json`.
  If that host file is edited, restart the container — single-file bind mounts
  pin the inode, so the container keeps serving the old content until it is
  restarted (`docker restart <container>` or a fresh `devcontainer up`).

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
