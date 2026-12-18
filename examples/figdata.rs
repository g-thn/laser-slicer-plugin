//! Dumps the engine's intermediate results as JSON, for the algorithm document's figures:
//! `figdata sphere.stl torus.stl table.stl cshape.stl > figdata.json`
use laser_slicer::{geom::*, nest, parse_options, preview_plates, slicer};
use serde_json::{Value, json};
#[path = "slice_stl.rs"]
#[allow(dead_code)]
mod stl;

fn mp(m: &geo::MultiPolygon<f64>) -> Value {
    json!(rings_of(m))
}
fn pieces(r: &slicer::Result, f: impl Fn(&slicer::Piece) -> bool) -> Value {
    json!(r.pieces.iter().filter(|p| f(p)).map(|p| json!({"label": p.label, "family": p.family.to_string(), "pos": p.pos, "cut": p.cut, "engrave": p.engrave})).collect::<Vec<_>>())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let sphere = stl::read_stl(&std::fs::read(&a[1]).unwrap());
    let torus = stl::read_stl(&std::fs::read(&a[2]).unwrap());
    let table = stl::read_stl(&std::fs::read(&a[3]).unwrap());
    let cshape = stl::read_stl(&std::fs::read(&a[4]).unwrap());
    let mut out = serde_json::Map::new();

    // 1. Even-odd: a torus cut through its middle is a ring with a hole.
    out.insert("torus_z0".into(), mp(&section(&torus, 2, 0.0, [0, 1])));
    out.insert("torus_x0".into(), mp(&section(&torus, 0, 0.0, [1, 2])));

    // 2. Interlocked on the sphere (r 60, spacing 20): sections, line intervals, split, slots.
    let o = parse_options(r#"{"spacing_x": 20, "spacing_y": 20}"#)
        .unwrap()
        .slicer;
    let r = slicer::slice(&[sphere.clone()], &o).unwrap();
    let xs: Vec<f64> = r
        .slices
        .iter()
        .filter(|s| s.family == 'A')
        .map(|s| s.pos)
        .collect();
    let ys: Vec<f64> = r
        .slices
        .iter()
        .filter(|s| s.family == 'B')
        .map(|s| s.pos)
        .collect();
    let (i, j) = (1usize, 2usize);
    let sa = section(&sphere, 0, xs[i], [1, 2]);
    let sb = section(&sphere, 1, ys[j], [0, 2]);
    let ia = vertical_intervals(&rings_of(&sa), ys[j]);
    let ib = vertical_intervals(&rings_of(&sb), xs[i]);
    let common = intersect_intervals(&ia, &ib);
    out.insert("interlock".into(), json!({
        "xs": xs, "ys": ys, "i": i, "j": j, "bbox": [r.bbox.0, r.bbox.1],
        "secA": mp(&sa), "secB": mp(&sb), "ia": ia, "ib": ib, "common": common,
        "w": o.thickness + o.clearance - o.kerf, "t": o.thickness,
        "A": pieces(&r, |p| p.label == format!("A{}", i + 1)),
        "B": pieces(&r, |p| p.label == format!("B{}", j + 1)),
        "all_slices": r.slices.iter().map(|s| json!({"family": s.family.to_string(), "pos": s.pos, "extent": s.extent})).collect::<Vec<_>>(),
    }));
    // Nesting of the same parts.
    let mut w = vec![];
    let sheets = nest::nest(&r.pieces, 600.0, 400.0, 5.0, 3.0, &mut w);
    out.insert("nest".into(), json!(sheets.iter().map(|s| json!({"w": s.width, "h": s.height,
        "pieces": s.pieces.iter().map(|p| json!({"label": p.label, "cut": p.cut, "engrave": p.engrave})).collect::<Vec<_>>()})).collect::<Vec<_>>()));
    // Preview plates for the interlocked sphere.
    out.insert("plates_interlock".into(), json!(preview_plates(&r, &o, &[], 0.2).iter().map(|p| json!({"name": p.name, "o": p.origin, "x": p.x_dir, "y": p.y_dir, "rings": p.rings, "t": p.thickness})).collect::<Vec<_>>()));

    // 3. The table's B slice that grazes a leg: the raw section, before clean-up.
    out.insert("table_graze".into(), mp(&section(&table, 1, -10.0, [0, 2])));
    let ot = parse_options("{}").unwrap().slicer;
    let rt = slicer::slice(&[table.clone()], &ot).unwrap();
    out.insert(
        "table_B2".into(),
        pieces(&rt, |p| p.label.starts_with("B2")),
    );

    // 4. Radial on the sphere: 12 fins, rings 25 apart.
    let o = parse_options(r#"{"mode": "radial", "radial_count": 12, "ring_spacing": 25}"#)
        .unwrap()
        .slicer;
    let r = slicer::slice(&[sphere.clone()], &o).unwrap();
    out.insert("radial".into(), json!({
        "axis": r.axis, "hub": r.hub_radius, "t": o.thickness, "n": 12,
        "fins": pieces(&r, |p| p.family == 'R'), "rings": pieces(&r, |p| p.family == 'H'),
        "ring_outlines": r.layer_rings, "slices": r.slices.iter().map(|s| json!({"family": s.family.to_string(), "pos": s.pos, "extent": s.extent})).collect::<Vec<_>>(),
    }));
    out.insert("plates_radial".into(), json!(preview_plates(&r, &o, &[], 0.2).iter().map(|p| json!({"name": p.name, "o": p.origin, "x": p.x_dir, "y": p.y_dir, "rings": p.rings, "t": p.thickness})).collect::<Vec<_>>()));

    // 5. Stacked on the sphere: 6 mm layers, 6 mm dowels.
    let o = parse_options(r#"{"mode": "stacked", "thickness": 6, "dowel_diameter": 6}"#)
        .unwrap()
        .slicer;
    let r = slicer::slice(&[sphere.clone()], &o).unwrap();
    out.insert(
        "stacked".into(),
        json!({"layers": r.layer_rings, "z": r.slices.iter().map(|s| s.pos).collect::<Vec<_>>(),
        "pieces": pieces(&r, |_| true), "bbox": [r.bbox.0, r.bbox.1]}),
    );

    // 6. Concave: the C profile, slices through the jaws fall into two areas.
    let o = parse_options(r#"{"spacing_x": 15, "spacing_y": 15}"#)
        .unwrap()
        .slicer;
    let r = slicer::slice(&[cshape.clone()], &o).unwrap();
    out.insert(
        "concave".into(),
        json!({
            "pieces": pieces(&r, |p| ["B3", "A5-1", "A5-2", "A2"].contains(&p.label.as_str())),
            "notes": r.notes, "movers": r.movers.to_string(), "parts": r.pieces.len(),
        }),
    );

    println!("{}", Value::Object(out));
}
