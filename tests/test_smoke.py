"""M0 harness smoke test: the compiled extension imports and is versioned."""

import jef_scad


def test_import_and_version():
    assert jef_scad.__version__ == "0.1.0"
    assert "__version__" in jef_scad.__all__
