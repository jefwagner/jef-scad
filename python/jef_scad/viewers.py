"""Offline anywidget viewers for `Path2D` and `Mesh`.

Nothing is loaded from the network. `Path2DViewer` builds inline SVG;
`MeshViewer` draws with WebGL, or on a 2D canvas where there is none.
"""

from __future__ import annotations

import json
import math
import os

try:
    import anywidget
    import traitlets
except ImportError as error:
    raise ImportError(
        'jef_scad.viewers needs the "viewer" extra: pip install "jef-scad[viewer]"'
    ) from error

try:
    import msgpack
except ImportError:  # pragma: no cover - fallback path is tested explicitly
    msgpack = None

import jef_scad as js

_PATH_JS = r"""
function esc(x){return x.toFixed(4)}

function toSvgPath(contours, bounds, W, H, pad){
  const [lo, hi] = bounds;
  const w = Math.max(hi[0]-lo[0], 1e-9);
  const h = Math.max(hi[1]-lo[1], 1e-9);
  const s = Math.min((W-2*pad)/w, (H-2*pad)/h);
  const X = x => pad + (x-lo[0])*s;
  const Y = y => H - pad - (y-lo[1])*s;
  let d = "";
  for(const c of contours){
    let started = false;
    for(const seg of c.segments){
      if(seg.type === "line"){
        if(!started){ d += `M ${esc(X(seg.p0[0]))} ${esc(Y(seg.p0[1]))} `; started = true; }
        d += `L ${esc(X(seg.p1[0]))} ${esc(Y(seg.p1[1]))} `;
      } else if(seg.type === "quad"){
        if(!started){ d += `M ${esc(X(seg.p0[0]))} ${esc(Y(seg.p0[1]))} `; started = true; }
        d += `Q ${esc(X(seg.p1[0]))} ${esc(Y(seg.p1[1]))} ${esc(X(seg.p2[0]))} ${esc(Y(seg.p2[1]))} `;
      } else if(seg.type === "cubic"){
        if(!started){ d += `M ${esc(X(seg.p0[0]))} ${esc(Y(seg.p0[1]))} `; started = true; }
        d += `C ${esc(X(seg.p1[0]))} ${esc(Y(seg.p1[1]))} ${esc(X(seg.p2[0]))} ${esc(Y(seg.p2[1]))} ${esc(X(seg.p3[0]))} ${esc(Y(seg.p3[1]))} `;
      } else if(seg.type === "arc"){
        const [cx, cy] = seg.center;
        const a0 = seg.t0, a1 = seg.t1;
        const sx = cx + seg.radius*Math.cos(a0), sy = cy + seg.radius*Math.sin(a0);
        const ex = cx + seg.radius*Math.cos(a1), ey = cy + seg.radius*Math.sin(a1);
        if(!started){ d += `M ${esc(X(sx))} ${esc(Y(sy))} `; started = true; }
        const large = Math.abs(a1-a0) > Math.PI ? 1 : 0;
        d += `A ${esc(seg.radius*s)} ${esc(seg.radius*s)} 0 ${large} 0 ${esc(X(ex))} ${esc(Y(ey))} `;
      }
    }
    if(c.closed) d += "Z ";
  }
  return d;
}

export default {
  render({model, el}){
    const W = model.get("width"), H = model.get("height");
    const box = document.createElement("div");
    box.style.cssText = `width:${W}px;height:${H}px;background:#fff;`;
    el.appendChild(box);
    const draw = () => {
      const p = model.get("_path") || {};
      if(!p.contours){ box.innerHTML = ""; return; }
      const d = toSvgPath(p.contours, p.bounds, W, H, 20);
      const [lo, hi] = p.bounds;
      box.innerHTML = `<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" xmlns="http://www.w3.org/2000/svg">
        <rect width="${W}" height="${H}" fill="#fafafa"/>
        <path d="${d}" fill="#8ab4f8" fill-rule="evenodd" stroke="#1a3b6b" stroke-width="1.2"/>
        <text x="10" y="18" font-size="12" fill="#333">bounds [${esc(lo[0])}, ${esc(lo[1])}] .. [${esc(hi[0])}, ${esc(hi[1])}]</text>
      </svg>`;
    };
    model.on("change:_path", draw);
    draw();
  }
}
"""

