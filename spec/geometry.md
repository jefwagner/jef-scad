# Geometry

All geometry is `f64`. This page fixes parameterizations so the b-rep invariants
and STEP mapping are unambiguous. Every surface/curve exposes the natural domain
stated here.

## 1. Points and matrices

```rust
pub struct Point2 { pub u: f64, pub v: f64 }
pub struct Point3 { pub x: f64, pub y: f64, pub z: f64 }
```

`Point3` supports `+`, `-`, scalar `*`, `dot`, `cross`, `length`, `normalize`
(returns `Option` when length is zero), and `distance`.

`Mat4` is a column-major affine transform:

```rust
pub struct Mat4(pub [f64; 16]);
```

- `identity()`
- `translation(dx, dy, dz)`
- `rotation_x/y/z(angle_rad)`, `rotation_axis(axis, angle_rad)`
- `scaling(sx, sy, sz)`
- `transform_point(Point3)`, `transform_vector(Point3)`
- `inverse() -> Option<Mat4>`
- `a * b` means “apply `b`, then `a`”.

## 2. Curves

### 2.1 2D curves

| Type | Fields | Parameter | `eval(t)` | Domain |
|---|---|---|---|---|
| `Line2` | `p0, p1` | `t` | `p0 + t(p1-p0)` | `[0,1]` |
| `Arc2` | `center, radius, t0, t1` | angle | `center + r(cos t, sin t)` | `[t0,t1]`, `0 < t1-t0 <= 2π` |
| `QuadBezier2` | `p0, p1, p2` | `t` | de Casteljau | `[0,1]` |
| `CubicBezier2` | `p0, p1, p2, p3` | `t` | de Casteljau | `[0,1]` |

All provide `eval(t)`, `dt(t)`, `bbox()`, `length_estimate()`, and
`closest_point(p) -> (t, distance)`. Bezier `dt` is the analytic derivative.
Arc `t` is the angle in radians; `dt = r(-sin t, cos t)`.

A full circle is two arcs (`[0,π]`, `[π,2π]`) or an arc with `t1-t0=2π`; the
kernel MUST handle both. Loops never cross the `0/2π` seam: curves are split at
the seam when built.

`Polyline2` is a builder convenience, not a geometric curve. It is expanded into
`Line2` segments before entering a b-rep.

### 2.2 3D curves

| Type | Fields | `eval(t)` | Domain |
|---|---|---|---|
| `Line3` | `p0, p1` | `p0 + t(p1-p0)` | `[0,1]` |
| `Arc3` | `center, ref_dir, axis, radius, t0, t1` | `c + r(cos t·ref + sin t·(axis×ref))` | `[t0,t1]` |
| `QuadBezier3` | `p0, p1, p2` | de Casteljau | `[0,1]` |
| `CubicBezier3` | `p0, p1, p2, p3` | de Casteljau | `[0,1]` |
| `SsiCurve3` | kernel-produced evaluator | see §6 | inherited |

`Arc3` requires `axis` unit, `ref_dir` unit and perpendicular to `axis`. A
`SsiCurve3` is never authored by the user; it wraps a surface–surface
intersection evaluator (see `boolean-ops.md`).

### 2.3 Curve-global t

An `Edge` stores `(curve, t0, t1)` and start/end vertices at those parameters.
One curve may back many edges. A coedge’s pcurve uses the **same** t-domain:
`surface.eval(pcurve.eval(t)) == curve.eval(t)`.

## 3. Surfaces

All surfaces have `eval(u,v)`, `du`, `dv`, `normal` (unit, `Option` at
degeneracy), and a natural domain. Periodic directions are marked.

### 3.1 Plane

```rust
pub struct Plane { pub p0: Point3, pub u_dir: Point3, pub v_dir: Point3 }
```

`u_dir`, `v_dir` are unit and perpendicular. `normal = u_dir × v_dir`.
`eval(u,v) = p0 + u·u_dir + v·v_dir`. Domain: all of `R²`. STEP: `plane`.

### 3.2 Cylinder

```rust
pub struct Cylinder { pub p0: Point3, pub axis: Point3, pub ref_dir: Point3, pub radius: f64 }
```

`axis` and `ref_dir` unit, perpendicular; `perp = axis × ref_dir`.
`eval(u,v) = p0 + r(cos u·ref_dir + sin u·perp) + v·axis`.
Domain: `u` periodic `[0,2π)`, `v ∈ R`. `normal = cos u·ref_dir + sin u·perp`
(outward for `r > 0`). STEP: `cylindrical_surface`.

### 3.3 Cone

```rust
pub struct Cone { pub apex: Point3, pub axis: Point3, pub ref_dir: Point3,
                  pub half_angle: f64 }
```

