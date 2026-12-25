"""Decision 3's probe: write pcurves into G-5's lens by post-processing jefscad's STEP
file, read it back through OCP, and check whether OCP uses the written pcurves.

Handles what the lens needs: CIRCLE edges on SPHERICAL_SURFACE faces, no seams.
"""
import math, re, sys
import numpy as np
from scipy.interpolate import make_interp_spline

TAU = 2 * math.pi
ENT = re.compile(r"^#(\d+) = (.*);$")


def parse(text):
    ents = {}
    for line in text.splitlines():
        m = ENT.match(line)
        if m:
            ents[int(m.group(1))] = m.group(2)
    return ents


def refs(body):
    return [int(x) for x in re.findall(r"#(\d+)", body)]


def args(body):
    inner = body[body.index("(") + 1 : body.rindex(")")]
    return inner


def point(ents, i):
    nums = re.findall(r"[-+0-9.E]+", args(ents[i]).split(",", 1)[1])
    return np.array([float(x) for x in nums])


def placement(ents, i):
    p, a, r = refs(ents[i])
    loc, z, x = point(ents, p), point(ents, a), point(ents, r)
    return loc, z, x, np.cross(z, x)


def radius(body, k=-1):
    return float(args(body).split(",")[k])


class Circle:
    def __init__(self, ents, i):
        self.loc, self.z, self.x, self.y = placement(ents, refs(ents[i])[0])
        self.r = radius(ents[i])

    def eval(self, t):
        return self.loc + self.r * (np.cos(t)[:, None] * self.x + np.sin(t)[:, None] * self.y)

    def param(self, p):
        q = p - self.loc
        return math.atan2(q @ self.y, q @ self.x) % TAU


class Sphere:
    def __init__(self, ents, i):
        self.loc, self.z, self.x, self.y = placement(ents, refs(ents[i])[0])
        self.r = radius(ents[i])

    def uv(self, P):
        q = P - self.loc
        v = np.arcsin(np.clip((q @ self.z) / self.r, -1, 1))
        u = np.arctan2(q @ self.y, q @ self.x)
        return u, v

    def eval(self, u, v):
        return self.loc + self.r * (
            (np.cos(v) * np.cos(u))[:, None] * self.x
            + (np.cos(v) * np.sin(u))[:, None] * self.y
            + np.sin(v)[:, None] * self.z
        )


def real(x):
    s = repr(float(x))
    if "e" in s:
        m, e = s.split("e")
        if "." not in m:
            m += "."
        return f"{m}E{e}"
    return s if "." in s else s + "."


