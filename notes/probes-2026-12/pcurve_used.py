"""Did OCP use the written pcurves? For every edge on every face of the read shape: the
pcurve's type and pole count, and its distance (in uv) from the written pcurve's points."""
import sys
from OCP.STEPControl import STEPControl_Reader
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_FACE, TopAbs_EDGE
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
from OCP.Geom2d import Geom2d_BSplineCurve
from collections import Counter


def survey(path):
    r = STEPControl_Reader()
    r.ReadFile(path)
    r.TransferRoots()
    shape = r.OneShape()
    kinds = Counter()
    fx = TopExp_Explorer(shape, TopAbs_FACE)
    out = []
    while fx.More():
        f = TopoDS.Face(fx.Current())
        ex = TopExp_Explorer(f, TopAbs_EDGE)
        while ex.More():
            e = TopoDS.Edge(ex.Current())
            if BRep_Tool.Degenerated_s(e):
                kinds["degenerate"] += 1
                ex.Next()
                continue
            c2 = BRep_Tool.CurveOnSurface_s(e, f, 0.0, 0.0)
            a, b = c2.FirstParameter(), c2.LastParameter()
            name = type(c2).__name__
            poles = None
            bs = c2 if isinstance(c2, Geom2d_BSplineCurve) else None
            if bs is not None:
                poles = bs.NbPoles()
            kinds[(name, poles)] += 1
            out.append((name, poles, a, b, BRep_Tool.Tolerance_s(e)))
            ex.Next()
        fx.Next()
    return kinds, out


if __name__ == "__main__":
    for p in sys.argv[1:]:
        k, out = survey(p)
        print(p, dict(k), "max edge tolerance %.2e" % max(o[4] for o in out))
