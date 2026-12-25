//! PyO3 bindings: immutable authoring handles over a hidden append-only arena.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyList};

use crate::boolean::{BoolOp, boolean};
use crate::brep::Context;
use crate::color::Color;
use crate::compiler::{
    build_cone_exact, build_cuboid, build_cylinder_exact, build_extrusion, build_pyramid,
    build_sphere_exact,
};
use crate::error::{JefScadError, Result};
use crate::export::{export_obj, export_stl, read_obj, read_stl};
use crate::font::{glyph_path, text_path};
use crate::hull::build_convex_hull;
use crate::linalg::{Mat4, Point3};
use crate::mesh::Mesh;
use crate::mesher::{MeshParams, mesh_solid_set};
use crate::path::PathData;
use crate::pis;
use crate::refine::{
    LegalizeOptions, LegalizeStats, RefineOptions, RefineStats, delaunayize_mesh,
    delaunayize_mesh_with_context, refine_mesh, refine_mesh_with_context,
};
use crate::tolerance::Tolerance;

// ---------------------------------------------------------------------------
// Authoring arena
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Primitive {
    Cuboid { dx: f64, dy: f64, dz: f64 },
    Extrude { path: usize, height: f64 },
    Pyramid { path: usize, height: f64 },
    Revolve { path: usize, angle: f64 },
    Cylinder { radius: f64, height: f64 },
    Cone { radius: f64, height: f64 },
    Sphere { radius: f64 },
    Hull { points: Vec<Point3> },
}

#[derive(Clone, Copy, Debug)]
enum SelectKind {
    Largest,
    ClosestTo(Point3),
    Contains(Point3),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum TransformOp {
    Translate { dx: f64, dy: f64, dz: f64 },
    RotateX { angle: f64 },
    RotateY { angle: f64 },
    RotateZ { angle: f64 },
    Rotate { axis: Point3, angle: f64 },
    Scale { sx: f64, sy: f64, sz: f64 },
}

impl TransformOp {
    /// Build the matrix at the AST-to-b-rep boundary. The AST itself stores
    /// commands so diagnostics can reproduce the authored call chain exactly.
    fn to_matrix(self) -> Option<Mat4> {
        Some(match self {
            Self::Translate { dx, dy, dz } => Mat4::translation(dx, dy, dz),
            Self::RotateX { angle } => Mat4::rotation_x(angle),
            Self::RotateY { angle } => Mat4::rotation_y(angle),
            Self::RotateZ { angle } => Mat4::rotation_z(angle),
            Self::Rotate { axis, angle } => Mat4::rotation_axis(axis, angle)?,
            Self::Scale { sx, sy, sz } => Mat4::scaling(sx, sy, sz),
        })
    }
}

#[derive(Clone, Debug)]
enum NodeData {
    Primitive(Primitive),
    Select { child: usize, kind: SelectKind },
    Transform { child: usize, op: TransformOp },
    Boolean { op: BoolOp, children: Vec<usize> },
}

#[derive(Clone, Debug)]
struct NodeEntry {
    data: NodeData,
    color: Option<Color>,
}

#[derive(Default)]
struct AuthoringArena {
    nodes: Vec<NodeEntry>,
    paths: Vec<PathData>,
}

fn arena() -> &'static Mutex<AuthoringArena> {
    static ARENA: OnceLock<Mutex<AuthoringArena>> = OnceLock::new();
    ARENA.get_or_init(|| Mutex::new(AuthoringArena::default()))
}

fn push_entry(entry: NodeEntry) -> usize {
    let mut a = arena().lock().expect("authoring arena poisoned");
    a.nodes.push(entry);
    a.nodes.len() - 1
}

fn push_node(node: NodeData) -> usize {
    push_entry(NodeEntry {
        data: node,
        color: None,
    })
}

fn with_path<T>(id: usize, f: impl FnOnce(&PathData) -> Result<T>) -> Result<T> {
    let a = arena().lock().expect("authoring arena poisoned");
    let path = a
        .paths
        .get(id)
        .ok_or_else(|| JefScadError::InvalidInput("unknown Path2D handle".into()))?;
    f(path)
}

fn store_path(path: PathData) -> usize {
    let mut a = arena().lock().expect("authoring arena poisoned");
    a.paths.push(path);
    a.paths.len() - 1
}

// ---------------------------------------------------------------------------
// Diagnostics
// ---------------------------------------------------------------------------

/// Shortest round-trip float formatting. `ryu` is deliberately used instead of
/// the standard library's `Display` so debug output is concise and stable.
fn fmt_f64(value: f64) -> String {
    if value == 0.0 {
        return "0.0".to_string();
    }
    if value.is_nan() {
        return "float(\"nan\")".to_string();
    }
    if value == f64::INFINITY {
        return "float(\"inf\")".to_string();
    }
    if value == f64::NEG_INFINITY {
        return "float(\"-inf\")".to_string();
    }
    let mut buffer = ryu::Buffer::new();
    buffer.format_finite(value).to_string()
}

fn fmt_bool(value: bool) -> &'static str {
    if value { "True" } else { "False" }
}

fn fmt_point3(point: Point3) -> String {
    format!(
        "({}, {}, {})",
        fmt_f64(point.x),
        fmt_f64(point.y),
        fmt_f64(point.z)
    )
}

fn fmt_transform_call(op: TransformOp, leading_dot: bool) -> String {
    let prefix = if leading_dot { "." } else { "" };
    match op {
        TransformOp::Translate { dx, dy, dz } => format!(
            "{prefix}translate({}, {}, {})",
            fmt_f64(dx),
            fmt_f64(dy),
            fmt_f64(dz)
        ),
        TransformOp::RotateX { angle } => format!("{prefix}rotate_x({})", fmt_f64(angle)),
        TransformOp::RotateY { angle } => format!("{prefix}rotate_y({})", fmt_f64(angle)),
        TransformOp::RotateZ { angle } => format!("{prefix}rotate_z({})", fmt_f64(angle)),
        TransformOp::Rotate { axis, angle } => format!(
            "{prefix}rotate(({}, {}, {}), {})",
            fmt_f64(axis.x),
            fmt_f64(axis.y),
            fmt_f64(axis.z),
            fmt_f64(angle)
        ),
        TransformOp::Scale { sx, sy, sz } if sx == sy && sy == sz => {
            format!("{prefix}scale({})", fmt_f64(sx))
        }
        TransformOp::Scale { sx, sy, sz } => format!(
            "{prefix}scale({}, {}, {})",
            fmt_f64(sx),
            fmt_f64(sy),
            fmt_f64(sz)
        ),
    }
}

fn fmt_color_summary(color: &Color) -> String {
    if color.space() == "srgb" {
        color.hex()
    } else {
        let components = color
            .components()
            .iter()
            .map(|value| fmt_f64(*value))
            .collect::<Vec<_>>()
            .join(", ");
        format!("{}({components})", color.space())
    }
}

fn fmt_hull_points(points: &[Point3], limit: Option<usize>) -> String {
    let shown = limit.unwrap_or(points.len()).min(points.len());
    let mut parts: Vec<String> = points.iter().take(shown).map(|p| fmt_point3(*p)).collect();
    if shown < points.len() {
        parts.push(format!("... (+{} more)", points.len() - shown));
    }
    format!("[{}]", parts.join(", "))
}

fn fmt_path_summary(arena: &AuthoringArena, id: usize) -> String {
    let Some(data) = arena.paths.get(id) else {
        return format!("Path2D(<invalid {id}>)");
    };
    let contours = data.contours.len();
    let segments: usize = data.contours.iter().map(|c| c.segments.len()).sum();
    let closed = !data.has_open_contour();
    let bounds = data
        .bounds()
        .ok()
        .map(|(lo, hi)| {
            format!(
                "(({}, {}), ({}, {}))",
                fmt_f64(lo.u),
                fmt_f64(lo.v),
                fmt_f64(hi.u),
                fmt_f64(hi.v)
            )
        })
        .unwrap_or_else(|| "None".to_string());
    format!(
        "Path2D(contours={contours}, segments={segments}, closed={}, bounds={bounds})",
        fmt_bool(closed)
    )
}

fn fmt_path_inline_summary(arena: &AuthoringArena, id: usize) -> String {
    let Some(data) = arena.paths.get(id) else {
        return format!("<Path2D: invalid {id}>");
    };
    let contours = data.contours.len();
    let segments: usize = data.contours.iter().map(|c| c.segments.len()).sum();
    format!("<Path2D: {contours} contours, {segments} segments>")
}

fn fmt_path_expr(arena: &AuthoringArena, id: usize) -> String {
    let Some(data) = arena.paths.get(id) else {
        return format!("Path2D(<invalid {id}>)");
    };
    if data.contours.is_empty() {
        return "Path2D()".to_string();
    }
    let mut out = String::from("Path2D()");
    for contour in &data.contours {
        out.push_str(&format!(
            ".start_contour({}, {})",
            fmt_f64(contour.start.u),
            fmt_f64(contour.start.v)
        ));
        for segment in &contour.segments {
            match segment {
                crate::geom::Curve2::Line(line) => out.push_str(&format!(
                    ".line_to({}, {})",
                    fmt_f64(line.p1.u),
                    fmt_f64(line.p1.v)
                )),
                crate::geom::Curve2::Arc(arc) => out.push_str(&format!(
                    ".arc_to({}, {}, {}, {}, {})",
                    fmt_f64(arc.center.u),
                    fmt_f64(arc.center.v),
                    fmt_f64(arc.radius),
                    fmt_f64(arc.t0),
                    fmt_f64(arc.t1)
                )),
                crate::geom::Curve2::Ellipse(e) => out.push_str(&format!(
                    ".ellipse_arc_to({}, {}, {}, {}, {}, {}, {})",
                    fmt_f64(e.center.u),
                    fmt_f64(e.center.v),
                    fmt_f64(e.rx),
                    fmt_f64(e.ry),
                    fmt_f64(e.rot),
                    fmt_f64(e.t0),
                    fmt_f64(e.t1)
                )),
                crate::geom::Curve2::Quad(quad) => out.push_str(&format!(
                    ".quad_to({}, {}, {}, {})",
                    fmt_f64(quad.p1.u),
                    fmt_f64(quad.p1.v),
                    fmt_f64(quad.p2.u),
                    fmt_f64(quad.p2.v)
                )),
                crate::geom::Curve2::Cubic(cubic) => out.push_str(&format!(
                    ".cubic_to({}, {}, {}, {}, {}, {})",
                    fmt_f64(cubic.p1.u),
                    fmt_f64(cubic.p1.v),
                    fmt_f64(cubic.p2.u),
                    fmt_f64(cubic.p2.v),
                    fmt_f64(cubic.p3.u),
                    fmt_f64(cubic.p3.v)
                )),
                crate::geom::Curve2::Ssi(_) | crate::geom::Curve2::Numeric(_) => {
                    return fmt_path_inline_summary(arena, id);
                }
            }
        }
        if contour.closed {
            out.push_str(".close()");
        }
    }
    out
}

