"""The vendored viewer modules are valid ES modules (offline, no CDN)."""

import base64
import json
import pathlib
import shutil
import subprocess

import msgpack
import pytest

from jef_scad import viewers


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


def test_mesh_viewer_js_has_camera_controls():
    assert "createCameraController" in viewers._MESH_JS
    assert "fitScale" in viewers._MESH_JS
    assert "createFitButton" in viewers._MESH_JS
    assert '"camera"' in viewers._MESH_JS
    assert "save_changes" in viewers._MESH_JS
    assert "model.send" in viewers._MESH_JS
    assert "lighting" in viewers._MESH_JS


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


@pytest.mark.skipif(shutil.which("node") is None, reason="node not available")
def test_camera_math_top_bottom_fit_and_lighting(tmp_path):
    module = tmp_path / "mesh.mjs"
    module.write_text(viewers._MESH_JS)
    script = f"""
import {{
  DEFAULT_CAMERA, clampCamera, cameraBasis, projectOffset, fitScale,
  viewLightToWorld
}} from {json.dumps(module.as_uri())};
function check(ok, message) {{ if(!ok) throw new Error(message); }}
const d = DEFAULT_CAMERA;
const defaultBasis = cameraBasis(d);
const zUp = projectOffset([0, 0, 1], [0, 0, 0], defaultBasis);
check(zUp[1] > 0.5, "default +z should project upward");

const top = cameraBasis({{yaw: 0, pitch: Math.PI / 2, zoom: 1}});
const topZ = projectOffset([0, 0, 1], [0, 0, 0], top);
check(topZ[2] > 0.99, "top view should have +z toward camera");

const bottom = cameraBasis({{yaw: 0, pitch: -Math.PI / 2, zoom: 1}});
const bottomZ = projectOffset([0, 0, 1], [0, 0, 0], bottom);
check(bottomZ[2] < -0.99, "bottom view should have +z away from camera");

const clamped = clampCamera({{yaw: 100, pitch: 99, zoom: 0.01}});
check(clamped.yaw === 100, "yaw must stay unbounded");
check(clamped.pitch === Math.PI / 2, "pitch upper clamp");
check(clamped.zoom === 0.1, "zoom lower clamp");
const clamped2 = clampCamera({{yaw: -100, pitch: -99, zoom: 100}});
check(clamped2.yaw === -100, "yaw must stay unbounded negative");
check(clamped2.pitch === -Math.PI / 2, "pitch lower clamp");
check(clamped2.zoom === 10, "zoom upper clamp");

const light = viewLightToWorld([-0.35, 0.45, 0.82], d);
const lightLen = Math.hypot(light[0], light[1], light[2]);
check(Math.abs(lightLen - 1) < 1e-9, "world light must be normalized");
check(light[2] > 0, "default light should come from above");

const scene = {{
  verts: [[-1, 0, 0], [1, 0, 0], [0, 1, 0], [0, -1, 0]],
  center: [0, 0, 0],
}};
const W = 100, H = 50;
const fit = fitScale(scene, d, W, H);
const basis = cameraBasis(d);
const pad = Math.max(16, 0.08 * Math.min(W, H));
for(const v of scene.verts){{
  const p = projectOffset(v, scene.center, basis);
  check(Math.abs(p[0] * fit) <= W / 2 - pad + 1e-6, "fit x margin");
  check(Math.abs(p[1] * fit) <= H / 2 - pad + 1e-6, "fit y margin");
}}
console.log("ok");
"""
    result = subprocess.run(
        ["node", "--input-type=module", "-e", script],
        check=True,
        capture_output=True,
        text=True,
    )
    assert result.stdout.strip() == "ok"
