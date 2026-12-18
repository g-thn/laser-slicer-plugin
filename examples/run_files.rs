//! Writes every file Run would write, without SolidCraft: `run_files model.stl out-dir '{options}'`.
//! The options are the dialog's, Output section included (`write_stl`, `folder`, `stl_folder`).
use laser_slicer::{output_files, parse_options, parse_run_options, slicer};
#[path = "slice_stl.rs"]
#[allow(dead_code)]
mod stl_in;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mesh = stl_in::read_stl(&std::fs::read(&a[1]).unwrap());
    let params = a.get(3).map(|s| s.as_str()).unwrap_or("{}");
    let o = parse_options(params).unwrap();
    let run = parse_run_options(params).unwrap();
    let t = std::time::Instant::now();
    let r = slicer::slice(std::slice::from_ref(&mesh), &o.slicer).unwrap();
    let out = output_files(std::slice::from_ref(&mesh), &r, &o, &run).unwrap();
    eprintln!("{} parts, {} sheets, {} files, {:?}", out.parts, out.sheets, out.files.len(), t.elapsed());
    for (path, bytes) in &out.files {
        let p = std::path::Path::new(&a[2]).join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, bytes).unwrap();
        println!("{path} {}", bytes.len());
    }
    for w in r.warnings.iter().chain(&out.warnings) {
        eprintln!("warning: {w}");
    }
}
