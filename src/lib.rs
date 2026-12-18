//! Laser Slicer: a SolidCraft command plugin, in the spirit of Fusion 360's Slicer.
//!
//! It reads the open design's body as a mesh (`model.mesh`), slices it into flat parts that
//! interlock (egg-crate), stand around an axis (radial) or stack (glued layers), previews them as
//! plates in the design, and writes the parts: DXF sheets for a laser cutter, and an STL per part
//! for a 3D printer.

pub mod font;
pub mod geom;
pub mod nest;
pub mod out;
pub mod slicer;
pub mod stl;

use geom::Mesh;
use serde_json::Value;
use slicer::{Mode, Options};

/// Everything the export slot's form sets, besides the slicer's own options.
#[derive(Clone, Debug)]
pub struct ExportOptions {
    pub slicer: Options,
    pub bodies: Vec<String>,
    pub sheet_width: f64,
    pub sheet_height: f64,
    pub margin: f64,
    pub gap: f64,
    pub sheet_outline: bool,
    /// Lay the parts out on sheets (one DXF per sheet); off: one DXF per part.
    pub layout_sheets: bool,
    pub mesh_tolerance: f64,
    /// Preview only: hide the sliced bodies so the plates inside them show.
    pub hide_original: bool,
}

fn num(v: &Value, k: &str, d: f64) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(d)
}
fn flag(v: &Value, k: &str, d: bool) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(d)
}

/// ISO 216 A sizes, landscape (width, height) in mm: A0 to A10.
pub const A_SIZES: [(&str, f64, f64); 11] = [
    ("A0", 1189.0, 841.0),
    ("A1", 841.0, 594.0),
    ("A2", 594.0, 420.0),
    ("A3", 420.0, 297.0),
    ("A4", 297.0, 210.0),
    ("A5", 210.0, 148.0),
    ("A6", 148.0, 105.0),
    ("A7", 105.0, 74.0),
    ("A8", 74.0, 52.0),
    ("A9", 52.0, 37.0),
    ("A10", 37.0, 26.0),
];

pub fn a_size(name: &str) -> Option<(f64, f64)> {
    A_SIZES.iter().find(|a| a.0.eq_ignore_ascii_case(name)).map(|a| (a.1, a.2))
}

