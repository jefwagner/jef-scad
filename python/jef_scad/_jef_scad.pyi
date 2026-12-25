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
"""The package's version, such as `"0.1.0"`."""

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

    `Color(r, g, b)` is an 8-bit sRGB color; the static methods make one from a hex string,
    OKLab or OKLCh. `repr` is a constructor expression that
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
        """A read-only description of each contour, as a list of dicts.

        - `segments`: the types of its segments, in order.
        - `closed`: whether it is closed.
        - `signed_area`: positive for a counterclockwise contour, negative for a clockwise one.
        """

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

        `linear_deflection` is the farthest the triangles may be from the true surface, in
        model units; by default, a thousandth of the diagonal of the part's bounding box.
        `angular_deflection` is the largest turn between neighbouring facets of a curved
        face, in radians; by default π/12, 15°. Smaller values give more triangles.
        `delaunay=True` flips edges toward a Delaunay triangulation, without new vertices.
        Raises `RuntimeError` if a boolean can't be completed or the result is empty.
        """

    def faces(self) -> list[_Face]:
        """A read-only description of each face of the compiled result, as a list of dicts.

        - `index`: its position in the list, which the functions in `jef_scad.dice` take.
        - `solid`: the index of the solid it belongs to.
        - `surface`: its kind, such as `"plane"`, `"cylinder"` or `"sphere"`. The flat sides
          of a box or of an extruded polygon say `"extrusion"`.
        - `center`: the middle of a flat face, a point `(x, y, z)`.
        - `normal`: the unit vector out of the solid, for a flat face.
        - `loops`: its outline, then any holes, each a list of points.

        `center` and `normal` say nothing useful about a curved face.
        """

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
        """Mesh with the default parameters and write STL, binary or ASCII.

        To choose the parameters, call `mesh` and export the `Mesh`. STL has no unit and
        no color.
        """

    def export_obj(self, path: _Path) -> None:
        """Mesh with the default parameters and write OBJ, without colors."""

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
        """Whether the triangles are consistently oriented: each edge is used once each way."""

    def bounds(self) -> tuple[_Point3, _Point3]:
        """`((xmin, ymin, zmin), (xmax, ymax, zmax))`."""

    def quality(self, sharp_corner: float | None = None) -> _Quality:
        """Triangle quality, as a dict; angles are in radians.

        The keys are `triangle_count`, `degenerate_triangles` (with no area), `min_angle`,
        `max_angle`, `min_edge_length`, `max_edge_length`, `max_aspect_ratio`,
        `max_circumradius_to_shortest_edge` and `total_area`.

        With `sharp_corner=θ` there are three more: `sharp_corners`, the number of corners
        of the part's own faces sharper than θ; `sharp_corner_triangles`, the triangles in
        them; and `min_angle_away_from_sharp_corners`, the smallest angle of the others.
        """

    def legalize(
        self, max_passes: int = 64, max_flips: int = 1000000, planar_only: bool = True
    ) -> _LegalizeStats:
        """Flip interior edges toward Delaunay, in place, without adding vertices.

        Only flat faces are changed, unless `planar_only=False`. Returns a dict that counts
        the `flips`, the flips `rejected`, the edges left (`illegal_remaining`) and the
        faces left out (`skipped_patches`).
        """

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
        """Refine the mesh in place by inserting vertices, until its triangles are good.

        For a part to print, call `jef_scad.dice.print_mesh`, which chooses these options.

        - `target_size`: the longest edge to leave, in model units; no limit by default.
        - `min_angle`: the smallest angle to accept, in radians (default 5π/36, 25°).
        - `max_radius_edge`: the largest ratio of a triangle's circumradius to its shortest
          edge to accept.
        - `max_insertions`: when to stop adding vertices.
        - `allow_boundary_split`: whether edges on a face's boundary may be split.
        - `legalize_first`: whether to call `legalize` first.
        - `planar_only`: whether to leave curved faces alone.
        - `legalize_curved`: whether to flip edges on curved faces too.
        - `split_brep_edges`: refine all faces together and split the part's own edges where
          that is needed, which keeps the mesh watertight.

        Curved faces and `split_brep_edges` need a mesh from `Node.mesh()`. Returns a dict of
        counts; `remaining_bad` is the number of triangles that still miss the limits, and
        `inserted` the number of new vertices.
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
    """Extrude a profile in the xy plane from z = 0 to z = height.

    The profile is one outline, with any holes. For several outlines, such as a word,
    extrude each of the path's `components()` and unite them. Outlines that overlap (some
    letters with a mark, such as "Ç") are a `ValueError` when the solid is needed.
    """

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
    """The one solid of a result with the largest volume."""

def select_closest_to(node: Node, point: _Point3) -> Node:
    """The one solid of a result whose bounding box is closest to the point."""

def select_contains(node: Node, point: _Point3) -> Node:
    """The one solid of a result that contains the point, or an empty node.

    Raises `RuntimeError` if the point lies in more than one solid.
    """

def font_glyph(
    font_path: _Path, character: str, target_size: float | None = None, margin: float = 0.0
) -> Path2D:
    """The outline of one character of a TrueType font, given the path of its file.

    With `target_size`, it is scaled so its larger side is
    `target_size * (1 - 2 * margin)` and centred at the origin; otherwise the em is 1.
    Outer contours run counterclockwise and holes clockwise, as `extrude` needs. What a
    font holds beside its outlines, such as a single point, is left out.
    """

def font_text(
    font_path: _Path, text: str, target_size: float | None = None, margin: float = 0.0
) -> Path2D:
    """The outline of a string, sized like `font_glyph` over the whole block.

    A newline starts a new line below; lines are centred. A character is an outline of its
    own, so extrude each of the path's `components()` and unite them.
    """

def read_stl(path: _Path) -> Mesh:
    """Read a binary or ASCII STL file."""

def read_obj(path: _Path) -> Mesh:
    """Read an OBJ file as jef-scad writes it."""
