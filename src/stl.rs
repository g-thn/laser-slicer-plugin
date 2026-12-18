//! Binary STL of one flat part, for 3D printing: its outline extruded by the material thickness,
//! lying on the bed (z from 0 to the thickness), its corner at the origin. Millimetres.

use geo::orient::{Direction, Orient};
use geo::{BoundingRect, MultiPolygon, TriangulateEarcut};

type V3 = [f32; 3];

/// The STL bytes of `cut` (the part as laser cut, drawn in its own 2D frame) extruded by `t` mm.
/// `name` goes into the 80-byte header.
pub fn part_stl(cut: &MultiPolygon<f64>, t: f64, name: &str) -> Vec<u8> {
    let (dx, dy) = cut.bounding_rect().map(|r| (r.min().x, r.min().y)).unwrap_or((0.0, 0.0));
    let at = |x: f64, y: f64, z: f64| -> V3 { [(x - dx) as f32, (y - dy) as f32, z as f32] };
    let mut tris: Vec<[V3; 3]> = Vec::new();
    for poly in cut.0.iter().map(|p| p.orient(Direction::Default)) {
        // Top and bottom: the outline with its holes, in triangles; each turned to face out.
        for tri in poly.earcut_triangles() {
            let [a, b, c] = [tri.v1(), tri.v2(), tri.v3()];
            let ccw = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) > 0.0;
            let (b, c) = if ccw { (b, c) } else { (c, b) };
            tris.push([at(a.x, a.y, t), at(b.x, b.y, t), at(c.x, c.y, t)]);
            tris.push([at(a.x, a.y, 0.0), at(c.x, c.y, 0.0), at(b.x, b.y, 0.0)]);
        }
        // Walls: outer rings run anticlockwise and holes clockwise, so the material is always on
        // the left of each edge and the wall faces right.
        for ring in std::iter::once(poly.exterior()).chain(poly.interiors().iter()) {
            for l in ring.lines() {
                let (a, b) = (l.start, l.end);
                if (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 {
                    continue;
                }
                let (a0, b0, a1, b1) = (at(a.x, a.y, 0.0), at(b.x, b.y, 0.0), at(a.x, a.y, t), at(b.x, b.y, t));
                tris.push([a0, b0, b1]);
                tris.push([a0, b1, a1]);
            }
        }
    }
    let mut out = Vec::with_capacity(84 + 50 * tris.len());
    let mut head = format!("laser-slicer {name}, {t} mm thick").into_bytes();
    head.resize(80, b' ');
    out.extend_from_slice(&head);
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for [a, b, c] in &tris {
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        for x in [n[0] / l, n[1] / l, n[2] / l] {
            out.extend_from_slice(&x.to_le_bytes());
        }
        for p in [a, b, c] {
            for x in p {
                out.extend_from_slice(&x.to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}