`axis` points from apex toward the base; `0 < half_angle < π/2`; `perp = axis ×
ref_dir`; `k = tan(half_angle)`.
`eval(u,v) = apex + v·axis + v·k(cos u·ref_dir + sin u·perp)`, `v > 0`, `u`
periodic. `du = v·k(-sin u·ref + cos u·perp)`;
`dv = axis + k(cos u·ref + sin u·perp)`; `normal = normalize(du × dv)` (outward
for the positive-v side). STEP: `conical_surface`.

### 3.4 Sphere

```rust
pub struct Sphere { pub center: Point3, pub axis: Point3, pub ref_dir: Point3,
                    pub radius: f64 }
```

`axis` is the north pole; `perp = axis × ref_dir`.
`eval(u,v) = center + r(cos v(cos u·ref_dir + sin u·perp) + sin v·axis)`.
Domain: `u` periodic `[0,2π)`, `v ∈ [-π/2, π/2]`. `normal = (eval-center)/r`.
Poles (`v = ±π/2`) are degenerate: `du` is zero there; the normal is still
defined by the limit. Degenerate edges with constant 3D curves and full-uv
pcurves represent the poles. STEP: `spherical_surface`.

### 3.5 Torus

```rust
pub struct Torus { pub center: Point3, pub axis: Point3, pub ref_dir: Point3,
                   pub major_radius: f64, pub minor_radius: f64 }
```

`eval(u,v) = center + (R + r cos v)(cos u·ref + sin u·perp) + r sin v·axis`.
`u,v` periodic. `normal` from `du × dv`. STEP: `toroidal_surface`.

Implemented as a ring torus (`major_radius > minor_radius`). `v` is measured from the outward
radial toward `axis`; an implementation keeps `v` on one branch per face (`v_mid`, the centre of
the tube-angle range the surface is used over) so a face's `v` range is continuous. Horn and
spindle tori are not supported.

### 3.6 Linear extrusion / ruled surface

```rust
pub struct Extrusion {
    pub profile: Curve2Id,     // closed or open; author's uv profile
    pub origin: Point3,        // profile (0,0) in 3D
    pub u_dir: Point3,         // profile x axis
    pub v_dir: Point3,         // profile y axis
    pub dir: Point3,           // extrusion direction (unit)
    pub height: f64,           // extrusion length along dir
}
```

`u_dir`, `v_dir` are unit and perpendicular. `point2(x,y) = origin + x·u_dir +
y·v_dir`. `eval(s,t) = point2(profile.eval(s)) + t·dir`, with `s` the profile’s
curve-global parameter and `t ∈ [0, height]`. `du = profile.dt(s)` mapped to 3D;
`dv = dir`. `normal = normalize(du × dv)` for a CCW profile and `dir = u_dir ×
v_dir`; otherwise orient per the face sense. STEP: `surface_of_linear_extrusion`.

This one surface covers:
- any extrusion of a line/arc/bezier contour set;
- an **elliptic cylinder** (extrusion of an ellipse), which is how non-uniformly
  scaled cylinders are represented (Tier 3);
- the lateral walls of a glyph engraving (Tier 1).

### 3.7 Revolution

**Implemented decomposition.** `js.revolve` does not build a `Revolution` surface for the
profiles it accepts: a profile segment becomes the analytic surface it generates. A line parallel
to the axis is a `Cylinder`, a line perpendicular to it a `Plane` (a disk or an annulus, one face
across the whole sweep), an oblique line a `Cone` (axis `±z`; the chart's `u` runs the other way
round when the cone opens downward), a circular arc centred on the axis a `Sphere` (split at its
equator, poles as in the sphere primitive) and a circular arc centred off the axis (circle clear
of the axis) a `Torus`. A line on the axis makes no face. Curved faces are split into angular spans
of at most pi, so no face wraps its own seam; a sweep short of a full turn adds two planar caps.
Bézier and elliptical profile segments are `Unsupported`; the general `Revolution` surface below
is the Tier 3 design they will use.

```rust
pub struct Revolution {
    pub profile: Curve2Id,       // (r,z) in the half-plane r >= 0
    pub axis_origin: Point3,
    pub axis: Point3,            // unit
    pub ref_dir: Point3,         // unit, perpendicular to axis, r direction at θ=0
    pub angle_rad: f64,          // sweep, (0, 2π] radians
}
```

`perp = axis × ref_dir`. For profile point `(r,z)`:
`P(r,z,θ) = axis_origin + r cos θ·ref_dir + r sin θ·perp + z·axis`.
`eval(s,θ) = P(profile.eval(s).x, profile.eval(s).y, θ)`. Domain: `s` from the
profile curve, `θ ∈ [0, angle_rad]`. `normal` from `du × dv` with the face sense.
STEP: `surface_of_revolution`.

