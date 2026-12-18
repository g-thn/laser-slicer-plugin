//! Slices an STL and prints every part's outline, engraving and notes as JSON, for figures:
//! `pieces_json model.stl '{options}'`.
use laser_slicer::{parse_options, slicer};
#[path = "slice_stl.rs"]
#[allow(dead_code)]
mod stl;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let m = stl::read_stl(&std::fs::read(&a[1]).unwrap());
    let o = parse_options(&a[2]).unwrap();
    let r = slicer::slice(&[m], &o.slicer).unwrap();
    let pieces: Vec<serde_json::Value> = r
        .pieces
        .iter()
        .map(|p| serde_json::json!({"label": p.label, "family": p.family.to_string(), "pos": p.pos, "cut": p.cut, "engrave": p.engrave}))
        .collect();
    let slices: Vec<serde_json::Value> =
        r.slices.iter().map(|s| serde_json::json!({"family": s.family.to_string(), "index": s.index, "pos": s.pos, "parts": s.parts})).collect();
    println!("{}", serde_json::json!({"pieces": pieces, "slices": slices, "notes": r.notes, "warnings": r.warnings}));
}
