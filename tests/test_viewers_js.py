"""The vendored viewer modules are valid ES modules (offline, no CDN)."""

import base64
import json
import pathlib
import shutil
import subprocess

import msgpack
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


def test_mesh_viewer_js_has_color_attribute():
    assert "a_color" in viewers._MESH_JS
    assert "v_color" in viewers._MESH_JS
    assert "colors" in viewers._MESH_JS


@pytest.mark.skipif(shutil.which("node") is None, reason="node not available")
def test_msgpack_decoder_matches_python(tmp_path):
    payload = {
        "version": 1,
        "numbers": [0, 1, -1, 1.5, 60000],
        "nested": {"ok": True, "none": None, "text": "mesh"},
    }
    packed = base64.b64encode(msgpack.packb(payload, use_bin_type=True)).decode()
    module = tmp_path / "mesh.mjs"
    module.write_text(viewers._MESH_JS)
    script = (
        "import {decodeMsgpack} from " + json.dumps(module.as_uri()) + "; "
        "const b = Uint8Array.from(Buffer.from(" + json.dumps(packed) + ", 'base64')); "
        "console.log(JSON.stringify(decodeMsgpack(b)));"
    )
    result = subprocess.run(
        ["node", "--input-type=module", "-e", script],
        check=True,
        capture_output=True,
        text=True,
    )
    assert json.loads(result.stdout) == payload
