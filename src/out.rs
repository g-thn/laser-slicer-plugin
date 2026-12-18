//! Output writers: DXF (R12, read by LightBurn, RDWorks, Inkscape, LaserGRBL and CAD tools),
//! a stored zip, and an SVG assembly guide.

use crate::geom::P2;
use crate::nest::Sheet;
use crate::slicer::{self, Mode};
use std::fmt::Write;

pub const LAYER_CUT: &str = "CUT";
pub const LAYER_ENGRAVE: &str = "ENGRAVE";
pub const LAYER_SHEET: &str = "SHEET_OUTLINE_NO_CUT";

pub struct Dxf {
    body: String,
    lo: P2,
    hi: P2,
}

impl Dxf {
    pub fn new() -> Self {
        Dxf {
            body: String::new(),
            lo: [f64::INFINITY; 2],
            hi: [f64::NEG_INFINITY; 2],
        }
    }

    pub fn polyline(&mut self, layer: &str, pts: &[P2], closed: bool) {
        if pts.len() < 2 {
            return;
        }
        let b = &mut self.body;
        let _ = write!(
            b,
            "0\nPOLYLINE\n8\n{layer}\n66\n1\n70\n{}\n10\n0.0\n20\n0.0\n30\n0.0\n",
            if closed { 1 } else { 0 }
        );
        for p in pts {
            let _ = write!(
                b,
                "0\nVERTEX\n8\n{layer}\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n",
                p[0], p[1]
            );
            for a in 0..2 {
                self.lo[a] = self.lo[a].min(p[a]);
                self.hi[a] = self.hi[a].max(p[a]);
            }
        }
        let _ = write!(b, "0\nSEQEND\n8\n{layer}\n");
    }

    pub fn sheet(&mut self, s: &Sheet, off: P2, outline: bool) {
        let sh = |p: &P2| [p[0] + off[0], p[1] + off[1]];
        for piece in &s.pieces {
            for r in &piece.cut {
                self.polyline(LAYER_CUT, &r.iter().map(sh).collect::<Vec<_>>(), true);
            }
            for r in &piece.engrave {
                self.polyline(LAYER_ENGRAVE, &r.iter().map(sh).collect::<Vec<_>>(), false);
            }
        }
        if outline {
            let r = [
                [0.0, 0.0],
                [s.width, 0.0],
                [s.width, s.height],
                [0.0, s.height],
            ];
            self.polyline(LAYER_SHEET, &r.iter().map(sh).collect::<Vec<_>>(), true);
        }
    }

    pub fn finish(self) -> Vec<u8> {
        let (lo, hi) = if self.lo[0].is_finite() {
            (self.lo, self.hi)
        } else {
            ([0.0; 2], [0.0; 2])
        };
        let mut s = String::with_capacity(self.body.len() + 1024);
        // $INSUNITS 4 = millimetres.
        let _ = write!(
            s,
            "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n9\n$MEASUREMENT\n70\n1\n\
             9\n$EXTMIN\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n9\n$EXTMAX\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n0\nENDSEC\n",
            lo[0], lo[1], hi[0], hi[1]
        );
        s.push_str("0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n3\n");
        for (name, color) in [(LAYER_CUT, 1), (LAYER_ENGRAVE, 5), (LAYER_SHEET, 8)] {
            let _ = write!(
                s,
                "0\nLAYER\n2\n{name}\n70\n0\n62\n{color}\n6\nCONTINUOUS\n"
            );
        }
        s.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
        s.push_str(&self.body);
        s.push_str("0\nENDSEC\n0\nEOF\n");
        s.into_bytes()
    }
}

/// All sheets side by side in one drawing, 20 mm apart.
pub fn dxf_all(sheets: &[Sheet], outline: bool) -> Vec<u8> {
    let mut d = Dxf::new();
    let mut x = 0.0;
    for s in sheets {
        d.sheet(s, [x, 0.0], outline);
        x += s.width + 20.0;
    }
    d.finish()
}

pub fn dxf_sheet(s: &Sheet, outline: bool) -> Vec<u8> {
    let mut d = Dxf::new();
    d.sheet(s, [0.0, 0.0], outline);
    d.finish()
}

// ---- zip (stored) ----

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        table[i as usize] = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