fn fmt_primitive_expr(arena: &AuthoringArena, primitive: &Primitive) -> String {
    match primitive {
        Primitive::Cuboid { dx, dy, dz } => format!(
            "cuboid(dx={}, dy={}, dz={})",
            fmt_f64(*dx),
            fmt_f64(*dy),
            fmt_f64(*dz)
        ),
        Primitive::Extrude { path, height } => format!(
            "extrude(path={}, height={})",
            fmt_path_expr(arena, *path),
            fmt_f64(*height)
        ),
        Primitive::Pyramid { path, height } => format!(
            "pyramid(path={}, height={})",
            fmt_path_expr(arena, *path),
            fmt_f64(*height)
        ),
        Primitive::Revolve { path, angle } => format!(
            "revolve(path={}, angle_rad={})",
            fmt_path_expr(arena, *path),
            fmt_f64(*angle)
        ),
        Primitive::Cylinder { radius, height } => format!(
            "cylinder(radius={}, height={})",
            fmt_f64(*radius),
            fmt_f64(*height)
        ),
        Primitive::Cone { radius, height } => format!(
            "cone(radius={}, height={})",
            fmt_f64(*radius),
            fmt_f64(*height)
        ),
        Primitive::Sphere { radius } => format!("sphere(radius={})", fmt_f64(*radius)),
        Primitive::Hull { points } => {
            format!("convex_hull(points={})", fmt_hull_points(points, None))
        }
    }
}

fn fmt_primitive_header(arena: &AuthoringArena, primitive: &Primitive) -> String {
    match primitive {
        Primitive::Extrude { path, height } => format!(
            "extrude(path={}, height={})",
            fmt_path_inline_summary(arena, *path),
            fmt_f64(*height)
        ),
        Primitive::Pyramid { path, height } => format!(
            "pyramid(path={}, height={})",
            fmt_path_inline_summary(arena, *path),
            fmt_f64(*height)
        ),
        Primitive::Revolve { path, angle } => format!(
            "revolve(path={}, angle_rad={})",
            fmt_path_inline_summary(arena, *path),
            fmt_f64(*angle)
        ),
        Primitive::Hull { points } => {
            format!("convex_hull(points={})", fmt_hull_points(points, Some(4)))
        }
        _ => fmt_primitive_expr(arena, primitive),
    }
}

fn fmt_node_data_expr(arena: &AuthoringArena, node: &NodeData) -> String {
    match node {
        NodeData::Primitive(primitive) => fmt_primitive_expr(arena, primitive),
        NodeData::Select { child, kind } => match kind {
            SelectKind::Largest => format!("select_largest({})", fmt_node_expr(arena, *child)),
            SelectKind::ClosestTo(point) => format!(
                "select_closest_to({}, {})",
                fmt_node_expr(arena, *child),
                fmt_point3(*point)
            ),
            SelectKind::Contains(point) => format!(
                "select_contains({}, {})",
                fmt_node_expr(arena, *child),
                fmt_point3(*point)
            ),
        },
        NodeData::Transform { child, op } => format!(
            "{}{}",
            fmt_node_expr(arena, *child),
            fmt_transform_call(*op, true)
        ),
        NodeData::Boolean { op, children } => {
            let name = match op {
                BoolOp::Difference => "difference",
                BoolOp::Union => "union",
                BoolOp::Intersection => "intersection",
            };
            let args = children
                .iter()
                .map(|child| fmt_node_expr(arena, *child))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{name}({args})")
        }
    }
}

fn fmt_node_expr(arena: &AuthoringArena, id: usize) -> String {
    let Some(entry) = arena.nodes.get(id) else {
        return format!("Node(<invalid {id}>)");
    };
    let base = fmt_node_data_expr(arena, &entry.data);
    match &entry.color {
        Some(color) => format!("{base}.color({})", color.to_expression()),
        None => base,
    }
}

fn fmt_node_header(arena: &AuthoringArena, id: usize) -> String {
    let Some(entry) = arena.nodes.get(id) else {
        return format!("Node(<invalid {id}>)");
    };
    match &entry.data {
        NodeData::Primitive(primitive) => fmt_primitive_header(arena, primitive),
        NodeData::Select { kind, .. } => match kind {
            SelectKind::Largest => "select_largest".to_string(),
            SelectKind::ClosestTo(point) => {
                format!("select_closest_to({})", fmt_point3(*point))
            }
            SelectKind::Contains(point) => format!("select_contains({})", fmt_point3(*point)),
        },
        NodeData::Transform { .. } => fmt_node_expr(arena, id),
        NodeData::Boolean { op, .. } => match op {
            BoolOp::Difference => "difference".to_string(),
            BoolOp::Union => "union".to_string(),
            BoolOp::Intersection => "intersection".to_string(),
        },
    }
}

fn split_node_chain(arena: &AuthoringArena, id: usize) -> (usize, Vec<TransformOp>, Option<Color>) {
    let mut ops = Vec::new();
    let mut color = None;
    let mut current = id;
    let mut steps = 0;
    while let Some(entry) = arena.nodes.get(current) {
        if color.is_none() {
            color = entry.color.clone();
        }
        let NodeData::Transform { child, op } = &entry.data else {
            break;
        };
        ops.push(*op);
        current = *child;
        steps += 1;
        if steps > arena.nodes.len() {
            break;
        }
    }
    ops.reverse();
    (current, ops, color)
}

fn node_children(arena: &AuthoringArena, id: usize) -> Vec<usize> {
    match arena.nodes.get(id).map(|entry| &entry.data) {
        Some(NodeData::Boolean { children, .. }) => children.clone(),
        Some(NodeData::Select { child, .. }) => vec![*child],
        _ => Vec::new(),
    }
}

fn push_tree_line(out: &mut String, line: &str) {
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(line);
}

fn render_node_tree(
    arena: &AuthoringArena,
    id: usize,
    line_prefix: &str,
    child_prefix: &str,
    out: &mut String,
) {
    let (base_id, transforms, color) = split_node_chain(arena, id);
    push_tree_line(
        out,
        &format!("{line_prefix}{}", fmt_node_header(arena, base_id)),
    );

    if let Some(color) = color {
        push_tree_line(
            out,
            &format!("{child_prefix}color: {}", fmt_color_summary(&color)),
        );
    }

    let shown_transforms = transforms.len().min(4);
    for (index, op) in transforms.iter().take(shown_transforms).enumerate() {
        let label = if index == 0 { "trans: " } else { "       " };
        push_tree_line(
            out,
            &format!("{child_prefix}{label}{}", fmt_transform_call(*op, false)),
        );
    }
    if transforms.len() > shown_transforms {
        push_tree_line(
            out,
            &format!(
                "{child_prefix}       ... (+{} more)",
                transforms.len() - shown_transforms
            ),
        );
    }

    let children = node_children(arena, base_id);
    let shown_children = children.len().min(8);
    for (index, child) in children.iter().take(shown_children).enumerate() {
        let last = index + 1 == shown_children && children.len() <= shown_children;
        let (connector, continuation) = if last {
            ("└── ", "    ")
        } else {
            ("├── ", "│   ")
        };
        render_node_tree(
            arena,
            *child,
            &format!("{child_prefix}{connector}"),
            &format!("{child_prefix}{continuation}"),
            out,
        );
    }
    if children.len() > shown_children {
        push_tree_line(
            out,
            &format!(
                "{child_prefix}└── ... (+{} more)",
                children.len() - shown_children
            ),
        );
    }
}

fn fmt_node_tree(arena: &AuthoringArena, id: usize) -> String {
    let mut out = String::new();
    render_node_tree(arena, id, "", "    ", &mut out);
    out
}

/// Builder-state errors are `RuntimeError` per `python-api.md`; validation
/// errors (`arc start mismatch`, `zero area`) remain `ValueError`.
fn to_pyerr_path(e: JefScadError) -> PyErr {
    match &e {
        JefScadError::InvalidInput(m)
            if m.contains("previous contour is not closed")
                || m.contains("no open contour")
                || m.contains("path has open contours")
                || m.contains("is not closed") =>
        {
            PyRuntimeError::new_err(m.clone())
        }
        _ => to_pyerr(e),
    }
}

fn to_pyerr(e: JefScadError) -> PyErr {
    match e {
        JefScadError::InvalidInput(m) | JefScadError::Unsupported(m) => PyValueError::new_err(m),
        JefScadError::Degenerate(m) | JefScadError::Topology(m) | JefScadError::Io(m) => {
            PyRuntimeError::new_err(m)
        }
    }
}

