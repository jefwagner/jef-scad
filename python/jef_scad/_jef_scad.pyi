"""jef-scad's compiled kernel: CSG nodes, 2D paths, meshes and colors.

Import these names from `jef_scad`, which re-exports them. All angles are radians,
lengths are model units, and points are `(x, y, z)` tuples. A file path is a `str` or an
`os.PathLike[str]`, such as `pathlib.Path`. Errors are `ValueError` (invalid or
unsupported input) and `RuntimeError` (a degenerate case, topology, I/O).

Hand-written; `tests/test_stubs.py` keeps it in step with the module
(`spec/python-api.md` §9).
"""

from collections.abc import Sequence
from os import PathLike
from typing import Any, Literal, NotRequired, Self, TypeAlias, TypedDict, final

_Point2: TypeAlias = tuple[float, float]
_Point3: TypeAlias = tuple[float, float, float]
_Path: TypeAlias = str | PathLike[str]

__all__ = [
    "__version__",
    "Color",
    "Path2D",
    "Node",
    "Mesh",
    "cuboid",
    "cylinder",
    "cone",
    "sphere",
    "convex_hull",
    "select_largest",
    "select_closest_to",
    "select_contains",
    "extrude",
    "revolve",
    "pyramid",
    "font_glyph",
    "font_text",
    "difference",
    "union",
    "intersection",
    "read_stl",
    "read_obj",
]

__version__: str

class _Face(TypedDict):
    index: int
    solid: int
    surface: str
    normal: _Point3
    center: _Point3
    loops: list[list[_Point3]]

class _Contour(TypedDict):
    segments: list[str]
    closed: bool
    signed_area: float

class _Quality(TypedDict):
    triangle_count: int
    degenerate_triangles: int
    min_angle: float
    max_angle: float
    max_circumradius_to_shortest_edge: float
    max_aspect_ratio: float
    min_edge_length: float
    max_edge_length: float
    total_area: float
    min_angle_away_from_sharp_corners: NotRequired[float]
    sharp_corner_triangles: NotRequired[int]
    sharp_corners: NotRequired[int]

class _LegalizeStats(TypedDict):
    flips: int
    rejected: int
    illegal_remaining: int
    skipped_patches: int

class _RefineStats(TypedDict):
    legalize: _LegalizeStats | None
    inserted: int
    boundary_splits: int
    flipped: int
    rejected: int
    remaining_bad: int
    skipped_patches: int
    exempt: int

@final
class Color:
    """An immutable color, kept in the space it was authored in.

    The spaces are sRGB, OKLab and OKLCh. `repr` is a constructor expression that
    round-trips through `eval`.
    """

    def __new__(cls, r: int, g: int, b: int) -> Self:
        """An 8-bit sRGB color."""

    @staticmethod
    def from_hex(hex: str) -> Color:
        """A color from `"#RRGGBB"`."""

    @staticmethod
    def from_oklab(l: float, a: float, b: float) -> Color:
        """A color in OKLab."""

    @staticmethod
    def from_oklch(l: float, c: float, h_rad: float) -> Color:
        """A color in OKLCh; the hue is in radians."""

    def space(self) -> Literal["srgb", "oklab", "oklch"]:
        """The space the color was authored in."""

    def components(self) -> list[float]:
        """The components in the authored space."""

    def rgb(self) -> tuple[int, int, int]:
        """The display sRGB color, each component 0-255, clamped."""

    def rgb01(self) -> tuple[float, float, float]:
        """The display sRGB color, each component 0-1, clamped."""

    def hex(self) -> str:
        """The display color as `"#rrggbb"`."""

