//! Slices an STL and checks the finished parts: `audit model.stl '{options}'`.
use laser_slicer::{audit, parse_options, slicer};
#[path = "slice_stl.rs"]
#[allow(dead_code)]
mod stl;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let m = stl::read_stl(&std::fs::read(&a[1]).unwrap());
    let o = parse_options(&a[2]).unwrap();
    let t = std::time::Instant::now();
    let r = slicer::slice(&[m], &o.slicer).unwrap();
    let dt = t.elapsed();
    let au = audit(&r);
    println!(
        "{:>13} {:<45} parts {:>3}  engaged {:>3}  splits {:>2}  overlaps {:>2}  blocked {:>2}  cycles {:>2}  order {:>2}  {:>5.0} ms",
        a[1],
        a[2],
        r.pieces.len(),
        au.engaged,
        au.splits.len(),
        au.overlaps.len(),
        au.blocked.len(),
        au.cycles.len(),
        au.wrong_order.len(),
        dt.as_secs_f64() * 1000.0
    );
    if a.len() > 3 {
        println!("{au:#?}");
        for w in &r.warnings {
            println!("  w: {w}");
        }
    }
}