fn bbox_distance(bb: &crate::linalg::Aabb, p: Point3) -> f64 {
    let dx = (bb.min.x - p.x).max(0.0).max(p.x - bb.max.x);
    let dy = (bb.min.y - p.y).max(0.0).max(p.y - bb.max.y);
    let dz = (bb.min.z - p.z).max(0.0).max(p.z - bb.max.z);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Sample a face's boundary loops as world-space polylines. Straight edges
/// contribute their endpoints; curved edges are sampled so the payload is also
/// useful to the Python outline/viewer helpers.
fn face_world_loops(ctx: &Context, face_id: crate::brep::FaceId) -> Vec<Vec<Point3>> {
    let face = ctx.face(face_id);
    let diag = ctx.face_bbox(face_id).diagonal().max(1e-12);
    let eps = ctx.tolerance.dist(diag).max(1e-12);
    let mut out = Vec::new();
    for lid in std::iter::once(face.outer).chain(face.inners.iter().copied()) {
        let mut points: Vec<Point3> = Vec::new();
        for &cid in &ctx.loop_(lid).coedges {
            let coedge = ctx.coedge(cid);
            let edge = ctx.edge(coedge.edge);
            let curve = ctx.curve3(edge.curve);
            let (t0, t1) = match coedge.orientation {
                crate::brep::Orientation::Forward => (edge.t0, edge.t1),
                crate::brep::Orientation::Reverse => (edge.t1, edge.t0),
            };
            let samples = if matches!(curve, crate::geom::Curve3::Line(_)) {
                1
            } else {
                16
            };
            for k in 0..samples {
                let t = t0 + (t1 - t0) * k as f64 / samples as f64;
                let p = curve.eval(t);
                if points.last().is_none_or(|q| q.distance(p) > eps) {
                    points.push(p);
                }
            }
        }
        if points.len() > 1 && points[0].distance(*points.last().unwrap()) <= eps {
            points.pop();
        }
        if !points.is_empty() {
            out.push(points);
        }
    }
    out
}

/// Newell normal of a (possibly sampled) polygon loop.
fn loop_normal(points: &[Point3]) -> Option<Point3> {
    if points.len() < 3 {
        return None;
    }
    newell_area(points).normalize()
}

/// Twice the vector area of a (possibly sampled) polygon loop (Newell).
fn newell_area(points: &[Point3]) -> Point3 {
    let mut normal = Point3::ZERO;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        normal.x += (a.y - b.y) * (a.z + b.z);
        normal.y += (a.z - b.z) * (a.x + b.x);
        normal.z += (a.x - b.x) * (a.y + b.y);
    }
    normal
}

/// Area centroid of the outer loop, projected into the face plane.
fn face_center(loops: &[Vec<Point3>], normal: Point3, diag: f64) -> Option<Point3> {
    let outer = loops.first()?;
    if outer.len() < 3 {
        return None;
    }
    let candidate = if normal.x.abs() < 0.8 {
        Point3::new(1.0, 0.0, 0.0)
    } else {
        Point3::new(0.0, 1.0, 0.0)
    };
    let u = candidate.cross(normal).normalize()?;
    let v = normal.cross(u);
    let origin = outer[0];
    let mut area2 = 0.0;
    let mut cx = 0.0;
    let mut cy = 0.0;
    for i in 0..outer.len() {
        let a = outer[i] - origin;
        let b = outer[(i + 1) % outer.len()] - origin;
        let (x0, y0) = (a.dot(u), a.dot(v));
        let (x1, y1) = (b.dot(u), b.dot(v));
        let cross = x0 * y1 - x1 * y0;
        area2 += cross;
        cx += (x0 + x1) * cross;
        cy += (y0 + y1) * cross;
    }
    if area2.abs() <= (diag * diag * 1e-14).max(1e-30) {
        return None;
    }
    Some(origin + u * (cx / (3.0 * area2)) + v * (cy / (3.0 * area2)))
}

/// A face's centre and outward normal from its parameters: the surface at the
/// area centroid in uv of the outer loop's pcurves (their mean, if that area is
/// zero too).
fn face_center_uv(ctx: &Context, face_id: crate::brep::FaceId) -> Option<(Point3, Point3)> {
    let face = ctx.face(face_id);
    let mut uvs: Vec<crate::linalg::Point2> = Vec::new();
    for &cid in &ctx.loop_(face.outer).coedges {
        let coedge = ctx.coedge(cid);
        let edge = ctx.edge(coedge.edge);
        let pcurve = ctx.curve2(coedge.pcurve);
        let (t0, t1) = match coedge.orientation {
            crate::brep::Orientation::Forward => (edge.t0, edge.t1),
            crate::brep::Orientation::Reverse => (edge.t1, edge.t0),
        };
        for k in 0..16 {
            uvs.push(pcurve.eval(t0 + (t1 - t0) * k as f64 / 16.0));
        }
    }
    if uvs.is_empty() {
        return None;
    }
    let (mut area2, mut cu, mut cv) = (0.0, 0.0, 0.0);
    let o = uvs[0];
    for i in 0..uvs.len() {
        let (a, b) = (uvs[i] - o, uvs[(i + 1) % uvs.len()] - o);
        let cross = a.u * b.v - b.u * a.v;
        area2 += cross;
        cu += (a.u + b.u) * cross;
        cv += (a.v + b.v) * cross;
    }
    let (mut lo, mut hi) = (uvs[0], uvs[0]);
    for p in &uvs {
        lo = crate::linalg::Point2::new(lo.u.min(p.u), lo.v.min(p.v));
        hi = crate::linalg::Point2::new(hi.u.max(p.u), hi.v.max(p.v));
    }
    let extent = (hi.u - lo.u) * (hi.v - lo.v);
    let uv = if area2.abs() > 1e-12 * extent && extent > 0.0 {
        crate::linalg::Point2::new(o.u + cu / (3.0 * area2), o.v + cv / (3.0 * area2))
    } else {
        let n = uvs.len() as f64;
        crate::linalg::Point2::new(
            uvs.iter().map(|p| p.u).sum::<f64>() / n,
            uvs.iter().map(|p| p.v).sum::<f64>() / n,
        )
    };
    let surface = ctx.surface(face.surface);
    let center = surface.eval(uv.u, uv.v);
    let mut normal = surface.normal(uv.u, uv.v)?;
    if matches!(face.sense, crate::brep::FaceSense::AntiAligned) {
        normal = -normal;
    }
    (center.x.is_finite() && center.y.is_finite() && center.z.is_finite())
        .then_some((center, normal))
}

fn face_outward_normal(
    ctx: &Context,
    face_id: crate::brep::FaceId,
    center: Point3,
) -> Option<Point3> {
    let face = ctx.face(face_id);
    let surface = ctx.surface(face.surface);
    let uv = surface.project_uv(center)?;
    let mut normal = surface.normal(uv.u, uv.v)?;
    if matches!(face.sense, crate::brep::FaceSense::AntiAligned) {
        normal = -normal;
    }
    Some(normal)
}

// ---------------------------------------------------------------------------
// Compilation
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct CompiledNode {
    model: Context,
    set: crate::brep::SolidSetId,
}

/// Cache key: node handle, the exact bits of the accumulated transform, and whether the
/// node is compiled as a boolean's operand (`compile_node_uncached`).
///
/// Nodes are immutable and the arena is append-only, so the compiled result of
/// `(id, xform)` never changes. Only successes are cached; a failed compile is
/// recomputed (deterministically) and reports the same error each time.
type CompileKey = (usize, [u64; 16], bool);

/// Upper bound on cached compiled nodes. Each entry owns a full `Context`, so
/// the cache is bounded; the oldest entry is evicted first.
const COMPILE_CACHE_CAP: usize = 256;

#[derive(Default)]
struct CompileCache {
    map: HashMap<CompileKey, Arc<CompiledNode>>,
    order: VecDeque<CompileKey>,
}

fn compile_cache() -> &'static Mutex<CompileCache> {
    static CACHE: OnceLock<Mutex<CompileCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(CompileCache::default()))
}

/// `a * b` for affine matrices (column-major), applying `b` first.
fn mat4_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = (0..4).map(|k| a.0[k * 4 + r] * b.0[c * 4 + k]).sum();
        }
    }
    Mat4(out)
}

fn compile_node(id: usize, xform: Mat4, operand: bool) -> Result<Arc<CompiledNode>> {
    let key: CompileKey = (id, xform.0.map(f64::to_bits), operand);
    if let Some(hit) = compile_cache()
        .lock()
        .expect("compile cache poisoned")
        .map
        .get(&key)
    {
        return Ok(Arc::clone(hit));
    }
    // Compile without holding either lock (compile_node_uncached takes the
    // arena lock briefly and recurses into this function).
    let compiled = Arc::new(compile_node_uncached(id, xform, operand)?);
    let mut cache = compile_cache().lock().expect("compile cache poisoned");
    if cache.map.insert(key, Arc::clone(&compiled)).is_none() {
        cache.order.push_back(key);
        while cache.map.len() > COMPILE_CACHE_CAP {
            if let Some(old) = cache.order.pop_front() {
                cache.map.remove(&old);
            }
        }
    }
    Ok(compiled)
}