### 3.8 Rational NURBS surface (the affine image of a sphere, a cone or a ring torus)

The NURBS fallback (Tier 3; `notes/design-decisions.md`, "NURBS fallback: scope"), in
`nurbs.rs`. Only the engine creates one, as the image of a circular surface under an
affine map that is not a similarity (§5); there is no Python constructor, no author-supplied
knot vector, no knot insertion, and no control-point or weight editing. Three sources:
a sphere (the image is an **ellipsoid**, gap 4 run 1), a right circular cone (an
**elliptic cone**, run 2) and a ring torus (an **elliptic torus**, run 2). Horn and spindle tori
are not revolved at all (`revolve.md`), so they have no image.

```rust
pub enum NurbsSource { Sphere, Cone { v0: f64, v1: f64 }, Torus { minor: f64, v_mid: f64 } }
pub struct NurbsSurface { pub source: NurbsSource, pub center: Point3, pub ax: [Point3; 3] }
```

`center` is the sphere's or torus's centre or the cone's apex; `ax` the images of the
source vectors that put it in a fixed local form `Q(u, v)`; `eval = center + L Q(u, v)`,
`L = [ax0 ax1 ax2]`, in each source's natural uv:

| source | `ax` (images of) | local form `Q(u, v)` | local implicit `f(q)` |
|---|---|---|---|
| sphere | `r·ref`, `r·perp`, `r·axis` | `(cos v cos u, cos v sin u, sin v)` | `|q|² − 1` |
| cone, half angle `a` | `tan a·ref`, `tan a·perp`, `axis` | `(v cos u, v sin u, v)`, `v ∈ [v0, v1]` the axial distance from the apex | `(ρ − z) / √2` |
| torus `R`, `r` | `R·ref`, `R·perp`, `R·axis` | `((1 + m cos v) cos u, (1 + m cos v) sin u, m sin v)`, `m = r/R < 1` | `|(ρ − 1, z)| − m` |

(`ρ = √(q_x² + q_y²)`, `q = L⁻¹(p − center)`.) The world gradient is `L⁻ᵀ ∇f`; the
distance the marcher and the point-in-solid test use is `f / |∇_p f|`. The rest of this
section states the sphere's case; the cone and the torus follow it with the differences
listed at the end.

`ax` are the images of the source sphere's `r·ref_dir`, `r·perp`, `r·axis`: conjugate
semi-diameters, kept right-handed (`det [ax0 ax1 ax2] > 0`; a reflection negates `ax1` and
reverses `u`, as a sphere's longitude does). With `L = [ax0 ax1 ax2]`:

- **Natural uv** is the source sphere's: `u` the longitude, periodic `[0, 2π)`, `v` the
  latitude `[-π/2, π/2]`, poles degenerate.
  `eval(u,v) = center + cos v (cos u·ax0 + sin u·ax1) + sin v·ax2`; `du`, `dv` and the
  second derivatives are those of the sphere mapped by `L`. So a pcurve on the sphere is
  the same pcurve on its image, and the sphere's face layout (quarter faces, degenerate
  pole edges, seam meridians) carries over unchanged.
- **Implicit equation** (the source's, mapped): `f(p) = |L⁻¹(p - center)|² - 1`, zero on
  the surface, negative inside, dimensionless; `∇f = 2 L⁻ᵀ L⁻¹ (p - center)`. The normal
  is `∇f` normalized (defined at the poles); the distance used by the marcher and the
  point-in-solid test is the first-order `f / |∇f|`.
- **Point inversion** maps the point back by `L⁻¹` and takes the sphere's angles: exact for
  a point of the surface; a point off it goes to the radial projection in the source
  frame. `u = 0` at a pole.
- **The rational B-spline form** is fixed: degree 2 in both directions, 9 × 5 control
  points `center + L·P_ij`, where `P_ij` is the unit circle's four rational quarter arcs
  (corners of the square, weight `cos π/4`) times the meridian's two, with weights the
  products; knots `u: 0,0,0,1,1,2,2,3,3,4,4,4`, `v: 0,0,0,1,1,2,2,2`. On a quarter arc the
  B-spline parameter `s` and the angle `φ` from the arc's start are related by
  `s = √2 τ / (1 + (√2 − 1) τ)`, `τ = tan(φ/2)`; the two forms evaluate the same points
  (`nurbs::tests`, to 1e-12 of the size). The control net's box holds the surface (all
  weights positive); the exact box has half extents `sqrt(Σ_k ax_k,i²)` per axis.