_MESH_JS = r"""
function norm(v){const l=Math.hypot(v[0],v[1],v[2])||1;return [v[0]/l,v[1]/l,v[2]/l]}
function sub(a,b){return [a[0]-b[0],a[1]-b[1],a[2]-b[2]]}
function cross(a,b){return [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
function dot(a,b){return a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}

function asU8(x){
  if(x instanceof Uint8Array) return x;
  if(x instanceof ArrayBuffer) return new Uint8Array(x);
  if(x && x.buffer instanceof ArrayBuffer) return new Uint8Array(x.buffer, x.byteOffset || 0, x.byteLength || x.buffer.byteLength);
  if(Array.isArray(x)) return new Uint8Array(x);
  if(typeof x === "string" && x.length){
    const raw = atob(x), out = new Uint8Array(raw.length);
    for(let i=0;i<raw.length;i++) out[i] = raw.charCodeAt(i);
    return out;
  }
  return new Uint8Array(0);
}

function decodeMsgpack(data){
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  const text = new TextDecoder();
  let pos = 0;
  const u8 = () => data[pos++];
  const u16 = () => { const v = view.getUint16(pos); pos += 2; return v; };
  const u32 = () => { const v = view.getUint32(pos); pos += 4; return v; };
  const u64 = () => { const v = Number(view.getBigUint64(pos)); pos += 8; return v; };
  const i8 = () => { const v = view.getInt8(pos); pos += 1; return v; };
  const i16 = () => { const v = view.getInt16(pos); pos += 2; return v; };
  const i32 = () => { const v = view.getInt32(pos); pos += 4; return v; };
  const i64 = () => { const v = Number(view.getBigInt64(pos)); pos += 8; return v; };
  const f32 = () => { const v = view.getFloat32(pos); pos += 4; return v; };
  const f64 = () => { const v = view.getFloat64(pos); pos += 8; return v; };
  const str = n => { const v = text.decode(data.subarray(pos, pos + n)); pos += n; return v; };
  const bin = n => { const v = data.subarray(pos, pos + n); pos += n; return v; };
  const arr = n => { const out = new Array(n); for(let i=0;i<n;i++) out[i] = read(); return out; };
  const map = n => { const out = {}; for(let i=0;i<n;i++){ const k = read(); out[k] = read(); } return out; };
  const read = () => {
    const b = u8();
    if(b <= 0x7f) return b;
    if(b >= 0xe0) return b - 0x100;
    if((b & 0xf0) === 0x80) return map(b & 0x0f);
    if((b & 0xf0) === 0x90) return arr(b & 0x0f);
    if((b & 0xe0) === 0xa0) return str(b & 0x1f);
    switch(b){
      case 0xc0: return null;
      case 0xc2: return false;
      case 0xc3: return true;
      case 0xc4: return bin(u8());
      case 0xc5: return bin(u16());
      case 0xc6: return bin(u32());
      case 0xca: return f32();
      case 0xcb: return f64();
      case 0xcc: return u8();
      case 0xcd: return u16();
      case 0xce: return u32();
      case 0xcf: return u64();
      case 0xd0: return i8();
      case 0xd1: return i16();
      case 0xd2: return i32();
      case 0xd3: return i64();
      case 0xd9: return str(u8());
      case 0xda: return str(u16());
      case 0xdb: return str(u32());
      case 0xdc: return arr(u16());
      case 0xdd: return arr(u32());
      case 0xde: return map(u16());
      case 0xdf: return map(u32());
      default: throw new Error(`unsupported MessagePack byte ${b.toString(16)}`);
    }
  };
  return read();
}

function readMeshPayload(model){
  const packed = asU8(model.get("_mesh_msgpack"));
  if(packed.length) return decodeMsgpack(packed);
  const text = model.get("_mesh_json") || "";
  return text ? JSON.parse(text) : {};
}

function sceneFromPayload(m){
  const verts = [];
  const rawVerts = m.vertices || [];
  for(let i=0;i+2<rawVerts.length;i+=3) verts.push([rawVerts[i],rawVerts[i+1],rawVerts[i+2]]);

  const tris = [];
  const rawTris = m.triangles || [];
  for(let i=0;i+2<rawTris.length;i+=3) tris.push([rawTris[i],rawTris[i+1],rawTris[i+2]]);

  const faceNormals = [];
  const rawNormals = m.face_normals || [];
  for(let i=0;i+2<rawNormals.length;i+=3) faceNormals.push([rawNormals[i],rawNormals[i+1],rawNormals[i+2]]);
  if(faceNormals.length !== tris.length){
    faceNormals.length = 0;
    for(const t of tris){
      const a=verts[t[0]], b=verts[t[1]], c=verts[t[2]];
      faceNormals.push(norm(cross(sub(b,a),sub(c,a))));
    }
  }

  const cornerNormals = [];
  const rawCornerNormals = m.corner_normals || [];
  for(let i=0;i+2<rawCornerNormals.length;i+=3) cornerNormals.push([rawCornerNormals[i],rawCornerNormals[i+1],rawCornerNormals[i+2]]);
  if(cornerNormals.length !== tris.length*3) cornerNormals.length = 0;

  const featureEdges = [];
  const rawFeatures = m.feature_edges || [];
  for(let i=0;i+1<rawFeatures.length;i+=2) featureEdges.push([rawFeatures[i],rawFeatures[i+1]]);

  const colors = [];
  const rawColors = m.colors || [];
  for(let i=0;i+3<rawColors.length;i+=4) colors.push([rawColors[i],rawColors[i+1],rawColors[i+2],rawColors[i+3]]);
  if(colors.length !== tris.length) colors.length = 0;

  let lo = [1e30,1e30,1e30], hi = [-1e30,-1e30,-1e30];
  if((m.bbox || []).length >= 6){
    lo = [m.bbox[0],m.bbox[1],m.bbox[2]];
    hi = [m.bbox[3],m.bbox[4],m.bbox[5]];
  } else {
    for(const v of verts){ for(let i=0;i<3;i++){ lo[i]=Math.min(lo[i],v[i]); hi[i]=Math.max(hi[i],v[i]); } }
  }
  const center = [(lo[0]+hi[0])/2,(lo[1]+hi[1])/2,(lo[2]+hi[2])/2];
  const diag = Math.hypot(hi[0]-lo[0],hi[1]-lo[1],hi[2]-lo[2]) || 1;
  const featureSet = new Set();
  for(const [a,b] of featureEdges) featureSet.add(a < b ? `${a}:${b}` : `${b}:${a}`);
  return {
    verts, tris, faceNormals, cornerNormals, colors, featureEdges, featureSet,
    closed: m.closed === true,
    lo, hi, center, diag,
  };
}

function uniqueTriangleEdges(tris){
  const seen = new Set(), out = [];
  for(const t of tris){
    for(let k=0;k<3;k++){
      const a = t[k], b = t[(k+1)%3];
      const key = a < b ? `${a}:${b}` : `${b}:${a}`;
      if(seen.has(key)) continue;
      seen.add(key);
      out.push([a,b]);
    }
  }
  return out;
}

function lineData(edges, verts){
  const out = [];
  for(const [a,b] of edges){
    const va = verts[a], vb = verts[b];
    if(!va || !vb) continue;
    out.push(va[0],va[1],va[2], vb[0],vb[1],vb[2]);
  }
  return new Float32Array(out);
}

function triangleData(scene){
  const pos = [], nrm = [], col = [];
  const useCornerNormals = scene.cornerNormals.length === scene.tris.length*3;
  const useColors = scene.colors.length === scene.tris.length;
  for(let i=0;i<scene.tris.length;i++){
    const t = scene.tris[i], faceNormal = scene.faceNormals[i] || [0,0,1];
    const color = useColors ? scene.colors[i] : [0,0,0,0];
    for(let k=0;k<3;k++){
      const vi = t[k], v = scene.verts[vi];
      const n = useCornerNormals ? scene.cornerNormals[i*3+k] : faceNormal;
      pos.push(v[0],v[1],v[2]);
      nrm.push(n[0],n[1],n[2]);
      col.push(color[0],color[1],color[2],color[3]);
    }
  }
  return {positions:new Float32Array(pos), normals:new Float32Array(nrm), colors:new Float32Array(col)};
}


const DEFAULT_CAMERA = Object.freeze({
  yaw: -Math.PI / 4,
  pitch: Math.atan(1 / Math.sqrt(2)),
  zoom: 1.0,
});
const DEFAULT_LIGHT = Object.freeze([-0.35, 0.45, 0.82]);

function copyCamera(camera){
  return {yaw:camera.yaw, pitch:camera.pitch, zoom:camera.zoom};
}

function clampCamera(camera){
  const c = camera || {};
  const yaw = Number.isFinite(c.yaw) ? Number(c.yaw) : DEFAULT_CAMERA.yaw;
  const pitch = Number.isFinite(c.pitch) ? Number(c.pitch) : DEFAULT_CAMERA.pitch;
  const zoom = Number.isFinite(c.zoom) ? Number(c.zoom) : DEFAULT_CAMERA.zoom;
  return {
    yaw,
    pitch: Math.max(-Math.PI/2, Math.min(Math.PI/2, pitch)),
    zoom: Math.max(0.1, Math.min(10, zoom)),
  };
}

function cameraBasis(camera){
  const cy = Math.cos(camera.yaw), sy = Math.sin(camera.yaw);
  const cp = Math.cos(camera.pitch), sp = Math.sin(camera.pitch);
  return {
    right: [-sy, cy, 0],
    up: [-sp*cy, -sp*sy, cp],
    depth: [cp*cy, cp*sy, sp],
  };
}

function projectOffset(point, center, basis){
  const x = point[0]-center[0], y = point[1]-center[1], z = point[2]-center[2];
  return [
    basis.right[0]*x + basis.right[1]*y + basis.right[2]*z,
    basis.up[0]*x + basis.up[1]*y + basis.up[2]*z,
    basis.depth[0]*x + basis.depth[1]*y + basis.depth[2]*z,
  ];
}

function fitScale(scene, camera, W, H){
  if(!scene.verts.length) return 1.0;
  const basis = cameraBasis(camera);
  let minx = Infinity, maxx = -Infinity, miny = Infinity, maxy = -Infinity;
  for(const v of scene.verts){
    const p = projectOffset(v, scene.center, basis);
    minx = Math.min(minx, p[0]); maxx = Math.max(maxx, p[0]);
    miny = Math.min(miny, p[1]); maxy = Math.max(maxy, p[1]);
  }
  const pad = Math.max(16, 0.08*Math.min(W, H));
  const w = Math.max(maxx-minx, 1e-9), h = Math.max(maxy-miny, 1e-9);
  return Math.min((W-2*pad)/w, (H-2*pad)/h);
}

function viewLightToWorld(light, camera){
  const b = cameraBasis(camera);
  return norm([
    b.right[0]*light[0] + b.up[0]*light[1] + b.depth[0]*light[2],
    b.right[1]*light[0] + b.up[1]*light[1] + b.depth[1]*light[2],
    b.right[2]*light[0] + b.up[2]*light[1] + b.depth[2]*light[2],
  ]);
}

function worldLight(camera, mode){
  return mode === "world" ? norm([...DEFAULT_LIGHT]) : viewLightToWorld(DEFAULT_LIGHT, camera);
}

function createCameraController({model, canvas, getScene, redraw}){
  const initial = clampCamera(model.get("camera") || DEFAULT_CAMERA);
  let camera = copyCamera(initial);
  let fit = fitScale(getScene(), camera, canvas.width, canvas.height);
  let drag = null, userInteracted = false, wheelTimer = null;

  const sync = () => {
    const payload = copyCamera(camera);
    model.set("camera", payload);
    if(typeof model.save_changes === "function") model.save_changes();
    if(typeof model.send === "function") model.send({type:"camera", camera:payload});
  };
  const redrawNow = () => redraw(camera, fit);

  const fitNow = () => {
    fit = fitScale(getScene(), camera, canvas.width, canvas.height);
    camera.zoom = 1.0;
    userInteracted = true;
    redrawNow();
    sync();
  };

  const reset = () => {
    camera = copyCamera(initial);
    fit = fitScale(getScene(), camera, canvas.width, canvas.height);
    userInteracted = true;
    redrawNow();
    sync();
  };

  const sceneChanged = () => {
    if(!userInteracted){
      fit = fitScale(getScene(), camera, canvas.width, canvas.height);
    }
    redrawNow();
  };

  const syncWheel = () => {
    if(wheelTimer !== null) clearTimeout(wheelTimer);
    wheelTimer = setTimeout(() => { wheelTimer = null; sync(); }, 250);
  };

  canvas.addEventListener("mousedown", e => {
    drag = {x:e.clientX, y:e.clientY};
    canvas.style.cursor = "grabbing";
  });
  window.addEventListener("mouseup", () => {
    if(!drag) return;
    drag = null;
    canvas.style.cursor = "grab";
    sync();
  });
  canvas.addEventListener("mousemove", e => {
    if(!drag) return;
    camera.yaw -= (e.clientX-drag.x)*0.01;
    camera.pitch = Math.max(-Math.PI/2, Math.min(Math.PI/2, camera.pitch + (e.clientY-drag.y)*0.01));
    drag = {x:e.clientX, y:e.clientY};
    userInteracted = true;
    redrawNow();
  });
  canvas.addEventListener("wheel", e => {
    e.preventDefault();
    camera.zoom = Math.max(0.1, Math.min(10, camera.zoom * (e.deltaY < 0 ? 1.1 : 0.9)));
    userInteracted = true;
    redrawNow();
    syncWheel();
  }, {passive:false});
  canvas.addEventListener("dblclick", reset);

  return {
    getCamera: () => copyCamera(camera),
    getFitScale: () => fit,
    fit: fitNow,
    reset,
    sceneChanged,
    redraw: redrawNow,
    sync,
  };
}

function createFitButton(controller){
  const button = document.createElement("button");
  button.textContent = "Fit";
  button.title = "Fit the mesh to the view";
  button.style.cssText = "position:absolute;right:8px;top:8px;font:12px sans-serif;color:#233;background:rgba(255,255,255,.9);border:1px solid #9ab;border-radius:4px;padding:4px 8px;cursor:pointer;";
  button.addEventListener("click", e => {
    e.preventDefault();
    e.stopPropagation();
    controller.fit();
  });
  return button;
}

function compileShader(gl, type, source){
  const sh = gl.createShader(type);
  gl.shaderSource(sh, source);
  gl.compileShader(sh);
  if(!gl.getShaderParameter(sh, gl.COMPILE_STATUS)){
    console.error("jef-scad viewer shader:", gl.getShaderInfoLog(sh));
    gl.deleteShader(sh);
    return null;
  }
  return sh;
}

function makeProgram(gl, vsSource, fsSource){
  const vs = compileShader(gl, gl.VERTEX_SHADER, vsSource);
  const fs = compileShader(gl, gl.FRAGMENT_SHADER, fsSource);
  if(!vs || !fs){ if(vs) gl.deleteShader(vs); if(fs) gl.deleteShader(fs); return null; }
  const program = gl.createProgram();
  gl.attachShader(program, vs);
  gl.attachShader(program, fs);
  gl.linkProgram(program);
  gl.deleteShader(vs); gl.deleteShader(fs);
  if(!gl.getProgramParameter(program, gl.LINK_STATUS)){
    console.error("jef-scad viewer program:", gl.getProgramInfoLog(program));
    gl.deleteProgram(program);
    return null;
  }
  return program;
}

const MESH_VERTEX_SHADER = `
attribute vec3 a_position;
attribute vec3 a_normal;
attribute vec4 a_color;
uniform vec3 u_center;
uniform vec2 u_canvas;
uniform float u_cos_yaw;
uniform float u_sin_yaw;
uniform float u_cos_pitch;
uniform float u_sin_pitch;
uniform float u_scale;
uniform float u_diag;
uniform float u_depth_bias;
varying vec3 v_normal;
varying vec4 v_color;
void main(){
  vec3 p = a_position - u_center;
  float vx = -u_sin_yaw*p.x + u_cos_yaw*p.y;
  float vy = -u_sin_pitch*u_cos_yaw*p.x - u_sin_pitch*u_sin_yaw*p.y + u_cos_pitch*p.z;
  float vz = u_cos_pitch*u_cos_yaw*p.x + u_cos_pitch*u_sin_yaw*p.y + u_sin_pitch*p.z;
  float sx = u_canvas.x*0.5 + vx*u_scale;
  float sy = u_canvas.y*0.5 - vy*u_scale;
  float ndc_x = (sx / u_canvas.x)*2.0 - 1.0;
  float ndc_y = 1.0 - (sy / u_canvas.y)*2.0;
  float ndc_z = -vz / u_diag + u_depth_bias;
  gl_Position = vec4(ndc_x, ndc_y, ndc_z, 1.0);
  v_normal = a_normal;
  v_color = a_color;
}
`;

const MESH_FRAGMENT_SHADER = `
precision mediump float;
varying vec3 v_normal;
varying vec4 v_color;
uniform vec3 u_light;
void main(){
  vec3 n = normalize(v_normal);
  float shade = min(1.0, 0.35 + 0.65*abs(dot(n, u_light)));
  if(v_color.a > 0.5){
    gl_FragColor = vec4(v_color.rgb * shade, 1.0);
  } else {
    vec3 base = vec3(120.0/255.0, 150.0/255.0, 210.0/255.0);
    vec3 add = vec3(90.0/255.0, 80.0/255.0, 0.0);
    gl_FragColor = vec4(base + add*shade, 1.0);
  }
}
`;

const LINE_FRAGMENT_SHADER = `
precision mediump float;
uniform vec3 u_color;
void main(){ gl_FragColor = vec4(u_color, 1.0); }
`;

function createWebGLRenderer(model, W, H, initialScene){
  const wrap = document.createElement("div");
  wrap.style.cssText = `position:relative;width:${W}px;height:${H}px;background:#fff;`;
  const canvas = document.createElement("canvas");
  canvas.width = W; canvas.height = H;
  canvas.style.cssText = "display:block;cursor:grab;";
  const bar = document.createElement("div");
  bar.style.cssText = "position:absolute;left:8px;top:8px;font:12px sans-serif;color:#333;background:rgba(255,255,255,.85);padding:4px 6px;border-radius:4px;";
  bar.title = "Drag to orbit · Wheel to zoom · Double-click to reset";
  wrap.appendChild(canvas); wrap.appendChild(bar);

  const gl = canvas.getContext("webgl", {antialias:true, alpha:false})
          || canvas.getContext("experimental-webgl", {antialias:true, alpha:false});
  if(!gl) return null;

  const triProgram = makeProgram(gl, MESH_VERTEX_SHADER, MESH_FRAGMENT_SHADER);
  const lineProgram = makeProgram(gl, MESH_VERTEX_SHADER, LINE_FRAGMENT_SHADER);
  if(!triProgram || !lineProgram) return null;

  const triLoc = {
    position: gl.getAttribLocation(triProgram, "a_position"),
    normal: gl.getAttribLocation(triProgram, "a_normal"),
    color: gl.getAttribLocation(triProgram, "a_color"),
  };
  const lineLoc = {
    position: gl.getAttribLocation(lineProgram, "a_position"),
  };
  const triPosBuf = gl.createBuffer();
  const triNrmBuf = gl.createBuffer();
  const triColorBuf = gl.createBuffer();
  const featureBuf = gl.createBuffer();
  const fullBuf = gl.createBuffer();
  let triangleCount = 0, featureCount = 0, fullCount = 0;
  let currentScene = initialScene;
  let wire = true, debugWire = false;

  const common = (program, depthBias, camera, fit) => {
    gl.uniform3f(gl.getUniformLocation(program, "u_center"), currentScene.center[0], currentScene.center[1], currentScene.center[2]);
    gl.uniform2f(gl.getUniformLocation(program, "u_canvas"), W, H);
    gl.uniform1f(gl.getUniformLocation(program, "u_cos_yaw"), Math.cos(camera.yaw));
    gl.uniform1f(gl.getUniformLocation(program, "u_sin_yaw"), Math.sin(camera.yaw));
    gl.uniform1f(gl.getUniformLocation(program, "u_cos_pitch"), Math.cos(camera.pitch));
    gl.uniform1f(gl.getUniformLocation(program, "u_sin_pitch"), Math.sin(camera.pitch));
    gl.uniform1f(gl.getUniformLocation(program, "u_scale"), fit*camera.zoom);
    gl.uniform1f(gl.getUniformLocation(program, "u_diag"), currentScene.diag);
    gl.uniform1f(gl.getUniformLocation(program, "u_depth_bias"), depthBias);
  };

  const rebuildBuffers = () => {
    const tri = triangleData(currentScene);
    gl.bindBuffer(gl.ARRAY_BUFFER, triPosBuf);
    gl.bufferData(gl.ARRAY_BUFFER, tri.positions, gl.STATIC_DRAW);
    gl.bindBuffer(gl.ARRAY_BUFFER, triNrmBuf);
    gl.bufferData(gl.ARRAY_BUFFER, tri.normals, gl.STATIC_DRAW);
    gl.bindBuffer(gl.ARRAY_BUFFER, triColorBuf);
    gl.bufferData(gl.ARRAY_BUFFER, tri.colors, gl.STATIC_DRAW);
    triangleCount = tri.positions.length / 3;

    const feature = lineData(currentScene.featureEdges, currentScene.verts);
    gl.bindBuffer(gl.ARRAY_BUFFER, featureBuf);
    gl.bufferData(gl.ARRAY_BUFFER, feature, gl.STATIC_DRAW);
    featureCount = feature.length / 3;

    const full = lineData(uniqueTriangleEdges(currentScene.tris), currentScene.verts);
    gl.bindBuffer(gl.ARRAY_BUFFER, fullBuf);
    gl.bufferData(gl.ARRAY_BUFFER, full, gl.STATIC_DRAW);
    fullCount = full.length / 3;
  };

  const draw = (camera, fit) => {
    gl.viewport(0,0,W,H);
    gl.clearColor(0.98,0.98,0.98,1.0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.disable(gl.CULL_FACE);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LESS);
    gl.depthMask(true);

    gl.useProgram(triProgram);
    common(triProgram, 0.0, camera, fit);
    const light = worldLight(camera, model.get("lighting") || "camera");
    gl.uniform3f(gl.getUniformLocation(triProgram, "u_light"), light[0], light[1], light[2]);
    gl.bindBuffer(gl.ARRAY_BUFFER, triPosBuf);
    gl.enableVertexAttribArray(triLoc.position);
    gl.vertexAttribPointer(triLoc.position, 3, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ARRAY_BUFFER, triNrmBuf);
    gl.enableVertexAttribArray(triLoc.normal);
    gl.vertexAttribPointer(triLoc.normal, 3, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ARRAY_BUFFER, triColorBuf);
    gl.enableVertexAttribArray(triLoc.color);
    gl.vertexAttribPointer(triLoc.color, 4, gl.FLOAT, false, 0, 0);
    gl.enable(gl.POLYGON_OFFSET_FILL);
    gl.polygonOffset(1.0, 1.0);
    gl.drawArrays(gl.TRIANGLES, 0, triangleCount);
    gl.disableVertexAttribArray(triLoc.color);
    gl.disable(gl.POLYGON_OFFSET_FILL);

    const drawLines = debugWire || wire;
    if(drawLines && (debugWire ? fullCount : featureCount) > 0){
      gl.useProgram(lineProgram);
      common(lineProgram, 0.0005, camera, fit);
      gl.uniform3f(gl.getUniformLocation(lineProgram, "u_color"), 0.08, 0.16, 0.31);
      gl.bindBuffer(gl.ARRAY_BUFFER, debugWire ? fullBuf : featureBuf);
      gl.enableVertexAttribArray(lineLoc.position);
      gl.vertexAttribPointer(lineLoc.position, 3, gl.FLOAT, false, 0, 0);
      gl.drawArrays(gl.LINES, 0, debugWire ? fullCount : featureCount);
    }
    const mode = debugWire ? "full wire" : (wire ? "feature wire" : "wire off");
    bar.textContent = `${currentScene.verts.length} vertices, ${currentScene.tris.length} triangles, ${mode}`;
  };

  const controls = createCameraController({
    model,
    canvas,
    getScene: () => currentScene,
    redraw: draw,
  });
  wrap.appendChild(createFitButton(controls));

  const reload = () => {
    currentScene = sceneFromPayload(readMeshPayload(model));
    rebuildBuffers();
    controls.sceneChanged();
  };

  canvas.addEventListener("keydown", e => {
    if(e.key === "w"){ wire = !wire; controls.redraw(); }
    else if(e.key === "W"){ debugWire = !debugWire; controls.redraw(); }
  });
  canvas.tabIndex = 0;
  model.on("change:_mesh_msgpack", reload);
  model.on("change:_mesh_json", reload);
  model.on("change:lighting", controls.redraw);
  rebuildBuffers();
  controls.redraw();

  return {wrap, redraw:controls.redraw};
}

function renderCanvas(model, el, W, H, initialScene){
  const wrap = document.createElement("div");
  wrap.style.cssText = `position:relative;width:${W}px;height:${H}px;background:#fff;`;
  const canvas = document.createElement("canvas");
  canvas.width = W; canvas.height = H;
  canvas.style.cssText = "display:block;cursor:grab;";
  const bar = document.createElement("div");
  bar.style.cssText = "position:absolute;left:8px;top:8px;font:12px sans-serif;color:#333;background:rgba(255,255,255,.85);padding:4px 6px;border-radius:4px;";
  bar.title = "Drag to orbit · Wheel to zoom · Double-click to reset";
  wrap.appendChild(canvas); wrap.appendChild(bar); el.appendChild(wrap);
  const ctx = canvas.getContext("2d");
  let scene = initialScene;
  let pending = false, pendingCamera = null, pendingFit = 1;
  let wire = true, debugWire = false;

  const draw = (camera, fit) => {
    const {verts, tris, faceNormals, colors, center, diag, closed, featureSet} = scene;
    ctx.clearRect(0,0,W,H);
    ctx.fillStyle = "#fafafa"; ctx.fillRect(0,0,W,H);
    if(!verts.length){ bar.textContent = "empty mesh"; return; }
    const basis = cameraBasis(camera);
    const scale = fit*camera.zoom;
    const proj = v => {
      const p = projectOffset(v, center, basis);
      return [W/2 + p[0]*scale, H/2 - p[1]*scale, p[2]];
    };
    const pv = verts.map(proj);
    const faces = [];
    for(let i=0;i<tris.length;i++){
      const t = tris[i], n = faceNormals[i] || [0,0,1];
      const nz = dot(n, basis.depth);
      if(closed && nz <= 0) continue;
      const z0 = pv[t[0]][2], z1 = pv[t[1]][2], z2 = pv[t[2]][2];
      faces.push({
        t, n, i,
        minDepth: Math.min(z0,z1,z2),
        depth: (z0+z1+z2)/3,
      });
    }
    faces.sort((a,b) => a.minDepth-b.minDepth || a.depth-b.depth || a.i-b.i);
    const light = worldLight(camera, model.get("lighting") || "camera");
    for(const f of faces){
      const [i,j,k] = f.t;
      const shade = Math.min(1, 0.35 + 0.65*Math.abs(dot(f.n, light)));
      const color = colors.length === tris.length ? colors[f.i] : null;
      const to255 = x => Math.round(255*Math.max(0, Math.min(1, x)));
      const fill = color && color[3] > 0.5
        ? `rgb(${to255(color[0]*shade)},${to255(color[1]*shade)},${to255(color[2]*shade)})`
        : `rgb(${Math.round(120+90*shade)},${Math.round(150+80*shade)},${Math.round(210)})`;
      ctx.beginPath();
      ctx.moveTo(pv[i][0], pv[i][1]);
      ctx.lineTo(pv[j][0], pv[j][1]);
      ctx.lineTo(pv[k][0], pv[k][1]);
      ctx.closePath();
      ctx.fillStyle = fill; ctx.fill();
      if(wire || debugWire){
        ctx.strokeStyle = "rgba(20,40,80,.35)";
        ctx.lineWidth = 0.6;
        for(let e=0;e<3;e++){
          const a = f.t[e], b = f.t[(e+1)%3];
          if(!debugWire){
            const key = a < b ? `${a}:${b}` : `${b}:${a}`;
            if(!featureSet.has(key)) continue;
          }
          ctx.beginPath();
          ctx.moveTo(pv[a][0], pv[a][1]);
          ctx.lineTo(pv[b][0], pv[b][1]);
          ctx.stroke();
        }
      }
    }
    const mode = debugWire ? "full wire" : (wire ? "feature wire" : "wire off");
    bar.textContent = `${verts.length} vertices, ${tris.length} triangles, ${mode} (canvas fallback)`;
  };

  const scheduleDraw = (camera, fit) => {
    pendingCamera = camera;
    pendingFit = fit;
    if(pending) return;
    pending = true;
    requestAnimationFrame(() => {
      pending = false;
      if(pendingCamera) draw(pendingCamera, pendingFit);
    });
  };

  const controls = createCameraController({
    model,
    canvas,
    getScene: () => scene,
    redraw: scheduleDraw,
  });
  wrap.appendChild(createFitButton(controls));

  const reload = () => {
    scene = sceneFromPayload(readMeshPayload(model));
    controls.sceneChanged();
  };
  canvas.addEventListener("keydown", e => {
    if(e.key === "w"){ wire = !wire; controls.redraw(); }
    else if(e.key === "W"){ debugWire = !debugWire; controls.redraw(); }
  });
  canvas.tabIndex = 0;
  model.on("change:_mesh_msgpack", reload);
  model.on("change:_mesh_json", reload);
  model.on("change:lighting", controls.redraw);
  controls.redraw();
}

export { decodeMsgpack, DEFAULT_CAMERA, clampCamera, cameraBasis, projectOffset, fitScale, viewLightToWorld, worldLight };

export default {
  render({model, el}){
    const W = model.get("width"), H = model.get("height");
    const scene = sceneFromPayload(readMeshPayload(model));
    const webgl = model.get("force_canvas") === true
      ? null
      : createWebGLRenderer(model, W, H, scene);
    if(webgl){
      el.appendChild(webgl.wrap);
      webgl.redraw();
    } else {
      renderCanvas(model, el, W, H, scene);
    }
  }
}
"""


