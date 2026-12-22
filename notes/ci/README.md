# Installing the CI workflow

`wheels.yml` here is a draft for `.github/workflows/`. An agent can't install it, because
the repo's token has no Workflows permission, by design. jef installs it from the host.

## Steps

In `~/src/jefscad`, after the R8a PR is merged:

```sh
git switch dev && git pull
git switch -c ci/wheels
mkdir -p .github/workflows
cp notes/ci/wheels.yml .github/workflows/wheels.yml
git add .github/workflows/wheels.yml
git commit -m "Add the wheel and test workflow"
git push -u origin ci/wheels
gh pr create --base dev --title "Add the wheel and test workflow" --body "R8a, the CI half."
```

The workflow runs on that PR itself, since it triggers on pull requests into `dev`. If
the push is refused, the credential in use lacks the `workflow` scope.

## A green run

- `wheel (...)`, five jobs: linux-x86_64, linux-aarch64, macos-x86_64, macos-arm64 and
  windows-x86_64. Each builds one `cp312-abi3` wheel and runs `scripts/smoke_wheel.py` on
  it with Python 3.12 and 3.15; the log ends `passed: jefscad-...whl`.
- `sdist`: builds the sdist, then a wheel from it, and smoke-tests that wheel.
- `tests (fast set)`: fmt, clippy, `cargo test` and the fast pytest set.
- `full suite (...)`: skipped on a pull request.
- Six artifacts to download: five named `wheel-<platform>`, and `sdist`.

The full suites run only by hand: Actions, "wheels", "Run workflow", then choose the
branch. The button appears once the workflow is on `dev`, the default branch.

When the five wheel jobs are green, R8a is done: mark it in `notes/remaining-work.md`, and
delete this directory, so that `.github/workflows/wheels.yml` is the only copy.

## Not verified until then

The draft passes `actionlint`. In the container only the Linux x86_64 wheel was built and
smoke-tested, outside a manylinux image. A real run is the first test of:

- the builds on macOS, Windows and Linux aarch64, and `smoke_wheel.py` on macOS and Windows;
- the manylinux 2_28 images, and maturin finding a Python inside them;
- the runner labels, looked up on 2026-12-22 (`macos-15-intel` is the Intel one);
- the tests on a GitHub runner, whose times will differ: the job limits (30, 45 and 120
  minutes) are guesses.

Rust is pinned to 1.100.1 (`RUST_VERSION`), because `THIRD-PARTY-LICENSES` holds that
version's standard-library notices. Actions are pinned to commit SHAs, with the version in
a comment; all of them run on Node 24.
