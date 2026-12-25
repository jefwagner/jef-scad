# Third-party licenses in the wheel

Status: current for `Cargo.lock` and Rust 1.100.1, 2026-12-22 (R8a, local half).

The wheel holds one compiled file, the extension, which statically links the crates
below. Their notices ship in the wheel and the sdist as `THIRD-PARTY-LICENSES`. No
crate has a copyleft, missing or unclear license.

## Crates from `Cargo.lock`

| Crate | Declared license | Used under | Role |
|---|---|---|---|
| `pyo3` 0.27.2 | MIT OR Apache-2.0 | MIT | the Python bindings |
| `pyo3-ffi` 0.27.2 | MIT OR Apache-2.0 | MIT | through `pyo3` |
| `libc` 0.2.191 | MIT OR Apache-2.0 | MIT | through `pyo3` |
| `memoffset` 0.9.1 | MIT | MIT | through `pyo3` |
| `once_cell` 1.21.4 | MIT OR Apache-2.0 | MIT | through `pyo3` |
| `portable-atomic` 1.15.0 | Apache-2.0 OR MIT | MIT | through `pyo3` |
| `unindent` 0.2.4 | MIT OR Apache-2.0 | MIT | through `pyo3` |
| `ryu` 1.0.23 | Apache-2.0 OR BSL-1.0 | BSL-1.0 | float formatting |
| `ttf-parser` 0.25.1 | MIT OR Apache-2.0 | MIT | fonts |

`cargo tree` also lists crates that run only at build time and leave no code of their
own in the extension: `heck`, `indoc`, `proc-macro2`, `pyo3-build-config`,
`pyo3-macros`, `pyo3-macros-backend`, `quote`, `syn`, `target-lexicon` and
`unicode-ident`. `Cargo.lock` also has `autocfg` and `rustversion`, which only those and
build scripts use. All are MIT or Apache-2.0, `target-lexicon` with the LLVM exception,
and `unicode-ident` also under Unicode-3.0.

## The Rust standard library

Rust links it into every binary, with the crates it uses for backtraces and hashing.

| Part | Declared license | Used under |
|---|---|---|
| `std`, `core`, `alloc` (Rust 1.100.1) | MIT OR Apache-2.0; Unicode-3.0 for the character tables | MIT, Unicode-3.0 |
| `compiler_builtins`, `libm` | MIT AND Apache-2.0 WITH LLVM-exception | both |
| `addr2line` 0.27.1, `object` 0.39.1 | Apache-2.0 OR MIT | MIT |
| `cfg-if` 1.0.4, `gimli` 0.34.0, `hashbrown` 0.17.1, `libc` 0.2.189 | MIT OR Apache-2.0 | MIT |
| `rustc-demangle` 0.1.28 | MIT/Apache-2.0 | MIT |
| `adler2` 2.0.1 | 0BSD OR MIT OR Apache-2.0 | MIT |
| `memchr` 2.8.3 | Unlicense OR MIT | MIT |
| `miniz_oxide` 0.9.1 | MIT OR Zlib OR Apache-2.0 | MIT |

## Not in the wheel

The test font, `tests/data/DejaVuSans.ttf`, is in the sdist only and keeps its own
note (`tests/data/README.md`). `libgcc_s`, `libm` and `libc` are the system's.

## How the list was made

- `cargo tree -e normal --features extension-module --target all` names the crates for
  every platform, so a crate only some platforms link (`portable-atomic`) is listed.
- The standard library's crates come from `library/Cargo.lock` and
  `library/std/Cargo.toml` at the compiler's commit (`rustc -vV`), and match the
  symbols in the built extension.
- Each notice is the crate's own license file, copied whole.

`tests/test_third_party_licenses.py`, in the fast set, fails when a linked crate is added,
removed or changes version in `Cargo.lock`, or when CI's `RUST_VERSION` isn't the Rust the
notices are for. `Cargo.lock` doesn't say which crates only build, so the test lists them
(`BUILD_ONLY`): add a crate there only if `cargo tree` shows it leaves no code in the
extension. The test can't see one of those become linked.

Redo this when `Cargo.lock` changes. The standard library's versions follow the Rust
toolchain that builds the wheels: CI pins it (`RUST_VERSION` in
`.github/workflows/wheels.yml`), so change the two together.