/// `operand`: the node is compiled for a boolean. A path segment that turns a whole
/// circle or ellipse makes a face that wraps its own seam (a tube's wall, a band of a
/// torus), which a primitive keeps (its STEP file has the seam), but the booleans
/// assume no face does: a cut across the seam has no pcurve on one branch. An operand
/// is built with each such segment as two half turns, the kernel's own circles
/// (item (e) of the mesher-causes run, 2026-12-18).
fn compile_node_uncached(id: usize, xform: Mat4, operand: bool) -> Result<CompiledNode> {
    let entry = {
        let a = arena().lock().expect("authoring arena poisoned");
        a.nodes
            .get(id)
            .cloned()
            .ok_or_else(|| JefScadError::InvalidInput("unknown Node handle".into()))?
    };
    let NodeEntry { data: node, color } = entry;
    if matches!(node, NodeData::Primitive(_)) && crate::geom::AffineInfo::of(&xform).reflects() {
        // The primitive builders take rotations, translations and scales. A reflection is
        // the world mirror `R` applied to the primitive built at `R * xform` (which does not
        // reflect), as a b-rep transform: `R (R xform) = xform`.
        let mirror = Mat4::scaling(-1.0, 1.0, 1.0);
        let pre = mat4_mul(&mirror, &xform);
        let base = compile_node(id, pre, operand)?;
        let mut model = base.model.clone();
        model.transform_set(base.set, &mirror)?;
        model.validate_set(base.set)?;
        return Ok(CompiledNode {
            model,
            set: base.set,
        });
    }
    let mut compiled = match node {
        NodeData::Primitive(p) => {
            let mut ctx = Context::new(Tolerance::default());
            let set = match p {
                Primitive::Cuboid { dx, dy, dz } => build_cuboid(&mut ctx, dx, dy, dz, xform)?,
                Primitive::Extrude { path, height } => {
                    let data = {
                        let a = arena().lock().expect("authoring arena poisoned");
                        a.paths
                            .get(path)
                            .cloned()
                            .ok_or_else(|| JefScadError::InvalidInput("unknown path".into()))?
                    };
                    build_extrusion(&mut ctx, &operand_path(data, operand), height, xform)?
                }
                Primitive::Pyramid { path, height } => {
                    let data = {
                        let a = arena().lock().expect("authoring arena poisoned");
                        a.paths
                            .get(path)
                            .cloned()
                            .ok_or_else(|| JefScadError::InvalidInput("unknown path".into()))?
                    };
                    build_pyramid(&mut ctx, &operand_path(data, operand), height, xform)?
                }
                Primitive::Revolve { path, angle } => {
                    let data = {
                        let a = arena().lock().expect("authoring arena poisoned");
                        a.paths
                            .get(path)
                            .cloned()
                            .ok_or_else(|| JefScadError::InvalidInput("unknown path".into()))?
                    };
                    crate::revolve::build_revolve(
                        &mut ctx,
                        &operand_path(data, operand),
                        angle,
                        xform,
                    )?
                }
                Primitive::Cylinder { radius, height } => {
                    build_cylinder_exact(&mut ctx, radius, height, xform)?
                }
                Primitive::Cone { radius, height } => {
                    build_cone_exact(&mut ctx, radius, height, xform)?
                }
                Primitive::Sphere { radius } => build_sphere_exact(&mut ctx, radius, xform)?,
                Primitive::Hull { points } => build_convex_hull(&mut ctx, &points, xform)?,
            };
            ctx.rebuild_indices();
            ctx.validate_set(set)?;
            Ok(CompiledNode { model: ctx, set })
        }
        NodeData::Select { .. } | NodeData::Boolean { .. } if xform != Mat4::identity() => {
            // A boolean or a selection is compiled in its own frame (one compiled result,
            // shared by every placement) and its b-rep is mapped by the transform: booleans
            // commute with affine maps, and a selection picks in the child's frame.
            let base = compile_node(id, Mat4::identity(), operand)?;
            let mut model = base.model.clone();
            model.transform_set(base.set, &xform)?;
            model.validate_set(base.set)?;
            Ok(CompiledNode {
                model,
                set: base.set,
            })
        }
        NodeData::Select { child, kind } => {
            let compiled = compile_node(child, Mat4::identity(), operand)?;
            let mut ctx = compiled.model.clone();
            let solids = ctx.solid_set(compiled.set).solids.clone();
            let tol = ctx.tolerance;
            let params = MeshParams::defaults_for(&ctx.solid_set_bbox(compiled.set));
            let mut single = Vec::with_capacity(solids.len());
            for &s in &solids {
                single.push(ctx.add_solid_set(vec![s], 1));
            }
            ctx.rebuild_indices();
            let chosen = match kind {
                SelectKind::Largest => {
                    let mut best: Option<usize> = None;
                    let mut best_vol = f64::NEG_INFINITY;
                    for (i, &ss) in single.iter().enumerate() {
                        let vol = mesh_solid_set(&ctx, ss, &params)
                            .map(|m| m.volume())
                            .unwrap_or(0.0);
                        if vol > best_vol {
                            best_vol = vol;
                            best = Some(i);
                        }
                    }
                    best
                }
                SelectKind::ClosestTo(p) => {
                    let mut best: Option<usize> = None;
                    let mut best_d = f64::INFINITY;
                    for (i, &ss) in single.iter().enumerate() {
                        let bb = ctx.solid_set_bbox(ss);
                        let d = bbox_distance(&bb, p);
                        if d < best_d {
                            best_d = d;
                            best = Some(i);
                        }
                    }
                    best
                }
                SelectKind::Contains(p) => {
                    let mut hits = Vec::new();
                    for (i, &ss) in single.iter().enumerate() {
                        if !matches!(
                            pis::classify_set(p, &ctx, ss, &tol)?,
                            crate::pip2d::Containment::Outside
                        ) {
                            hits.push(i);
                        }
                    }
                    if hits.len() > 1 {
                        return Err(JefScadError::Topology(
                            "point lies in multiple solids".into(),
                        ));
                    }
                    hits.first().copied()
                }
            };
            let selected: Vec<_> = chosen.map(|i| solids[i]).into_iter().collect();
            let count = selected.len();
            let set = ctx.add_solid_set(selected, count as u64);
            ctx.rebuild_indices();
            ctx.validate_set(set)?;
            Ok(CompiledNode { model: ctx, set })
        }
        NodeData::Transform { child, op } => {
            let inner = op.to_matrix().ok_or_else(|| {
                JefScadError::InvalidInput("rotation axis must be non-zero".into())
            })?;
            compile_node(child, xform * inner, operand).map(|shared| (*shared).clone())
        }
        NodeData::Boolean { op, children } => {
            let mut ctx = Context::new(Tolerance::default());
            let mut sets = Vec::with_capacity(children.len());
            for child in children {
                let compiled = compile_node(child, Mat4::identity(), true)?;
                let map = ctx.import_context(&compiled.model);
                sets.push(map.solid_set(compiled.set));
            }
            let mut set = sets[0];
            for next in sets.into_iter().skip(1) {
                let (new_ctx, new_set) = boolean(ctx, set, next, op)?;
                ctx = new_ctx;
                set = new_set;
            }
            ctx.rebuild_indices();
            ctx.validate_set(set)?;
            Ok(CompiledNode { model: ctx, set })
        }
    }?;
    if let Some(color) = color {
        for face in compiled.model.faces_of_set(compiled.set) {
            compiled.model.face_mut(face).color = Some(color.clone());
        }
    }
    Ok(compiled)
}

/// A path as a boolean's operand is built: each full-turn segment as two half turns.
fn operand_path(data: PathData, operand: bool) -> PathData {
    if operand {
        data.with_full_turns_split()
    } else {
        data
    }
}

fn compile(id: usize) -> Result<Arc<CompiledNode>> {
    compile_node(id, Mat4::identity(), false)
}

// ---------------------------------------------------------------------------
// Color
// ---------------------------------------------------------------------------

#[pyclass(name = "Color", module = "jef_scad._jef_scad")]
#[derive(Clone)]
pub struct PyColor {
    color: Color,
}

#[pymethods]
impl PyColor {
    #[new]
    fn new(r: u8, g: u8, b: u8) -> Self {
        Self {
            color: Color::from_srgb8(r, g, b),
        }
    }

    #[staticmethod]
    fn from_hex(hex: &str) -> PyResult<Self> {
        Ok(Self {
            color: Color::from_hex(hex).map_err(to_pyerr)?,
        })
    }

    #[staticmethod]
    fn from_oklab(l: f64, a: f64, b: f64) -> PyResult<Self> {
        Ok(Self {
            color: Color::from_oklab(l, a, b).map_err(to_pyerr)?,
        })
    }

    #[staticmethod]
    fn from_oklch(l: f64, c: f64, h_rad: f64) -> PyResult<Self> {
        Ok(Self {
            color: Color::from_oklch(l, c, h_rad).map_err(to_pyerr)?,
        })
    }

    fn space(&self) -> &'static str {
        self.color.space()
    }

    fn components(&self) -> Vec<f64> {
        self.color.components().to_vec()
    }

    fn rgb(&self) -> (u8, u8, u8) {
        let [r, g, b] = self.color.rgb();
        (r, g, b)
    }

    fn rgb01(&self) -> (f64, f64, f64) {
        let [r, g, b] = self.color.rgb01();
        (r, g, b)
    }

    fn hex(&self) -> String {
        self.color.hex()
    }

    fn __repr__(&self) -> String {
        self.color.to_expression()
    }

    fn __str__(&self) -> String {
        fmt_color_summary(&self.color)
    }
}

// ---------------------------------------------------------------------------
// Path2D
// ---------------------------------------------------------------------------

#[pyclass(name = "Path2D", module = "jef_scad._jef_scad")]
#[derive(Clone, Copy)]
pub struct PyPath2D {
    id: usize,
}

impl PyPath2D {
    fn from_data(data: PathData) -> Self {
        Self {
            id: store_path(data),
        }
    }
}

impl std::fmt::Debug for PyPath2D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let a = arena().lock().expect("authoring arena poisoned");
        f.write_str(&fmt_path_expr(&a, self.id))
    }
}

impl std::fmt::Display for PyPath2D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let a = arena().lock().expect("authoring arena poisoned");
        f.write_str(&fmt_path_summary(&a, self.id))
    }
}

#[pymethods]
impl PyPath2D {
    #[new]
    fn new() -> Self {
        Self::from_data(PathData::new())
    }

    fn start_contour(&self, x: f64, y: f64) -> PyResult<Self> {
        let data = with_path(self.id, |p| p.start_contour(x, y)).map_err(to_pyerr_path)?;
        Ok(Self::from_data(data))
    }

    fn line_to(&self, x: f64, y: f64) -> PyResult<Self> {
        let data = with_path(self.id, |p| p.line_to(x, y)).map_err(to_pyerr_path)?;
        Ok(Self::from_data(data))
    }

    fn quad_to(&self, cx: f64, cy: f64, x: f64, y: f64) -> PyResult<Self> {
        let data = with_path(self.id, |p| p.quad_to(cx, cy, x, y)).map_err(to_pyerr_path)?;
        Ok(Self::from_data(data))
    }

    fn cubic_to(&self, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) -> PyResult<Self> {
        let data =
            with_path(self.id, |p| p.cubic_to(c1x, c1y, c2x, c2y, x, y)).map_err(to_pyerr_path)?;
        Ok(Self::from_data(data))
    }

    #[pyo3(signature = (cx, cy, rx, ry, rotation, start_rad, end_rad))]
    #[allow(clippy::too_many_arguments)]
    fn ellipse_arc_to(
        &self,
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        rotation: f64,
        start_rad: f64,
        end_rad: f64,
    ) -> PyResult<Self> {
        let data = with_path(self.id, |p| {
            p.ellipse_arc_to(cx, cy, rx, ry, rotation, start_rad, end_rad)
        })
        .map_err(to_pyerr_path)?;
        Ok(Self::from_data(data))
    }