pub fn parse_options(json: &str) -> Result<ExportOptions, (String, String)> {
    let v: Value = if json.trim().is_empty() {
        Value::Object(Default::default())
    } else {
        serde_json::from_str(json).map_err(|e| ("options".to_string(), e.to_string()))?
    };
    let d = Options::default();
    let mode = match v
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("interlocked")
    {
        "interlocked" => Mode::Interlocked,
        "stacked" => Mode::Stacked,
        "radial" => Mode::Radial,
        other => return Err(("mode".into(), format!("unknown mode `{other}`"))),
    };
    let mut up_vector = None;
    let up = match v.get("up_axis").and_then(Value::as_str).unwrap_or("Z") {
        "X" | "x" => 0,
        "Y" | "y" => 1,
        "Z" | "z" => 2,
        // Tilted from +Z by `up_tilt` degrees, towards the direction `up_azimuth` degrees from +X
        // (anticlockwise, seen from above).
        "angles" => {
            let (t, a) = (
                num(&v, "up_tilt", 0.0).to_radians(),
                num(&v, "up_azimuth", 0.0).to_radians(),
            );
            up_vector = Some([t.sin() * a.cos(), t.sin() * a.sin(), t.cos()]);
            2
        }
        "vector" => {
            let u = [
                num(&v, "up_x", 0.0),
                num(&v, "up_y", 0.0),
                num(&v, "up_z", 1.0),
            ];
            if u.iter().map(|c| c * c).sum::<f64>() < 1e-18 || u.iter().any(|c| !c.is_finite()) {
                return Err(("up_z".into(), "the up vector can't be all zero".into()));
            }
            up_vector = Some(u);
            2
        }
        other => return Err(("up_axis".into(), format!("unknown axis `{other}`"))),
    };
    let positive = |k: &str, x: f64| {
        if x > 0.0 && x.is_finite() {
            Ok(x)
        } else {
            Err((k.to_string(), "must be more than 0".to_string()))
        }
    };
    let o = Options {
        mode,
        up,
        up_vector,
        grid_angle: num(&v, "grid_angle", 0.0),
        thickness: positive("thickness", num(&v, "thickness", d.thickness))?,
        clearance: num(&v, "clearance", d.clearance),
        kerf: num(&v, "kerf", d.kerf).max(0.0),
        spacing_a: positive("spacing_x", num(&v, "spacing_x", d.spacing_a))?,
        spacing_b: positive("spacing_y", num(&v, "spacing_y", d.spacing_b))?,
        scale: positive("scale", num(&v, "scale", d.scale))?,
        labels: flag(&v, "labels", d.labels),
        label_height: num(&v, "label_height", d.label_height).max(2.0),
        guides: flag(&v, "layer_guides", d.guides),
        dowel_diameter: num(&v, "dowel_diameter", 0.0).max(0.0),
        min_part_area: num(&v, "min_part_area", d.min_part_area).max(0.0),
        simplify: d.simplify,
        max_slices: d.max_slices,
        radial_count: {
            let n = num(&v, "radial_count", d.radial_count as f64);
            if !(3.0..=180.0).contains(&n) {
                return Err(("radial_count".into(), "must be 3 to 180".into()));
            }
            n.round() as usize
        },
        ring_spacing: positive("ring_spacing", num(&v, "ring_spacing", d.ring_spacing))?,
        hub_radius: num(&v, "hub_radius", 0.0).max(0.0),
    };
    let bodies = v
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("")
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let sheet = match v.get("sheet_size").and_then(Value::as_str).unwrap_or("A3") {
        "custom" => (
            positive("sheet_width", num(&v, "sheet_width", 600.0))?,
            positive("sheet_height", num(&v, "sheet_height", 400.0))?,
        ),
        name => a_size(name).ok_or_else(|| ("sheet_size".to_string(), format!("unknown sheet size `{name}`")))?,
    };
    Ok(ExportOptions {
        slicer: o,
        bodies,
        sheet_width: sheet.0,
        sheet_height: sheet.1,
        layout_sheets: flag(&v, "layout_sheets", true),
        margin: num(&v, "margin", 5.0).max(0.0),
        gap: num(&v, "gap", 3.0).max(0.0),
        sheet_outline: flag(&v, "sheet_outline", false),
        mesh_tolerance: positive("mesh_tolerance", num(&v, "mesh_tolerance", 0.05))?,
        hide_original: flag(&v, "hide_original", true),
    })
}

/// Parse a `model.mesh` reply.
pub fn mesh_from_reply(reply: &str) -> Result<Mesh, String> {
    let v: Value = serde_json::from_str(reply).map_err(|e| format!("model.mesh reply: {e}"))?;
    let pos: Vec<[f64; 3]> = serde_json::from_value(v["positions"].clone())
        .map_err(|e| format!("model.mesh positions: {e}"))?;
    let tri: Vec<[u32; 3]> = serde_json::from_value(v["triangles"].clone())
        .map_err(|e| format!("model.mesh triangles: {e}"))?;
    if tri.iter().flatten().any(|&i| i as usize >= pos.len()) {
        return Err("model.mesh gave a triangle index past its vertices".into());
    }
    Ok(Mesh { pos, tri })
}

/// Bodies to slice: the ones named, or every shown body (all of them if none is shown).
/// The error is (field, reason).
pub fn pick_bodies<'a>(
    all: &'a [BodyInfo],
    named: &[String],
) -> Result<Vec<&'a BodyInfo>, (String, String)> {
    if named.is_empty() {
        let shown: Vec<&BodyInfo> = all.iter().filter(|b| b.visible).collect();
        return Ok(if shown.is_empty() {
            all.iter().collect()
        } else {
            shown
        });
    }
    named
        .iter()
        .map(|name| {
            all.iter().find(|b| &b.name == name).ok_or_else(|| {
                let names: Vec<&str> = all.iter().map(|b| b.name.as_str()).collect();
                (
                    "body".to_string(),
                    format!("no body named `{name}` (bodies: {})", names.join(", ")),
                )
            })
        })
        .collect()
}

pub fn mesh_args(b: &BodyInfo, asked: f64) -> (String, f64) {
    let tol = safe_tolerance(asked, b);
    (
        serde_json::json!({"body": b.name, "tolerance": tol}).to_string(),
        tol,
    )
}