- **Sizes:** the semi-axes are the singular values of `L`; the smallest radius of curvature
  is `b_min² / b_max` (the mesher's deflection step uses it).

STEP: the rational B-spline form, `B_SPLINE_SURFACE_WITH_KNOTS` with
`RATIONAL_B_SPLINE_SURFACE` (the complex entity); its parameters increase with `u` and
`v`, so its natural normal is the kernel's `du × dv` (outward).

- **Building one.** A `sphere` under a map that is not a similarity is built in the frame
  `R = lin⁻¹ U Σ` (`lin linᵀ = U Σ² Uᵀ`; `nurbs::principal_rotation`), a rotation, and its
  b-rep then mapped by the transform (`compiler::build_mapped`, `Context::transform_set`):
  `ax` are then the principal semi-axes and the poles the ends of one, the principal axis
  nearest the image of the sphere's axis (an axis-aligned scale keeps the sphere's frame).
  With poles elsewhere, a reader's projection of an edge passing near a pole onto the
  B-spline form is badly conditioned: OCP's pcurves strayed 8e-3 from their edges, and its
  volume 5e-5 relative. A revolve whose face is a sphere (`rv-arc-on`) is mapped in the
  revolve's own frame.
- **Ellipsoid × plane** is an exact ellipse (`boolean::plane_ellipsoid_ellipse`): the plane
  pulled back by `L⁻¹` cuts the unit sphere in a circle of radius `√(1 − δ²)`, and two
  perpendicular radii of it mapped by `L` are conjugate semi-diameters of the section; the
  principal axes follow (`principal_axes3`). Clipped to both faces as for a sphere, with
  the ends snapped onto a pole the section passes through.
- **Ellipsoid × a curved surface** (a cylinder, a sphere, another ellipsoid, an extrusion
  wall of any profile) is marched (§6.1) through the implicit equation, with no per-pair
  code. Two ellipsoids are one surface (coincident faces, `boolean-ops.md` §7) when their
  centres agree and their forms `L Lᵀ` agree to `1e-9` of the size squared. An ellipsoid
  against a cone or an elliptic cone is marched the same way; against a torus or an
  elliptic torus it is exact when the pair is affinely coaxial and an error otherwise
  (below).
- **Meshing** takes the sphere's rules: the poles are uv singularities, chords across the
  surface between rims are avoided, `u` is periodic, and the pole step uses the smallest
  radius of curvature.

**The elliptic cone.** `v` is the source's axial distance from the apex (the cone's
`v` measured from the apex), `u` periodic; the apex is the one singular point, handled
as the circular cone's (R3). `NurbsSource::Cone` carries the faces' range `v0..v1` (the
cone's own, padded 2%, from `Context::transform_set`), which the rational form needs: 9 × 2
control points, degree 2 × 1, knots `u` as the sphere's and `v: 0,0,1,1` over
`[v0, v1]` (a ruling is linear in `v`). Point inversion is exact on the nappe `z ≥ 0`;
behind the apex or on the axis it has no answer. Building: the cone primitive under a map
that is not a similarity is built turned about its axis by `nurbs::principal_turn` (so
`L(ref) ⊥ L(perp)`; the semi-axes of every section are principal) and then mapped.

- **Elliptic cone × plane** works in the local frame: the plane pulled back by `L⁻¹` cuts
  the circular cone `ρ = z` in a circle (a plane across the axis), an exact ellipse
  mapped back (`boolean::plane_cone_ellipse`); in two rulings (a plane through the apex),
  exact lines (`plane_elliptic_cone_apex_lines`); otherwise in a parabola or a
  hyperbola, marched.
- **Elliptic cone × a curved surface** (a cylinder, a cone, a sphere, an ellipsoid,
  another elliptic cone, an extrusion wall) is marched through the implicit equation, the
  apex handled as R3 handles a circular cone's apex on the other surface.

**The elliptic torus.** `u` and `v` are both periodic; the source torus's branch of `v`
(`v_mid`, centred on the face) is kept, so pcurves carry over. No singular point.
`NurbsSource::Torus { minor }` is the local minor radius `m = r / R`. The rational form:
9 × 9 control points, degree 2 × 2, the unit circle in `u` times the minor circle in `v`
(starting at `v_mid − π`), weights the products. Point inversion takes the source torus's
angles of `L⁻¹(p − center)`. The half extent per axis `i` is
`√(ax0_i² + ax1_i²) + m |(ax0_i, ax1_i, ax2_i)|`. The ray test (`raycast`) solves the
quartic in the local frame with the ray's direction normalized there.

- **Elliptic torus × plane** is marched, with the cases the map keeps exact: a plane across
  the local axis or through it cuts the circular torus in circles (`plane_torus_circles`
  in the local frame), mapped back as ellipses.
- **Affinely coaxial pairs** (§5, decision 4 of the run's goal): an elliptic torus against
  the same map's image of a surface revolved about the same axis (a cylinder, a cone, a
  sphere, a torus; circular or elliptic, as the map makes it) is the image of a coaxial
  pair: `boolean::affine_coaxial_sections` pulls both back by the `L⁻¹` of one of the
  pair's NURBS surfaces (a torus's or an ellipsoid's before a cone's, whose frame also
  stretches the section against the axis), takes
  `coaxial_revolved_circles`' circles (tangent contacts included) and maps them back as
  ellipses. The same rule serves every affinely coaxial revolved pair (an elliptic cone
  with an ellipsoid, two elliptic cones, …).
