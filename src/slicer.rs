//! Turning a body into flat parts.
//!
//! * Interlocked (egg-crate / waffle): two families of upright slices, one across X and one
//!   across Y. Where two slices cross, each segment they share is notched from its middle: the A
//!   slice from there up through its top edge, the B slice from its bottom edge up to there.
//! * Stacked: horizontal layers one sheet thick, glued in order. Each layer carries an engraved
//!   outline of the layer above, and optional dowel holes through every layer.

use crate::font;
use crate::geom::*;
use geo::{BooleanOps, MultiPolygon};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Interlocked,
    Stacked,
    /// Upright fins fanned around the up axis, held by horizontal rings they slot into.
    Radial,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub mode: Mode,
    /// 0 = X, 1 = Y, 2 = Z: the axis that points up when the model stands assembled.
    pub up: usize,
    /// Any up direction instead of `up` (need not be unit length).
    pub up_vector: Option<[f64; 3]>,
    /// Degrees to turn the slicing grid about the up direction: the A/B rows of interlocked
    /// slices, or where radial's first fin points. Stacked layers don't change.
    pub grid_angle: f64,
    pub thickness: f64,
    /// Extra slot width so parts slide together (added to the thickness).
    pub clearance: f64,
    /// Width of the laser's cut. Slots are drawn narrower by this, since the beam widens them.
    pub kerf: f64,
    pub spacing_a: f64,
    pub spacing_b: f64,
    pub scale: f64,
    pub labels: bool,
    pub label_height: f64,
    pub guides: bool,
    pub dowel_diameter: f64,
    pub min_part_area: f64,
    pub simplify: f64,
    pub max_slices: usize,
    /// Radial: how many fins around the axis.
    pub radial_count: usize,
    /// Radial: distance between the horizontal rings.
    pub ring_spacing: f64,
    /// Radial: where the fins stop short of the axis (0 = just far enough that neighbours clear).
    pub hub_radius: f64,
}

impl Options {
    /// The slicing frame as rows e1, e2, e3 (world coordinates): e3 points up, and e1, e2 are
    /// the directions the A and B slices are spaced along (before `grid_angle` turns them).
    /// The X / Y / Z presets keep the cyclic frames (Y, Z, X), (Z, X, Y) and (X, Y, Z).
    /// For a vector, e1 comes from the world axis least aligned with it.
    pub fn basis(&self) -> [[f64; 3]; 3] {
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let unit = |a: [f64; 3]| {
            let l = dot(a, a).sqrt();
            [a[0] / l, a[1] / l, a[2] / l]
        };
        let (e1, e3) = match self.up_vector {
            Some(v) if dot(v, v) > 1e-18 => {
                let u = unit(v);
                let r = *axes
                    .iter()
                    .min_by(|a, b| dot(**a, u).abs().total_cmp(&dot(**b, u).abs()))
                    .unwrap();
                let k = dot(r, u);
                (unit([r[0] - k * u[0], r[1] - k * u[1], r[2] - k * u[2]]), u)
            }
            _ => {
                let up = self.up.min(2);
                (axes[(up + 1) % 3], axes[up])
            }
        };
        let e2 = cross(e3, e1);
        let (s, c) = self.grid_angle.to_radians().sin_cos();
        let f1 = [
            c * e1[0] + s * e2[0],
            c * e1[1] + s * e2[1],
            c * e1[2] + s * e2[2],
        ];
        let f2 = [
            -s * e1[0] + c * e2[0],
            -s * e1[1] + c * e2[1],
            -s * e1[2] + c * e2[2],
        ];
        [f1, f2, e3]
    }
}

impl Default for Options {
    fn default() -> Self {
        Options {
            mode: Mode::Interlocked,
            up: 2,
            up_vector: None,
            grid_angle: 0.0,
            thickness: 3.0,
            clearance: 0.05,
            kerf: 0.1,
            spacing_a: 20.0,
            spacing_b: 20.0,
            scale: 1.0,
            labels: true,
            label_height: 5.0,
            guides: true,
            dowel_diameter: 0.0,
            min_part_area: 4.0,
            simplify: 0.02,
            max_slices: 150,
            radial_count: 12,
            ring_spacing: 30.0,
            hub_radius: 0.0,
        }
    }
}

/// One flat part, in its own 2D frame.
#[derive(Clone, Debug)]
pub struct Piece {
    pub label: String,
    /// Which slice it came from: 'A' (plane x = pos, drawn as (y, z)), 'B' (plane y = pos, drawn
    /// as (x, z)) or 'L' (plane z = pos, drawn as (x, y)), in the frame with `up` turned to Z and
    /// the model scaled. Nesting moves the outline but keeps these.
    pub family: char,
    pub pos: f64,
    /// The part's plane in 3D, in the same frame: a point (u, v) of the outline is at
    /// origin + u x + v y. The plate is the material's thickness, centred on this plane.
    pub frame: Frame3,
    /// Closed outlines to cut (outer edges, holes and slots).
    pub cut: Vec<Vec<P2>>,
    /// Open or closed polylines to engrave or score.
    pub engrave: Vec<Vec<P2>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame3 {
    pub origin: [f64; 3],
    pub x: [f64; 3],
    pub y: [f64; 3],
}

impl Frame3 {
    fn of(family: char, pos: f64) -> Frame3 {
        match family {
            'A' => Frame3 {
                origin: [pos, 0.0, 0.0],
                x: [0.0, 1.0, 0.0],
                y: [0.0, 0.0, 1.0],
            },
            'B' => Frame3 {
                origin: [0.0, pos, 0.0],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 0.0, 1.0],
            },
            _ => Frame3 {
                origin: [0.0, 0.0, pos],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
            },
        }
    }
}

/// Where each slice sits, for the assembly guide.
#[derive(Clone, Debug)]
pub struct SliceInfo {
    pub family: char,
    pub index: usize,
    pub pos: f64,
    /// Extent across the slice, in the other horizontal axis (or the layer's bbox for stacked).
    pub extent: [f64; 2],
    pub parts: Vec<String>,
    /// How many separate areas the section had before any slot was cut.
    pub regions: usize,
}

#[derive(Debug, Default)]
pub struct Result {
    pub pieces: Vec<Piece>,
    pub slices: Vec<SliceInfo>,
    pub crossings: usize,
    pub warnings: Vec<String>,
    /// Model bbox after scaling and turning up to Z.
    pub bbox: ([f64; 3], [f64; 3]),
    /// Stacked: footprint rings per layer, bottom first, for the guide. Radial: the rings' outlines.
    pub layer_rings: Vec<Vec<Vec<P2>>>,
    /// Radial: the axis (x, y) and where the fins start.
    pub axis: P2,
    pub hub_radius: f64,
    /// Assembly notes: parts that go in from the unusual side.
    pub notes: Vec<String>,
    /// The family whose parts slide in ('A', 'B' or 'R'); the others stand.
    pub movers: char,
    /// Notes waiting for their parts' labels: (family, slice index, a point in the part) for
    /// each `{}` in the wording, in order.
    pending: Vec<(Vec<(char, usize, P2)>, String)>,
}

