//! Mesh sectioning and small 2D helpers.
//!
//! A section is computed per plane: every triangle that straddles the plane gives one segment,
//! whose two ends are named by the mesh edges they lie on. Chaining by edge name (not by
//! coordinates) gives closed loops for any closed mesh, with no tolerance to tune.

use geo::{BooleanOps, Coord, LineString, MultiPolygon, Polygon};
use std::collections::{HashMap, HashSet};

pub type P2 = [f64; 2];

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub pos: Vec<[f64; 3]>,
    pub tri: Vec<[u32; 3]>,
}

impl Mesh {
    pub fn bbox(&self) -> ([f64; 3], [f64; 3]) {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in &self.pos {
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
        (lo, hi)
    }

    /// The mesh in the frame whose rows are `basis` (unit, right-handed): p' = (e1·p, e2·p, e3·p).
    pub fn in_basis(&self, b: &[[f64; 3]; 3]) -> Mesh {
        let dot = |e: &[f64; 3], p: &[f64; 3]| e[0] * p[0] + e[1] * p[1] + e[2] * p[2];
        Mesh {
            pos: self
                .pos
                .iter()
                .map(|p| [dot(&b[0], p), dot(&b[1], p), dot(&b[2], p)])
                .collect(),
            tri: self.tri.clone(),
        }
    }
}

/// The section of `mesh` with the plane `coord[axis] == c`, in the 2D frame (coord[uv[0]], coord[uv[1]]).
/// Regions are filled even-odd, so holes and islands come out right.
///
/// A plane lying on a flat face (a slice through the top of a box) is ambiguous: it is moved a
/// hundred-thousandth of a millimetre up and down, and the fuller section is kept.
pub fn section(mesh: &Mesh, axis: usize, c: f64, uv: [usize; 2]) -> MultiPolygon<f64> {
    if mesh.pos.iter().any(|p| (p[axis] - c).abs() < 1e-7) {
        let (a, b) = (
            section_at(mesh, axis, c + 1e-5, uv),
            section_at(mesh, axis, c - 1e-5, uv),
        );
        return if mp_area(&a) >= mp_area(&b) { a } else { b };
    }
    section_at(mesh, axis, c, uv)
}

fn section_at(mesh: &Mesh, axis: usize, c: f64, uv: [usize; 2]) -> MultiPolygon<f64> {
    // A vertex exactly on the plane counts as above it: then every crossing is on an edge
    // whose ends are strictly on opposite sides, and the loops stay closed.
    let above: Vec<bool> = mesh.pos.iter().map(|p| p[axis] - c >= 0.0).collect();
    let key = |a: u32, b: u32| if a < b { (a, b) } else { (b, a) };
    let mut point: HashMap<(u32, u32), P2> = HashMap::new();
    let mut adj: HashMap<(u32, u32), Vec<(u32, u32)>> = HashMap::new();
    for t in &mesh.tri {
        let s = [
            above[t[0] as usize],
            above[t[1] as usize],
            above[t[2] as usize],
        ];
        if s[0] == s[1] && s[1] == s[2] {
            continue;
        }
        let mut ends = Vec::with_capacity(2);
        for e in 0..3 {
            let (a, b) = (t[e], t[(e + 1) % 3]);
            if above[a as usize] != above[b as usize] {
                let k = key(a, b);
                point.entry(k).or_insert_with(|| {
                    let (pa, pb) = (mesh.pos[k.0 as usize], mesh.pos[k.1 as usize]);
                    let f = (c - pa[axis]) / (pb[axis] - pa[axis]);
                    let lerp = |i: usize| pa[i] + f * (pb[i] - pa[i]);
                    [lerp(uv[0]), lerp(uv[1])]
                });
                ends.push(k);
            }
        }
        if ends.len() == 2 && ends[0] != ends[1] {
            adj.entry(ends[0]).or_default().push(ends[1]);
            adj.entry(ends[1]).or_default().push(ends[0]);
        }
    }
    // Walk the loops.
    let mut rings: Vec<Vec<P2>> = Vec::new();
    let mut seen: HashSet<(u32, u32)> = HashSet::new();
    let mut starts: Vec<&(u32, u32)> = adj.keys().collect();
    starts.sort(); // deterministic output
    for &start in starts {
        if seen.contains(&start) {
            continue;
        }
        let mut ring = vec![point[&start]];
        seen.insert(start);
        let mut cur = start;
        loop {
            let next = adj[&cur].iter().find(|n| !seen.contains(n)).copied();
            match next {
                Some(n) => {
                    seen.insert(n);
                    ring.push(point[&n]);
                    cur = n;
                }
                None => break,
            }
        }
        if ring.len() >= 3 && ring_area(&ring).abs() > 1e-6 {
            rings.push(ring);
        }
    }
    rings_to_multipolygon(rings)
}

/// Even-odd nesting: a ring inside an even number of rings is an outline, inside an odd number a hole.
pub fn rings_to_multipolygon(mut rings: Vec<Vec<P2>>) -> MultiPolygon<f64> {
    rings.sort_by(|a, b| ring_area(b).abs().total_cmp(&ring_area(a).abs()));
    let n = rings.len();
    let mut depth = vec![0usize; n];
    let mut parent = vec![usize::MAX; n];
    for i in 0..n {
        let probe = ring_probe(&rings[i]);
        // The smallest larger ring that contains it is its parent.
        for j in (0..i).rev() {
            if point_in_ring(probe, &rings[j]) {
                parent[i] = j;
                depth[i] = depth[j] + 1;
                break;
            }
        }
    }
    let mut polys: Vec<(LineString<f64>, Vec<LineString<f64>>)> = Vec::new();
    let mut index_of = vec![usize::MAX; n];
    for i in 0..n {
        if depth[i] % 2 == 0 {
            index_of[i] = polys.len();
            polys.push((to_ls(&rings[i]), vec![]));
        } else if parent[i] != usize::MAX && index_of[parent[i]] != usize::MAX {
            polys[index_of[parent[i]]].1.push(to_ls(&rings[i]));
        }
    }
    let mp = MultiPolygon::new(polys.into_iter().map(|(e, h)| Polygon::new(e, h)).collect());
    normalize(&mp)
}

/// Run a polygon through the boolean engine once, which fixes orientation and touching rings.
pub fn normalize(mp: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    mp.union(&MultiPolygon::new(vec![]))
}

pub fn to_ls(r: &[P2]) -> LineString<f64> {
    let mut v: Vec<Coord<f64>> = r.iter().map(|p| Coord { x: p[0], y: p[1] }).collect();
    if v.first() != v.last() {
        v.push(v[0]);
    }
    LineString::new(v)
}

pub fn ring_area(r: &[P2]) -> f64 {
    let mut a = 0.0;
    for i in 0..r.len() {
        let (p, q) = (r[i], r[(i + 1) % r.len()]);
        a += p[0] * q[1] - q[0] * p[1];
    }
    a * 0.5
}

/// A point just beside a ring's first edge, for nesting tests that never land on a boundary.
fn ring_probe(r: &[P2]) -> P2 {
    let (p, q) = (r[0], r[1]);
    [(p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5]
}

pub fn point_in_ring(p: P2, r: &[P2]) -> bool {
    let mut inside = false;
    let n = r.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (r[i], r[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if p[0] < x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Every ring of a multipolygon (outlines and holes) as open point lists (no repeated last point).
pub fn rings_of(mp: &MultiPolygon<f64>) -> Vec<Vec<P2>> {
    let mut out = Vec::new();
    for poly in mp {
        for ls in std::iter::once(poly.exterior()).chain(poly.interiors()) {
            let mut r: Vec<P2> = ls.coords().map(|c| [c.x, c.y]).collect();
            if r.len() > 1 && r.first() == r.last() {
                r.pop();
            }
            if r.len() >= 3 {
                out.push(r);
            }
        }
    }
    out
}

pub fn point_in_mp(p: P2, rings: &[Vec<P2>]) -> bool {
    rings.iter().filter(|r| point_in_ring(p, r)).count() % 2 == 1
}

fn seg_dist2(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (x, y) = (a[0] + t * dx - p[0], a[1] + t * dy - p[1]);
    x * x + y * y
}

pub fn dist_to_boundary(p: P2, rings: &[Vec<P2>]) -> f64 {
    let mut d = f64::INFINITY;
    for r in rings {
        for i in 0..r.len() {
            d = d.min(seg_dist2(p, r[i], r[(i + 1) % r.len()]));
        }
    }
    d.sqrt()
}

fn segs_cross(a: P2, b: P2, c: P2, d: P2) -> bool {
    let o = |p: P2, q: P2, r: P2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0)
}

/// Is the axis-aligned box [lo, hi] wholly inside the filled region?
pub fn rect_inside(lo: P2, hi: P2, rings: &[Vec<P2>]) -> bool {
    let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
    if !corners.iter().all(|&c| point_in_mp(c, rings)) {
        return false;
    }
    for r in rings {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            if a[0] > lo[0] && a[0] < hi[0] && a[1] > lo[1] && a[1] < hi[1] {
                return false;
            }
            for k in 0..4 {
                if segs_cross(a, b, corners[k], corners[(k + 1) % 4]) {
                    return false;
                }
            }
        }
    }
    true
}

/// Where the vertical line u = u0 is inside the region: sorted, disjoint [v0, v1] intervals.
pub fn vertical_intervals(rings: &[Vec<P2>], u0: f64) -> Vec<[f64; 2]> {
    let mut vs = Vec::new();
    for r in rings {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            if (a[0] <= u0) != (b[0] <= u0) {
                vs.push(a[1] + (u0 - a[0]) * (b[1] - a[1]) / (b[0] - a[0]));
            }
        }
    }
    vs.sort_by(f64::total_cmp);
    vs.chunks_exact(2)
        .map(|c| [c[0], c[1]])
        .filter(|c| c[1] > c[0])
        .collect()
}

pub fn intersect_intervals(a: &[[f64; 2]], b: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for x in a {
        for y in b {
            let (lo, hi) = (x[0].max(y[0]), x[1].min(y[1]));
            if hi > lo {
                out.push([lo, hi]);
            }
        }
    }
    out
}

pub fn rect(lo: P2, hi: P2) -> Polygon<f64> {
    Polygon::new(to_ls(&[lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]]), vec![])
}

pub fn circle(c: P2, r: f64, n: usize) -> Polygon<f64> {
    let pts: Vec<P2> = (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect();
    Polygon::new(to_ls(&pts), vec![])
}

/// Douglas-Peucker on a closed ring; keeps at least a triangle.
pub fn simplify_ring(r: &[P2], eps: f64) -> Vec<P2> {
    if r.len() <= 4 || eps <= 0.0 {
        return r.to_vec();
    }
    // Split at the vertex farthest from the first, then simplify both open halves.
    let far = (1..r.len())
        .max_by(|&i, &j| {
            let d = |k: usize| (r[k][0] - r[0][0]).powi(2) + (r[k][1] - r[0][1]).powi(2);
            d(i).total_cmp(&d(j))
        })
        .unwrap();
    let mut a: Vec<P2> = r[..=far].to_vec();
    let mut b: Vec<P2> = r[far..].to_vec();
    b.push(r[0]);
    a = dp(&a, eps);
    b = dp(&b, eps);
    a.pop();
    b.pop();
    a.extend(b);
    if a.len() < 3 { r.to_vec() } else { a }
}

fn dp(pts: &[P2], eps: f64) -> Vec<P2> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0usize, n - 1)];
    let e2 = eps * eps;
    while let Some((s, e)) = stack.pop() {
        let mut best = (0usize, 0.0f64);
        for i in s + 1..e {
            let d = seg_dist2(pts[i], pts[s], pts[e]);
            if d > best.1 {
                best = (i, d);
            }
        }
        if best.1 > e2 {
            keep[best.0] = true;
            stack.push((s, best.0));
            stack.push((best.0, e));
        }
    }
    pts.iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(p, _)| *p)
        .collect()
}

