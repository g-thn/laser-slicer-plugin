//! Native tests of the slicing engine (the same code the plugin runs as Wasm).
use laser_slicer::{BodyInfo, export, geom::*, parse_options, safe_tolerance, slicer};

/// A UV sphere, closed and shared-vertex like `model.mesh` gives.
fn sphere(r: f64, n: usize) -> Mesh {
    let mut m = Mesh::default();
    m.pos.push([0.0, 0.0, -r]);
    for i in 1..n {
        let th = std::f64::consts::PI * i as f64 / n as f64 - std::f64::consts::FRAC_PI_2;
        for j in 0..2 * n {
            let ph = std::f64::consts::PI * j as f64 / n as f64;
            m.pos.push([
                r * th.cos() * ph.cos(),
                r * th.cos() * ph.sin(),
                r * th.sin(),
            ]);
        }
    }
    m.pos.push([0.0, 0.0, r]);
    let ring = |i: usize, j: usize| (1 + (i - 1) * 2 * n + j % (2 * n)) as u32;
    for j in 0..2 * n {
        m.tri.push([0, ring(1, j + 1), ring(1, j)]);
        for i in 1..n - 1 {
            m.tri.push([ring(i, j), ring(i, j + 1), ring(i + 1, j + 1)]);
            m.tri.push([ring(i, j), ring(i + 1, j + 1), ring(i + 1, j)]);
        }
        m.tri
            .push([ring(n - 1, j), ring(n - 1, j + 1), (m.pos.len() - 1) as u32]);
    }
    m
}

fn cube(s: f64) -> Mesh {
    let pos = (0..8)
        .map(|i| {
            [
                s * (i & 1) as f64,
                s * ((i >> 1) & 1) as f64,
                s * ((i >> 2) & 1) as f64,
            ]
        })
        .collect();
    let tri = vec![
        [0, 2, 1],
        [1, 2, 3],
        [4, 5, 6],
        [5, 7, 6],
        [0, 1, 4],
        [1, 5, 4],
        [2, 6, 3],
        [3, 6, 7],
        [0, 4, 2],
        [2, 4, 6],
        [1, 3, 5],
        [3, 7, 5],
    ];
    Mesh { pos, tri }
}

#[test]
fn a_sphere_section_through_its_middle_is_a_disc() {
    let mp = section(&sphere(50.0, 48), 2, 0.0, [0, 1]);
    let area = mp_area(&mp);
    let disc = std::f64::consts::PI * 2500.0;
    assert!((area - disc).abs() / disc < 0.01, "{area} vs {disc}");
}

#[test]
fn a_section_exactly_through_vertices_is_still_closed() {
    // z = 0 and z = 10 pass through the cube's corners.
    for z in [0.0, 5.0, 10.0, 10.0 - 1e-9] {
        let mp = section(&cube(10.0), 2, z, [0, 1]);
        assert!(
            (mp_area(&mp) - 100.0).abs() < 1e-6,
            "z={z}: {}",
            mp_area(&mp)
        );
    }
}

#[test]
fn a_hollow_section_keeps_its_hole() {
    // An outer and an inner cube, the inner one facing in: a box with a cavity.
    let mut m = cube(30.0);
    let mut inner = cube(10.0);
    for p in &mut inner.pos {
        for v in p.iter_mut() {
            *v += 10.0;
        }
    }
    let base = m.pos.len() as u32;
    m.pos.extend(inner.pos);
    m.tri.extend(
        inner
            .tri
            .iter()
            .map(|t| [t[0] + base, t[2] + base, t[1] + base]),
    );
    let mp = section(&m, 2, 15.0, [0, 1]);
    assert!((mp_area(&mp) - 800.0).abs() < 1e-6);
}

#[test]
fn crossing_slices_get_complementary_slots_of_the_asked_width() {
    let mut o = slicer::Options::default();
    o.spacing_a = 20.0;
    o.spacing_b = 20.0;
    o.labels = false;
    let r = slicer::slice(&[sphere(50.0, 48)], &o).unwrap();
    let w = o.thickness + o.clearance - o.kerf;
    assert!(r.crossings >= 16, "{}", r.crossings);
    // Every slice crosses another, so none is loose; no slice falls apart into pieces; and the
    // parts go together.
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let au = laser_slicer::audit(&r);
    assert!(au.ok() && au.engaged >= 16, "{au:#?}");
    assert!(w > 2.9 && w < 3.0);
}

