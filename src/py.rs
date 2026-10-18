//! PyO3 bindings. Python sees only this module (through the thin
//! `python/jefscad/` wrapper), never the kernel internals.

use pyo3::prelude::*;

/// The `jefscad._jefscad` extension module.
#[pymodule]
fn _jefscad(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", crate::VERSION)?;
    Ok(())
}