pub fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    // 2026-01-01 00:00, DOS format.
    let (time, date): (u16, u16) = (0, ((2026 - 1980) << 9) | (1 << 5) | 1);
    for (name, data) in files {
        let crc = crc32(data);
        let off = out.len() as u32;
        let n = name.as_bytes();
        let le16 = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_le_bytes());
        let le32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
        le32(&mut out, 0x0403_4b50);
        le16(&mut out, 20);
        le16(&mut out, 0x0800); // UTF-8 names
        le16(&mut out, 0); // stored
        le16(&mut out, time);
        le16(&mut out, date);
        le32(&mut out, crc);
        le32(&mut out, data.len() as u32);
        le32(&mut out, data.len() as u32);
        le16(&mut out, n.len() as u16);
        le16(&mut out, 0);
        out.extend_from_slice(n);
        out.extend_from_slice(data);

        le32(&mut central, 0x0201_4b50);
        le16(&mut central, 20);
        le16(&mut central, 20);
        le16(&mut central, 0x0800);
        le16(&mut central, 0);
        le16(&mut central, time);
        le16(&mut central, date);
        le32(&mut central, crc);
        le32(&mut central, data.len() as u32);
        le32(&mut central, data.len() as u32);
        le16(&mut central, n.len() as u16);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le32(&mut central, 0);
        le32(&mut central, off);
        central.extend_from_slice(n);
    }
    let cd_off = out.len() as u32;
    let cd_len = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

// ---- assembly guide ----

/// A top view showing where every slice goes (interlocked), or the layers in order (stacked).
pub fn guide_svg(r: &slicer::Result, mode: Mode) -> String {
    let (lo, hi) = r.bbox;
    let size = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1.0);
    let fs = size / 22.0;
    let pad = fs * 3.0;
    let (w, h) = (hi[0] - lo[0] + 2.0 * pad, hi[1] - lo[1] + 2.0 * pad);
    // Plan view: x right, y up (SVG y goes down).
    let px = |x: f64| x - lo[0] + pad;
    let py = |y: f64| hi[1] - y + pad;
    let mut s = String::new();
    let _ = write!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w:.1} {:.1}\" width=\"800\" height=\"{:.0}\" font-family=\"sans-serif\">\n\
         <rect width=\"100%\" height=\"100%\" fill=\"white\"/>\n",
        h + fs * 3.0,
        800.0 * (h + fs * 3.0) / w
    );
    match mode {
        Mode::Interlocked => {
            let msg = if r.movers == 'B' {
                "Top view: A (red) stand first, B (blue) go in"
            } else {
                "Top view: B (blue) stand first, A (red) drop on"
            };
            let _ = write!(
                s,
                "<text x=\"{pad}\" y=\"{:.1}\" font-size=\"{fs:.1}\">{msg}</text>\n",
                h + fs * 1.5
            );
            for sl in &r.slices {
                let (col, x1, y1, x2, y2) = if sl.family == 'A' {
                    (
                        "#d33",
                        px(sl.pos),
                        py(sl.extent[0]),
                        px(sl.pos),
                        py(sl.extent[1]),
                    )
                } else {
                    (
                        "#36c",
                        px(sl.extent[0]),
                        py(sl.pos),
                        px(sl.extent[1]),
                        py(sl.pos),
                    )
                };
                let _ = write!(
                    s,
                    "<line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{col}\" stroke-width=\"{:.2}\"/>\n",
                    fs * 0.35
                );
                // Labels in one row along the top (A) and one column down the left (B).
                let (tx, ty, anchor) = if sl.family == 'A' {
                    (x1, py(hi[1]) - fs * 0.6, "middle")
                } else {
                    (px(lo[0]) - fs * 0.4, y1 + fs * 0.35, "end")
                };
                let _ = write!(
                    s,
                    "<text x=\"{tx:.2}\" y=\"{ty:.2}\" font-size=\"{fs:.1}\" text-anchor=\"{anchor}\" fill=\"{col}\">{}{}</text>\n",
                    sl.family,
                    sl.index + 1
                );
            }
        }
        Mode::Radial => {
            let _ = write!(
                s,
                "<text x=\"{pad}\" y=\"{:.1}\" font-size=\"{fs:.1}\">Top view: rings H (blue, H1 lowest), fins R (red)</text>\n",
                h + fs * 1.5
            );
            for rings in &r.layer_rings {
                let mut d = String::new();
                for ring in rings {
                    for (i, p) in ring.iter().enumerate() {
                        let _ = write!(
                            d,
                            "{}{:.2},{:.2} ",
                            if i == 0 { "M" } else { "L" },
                            px(p[0]),
                            py(p[1])
                        );
                    }
                    d.push_str("Z ");
                }
                let _ = write!(
                    s,
                    "<path d=\"{d}\" fill=\"none\" stroke=\"#36c\" stroke-width=\"{:.2}\" stroke-opacity=\"0.5\"/>\n",
                    fs * 0.08
                );
            }
            let c = r.axis;
            for sl in r.slices.iter().filter(|sl| sl.family == 'R') {
                let a = sl.pos.to_radians();
                let (d0, d1) = (sl.extent[0], sl.extent[1]);
                let (x1, y1) = (px(c[0] + d0 * a.cos()), py(c[1] + d0 * a.sin()));
                let (x2, y2) = (px(c[0] + d1 * a.cos()), py(c[1] + d1 * a.sin()));
                let (tx, ty) = (
                    px(c[0] + (d1 + fs * 1.2) * a.cos()),
                    py(c[1] + (d1 + fs * 1.2) * a.sin()) + fs * 0.35,
                );
                let _ = write!(
                    s,
                    "<line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"#d33\" stroke-width=\"{:.2}\"/>\n\
                     <text x=\"{tx:.2}\" y=\"{ty:.2}\" font-size=\"{fs:.1}\" text-anchor=\"middle\" fill=\"#d33\">R{}</text>\n",
                    fs * 0.35,
                    sl.index + 1
                );
            }
            let _ = write!(
                s,
                "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"none\" stroke=\"#999\" stroke-dasharray=\"{:.2}\" stroke-width=\"{:.2}\"/>\n",
                px(c[0]),
                py(c[1]),
                r.hub_radius,
                fs * 0.3,
                fs * 0.08
            );
        }
        Mode::Stacked => {
            let _ = write!(
                s,
                "<text x=\"{pad}\" y=\"{:.1}\" font-size=\"{fs:.1}\">Top view: L1 (lightest) at the bottom</text>\n",
                h + fs * 1.5
            );
            let n = r.layer_rings.len().max(1);
            for (k, rings) in r.layer_rings.iter().enumerate() {
                let shade = 230 - (k * 180 / n) as u32;
                let mut d = String::new();
                for ring in rings {
                    for (i, p) in ring.iter().enumerate() {
                        let _ = write!(
                            d,
                            "{}{:.2},{:.2} ",
                            if i == 0 { "M" } else { "L" },
                            px(p[0]),
                            py(p[1])
                        );
                    }
                    d.push_str("Z ");
                }
                let _ = write!(
                    s,
                    "<path d=\"{d}\" fill=\"rgb({shade},{shade},{shade})\" fill-opacity=\"0.35\" fill-rule=\"evenodd\" stroke=\"#333\" stroke-width=\"0.2\"/>\n"
                );
            }
        }
    }
    s.push_str("</svg>\n");
    s
}