- **Any other curved surface** against an elliptic torus is an "unsupported surface pair"
  error.
- **Meshing**: `v` is periodic as on a torus; the mesher splits an edge at its uv midpoint
  (always on the face: there is no singularity), and an edge from the outer to the inner
  equator, whose ends are exactly `π` apart in `v`, keeps its branch. Its rims and meridians
  are similar ellipses (images of coaxial circles) and share a sample count, as
  coaxial arcs do, so a face is a structured patch. The elliptic cone's apex is
  a uv singularity where the section's world radius per radian `|du|` is below
  the deflection's length scale (its `v` is not a world length).

## 4. Pcurves

A pcurve is the 2D image of an edge in its face’s surface domain. Parameterization
MUST match the 3D curve’s t exactly:

| Surface | pcurve coordinates |
|---|---|
| Plane | `(u,v)` in the plane basis |
| Cylinder | `(u = angle, v = axial height)` |
| Cone | `(u = angle, v = axial distance from apex)` |
| Sphere | `(u = longitude, v = latitude)` |
| Extrusion | `(u = profile t, v = height along dir)` |
| Revolution | `(u = profile t, v = angle)` |
| Torus | `(u = major angle, v = minor angle)` |

For a plane, constructing a pcurve from a 3D edge is a projection:
`u = (p - p0)·u_dir`, `v = (p - p0)·v_dir`.

## 5. Transforms and surface substitution

A `Transform` node accumulates a `Mat4`. The matrix reaches a primitive as the
compile-time `xform` (the builders apply it once) and reaches a **boolean or select
result** as a *b-rep transform*: the operands are compiled in their own frame (so one
compiled result is shared by every placement), then the compiled b-rep is mapped by `M`.
The rules live in one place, `geom.rs`:

- `Surface::transformed(&self, M) -> Result<(Surface, UvRemap)>`; the new surface `S'`
  satisfies `S'(remap(u, v)) = M · S(u, v)`. `UvRemap` is a per-axis scale/offset (and a
  sign for a reversed direction) of the natural uv: a plane's `u`, `v` and a cylinder's
  height are lengths and scale with the map, an angle does not.
- `Curve3::transformed(&self, M)` for every variant; the edge parameter range never
  changes. A circular arc under a non-conformal map becomes an exact `Ssi` ellipse.
- `Curve2::remapped(&self, &UvRemap)` for every variant (an arc under an unequal axis
  scale becomes an ellipse).
- Face senses flip when `det M < 0` (the surface normal maps to `det(M) M^-T n`);
  tolerances that are lengths scale with the map; topology, colors and provenance are
  untouched.

An unrepresentable surface gives `Unsupported("non-uniform scale of <kind>")` naming the
kind, only if such a face remains in the result (a face the boolean removed does not
count). Every `match` over surfaces and curves is exhaustive: no variant passes through
unchanged. An affine image of a rational NURBS surface is a rational NURBS surface with
the same weights, so a NURBS fallback (Tier 3) makes every row below exact; the signature
of `Surface::transformed` leaves room for it.

| Input | Rigid + uniform scale (and mirror: a similarity) | Non-uniform scale |
|---|---|---|
| Plane, line, bezier, extrusion | transform control points/basis | same (still analytic) |
| Arc | remains arc, radius scaled | an arc under a linear map of the profile plane is an **elliptical arc** (`Curve2::Ellipse`, below); a conformal map keeps a circle |
| Cylinder | axis/ref/radius transformed, height scaled | the same scale in x and y (a rotation times `diag(s, s, sz)`) keeps an exact cylinder (radius `s r`, height `sz h`); otherwise `Extrusion` of an ellipse |
| Cone | axis/ref/half-angle/apex | the same scale in x and y keeps an exact cone; otherwise an **elliptic cone**: the rational NURBS surface (§3.8) in the cone's uv, for any affine map; the face range must be known (a cone of a b-rep always has it) |
| Sphere | center/radius transformed | an **ellipsoid**: the rational NURBS surface (§3.8) in the sphere's uv, for any affine map (an axis-aligned scale, a rotation then a scale, a shear) |
| Ellipsoid, elliptic cone, elliptic torus (§3.8) | center and `ax` mapped | the same (any affine map; a reflection negates `ax1` and reverses `u`) |
| Torus | center/axis/radii transformed | a ring torus: an **elliptic torus** (§3.8) in the torus's uv, for any affine map. Horn and spindle tori are not built (`revolve.md`) |
| Revolved solid | its faces are the cylinder/cone/sphere/torus/plane rows | the rows of its faces, the b-rep mapped (`Context::transform_set`); a full revolve of a rectangle with sides along and across the axis (a tube or puck) is built as the extrusion of an annulus or disc, as a scaled cylinder is, so its walls are elliptic extrusions and its caps planes; an oblique map gives the extrusion's "oblique" error |