/// One plate of the preview, ready for `sketch.create`, `sketch.line` and `solid.extrude`, in
/// the body's own frame and size.
#[derive(Clone, Debug)]
pub struct Plate {
    pub name: String,
    pub origin: [f64; 3],
    pub x_dir: [f64; 3],
    pub y_dir: [f64; 3],
    pub rings: Vec<Vec<[f64; 2]>>,
    /// A point inside each part's material, to pick the profiles to extrude (never a hole's
    /// inside). A slice that the slots split into parts is one plate with one pick per part.
    pub picks: Vec<[f64; 2]>,
    pub thickness: f64,
}

/// Back from the slicing frame to the body's: e1 p0 + e2 p1 + e3 p2.
fn unturn(b: &[[f64; 3]; 3], p: [f64; 3]) -> [f64; 3] {
    let mut out = [0.0; 3];
    for a in 0..3 {
        out[a] = b[0][a] * p[0] + b[1][a] * p[1] + b[2][a] * p[2];
    }
    out
}

/// The plates for the slicer's parts as they stand assembled. `taken` are body names already in
/// the design; new names avoid them. `detail` is how far (mm) an outline may be simplified.
pub fn preview_plates(
    r: &slicer::Result,
    o: &Options,
    taken: &[String],
    detail: f64,
) -> Vec<Plate> {
    let k = 1.0 / o.scale;
    let basis = o.basis();
    let mut used: std::collections::HashSet<String> = taken.iter().cloned().collect();
    let mut out: Vec<Plate> = Vec::new();
    let mut last_frame: Option<slicer::Frame3> = None;
    for piece in &r.pieces {
        let (origin, x_dir, y_dir) = (piece.frame.origin, piece.frame.x, piece.frame.y);
        let rings: Vec<Vec<[f64; 2]>> = piece
            .cut
            .iter()
            .map(|r| {
                let r = geom::simplify_ring(r, detail * o.scale);
                let mut v: Vec<[f64; 2]> = Vec::with_capacity(r.len());
                for p in r {
                    let q = [p[0] * k, p[1] * k];
                    // Sketch points closer than this would merge; drop them.
                    if v.last()
                        .is_none_or(|l: &[f64; 2]| (l[0] - q[0]).hypot(l[1] - q[1]) > 0.01)
                    {
                        v.push(q);
                    }
                }
                while v.len() > 3
                    && (v[0][0] - v[v.len() - 1][0]).hypot(v[0][1] - v[v.len() - 1][1]) <= 0.01
                {
                    v.pop();
                }
                v
            })
            .filter(|r| r.len() >= 3)
            .collect();
        let Some(pick) = geom::interior_point(&rings) else {
            continue;
        };
        // The parts of one slice come one after another and share its plane: one sketch, one extrude.
        if let Some(last) = out
            .last_mut()
            .filter(|_: &&mut Plate| last_frame == Some(piece.frame))
        {
            last.rings.extend(rings);
            last.picks.push(pick);
            continue;
        }
        last_frame = Some(piece.frame);
        // "A3-2" belongs to slice "A3".
        let slice = match piece.label.rsplit_once('-') {
            Some((base, n)) if n.chars().all(|c| c.is_ascii_digit()) => base,
            _ => piece.label.as_str(),
        };
        let base = format!("Slice {slice}");
        let mut name = base.clone();
        let mut n = 2;
        while used.contains(&name) {
            name = format!("{base} ({n})");
            n += 1;
        }
        used.insert(name.clone());
        let o3 = unturn(&basis, origin);
        out.push(Plate {
            name,
            origin: [o3[0] * k, o3[1] * k, o3[2] * k],
            x_dir: unturn(&basis, x_dir),
            y_dir: unturn(&basis, y_dir),
            rings,
            picks: vec![pick],
            thickness: o.thickness * k,
        });
    }
    out
}