    #[pyo3(signature = (cx, cy, r, start_rad, end_rad))]
    fn arc_to(&self, cx: f64, cy: f64, r: f64, start_rad: f64, end_rad: f64) -> PyResult<Self> {
        let data = with_path(self.id, |p| p.arc_to(cx, cy, r, start_rad, end_rad))
            .map_err(to_pyerr_path)?;
        Ok(Self::from_data(data))
    }

    fn close(&self) -> PyResult<Self> {
        let data = with_path(self.id, |p| p.close()).map_err(to_pyerr_path)?;
        Ok(Self::from_data(data))
    }

    fn finish(&self) -> PyResult<Self> {
        with_path(self.id, |p| p.clone().finish()).map_err(to_pyerr)?;
        Ok(*self)
    }

    fn area(&self) -> PyResult<f64> {
        with_path(self.id, |p| p.area()).map_err(to_pyerr_path)
    }

    fn bounds(&self) -> PyResult<((f64, f64), (f64, f64))> {
        let (lo, hi) = with_path(self.id, |p| p.bounds()).map_err(to_pyerr)?;
        Ok(((lo.u, lo.v), (hi.u, hi.v)))
    }

    fn reverse(&self, contour_index: usize) -> PyResult<Self> {
        let data =
            with_path(self.id, |p| p.reverse_contour(contour_index)).map_err(to_pyerr_path)?;
        Ok(Self::from_data(data))
    }

    fn translated(&self, dx: f64, dy: f64) -> PyResult<Self> {
        let data = with_path(self.id, |p| Ok(p.translated(dx, dy))).map_err(to_pyerr)?;
        Ok(Self::from_data(data))
    }

    fn scaled(&self, s: f64) -> PyResult<Self> {
        let data = with_path(self.id, |p| Ok(p.scaled(s))).map_err(to_pyerr)?;
        Ok(Self::from_data(data))
    }

    fn appended(&self, other: &PyPath2D) -> PyResult<Self> {
        let other_data = with_path(other.id, |p| Ok(p.clone())).map_err(to_pyerr_path)?;
        let data = with_path(self.id, |p| p.appended(&other_data)).map_err(to_pyerr_path)?;
        Ok(Self::from_data(data))
    }

    /// Split into single-outer components, each carrying its own holes.
    fn components(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let parts = with_path(self.id, |p| p.components()).map_err(to_pyerr_path)?;
        let out = PyList::empty(py);
        for part in parts {
            out.append(Self::from_data(part))?;
        }
        Ok(out.into())
    }

    /// Full geometric payload for the Path2D viewer.
    fn to_payload(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let data = with_path(self.id, |p| Ok(p.clone())).map_err(to_pyerr)?;
        let contours = PyList::empty(py);
        for c in &data.contours {
            let d = PyDict::new(py);
            d.set_item("closed", c.closed)?;
            let segs = PyList::empty(py);
            for seg in &c.segments {
                let sd = PyDict::new(py);
                match seg {
                    crate::geom::Curve2::Line(l) => {
                        sd.set_item("type", "line")?;
                        sd.set_item("p0", (l.p0.u, l.p0.v))?;
                        sd.set_item("p1", (l.p1.u, l.p1.v))?;
                    }
                    crate::geom::Curve2::Arc(a) => {
                        sd.set_item("type", "arc")?;
                        sd.set_item("center", (a.center.u, a.center.v))?;
                        sd.set_item("radius", a.radius)?;
                        sd.set_item("t0", a.t0)?;
                        sd.set_item("t1", a.t1)?;
                    }
                    crate::geom::Curve2::Ellipse(e) => {
                        sd.set_item("type", "ellipse")?;
                        sd.set_item("center", (e.center.u, e.center.v))?;
                        sd.set_item("rx", e.rx)?;
                        sd.set_item("ry", e.ry)?;
                        sd.set_item("rotation", e.rot)?;
                        sd.set_item("t0", e.t0)?;
                        sd.set_item("t1", e.t1)?;
                    }
                    crate::geom::Curve2::Quad(q) => {
                        sd.set_item("type", "quad")?;
                        sd.set_item("p0", (q.p0.u, q.p0.v))?;
                        sd.set_item("p1", (q.p1.u, q.p1.v))?;
                        sd.set_item("p2", (q.p2.u, q.p2.v))?;
                    }
                    crate::geom::Curve2::Cubic(c) => {
                        sd.set_item("type", "cubic")?;
                        sd.set_item("p0", (c.p0.u, c.p0.v))?;
                        sd.set_item("p1", (c.p1.u, c.p1.v))?;
                        sd.set_item("p2", (c.p2.u, c.p2.v))?;
                        sd.set_item("p3", (c.p3.u, c.p3.v))?;
                    }
                    crate::geom::Curve2::Ssi(_) => {
                        sd.set_item("type", "ssi")?;
                    }
                    crate::geom::Curve2::Numeric(_) => {
                        sd.set_item("type", "numeric")?;
                    }
                }
                segs.append(sd)?;
            }
            d.set_item("segments", segs)?;
            contours.append(d)?;
        }
        let bounds = with_path(self.id, |p| p.bounds()).map_err(to_pyerr)?;
        let payload = PyDict::new(py);
        payload.set_item("contours", contours)?;
        payload.set_item(
            "bounds",
            ((bounds.0.u, bounds.0.v), (bounds.1.u, bounds.1.v)),
        )?;
        Ok(payload.into())
    }

    fn contours(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let data = with_path(self.id, |p| Ok(p.clone())).map_err(to_pyerr)?;
        let list = PyList::empty(py);
        for c in &data.contours {
            let d = PyDict::new(py);
            let segs = PyList::empty(py);
            for s in &c.segments {
                segs.append(s.type_name())?;
            }
            d.set_item("segments", segs)?;
            d.set_item("closed", c.closed)?;
            d.set_item("signed_area", c.signed_area())?;
            list.append(d)?;
        }
        Ok(list.into())
    }

    fn __repr__(&self) -> String {
        format!("{self:?}")
    }

    fn __str__(&self) -> String {
        format!("{self}")
    }
}

// ---------------------------------------------------------------------------
// Node
// ---------------------------------------------------------------------------

#[pyclass(name = "Node", module = "jef_scad._jef_scad")]
#[derive(Clone, Copy)]
pub struct PyNode {
    id: usize,
}

impl PyNode {
    fn wrap(id: usize) -> Self {
        Self { id }
    }
}

impl std::fmt::Debug for PyNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let a = arena().lock().expect("authoring arena poisoned");
        f.write_str(&fmt_node_expr(&a, self.id))
    }
}

impl std::fmt::Display for PyNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let a = arena().lock().expect("authoring arena poisoned");
        f.write_str(&fmt_node_tree(&a, self.id))
    }
}

#[pymethods]
impl PyNode {
    fn translate(&self, dx: f64, dy: f64, dz: f64) -> Self {
        Self::wrap(push_node(NodeData::Transform {
            child: self.id,
            op: TransformOp::Translate { dx, dy, dz },
        }))
    }

    fn rotate_x(&self, angle_rad: f64) -> Self {
        Self::wrap(push_node(NodeData::Transform {
            child: self.id,
            op: TransformOp::RotateX { angle: angle_rad },
        }))
    }

    fn rotate_y(&self, angle_rad: f64) -> Self {
        Self::wrap(push_node(NodeData::Transform {
            child: self.id,
            op: TransformOp::RotateY { angle: angle_rad },
        }))
    }

    fn rotate_z(&self, angle_rad: f64) -> Self {
        Self::wrap(push_node(NodeData::Transform {
            child: self.id,
            op: TransformOp::RotateZ { angle: angle_rad },
        }))
    }

    fn rotate(&self, axis: (f64, f64, f64), angle_rad: f64) -> PyResult<Self> {
        let axis = Point3::new(axis.0, axis.1, axis.2);
        if axis.normalize().is_none() {
            return Err(PyValueError::new_err("rotation axis must be non-zero"));
        }
        Ok(Self::wrap(push_node(NodeData::Transform {
            child: self.id,
            op: TransformOp::Rotate {
                axis,
                angle: angle_rad,
            },
        })))
    }

    #[pyo3(signature = (sx, sy=None, sz=None))]
    fn scale(&self, sx: f64, sy: Option<f64>, sz: Option<f64>) -> Self {
        let sy = sy.unwrap_or(sx);
        let sz = sz.unwrap_or(sx);
        Self::wrap(push_node(NodeData::Transform {
            child: self.id,
            op: TransformOp::Scale { sx, sy, sz },
        }))
    }

    fn color(&self, color: &PyColor) -> Self {
        let mut entry = {
            let a = arena().lock().expect("authoring arena poisoned");
            a.nodes
                .get(self.id)
                .cloned()
                .expect("node handle must be valid")
        };
        entry.color = Some(color.color.clone());
        Self::wrap(push_entry(entry))
    }

    #[pyo3(signature = (linear_deflection=None, angular_deflection=None, delaunay=false))]
    fn mesh(
        &self,
        linear_deflection: Option<f64>,
        angular_deflection: Option<f64>,
        delaunay: bool,
    ) -> PyResult<PyMesh> {
        let compiled = compile(self.id).map_err(to_pyerr)?;
        let bbox = compiled.model.solid_set_bbox(compiled.set);
        let mut params = MeshParams::defaults_for(&bbox);
        if let Some(l) = linear_deflection {
            params.linear_deflection = l;
        }
        if let Some(a) = angular_deflection {
            params.angular_deflection = a;
        }
        let mut mesh = mesh_solid_set(&compiled.model, compiled.set, &params).map_err(to_pyerr)?;
        if delaunay {
            let legalize = LegalizeOptions {
                planar_only: false,
                ..LegalizeOptions::default()
            };
            delaunayize_mesh_with_context(&compiled.model, &mut mesh, &legalize)
                .map_err(to_pyerr)?;
        }
        Ok(PyMesh {
            mesh,
            context: Some(Arc::clone(&compiled)),
        })
    }