A reflection (`det < 0`) is a similarity when it is an isometry, so every analytic row
holds with the sense flipped and every loop reversed; an extrusion's frame becomes
left-handed. The primitive builders take rotations, translations and scales only: a
reflected primitive is the world mirror applied (as a b-rep transform) to the primitive built
at `R * xform`.

**What the rules keep and what they cannot.** The edge parameter is preserved except for one
case. The images of a circle's `ref_dir` and `perp` are *conjugate* semi-diameters `A`, `B` of the
image conic `c + A cos t + B sin t`; when they are orthogonal (a map diagonal in the circle's frame,
a similarity) they are the principal axes and the parameter is unchanged. A rotation followed by an
unequal scale makes them oblique; the principal-axis form `c + A' cos tau + B' sin tau` then has
`tau = t + shift` with `A' = A cos(-shift) + B sin(-shift)`, `B' = -A sin(-shift) + B cos(-shift)`,
`A' . B' = 0` (`principal_axes3` / `principal_axes2`, the same shift as `Ellipse2::from_conjugate`).
`Curve3::transformed_shifted` returns the shift, the edges on that curve get `t0 += shift`,
`t1 += shift`, and every coedge pcurve follows by `c'(t + shift) = R(c(t))`: a `Line2` is re-phased
(extrapolated, it is affine in `t`), an `Arc2`/`Ellipse2` becomes an `Ellipse2` in its principal form
(`rot` carries the rotation), a projected pcurve is rebuilt from the shifted 3D curve; a Bezier or
numeric pcurve cannot shift (they only sit on edges whose shift is 0). The surfaces shift their natural
`u` the same way (`UvRemap::e`): an extrusion wall's profile (`Profile2::mapped`), a cylinder stretched
into an elliptic `Extrusion` whose profile range is `[shift, 2 pi + shift]`. What still has no exact
form: a cylinder whose axis is sheared against its cross-section, a cone, sphere or torus that is not a
similarity, a curved-curved (numeric) intersection curve ending up on an elliptic wall (its
closest-point correction is only good to about 1e-5), a conic pcurve under a uv map that reverses its
orientation. A cylinder stretched unequally across its axis becomes an `Extrusion` of an ellipse over
the height range its faces use. The sense of a face flips exactly when `det(M) * det(R) < 0`, `R` being
the uv remap.

**Extrusions under a linear map.** An extrusion (a profile, a height) accepts any
transform whose linear part maps the extrusion direction to a vector *perpendicular* to
the images of the profile axes (a rotation times a scale along the profile axes; a
rotation times any linear map of the profile plane times a scale along the extrusion
direction): the profile is mapped by the 2x2 part (lines and Béziers by control point; a
circle or ellipse to an ellipse, brought to principal axes through its conjugate
semi-diameters), the height scales by the length of the image of `z`. A map that makes the
extrusion oblique (a shear mixing the extrusion direction with the profile plane) returns
`Unsupported` naming the reason; a reflection is exact (the frame becomes left-handed, the
face senses flip and the loops reverse, see above).

**Elliptical arc segment.** `Ellipse2 { center, rx, ry, rot, t0, t1 }`,
`center + R(rot) (rx cos t, ry sin t)` over the eccentric anomaly `t` (a sweep with
`t1 < t0` is clockwise), carried by `Curve2::Ellipse` and `Profile2::Ellipse`. In 3D the
cap edges are exact `Ssi` ellipses (`Ellipse3` has the same parameter); the bottom edge
of every circular or elliptical segment carries the reversed parameter `s = -t` about
`-w`, so the mirrored cap pcurve is an ordinary conic (`Curve2` cannot express `t -> -t`).
The wall is an elliptic cylinder in natural uv (`u` the eccentric anomaly, `v` the height).

Before Tier 3, applying a breaking transform MUST return
`Unsupported("non-uniform scale of <surface>")` rather than silently
approximating. The dice path needs only translation, rotation, and uniform scale
of cuboids and extrusions.

## 6. Curve types and surface–surface intersection curves

A `Curve3` is chosen by how it can be evaluated, most exact first. Every curve,
authored or kernel-produced, obeys one contract:

