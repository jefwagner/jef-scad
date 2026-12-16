"""Test-suite configuration: the ``grid`` marker.

The full geometry grid (``test_grid.py::test_grid_cell``) is marked ``grid`` and runs only
when the marker expression asks for it (``pytest -m grid``); the default run takes the
grid's fixed sample instead (``test_grid_sample_cell``).
"""


def pytest_configure(config):
    config.addinivalue_line("markers", "grid: the full geometry grid (run with `pytest -m grid`)")


def pytest_collection_modifyitems(config, items):
    if "grid" in (config.option.markexpr or ""):
        return
    keep, drop = [], []
    for item in items:
        (drop if item.get_closest_marker("grid") else keep).append(item)
    if drop:
        config.hook.pytest_deselected(items=drop)
        items[:] = keep