def main(src, dst, nsamp=200):
    text = open(src).read()
    ents = parse(text)
    # edge -> faces (and the face's surface)
    edge_faces = {}
    for fid, body in ents.items():
        if not body.startswith("ADVANCED_FACE"):
            continue
        r = refs(body)
        surf = r[-1]
        for b in r[:-1]:
            lp = refs(ents[b])[0]
            if not ents[lp].startswith("EDGE_LOOP"):
                continue
            for oe in refs(ents[lp]):
                e = refs(ents[oe])[-1]
                edge_faces.setdefault(e, []).append((fid, surf))
    nxt = max(ents) + 1
    new = []

    def add(body):
        nonlocal nxt
        new.append(f"#{nxt} = {body};")
        nxt += 1
        return nxt - 1

    ctx2 = add(
        "( GEOMETRIC_REPRESENTATION_CONTEXT(2) PARAMETRIC_REPRESENTATION_CONTEXT() REPRESENTATION_CONTEXT('2D SPACE','') )"
    )
    # per edge: parameters and uv samples per face (unwrapped); then per face a common branch
    edge_data = {}
    face_mid = {}
    for e, faces in edge_faces.items():
        v0, v1, c, sense = re.match(r"EDGE_CURVE\('',#(\d+),#(\d+),#(\d+),(\.[TF]\.)\)", ents[e]).groups()
        c = int(c)
        assert ents[c].startswith("CIRCLE"), ents[c]
        circ = Circle(ents, c)
        pa = point(ents, refs(ents[int(v0)])[0])
        pb = point(ents, refs(ents[int(v1)])[0])
        if sense == ".F.":
            pa, pb = pb, pa
        ta, tb = circ.param(pa), circ.param(pb)
        if tb <= ta + 1e-12:
            tb += TAU
        assert len({f for f, _ in faces}) == len(faces), "seam: not handled by the probe"
        ts = np.linspace(ta, tb, nsamp)
        P = circ.eval(ts)
        per = {}
        for fid, surf in faces:
            assert ents[surf].startswith("SPHERICAL_SURFACE")
            sph = Sphere(ents, surf)
            u, v = sph.uv(P)
            pole = np.abs(np.abs(v) - math.pi / 2) < 1e-9
            # u at a pole: the neighbour's
            for k in np.where(pole)[0]:
                u[k] = u[k + 1] if k + 1 < len(u) and not pole[k + 1] else u[k - 1]
            u = np.unwrap(u)
            per[fid] = (surf, sph, u, v)
            face_mid.setdefault(fid, []).append(u[len(u) // 2])
        edge_data[e] = (ts, P, per)
    # a face's branch: the circular mean of its edges' middle u
    branch = {f: math.atan2(np.mean(np.sin(m)), np.mean(np.cos(m))) for f, m in face_mid.items()}
    worst = 0.0
    for e, (ts, P, per) in edge_data.items():
        pcs = []
        for fid, (surf, sph, u, v) in per.items():
            k = round((branch[fid] - u[len(u) // 2]) / TAU)
            u = u + k * TAU
            spl = make_interp_spline(ts, np.c_[u, v], k=3)
            # check: the surface along the pcurve against the circle, at dense samples
            tt = np.linspace(ts[0], ts[-1], 4000)
            uv = spl(tt)
            dev = np.max(np.linalg.norm(sph.eval(uv[:, 0], uv[:, 1]) - Circle(ents, int(re.search(r",#(\d+),\.", ents[e]).group(1))).eval(tt), axis=1))
            worst = max(worst, dev)
            knots = spl.t
            ks, ms = [], []
            for kv in knots:
                if ks and kv == ks[-1]:
                    ms[-1] += 1
                else:
                    ks.append(kv)
                    ms.append(1)
            pts = [add(f"CARTESIAN_POINT('',({real(a)},{real(b)}))") for a, b in spl.c]
            bs = add(
                "B_SPLINE_CURVE_WITH_KNOTS('',3,({}),.UNSPECIFIED.,.F.,.F.,({}),({}),.UNSPECIFIED.)".format(
                    ",".join(f"#{p}" for p in pts), ",".join(map(str, ms)), ",".join(real(x) for x in ks)
                )
            )
            dr = add(f"DEFINITIONAL_REPRESENTATION('',(#{bs}),#{ctx2})")
            pcs.append(add(f"PCURVE('',#{surf},#{dr})"))
        c = int(re.search(r",#(\d+),\.[TF]\.\)", ents[e]).group(1))
        sc = add("SURFACE_CURVE('',#%d,(%s),.CURVE_3D.)" % (c, ",".join(f"#{p}" for p in pcs)))
        ents[e] = re.sub(r",#(\d+),(\.[TF]\.)\)$", f",#{sc},\\2)", ents[e])
    out = []
    for line in text.splitlines():
        m = ENT.match(line)
        if m:
            out.append(f"#{m.group(1)} = {ents[int(m.group(1))]};")
        elif line == "ENDSEC;" and out and out[-1].startswith("#"):
            out.extend(new)
            out.append(line)
        else:
            out.append(line)
    open(dst, "w").write("\n".join(out) + "\n")
    print(f"wrote {len(edge_data)} edges, worst pcurve deviation {worst:.3e}")
    return edge_data


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 200)