- `eval(t)` and `dt(t)` over a domain `[t0, t1]`;
- `split(t0, t1)` and `reversed()` returning curves of the same kind;
- `bbox()` and `closest_point(p)`;
- deterministic evaluation: the same parameter always yields the same point,
  whatever the call order and whichever incident face is asking.

| Kind | Produced by | Representation | pcurve |
|---|---|---|---|
| Authored exact: `Line3`, `Arc3`, `QuadBezier3`, `CubicBezier3` | user, builders, exact affine images | closed-form parameters | analytic where the surface admits one, else sampled |
| Analytic SSI: line, ellipse, isoline/bezier-on-extrusion | plane × cylinder/cone/sphere, plane × extrusion | canonical parameters + domain | analytic on the plane; sampled elsewhere |
| Numeric SSI | any other surface pair (Tier 3 and later) | surface pair + seed + marching spec + cached nodes | by projection onto each surface |
| `Polyline` | last resort, only where `boolean-ops.md` §3.2 permits | nodes | nodes |

SSI curves are kernel-produced variants of `Curve3`:

```rust
pub struct SsiCurve3 {
    pub kind: SsiKind,
    pub t0: f64,
    pub t1: f64,
}

pub enum SsiKind {
    Line(Line3),
    Ellipse(Ellipse3),                                  // plane through cylinder, cone, sphere
    IsolineOnExtrusion { profile: Curve3Id, height: f64 },
    BezierOnExtrusion { profile: Curve3Id, height_fn: [f64; 4] },
    Numeric(NumericSsi),                                // Tier 3
    Polyline(Vec<Point3>),                              // only where boolean-ops.md allows
}

pub struct Ellipse3 {
    pub center: Point3,
    pub normal: Point3,   // unit; plane of the conic
    pub ref_dir: Point3,  // unit, in that plane; major axis
    pub a: f64,           // semi-major
    pub b: f64,           // semi-minor
}
```

`Ellipse3` is parameterised by the eccentric anomaly:
`center + a·cos t·ref_dir + b·sin t·(normal × ref_dir)`. `a == b` is a circle.

**Parabola and hyperbola** (a plane–cone section at or beyond the critical angle)
are `Unsupported` until the numeric SSI curve lands. They must not be
approximated by a polyline edge.

### 6.1 Numeric SSI curves

The general case — an elliptic cone (a non-uniformly scaled cone, carried as a
constrained NURBS surface) against an ellipsoid, say — has no closed-form
parameterisation, and the `uv` of a NURBS surface is neither arc-length nor
necessarily monotone along the intersection. Such a curve is defined as a
numeric procedure rather than a formula:

```rust
pub struct NumericSsi {
    pub surface_a: SurfaceId,
    pub surface_b: SurfaceId,
    pub seed: Point3,               // a point on both surfaces
    pub seed_dir: Point3,           // unit tangent at the seed; fixes the direction
    pub closed: bool,               // returned to the seed before hitting a boundary
    pub nodes: Vec<(f64, Point3)>,  // marched at creation, cached for determinism
}
```

Rules:

- **March in 3D, not in `uv`.** The tangent is `normalize(n_a(p) × n_b(p))`, and
  the parameter is arc length along the marched nodes, so `eval` is stable.
- **Correct every step.** After predicting along the tangent, correct by Newton
  until the point's residual against **both** surfaces is below
  `eps_rel · ref_scale`. That bound is what lets two incident faces evaluate the
  shared edge identically; it is the watertightness argument, not a nicety.
- **Seeds** come from the existing machinery: edge–face intersection points,
  face-boundary sampling, silhouette points, and the points where a boundary
  edge of either face crosses the other surface (stepped off the boundary into
  both faces). A numeric SSI without a seed is
  undefined; the caller supplies the first one it finds.
- **Degeneracy.** If `|n_a × n_b| < angular_tolerance` the tangent is undefined
  (tangency, a cone apex, a sphere pole). Report a degeneracy; never guess.
- **Termination** is the end condition: a face-boundary crossing, a singular
  point, or a return to the seed (`closed`).
- **Determinism.** Nodes are marched once at creation and cached; `eval`
  corrects locally from the nearest cached node, so the same `t` always yields
  the same point.
- **Pcurves** are obtained by projecting evaluated points onto each surface; no
  exact `uv` form is claimed for a numeric curve.

Exact variants required per tier, and the surface-pair selection table, are in
`boolean-ops.md` §3.2.

## 7. Tolerance

```rust
pub struct Tolerance { pub eps_rel: f64, pub abs_floor: f64 }

impl Default for Tolerance {
    fn default() -> Self { Self { eps_rel: 1e-10, abs_floor: 1e-12 } }
}

pub fn fuzzy_eq(a: f64, b: f64, ref_scale: f64, tol: &Tolerance) -> bool {
    (a - b).abs() <= tol.eps_rel * ref_scale.max(tol.abs_floor)
}
```

