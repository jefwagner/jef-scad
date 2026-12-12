"""M0 harness smoke test: the compiled extension imports and is versioned."""

import jefscad


def test_import_and_version():
    assert jefscad.__version__ == "0.1.0"
    assert "__version__" in jefscad.__all__