pub fn slice(bodies: &[Mesh], o: &Options) -> std::result::Result<Result, String> {
    if bodies.iter().all(|m| m.tri.is_empty()) {
        return Err("the body has no triangles to slice".into());
    }
    if !(o.thickness > 0.0) {
        return Err("material thickness must be more than 0".into());
    }
    let meshes: Vec<Mesh> = bodies
        .iter()
        .map(|m| {
            let mut m = m.in_basis(&o.basis());
            for p in &mut m.pos {
                for v in p.iter_mut() {
                    *v *= o.scale;
                }
            }
            m
        })
        .collect();
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for m in &meshes {
        let (l, h) = m.bbox();
        for a in 0..3 {
            lo[a] = lo[a].min(l[a]);
            hi[a] = hi[a].max(h[a]);
        }
    }
    let mut res = Result {
        bbox: (lo, hi),
        ..Default::default()
    };
    match o.mode {
        Mode::Interlocked => interlocked(&meshes, o, &mut res)?,
        Mode::Stacked => stacked(&meshes, o, &mut res)?,
        Mode::Radial => radial(&meshes, o, &mut res)?,
    }
    if res.pieces.is_empty() {
        return Err(
            "no parts came out: check the thickness and spacing against the size of the body"
                .into(),
        );
    }
    name_notes(&mut res);
    Ok(res)
}

/// Positions of `n` evenly spaced planes across [lo, hi], centred, `spacing` apart.
fn positions(
    lo: f64,
    hi: f64,
    spacing: f64,
    max: usize,
    warnings: &mut Vec<String>,
    what: &str,
) -> Vec<f64> {
    let span = hi - lo;
    let mut spacing = spacing.max(1e-3);
    let mut n = (span / spacing).floor() as usize;
    if n > max {
        warnings.push(format!(
            "{what}: {n} slices would be too many; using {max} (spacing widened)"
        ));
        n = max;
        spacing = span / n as f64;
    }
    let n = n.max(1);
    let start = lo + (span - (n as f64 - 1.0) * spacing) / 2.0;
    (0..n).map(|i| start + i as f64 * spacing).collect()
}

fn section_all(meshes: &[Mesh], axis: usize, c: f64, uv: [usize; 2]) -> MultiPolygon<f64> {
    let mut acc = MultiPolygon::new(vec![]);
    for (k, m) in meshes.iter().enumerate() {
        let s = section(m, axis, c, uv);
        acc = if k == 0 { s } else { acc.union(&s) };
    }
    acc
}

const OPEN_MM: f64 = 0.4;

/// Split a region into its separate parts, dropping crumbs, and simplify the outlines.
fn parts_of(mp: &MultiPolygon<f64>, o: &Options) -> Vec<Vec<Vec<P2>>> {
    // Opening (shrink, then grow back) by 0.4 mm removes hairlines and spikes thinner than
    // 0.8 mm, which a laser cannot cut cleanly, such as where a slice grazes a curved surface.
    // Inside corners and gaps (slots) keep their size; outside corners get a 0.4 mm round,
    // which also eases a slot's mouth.
    let opened = {
        use geo::Buffer;
        mp.buffer(-OPEN_MM).buffer(OPEN_MM)
    };
    let mp = &opened;
    let mut out = Vec::new();
    for poly in mp {
        let single = MultiPolygon::new(vec![poly.clone()]);
        let area = mp_area(&single);
        if area < o.min_part_area {
            continue;
        }
        // Mean width, 2 x area / perimeter: drops the hairline slivers a slice makes where it
        // only grazes the surface.
        let perimeter: f64 = rings_of(&single)
            .iter()
            .map(|r| {
                (0..r.len())
                    .map(|i| {
                        let (a, b) = (r[i], r[(i + 1) % r.len()]);
                        (b[0] - a[0]).hypot(b[1] - a[1])
                    })
                    .sum::<f64>()
            })
            .sum();
        if perimeter > 0.0 && 2.0 * area / perimeter < 1.0 {
            continue;
        }
        let rings: Vec<Vec<P2>> = rings_of(&single)
            .into_iter()
            .map(|r| simplify_ring(&r, o.simplify))
            .filter(|r| r.len() >= 3 && ring_area(r).abs() > 1e-4)
            .collect();
        if !rings.is_empty() {
            out.push(rings);
        }
    }
    out
}

fn part_label(base: &str, k: usize, n: usize) -> String {
    if n == 1 {
        base.to_string()
    } else {
        format!("{base}-{}", k + 1)
    }
}

fn interlocked(meshes: &[Mesh], o: &Options, res: &mut Result) -> std::result::Result<(), String> {
    let (lo, hi) = res.bbox;
    let xs = positions(
        lo[0],
        hi[0],
        o.spacing_a,
        o.max_slices,
        &mut res.warnings,
        "A slices (across X)",
    );
    let ys = positions(
        lo[1],
        hi[1],
        o.spacing_b,
        o.max_slices,
        &mut res.warnings,
        "B slices (across Y)",
    );
    // A_i: plane x = xs[i], drawn as (y, z). B_j: plane y = ys[j], drawn as (x, z).
    let sec_a: Vec<MultiPolygon<f64>> = xs
        .iter()
        .map(|&x| section_all(meshes, 0, x, [1, 2]))
        .collect();
    let sec_b: Vec<MultiPolygon<f64>> = ys
        .iter()
        .map(|&y| section_all(meshes, 1, y, [0, 2]))
        .collect();
    let rings_a: Vec<Vec<Vec<P2>>> = sec_a.iter().map(rings_of).collect();
    let rings_b: Vec<Vec<Vec<P2>>> = sec_b.iter().map(rings_of).collect();

    let _ = (&rings_a, &rings_b);
    let w = (o.thickness + o.clearance - o.kerf).max(0.1);
    let min_overlap = (o.thickness * 0.5).max(0.5);
    let mut areas_a: Vec<Vec<Area>> = sec_a.iter().map(|m| areas_of(m, o)).collect();
    let mut areas_b: Vec<Vec<Area>> = sec_b.iter().map(|m| areas_of(m, o)).collect();
    let mut marks_a: Vec<Vec<(P2, String)>> = vec![vec![]; xs.len()];
    let mut marks_b: Vec<Vec<(P2, String)>> = vec![vec![]; ys.len()];
    // A_i meets B_j on the vertical line y = y_j in A's (y, z), x = x_i in B's (x, z); t = z.
    // A parts are notched from the top and stand first; B parts, notched from the bottom, go on.
    let line = |i: usize, j: usize| Line {
        of: [ys[j], 0.0],
        df: [0.0, 1.0],
        os: [xs[i], 0.0],
        ds: [0.0, 1.0],
        t_min: f64::NEG_INFINITY,
    };
    notch(
        &mut areas_a,
        &mut areas_b,
        &line,
        ('A', 'B'),
        w,
        min_overlap,
        o,
        &mut marks_a,
        &mut marks_b,
        "Some parts sit above others along a crossing, so the usual order (all A, then all B) jams. Put the parts in this order, each lowered from above:",
        res,
    );
    res.movers = 'B';
    for i in 0..xs.len() {
        let (cut, slotted) = cut_areas(&areas_a[i]);
        build(
            o,
            res,
            'A',
            i,
            xs[i],
            Frame3::of('A', xs[i]),
            &sec_a[i],
            &cut,
            slotted,
            &marks_a[i],
            None,
        );
    }
    for j in 0..ys.len() {
        let (cut, slotted) = cut_areas(&areas_b[j]);
        build(
            o,
            res,
            'B',
            j,
            ys[j],
            Frame3::of('B', ys[j]),
            &sec_b[j],
            &cut,
            slotted,
            &marks_b[j],
            None,
        );
    }
    if res.crossings == 0 {
        res.warnings
            .push("no slices cross each other: reduce the spacing".into());
    }
    Ok(())
}