@final
class Path2D:
    """An immutable 2D contour set: outer contours and holes.

    Every builder call returns a new path; the receiver is unchanged. Outer contours
    run counterclockwise and holes clockwise. `repr` is a builder-chain expression
    that round-trips through `eval`.
    """

    def __new__(cls) -> Self:
        """An empty path."""

    def start_contour(self, x: float, y: float) -> Path2D:
        """Start a new contour at (x, y).

        Raises `RuntimeError` if the last contour is still open.
        """

    def line_to(self, x: float, y: float) -> Path2D:
        """Append a line to (x, y)."""

    def quad_to(self, cx: float, cy: float, x: float, y: float) -> Path2D:
        """Append a quadratic Bézier with control point (cx, cy), ending at (x, y)."""

    def cubic_to(
        self, c1x: float, c1y: float, c2x: float, c2y: float, x: float, y: float
    ) -> Path2D:
        """Append a cubic Bézier with control points (c1x, c1y) and (c2x, c2y), ending at (x, y)."""

    def arc_to(
        self, cx: float, cy: float, r: float, start_rad: float, end_rad: float
    ) -> Path2D:
        """Append a circular arc about (cx, cy), counterclockwise from start_rad to end_rad.

        `end_rad - start_rad` must be in (0, 2π]. The arc must start at the current
        point, or `ValueError` is raised.
        """

    def ellipse_arc_to(
        self,
        cx: float,
        cy: float,
        rx: float,
        ry: float,
        rotation: float,
        start_rad: float,
        end_rad: float,
    ) -> Path2D:
        """Append the elliptical arc `center + R(rotation) (rx cos t, ry sin t)`.

        `t` runs from start_rad to end_rad (the eccentric anomaly), by the same sweep
        rule as `arc_to`. The arc must start at the current point.
        """

    def close(self) -> Path2D:
        """Close the open contour with a line back to its start."""

    def finish(self) -> Path2D:
        """Check that every contour is closed with non-zero area; returns this path.

        Raises `ValueError` if not. `extrude` and `revolve` call it themselves.
        """

    def reverse(self, contour_index: int) -> Path2D:
        """The path with one contour's orientation reversed."""

    def translated(self, dx: float, dy: float) -> Path2D:
        """The path moved by (dx, dy)."""

    def scaled(self, s: float) -> Path2D:
        """The path scaled uniformly about the origin."""

    def appended(self, other: Path2D) -> Path2D:
        """This path's contours followed by other's."""

    def area(self) -> float:
        """The sum of the contours' signed areas; 0.0 for an empty path.

        Raises `RuntimeError` if a contour is open.
        """

    def bounds(self) -> tuple[_Point2, _Point2]:
        """`((umin, vmin), (umax, vmax))`; raises `ValueError` for an empty path."""

    def components(self) -> list[Path2D]:
        """Split into single-outer components, each carrying its own holes."""

    def contours(self) -> list[_Contour]:
        """A read-only description of each contour: segment types, closed, signed area."""

    def to_payload(self) -> dict[str, Any]:
        """The geometric payload for `jef_scad.viewers.Path2DViewer`."""

@final
class Node:
    """An immutable handle to a CSG solid.

    Transforms and booleans return new nodes and leave the receiver unchanged.
    Transforms compose in call order. Compiling to a b-rep happens on first use
    (`mesh`, `faces`, the exporters) and is cached.
    """

    def translate(self, dx: float, dy: float, dz: float) -> Node:
        """Move by (dx, dy, dz)."""

    def rotate_x(self, angle_rad: float) -> Node:
        """Rotate about the x axis."""

    def rotate_y(self, angle_rad: float) -> Node:
        """Rotate about the y axis."""

    def rotate_z(self, angle_rad: float) -> Node:
        """Rotate about the z axis."""

    def rotate(self, axis: _Point3, angle_rad: float) -> Node:
        """Rotate about an axis through the origin."""

    def scale(self, sx: float, sy: float | None = None, sz: float | None = None) -> Node:
        """Scale about the origin; `scale(s)` is uniform.

        A negative factor reflects. Where a rotation followed by a non-uniform scale
        would shear a cuboid, cylinder or extrusion, compiling raises `ValueError`.
        """

    def color(self, color: Color) -> Node:
        """The same node with every face colored; a later color replaces it."""

    def mesh(
        self,
        linear_deflection: float | None = None,
        angular_deflection: float | None = None,
        delaunay: bool = False,
    ) -> Mesh:
        """Compile and triangulate the result.

        The deflections default to values from the part's size; `angular_deflection`
        is in radians. `delaunay=True` flips edges toward a Delaunay triangulation.
        Raises `RuntimeError` if a boolean can't be completed or the result is empty.
        """

    def faces(self) -> list[_Face]:
        """A read-only description of each face of the compiled result."""

    def num_solids(self) -> int:
        """Compile and count the result's solids (0, 1 or more)."""

    def contains(self, point: _Point3) -> bool:
        """Whether the point is inside the solid or on its boundary."""

    def export_step(
        self,
        path: _Path,
        units: Literal["mm", "cm", "m", "in"] = "mm",
        name: str | None = None,
    ) -> None:
        """Write the exact b-rep as an AP242 STEP file, not a mesh.

        `units` labels the numbers and never scales them. `name` is the product name
        (printable ASCII; default `"jef-scad"`). An empty result raises `RuntimeError`
        and writes nothing, as in the other exporters. So does a cavity that touches the
        outside along all of its edges, which STEP readers misplace.
        """

    def export_stl(self, path: _Path, binary: bool = True) -> None:
        """Mesh with the default parameters and write STL."""

    def export_obj(self, path: _Path) -> None:
        """Mesh with the default parameters and write OBJ."""

