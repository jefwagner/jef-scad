"""The vendored viewer modules are valid ES modules (offline, no CDN)."""

import pathlib
import shutil
import subprocess

import pytest

from jefscad import viewers


@pytest.mark.skipif(shutil.which("node") is None, reason="node not available")
def test_viewer_js_parses(tmp_path):
    for name, src in [("path.mjs", viewers._PATH_JS), ("mesh.mjs", viewers._MESH_JS)]:
        p = tmp_path / name
        pathlib.Path(p).write_text(src)
        subprocess.run(["node", "--check", str(p)], check=True)


def test_viewer_js_has_no_network_fetch():
    for src in (viewers._PATH_JS, viewers._MESH_JS):
        assert "http" not in src or "www.w3.org" in src
        assert "fetch(" not in src
        assert "import(" not in src
