# Checks in the agent-kit container (2026-12-12)

The first container from `agentkit up` (agentkit 0.1.0, kit `e6c0317`,
`FROM agent-base:2026-12-05`), on `dev` at `b0361df`. Brief:
`notes/from-control/brief-2026-12-12-absorb-jefscad2.md`, Part 3, "The checks"
(wave 3's common set plus Part 2's build and test commands).

| Check | Result |
|---|---|
| `$SHELL`, umask | `/bin/bash`, `0022` |
| `~/.msmtprc`, `~/host-tools`, `msmtp`, `ssh` | all absent |
| `GIT_SSH_COMMAND` | `/bin/false`; `GIT_ASKPASS` is `.devcontainer/git-askpass.sh` |
| push over HTTPS | works (this note's branch, `agent/close-absorb-jefscad2`) |
| `~/wiki` | `index.md` reads; mounted read-only (`/proc/mounts`) |
| kit instructions and worker skills | resolve; read-only; `CLAUDE.md` and pi's `AGENTS.md` link to `AGENTS.global.md` |
| `~/outbox`, `notify-jef`, `spend.py` | outbox writable; `notify-jef --help` runs; one `info` message queued 20:16:41Z, picked up by agentd within 2 s, and jef received it; `spend.py` reads |
| PAT, pi key | both mounted read-only; pi's key is the bot's spend-capped one, as the brief expects |
| Claude Code, pi | Claude Code 2.1.337 (this session); pi 1.8.0 starts |
| `cargo test` | 222 passed / 2 ignored |
| `maturin develop --features extension-module` | builds (release), installs as editable |
| `pytest` | 2376 passed, 42 skipped, 22 xfailed, 8 xpassed (2448), 3 min 46 s |

All match the 2026-11-26 baseline and Part 2's checks
(`notes/checks-2026-12-12-absorb.md`).

One correction to the migration commit (`ebec214`): agent-base *does* have a
system Python (`/usr/bin/python3.12`, from the Ubuntu base image). So `.venv`
was kept, not rebuilt on a uv-managed Python. At creation, `setup-python.sh`
ran `uv sync --frozen`, which rebuilt the extension, and registered the
`jefscad` Jupyter kernel.
