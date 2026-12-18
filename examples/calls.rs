//! How many commands the preview of an STL needs: `calls model.stl '{options}'`.
use laser_slicer::{parse_options, preview_calls, preview_plates, slicer};
#[path = "slice_stl.rs"]
#[allow(dead_code)]
mod stl;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let m = stl::read_stl(&std::fs::read(&a[1]).unwrap());
    let o = parse_options(&a[2]).unwrap();
    let r = slicer::slice(&[m], &o.slicer).unwrap();
    let p = preview_plates(&r, &o.slicer, &[], 0.2);
    // Before: per part a sketch, its lines, a finish and an extrude.
    let before: usize = r.pieces.iter().map(|q| 3 + q.cut.len()).sum::<usize>() + 2 + 3;
    let after = preview_calls(&p) + 3;
    println!(
        "{:>11} {:<40} {:>3} parts {:>3} plates: {:>4} -> {:>4} commands ({:.0}% fewer)",
        a[1],
        a[2],
        r.pieces.len(),
        p.len(),
        before,
        after,
        100.0 * (1.0 - after as f64 / before as f64)
    );
}
