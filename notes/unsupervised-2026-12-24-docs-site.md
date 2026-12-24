# Unsupervised run: the docs site, 2026-12-24

**The site is built: four tutorials, seven guides, the limits and an API reference.** To see it, from a
fresh clone, with a Rust toolchain and uv:

```sh
git clone -b agent/2026-12-24-docs-site https://github.com/jefwagner/jef-scad.git && cd jef-scad
uv sync --group docs
uv run --no-sync sphinx-build -W --keep-going -d /tmp/jef-scad-docs/doctrees docs /tmp/jef-scad-docs/html
xdg-open /tmp/jef-scad-docs/html/index.html      # macOS: open
```

**Before the release: two ordinary models fail.** Writing the examples found them. Both are older than
this run, and both are in the README's limits with a way round:

1. **A rib in the corner of a bracket.** Unite a floor and a wall, then add a wedge that fits flush
   between them: "open result". Every face is flat. Uniting the rib with the floor first works.
2. **The letter "a" in DejaVu Sans.** It can't be meshed at any size, and "u" can't be read at all, so
   most words fail. Of 18 other fonts tried, "a" fails in four; capitals and digits always work.

Goal: `goal-2026-12-24-docs-site.md`. Branch: `agent/2026-12-24-docs-site`, off `dev` at `09e2d88`.

## Pages that most need your eye

- **Any page, for its looks.** No browser runs in the container, so I read the pages as text and looked
  at each picture on a light and a dark background, but never saw a page laid out.
- **Home** (`docs/index.md`): the first paragraph is the README's, and it speaks of "an exact boundary
  representation" to someone who hasn't seen the word.
- **Limits** (`docs/limits.md`): how frank do you want to be? It also has a table of what the errors mean.
- **The bracket** (`docs/tutorials/bracket.md`): the first tutorial. It turns a profile about
  (1, 1, 1), which is short, but not the easiest idea to meet first.

## Results

| Check | Result |
|---|---|
| `sphinx-build -W --keep-going`, clean clone | passes, 53 s, after 36 s for `uv sync` |
| the pages | all there, and reachable from the home page; tested |
| the reference | every public name and method, described, under its public path; tested |
| the examples | each one runs in the tests; a plain Python fence on a page fails a test |
| the pictures | 38, drawn by the build from the code beside them; none committed |
| links | five files are on `dev` but not yet on `main`, and the site's own address isn't live; all others work |
| `pytest` | every base result unchanged (4003 passed, 23 skipped), 19 new tests pass; 13 min 2 s |
| the fast set | 1512 passed, 1 skipped; 1 min 30 s |
| `src/`, existing tests, `Cargo.lock`, the version | unchanged |
| `mypy.stubtest`, `tests/test_sdist.py` | pass; the allowlist is empty |
| the wheel | the same files and dependencies as the base; its `Documentation` link is the site |

The site loads nothing from other servers.

## What was done

- **Tools:** Sphinx, furo, MyST and `sphinx-autoapi`, which reads the stub as it is
  (`docs-site-tools.md`).
- **Examples:** a page's `{example}` block is run by the tests and by the build, which shows what it
  prints, the error it raises, or a picture of the part.
- **Pictures:** about 190 lines of numpy, with no display, GPU or browser.
- **Docstrings** changed where the reference showed a gap: the keys of `faces()`, what the deflections
  mean, the options of `refine`. Two said more than is true, and now don't (below). No signature changed.
- **The README** has invisible markers, a link to the site, and three limits it didn't mention.
- **The workflow** is a draft, `notes/ci/docs.yml`. `actionlint` finds nothing, and its build commands
  passed in a clean clone. Publishing itself can't be tried from here.

## Three smaller findings

All five are in `backlog.md`, "From the docs site", with their smallest cases:

- a torus can't meet a cylinder, cone or ball off its axis, so a drilled hole can't cut a rounded edge;
- `faces()` gives a curved face a center on its axis and an arbitrary normal; the docstring said
  otherwise;
- `dice.print_mesh` leaves thin triangles on curved faces; the docstring promised none. Dice are fine.

## Worth knowing

- One commit in the middle, "Add the docs site's examples…", doesn't build on its own: its home page
  links the guides, which come in the next commit.
- `wheels.yml` has no Sphinx, so there `tests/test_docs_site.py` skips. The draft workflow runs it.

## Next, for you

1. Read the site, from the commands above.
2. On this branch, move `notes/ci/docs.yml` to `.github/workflows/docs.yml`, commit and push. The PR
   then builds the docs. Merge it once CI is green.
3. In the repo's settings: Pages, source "GitHub Actions"; Environments, `github-pages` allows `main`.
4. Decide whether the rib and the letter "a" are fixed before the release (R8b).

The site goes live when `dev` is merged into `main`. Do that before the upload to PyPI, which links to it.

## For the catalog

- jef-scad has a documentation site, in `docs/`, to be published at
  `https://jefwagner.github.io/jef-scad/` with the first release.
- Lesson: writing plain examples for a stranger found two ordinary models that fail, which 8388 grid
  cells, a survey and 1600 random models had missed.
