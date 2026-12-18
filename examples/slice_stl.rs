//! Native test runner: `cargo run --release --example slice_stl -- model.stl out.zip '{"mode":"interlocked"}' [sheets|dxf]`
use laser_slicer::{export, geom::Mesh, parse_options};
use std::collections::HashMap;

pub fn read_stl(bytes: &[u8]) -> Mesh {
    let mut m = Mesh::default();
    let mut index: HashMap<[u64; 3], u32> = HashMap::new();
    let mut add = |m: &mut Mesh, p: [f64; 3]| -> u32 {
        let k = [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()];
        *index.entry(k).or_insert_with(|| {
            m.pos.push(p);
            (m.pos.len() - 1) as u32
        })
    };
    if bytes.starts_with(b"solid") && bytes.windows(5).any(|w| w == b"facet") {
        let text = String::from_utf8_lossy(bytes);
        let mut tri = vec![];
        for line in text.lines() {
            let t: Vec<&str> = line.split_whitespace().collect();
            if t.first() == Some(&"vertex") {
                let p = [
                    t[1].parse().unwrap(),
                    t[2].parse().unwrap(),
                    t[3].parse().unwrap(),
                ];
                tri.push(add(&mut m, p));
                if tri.len() == 3 {
                    m.tri.push([tri[0], tri[1], tri[2]]);
                    tri.clear();
                }
            }
        }
    } else {
        let n = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        for i in 0..n {
            let o = 84 + i * 50 + 12;
            let f = |k: usize| {
                f32::from_le_bytes(bytes[o + 4 * k..o + 4 * k + 4].try_into().unwrap()) as f64
            };
            let t: Vec<u32> = (0..3)
                .map(|v| add(&mut m, [f(3 * v), f(3 * v + 1), f(3 * v + 2)]))
                .collect();
            m.tri.push([t[0], t[1], t[2]]);
        }
    }
    m
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mesh = read_stl(&std::fs::read(&a[1]).unwrap());
    eprintln!(
        "mesh: {} vertices, {} triangles",
        mesh.pos.len(),
        mesh.tri.len()
    );
    let o = parse_options(a.get(3).map(|s| s.as_str()).unwrap_or("{}")).unwrap();
    let multi = a.get(4).map(|s| s != "dxf").unwrap_or(true);
    let t = std::time::Instant::now();
    let e = export(&[mesh], &o, multi, |f, m| {
        eprintln!("  {:3.0}% {m}", f * 100.0)
    })
    .unwrap();
    eprintln!(
        "{} parts on {} sheets, {} bytes, {:?}",
        e.parts,
        e.sheets,
        e.bytes.len(),
        t.elapsed()
    );
    for w in &e.warnings {
        eprintln!("warning: {w}");
    }
    std::fs::write(&a[2], &e.bytes).unwrap();
}