/// The commands that build the plates, in order: hide the sliced bodies (when `hide` names any),
/// then per plate a sketch on its plane, one closed line per outline, and a symmetric extrude of
/// the material's regions into a new body; last, fit the view. There is no `sketch.finish`: the
/// extrude leaves the sketch itself, so that would be one more command per plate for nothing.
/// Each extrude names its sketch by the id `sketch.create` replies with: the caller sets
/// `"sketch"` on it.
pub fn preview_commands(
    plates: &[Plate],
    hide: &[&str],
    part: Option<&str>,
) -> Vec<(&'static str, Value)> {
    use serde_json::json;
    let mut out = Vec::new();
    if !hide.is_empty() {
        out.push((
            "browser.visibility",
            json!({"items": hide, "visible": false}),
        ));
    }
    // The plates go in a new part of their own, placed where the active one is, so they stay
    // apart from the design's bodies. The design is made active again at the end.
    if let Some(name) = part {
        out.push(("component.create", json!({"name": name, "activate": true})));
    }
    for p in plates {
        out.push((
            "sketch.create",
            // `model.mesh` gives the body in its component's coordinates, so the plane is too.
            json!({"plane": {"origin": p.origin, "x_dir": p.x_dir, "y_dir": p.y_dir}, "frame": "component"}),
        ));
        for ring in &p.rings {
            out.push((
                "sketch.line",
                json!({"points": ring, "closed": true, "connect": false}),
            ));
        }
        let picks: Vec<Value> = p.picks.iter().map(|q| json!({"point": q})).collect();
        out.push((
            "solid.extrude",
            json!({
                "distance": p.thickness,
                "direction": "symmetric",
                "operation": "new",
                "profiles": picks,
                "exact_regions": true,
                "body_name": p.name,
            }),
        ));
    }
    if part.is_some() {
        out.push(("component.activate.parent", json!({})));
    }
    out.push(("view.fit", json!({})));
    out
}

/// Host calls [`preview_commands`] makes, with hiding and a new part.
pub fn preview_calls(plates: &[Plate]) -> usize {
    plates.iter().map(|p| 2 + p.rings.len()).sum::<usize>() + 4
}

/// What Run does besides the preview: write the cut files, the STL files, keep the plates.
#[derive(Clone, Debug, PartialEq)]
pub struct RunOptions {
    pub write_dxf: bool,
    /// Where the cut files go, inside the folder approved at install: plain names, '/' between.
    pub folder: String,
    pub write_stl: bool,
    /// Where the STL files go, likewise. Empty in the form: `stl` inside `folder`.
    pub stl_folder: String,
    pub keep_plates: bool,
}

/// A folder path a user typed, made safe: names of letters (any language), digits, spaces, '-'
/// and '_', separated by '/' (or '\\'); anything else dropped. None when nothing is left.
pub fn clean_folder(raw: &str) -> Option<String> {
    let parts: Vec<String> = raw
        .split(['/', '\\'])
        .map(|seg| {
            seg.chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                .collect::<String>()
                .trim()
                .to_string()
        })
        .filter(|seg| !seg.is_empty())
        .collect();
    (!parts.is_empty() && parts.len() <= 8).then(|| parts.join("/"))
}

pub fn parse_run_options(json: &str) -> Result<RunOptions, (String, String)> {
    let v: Value = if json.trim().is_empty() {
        Value::Object(Default::default())
    } else {
        serde_json::from_str(json).map_err(|e| ("options".to_string(), e.to_string()))?
    };
    let text = |k: &str, d: &str| v.get(k).and_then(Value::as_str).unwrap_or(d).trim().to_string();
    let folder = clean_folder(&text("folder", "laser-slices"))
        .ok_or_else(|| ("folder".to_string(), "needs at least one letter or digit".to_string()))?;
    let stl_raw = text("stl_folder", "");
    let stl_folder = if stl_raw.is_empty() {
        format!("{folder}/stl")
    } else {
        clean_folder(&stl_raw)
            .ok_or_else(|| ("stl_folder".to_string(), "needs at least one letter or digit".to_string()))?
    };
    let on = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
    Ok(RunOptions {
        write_dxf: on("write_dxf", true),
        folder,
        write_stl: on("write_stl", false),
        stl_folder,
        keep_plates: on("keep_plates", true),
    })
}

/// The most one file may hold: SolidCraft's limit on a plugin's file write.
pub const MAX_FILE_BYTES: usize = 1024 * 1024;

/// The files Run writes, by path inside the approved folder.
pub struct Output {
    pub files: Vec<(String, Vec<u8>)>,
    pub warnings: Vec<String>,
    pub parts: usize,
    pub sheets: usize,
}