- `abs_floor` is a **minimum reference scale** (a denormal/underflow guard), not
  a minimum snap distance. The effective minimum comparison distance is
  `eps_rel * abs_floor`.
- One `eps_rel` covers positions and orientations.
- Angular comparison uses the well-conditioned angle
  `atan2(|u×v|, u·v) ∈ [0,π]`, unit vectors, `ref_scale = 1.0`, so the threshold
  is `eps_rel` radians. Never use `acos(u·v)` near alignment.
- `fuzzy_angle_eq(u, v, tol)` returns false if either vector has near-zero
  length; that is degeneracy, handled explicitly, not by tolerance.

### 7.1 `ref_scale` conventions

`ref_scale` is a local feature size, derived inside the algorithm:

| Context | `ref_scale` |
|---|---|
| `pip2d` | contour-set bbox diagonal |
| ray–surface, PIS | solid bbox diagonal |
| DCEL/arrangement | face uv-domain bbox diagonal |
| edge split / snap | max(edge chord length, bbox diagonal) |
| volume/area comparisons | expected magnitude of the quantity |

Never add a per-entity tolerance. Never pass a raw coordinate magnitude as
`ref_scale`; use a size that reflects the local feature.

## 8. Predicates

```rust
pub enum Sign { Neg, Zero, Pos }
pub fn sign_of(x: f64) -> Sign;
pub fn orient2d(a: Point2, b: Point2, c: Point2) -> Sign;
pub fn orient3d(a: Point3, b: Point3, c: Point3, d: Point3) -> Sign;
```

- `orient2d` returns the sign of the signed area of `(b-a, c-a)`.
- `orient3d` returns the sign of `det[b-a, c-a, d-a]`.
- Implementation now: naive `f64` determinant. `Zero` only when the computed
  determinant is exactly `0.0`.
- **No tolerance inside a predicate.** Callers that need “too close to call”
  measure distance separately and then snap/retry.
- The signatures are the seam for a later adaptive-exact implementation. No
  caller may read a magnitude from a predicate.

## 9. `pip2d` — 2D point-in-polygon-with-holes

```rust
pub enum Containment { Inside, Outside, OnBoundary }

pub fn classify(point: Point2, path: &PathData, tol: &Tolerance)
    -> Result<Containment, JefscadError>;
pub fn contains(point: Point2, path: &PathData, tol: &Tolerance) -> bool;
```

- Even-odd rule over all contours (outer + holes). `PathData` is the immutable
  contour-set value (the Python `Path2D` handle resolves to one); `pip2d` does not
  know about the authoring arena.
- `ref_scale` = path bbox diagonal.
- **On-boundary** is checked first: distance from the point to any contour
  segment <= `eps_rel * ref_scale`. For a bezier, use the closest-point solve
  (§10). If on-boundary, return `OnBoundary` immediately.
- Otherwise cast a ray from the point in a fixed direction and count crossings
  with each contour:
  - line/arc: analytic.
  - quadratic/cubic bezier: solve the ray–bezier polynomial, keep roots in the
    segment’s t-range on the correct ray half-line.
- Fixed direction sequence (deterministic, no PRNG):
  `[(1,0), (0.70710678,0.70710678), (0,1), (-0.70710678,0.70710678),
    (-1,0), (-0.70710678,-0.70710678), (0,-1), (0.70710678,-0.70710678)]`.
- Degeneracy detection: crossing at a contour vertex, crossing tangent to a
  segment, or a crossing parameter within tolerance of a segment endpoint.
  Retry the next direction. If all eight are degenerate, return
  `Degenerate("pip2d: no non-degenerate ray")`.
- Crossing parity: even = `Outside`, odd = `Inside`.

## 10. Root finding and closest point

Implement in `geom.rs`:

- `roots_quadratic(a,b,c) -> Vec<f64>` — real roots, deduped within
  `eps_rel * scale`.
- `roots_cubic(a,b,c,d) -> Vec<f64>` — real roots via the trigonometric/Cardano
  method, deduped.
- `segment_ray_intersection` for line and arc.
- `bezier_ray_intersections` — form the polynomial `cross(ray_dir, B(t)-origin)`
  and solve; keep `t ∈ [0,1]` and ray parameter `s > 0`.
- `closest_point_on_curve(curve, p)` — analytic for line/arc; for beziers, sample
  at 16–32 points, then refine the best interval by golden-section/Newton on
  squared distance. Return `(t, distance)` with the best `t` clamped to the
  domain. Accuracy target: `1e-9 * ref_scale` for tolerance decisions.
- `curve_bbox(curve)` — control-point hull for beziers, exact for line/arc.

These helpers are shared by `pip2d`, `raycast`, `pis`, and the boolean clipping.
They are unit-tested directly, not only through higher layers.