/// Fill in pending notes with labels: the part of that slice holding the point (or, failing
/// that, the nearest one).
fn name_notes(res: &mut Result) {
    for (refs, text) in std::mem::take(&mut res.pending) {
        let mut out = text;
        for (family, idx, at) in refs {
            let base = format!("{family}{}", idx + 1);
            let mine: Vec<&Piece> = res
                .pieces
                .iter()
                .filter(|p| {
                    p.family == family
                        && (p.label == base || p.label.starts_with(&format!("{base}-")))
                })
                .collect();
            let hit = mine.iter().find(|p| point_in_mp(at, &p.cut)).or_else(|| {
                mine.iter().min_by(|a, b| {
                    dist_to_boundary(at, &a.cut).total_cmp(&dist_to_boundary(at, &b.cut))
                })
            });
            let label = hit.map(|p| p.label.clone()).unwrap_or(base);
            out = out.replacen("{}", &label, 1);
        }
        res.notes.push(out);
    }
}

fn mark_height(o: &Options) -> f64 {
    (o.label_height * 0.6).max(1.5)
}

/// Split a slice (its slots already cut) into parts, label them and add them to the result.
#[allow(clippy::too_many_arguments)]
fn build(
    o: &Options,
    res: &mut Result,
    family: char,
    idx: usize,
    pos: f64,
    frame: Frame3,
    sec: &MultiPolygon<f64>,
    cutp: &MultiPolygon<f64>,
    slotted: bool,
    marks: &[(P2, String)],
    extent: Option<[f64; 2]>,
) {
    if sec.0.is_empty() {
        return;
    }
    let before = parts_of(sec, o).len();
    let parts = parts_of(cutp, o);
    if parts.len() > before {
        // Name the pieces that came off: everything but the biggest of each original area is a
        // fair approximation, and for the usual case (a sliver off one area) exact.
        let mut sizes: Vec<(f64, usize)> = parts
            .iter()
            .enumerate()
            .map(|(k, r)| (r.iter().map(|c| ring_area(c)).sum::<f64>().abs(), k))
            .collect();
        sizes.sort_by(|a, b| b.0.total_cmp(&a.0));
        let off: Vec<String> = sizes
            .iter()
            .skip(before)
            .map(|(a, k)| {
                format!(
                    "{} ({:.0} mm²)",
                    part_label(&format!("{family}{}", idx + 1), *k, parts.len()),
                    a
                )
            })
            .collect();
        res.warnings.push(format!(
            "{family}{}: no slot position could keep it whole, so {} came off as separate part(s): {}. \
             Glue them back on, or change the spacing or grid rotation so the slices miss that spot",
            idx + 1,
            parts.len() - before,
            off.join(", ")
        ));
    }
    if !slotted && !parts.is_empty() {
        res.warnings.push(format!(
            "{family}{}: crosses no other slice, so nothing holds it in place",
            idx + 1
        ));
    }
    let base = format!("{family}{}", idx + 1);
    let mut names = Vec::new();
    for (k, rings) in parts.iter().enumerate() {
        let label = part_label(&base, k, parts.len());
        let mut piece = Piece {
            label: label.clone(),
            family,
            pos,
            frame,
            cut: rings.clone(),
            engrave: vec![],
        };
        if o.labels {
            let mut taken: Vec<(P2, P2)> = Vec::new();
            place_label(&mut piece, &label, o.label_height, &mut taken);
            for (c, partner) in marks {
                try_text(&mut piece, partner, *c, mark_height(o), &mut taken);
            }
        }
        names.push(label);
        res.pieces.push(piece);
    }
    let extent = extent.unwrap_or_else(|| {
        let (blo, bhi) = bbox2(&rings_of(sec));
        [blo[0], bhi[0]]
    });
    res.slices.push(SliceInfo {
        family,
        index: idx,
        pos,
        extent,
        parts: names,
        regions: before,
    });
}

// ------------------------------------------------------------------------------------------
// Crossings: notch from the middle of each shared segment.
//
// Two slices that cross share a line. Along it, both have material exactly where the body is
// (the same segments, since both sections are the same body cut by planes through that line).
// For each shared segment, a notch-bottom height h is set, the middle by default: the first
// family keeps the segment below h (a notch from h up through the top edge), the second keeps
// it above h (a notch from the bottom edge up to h). Both notch bottoms meet at h.
//
// Parts slide only along the line. Two rigid parts (one area of each slice) can pass each other
// only if, along the line, all that one keeps is below all that the other keeps. With one segment
// that always holds. With several, a part can end up both above and below the other (a C shape
// crossing a C): then that line gets a single notch-bottom height for all its segments instead,
// the first family keeping everything below it and the second everything above.
//
// Parts go in one at a time, each lowered from above, so a part must go in after every part
// that sits above it on a shared line. Normally that is "all of the first family, then all of the
// second". Separate areas on a line can need another order (a second-family part before a
// first-family one); the order is worked out and written in the assembly notes.

/// One separate area of a slice: a rigid part, and the slots cut into it so far.
struct Area {
    rings: Vec<Vec<P2>>,
    /// Where it sits: a point inside, to find its finished part's label.
    at: P2,
    /// What is left of it with the slots decided so far, kept up to date as cuts are applied.
    state: State,
    slotted: bool,
}

/// A region with cuts in it. `raw` counts its parts as they are; `opened` (computed only when
/// needed) counts them after the 0.4 mm clean-up, which also breaks necks thinner than 0.8 mm.
#[derive(Clone)]
struct State {
    left: MultiPolygon<f64>,
    raw: (usize, f64),
    opened: std::cell::OnceCell<(usize, f64)>,
}

impl State {
    fn new(left: MultiPolygon<f64>, o: &Options) -> State {
        let raw = count_pieces(&left, o);
        State {
            left,
            raw,
            opened: std::cell::OnceCell::new(),
        }
    }

    fn opened(&self, o: &Options) -> (usize, f64) {
        *self.opened.get_or_init(|| pieces_of(&self.left, o))
    }
}

fn areas_of(mp: &MultiPolygon<f64>, o: &Options) -> Vec<Area> {
    mp.0.iter()
        .filter(|p| mp_area(&MultiPolygon::new(vec![(*p).clone()])) >= o.min_part_area.max(1.0))
        .map(|p| {
            let whole = MultiPolygon::new(vec![p.clone()]);
            let rings = rings_of(&whole);
            let at = interior_point(&rings).unwrap_or([0.0, 0.0]);
            Area {
                rings,
                at,
                state: State::new(whole, o),
                slotted: false,
            }
        })
        .collect()
}

/// The parts a region will become: after the same 0.4 mm opening as `parts_of`, so a neck
/// thinner than 0.8 mm counts as broken, as it will be.
fn pieces_of(left: &MultiPolygon<f64>, o: &Options) -> (usize, f64) {
    let opened = {
        use geo::Buffer;
        left.buffer(-OPEN_MM).buffer(OPEN_MM)
    };
    count_pieces(&opened, o)
}