/// The sheets' files: one DXF per sheet, all sheets in one DXF, the assembly guide, the notes.
fn sheet_files(r: &slicer::Result, o: &ExportOptions, sheets: &[nest::Sheet]) -> Vec<(String, Vec<u8>)> {
    let names: Vec<String> = (0..sheets.len()).map(|i| format!("sheet-{:02}.dxf", i + 1)).collect();
    let mut files: Vec<(String, Vec<u8>)> =
        sheets.iter().zip(&names).map(|(s, n)| (n.clone(), out::dxf_sheet(s, o.sheet_outline))).collect();
    files.push(("all-sheets.dxf".into(), out::dxf_all(&sheets, true)));
    files.push(("assembly.svg".into(), out::guide_svg(r, o.slicer.mode).into_bytes()));
    files.push(("README.txt".into(), out::readme(r, &o.slicer, sheets, &names).into_bytes()));
    files
}

/// No sheet layout: one DXF per part, named after it, with the guide and the notes.
fn part_files(r: &slicer::Result, o: &ExportOptions) -> Vec<(String, Vec<u8>)> {
    let one = nest::one_per_part(&r.pieces, o.margin);
    let names: Vec<String> = r.pieces.iter().map(|p| format!("{}.dxf", file_name(&p.label))).collect();
    let mut files: Vec<(String, Vec<u8>)> =
        one.iter().zip(&names).map(|(s, n)| (n.clone(), out::dxf_sheet(s, o.sheet_outline))).collect();
    files.push(("assembly.svg".into(), out::guide_svg(r, o.slicer.mode).into_bytes()));
    files.push(("README.txt".into(), out::readme(r, &o.slicer, &one, &names).into_bytes()));
    files
}

/// A part's label as a file name: letters, digits, '-' and '_' only.
fn file_name(label: &str) -> String {
    label.chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_')).collect()
}

/// Everything Run writes, from the slicing the preview shows (`r`). The STL parts come from a
/// second slicing of the same meshes without kerf: a printer cuts nothing away, so their slots
/// are thickness + clearance wide (and dowel holes the dowel's size).
pub fn output_files(meshes: &[Mesh], r: &slicer::Result, o: &ExportOptions, run: &RunOptions) -> Result<Output, String> {
    let mut warnings = Vec::new();
    let mut files = Vec::new();
    let mut sheets = 0;
    if run.write_dxf {
        let made = if o.layout_sheets {
            let laid = nest::nest(&r.pieces, o.sheet_width, o.sheet_height, o.margin, o.gap, &mut warnings);
            sheets = laid.len();
            sheet_files(r, o, &laid)
        } else {
            part_files(r, o)
        };
        files.extend(made.into_iter().map(|(n, b)| (format!("{}/{n}", run.folder), b)));
    }
    if run.write_stl {
        let mut po = o.slicer.clone();
        po.kerf = 0.0;
        let printed = slicer::slice(meshes, &po)?;
        let t = o.slicer.thickness;
        for p in &printed.pieces {
            let name = file_name(&p.label);
            files.push((format!("{}/{name}.stl", run.stl_folder), stl::part_stl(&geom::rings_to_multipolygon(p.cut.clone()), t, &p.label)));
        }
    }
    files.retain(|(n, b)| {
        let fits = b.len() <= MAX_FILE_BYTES;
        if !fits {
            warnings.push(format!(
                "{n} was not written: at {:.1} MB it is over the {} MB a plugin may write in one file{}",
                b.len() as f64 / 1e6,
                MAX_FILE_BYTES / (1024 * 1024),
                if n.ends_with("all-sheets.dxf") { " (each sheet has its own DXF)" } else { "; raise Mesh tolerance or simplify the body" }
            ));
        }
        fits
    });
    Ok(Output { files, warnings, parts: r.pieces.len(), sheets })
}

/// What is wrong with a slicing, checked on the finished parts alone (no knowledge of how they
/// were cut), for tests and diagnostics.
#[derive(Debug, Default)]
pub struct Audit {
    /// Slices that came out in more parts than their section had separate areas.
    pub splits: Vec<String>,
    /// Crossing parts that both keep material at the same place on their crossing line.
    pub overlaps: Vec<String>,
    /// Crossing parts that cannot slide together along their crossing line: one part's material
    /// is not all on one side of the other's.
    pub blocked: Vec<String>,
    /// Parts that can't be put in in any order, each lowered from above (from outside, radial):
    /// the "sits below" relations between them go round in a circle.
    pub cycles: Vec<String>,
    /// An order that works, when the usual one (all of one family, then the other) doesn't.
    pub order: Option<Vec<String>>,
    /// Pairs the assembly notes' order (or the usual order, without one) puts in the wrong way:
    /// "X before Y" where Y sits below X on their line.
    pub wrong_order: Vec<String>,
    /// Crossing pairs that do engage (slot into each other).
    pub engaged: usize,
}