    fn contains(&self, point: (f64, f64, f64)) -> PyResult<bool> {
        let compiled = compile(self.id).map_err(to_pyerr)?;
        let p = Point3::new(point.0, point.1, point.2);
        Ok(pis::contains_set(
            p,
            &compiled.model,
            compiled.set,
            &compiled.model.tolerance,
        ))
    }

    fn num_solids(&self) -> PyResult<usize> {
        let compiled = compile(self.id).map_err(to_pyerr)?;
        Ok(compiled.model.solid_set(compiled.set).solids.len())
    }

    /// Read-only face descriptors for the compiled result.
    fn faces(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let compiled = compile(self.id).map_err(to_pyerr)?;
        let out = PyList::empty(py);
        let mut face_index = 0usize;
        for (solid_index, &solid_id) in compiled
            .model
            .solid_set(compiled.set)
            .solids
            .iter()
            .enumerate()
        {
            let solid = compiled.model.solid(solid_id);
            let shells: Vec<_> = std::iter::once(solid.outer)
                .chain(solid.inners.iter().copied())
                .collect();
            for shell_id in shells {
                for &face_id in &compiled.model.shell(shell_id).faces {
                    let loops = face_world_loops(&compiled.model, face_id);
                    if loops.is_empty() {
                        return Err(PyRuntimeError::new_err(format!(
                            "face {face_index} has no boundary loops"
                        )));
                    }
                    let diag = compiled.model.face_bbox(face_id).diagonal().max(1e-12);
                    // a loop enclosing less than 1e-9 of the face's diagonal squared
                    // (a seamed band, below) has no plane to project into
                    let planar = (newell_area(&loops[0]).length() > 1e-9 * diag * diag)
                        .then(|| loop_normal(&loops[0]))
                        .flatten()
                        .and_then(|n| face_center(&loops, n, diag).map(|c| (c, n)));
                    let (center, normal) = match planar {
                        Some((center, loop_normal)) => (
                            center,
                            face_outward_normal(&compiled.model, face_id, center)
                                .unwrap_or(loop_normal),
                        ),
                        // A face whose outer loop encloses no area in 3D (a seamed
                        // band: a tube wall or a torus from a one-segment closed
                        // path runs each rim and seam once each way) is described
                        // from its own parameters.
                        None => face_center_uv(&compiled.model, face_id).ok_or_else(|| {
                            PyRuntimeError::new_err(format!(
                                "cannot compute center for face {face_index}"
                            ))
                        })?,
                    };

                    let face = compiled.model.face(face_id);
                    let surface = compiled.model.surface(face.surface);
                    let data = PyDict::new(py);
                    data.set_item("index", face_index)?;
                    data.set_item("solid", solid_index)?;
                    data.set_item("surface", surface.type_name())?;
                    data.set_item("normal", (normal.x, normal.y, normal.z))?;
                    data.set_item("center", (center.x, center.y, center.z))?;
                    let loop_list = PyList::empty(py);
                    for points in loops {
                        let point_list = PyList::empty(py);
                        for p in points {
                            point_list.append((p.x, p.y, p.z))?;
                        }
                        loop_list.append(point_list)?;
                    }
                    data.set_item("loops", loop_list)?;
                    out.append(data)?;
                    face_index += 1;
                }
            }
        }
        Ok(out.into())
    }

    #[pyo3(signature = (path, binary=true))]
    fn export_stl(&self, path: PathBuf, binary: bool) -> PyResult<()> {
        let compiled = compile(self.id).map_err(to_pyerr)?;
        let bbox = compiled.model.solid_set_bbox(compiled.set);
        let params = MeshParams::defaults_for(&bbox);
        let mesh = mesh_solid_set(&compiled.model, compiled.set, &params).map_err(to_pyerr)?;
        export_stl(&mesh, &path, binary).map_err(to_pyerr)
    }

    /// Write the solid as an AP242 STEP file (analytic surfaces, not a mesh). `units` only
    /// labels the numbers ("mm" by default, "cm", "m", "in"); it never scales them.
    #[pyo3(signature = (path, units="mm", name=None))]
    fn export_step(&self, path: PathBuf, units: &str, name: Option<String>) -> PyResult<()> {
        let units = crate::step::StepUnits::parse(units).map_err(to_pyerr)?;
        let compiled = compile(self.id).map_err(to_pyerr)?;
        let mut opts = crate::step::StepOptions {
            units,
            ..Default::default()
        };
        if let Some(name) = name {
            opts.name = name;
        }
        let text =
            crate::step::export_step(&compiled.model, compiled.set, &opts).map_err(to_pyerr)?;
        std::fs::write(&path, text)
            .map_err(|e| PyRuntimeError::new_err(format!("cannot write {}: {e}", path.display())))
    }

    fn export_obj(&self, path: PathBuf) -> PyResult<()> {
        let compiled = compile(self.id).map_err(to_pyerr)?;
        let bbox = compiled.model.solid_set_bbox(compiled.set);
        let params = MeshParams::defaults_for(&bbox);
        let mesh = mesh_solid_set(&compiled.model, compiled.set, &params).map_err(to_pyerr)?;
        export_obj(&mesh, &path).map_err(to_pyerr)
    }

    fn __repr__(&self) -> String {
        format!("{self:?}")
    }

    fn __str__(&self) -> String {
        format!("{self}")
    }
}

// ---------------------------------------------------------------------------
// Mesh
// ---------------------------------------------------------------------------

#[pyclass(name = "Mesh", module = "jef_scad._jef_scad")]
pub struct PyMesh {
    mesh: Mesh,
    /// Present for meshes produced from a `Node`; required for surface-aware
    /// refinement. Imported STL/OBJ meshes have no b-rep context.
    context: Option<Arc<CompiledNode>>,
}

fn legalize_stats_dict(py: Python<'_>, stats: &LegalizeStats) -> PyResult<Py<PyAny>> {
    let out = PyDict::new(py);
    out.set_item("flips", stats.flips)?;
    out.set_item("rejected", stats.rejected)?;
    out.set_item("illegal_remaining", stats.illegal_remaining)?;
    out.set_item("skipped_patches", stats.skipped_patches)?;
    Ok(out.into())
}

fn refine_stats_dict(py: Python<'_>, stats: &RefineStats) -> PyResult<Py<PyAny>> {
    let out = PyDict::new(py);
    match &stats.legalize {
        Some(legalize) => out.set_item("legalize", legalize_stats_dict(py, legalize)?)?,
        None => out.set_item("legalize", py.None())?,
    }
    out.set_item("inserted", stats.inserted)?;
    out.set_item("boundary_splits", stats.boundary_splits)?;
    out.set_item("flipped", stats.flipped)?;
    out.set_item("rejected", stats.rejected)?;
    out.set_item("remaining_bad", stats.remaining_bad)?;
    out.set_item("skipped_patches", stats.skipped_patches)?;
    out.set_item("exempt", stats.exempt)?;
    Ok(out.into())
}

#[pymethods]
impl PyMesh {
    #[getter]
    fn vertices(&self) -> Vec<(f64, f64, f64)> {
        self.mesh
            .to_indexed()
            .vertices
            .iter()
            .map(|p| (p.x, p.y, p.z))
            .collect()
    }

    #[getter]
    fn triangles(&self) -> Vec<(u32, u32, u32)> {
        self.mesh
            .to_indexed()
            .triangles
            .iter()
            .map(|t| (t[0], t[1], t[2]))
            .collect()
    }

    /// Per-triangle face colors in triangle order.
    #[getter]
    fn face_colors(&self) -> Vec<Option<PyColor>> {
        self.mesh
            .face_colors()
            .into_iter()
            .map(|color| color.map(|color| PyColor { color }))
            .collect()
    }

    #[getter]
    fn normals(&self) -> Option<Vec<(f64, f64, f64)>> {
        self.mesh
            .to_indexed()
            .normals
            .as_ref()
            .map(|ns| ns.iter().map(|n| (n.x, n.y, n.z)).collect())
    }

    /// Per-face-vertex normals, three per triangle in triangle order.
    #[getter]
    fn corner_normals(&self) -> Option<Vec<(f64, f64, f64)>> {
        self.mesh
            .to_indexed()
            .corner_normals
            .as_ref()
            .map(|ns| ns.iter().map(|n| (n.x, n.y, n.z)).collect())
    }

    /// Aggregate triangle quality metrics for this mesh. Angles are in radians.
    ///
    /// With `sharp_corner=θ` (radians) the dict also has
    /// `min_angle_away_from_sharp_corners`: the smallest angle over the
    /// triangles not incident to an input vertex (a b-rep vertex) whose angle
    /// in that triangle's face is below θ, with `sharp_corner_triangles` (the
    /// triangles left out) and `sharp_corners` (the corners below θ).
    #[pyo3(signature = (sharp_corner=None))]
    fn quality(&self, py: Python<'_>, sharp_corner: Option<f64>) -> PyResult<Py<PyAny>> {
        let q = self.mesh.quality();
        let out = PyDict::new(py);
        if let Some(sharp) = sharp_corner {
            let (min, left_out, corners) =
                crate::refine::min_angle_away_from_sharp_corners(&self.mesh, sharp);
            out.set_item("min_angle_away_from_sharp_corners", min)?;
            out.set_item("sharp_corner_triangles", left_out)?;
            out.set_item("sharp_corners", corners)?;
        }
        out.set_item("triangle_count", q.triangle_count)?;
        out.set_item("degenerate_triangles", q.degenerate_triangles)?;
        out.set_item("min_angle", q.min_angle_rad)?;
        out.set_item("max_angle", q.max_angle_rad)?;
        out.set_item(
            "max_circumradius_to_shortest_edge",
            q.max_circumradius_to_shortest_edge,
        )?;
        out.set_item("max_aspect_ratio", q.max_aspect_ratio)?;
        out.set_item("min_edge_length", q.min_edge_length)?;
        out.set_item("max_edge_length", q.max_edge_length)?;
        out.set_item("total_area", q.total_area)?;
        Ok(out.into())
    }