/// How many parts (crumbs not counted), and the area of all but the biggest.
fn count_pieces(left: &MultiPolygon<f64>, o: &Options) -> (usize, f64) {
    let mut areas: Vec<f64> = left
        .0
        .iter()
        .map(|p| mp_area(&MultiPolygon::new(vec![p.clone()])))
        .filter(|&a| a >= o.min_part_area.max(1.0))
        .collect();
    areas.sort_by(|a, b| b.total_cmp(a));
    (areas.len(), areas.iter().skip(1).sum())
}

/// What taking `cut` out of a region, on top of the cuts it already has, does to it: how many
/// more parts it makes (crumbs not counted), and how much more area sits in parts other than
/// the biggest (what would come off). Also the new state, to keep if this cut is chosen.
fn damage(st: &State, cut: &geo::Polygon<f64>, o: &Options) -> (usize, f64, State) {
    let after = State::new(st.left.difference(&MultiPolygon::new(vec![cut.clone()])), o);
    if after.raw.0 > st.raw.0 {
        return (
            after.raw.0 - st.raw.0,
            (after.raw.1 - st.raw.1).max(0.0),
            after,
        );
    }
    // Quick screen: if even a cut 0.8 mm wider all round splits nothing, this cut leaves no neck
    // thin enough for the clean-up to break.
    let grown = {
        use geo::Buffer;
        cut.buffer(2.0 * OPEN_MM)
    };
    if count_pieces(&st.left.difference(&grown), o).0 <= st.raw.0 {
        return (0, 0.0, after);
    }
    let ((n0, l0), (n1, l1)) = (st.opened(o), after.opened(o));
    (n1.saturating_sub(n0), (l1 - l0).max(0.0), after)
}

/// The shared crossing line in each slice's own 2D frame: o + t d, with the same t on both.
/// `of`/`df` for the first family (notched from the top), `os`/`ds` for the second.
#[derive(Clone, Copy)]
struct Line {
    of: P2,
    df: P2,
    os: P2,
    ds: P2,
    /// Only t >= this counts (radial rays start at the axis).
    t_min: f64,
}

fn along(rings: &[Vec<P2>], o: P2, d: P2, t_min: f64) -> Vec<[f64; 2]> {
    line_intervals(rings, o, d)
        .into_iter()
        .filter(|i| i[1] > t_min)
        .map(|i| [i[0].max(t_min), i[1]])
        .collect()
}

/// `iv` with the stretches in `cuts` taken out.
fn subtract(iv: &[[f64; 2]], cuts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = iv.to_vec();
    for c in cuts {
        out = out
            .into_iter()
            .flat_map(|i| {
                let mut v = Vec::new();
                if c[0] > i[0] {
                    v.push([i[0], c[0].min(i[1])]);
                }
                if c[1] < i[1] {
                    v.push([c[1].max(i[0]), i[1]]);
                }
                v.into_iter().filter(|j| j[1] - j[0] > 1e-6)
            })
            .collect();
    }
    out
}

/// Where two parts sit along their line: first below second, above it, interleaved (they can't
/// slide past each other), or not both on the line.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rel {
    Apart,
    Below,
    Above,
    Clash,
}

pub fn relation(f: &[[f64; 2]], s: &[[f64; 2]], eps: f64) -> Rel {
    if f.is_empty() || s.is_empty() {
        return Rel::Apart;
    }
    let (f0, f1, s0, s1) = (f[0][0], f[f.len() - 1][1], s[0][0], s[s.len() - 1][1]);
    if f1 <= s0 + eps {
        Rel::Below
    } else if s1 <= f0 + eps {
        Rel::Above
    } else {
        Rel::Clash
    }
}


/// A shared segment of a line, the areas it belongs to, and how far each notch may run past it
/// (to halfway to the next material along the line, so a sloping edge is cut clean through).
struct Seg {
    lo: f64,
    hi: f64,
    a: usize,
    b: usize,
    down: f64,
    up: f64,
    /// Turned over: here the second family keeps the lower half and the first the upper.
    flip: bool,
}

impl Seg {
    /// The stretch a middle notch takes out of the first family's area (`first`) or the second's.
    fn cut(&self, first: bool) -> [f64; 2] {
        self.cut_at((self.lo + self.hi) / 2.0, first)
    }

    fn cut_at(&self, h: f64, first: bool) -> [f64; 2] {
        if first != self.flip {
            [h, self.up]
        } else {
            [self.down, h]
        }
    }
}

impl LinePlan {
    /// With the segments notched as planned, which pairs of areas sit the other way round (the
    /// second family's below the first's); None if some pair can't slide past each other.
    fn relations(&self) -> Option<Vec<(usize, usize)>> {
        let mut reversed = Vec::new();
        for (a, ia) in &self.fa {
            let cuts: Vec<[f64; 2]> = self
                .segs
                .iter()
                .filter(|s| s.a == *a)
                .map(|s| s.cut(true))
                .collect();
            let ka = subtract(ia, &cuts);
            for (b, ib) in &self.sb {
                let cuts: Vec<[f64; 2]> = self
                    .segs
                    .iter()
                    .filter(|s| s.b == *b)
                    .map(|s| s.cut(false))
                    .collect();
                let kb = subtract(ib, &cuts);
                match relation(&ka, &kb, 1e-6) {
                    Rel::Clash => return None,
                    Rel::Above => reversed.push((*a, *b)),
                    _ => {}
                }
            }
        }
        Some(reversed)
    }
}

/// One crossing line's plan.
struct LinePlan {
    i: usize,
    j: usize,
    segs: Vec<Seg>,
    /// Every area's material along the line: (area, intervals).
    fa: Vec<(usize, Vec<[f64; 2]>)>,
    sb: Vec<(usize, Vec<[f64; 2]>)>,
    /// All material along the line, with 1 mm to spare each end: how far a notch can need to run.
    span: [f64; 2],
    /// One notch-bottom height for the whole line (its segments can't each be notched in the middle).
    single: bool,
    /// Pairs whose usual order is reversed here: second-family area b sits below first-family a.
    reversed: Vec<(usize, usize)>,
}

