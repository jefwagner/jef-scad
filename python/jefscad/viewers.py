"""Offline anywidget viewers for `Path2D` and `Mesh`.

No CDN, WebGL, or external JS is used. `Path2DViewer` builds inline SVG;
`MeshViewer` paints triangles on a 2D canvas with painter sorting.
"""

from __future__ import annotations

import anywidget
import traitlets

import jefscad as js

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

export default {
  render({model, el}){
    const W = model.get("width"), H = model.get("height");
    const wrap = document.createElement("div");
    wrap.style.cssText = `position:relative;width:${W}px;height:${H}px;background:#fff;`;
    const canvas = document.createElement("canvas");
    canvas.width = W; canvas.height = H;
    canvas.style.cssText = "display:block;cursor:grab;";
    const bar = document.createElement("div");
    bar.style.cssText = "position:absolute;left:8px;top:8px;font:12px sans-serif;color:#333;background:rgba(255,255,255,.85);padding:4px 6px;border-radius:4px;";
    wrap.appendChild(canvas); wrap.appendChild(bar); el.appendChild(wrap);
    const ctx = canvas.getContext("2d");
    let yaw = -0.6, pitch = 0.5, zoom = 1.0, wire = true, drag = null;

    const redraw = () => {
      const m = model.get("_mesh") || {};
      const verts = m.vertices || [], tris = m.triangles || [];
      ctx.clearRect(0,0,W,H);
      ctx.fillStyle = "#fafafa"; ctx.fillRect(0,0,W,H);
      if(!verts.length){ bar.textContent = "empty mesh"; return; }
      let lo=[1e30,1e30,1e30], hi=[-1e30,-1e30,-1e30];
      for(const v of verts){ for(let i=0;i<3;i++){ lo[i]=Math.min(lo[i],v[i]); hi[i]=Math.max(hi[i],v[i]); } }
      const c = [(lo[0]+hi[0])/2,(lo[1]+hi[1])/2,(lo[2]+hi[2])/2];
      const diag = Math.hypot(hi[0]-lo[0],hi[1]-lo[1],hi[2]-lo[2]) || 1;
      const scale = Math.min(W,H)*0.42/diag*zoom;
      const cy=Math.cos(yaw), sy=Math.sin(yaw), cp=Math.cos(pitch), sp=Math.sin(pitch);
      const proj = v => {
        const x=v[0]-c[0], y=v[1]-c[1], z=v[2]-c[2];
        const x1 = cy*x - sy*y, y1 = sy*x + cy*y;
        const y2 = cp*y1 - sp*z, z2 = sp*y1 + cp*z;
        return [W/2 + x1*scale, H/2 - y2*scale, z2];
      };
      const pv = verts.map(proj);
      const faces = tris.map((t,i) => {
        const a=verts[t[0]], b=verts[t[1]], d=verts[t[2]];
        const n = norm(cross(sub(b,a), sub(d,a)));
        const depth = (pv[t[0]][2]+pv[t[1]][2]+pv[t[2]][2])/3;
        return {t, n, depth, i};
      });
      faces.sort((a,b)=>a.depth-b.depth);
      const light = norm([0.35,0.45,0.82]);
      for(const f of faces){
        const [i,j,k] = f.t;
        const shade = Math.min(1, 0.35 + 0.65*Math.abs(dot(f.n, light)));
        const fill = `rgb(${Math.round(120+90*shade)},${Math.round(150+80*shade)},${Math.round(210)})`;
        ctx.beginPath();
        ctx.moveTo(pv[i][0], pv[i][1]);
        ctx.lineTo(pv[j][0], pv[j][1]);
        ctx.lineTo(pv[k][0], pv[k][1]);
        ctx.closePath();
        ctx.fillStyle = fill; ctx.fill();
        if(wire){ ctx.strokeStyle = "rgba(20,40,80,.35)"; ctx.lineWidth = 0.6; ctx.stroke(); }
      }
      bar.textContent = `${verts.length} vertices, ${tris.length} triangles`;
    };

    canvas.addEventListener("mousedown", e => { drag = {x:e.clientX, y:e.clientY}; canvas.style.cursor="grabbing"; });
    window.addEventListener("mouseup", () => { drag = null; canvas.style.cursor="grab"; });
    canvas.addEventListener("mousemove", e => {
      if(!drag) return;
      yaw += (e.clientX-drag.x)*0.01;
      pitch = Math.max(-1.55, Math.min(1.55, pitch + (e.clientY-drag.y)*0.01));
      drag = {x:e.clientX, y:e.clientY};
      redraw();
    });
    canvas.addEventListener("wheel", e => { e.preventDefault(); zoom *= (e.deltaY<0?1.1:0.9); redraw(); }, {passive:false});
    canvas.addEventListener("dblclick", () => { yaw=-0.6; pitch=0.5; zoom=1.0; redraw(); });
    canvas.addEventListener("keydown", e => { if(e.key==="w"||e.key==="W"){ wire=!wire; redraw(); } });
    canvas.tabIndex = 0;
    model.on("change:_mesh", redraw);
    redraw();
  }
}
"""


def _path_payload(path) -> dict:
    return path.to_payload()


def _mesh_payload(mesh) -> dict:
    if isinstance(mesh, str):
        mesh = js.read_stl(mesh)
    normals = mesh.normals
    return {
        "vertices": [list(v) for v in mesh.vertices],
        "triangles": [list(t) for t in mesh.triangles],
        "normals": [list(n) for n in normals] if normals else [],
    }


class Path2DViewer(anywidget.AnyWidget):
    """Render a `Path2D` as inline SVG, offline."""

    _esm = _PATH_JS
    _path = traitlets.Dict().tag(sync=True)
    width = traitlets.Int(600).tag(sync=True)
    height = traitlets.Int(400).tag(sync=True)

    def __init__(self, path: "js.Path2D", width: int = 600, height: int = 400):
        super().__init__(_path=_path_payload(path), width=width, height=height)


class MeshViewer(anywidget.AnyWidget):
    """Render a `Mesh` (or STL path) on a 2D canvas, offline."""

    _esm = _MESH_JS
    _mesh = traitlets.Dict().tag(sync=True)
    width = traitlets.Int(700).tag(sync=True)
    height = traitlets.Int(500).tag(sync=True)

    def __init__(self, mesh, width: int = 700, height: int = 500):
        super().__init__(_mesh=_mesh_payload(mesh), width=width, height=height)
