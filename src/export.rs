//! STL and OBJ writers, plus readers used by acceptance tests.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;

use crate::error::{JefScadError, Result, invalid};
use crate::linalg::Point3;
use crate::mesh::{IndexedMesh, Mesh};

fn io_err(e: impl std::fmt::Display) -> JefScadError {
    JefScadError::Io(e.to_string())
}

/// `io_err` for a file that can't be read, naming it.
fn read_err(path: &Path) -> impl Fn(std::io::Error) -> JefScadError + '_ {
    move |e| JefScadError::Io(format!("cannot read {}: {e}", path.display()))
}

/// `io_err` for a file that can't be written, naming it.
fn write_err(path: &Path) -> impl Fn(std::io::Error) -> JefScadError + '_ {
    move |e| JefScadError::Io(format!("cannot write {}: {e}", path.display()))
}

fn facet_normal(a: Point3, b: Point3, c: Point3) -> Point3 {
    (b - a).cross(c - a).normalize().unwrap_or(Point3::ZERO)
}

pub fn export_stl(mesh: &Mesh, path: &Path, binary: bool) -> Result<()> {
    let indexed = mesh.to_indexed();
    if binary {
        write_stl_binary(&indexed, path)
    } else {
        write_stl_ascii(&indexed, path)
    }
}

fn write_stl_binary(mesh: &IndexedMesh, path: &Path) -> Result<()> {
    let mut file = File::create(path).map_err(write_err(path))?;
    let mut header = [0u8; 80];
    let text = b"jef-scad binary STL";
    header[..text.len()].copy_from_slice(text);
    file.write_all(&header).map_err(write_err(path))?;
    file.write_all(&(mesh.triangles.len() as u32).to_le_bytes())
        .map_err(write_err(path))?;
    for t in &mesh.triangles {
        let a = mesh.vertices[t[0] as usize];
        let b = mesh.vertices[t[1] as usize];
        let c = mesh.vertices[t[2] as usize];
        let n = facet_normal(a, b, c);
        for v in [n, a, b, c] {
            for comp in [v.x, v.y, v.z] {
                file.write_all(&(comp as f32).to_le_bytes())
                    .map_err(write_err(path))?;
            }
        }
        file.write_all(&0u16.to_le_bytes())
            .map_err(write_err(path))?;
    }
    Ok(())
}

fn write_stl_ascii(mesh: &IndexedMesh, path: &Path) -> Result<()> {
    let mut file = File::create(path).map_err(write_err(path))?;
    writeln!(file, "solid jef-scad").map_err(write_err(path))?;
    for t in &mesh.triangles {
        let a = mesh.vertices[t[0] as usize];
        let b = mesh.vertices[t[1] as usize];
        let c = mesh.vertices[t[2] as usize];
        let n = facet_normal(a, b, c);
        writeln!(file, "  facet normal {:e} {:e} {:e}", n.x, n.y, n.z).map_err(write_err(path))?;
        writeln!(file, "    outer loop").map_err(write_err(path))?;
        for v in [a, b, c] {
            writeln!(file, "      vertex {:e} {:e} {:e}", v.x, v.y, v.z)
                .map_err(write_err(path))?;
        }
        writeln!(file, "    endloop").map_err(write_err(path))?;
        writeln!(file, "  endfacet").map_err(write_err(path))?;
    }
    writeln!(file, "endsolid jef-scad").map_err(write_err(path))?;
    Ok(())
}

pub fn read_stl(path: &Path) -> Result<Mesh> {
    let mut file = File::open(path).map_err(read_err(path))?;
    let mut data = Vec::new();
    file.read_to_end(&mut data).map_err(read_err(path))?;
    if data.len() >= 84 {
        let count = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
        if data.len() == 84 + count * 50 {
            return read_stl_binary(&data);
        }
    }
    read_stl_ascii(&data)
}

fn read_stl_binary(data: &[u8]) -> Result<Mesh> {
    let count = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut weld: std::collections::HashMap<(u64, u64, u64), u32> =
        std::collections::HashMap::new();
    let mut offset = 84;
    for _ in 0..count {
        let mut vals = [0f32; 12];
        for (i, v) in vals.iter_mut().enumerate() {
            let start = offset + i * 4;
            *v = f32::from_le_bytes([
                data[start],
                data[start + 1],
                data[start + 2],
                data[start + 3],
            ]);
        }
        let mut tri = [0u32; 3];
        for (k, slot) in tri.iter_mut().enumerate() {
            let p = Point3::new(
                vals[(k + 1) * 3] as f64,
                vals[(k + 1) * 3 + 1] as f64,
                vals[(k + 1) * 3 + 2] as f64,
            );
            let key = (p.x.to_bits(), p.y.to_bits(), p.z.to_bits());
            let id = *weld.entry(key).or_insert_with(|| {
                let id = vertices.len() as u32;
                vertices.push(p);
                id
            });
            *slot = id;
        }
        triangles.push(tri);
        offset += 50;
    }
    Mesh::from_indexed(&vertices, &triangles)
}