fn plan_line(first: &[Area], second: &[Area], l: Line, i: usize, j: usize) -> Option<LinePlan> {
    let fa: Vec<(usize, Vec<[f64; 2]>)> = first
        .iter()
        .enumerate()
        .map(|(a, ar)| (a, along(&ar.rings, l.of, l.df, l.t_min)))
        .filter(|x| !x.1.is_empty())
        .collect();
    let sb: Vec<(usize, Vec<[f64; 2]>)> = second
        .iter()
        .enumerate()
        .map(|(b, ar)| (b, along(&ar.rings, l.os, l.ds, l.t_min)))
        .filter(|x| !x.1.is_empty())
        .collect();
    let mut segs = Vec::new();
    for (a, ia) in &fa {
        for (b, ib) in &sb {
            for c in intersect_intervals(ia, ib) {
                if c[1] - c[0] > 1e-3 {
                    segs.push(Seg {
                        lo: c[0],
                        hi: c[1],
                        a: *a,
                        b: *b,
                        down: f64::NEG_INFINITY,
                        up: f64::INFINITY,
                        flip: false,
                    });
                }
            }
        }
    }
    if segs.is_empty() {
        return None;
    }
    segs.sort_by(|x, y| x.lo.total_cmp(&y.lo));
    // Material of either slice along the line, merged: a notch runs past its segment's end to
    // halfway to the next material, and never past halfway to the next segment.
    let mut all: Vec<[f64; 2]> = fa
        .iter()
        .chain(sb.iter())
        .flat_map(|x| x.1.clone())
        .collect();
    all.sort_by(|x, y| x[0].total_cmp(&y[0]));
    let mut merged: Vec<[f64; 2]> = Vec::new();
    for iv in all {
        match merged.last_mut() {
            Some(m) if iv[0] <= m[1] + 1e-9 => m[1] = m[1].max(iv[1]),
            _ => merged.push(iv),
        }
    }
    let n = segs.len();
    for k in 0..n {
        let (lo, hi) = (segs[k].lo, segs[k].hi);
        let m = merged
            .iter()
            .position(|m| m[0] <= lo + 1e-9 && m[1] >= hi - 1e-9)
            .unwrap_or(0);
        let mut up = if m + 1 < merged.len() {
            (merged[m][1] + merged[m + 1][0]) / 2.0
        } else {
            merged[merged.len() - 1][1] + 1.0
        };
        let mut down = if m > 0 {
            (merged[m - 1][1] + merged[m][0]) / 2.0
        } else {
            merged[0][0] - 1.0
        };
        if k + 1 < n {
            up = up.min((hi + segs[k + 1].lo) / 2.0);
        }
        if k > 0 {
            down = down.max((segs[k - 1].hi + lo) / 2.0);
        }
        segs[k].up = up.max(hi);
        segs[k].down = down.min(lo);
    }
    let mut p = LinePlan {
        i,
        j,
        segs,
        fa,
        sb,
        span: [merged[0][0] - 1.0, merged[merged.len() - 1][1] + 1.0],
        single: false,
        reversed: vec![],
    };
    // Each segment notched in its middle, the first family keeping the lower half. If that leaves
    // a pair of areas that can't slide past each other, try turning some segments over (the
    // second family keeping the lower half there), fewest first: where a slice has separate
    // areas on the line, that lets each sit between the other slice's. If nothing works, the
    // line gets one height for all its segments.
    let n = p.segs.len();
    let tries: Vec<u32> = if n <= 10 {
        let mut v: Vec<u32> = (0..1u32 << n).collect();
        v.sort_by_key(|m| (m.count_ones(), *m));
        v
    } else {
        vec![0]
    };
    let mut found = false;
    for m in tries {
        for (k, sg) in p.segs.iter_mut().enumerate() {
            sg.flip = m >> k & 1 == 1;
        }
        if let Some(rev) = p.relations() {
            p.reversed = rev;
            found = true;
            break;
        }
    }
    if !found {
        p.single = true;
        for sg in &mut p.segs {
            sg.flip = false;
        }
    }
    Some(p)
}

/// Order in which every area can go in, each lowered from above: an area goes after every area
/// below it on a shared line. None if the "below" relations go round in a circle.
fn insertion_order(
    first: &[Vec<Area>],
    second: &[Vec<Area>],
    plans: &[LinePlan],
) -> Option<Vec<(bool, usize, usize)>> {
    use std::collections::{BTreeSet, HashMap};
    let mut nodes: Vec<(bool, usize, usize)> = Vec::new();
    for (i, s) in first.iter().enumerate() {
        nodes.extend((0..s.len()).map(|a| (false, i, a)));
    }
    for (j, s) in second.iter().enumerate() {
        nodes.extend((0..s.len()).map(|b| (true, j, b)));
    }
    let mut after: HashMap<(bool, usize, usize), Vec<(bool, usize, usize)>> = HashMap::new();
    let mut need: HashMap<(bool, usize, usize), usize> = nodes.iter().map(|n| (*n, 0)).collect();
    let mut edge = |x: (bool, usize, usize), y: (bool, usize, usize)| {
        after.entry(x).or_default().push(y);
        *need.get_mut(&y).unwrap() += 1;
    };
    for p in plans {
        for (a, _) in &p.fa {
            for (b, _) in &p.sb {
                let (fa, sb) = ((false, p.i, *a), (true, p.j, *b));
                if p.reversed.contains(&(*a, *b)) {
                    edge(sb, fa);
                } else {
                    edge(fa, sb);
                }
            }
        }
    }
    // First family before second, then by slice, then by area: the usual order where free.
    let mut ready: BTreeSet<(bool, usize, usize)> =
        nodes.iter().filter(|n| need[n] == 0).copied().collect();
    let mut order = Vec::new();
    while let Some(n) = ready.pop_first() {
        order.push(n);
        for m in after.get(&n).cloned().unwrap_or_default() {
            let c = need.get_mut(&m).unwrap();
            *c -= 1;
            if *c == 0 {
                ready.insert(m);
            }
        }
    }
    (order.len() == nodes.len()).then_some(order)
}

