# The rename to jef-scad: the base

Measured 2026-12-23 on `dev` at `0979b59`, in the container, before any change to the
code, with the extension rebuilt from that commit.

| What | Result |
|---|---|
| `cargo test --release` | 281 passed, 2 ignored |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| `pytest`, collected | 3723 tests (sorted IDs, sha256 `9fd394a048c11dea`) |
| `pytest`, results | 3700 passed, 23 skipped (sorted `ID outcome` lines, sha256 `1e1316c3b2cdd46c`) |
| `pytest -m grid`, collected | 8388 cells (sha256 `c3d5459370de423a`) |
| `pytest -m grid`, results | 8383 passed, 5 xfailed (sha256 `3f3c9f58939b91db`) |

One ID contains the old name, and is renamed with jef's agreement:
`tests.test_stubs::test_jefscad_reexports_resolve_in_the_stub` becomes
`test_jef_scad_reexports_resolve_in_the_stub`. Map it back before comparing hashes.

## How

The default set ran one file per process, six at a time, with `test_boolean_transform.py`
(it compares timings) and `test_grid.py` (it starts its own workers) each alone: 4 min 32 s.
The grid then ran by itself: 13 min 26 s. Every process wrote `--junitxml=<file>.xml`. The
IDs are JUnit's `classname::name`, so these hashes can't be compared with those in
`r8a-base.md`. This script makes the lists and hashes: `python ids.py <prefix> <xml>...`.

```python
import sys, hashlib, xml.etree.ElementTree as E

ids, results = [], []
for path in sys.argv[2:]:
    for case in E.parse(path).iter("testcase"):
        key = f"{case.get('classname')}::{case.get('name')}"
        outcome = "passed"
        for t in case:
            if t.tag in ("failure", "error"):
                outcome = "failed"
            elif t.tag == "skipped":
                outcome = "xfailed" if t.get("type") == "pytest.xfail" else "skipped"
        ids.append(key)
        results.append(f"{key} {outcome}")
for name, lines in (("ids", ids), ("results", results)):
    text = "\n".join(sorted(lines)) + "\n"
    open(f"{sys.argv[1]}.{name}", "w").write(text)
    print(name, len(lines), hashlib.sha256(text.encode()).hexdigest()[:16])
```