fn read_stl_ascii(data: &[u8]) -> Result<Mesh> {
    let text = std::str::from_utf8(data).map_err(io_err)?;
    if !text.contains("facet") && !text.contains("vertex") {
        return invalid("not an STL file");
    }
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut weld: std::collections::HashMap<(u64, u64, u64), u32> =
        std::collections::HashMap::new();
    let mut current: Vec<u32> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("vertex") {
            let nums: Vec<f64> = rest
                .split_whitespace()
                .map(|s| s.parse::<f64>())
                .collect::<std::result::Result<_, _>>()
                .map_err(io_err)?;
            if nums.len() != 3 {
                return invalid("bad vertex line in ASCII STL");
            }
            let p = Point3::new(nums[0], nums[1], nums[2]);
            let key = (p.x.to_bits(), p.y.to_bits(), p.z.to_bits());
            let id = *weld.entry(key).or_insert_with(|| {
                let id = vertices.len() as u32;
                vertices.push(p);
                id
            });
            current.push(id);
        } else if line.starts_with("endfacet") {
            if current.len() != 3 {
                return invalid("facet does not have three vertices");
            }
            triangles.push([current[0], current[1], current[2]]);
            current.clear();
        }
    }
    Mesh::from_indexed(&vertices, &triangles)
}

pub fn export_obj(mesh: &Mesh, path: &Path) -> Result<()> {
    let indexed = mesh.to_indexed();
    let mut file = File::create(path).map_err(write_err(path))?;
    for v in &indexed.vertices {
        writeln!(file, "v {:e} {:e} {:e}", v.x, v.y, v.z).map_err(write_err(path))?;
    }
    if let Some(normals) = &indexed.normals {
        for n in normals {
            writeln!(file, "vn {:e} {:e} {:e}", n.x, n.y, n.z).map_err(write_err(path))?;
        }
    }
    for t in &indexed.triangles {
        writeln!(file, "f {} {} {}", t[0] + 1, t[1] + 1, t[2] + 1).map_err(write_err(path))?;
    }
    Ok(())
}

pub fn read_obj(path: &Path) -> Result<Mesh> {
    let file = File::open(path).map_err(read_err(path))?;
    let reader = BufReader::new(file);
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for line in reader.lines() {
        let line = line.map_err(read_err(path))?;
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("v ") {
            let nums: Vec<f64> = rest
                .split_whitespace()
                .map(|s| s.parse::<f64>())
                .collect::<std::result::Result<_, _>>()
                .map_err(io_err)?;
            if nums.len() < 3 {
                return invalid("bad vertex line in OBJ");
            }
            vertices.push(Point3::new(nums[0], nums[1], nums[2]));
        } else if let Some(rest) = line.strip_prefix("f ") {
            let mut face = Vec::new();
            for token in rest.split_whitespace() {
                let idx = token.split('/').next().unwrap_or(token);
                let i: i64 = idx.parse().map_err(io_err)?;
                if i <= 0 {
                    return invalid("OBJ indices must be 1-based and positive");
                }
                face.push((i - 1) as u32);
            }
            if face.len() != 3 {
                return invalid("only triangular OBJ faces are supported");
            }
            triangles.push([face[0], face[1], face[2]]);
        }
    }
    Mesh::from_indexed(&vertices, &triangles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::Context;
    use crate::compiler::build_cuboid;
    use crate::linalg::Mat4;
    use crate::mesher::{MeshParams, mesh_solid_set};
    use crate::tolerance::Tolerance;

    fn cube() -> Mesh {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        mesh_solid_set(&ctx, set, &MeshParams::default()).unwrap()
    }

    #[test]
    fn stl_binary_round_trip() {
        let mesh = cube();
        let dir = std::env::temp_dir();
        let path = dir.join(format!("jef-scad-test-{}.stl", std::process::id()));
        export_stl(&mesh, &path, true).unwrap();
        let re = read_stl(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(re.is_watertight());
        assert!((re.volume() - 8000.0).abs() < 1e-2);
    }

    #[test]
    fn stl_ascii_round_trip() {
        let mesh = cube();
        let dir = std::env::temp_dir();
        let path = dir.join(format!("jef-scad-test-ascii-{}.stl", std::process::id()));
        export_stl(&mesh, &path, false).unwrap();
        let re = read_stl(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(re.is_watertight());
        assert!((re.volume() - 8000.0).abs() < 1e-9);
    }

    #[test]
    fn obj_round_trip() {
        let mesh = cube();
        let dir = std::env::temp_dir();
        let path = dir.join(format!("jef-scad-test-{}.obj", std::process::id()));
        export_obj(&mesh, &path).unwrap();
        let re = read_obj(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(re.vertex_count(), mesh.vertex_count());
        assert_eq!(re.face_count(), mesh.face_count());
        assert!((re.volume() - 8000.0).abs() < 1e-9);
    }
}