impl Audit {
    pub fn ok(&self) -> bool {
        self.splits.is_empty()
            && self.overlaps.is_empty()
            && self.blocked.is_empty()
            && self.cycles.is_empty()
    }
}

pub fn audit(r: &slicer::Result) -> Audit {
    let mut a = Audit::default();
    for s in &r.slices {
        if s.parts.len() > s.regions {
            a.splits.push(format!(
                "{}{}: {} areas -> {} parts",
                s.family,
                s.index + 1,
                s.regions,
                s.parts.len()
            ));
        }
    }
    let len = |iv: &[[f64; 2]]| iv.iter().map(|i| i[1] - i[0]).sum::<f64>();
    // (first family: lower along the line, second: upper). Interlocked: A below B along z.
    // Radial: rings H inside fins R along the ray from the axis.
    let radial = r.pieces.iter().any(|p| p.family == 'H');
    let (ff, sf) = if radial { ('H', 'R') } else { ('A', 'B') };
    let firsts: Vec<&slicer::Piece> = r.pieces.iter().filter(|p| p.family == ff).collect();
    let seconds: Vec<&slicer::Piece> = r.pieces.iter().filter(|p| p.family == sf).collect();
    let n = firsts.len() + seconds.len();
    let mut after: Vec<Vec<usize>> = vec![vec![]; n];
    let mut need = vec![0usize; n];
    let mut usual = true;
    for (fi, f) in firsts.iter().enumerate() {
        for (si, sp) in seconds.iter().enumerate() {
            let (fv, sv) = if radial {
                let th = sp.pos.to_radians();
                let d = [th.cos(), th.sin()];
                let fv: Vec<[f64; 2]> = geom::line_intervals(&f.cut, r.axis, d)
                    .into_iter()
                    .filter(|i| i[1] > 0.0)
                    .map(|i| [i[0].max(0.0), i[1]])
                    .collect();
                (fv, geom::line_intervals(&sp.cut, [0.0, f.pos], [1.0, 0.0]))
            } else {
                (
                    geom::vertical_intervals(&f.cut, sp.pos),
                    geom::vertical_intervals(&sp.cut, f.pos),
                )
            };
            if fv.is_empty() || sv.is_empty() {
                continue;
            }
            let name = format!("{} x {}", f.label, sp.label);
            // 0.05 mm: outline simplification (0.02) and the clean-up's arcs move slot ends a hair.
            const EPS: f64 = 0.05;
            if len(&geom::intersect_intervals(&fv, &sv)) > EPS {
                a.overlaps.push(name.clone());
            }
            let (x, y) = (fi, firsts.len() + si);
            match slicer::relation(&fv, &sv, EPS) {
                slicer::Rel::Below => {
                    after[x].push(y);
                    need[y] += 1;
                    if sv[0][0] - fv[fv.len() - 1][1] < 1.0 {
                        a.engaged += 1;
                    }
                }
                slicer::Rel::Above => {
                    usual = false;
                    after[y].push(x);
                    need[x] += 1;
                    if fv[0][0] - sv[sv.len() - 1][1] < 1.0 {
                        a.engaged += 1;
                    }
                }
                slicer::Rel::Clash => a.blocked.push(name),
                slicer::Rel::Apart => {}
            }
        }
    }
    let label = |k: usize| {
        if k < firsts.len() {
            firsts[k].label.clone()
        } else {
            seconds[k - firsts.len()].label.clone()
        }
    };
    let mut ready: std::collections::BTreeSet<usize> = (0..n).filter(|&k| need[k] == 0).collect();
    let mut order = Vec::new();
    while let Some(k) = ready.pop_first() {
        order.push(label(k));
        for &m in &after[k] {
            need[m] -= 1;
            if need[m] == 0 {
                ready.insert(m);
            }
        }
    }
    a.cycles = (0..n).filter(|&k| need[k] > 0).map(label).collect();
    // The order the notes give (or the usual one), checked against every "sits below".
    let given: Vec<String> = match r.notes.iter().find(|t| t.contains("in this order")) {
        Some(t) => t.rsplit(':').next().unwrap_or("").split(',').map(|x| x.trim().to_string()).collect(),
        None => firsts.iter().chain(seconds.iter()).map(|p| p.label.clone()).collect(),
    };
    let pos = |l: &str| given.iter().position(|g| g == l);
    for x in 0..n {
        for &y in &after[x] {
            // A part that broke off (not in the notes) is glued on, not slid in.
            if let (Some(px), Some(py)) = (pos(&label(x)), pos(&label(y))) {
                if px > py {
                    a.wrong_order.push(format!("{} before {}", label(y), label(x)));
                }
            }
        }
    }
    if !usual && a.cycles.is_empty() {
        a.order = Some(order);
    }
    a
}