#[test]
fn stacked_layers_cover_the_height_and_carry_dowel_holes() {
    let mut o = slicer::Options::default();
    o.mode = slicer::Mode::Stacked;
    o.thickness = 5.0;
    o.dowel_diameter = 6.0;
    let r = slicer::slice(&[sphere(40.0, 48)], &o).unwrap();
    assert_eq!(r.slices.len(), 16);
    // The middle layer has its outline plus two dowel holes.
    let mid = r.pieces.iter().find(|p| p.label == "L8").unwrap();
    assert_eq!(mid.cut.len(), 3, "{:?}", mid.cut.len());
}

#[test]
fn options_default_and_refuse_nonsense() {
    let o = parse_options("{}").unwrap();
    assert_eq!(o.slicer.thickness, 3.0);
    assert!(parse_options(r#"{"thickness": 0}"#).is_err());
    assert!(parse_options(r#"{"mode": "spiral"}"#).is_err());
    assert_eq!(
        parse_options(r#"{"body": "A, B"}"#).unwrap().bodies,
        vec!["A", "B"]
    );
}

#[test]
fn the_sheets_export_is_a_valid_zip() {
    let o = parse_options(r#"{"spacing_x": 25, "spacing_y": 25}"#).unwrap();
    let e = export(&[sphere(50.0, 32)], &o, true, |_, _| {}).unwrap();
    // The same files Run writes into its folder, packed for this test.
    // End-of-central-directory record, and the four files.
    let n = e.bytes.len();
    assert_eq!(&e.bytes[n - 22..n - 18], &[0x50, 0x4b, 0x05, 0x06]);
    assert_eq!(
        u16::from_le_bytes([e.bytes[n - 12], e.bytes[n - 11]]),
        (e.sheets + 3) as u16
    );
    let one = export(&[sphere(50.0, 32)], &o, false, |_, _| {}).unwrap();
    assert!(one.bytes.starts_with(b"0\nSECTION\n2\nHEADER") && one.bytes.ends_with(b"0\nEOF\n"));
}

#[test]
fn the_mesh_tolerance_grows_with_big_curved_bodies() {
    let small = BodyInfo {
        name: "s".into(),
        visible: true,
        diag: Some(173.0),
        area: Some(31_416.0),
    };
    assert_eq!(safe_tolerance(0.05, &small), 0.05);
    let big = BodyInfo {
        name: "b".into(),
        visible: true,
        diag: Some(1732.0),
        area: Some(3_141_600.0),
    };
    assert!(safe_tolerance(0.05, &big) > 0.2);
}

#[test]
fn preview_plates_stand_inside_the_body_for_every_up_axis_and_scale() {
    use laser_slicer::{preview_calls, preview_plates};
    // An ellipsoid off the origin, a different size on each axis, so a swapped axis shows.
    let (c, s) = ([10.0, 20.0, 30.0], [60.0, 30.0, 15.0]);
    let mut m = sphere(1.0, 32);
    for p in &mut m.pos {
        for a in 0..3 {
            p[a] = c[a] + s[a] * p[a];
        }
    }
    let inside = |q: [f64; 3]| (0..3).map(|a| ((q[a] - c[a]) / s[a]).powi(2)).sum::<f64>() < 1.0;
    // The three presets, then two arbitrary directions with the grid turned.
    let ups: [(usize, Option<[f64; 3]>, f64); 5] = [
        (0, None, 0.0),
        (1, None, 0.0),
        (2, None, 0.0),
        (2, Some([0.3, -0.5, 0.8]), 30.0),
        (2, Some([1.0, 1.0, 0.0]), -65.0),
    ];
    for mode in [
        slicer::Mode::Interlocked,
        slicer::Mode::Stacked,
        slicer::Mode::Radial,
    ] {
        for (up, up_vector, grid_angle) in ups {
            for scale in [1.0, 2.5] {
                let mut o = slicer::Options::default();
                o.mode = mode;
                o.up = up;
                o.up_vector = up_vector;
                o.grid_angle = grid_angle;
                o.scale = scale;
                o.spacing_a = 8.0;
                o.spacing_b = 8.0;
                let r = slicer::slice(&[m.clone()], &o).unwrap();
                let plates = preview_plates(&r, &o, &["Slice A1".to_string()], 0.05);
                assert!(!plates.is_empty());
                assert!(
                    plates.iter().all(|p| p.name != "Slice A1"),
                    "names avoid taken ones"
                );
                for p in &plates {
                    for pick in &p.picks {
                        let q: Vec<f64> = (0..3)
                            .map(|a| p.origin[a] + pick[0] * p.x_dir[a] + pick[1] * p.y_dir[a])
                            .collect();
                        assert!(
                            inside([q[0], q[1], q[2]]),
                            "{mode:?} up={up} scale={scale} {}: {q:?}",
                            p.name
                        );
                    }
                    assert!((p.thickness - 3.0 / scale).abs() < 1e-9);
                }
                let _ = preview_calls(&plates);
            }
        }
    }
}

#[test]
fn every_label_character_has_a_glyph() {
    for s in ["A0123456789", "B", "H", "L", "R", "S", "-"] {
        let strokes = laser_slicer::font::text(s, [0.0, 0.0], 5.0);
        assert_eq!(strokes.is_empty(), false, "{s}");
        // At least one stroke per character.
        assert!(strokes.len() >= s.chars().count(), "{s}");
    }
}

#[test]
fn radial_fins_and_rings_interlock() {
    let mut o = slicer::Options::default();
    o.mode = slicer::Mode::Radial;
    o.radial_count = 12;
    o.ring_spacing = 20.0;
    let r = slicer::slice(&[sphere(50.0, 48)], &o).unwrap();
    let fins = r.pieces.iter().filter(|p| p.family == 'R').count();
    let rings = r.pieces.iter().filter(|p| p.family == 'H').count();
    assert_eq!((fins, rings), (12, 5));
    // Every fin meets every ring that reaches past the hub.
    assert_eq!(r.crossings, 12 * 5, "{:?}", r.notes);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    // Neighbouring fins clear each other at the hub: 2 r sin(π/n) >= thickness.
    assert!(2.0 * r.hub_radius * (std::f64::consts::PI / 12.0).sin() >= o.thickness);
    // A fin is a half profile: from the hub out, nothing nearer the axis.
    for p in r.pieces.iter().filter(|p| p.family == 'R') {
        let (lo, hi) = bbox2(&p.cut);
        assert!(
            lo[0] >= r.hub_radius - 1e-6 && hi[0] <= 50.0 + 1e-6,
            "{lo:?} {hi:?}"
        );
    }
}

#[test]
fn the_presets_keep_their_old_frames_and_every_frame_is_right_handed() {
    let old = [
        [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
        [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    ];
    for up in 0..3 {
        let o = slicer::Options {
            up,
            ..Default::default()
        };
        assert_eq!(o.basis(), old[up]);
    }
    for v in [
        [0.3, -0.5, 0.8],
        [1.0, 1.0, 0.0],
        [0.0, 0.0, -1.0],
        [1e-3, 0.0, 1.0],
    ] {
        for g in [0.0, 17.0, 90.0, -200.0] {
            let b = slicer::Options {
                up_vector: Some(v),
                grid_angle: g,
                ..Default::default()
            }
            .basis();
            let dot = |a: [f64; 3], c: [f64; 3]| a[0] * c[0] + a[1] * c[1] + a[2] * c[2];
            for i in 0..3 {
                for j in 0..3 {
                    assert!((dot(b[i], b[j]) - if i == j { 1.0 } else { 0.0 }).abs() < 1e-12);
                }
            }
            let c = [
                b[0][1] * b[1][2] - b[0][2] * b[1][1],
                b[0][2] * b[1][0] - b[0][0] * b[1][2],
                b[0][0] * b[1][1] - b[0][1] * b[1][0],
            ];
            assert!(dot(c, b[2]) > 1.0 - 1e-12, "right-handed");
            let l = dot(v, v).sqrt();
            assert!(
                (dot(b[2], [v[0] / l, v[1] / l, v[2] / l]) - 1.0).abs() < 1e-12,
                "e3 is the up vector"
            );
        }
    }
}

#[test]
fn turning_the_grid_turns_the_slices() {
    // A bar 100 long in X, 20 in Y: at 20 mm spacing, 5 A slices across X and 1 B slice.
    let mut bar = cube(1.0);
    for p in &mut bar.pos {
        *p = [p[0] * 100.0, p[1] * 20.0, p[2] * 20.0];
    }
    let count = |g: f64, f: char| {
        let o = slicer::Options {
            grid_angle: g,
            labels: false,
            ..Default::default()
        };
        slicer::slice(&[bar.clone()], &o)
            .unwrap()
            .pieces
            .iter()
            .filter(|p| p.family == f)
            .count()
    };
    assert_eq!((count(0.0, 'A'), count(0.0, 'B')), (5, 1));
    assert_eq!((count(90.0, 'A'), count(90.0, 'B')), (1, 5));
    // At 45 degrees both rows run diagonally and both have several slices.
    assert!(count(45.0, 'A') >= 3 && count(45.0, 'B') >= 3);
}

#[test]
fn up_by_two_angles() {
    let o =
        parse_options(r#"{"up_axis": "angles", "up_tilt": 90, "up_azimuth": 0, "grid_angle": 15}"#)
            .unwrap()
            .slicer;
    let b = o.basis();
    assert!((b[2][0] - 1.0).abs() < 1e-12 && b[2][1].abs() < 1e-12 && b[2][2].abs() < 1e-12);
    assert_eq!(o.grid_angle, 15.0);
    let o = parse_options(r#"{"up_axis": "vector", "up_x": 0, "up_y": 0, "up_z": 0}"#);
    assert!(o.is_err());
}

#[test]
fn the_preview_spends_one_sketch_and_one_extrude_per_slice() {
    use laser_slicer::{preview_calls, preview_commands, preview_plates};
    // A torus (R 40, r 12): slices across its hole fall into two parts.
    let (nu, nv) = (48usize, 16usize);
    let mut m = Mesh::default();
    for i in 0..nu {
        let a = std::f64::consts::TAU * i as f64 / nu as f64;
        for j in 0..nv {
            let b = std::f64::consts::TAU * j as f64 / nv as f64;
            let rr = 40.0 + 12.0 * b.cos();
            m.pos.push([rr * a.cos(), rr * a.sin(), 12.0 * b.sin()]);
        }
    }
    let id = |i: usize, j: usize| ((i % nu) * nv + (j % nv)) as u32;
    for i in 0..nu {
        for j in 0..nv {
            m.tri.push([id(i, j), id(i + 1, j), id(i + 1, j + 1)]);
            m.tri.push([id(i, j), id(i + 1, j + 1), id(i, j + 1)]);
        }
    }
    let o = slicer::Options {
        spacing_a: 10.0,
        spacing_b: 10.0,
        ..Default::default()
    };
    let r = slicer::slice(&[m], &o).unwrap();
    let plates = preview_plates(&r, &o, &[], 0.2);
    let slices = r.slices.iter().filter(|s| !s.parts.is_empty()).count();
    assert_eq!(plates.len(), slices, "one plate per slice");
    assert!(
        r.pieces.len() > plates.len(),
        "some slices have several parts"
    );
    let parts: usize = plates.iter().map(|p| p.picks.len()).sum();
    assert_eq!(parts, r.pieces.len(), "one pick per part");
    let cmds = preview_commands(&plates, &["Body"], Some("Laser slices"));
    assert_eq!(cmds.len(), preview_calls(&plates));
    assert!(cmds.iter().all(|(c, _)| *c != "sketch.finish"));
    assert_eq!(
        cmds.iter().filter(|(c, _)| *c == "solid.extrude").count(),
        plates.len()
    );
}

#[test]
fn run_writes_into_clean_folders_inside_the_approved_one() {
    use laser_slicer::{RunOptions, parse_run_options};
    let run = parse_run_options(r#"{"folder": "Vase: v2!/cuts", "write_stl": true, "keep_plates": false}"#).unwrap();
    assert_eq!(
        run,
        RunOptions {
            write_dxf: true,
            folder: "Vase v2/cuts".into(),
            write_stl: true,
            stl_folder: "Vase v2/cuts/stl".into(),
            keep_plates: false
        }
    );
    let run = parse_run_options(r#"{"stl_folder": "..\\print//parts "}"#).unwrap();
    assert_eq!((run.folder.as_str(), run.stl_folder.as_str()), ("laser-slices", "print/parts"));
    assert!(parse_run_options(r#"{"folder": "///"}"#).is_err());
    assert!(parse_run_options(r#"{"stl_folder": ".."}"#).is_err());
}

#[test]
fn run_writes_the_sheets_and_one_closed_stl_per_part() {
    use laser_slicer::{output_files, parse_run_options};
    let params = r#"{"spacing_x": 25, "spacing_y": 25, "write_stl": true, "folder": "ball"}"#;
    let o = parse_options(params).unwrap();
    let run = parse_run_options(params).unwrap();
    let m = [sphere(50.0, 32)];
    let r = slicer::slice(&m, &o.slicer).unwrap();
    let out = output_files(&m, &r, &o, &run).unwrap();
    let names: Vec<&str> = out.files.iter().map(|f| f.0.as_str()).collect();
    for n in ["ball/sheet-01.dxf", "ball/all-sheets.dxf", "ball/assembly.svg", "ball/README.txt"] {
        assert!(names.contains(&n), "{names:?}");
    }
    // One STL per part, named after the part's label, the same labels as on the sheets.
    let stls: Vec<&(String, Vec<u8>)> = out.files.iter().filter(|f| f.0.ends_with(".stl")).collect();
    assert_eq!(stls.len(), r.pieces.len());
    for p in &r.pieces {
        assert!(names.contains(&format!("ball/stl/{}.stl", p.label).as_str()), "{}", p.label);
    }
    // Each is a well-formed binary STL of a closed solid: every edge used once each way, lying
    // flat from z = 0 to the thickness, with a volume of its area times the thickness.
    for (name, b) in stls {
        let n = u32::from_le_bytes(b[80..84].try_into().unwrap()) as usize;
        assert_eq!(b.len(), 84 + 50 * n, "{name}");
        let f = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let mut edges = std::collections::HashMap::new();
        let mut vol = 0.0f64;
        let key = |p: [f32; 3]| p.map(|x| (x * 1e4).round() as i64);
        for t in 0..n {
            let o = 84 + 50 * t + 12;
            let p: Vec<[f32; 3]> = (0..3).map(|k| [f(o + 12 * k), f(o + 12 * k + 4), f(o + 12 * k + 8)]).collect();
            for k in 0..3 {
                assert!(p[k][2].abs() < 1e-4 || (p[k][2] - 3.0).abs() < 1e-4);
                *edges.entry((key(p[k]), key(p[(k + 1) % 3]))).or_insert(0) += 1;
            }
            let (a, b, c) = (p[0].map(f64::from), p[1].map(f64::from), p[2].map(f64::from));
            vol += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
        }
        assert!(edges.iter().all(|(e, c)| *c == 1 && edges.get(&(e.1, e.0)) == Some(&1)), "{name} is not closed");
        let label = name.trim_start_matches("ball/stl/").trim_end_matches(".stl");
        let piece = r.pieces.iter().find(|p| p.label == label).unwrap();
        let area = mp_area(&rings_to_multipolygon(piece.cut.clone()));
        // Slots 0.1 mm wider than cut (no kerf): a little less area than the laser part.
        assert!(vol > 0.0 && (vol / 3.0 - area).abs() < 0.02 * area, "{name}: {vol} vs {area}");
    }
}

#[test]
fn the_plates_go_in_a_new_part_and_the_design_is_active_again_after() {
    use laser_slicer::{preview_calls, preview_commands, preview_plates};
    let o = slicer::Options::default();
    let r = slicer::slice(&[sphere(40.0, 24)], &o).unwrap();
    let plates = preview_plates(&r, &o, &[], 0.2);
    let cmds = preview_commands(&plates, &["Body1"], Some("Laser slices"));
    assert_eq!(cmds.len(), preview_calls(&plates));
    let names: Vec<&str> = cmds.iter().map(|(c, _)| *c).collect();
    let create = names.iter().position(|c| *c == "component.create").unwrap();
    assert!(
        create < names.iter().position(|c| *c == "sketch.create").unwrap(),
        "part first, then plates"
    );
    assert_eq!(cmds[create].1["activate"], true);
    assert_eq!(names[names.len() - 2], "component.activate.parent");
}

fn box_mesh(lo: [f64; 3], hi: [f64; 3]) -> Mesh {
    let mut m = cube(1.0);
    for p in &mut m.pos {
        for a in 0..3 {
            p[a] = lo[a] + p[a] * (hi[a] - lo[a]);
        }
    }
    m
}

/// A C profile, 100 x 80 x 90, open towards +X: a back web and two jaws, as three bodies
/// (the slicer unites their sections). Slices through the jaws fall into two separate areas.
fn c_profile() -> Vec<Mesh> {
    vec![
        box_mesh([-50.0, -40.0, -45.0], [-15.0, 40.0, 45.0]),
        box_mesh([-50.0, -40.0, 20.0], [50.0, 40.0, 45.0]),
        box_mesh([-50.0, -40.0, -45.0], [50.0, 40.0, -20.0]),
    ]
}

fn torus(rr: f64, r: f64) -> Mesh {
    let (nu, nv) = (48usize, 16usize);
    let mut m = Mesh::default();
    for i in 0..nu {
        let a = std::f64::consts::TAU * i as f64 / nu as f64;
        for j in 0..nv {
            let b = std::f64::consts::TAU * j as f64 / nv as f64;
            let q = rr + r * b.cos();
            m.pos.push([q * a.cos(), q * a.sin(), r * b.sin()]);
        }
    }
    let id = |i: usize, j: usize| ((i % nu) * nv + (j % nv)) as u32;
    for i in 0..nu {
        for j in 0..nv {
            m.tri.push([id(i, j), id(i + 1, j), id(i + 1, j + 1)]);
            m.tri.push([id(i, j), id(i + 1, j + 1), id(i, j + 1)]);
        }
    }
    m
}

#[test]
fn a_slice_in_two_areas_is_slotted_area_by_area_and_stays_whole() {
    use laser_slicer::audit;
    let o = slicer::Options {
        spacing_a: 15.0,
        spacing_b: 15.0,
        ..Default::default()
    };
    let r = slicer::slice(&c_profile(), &o).unwrap();
    let au = audit(&r);
    assert!(au.ok(), "{au:#?}\n{:?}", r.warnings);
    // Slices through the jaws (x > -15) are two areas and come out as exactly two parts.
    let jaws = r
        .slices
        .iter()
        .filter(|s| s.family == 'A' && s.pos > -10.0)
        .collect::<Vec<_>>();
    assert!(!jaws.is_empty());
    for s in jaws {
        assert_eq!((s.regions, s.parts.len()), (2, 2), "A{}", s.index + 1);
    }
    assert!(au.engaged >= 40, "{}", au.engaged);
}

#[test]
fn every_style_and_shape_gives_parts_that_can_be_put_together() {
    use laser_slicer::audit;
    let shapes: Vec<(&str, Vec<Mesh>)> = vec![
        ("sphere", vec![sphere(50.0, 32)]),
        ("torus", vec![torus(40.0, 12.0)]),
        ("C", c_profile()),
    ];
    for (name, meshes) in &shapes {
        for mode in [slicer::Mode::Interlocked, slicer::Mode::Radial] {
            for g in [0.0, 30.0, 45.0, 90.0] {
                let o = slicer::Options {
                    mode,
                    spacing_a: 15.0,
                    spacing_b: 15.0,
                    ring_spacing: 15.0,
                    grid_angle: g,
                    ..Default::default()
                };
                let r = slicer::slice(meshes, &o).unwrap();
                let au = audit(&r);
                // Whatever the shape: no two parts share material, every crossing can slide
                // together, and every moving part comes from one side only.
                assert!(
                    au.overlaps.is_empty() && au.blocked.is_empty() && au.cycles.is_empty() && au.wrong_order.is_empty(),
                    "{name} {mode:?} {g}: {au:#?}"
                );
                // The round shapes, and the C on its own axes, keep every part whole.
                if *name != "C" || g == 0.0 || g == 90.0 || mode == slicer::Mode::Radial {
                    assert!(au.splits.is_empty(), "{name} {mode:?} {g}: {:?}", au.splits);
                }
            }
        }
    }
}

#[test]
fn when_a_part_cannot_stay_whole_the_smallest_piece_comes_off_and_it_is_said() {
    use laser_slicer::audit;
    // A diagonal grid through the C: the two rigid C slices interleave at some crossings, so no
    // slot can keep both whole.
    let o = slicer::Options {
        spacing_a: 15.0,
        spacing_b: 15.0,
        grid_angle: 30.0,
        ..Default::default()
    };
    let r = slicer::slice(&c_profile(), &o).unwrap();
    let au = audit(&r);
    assert!(
        au.overlaps.is_empty() && au.blocked.is_empty() && au.cycles.is_empty() && au.wrong_order.is_empty(),
        "{au:#?}"
    );
    assert_eq!(
        au.splits.len(),
        r.warnings.iter().filter(|w| w.contains("came off")).count()
    );
    for w in r.warnings.iter().filter(|w| w.contains("came off")) {
        assert!(w.contains("mm²"), "{w}");
    }
}

#[test]
fn notches_meet_in_the_middle_of_each_shared_segment() {
    // A convex body: every crossing line has one segment, so every notch goes from the middle of
    // it, A from the top and B from the bottom, both ending at the same height, and the usual
    // order (all A, then all B) works: no assembly notes.
    let o = slicer::Options { spacing_a: 20.0, spacing_b: 20.0, ..Default::default() };
    let r = slicer::slice(&[sphere(50.0, 48)], &o).unwrap();
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    let a = r.pieces.iter().find(|p| p.label == "A3").unwrap();
    let b = r.pieces.iter().find(|p| p.label == "B3").unwrap();
    // A3 at x = a.pos, B3 at y = b.pos: along their line, A keeps below, B above, meeting at the
    // middle of the sphere's chord there.
    let ka = vertical_intervals(&a.cut, b.pos);
    let kb = vertical_intervals(&b.cut, a.pos);
    let half = (50.0f64.powi(2) - a.pos.powi(2) - b.pos.powi(2)).sqrt();
    assert!((ka[ka.len() - 1][1] - 0.0).abs() < 0.3, "{ka:?}");
    assert!((kb[0][0] - 0.0).abs() < 0.3, "{kb:?}");
    assert!((ka[0][0] + half).abs() < 1.0 && (kb[kb.len() - 1][1] - half).abs() < 1.0);
}

#[test]
fn separate_areas_on_one_line_are_notched_so_each_sits_between_the_others() {
    // The C profile: A slices through the jaws are two bars, B slices are the whole C. The lower
    // bar sits below the C and the upper one above it, so the order is A (lower bars), then B,
    // then the upper bars; the notes say so and the audit checks that order.
    let o = slicer::Options { spacing_a: 15.0, spacing_b: 15.0, ..Default::default() };
    let r = slicer::slice(&c_profile(), &o).unwrap();
    let au = laser_slicer::audit(&r);
    assert!(au.ok(), "{au:#?}");
    let note = r.notes.iter().find(|n| n.contains("in this order")).expect("an order");
    let list: Vec<&str> = note.rsplit(':').next().unwrap().split(',').map(|x| x.trim()).collect();
    let first_b = list.iter().position(|l| l.starts_with('B')).unwrap();
    assert!(list[first_b..].iter().any(|l| l.starts_with('A')), "{list:?}");
}

#[test]
fn sheets_default_to_a3_take_any_a_size_or_a_custom_one_or_none() {
    use laser_slicer::{output_files, parse_run_options};
    let size = |j: &str| {
        let o = parse_options(j).unwrap();
        (o.sheet_width, o.sheet_height)
    };
    assert_eq!(size("{}"), (420.0, 297.0));
    assert_eq!(size(r#"{"sheet_size": "A0"}"#), (1189.0, 841.0));
    assert_eq!(size(r#"{"sheet_size": "A10"}"#), (37.0, 26.0));
    assert_eq!(size(r#"{"sheet_size": "custom", "sheet_width": 600, "sheet_height": 400}"#), (600.0, 400.0));
    // Custom sizes count only when Custom is chosen.
    assert_eq!(size(r#"{"sheet_size": "A4", "sheet_width": 600}"#), (297.0, 210.0));
    assert!(parse_options(r#"{"sheet_size": "B5"}"#).is_err());

    // Smaller sheets, more of them; every part on a sheet, inside its margin.
    let m = [sphere(50.0, 32)];
    let count = |j: &str| {
        let o = parse_options(j).unwrap();
        let r = slicer::slice(&m, &o.slicer).unwrap();
        let out = output_files(&m, &r, &o, &parse_run_options(j).unwrap()).unwrap();
        (out.sheets, out.files.iter().map(|f| f.0.clone()).collect::<Vec<_>>())
    };
    let (a3, _) = count(r#"{"spacing_x": 20, "spacing_y": 20}"#);
    let (a5, _) = count(r#"{"spacing_x": 20, "spacing_y": 20, "sheet_size": "A5"}"#);
    assert!(a5 > a3 && a3 >= 1, "{a3} {a5}");

    // No layout: one DXF per part, named after it, and no sheet files.
    let (n, files) = count(r#"{"spacing_x": 20, "spacing_y": 20, "layout_sheets": false}"#);
    assert_eq!(n, 0);
    assert!(files.contains(&"laser-slices/A1.dxf".to_string()) && !files.iter().any(|f| f.contains("sheet")));
}
