//! Shelf packing of parts onto sheets, by bounding box. Parts may turn 90 degrees.

use crate::geom::{P2, bbox2};
use crate::slicer::Piece;

#[derive(Clone, Debug)]
pub struct Sheet {
    pub width: f64,
    pub height: f64,
    pub pieces: Vec<Piece>,
    pub oversize: bool,
}

struct Shelf {
    y: f64,
    h: f64,
    x: f64,
}

fn transform(p: &Piece, f: impl Fn(P2) -> P2) -> Piece {
    Piece {
        label: p.label.clone(),
        family: p.family,
        pos: p.pos,
        frame: p.frame,
        cut: p
            .cut
            .iter()
            .map(|r| r.iter().map(|&q| f(q)).collect())
            .collect(),
        engrave: p
            .engrave
            .iter()
            .map(|r| r.iter().map(|&q| f(q)).collect())
            .collect(),
    }
}

/// Move a part so its box starts at the origin, turned a quarter if `turn`.
fn at_origin(p: &Piece, turn: bool) -> (Piece, f64, f64) {
    let q = if turn {
        transform(p, |a| [-a[1], a[0]])
    } else {
        p.clone()
    };
    let (lo, hi) = bbox2(&q.cut);
    (
        transform(&q, |a| [a[0] - lo[0], a[1] - lo[1]]),
        hi[0] - lo[0],
        hi[1] - lo[1],
    )
}

pub fn nest(
    pieces: &[Piece],
    sheet_w: f64,
    sheet_h: f64,
    margin: f64,
    gap: f64,
    warnings: &mut Vec<String>,
) -> Vec<Sheet> {
    let (uw, uh) = (sheet_w - 2.0 * margin, sheet_h - 2.0 * margin);
    // Lay each part on its long side if that fits, else stand it up.
    let mut items: Vec<(Piece, f64, f64)> = pieces
        .iter()
        .map(|p| {
            let (a, w, h) = at_origin(p, false);
            let lying = w >= h;
            let fits = |w: f64, h: f64| w <= uw && h <= uh;
            if (lying && fits(w, h)) || (!fits(h, w) && fits(w, h)) {
                (a, w, h)
            } else if fits(h, w) {
                at_origin(p, true)
            } else if lying {
                (a, w, h)
            } else {
                at_origin(p, true)
            }
        })
        .collect();
    items.sort_by(|a, b| b.2.total_cmp(&a.2).then(b.1.total_cmp(&a.1)));

    let mut sheets: Vec<(Sheet, Vec<Shelf>)> = Vec::new();
    for (piece, w, h) in items {
        if w > uw || h > uh {
            warnings.push(format!(
                "{} ({:.0} x {:.0} mm) is larger than the sheet; it was put on a sheet of its own size",
                piece.label, w, h
            ));
            let moved = transform(&piece, |a| [a[0] + margin, a[1] + margin]);
            sheets.push((
                Sheet {
                    width: w + 2.0 * margin,
                    height: h + 2.0 * margin,
                    pieces: vec![moved],
                    oversize: true,
                },
                vec![],
            ));
            continue;
        }
        let mut placed = false;
        'outer: for (sheet, shelves) in sheets.iter_mut().filter(|(s, _)| !s.oversize) {
            for shelf in shelves.iter_mut() {
                if h <= shelf.h && shelf.x + w <= uw {
                    let (ox, oy) = (margin + shelf.x, margin + shelf.y);
                    sheet
                        .pieces
                        .push(transform(&piece, |a| [a[0] + ox, a[1] + oy]));
                    shelf.x += w + gap;
                    placed = true;
                    break 'outer;
                }
            }
            let used = shelves.last().map(|s| s.y + s.h + gap).unwrap_or(0.0);
            if used + h <= uh {
                let (ox, oy) = (margin, margin + used);
                sheet
                    .pieces
                    .push(transform(&piece, |a| [a[0] + ox, a[1] + oy]));
                shelves.push(Shelf {
                    y: used,
                    h,
                    x: w + gap,
                });
                placed = true;
                break;
            }
        }
        if !placed {
            let moved = transform(&piece, |a| [a[0] + margin, a[1] + margin]);
            sheets.push((
                Sheet {
                    width: sheet_w,
                    height: sheet_h,
                    pieces: vec![moved],
                    oversize: false,
                },
                vec![Shelf {
                    y: 0.0,
                    h,
                    x: w + gap,
                }],
            ));
        }
    }
    sheets.into_iter().map(|(s, _)| s).collect()
}

/// No layout: each part on a "sheet" of its own, just its size plus the margin, as it lies
/// (turned to lie on its long side).
pub fn one_per_part(pieces: &[Piece], margin: f64) -> Vec<Sheet> {
    pieces
        .iter()
        .map(|p| {
            let (a, w, h) = at_origin(p, false);
            let (a, w, h) = if h > w { at_origin(p, true) } else { (a, w, h) };
            Sheet {
                width: w + 2.0 * margin,
                height: h + 2.0 * margin,
                pieces: vec![transform(&a, |q| [q[0] + margin, q[1] + margin])],
                oversize: false,
            }
        })
        .collect()
}