/// Notch every crossing between the first family (notched from the top) and the second
/// (notched from the bottom), cut the notches into the areas, and place the partner marks.
#[allow(clippy::too_many_arguments)]
fn notch(
    first: &mut [Vec<Area>],
    second: &mut [Vec<Area>],
    line: &dyn Fn(usize, usize) -> Line,
    names: (char, char),
    w: f64,
    min_overlap: f64,
    o: &Options,
    marks_f: &mut [Vec<(P2, String)>],
    marks_s: &mut [Vec<(P2, String)>],
    order_text: &str,
    res: &mut Result,
) {
    // 1. Plan every line: middle notches, or one height where those would interleave.
    let mut plans: Vec<LinePlan> = Vec::new();
    for i in 0..first.len() {
        for j in 0..second.len() {
            if let Some(p) = plan_line(&first[i], &second[j], line(i, j), i, j) {
                plans.push(p);
            }
        }
    }
    // 2. If the reversed pairs make a circle (no order to put the parts in), the lines that
    //    reverse an order get one height each instead, which never reverses anything.
    if insertion_order(first, second, &plans).is_none() {
        for p in plans.iter_mut().filter(|p| !p.reversed.is_empty()) {
            p.single = true;
            p.reversed.clear();
            for sg in &mut p.segs {
                sg.flip = false;
            }
        }
    }
    // 3. Cut. Each notch bottom starts in the middle of its segment; if that would break a part
    //    (cut it in two, or leave a neck the clean-up breaks), it moves along the segment.
    let mh = mark_height(o);
    let mark = |res: &mut Result,
                l: Line,
                i: usize,
                j: usize,
                h: f64,
                flip: bool,
                marks_f: &mut [Vec<(P2, String)>],
                marks_s: &mut [Vec<(P2, String)>]| {
        res.crossings += 1;
        let (pf, ps) = (
            format!("{}{}", names.1, j + 1),
            format!("{}{}", names.0, i + 1),
        );
        let off = |d: P2, s: &str| {
            let half = d[0].abs() * crate::font::text_width(s, mh) / 2.0 + d[1].abs() * mh / 2.0;
            0.8 + 0.3 * w + half + 0.3 * mh
        };
        // Each mark on its part's own material, just past the notch bottom.
        let sg = if flip { -1.0 } else { 1.0 };
        let tf = h - sg * off(l.df, &pf);
        let ts = h + sg * off(l.ds, &ps);
        marks_f[i].push(([l.of[0] + tf * l.df[0], l.of[1] + tf * l.df[1]], pf));
        marks_s[j].push(([l.os[0] + ts * l.ds[0], l.os[1] + ts * l.ds[1]], ps));
    };
    for pi in 0..plans.len() {
        let (i, j) = (plans[pi].i, plans[pi].j);
        let l = line(i, j);
        if !plans[pi].single {
            for k in 0..plans[pi].segs.len() {
                let mut best: Option<(usize, f64, f64, State, State)> = None;
                // Middle first, then along the segment; if every point breaks a part, the same
                // turned over (when the line and the order of assembly allow it).
                for turn in [false, true] {
                    if turn {
                        if best.as_ref().is_some_and(|b| b.0 == 0) {
                            break;
                        }
                        plans[pi].segs[k].flip ^= true;
                        let saved = std::mem::take(&mut plans[pi].reversed);
                        match plans[pi].relations() {
                            Some(rev) => {
                                plans[pi].reversed = rev;
                                if insertion_order(first, second, &plans).is_none() {
                                    plans[pi].reversed = saved;
                                    plans[pi].segs[k].flip ^= true;
                                    break;
                                }
                            }
                            None => {
                                plans[pi].reversed = saved;
                                plans[pi].segs[k].flip ^= true;
                                break;
                            }
                        }
                    }
                    let s = &plans[pi].segs[k];
                    let len = s.hi - s.lo;
                    let mut cand: Option<(usize, f64, f64, State, State)> = None;
                    for f in [0.5, 0.4, 0.6, 0.3, 0.7, 0.2, 0.8] {
                        let h = s.lo + f * len;
                        let (cf, cs) = (s.cut_at(h, true), s.cut_at(h, false));
                        let (d1, l1, st1) =
                            damage(&first[i][s.a].state, &strip(l.of, l.df, cf[0], cf[1], w), o);
                        let (d2, l2, st2) = damage(
                            &second[j][s.b].state,
                            &strip(l.os, l.ds, cs[0], cs[1], w),
                            o,
                        );
                        let better = cand
                            .as_ref()
                            .is_none_or(|b| (d1 + d2 > 0, l1 + l2) < (b.0 > 0, b.1));
                        if better {
                            cand = Some((d1 + d2, l1 + l2, h, st1, st2));
                        }
                        if d1 + d2 == 0 {
                            break;
                        }
                    }
                    let cand = cand.unwrap();
                    if turn {
                        // Keep the turn only if it does better; otherwise turn back.
                        if (cand.0 > 0, cand.1)
                            < (best.as_ref().unwrap().0 > 0, best.as_ref().unwrap().1)
                        {
                            best = Some(cand);
                        } else {
                            plans[pi].segs[k].flip ^= true;
                            plans[pi].reversed = plans[pi].relations().unwrap_or_default();
                        }
                    } else {
                        best = Some(cand);
                    }
                }
                let (_, _, h, st1, st2) = best.unwrap();
                let s = &plans[pi].segs[k];
                let len = s.hi - s.lo;
                first[i][s.a].state = st1;
                first[i][s.a].slotted = true;
                second[j][s.b].state = st2;
                second[j][s.b].slotted = true;
                if len >= min_overlap {
                    mark(res, l, i, j, h, s.flip, marks_f, marks_s);
                }
            }
        } else {
            // One height for the line: the first family keeps everything below it, the second
            // everything above. Try the middle of each segment, longest first, then other points
            // along them and the gaps between; keep the one that breaks the least.
            let p = &plans[pi];
            let mut by_len: Vec<&Seg> = p.segs.iter().collect();
            by_len.sort_by(|x, y| (y.hi - y.lo).total_cmp(&(x.hi - x.lo)));
            let mut cands: Vec<f64> = Vec::new();
            for f in [0.5, 0.35, 0.65, 0.2, 0.8] {
                cands.extend(by_len.iter().map(|s| s.lo + f * (s.hi - s.lo)));
            }
            cands.extend(p.segs.windows(2).map(|w2| (w2[0].hi + w2[1].lo) / 2.0));
            let mut best: Option<(usize, f64, bool, f64, Vec<State>, Vec<State>)> = None;
            for h in cands {
                let (mut d, mut lost) = (0usize, 0.0f64);
                let mut sf = Vec::new();
                let mut ss = Vec::new();
                for (a, _) in &p.fa {
                    let (d1, l1, st) =
                        damage(&first[i][*a].state, &strip(l.of, l.df, h, p.span[1], w), o);
                    d += d1;
                    lost += l1;
                    sf.push(st);
                }
                for (b, _) in &p.sb {
                    let (d2, l2, st) =
                        damage(&second[j][*b].state, &strip(l.os, l.ds, p.span[0], h, w), o);
                    d += d2;
                    lost += l2;
                    ss.push(st);
                }
                let engaged = p.segs.iter().any(|s| {
                    h >= s.lo + min_overlap / 4.0
                        && h <= s.hi - min_overlap / 4.0
                        && s.hi - s.lo >= min_overlap
                });
                let better = best
                    .as_ref()
                    .is_none_or(|b| (d > 0, lost, !engaged) < (b.0 > 0, b.1, !b.2));
                if better {
                    best = Some((d, lost, engaged, h, sf, ss));
                }
                if d == 0 && engaged {
                    break;
                }
            }
            let (_, _, engaged, h, sf, ss) = best.unwrap();
            for ((a, _), st) in p.fa.iter().zip(sf) {
                first[i][*a].state = st;
                first[i][*a].slotted = true;
            }
            for ((b, _), st) in p.sb.iter().zip(ss) {
                second[j][*b].state = st;
                second[j][*b].slotted = true;
            }
            if engaged {
                mark(res, l, i, j, h, false, marks_f, marks_s);
            }
        }
    }
    // 4. The order to put the parts in, when the usual one (all of the first family, then all of
    //    the second) would jam.
    if plans.iter().any(|p| !p.reversed.is_empty()) {
        let order = insertion_order(first, second, &plans).unwrap_or_default();
        let refs: Vec<(char, usize, P2)> = order
            .iter()
            .map(|&(sec, k, a)| {
                if sec {
                    (names.1, k, second[k][a].at)
                } else {
                    (names.0, k, first[k][a].at)
                }
            })
            .collect();
        let list = vec!["{}"; refs.len()].join(", ");
        res.pending.push((refs, format!("{order_text} {list}")));
    }
}

/// A slice's areas with their slots cut, as one region again.
fn cut_areas(areas: &[Area]) -> (MultiPolygon<f64>, bool) {
    let out: Vec<geo::Polygon<f64>> = areas.iter().flat_map(|a| a.state.left.0.clone()).collect();
    (MultiPolygon::new(out), areas.iter().any(|a| a.slotted))
}

