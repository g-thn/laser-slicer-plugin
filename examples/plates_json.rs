use laser_slicer::{parse_options, preview_plates, slicer};
#[path = "slice_stl.rs"]
#[allow(dead_code)]
mod stl;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let m = stl::read_stl(&std::fs::read(&a[1]).unwrap());
    let o = parse_options(&a[2]).unwrap();
    let r = slicer::slice(&[m], &o.slicer).unwrap();
    let p = preview_plates(&r, &o.slicer, &[], 0.2);
    let v: Vec<serde_json::Value> = p.iter().map(|p| serde_json::json!({"name": p.name, "origin": p.origin, "x": p.x_dir, "y": p.y_dir, "rings": p.rings, "t": p.thickness})).collect();
    println!("{}", serde_json::Value::Array(v));
}