@final
class Mesh:
    """A triangle mesh, from `Node.mesh()` or `read_stl` / `read_obj`."""

    @property
    def vertices(self) -> list[_Point3]:
        """The vertex positions (a copy)."""

    @property
    def triangles(self) -> list[tuple[int, int, int]]:
        """0-based vertex indices, counterclockwise seen from outside."""

    @property
    def normals(self) -> list[_Point3] | None:
        """Per-vertex normals, or None if the mesh has none."""

    @property
    def corner_normals(self) -> list[_Point3] | None:
        """Per-face-vertex normals, three per triangle in triangle order, or None."""

    @property
    def face_colors(self) -> list[Color | None]:
        """One color, or None, per triangle."""

    def volume(self) -> float:
        """The enclosed volume, by the divergence theorem."""

    def signed_volume(self) -> float:
        """The signed enclosed volume; negative if the mesh is inside out."""

    def is_watertight(self) -> bool:
        """Whether every edge is shared by exactly two triangles."""

    def is_manifold(self) -> bool:
        """Whether the mesh is a 2-manifold."""

    def bounds(self) -> tuple[_Point3, _Point3]:
        """`((xmin, ymin, zmin), (xmax, ymax, zmax))`."""

    def quality(self, sharp_corner: float | None = None) -> _Quality:
        """Triangle quality metrics; angles are in radians.

        With `sharp_corner=θ`, also the smallest angle away from b-rep corners
        sharper than θ.
        """

    def legalize(
        self, max_passes: int = 64, max_flips: int = 1000000, planar_only: bool = True
    ) -> _LegalizeStats:
        """Flip interior edges toward Delaunay, in place, without adding vertices."""

    def refine(
        self,
        target_size: float | None = None,
        min_angle: float = ...,
        max_radius_edge: float = 2.0,
        max_insertions: int = 100000,
        allow_boundary_split: bool = False,
        legalize_first: bool = True,
        planar_only: bool = True,
        legalize_curved: bool = False,
        split_brep_edges: bool = False,
    ) -> _RefineStats:
        """Refine the mesh in place by inserting vertices.

        `min_angle` is in radians (default 5π/36, 25°). Curved-surface refinement and
        `split_brep_edges` need a mesh from `Node.mesh()`.
        """

    def export_stl(self, path: _Path, binary: bool = True) -> None:
        """Write STL, binary by default."""

    def export_obj(self, path: _Path) -> None:
        """Write OBJ."""

    def to_viewer_payload(self) -> dict[str, Any]:
        """The payload for `jef_scad.viewers.MeshViewer`."""

def cuboid(dx: float, dy: float, dz: float) -> Node:
    """A box spanning (0, 0, 0) to (dx, dy, dz)."""

def sphere(radius: float) -> Node:
    """A sphere centred at the origin."""

def cylinder(radius: float, height: float) -> Node:
    """A cylinder on the z axis, from z = 0 to z = height."""

def cone(radius: float, height: float) -> Node:
    """A cone with its base at z = 0 and its apex at (0, 0, height)."""

def convex_hull(points: Sequence[_Point3]) -> Node:
    """The convex hull of the points."""

def extrude(path: Path2D, height: float) -> Node:
    """Extrude a profile in the xy plane from z = 0 to z = height."""

def revolve(path: Path2D, angle_rad: float = ...) -> Node:
    """Revolve a profile, drawn as (x, y) = (r, z), about the z axis.

    The default is a full turn; a smaller angle adds two planar end caps. The profile
    is one closed contour with r >= 0, of lines and circular arcs.
    """

def pyramid(path: Path2D, height: float) -> Node:
    """A pyramid over a profile in the xy plane.

    Its apex is at z = height, above the average of the profile's vertices.
    """

def union(*nodes: Node) -> Node:
    """The union of one or more nodes."""

def intersection(*nodes: Node) -> Node:
    """The intersection of one or more nodes; disjoint solids give an empty node."""

def difference(base: Node, *subtractors: Node) -> Node:
    """`base` minus every subtractor."""

def select_largest(node: Node) -> Node:
    """The solid with the largest volume."""

def select_closest_to(node: Node, point: _Point3) -> Node:
    """The solid whose bounding box is closest to the point."""

def select_contains(node: Node, point: _Point3) -> Node:
    """The solid that contains the point, or an empty node.

    Raises `RuntimeError` if the point lies in more than one solid.
    """

def font_glyph(
    font_path: _Path, character: str, target_size: float | None = None, margin: float = 0.0
) -> Path2D:
    """A TTF glyph's outline, with outer contours counterclockwise and holes clockwise.

    With `target_size`, it is scaled so its larger side is
    `target_size * (1 - 2 * margin)` and centred at the origin; otherwise the em is 1.
    """

def font_text(
    font_path: _Path, text: str, target_size: float | None = None, margin: float = 0.0
) -> Path2D:
    """A string's outline, sized like `font_glyph`; a newline starts a new line."""

def read_stl(path: _Path) -> Mesh:
    """Read a binary or ASCII STL file."""

def read_obj(path: _Path) -> Mesh:
    """Read an OBJ file as jef-scad writes it."""