/// Radial: `radial_count` upright fins through the up axis (at the model's middle), each from
/// the hub outward, and horizontal rings `ring_spacing` apart. Where a fin meets a ring, the fin
/// is slotted from its inner edge and the ring from its outer rim, to the middle of where both
/// have material, so each fin slides onto the stacked rings from outside, towards the axis.
fn radial(meshes: &[Mesh], o: &Options, res: &mut Result) -> std::result::Result<(), String> {
    let (lo, hi) = res.bbox;
    let n = o.radial_count.clamp(3, 180);
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let t = o.thickness;
    // Neighbouring fins, an angle 2π/n apart, are a thickness apart at this radius, plus half again.
    let auto_hub = t / (2.0 * (std::f64::consts::PI / n as f64).sin()) + t * 0.5;
    let hub = if o.hub_radius > 0.0 {
        o.hub_radius.max(auto_hub)
    } else {
        auto_hub
    };
    if o.hub_radius > 0.0 && o.hub_radius < auto_hub {
        res.warnings.push(format!(
            "hub radius raised to {auto_hub:.1} mm so neighbouring fins do not touch"
        ));
    }
    res.axis = c;
    res.hub_radius = hub;
    let reach = ((hi[0] - lo[0]).hypot(hi[1] - lo[1])) / 2.0 + 1.0;
    let (vlo, vhi) = (lo[2] - 1.0, hi[2] + 1.0);
    let w = (t + o.clearance - o.kerf).max(0.1);
    let min_overlap = (t * 0.5).max(0.5);

    // Fins: turn the model so the fin's direction is +X about the axis, cut it with the plane
    // y = 0 and keep the half from the hub outward. Drawn as (r, z).
    let angles: Vec<f64> = (0..n)
        .map(|i| std::f64::consts::TAU * i as f64 / n as f64)
        .collect();
    let half = MultiPolygon::new(vec![rect([hub, vlo], [reach + 1.0, vhi])]);
    let fins: Vec<MultiPolygon<f64>> = angles
        .iter()
        .map(|&a| {
            let (s, co) = a.sin_cos();
            let turned: Vec<Mesh> = meshes
                .iter()
                .map(|m| Mesh {
                    pos: m
                        .pos
                        .iter()
                        .map(|p| {
                            let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
                            [dx * co + dy * s, -dx * s + dy * co, p[2]]
                        })
                        .collect(),
                    tri: m.tri.clone(),
                })
                .collect();
            section_all(&turned, 1, 0.0, [0, 2]).intersection(&half)
        })
        .collect();
    let zs = positions(
        lo[2],
        hi[2],
        o.ring_spacing,
        o.max_slices,
        &mut res.warnings,
        "rings",
    );
    let rings: Vec<MultiPolygon<f64>> = zs
        .iter()
        .map(|&z| section_all(meshes, 2, z, [0, 1]))
        .collect();
    let fin_rings: Vec<Vec<Vec<P2>>> = fins.iter().map(rings_of).collect();
    let ring_rings: Vec<Vec<Vec<P2>>> = rings.iter().map(rings_of).collect();

    let _ = (&fin_rings, &ring_rings, vlo, vhi);
    let mut areas_f: Vec<Vec<Area>> = fins.iter().map(|m| areas_of(m, o)).collect();
    let mut areas_r: Vec<Vec<Area>> = rings.iter().map(|m| areas_of(m, o)).collect();
    let mut fin_marks: Vec<Vec<(P2, String)>> = vec![vec![]; n];
    let mut ring_marks: Vec<Vec<(P2, String)>> = vec![vec![]; zs.len()];
    // Ring k meets fin i along the ray at angle θ_i, height z_k: in the ring's (x, y) the ray from
    // the axis, in the fin's (r, z) the line v = z_k; t = distance from the axis. Rings keep the
    // inner half of each shared segment (notched from the outside), fins the outer half.
    let line = |k: usize, i: usize| Line {
        of: c,
        df: [angles[i].cos(), angles[i].sin()],
        os: [0.0, zs[k]],
        ds: [1.0, 0.0],
        t_min: 0.0,
    };
    notch(
        &mut areas_r,
        &mut areas_f,
        &line,
        ('H', 'R'),
        w,
        min_overlap,
        o,
        &mut ring_marks,
        &mut fin_marks,
        "Some parts sit outside others along a crossing, so the usual order (all rings, then the fins) jams. Put the parts in this order, each slid in from outside:",
        res,
    );
    res.movers = 'R';
    for (i, &a) in angles.iter().enumerate() {
        let frame = Frame3 {
            origin: [c[0], c[1], 0.0],
            x: [a.cos(), a.sin(), 0.0],
            y: [0.0, 0.0, 1.0],
        };
        let (_, bhi) = bbox2(&fin_rings[i]);
        let (cut, slotted) = cut_areas(&areas_f[i]);
        build(
            o,
            res,
            'R',
            i,
            a.to_degrees(),
            frame,
            &fins[i],
            &cut,
            slotted,
            &fin_marks[i],
            Some([hub, bhi[0].max(hub)]),
        );
    }
    for (k, &z) in zs.iter().enumerate() {
        let (cut, slotted) = cut_areas(&areas_r[k]);
        build(
            o,
            res,
            'H',
            k,
            z,
            Frame3::of('H', z),
            &rings[k],
            &cut,
            slotted,
            &ring_marks[k],
            None,
        );
        res.layer_rings.push(ring_rings[k].clone());
    }
    if res.crossings == 0 {
        res.warnings
            .push("no fin meets a ring: use closer rings or more fins".into());
    }
    Ok(())
}

