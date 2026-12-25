"""Decision 3's probe, part 1 (2026-12-18, step-pcurves run): export G-5's lens
(`sphere:sphere:intersection:overlap:none`), read it back through OCP, and write OCP's own
STEP of the shape for reference. Run from the repo root: `python pcurve_lens.py OUTDIR`.
Then `pcurve_probe.py OUTDIR/lens.step OUTDIR/lens-pc.step N` writes pcurves with N
samples, and `pcurve_used.py FILES` lists the pcurves OCP holds. See
`notes/pcurves-probe.md`."""
import math, os, sys
sys.path.insert(0, "tests")
import jefscad as js
from ocp_support import read_step
from OCP.STEPControl import STEPControl_Writer, STEPControl_AsIs
off = (0.31, 0.23, 0.17)
d = math.dist((0,0,0), off); r = 0.5
exact = math.pi*(4*r+d)*(2*r-d)**2/12
n = js.intersection(js.sphere(0.5), js.sphere(0.5).translate(*off))
outdir = sys.argv[1]
out = os.path.join(outdir, "lens.step")
n.export_step(out)
shape, solids, vol = read_step(out)
print("ours: solids", solids, "vol", vol, "exact", exact, "rel", (vol-exact)/exact)
w = STEPControl_Writer(); w.Transfer(shape, STEPControl_AsIs); w.Write(os.path.join(outdir, "lens-ocp.step"))