    /// Legalize interior edges without adding vertices. Mutates this mesh.
    #[pyo3(signature = (max_passes=64, max_flips=1_000_000, planar_only=true))]
    fn legalize(
        &mut self,
        py: Python<'_>,
        max_passes: usize,
        max_flips: usize,
        planar_only: bool,
    ) -> PyResult<Py<PyAny>> {
        let opts = LegalizeOptions {
            max_passes,
            max_flips,
            planar_only,
            ..LegalizeOptions::default()
        };
        let stats = delaunayize_mesh(&mut self.mesh, &opts).map_err(to_pyerr)?;
        legalize_stats_dict(py, &stats)
    }

    /// Refine the mesh in place. The mesh must have come from a `Node` when
    /// surface-aware (non-planar) refinement is requested. `min_angle` is in
    /// radians (default 5π/36, i.e. 25 degrees). `split_brep_edges=True`
    /// refines the whole mesh with Ruppert's algorithm, splitting b-rep edges
    /// on both of their faces where needed; it needs a mesh from a `Node`.
    #[pyo3(signature = (target_size=None, min_angle=5.0 * std::f64::consts::PI / 36.0, max_radius_edge=2.0, max_insertions=100_000, allow_boundary_split=false, legalize_first=true, planar_only=true, legalize_curved=false, split_brep_edges=false))]
    fn refine(
        &mut self,
        py: Python<'_>,
        target_size: Option<f64>,
        min_angle: f64,
        max_radius_edge: f64,
        max_insertions: usize,
        allow_boundary_split: bool,
        legalize_first: bool,
        planar_only: bool,
        legalize_curved: bool,
        split_brep_edges: bool,
    ) -> PyResult<Py<PyAny>> {
        if let Some(target) = target_size
            && !(target > 0.0)
        {
            return Err(PyValueError::new_err("target_size must be positive"));
        }
        let opts = RefineOptions {
            target_edge_length: target_size,
            size_field: None,
            min_angle,
            max_radius_edge,
            max_insertions,
            allow_boundary_split,
            legalize_first,
            planar_only,
            legalize_curved,
            split_brep_edges,
        };
        let stats = if let Some(ctx) = &self.context {
            refine_mesh_with_context(&ctx.model, &mut self.mesh, &opts).map_err(to_pyerr)?
        } else {
            if !planar_only || legalize_curved || split_brep_edges {
                return Err(PyValueError::new_err(
                    "surface-aware refinement requires a mesh created from a Node",
                ));
            }
            refine_mesh(&mut self.mesh, &opts).map_err(to_pyerr)?
        };
        refine_stats_dict(py, &stats)
    }

    /// One-pass payload for `MeshViewer`: flat arrays plus bbox and DCEL
    /// feature edges.
    fn to_viewer_payload(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let indexed = self.mesh.to_indexed();
        let mut vertices = Vec::with_capacity(indexed.vertices.len() * 3);
        for p in &indexed.vertices {
            vertices.extend_from_slice(&[p.x, p.y, p.z]);
        }
        let mut triangles = Vec::with_capacity(indexed.triangles.len() * 3);
        for t in &indexed.triangles {
            triangles.extend_from_slice(&[t[0], t[1], t[2]]);
        }
        let normals = self.mesh.face_normals();
        let mut face_normals = Vec::with_capacity(normals.len() * 3);
        for n in normals {
            face_normals.extend_from_slice(&[n.x, n.y, n.z]);
        }
        let mut corner_normals = Vec::new();
        if let Some(normals) = &indexed.corner_normals {
            corner_normals.reserve(normals.len() * 3);
            for n in normals {
                corner_normals.extend_from_slice(&[n.x, n.y, n.z]);
            }
        }
        let face_colors = self.mesh.face_colors();
        let mut colors = Vec::new();
        if face_colors.iter().any(|color| color.is_some()) {
            colors.reserve(face_colors.len() * 4);
            for color in &face_colors {
                match color {
                    Some(color) => {
                        let [r, g, b] = color.rgb01();
                        colors.extend_from_slice(&[r, g, b, 1.0]);
                    }
                    None => colors.extend_from_slice(&[0.0, 0.0, 0.0, 0.0]),
                }
            }
        }
        let mut feature_edges = Vec::new();
        for [a, b] in self.mesh.feature_edge_pairs() {
            feature_edges.extend_from_slice(&[a, b]);
        }
        let bbox = self.mesh.bbox();
        let payload = PyDict::new(py);
        payload.set_item("version", 3)?;
        payload.set_item("closed", self.mesh.is_closed())?;
        payload.set_item("vertices", vertices)?;
        payload.set_item("triangles", triangles)?;
        payload.set_item("face_normals", face_normals)?;
        payload.set_item("corner_normals", corner_normals)?;
        payload.set_item("colors", colors)?;
        payload.set_item("feature_edges", feature_edges)?;
        payload.set_item(
            "bbox",
            vec![
                bbox.min.x, bbox.min.y, bbox.min.z, bbox.max.x, bbox.max.y, bbox.max.z,
            ],
        )?;
        Ok(payload.into())
    }

    fn volume(&self) -> f64 {
        self.mesh.volume()
    }

    fn signed_volume(&self) -> f64 {
        self.mesh.signed_volume()
    }

    fn is_watertight(&self) -> bool {
        self.mesh.is_watertight()
    }

    fn is_manifold(&self) -> bool {
        self.mesh.is_manifold()
    }

    fn bounds(&self) -> ((f64, f64, f64), (f64, f64, f64)) {
        let b = self.mesh.bbox();
        ((b.min.x, b.min.y, b.min.z), (b.max.x, b.max.y, b.max.z))
    }

    #[pyo3(signature = (path, binary=true))]
    fn export_stl(&self, path: PathBuf, binary: bool) -> PyResult<()> {
        export_stl(&self.mesh, &path, binary).map_err(to_pyerr)
    }

    fn export_obj(&self, path: PathBuf) -> PyResult<()> {
        export_obj(&self.mesh, &path).map_err(to_pyerr)
    }

    fn __repr__(&self) -> String {
        format!(
            "Mesh(vertices={}, triangles={})",
            self.mesh.vertex_count(),
            self.mesh.face_count()
        )
    }
}

// ---------------------------------------------------------------------------
// Module functions
// ---------------------------------------------------------------------------

#[pyfunction]
fn select_largest(node: &PyNode) -> PyNode {
    PyNode::wrap(push_node(NodeData::Select {
        child: node.id,
        kind: SelectKind::Largest,
    }))
}

#[pyfunction]
fn select_closest_to(node: &PyNode, point: (f64, f64, f64)) -> PyNode {
    PyNode::wrap(push_node(NodeData::Select {
        child: node.id,
        kind: SelectKind::ClosestTo(Point3::new(point.0, point.1, point.2)),
    }))
}

#[pyfunction]
fn select_contains(node: &PyNode, point: (f64, f64, f64)) -> PyNode {
    PyNode::wrap(push_node(NodeData::Select {
        child: node.id,
        kind: SelectKind::Contains(Point3::new(point.0, point.1, point.2)),
    }))
}

#[pyfunction]
fn cylinder(radius: f64, height: f64) -> PyNode {
    PyNode::wrap(push_node(NodeData::Primitive(Primitive::Cylinder {
        radius,
        height,
    })))
}

#[pyfunction]
fn cone(radius: f64, height: f64) -> PyNode {
    PyNode::wrap(push_node(NodeData::Primitive(Primitive::Cone {
        radius,
        height,
    })))
}

#[pyfunction]
fn sphere(radius: f64) -> PyNode {
    PyNode::wrap(push_node(NodeData::Primitive(Primitive::Sphere { radius })))
}

#[pyfunction]
fn convex_hull(points: Vec<(f64, f64, f64)>) -> PyNode {
    let points = points
        .into_iter()
        .map(|(x, y, z)| Point3::new(x, y, z))
        .collect();
    PyNode::wrap(push_node(NodeData::Primitive(Primitive::Hull { points })))
}

#[pyfunction]
fn cuboid(dx: f64, dy: f64, dz: f64) -> PyNode {
    PyNode::wrap(push_node(NodeData::Primitive(Primitive::Cuboid {
        dx,
        dy,
        dz,
    })))
}

#[pyfunction]
fn extrude(path: &PyPath2D, height: f64) -> PyResult<PyNode> {
    with_path(path.id, |p| p.clone().finish()).map_err(to_pyerr)?;
    Ok(PyNode::wrap(push_node(NodeData::Primitive(
        Primitive::Extrude {
            path: path.id,
            height,
        },
    ))))
}

#[pyfunction]
#[pyo3(signature = (path, angle_rad=std::f64::consts::TAU))]
fn revolve(path: &PyPath2D, angle_rad: f64) -> PyResult<PyNode> {
    with_path(path.id, |p| p.clone().finish()).map_err(to_pyerr)?;
    Ok(PyNode::wrap(push_node(NodeData::Primitive(
        Primitive::Revolve {
            path: path.id,
            angle: angle_rad,
        },
    ))))
}

#[pyfunction]
fn pyramid(path: &PyPath2D, height: f64) -> PyResult<PyNode> {
    with_path(path.id, |p| p.clone().finish()).map_err(to_pyerr)?;
    Ok(PyNode::wrap(push_node(NodeData::Primitive(
        Primitive::Pyramid {
            path: path.id,
            height,
        },
    ))))
}

#[pyfunction]
#[pyo3(signature = (base, *subtractors))]
fn difference(base: &PyNode, subtractors: Vec<PyNode>) -> PyNode {
    if subtractors.is_empty() {
        return *base;
    }
    let mut children = vec![base.id];
    children.extend(subtractors.iter().map(|n| n.id));
    PyNode::wrap(push_node(NodeData::Boolean {
        op: BoolOp::Difference,
        children,
    }))
}

#[pyfunction]
#[pyo3(signature = (*nodes))]
fn union(nodes: Vec<PyNode>) -> PyResult<PyNode> {
    fold_boolean(nodes, BoolOp::Union)
}

#[pyfunction]
#[pyo3(signature = (*nodes))]
fn intersection(nodes: Vec<PyNode>) -> PyResult<PyNode> {
    fold_boolean(nodes, BoolOp::Intersection)
}