fn stacked(meshes: &[Mesh], o: &Options, res: &mut Result) -> std::result::Result<(), String> {
    let (lo, hi) = res.bbox;
    let t = o.thickness;
    let n = ((hi[2] - lo[2]) / t).round().max(1.0) as usize;
    if n > o.max_slices * 4 {
        return Err(format!(
            "{n} layers is too many; use thicker material or a smaller scale"
        ));
    }
    // Layer k spans [lo + k t, lo + (k + 1) t]; cut it through its middle.
    let secs: Vec<MultiPolygon<f64>> = (0..n)
        .map(|k| section_all(meshes, 2, lo[2] + (k as f64 + 0.5) * t, [0, 1]))
        .collect();

    // Dowel holes: placed in the region shared by the main layers (those at least 30% of the
    // largest), then cut in every layer that has room around them. Small caps are left whole.
    let mut holes: Vec<P2> = Vec::new();
    if o.dowel_diameter > 0.0 {
        let areas: Vec<f64> = secs.iter().map(mp_area).collect();
        let biggest = areas.iter().cloned().fold(0.0, f64::max);
        let mut common: Option<MultiPolygon<f64>> = None;
        for (s, a) in secs.iter().zip(&areas) {
            if *a >= 0.3 * biggest && *a > 0.0 {
                common = Some(match common {
                    None => s.clone(),
                    Some(c) => c.intersection(s),
                });
            }
        }
        let rings = common.as_ref().map(rings_of).unwrap_or_default();
        holes = dowel_points(&rings, o.dowel_diameter);
        if holes.is_empty() {
            res.warnings.push(
                "the main layers share no area with room for a dowel; no dowel holes were cut"
                    .into(),
            );
        }
    }
    let radius = ((o.dowel_diameter - o.kerf) / 2.0).max(0.2);

    for k in 0..n {
        let sec = &secs[k];
        if sec.0.is_empty() {
            res.layer_rings.push(vec![]);
            continue;
        }
        let sec_rings = rings_of(sec);
        let fit: Vec<geo::Polygon<f64>> = holes
            .iter()
            .filter(|&&c| {
                point_in_mp(c, &sec_rings)
                    && dist_to_boundary(c, &sec_rings) >= o.dowel_diameter * 0.9
            })
            .map(|&c| circle(c, radius, 32))
            .collect();
        if !holes.is_empty() && fit.len() < holes.len() {
            res.warnings.push(format!(
                "L{}: too small for {} of the dowel holes; glue it in place by its outline",
                k + 1,
                holes.len() - fit.len()
            ));
        }
        let cutp = if fit.is_empty() {
            sec.clone()
        } else {
            sec.difference(&MultiPolygon::new(fit))
        };
        let parts = parts_of(&cutp, o);
        let base = format!("L{}", k + 1);
        let mut names = Vec::new();
        // The layer above, to engrave as a placement guide.
        let above: Vec<Vec<P2>> = if o.guides && k + 1 < n {
            rings_of(&secs[k + 1])
        } else {
            vec![]
        };
        for (p, rings) in parts.iter().enumerate() {
            let label = part_label(&base, p, parts.len());
            let mut piece = Piece {
                label: label.clone(),
                family: 'L',
                pos: lo[2] + (k as f64 + 0.5) * t,
                frame: Frame3::of('L', lo[2] + (k as f64 + 0.5) * t),
                cut: rings.clone(),
                engrave: vec![],
            };
            for g in &above {
                piece
                    .engrave
                    .extend(clip_closed_polyline(g, rings, o.thickness * 0.25));
            }
            if o.labels {
                let mut taken = Vec::new();
                place_label(&mut piece, &label, o.label_height, &mut taken);
            }
            names.push(label);
            res.pieces.push(piece);
        }
        let all = rings_of(sec);
        let (blo, bhi) = bbox2(&all);
        let regions = parts_of(sec, o).len();
        res.slices.push(SliceInfo {
            family: 'L',
            index: k,
            pos: lo[2] + (k as f64 + 0.5) * t,
            extent: [blo[0], bhi[0]],
            parts: names,
            regions,
        });
        let _ = bhi;
        res.layer_rings.push(all);
    }
    Ok(())
}

/// Parts of the closed polyline `g` that lie inside `rings`, at least `margin` from their edge.
fn clip_closed_polyline(g: &[P2], rings: &[Vec<P2>], margin: f64) -> Vec<Vec<P2>> {
    // Densify, keep runs of points that are inside and clear of the edge.
    let mut pts: Vec<P2> = Vec::new();
    let step = (margin * 0.5).max(0.25);
    for i in 0..=g.len() {
        let (a, b) = (g[i % g.len()], g[(i + 1) % g.len()]);
        if i == g.len() {
            pts.push(a);
            break;
        }
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let k = (len / step).ceil().max(1.0) as usize;
        for s in 0..k {
            let f = s as f64 / k as f64;
            pts.push([a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])]);
        }
    }
    let ok: Vec<bool> = pts
        .iter()
        .map(|&p| point_in_mp(p, rings) && dist_to_boundary(p, rings) >= margin)
        .collect();
    let mut out = Vec::new();
    let mut run: Vec<P2> = Vec::new();
    for (p, k) in pts.iter().zip(ok) {
        if k {
            run.push(*p);
        } else if run.len() >= 2 {
            out.push(std::mem::take(&mut run));
        } else {
            run.clear();
        }
    }
    if run.len() >= 2 {
        out.push(run);
    }
    // Simplify each run (they are dense).
    out.into_iter().map(|r| simplify_open(&r, 0.02)).collect()
}

fn simplify_open(r: &[P2], eps: f64) -> Vec<P2> {
    if r.len() < 3 {
        return r.to_vec();
    }
    // Reuse the ring simplifier on a there-and-back path, then keep the first half.
    let mut keep = vec![r[0]];
    let mut anchor = 0;
    for i in 2..r.len() {
        let (a, b) = (r[anchor], r[i]);
        let ok = (anchor + 1..i).all(|k| {
            let p = r[k];
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = (dx * dx + dy * dy).sqrt().max(1e-12);
            ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / l <= eps
        });
        if !ok {
            keep.push(r[i - 1]);
            anchor = i - 1;
        }
    }
    keep.push(*r.last().unwrap());
    keep
}

/// Up to two dowel centres, far apart, each at least a diameter from the region's edge.
fn dowel_points(rings: &[Vec<P2>], d: f64) -> Vec<P2> {
    if rings.is_empty() {
        return vec![];
    }
    let (lo, hi) = bbox2(rings);
    let step = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / 60.0).max(0.5);
    let mut cands = Vec::new();
    let mut y = lo[1] + step / 2.0;
    while y < hi[1] {
        let mut x = lo[0] + step / 2.0;
        while x < hi[0] {
            let p = [x, y];
            if point_in_mp(p, rings) && dist_to_boundary(p, rings) >= d {
                cands.push(p);
            }
            x += step;
        }
        y += step;
    }
    if cands.is_empty() {
        return vec![];
    }
    let mut best = (cands[0], cands[0], -1.0);
    for (i, a) in cands.iter().enumerate() {
        for b in &cands[i + 1..] {
            let dd = (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
            if dd > best.2 {
                best = (*a, *b, dd);
            }
        }
    }
    if best.2.sqrt() < 3.0 * d {
        vec![best.0]
    } else {
        vec![best.0, best.1]
    }
}

fn overlaps(a: (P2, P2), taken: &[(P2, P2)]) -> bool {
    taken
        .iter()
        .any(|b| a.0[0] < b.1[0] && b.0[0] < a.1[0] && a.0[1] < b.1[1] && b.0[1] < a.1[1])
}

/// Engrave `s` centred at `c` if it fits inside the part and clear of other text.
fn try_text(piece: &mut Piece, s: &str, c: P2, h: f64, taken: &mut Vec<(P2, P2)>) -> bool {
    let pad = h * 0.3;
    let hw = font::text_width(s, h) / 2.0 + pad;
    let hh = h / 2.0 + pad;
    let b = ([c[0] - hw, c[1] - hh], [c[0] + hw, c[1] + hh]);
    if overlaps(b, taken) || !rect_inside(b.0, b.1, &piece.cut) {
        return false;
    }
    taken.push(b);
    piece.engrave.extend(font::text(s, c, h));
    true
}

/// Put the part's name where there is most room, shrinking it down to 2 mm if it must.
fn place_label(piece: &mut Piece, s: &str, h0: f64, taken: &mut Vec<(P2, P2)>) {
    let (lo, hi) = bbox2(&piece.cut);
    let step = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / 40.0).max(0.3);
    let mut cands: Vec<(f64, P2)> = Vec::new();
    let mut y = lo[1] + step / 2.0;
    while y < hi[1] {
        let mut x = lo[0] + step / 2.0;
        while x < hi[0] {
            let p = [x, y];
            if point_in_mp(p, &piece.cut) {
                cands.push((dist_to_boundary(p, &piece.cut), p));
            }
            x += step;
        }
        y += step;
    }
    cands.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut h = h0;
    while h >= 2.0 {
        for (_, p) in cands.iter().take(60) {
            if try_text(piece, s, *p, h, taken) {
                return;
            }
        }
        h *= 0.8;
    }
}