pub fn mp_area(mp: &MultiPolygon<f64>) -> f64 {
    use geo::Area;
    mp.unsigned_area()
}

pub fn bbox2(rings: &[Vec<P2>]) -> (P2, P2) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for r in rings {
        for p in r {
            for a in 0..2 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
    }
    (lo, hi)
}

/// A point well inside the region: the grid point farthest from any edge.
pub fn interior_point(rings: &[Vec<P2>]) -> Option<P2> {
    let (lo, hi) = bbox2(rings);
    let step = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / 40.0).max(1e-3);
    let mut best: Option<(f64, P2)> = None;
    let mut y = lo[1] + step / 2.0;
    while y < hi[1] {
        let mut x = lo[0] + step / 2.0;
        while x < hi[0] {
            let p = [x, y];
            if point_in_mp(p, rings) {
                let d = dist_to_boundary(p, rings);
                if best.is_none_or(|b| d > b.0) {
                    best = Some((d, p));
                }
            }
            x += step;
        }
        y += step;
    }
    best.map(|b| b.1)
}

/// Where the line `o + t d` (d a unit vector) is inside the region: sorted [t0, t1] intervals.
pub fn line_intervals(rings: &[Vec<P2>], o: P2, d: P2) -> Vec<[f64; 2]> {
    let side = |p: P2| d[0] * (p[1] - o[1]) - d[1] * (p[0] - o[0]);
    let along = |p: P2| d[0] * (p[0] - o[0]) + d[1] * (p[1] - o[1]);
    let mut ts = Vec::new();
    for r in rings {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            let (sa, sb) = (side(a), side(b));
            if (sa <= 0.0) != (sb <= 0.0) {
                let f = sa / (sa - sb);
                ts.push(along(a) + f * (along(b) - along(a)));
            }
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.chunks_exact(2)
        .map(|c| [c[0], c[1]])
        .filter(|c| c[1] > c[0])
        .collect()
}

/// A w-wide strip along `o + t d` for t in [t0, t1].
pub fn strip(o: P2, d: P2, t0: f64, t1: f64, w: f64) -> Polygon<f64> {
    let n = [-d[1] * w / 2.0, d[0] * w / 2.0];
    let at = |t: f64, s: f64| [o[0] + t * d[0] + s * n[0], o[1] + t * d[1] + s * n[1]];
    Polygon::new(
        to_ls(&[at(t0, -1.0), at(t1, -1.0), at(t1, 1.0), at(t0, 1.0)]),
        vec![],
    )
}