fn fold_boolean(nodes: Vec<PyNode>, op: BoolOp) -> PyResult<PyNode> {
    if nodes.is_empty() {
        return Err(PyValueError::new_err("at least one node is required"));
    }
    if nodes.len() == 1 {
        return Ok(nodes[0]);
    }
    Ok(PyNode::wrap(push_node(NodeData::Boolean {
        op,
        children: nodes.iter().map(|n| n.id).collect(),
    })))
}

#[pyfunction]
#[pyo3(signature = (font_path, character, target_size=None, margin=0.0))]
fn font_glyph(
    font_path: PathBuf,
    character: String,
    target_size: Option<f64>,
    margin: f64,
) -> PyResult<PyPath2D> {
    let ch = character
        .chars()
        .next()
        .ok_or_else(|| PyValueError::new_err("character must not be empty"))?;
    let data = glyph_path(&font_path, ch).map_err(to_pyerr)?;
    let data = match target_size {
        Some(size) => data.prepare_glyph(size, margin),
        None => data.normalized_by_nesting(),
    }
    .map_err(to_pyerr)?;
    Ok(PyPath2D::from_data(data))
}

#[pyfunction]
#[pyo3(signature = (font_path, text, target_size=None, margin=0.0))]
fn font_text(
    font_path: PathBuf,
    text: String,
    target_size: Option<f64>,
    margin: f64,
) -> PyResult<PyPath2D> {
    let data = text_path(&font_path, &text, target_size, margin).map_err(to_pyerr)?;
    Ok(PyPath2D::from_data(data))
}

// The Rust names keep `_py`: `read_stl` and `read_obj` are the crate's own readers.
#[pyfunction]
#[pyo3(name = "read_stl")]
fn read_stl_py(path: PathBuf) -> PyResult<PyMesh> {
    let mesh = read_stl(&path).map_err(to_pyerr)?;
    Ok(PyMesh {
        mesh,
        context: None,
    })
}

#[pyfunction]
#[pyo3(name = "read_obj")]
fn read_obj_py(path: PathBuf) -> PyResult<PyMesh> {
    let mesh = read_obj(&path).map_err(to_pyerr)?;
    Ok(PyMesh {
        mesh,
        context: None,
    })
}

/// The `jef_scad._jef_scad` extension module.
#[pymodule]
fn _jef_scad(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", crate::VERSION)?;
    m.add_class::<PyColor>()?;
    m.add_class::<PyPath2D>()?;
    m.add_class::<PyNode>()?;
    m.add_class::<PyMesh>()?;
    m.add_function(wrap_pyfunction!(cuboid, m)?)?;
    m.add_function(wrap_pyfunction!(cylinder, m)?)?;
    m.add_function(wrap_pyfunction!(cone, m)?)?;
    m.add_function(wrap_pyfunction!(sphere, m)?)?;
    m.add_function(wrap_pyfunction!(convex_hull, m)?)?;
    m.add_function(wrap_pyfunction!(select_largest, m)?)?;
    m.add_function(wrap_pyfunction!(select_closest_to, m)?)?;
    m.add_function(wrap_pyfunction!(select_contains, m)?)?;
    m.add_function(wrap_pyfunction!(extrude, m)?)?;
    m.add_function(wrap_pyfunction!(revolve, m)?)?;
    m.add_function(wrap_pyfunction!(pyramid, m)?)?;
    m.add_function(wrap_pyfunction!(font_glyph, m)?)?;
    m.add_function(wrap_pyfunction!(font_text, m)?)?;
    m.add_function(wrap_pyfunction!(difference, m)?)?;
    m.add_function(wrap_pyfunction!(union, m)?)?;
    m.add_function(wrap_pyfunction!(intersection, m)?)?;
    m.add_function(wrap_pyfunction!(read_stl_py, m)?)?;
    m.add_function(wrap_pyfunction!(read_obj_py, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_node(a: &mut AuthoringArena, data: NodeData) -> usize {
        a.nodes.push(NodeEntry { data, color: None });
        a.nodes.len() - 1
    }

    fn square_path() -> PathData {
        PathData::new()
            .start_contour(0.0, 0.0)
            .unwrap()
            .line_to(10.0, 0.0)
            .unwrap()
            .line_to(10.0, 10.0)
            .unwrap()
            .close()
            .unwrap()
    }

    #[test]
    fn transform_op_matrices_match_the_constructor_helpers() {
        let axis = Point3::new(1.0, 2.0, 3.0);
        assert_eq!(
            TransformOp::Translate {
                dx: 1.0,
                dy: 2.0,
                dz: 3.0
            }
            .to_matrix(),
            Some(Mat4::translation(1.0, 2.0, 3.0))
        );
        assert_eq!(
            TransformOp::RotateX { angle: 0.5 }.to_matrix(),
            Some(Mat4::rotation_x(0.5))
        );
        assert_eq!(
            TransformOp::RotateY { angle: 0.5 }.to_matrix(),
            Some(Mat4::rotation_y(0.5))
        );
        assert_eq!(
            TransformOp::RotateZ { angle: 0.5 }.to_matrix(),
            Some(Mat4::rotation_z(0.5))
        );
        assert_eq!(
            TransformOp::Rotate { axis, angle: 0.5 }.to_matrix(),
            Mat4::rotation_axis(axis, 0.5)
        );
        assert_eq!(
            TransformOp::Scale {
                sx: 2.0,
                sy: 3.0,
                sz: 4.0
            }
            .to_matrix(),
            Some(Mat4::scaling(2.0, 3.0, 4.0))
        );
        assert!(
            TransformOp::Rotate {
                axis: Point3::ZERO,
                angle: 0.5
            }
            .to_matrix()
            .is_none()
        );
    }

    #[test]
    fn float_formatting_is_concise() {
        assert_eq!(fmt_f64(1.0), "1.0");
        assert_eq!(fmt_f64(0.5), "0.5");
        assert_eq!(fmt_f64(1e-7), "1e-7");
        assert_eq!(fmt_f64(-0.0), "0.0");
        assert_eq!(fmt_f64(f64::INFINITY), "float(\"inf\")");
        assert_eq!(fmt_f64(f64::NEG_INFINITY), "float(\"-inf\")");
        assert_eq!(fmt_f64(f64::NAN), "float(\"nan\")");
    }

    #[test]
    fn expression_preserves_transform_commands_and_arguments() {
        let mut a = AuthoringArena::default();
        let sphere = push_node(
            &mut a,
            NodeData::Primitive(Primitive::Sphere { radius: 0.5 }),
        );
        let translated = push_node(
            &mut a,
            NodeData::Transform {
                child: sphere,
                op: TransformOp::Translate {
                    dx: 0.0,
                    dy: 0.0,
                    dz: 0.5,
                },
            },
        );
        let cuboid = push_node(
            &mut a,
            NodeData::Primitive(Primitive::Cuboid {
                dx: 10.0,
                dy: 10.0,
                dz: 10.0,
            }),
        );
        let union = push_node(
            &mut a,
            NodeData::Boolean {
                op: BoolOp::Union,
                children: vec![translated, cuboid],
            },
        );
        assert_eq!(
            fmt_node_expr(&a, union),
            "union(sphere(radius=0.5).translate(0.0, 0.0, 0.5), cuboid(dx=10.0, dy=10.0, dz=10.0))"
        );
    }

    #[test]
    fn tree_collapses_transforms_into_the_node_block() {
        let mut a = AuthoringArena::default();
        let sphere = push_node(
            &mut a,
            NodeData::Primitive(Primitive::Sphere { radius: 0.5 }),
        );
        let translated = push_node(
            &mut a,
            NodeData::Transform {
                child: sphere,
                op: TransformOp::Translate {
                    dx: 0.0,
                    dy: 0.0,
                    dz: 0.5,
                },
            },
        );
        let cuboid = push_node(
            &mut a,
            NodeData::Primitive(Primitive::Cuboid {
                dx: 10.0,
                dy: 10.0,
                dz: 10.0,
            }),
        );
        let union = push_node(
            &mut a,
            NodeData::Boolean {
                op: BoolOp::Union,
                children: vec![translated, cuboid],
            },
        );
        assert_eq!(
            fmt_node_tree(&a, union),
            "union\n    ├── sphere(radius=0.5)\n    │   trans: translate(0.0, 0.0, 0.5)\n    └── cuboid(dx=10.0, dy=10.0, dz=10.0)"
        );
    }

    #[test]
    fn tree_truncates_long_transform_chains() {
        let mut a = AuthoringArena::default();
        let mut id = push_node(
            &mut a,
            NodeData::Primitive(Primitive::Sphere { radius: 1.0 }),
        );
        for _ in 0..6 {
            id = push_node(
                &mut a,
                NodeData::Transform {
                    child: id,
                    op: TransformOp::Translate {
                        dx: 1.0,
                        dy: 0.0,
                        dz: 0.0,
                    },
                },
            );
        }
        let tree = fmt_node_tree(&a, id);
        assert!(tree.starts_with("sphere(radius=1.0)\n    trans: translate(1.0, 0.0, 0.0)"));
        assert!(tree.contains("... (+2 more)"));
        assert_eq!(
            fmt_node_expr(&a, id)
                .matches("translate(1.0, 0.0, 0.0)")
                .count(),
            6
        );
    }

    #[test]
    fn tree_truncates_hull_points() {
        let mut a = AuthoringArena::default();
        let points = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
            Point3::new(1.0, 1.0, 1.0),
        ];
        let hull = push_node(&mut a, NodeData::Primitive(Primitive::Hull { points }));
        assert_eq!(
            fmt_node_tree(&a, hull),
            "convex_hull(points=[(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0), ... (+1 more)])"
        );
        assert!(fmt_node_expr(&a, hull).contains("(1.0, 1.0, 1.0)"));
    }

    #[test]
    fn path_expression_and_summary_round_trip_the_builder_chain() {
        let mut a = AuthoringArena::default();
        a.paths.push(square_path());
        let id = 0;
        assert_eq!(
            fmt_path_expr(&a, id),
            "Path2D().start_contour(0.0, 0.0).line_to(10.0, 0.0).line_to(10.0, 10.0).line_to(0.0, 0.0).close()"
        );
        assert_eq!(
            fmt_path_summary(&a, id),
            "Path2D(contours=1, segments=3, closed=True, bounds=((0.0, 0.0), (10.0, 10.0)))"
        );
    }
}