pub struct Export {
    pub bytes: Vec<u8>,
    pub warnings: Vec<String>,
    pub parts: usize,
    pub sheets: usize,
}

/// The whole pipeline from meshes to one file, for testing without SolidCraft (`slice_stl`).
/// `multi`: a zip of the sheet files Run writes; otherwise one DXF with every sheet side by side.
pub fn export(
    meshes: &[Mesh],
    o: &ExportOptions,
    multi: bool,
    mut progress: impl FnMut(f32, &str),
) -> Result<Export, String> {
    progress(0.3, "slicing");
    let mut r = slicer::slice(meshes, &o.slicer)?;
    progress(0.8, "laying out sheets");
    let sheets = nest::nest(
        &r.pieces,
        o.sheet_width,
        o.sheet_height,
        o.margin,
        o.gap,
        &mut r.warnings,
    );
    let bytes = if multi {
        out::zip(&if o.layout_sheets { sheet_files(&r, o, &sheets) } else { part_files(&r, o) })
    } else {
        out::dxf_all(&sheets, o.sheet_outline)
    };
    progress(1.0, "done");
    let mut warnings = r.notes.clone();
    warnings.extend(r.warnings);
    Ok(Export {
        bytes,
        warnings,
        parts: r.pieces.len(),
        sheets: sheets.len(),
    })
}

// ---------------------------------------------------------------------------------------------
// SolidCraft glue (command-plugin world): always in the wasm32 build (scripts/build.sh,
// scripts/build.ps1); natively only with `--features plugin`. Without it the crate is the plain
// engine, for tests and the examples.
#[cfg(any(feature = "plugin", target_arch = "wasm32"))]
mod glue;

pub struct BodyInfo {
    pub name: String,
    pub visible: bool,
    /// Bounding-box diagonal (mm) and surface area (mm²), when measured.
    pub diag: Option<f64>,
    pub area: Option<f64>,
}

/// Bodies from a `document.inspect {"measure": true}` reply.
pub fn bodies_from_inspect(reply: &str) -> Result<Vec<BodyInfo>, String> {
    let v: Value = serde_json::from_str(reply).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for b in v["bodies"].as_array().into_iter().flatten() {
        let Some(name) = b.as_str().or_else(|| b["name"].as_str()) else {
            continue;
        };
        let corner =
            |k: &str| -> Option<[f64; 3]> { serde_json::from_value(b["bbox"][k].clone()).ok() };
        let diag = corner("min")
            .zip(corner("max"))
            .map(|(lo, hi)| (0..3).map(|a| (hi[a] - lo[a]).powi(2)).sum::<f64>().sqrt());
        out.push(BodyInfo {
            name: name.to_string(),
            visible: b["visible"].as_bool().unwrap_or(true),
            diag,
            area: b["area_mm2"].as_f64(),
        });
    }
    Ok(out)
}

/// A mesh tolerance that keeps a body under the host's mesh limits (8192 vertices, 1 MiB of
/// JSON). The host refuses a bigger mesh, and a refused command fails the whole export, so the
/// guess must be right the first time. It aims at about 4000 vertices, taking the body's
/// curvature radius as a quarter of its size.
pub fn safe_tolerance(asked: f64, b: &BodyInfo) -> f64 {
    let (Some(diag), Some(area)) = (b.diag, b.area) else {
        return asked.max(0.1);
    };
    let r = (diag / 4.0).max(1.0);
    // Vertices ~ area / (0.86 * edge²), edge² ~ 8 r t  =>  t ~ area / (0.86 * 8 r * verts).
    let needed = area / (0.86 * 8.0 * r * 4000.0);
    asked.max(needed).min((diag / 100.0).max(asked))
}