pub fn readme(
    r: &slicer::Result,
    o: &slicer::Options,
    sheets: &[Sheet],
    sheet_files: &[String],
) -> String {
    let mut s = String::new();
    let (lo, hi) = r.bbox;
    let _ = writeln!(
        s,
        "LASER SLICER - assembly notes\n=============================\n"
    );
    let _ = writeln!(
        s,
        "Model size (after scale {}): {:.1} x {:.1} x {:.1} mm (X x Y x up)",
        o.scale,
        hi[0] - lo[0],
        hi[1] - lo[1],
        hi[2] - lo[2]
    );
    let up = o.basis()[2];
    let _ = writeln!(
        s,
        "Up direction: ({:.3}, {:.3}, {:.3}), grid turned {} degrees about it",
        up[0], up[1], up[2], o.grid_angle
    );
    if o.grid_angle != 0.0 || o.up_vector.is_some() {
        let _ = writeln!(
            s,
            "(assembly.svg is drawn looking down the up direction, turned with the grid)"
        );
    }
    let _ = writeln!(
        s,
        "Material thickness: {} mm, slot width drawn: {:.3} mm (thickness + clearance {} - kerf {})",
        o.thickness,
        o.thickness + o.clearance - o.kerf,
        o.clearance,
        o.kerf
    );
    // Without a sheet layout, each part has a DXF of its own, named after it.
    let laid_out = sheet_files.first().is_none_or(|f| f.starts_with("sheet-"));
    if laid_out {
        let _ = writeln!(s, "Parts: {}   Sheets: {}\n", r.pieces.len(), sheets.len());
    } else {
        let _ = writeln!(s, "Parts: {}   One DXF per part, not laid out on sheets\n", r.pieces.len());
    }
    let _ = writeln!(
        s,
        "DXF layers: {LAYER_CUT} (red, cut through), {LAYER_ENGRAVE} (blue, engrave or score), {LAYER_SHEET} (grey, do not cut).\n"
    );
    match o.mode {
        Mode::Interlocked => {
            let _ = writeln!(s, "HOW TO ASSEMBLE (interlocked)");
            let _ = writeln!(
                s,
                "  * A parts are slices across X (drawn with Y to the right, up = up)."
            );
            let _ = writeln!(
                s,
                "  * B parts are slices across Y (drawn with X to the right, up = up)."
            );
            let _ = writeln!(s, "  * Engraved text is upright when the part is upright.");
            let _ = writeln!(s, "  * Where two parts cross, each is notched halfway: A parts from the top, B parts from the");
            let _ = writeln!(s, "    bottom (a few are turned over, to keep a part whole or to fit between separate pieces).");
            let _ = writeln!(s, "  * Stand the A parts in a row, A1, A2, ...; then lower each B part on from above.");
            let _ = writeln!(s, "    If ASSEMBLY NOTES gives an order, follow it instead: every part is still lowered from above.");
            let _ = writeln!(
                s,
                "  * Next to each slot the partner part's name is engraved."
            );
            let _ = writeln!(
                s,
                "  * assembly.svg shows where each slice goes, seen from above.\n"
            );
        }
        Mode::Radial => {
            let _ = writeln!(s, "HOW TO ASSEMBLE (radial)");
            let _ = writeln!(
                s,
                "  * R parts are fins fanned around the vertical axis. A fin's slotted edge faces the axis."
            );
            let _ = writeln!(
                s,
                "  * H parts are horizontal rings, H1 the lowest. Their slots open at the outer rim."
            );
            let _ = writeln!(
                s,
                "  * Hold the rings at their heights (a jig, spacers or a helper), then slide each fin in"
            );
            let _ = writeln!(
                s,
                "    from outside towards the axis: its slots open on its inner edge and take the rings."
            );
            let _ = writeln!(s, "    If ASSEMBLY NOTES gives an order, follow it: every part still goes in from outside.");
            let _ = writeln!(
                s,
                "  * Next to each slot the partner part's name is engraved."
            );
            let _ = writeln!(
                s,
                "  * Fins start {:.1} mm from the axis, so neighbouring fins never touch.",
                r.hub_radius
            );
            let _ = writeln!(
                s,
                "  * assembly.svg shows the fin directions and the ring outlines, seen from above.\n"
            );
        }
        Mode::Stacked => {
            let _ = writeln!(s, "HOW TO ASSEMBLE (stacked)");
            let _ = writeln!(s, "  * Glue the layers in order, L1 at the bottom.");
            let _ = writeln!(
                s,
                "  * Where the next layer is smaller, its outline is engraved on this one to show where it sits."
            );
            let _ = writeln!(
                s,
                "    Where it is larger, line it up by the dowels or by eye against the guide view."
            );
            if o.dowel_diameter > 0.0 {
                let _ = writeln!(
                    s,
                    "  * Push {} mm dowels through the holes to keep the layers aligned.",
                    o.dowel_diameter
                );
            }
            let _ = writeln!(s);
        }
    }
    let _ = writeln!(s, "SLICES");
    for sl in &r.slices {
        let unit = if sl.family == 'R' { "deg" } else { "mm" };
        let _ = writeln!(
            s,
            "  {}{:<4} at {:8.2} {unit:<3}  parts: {}",
            sl.family,
            sl.index + 1,
            sl.pos,
            sl.parts.join(", ")
        );
    }
    let _ = writeln!(s, "{}", if laid_out { "\nSHEETS" } else { "\nPART FILES" });
    for (i, sh) in sheets.iter().enumerate() {
        let names: Vec<&str> = sh.pieces.iter().map(|p| p.label.as_str()).collect();
        let _ = writeln!(
            s,
            "  {}  {:.0} x {:.0} mm{}: {}",
            sheet_files.get(i).map(|s| s.as_str()).unwrap_or("-"),
            sh.width,
            sh.height,
            if sh.oversize { " (OVERSIZE)" } else { "" },
            names.join(", ")
        );
    }
    if !r.notes.is_empty() {
        let _ = writeln!(s, "\nASSEMBLY NOTES");
        for n in &r.notes {
            let _ = writeln!(s, "  - {n}");
        }
    }
    if !r.warnings.is_empty() {
        let _ = writeln!(s, "\nWARNINGS");
        for w in &r.warnings {
            let _ = writeln!(s, "  - {w}");
        }
    }
    s
}