DEFAULT_CAMERA = {
    "yaw": -math.pi / 4,
    "pitch": math.atan(1 / math.sqrt(2)),
    "zoom": 1.0,
}
"""Where `MeshViewer` looks from at first: yaw -π/4, pitch atan(1/√2), zoom 1."""


def _normalize_camera(camera) -> dict:
    if camera is None:
        return dict(DEFAULT_CAMERA)
    if not isinstance(camera, dict):
        raise ValueError("camera must be a dict")
    allowed = set(DEFAULT_CAMERA)
    unknown = set(camera) - allowed
    if unknown:
        raise ValueError(f"unknown camera keys: {sorted(unknown)}")
    merged = dict(DEFAULT_CAMERA)
    for key, value in camera.items():
        if isinstance(value, bool) or not isinstance(value, (int, float)):
            raise ValueError(f"camera[{key!r}] must be a finite number")
        value = float(value)
        if not math.isfinite(value):
            raise ValueError(f"camera[{key!r}] must be a finite number")
        merged[key] = value
    merged["pitch"] = max(-math.pi / 2, min(math.pi / 2, merged["pitch"]))
    merged["zoom"] = max(0.1, min(10.0, merged["zoom"]))
    return merged


def _path_payload(path) -> dict:
    return path.to_payload()


def _mesh_payload(mesh) -> dict:
    if isinstance(mesh, (str, os.PathLike)):
        mesh = js.read_stl(mesh)
    elif isinstance(mesh, js.Node):
        mesh = mesh.mesh()
    if not hasattr(mesh, "to_viewer_payload"):
        raise TypeError("MeshViewer expects a Mesh, Node, or STL path")
    return mesh.to_viewer_payload()


def _encode_mesh_payload(payload: dict) -> tuple[bytes, str]:
    if msgpack is not None:
        try:
            return msgpack.packb(payload, use_bin_type=True), ""
        except Exception:
            pass
    return b"", json.dumps(payload, separators=(",", ":"), allow_nan=False)


class Path2DViewer(anywidget.AnyWidget):
    """Shows a `Path2D` in a notebook, as SVG. `width` and `height` are in pixels."""

    _esm = _PATH_JS
    _path = traitlets.Dict().tag(sync=True)
    width = traitlets.Int(600).tag(sync=True)
    height = traitlets.Int(400).tag(sync=True)

    def __init__(self, path: "js.Path2D", width: int = 600, height: int = 400):
        super().__init__(_path=_path_payload(path), width=width, height=height)


class MeshViewer(anywidget.AnyWidget):
    """Shows a `Mesh`, a `Node` or an STL file (its path) in a notebook, to turn and zoom.

    Drag to turn it, use the wheel to zoom, and double-click to go back. `w` shows and hides
    the part's edges, `W` the edges of every triangle.

    - `width`, `height`: in pixels.
    - `camera`: a dict with any of `yaw` and `pitch`, in radians, and `zoom`.
    - `lighting`: `"camera"` keeps the light with the viewer, `"world"` with the part.
    - `force_canvas`: draw without WebGL.
    """

    _esm = _MESH_JS
    _mesh_msgpack = traitlets.Bytes().tag(sync=True)
    _mesh_json = traitlets.Unicode("").tag(sync=True)
    width = traitlets.Int(700).tag(sync=True)
    height = traitlets.Int(500).tag(sync=True)
    force_canvas = traitlets.Bool(False).tag(sync=True)
    camera = traitlets.Dict().tag(sync=True)
    lighting = traitlets.Unicode("camera").tag(sync=True)

    def __init__(
        self,
        mesh,
        width: int = 700,
        height: int = 500,
        force_canvas: bool = False,
        camera: dict | None = None,
        lighting: str = "camera",
    ):
        if lighting not in ("camera", "world"):
            raise ValueError("lighting must be 'camera' or 'world'")
        packed, fallback = _encode_mesh_payload(_mesh_payload(mesh))
        super().__init__(
            _mesh_msgpack=packed,
            _mesh_json=fallback,
            width=width,
            height=height,
            force_canvas=force_canvas,
            camera=_normalize_camera(camera),
            lighting=lighting,
        )
        self.on_msg(self._handle_camera_message)

    def _handle_camera_message(self, _widget, content, _buffers) -> None:
        if isinstance(content, dict) and content.get("type") == "camera":
            camera = content.get("camera")
            if isinstance(camera, dict):
                self.camera = _normalize_camera(camera)

    def get_camera(self) -> dict:
        """Return a copy of the current camera dict."""
        return dict(self.camera)
