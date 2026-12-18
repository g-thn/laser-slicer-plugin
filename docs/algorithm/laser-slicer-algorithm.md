# Laser Slicer for SolidCraft: the algorithm, step by step

This document explains how the Laser Slicer plugin turns a solid body into flat parts for a laser
cutter. It covers three construction styles: **interlocked** slices (egg-crate), **stacked** layers
and **radial** fins with rings.

Every figure was drawn from the plugin's own engine output, not sketched by hand. The engine ran
on three test models: a Ø120 mm sphere, a torus, and a "table" (a slab with two round legs and a
dome on top). The numbers quoted in the text are the ones the engine produced. Where a step refers
to code, the function and file are named so you can follow along in `src/`.

## Contents

1. [Overview](#1-overview)
2. [Reading the body](#2-reading-the-body)
3. [The slicing frame](#3-the-slicing-frame)
4. [Cutting a mesh with a plane](#4-cutting-a-mesh-with-a-plane)
5. [From loops to regions](#5-from-loops-to-regions)
6. [Where the slices go](#6-where-the-slices-go)
7. [Interlocked slices](#7-interlocked-slices)
8. [Slot width and kerf](#8-slot-width-and-kerf)
9. [Radial fins and rings](#9-radial-fins-and-rings)
10. [Stacked layers](#10-stacked-layers)
11. [Cleaning the parts](#11-cleaning-the-parts)
12. [Labels](#12-labels)
13. [Nesting on sheets](#13-nesting-on-sheets)
14. [Writing the files](#14-writing-the-files)
15. [The 3D preview](#15-the-3d-preview)
16. [Performance and limits](#16-performance-and-limits)
17. [Appendix: source map and tests](#17-appendix-source-map-and-tests)

### Notation

| Symbol | Meaning | Default |
|---|---|---|
| t | material thickness | 3 mm |
| c | slot clearance (fit) | 0.05 mm |
| k | laser kerf (width of the burnt line) | 0.10 mm |
| w | drawn slot width, w = t + c − k | 2.95 mm |
| s | spacing between slices of one family | 20 mm |
| n | number of slices, or of radial fins | |
| e1, e2, e3 | the slicing frame; e3 points up | world X, Y, Z |
| g | grid rotation about e3 | 0° |
| z_s, r_s | notch bottom h: split height (interlocked), split radius (radial) | |

All lengths are in millimetres.

---

## 1. Overview

![Figure 1](figures/fig01_pipeline.svg)

The work splits into a shared core and three consumers, all in one plugin (one command, one
dialog):

- **Core (steps 1–6).** Read the body as a triangle mesh, turn it into the slicing frame, cut it
  with planes, turn the cut loops into regions, cut slots where parts cross, clean the parts up and
  label them. The result is a list of flat parts. Each part has closed outlines to **cut**,
  polylines to **engrave**, and the 3D plane it came from.
- **DXF.** Pack the parts onto sheets and write DXF files (§13–14).
- **STL.** Write each part as a flat solid for a 3D printer (§14).
- **Preview.** Rebuild each part as a plate of thickness t in the design, where it stands when
  assembled (§15).

Run writes the files itself, with SolidCraft's `files.write-file`, into the folder the user
approved at install. SolidCraft publishes them only if the whole run succeeds.

---

## 2. Reading the body

The plugin asks SolidCraft for two things through read-only commands:

1. **`document.inspect`** with `measure: true` lists the bodies with their name, visibility,
   bounding box and surface area. With no bodies named, every shown body is sliced, or all of them
   if none is shown.
2. **`model.mesh`** returns each body as a triangle mesh: `positions` (x, y, z in mm, in the body's
   component frame) and `triangles` (index triples), welded so neighbouring triangles share
   vertices. That sharing is what step 4 relies on.

### Choosing the mesh tolerance up front

SolidCraft refuses a mesh over 8192 vertices or 1 MiB of JSON. Any refused command fails the
whole plugin run, so the plugin can't try a fine mesh and retry with a coarser one. It has to guess
right the first time (`safe_tolerance` in `lib.rs`).

The guess uses the chord error of a tessellated curve. With tolerance τ on a surface of curvature
radius r, triangle edges are about √(8rτ) long, so a surface of area A needs roughly

$$N \approx \frac{A}{0.86 \cdot 8 r \tau}$$

vertices. Taking r as a quarter of the bounding-box diagonal d, and aiming at N = 4000 (half the
limit, as a margin), gives

$$\tau = \min\!\left(\max\!\left(\tau_\text{asked},\ \frac{A}{0.86 \cdot 8 \cdot (d/4) \cdot 4000}\right),\ \max(d/100,\ \tau_\text{asked})\right)$$

For the Ø120 sphere this leaves the default 0.05 mm alone. A Ø1000 sphere would be meshed at about
0.26 mm.

---

## 3. The slicing frame

![Figure 2](figures/fig02_frame.svg)

All slicing happens in a frame (e1, e2, e3) where **e3 is "up"** for the assembled sculpture.
Interlocked A slices are spaced along e1 and B slices along e2. Stacked layers and radial rings
are cut across e3, and radial fins turn around it (`Options::basis` in `slicer.rs`).

**Up direction.** It is set in one of three ways:

- **A preset.** Z, Y or X. These keep the cyclic frames (X, Y, Z), (Z, X, Y) and (Y, Z, X), so
  that, for example, "X up" spaces A slices along Y.
- **Two angles.** A tilt τ away from +Z, towards a direction α measured from +X in the XY plane:

  $$e_3 = (\sin\tau\cos\alpha,\ \sin\tau\sin\alpha,\ \cos\tau)$$

- **A vector.** Any direction, normalised.

**Completing the frame.** For a free direction u = e3, the reference axis r is the world axis
least aligned with u (smallest |r·u|). Then

$$e_1 = \frac{r - (r\cdot u)\,u}{\lVert r - (r\cdot u)\,u\rVert}, \qquad e_2 = e_3 \times e_1$$

**Grid rotation** g turns e1 and e2 about e3:
e1′ = cos g·e1 + sin g·e2 and e2′ = −sin g·e1 + cos g·e2.

The mesh is then mapped once, p′ = (e1·p, e2·p, e3·p), and scaled. From here on, "x, y, z" means
coordinates in this frame, and "up" is +z. The frame is orthonormal and right-handed, so mapping
back is the transpose (used by the preview, §15).

---

## 4. Cutting a mesh with a plane

![Figure 3](figures/fig03_triangle_plane.svg)

Every slice is a plane, coordinate[axis] = c. Its section is computed in one pass over the
triangles (`section` in `geom.rs`):

1. **Classify vertices.** A vertex is "above" if p[axis] − c ≥ 0, else "below". Counting a vertex
   that lies exactly on the plane as above means every crossing happens strictly inside an edge.
   That removes all the special cases of vertex-on-plane.
2. **One segment per straddling triangle.** A triangle with vertices on both sides has exactly two
   edges whose ends differ in side. The crossing point on edge (i, j) is the linear interpolation
   at c, projected to the plane's 2D coordinates (u, v).
3. **Name each point by its edge.** The point is keyed by the sorted vertex pair (i, j), not by its
   coordinates. The two triangles sharing an edge compute the same key, so segments meet exactly,
   with no distance tolerance to tune.
4. **Chain into loops.** Build an adjacency map from each key to its neighbours, then walk
   unvisited keys until the walk returns. On a closed (watertight) mesh every key has exactly two
   neighbours, so every walk closes. Loops with fewer than 3 points or near-zero area are dropped.

**Plane lying on a face.** A plane exactly through a flat face, such as the top of a box, is
ambiguous: "above" would include the whole face. When any vertex is within 10⁻⁷ mm of the plane,
the section is taken at c + 10⁻⁵ and at c − 10⁻⁵, and the one with more area is kept.

The cost is linear in the number of triangles. The 5120-triangle sphere is sectioned in well under
a millisecond per plane.

---

## 5. From loops to regions

![Figure 4](figures/fig04_evenodd.svg)

Loops carry no inside/outside information, so they are nested by the **even-odd rule**
(`rings_to_multipolygon` in `geom.rs`):

1. Sort loops by absolute area, largest first.
2. For each loop, take a probe point: the midpoint of its first edge. It lies on that loop, so it
   is never on another loop.
3. The loop's **parent** is the smallest earlier (larger) loop containing the probe, found with a
   ray-crossing point-in-polygon test. Its **depth** is the parent's depth + 1.
4. Even depth makes a loop an **outline**. Odd depth makes it a **hole** of its parent.

The torus cut through its middle gives an outer loop at depth 0 and an inner loop at depth 1: a
ring. The result goes once through the boolean engine (the `geo` crate, `union` with nothing) to fix
orientation and touching loops.

**Several bodies.** Each body is sectioned on its own and the regions are united. Even-odd across
overlapping bodies would wrongly turn their overlap into a hole.

---

## 6. Where the slices go

![Figure 5](figures/fig05_positions.svg)

For a family spaced s apart across a span [lo, hi] of length L (`positions` in `slicer.rs`):

$$n = \max\!\left(1,\ \left\lfloor \frac{L}{s} \right\rfloor\right), \qquad x_i = lo + \frac{L - (n-1)s}{2} + i\,s, \quad i = 0,\dots,n-1$$

The set is centred, so both margins are equal. On the Ø120 sphere with s = 20: n = 6, and
x = −50, −30, …, 50 (margins of 10 mm).

**Caps.** At most 150 slices per family. Beyond that, s is widened to L/150 and a warning is given.
For stacked layers, more than 600 is refused, with a request for thicker material or a smaller
scale.

---

## 7. Interlocked slices

**A slices** are the planes x = x_i, drawn as (u, v) = (y, z). **B slices** are y = y_j, drawn as
(x, z). A_i and B_j meet along the vertical line {x = x_i, y = y_j}.

The full reasoning, with its own figures, is in the companion note
[`notching-algorithm.md`](../notching/notching-algorithm.md). This section summarises it.

### 7.1 Where both have material

![Figure 6](figures/fig06_crossing.svg)

For each pair (i, j) (`plan_line` in `slicer.rs`):

1. **Intervals along the crossing line.** In A_i, the line is u = y_j. Walking all loop edges,
   every edge that straddles the line gives a crossing height. Sorted, they pair up into the
   intervals where A_i has material (`line_intervals`). The same is done in B_j with u = x_i.
   This is done separately for each separate area of the slice.
2. **Segments.** For every A area and every B area, the two interval lists are intersected. Each
   piece is a shared **segment** owned by one A area and one B area. Both planes contain the line,
   so both read the body along it: in exact arithmetic the two lists are the same.
3. **Notch bottom.** By default, each segment's notch bottom h is its middle: the classic
   half-lap, computed once and used for both parts.

In Figure 6, A2 and B3 share one segment along their crossing, so z_s is its middle.

### 7.2 Cutting the notches

![Figure 7](figures/fig07_slots.svg)

Two strips of width w (§8) are cut, centred on the crossing line:

- **A_i** loses the strip from h **up** past the segment's top, so its notch opens upward.
- **B_j** loses the strip from below the segment's bottom **up** to h, so its notch opens downward.

Each strip runs past its segment's end to halfway to the next material along the line. That
clears a sloping edge without biting into the next segment.

**Why the rule is about rigid parts.** Parts only slide along their crossing line. While B goes
down, each of its points passes every height above its final place. So, between two rigid
parts, everything one keeps on their line must lie on one side of everything the other keeps.
With one segment, the half-lap gives exactly that.

### 7.3 Several segments on one line

A concave body can give a line several segments (a line through both jaws of a C). Notched
"A low, B high" on each, a one-piece A and a one-piece B would interleave and jam. Three
measures, tried in order:

1. **Turn segments over.** On some segments, B keeps the lower half and A the upper.
   Combinations are tried with the fewest turns first. The first combination where every pair
   of areas on the line has one wholly below the other is kept. This works whenever one slice
   has separate areas on the line (Figure 17).
2. **One height for the line.** If no combination works (both parts one piece on every segment),
   the line gets a single H. A keeps everything below H and B everything above. A piece freed by
   that comes off, and a warning names it.
3. **Keep parts whole.** Before a notch is cut, its effect is checked after the 0.4 mm clean-up
   of §11.1, so a neck thinner than 0.8 mm counts as broken. If the middle breaks a part, h moves
   along the segment (both notches together), then the segment is turned over. A quick screen
   skips the exact check when a cut grown by 0.8 mm breaks nothing.

![Figure 17](figures/fig17_concave.svg)

### 7.4 Assembly

![Figure 8](figures/fig08_assembly.svg)

Every part is lowered from above, one at a time, after every part that sits below it on a shared
line. Usually that means: stand the A slices in a row, notches up, then lower each B slice on.
A turned segment puts some B part before some A part. The slicer sorts the "sits below" links
(A first, then by slice number, where free) and writes the order under ASSEMBLY NOTES in the
export's `README.txt`. If the links went round in a circle, the lines responsible get one height
each instead, which never reverses the usual order.

**Checked independently.** An assembly audit (`audit` in `lib.rs`) looks only at the finished
parts. For every crossing pair, it checks four things:

- no material is shared;
- one part lies wholly below the other along their line;
- the "below" links have no circle;
- the order in the notes, or the usual order, respects every link.

It also counts slices that came out in more parts than they had areas. A slice that crosses no
other slice is flagged as loose.

---

## 8. Slot width and kerf

![Figure 9](figures/fig09_kerf.svg)

The laser burns away a line about k wide, centred on the drawn path. A slot drawn w wide is cut
w + k wide. For the slot to come out exactly t + c wide (thickness plus the chosen clearance):

$$w = t + c - k$$

With the defaults, w = 3 + 0.05 − 0.10 = 2.95 mm drawn, 3.05 mm cut. Dowel holes are drawn at
diameter d − k for the same reason.

Outer outlines are **not** offset. A sculpture 0.05 mm smaller all round is invisible, while
offsetting every outline would double the work and risk self-intersections on fine detail. Only
fits (slots and holes) are compensated.

---

## 9. Radial fins and rings

![Figure 10](figures/fig10_radial.svg)

Radial uses n upright **fins** fanned around a vertical axis, held by horizontal **rings**
(`radial` in `slicer.rs`). The axis passes through the middle of the footprint, at the bounding-box
centre (c_x, c_y).

**Fins.** Fin i points along angle θ_i = 2πi/n (plus the grid rotation g, applied in §3). The mesh
is turned about the axis by −θ_i, so the fin's direction becomes +x, and cut with the plane y = 0.
That plane contains the axis, so its section holds both the fin's side and the opposite side. It is
intersected with the half-plane u ≥ r_hub. Coordinates are (u, v) = (r, z): distance from the axis,
and height.

**Hub radius.** At radius r, neighbouring fins (2π/n apart) have centre lines 2r sin(π/n) apart.
For plates t thick to clear each other with half a thickness to spare:

$$r_\text{hub} = \frac{t}{2\sin(\pi/n)} + \frac{t}{2}$$

With 12 fins and t = 3 this is 7.30 mm. A smaller hub radius asked for is raised to this value,
with a warning.

**Rings.** These are horizontal sections at heights z_k spaced as in §6, drawn in absolute (x, y).

**Crossings.** Fin i and ring k meet along the horizontal ray from the axis at angle θ_i, at height
z_k. Material along that line is found as in §7.1, using a general line-interval routine
(`line_intervals`). For a line o + t·d (d a unit vector), each loop edge whose end points lie on
opposite sides (by the sign of d × (p − o)) gives a crossing at t = d·(p − o). These are sorted and
paired.

- In the fin: the line v = z_k, from o = (0, z_k) with d = (1, 0).
- In the ring: the ray from the axis, o = (c_x, c_y) with d = (cos θ_i, sin θ_i), keeping t > 0.

The notches follow §7 with "up" read as "outward". Rings are the first family: they keep the inner
half of each shared segment, notched from the rim. Fins keep the outer half, notched on their
**inner edge**, facing the axis. Turning segments over, one radius for a line, and moving the
notch to keep parts whole all work as in §7.3.

**Assembly.** Hold the rings at their heights, then slide each fin in towards the axis. Each fin
moves along its own radius, so every fin's insertion is independent of the others. If ASSEMBLY
NOTES gives an order, it is followed, every part still going in from outside.

---

## 10. Stacked layers

![Figure 11](figures/fig11_stacked.svg)

The height is divided into n = round(height / t) layers. Layer k fills [lo + kt, lo + (k+1)t] and is
cut through its middle, at z_k = lo + (k + ½)t (`stacked` in `slicer.rs`).

**Placement guides.** On each layer, the outline of the layer above is engraved where it lies
inside this layer and at least t/4 from its edge. The outline is resampled finely, points that pass
the test are kept, and the runs of passing points become polylines. Where the next layer is larger,
there is nothing to engrave; the dowels or the edge alignment do that job.

**Dowel holes (optional, diameter d).**

1. Take the region shared by every "main" layer: those with at least 30% of the largest layer's
   area. Small caps at the top and bottom would otherwise shrink that region to almost nothing.
2. Sample it on a 60 × 60 grid. Keep the points at least d from its edge.
3. Choose the **farthest pair** of those points. If they are closer than 3d, use one dowel.
4. Cut each hole, at diameter d − k, in every layer where its centre is at least 0.9 d inside the
   layer. Layers too small for a hole are listed in the notes, to be glued by their outline.

On the sphere with 6 mm stock and 6 mm dowels, this gives 20 layers. The two holes go through all
the middle layers, as in layer L13 of Figure 11.

---

## 11. Cleaning the parts

Each region produced by §§7–10 is turned into finished parts (`parts_of` in `slicer.rs`).

### 11.1 Opening: removing hairlines

![Figure 12](figures/fig12_opening.svg)

A plane that only grazes a curved surface leaves a region a fraction of a millimetre thick. In the
figure, slice B2 of the table passes 10 mm from the centre of 10 mm-radius legs, leaving two
hairline "legs" that no laser can cut. A morphological **opening** removes them:

$$\text{open}(P) = (P \ominus D_{0.4}) \oplus D_{0.4}$$

That is: shrink the region by 0.4 mm (erosion by a disc), then grow it back by 0.4 mm (dilation).
Anything thinner than 0.8 mm vanishes in the first step and doesn't come back. Gaps, including
slots, keep their width, and inside corners keep their shape. Outside corners come back rounded
with radius 0.4 mm, which also eases the start of each slot.

### 11.2 Splitting, dropping crumbs

The opened region is split into its separate polygons, one part each. A part is dropped if its area
is below the "drop parts smaller than" setting (4 mm²), or if its mean width 2·area/perimeter is
under 1 mm.

### 11.3 Simplifying outlines

![Figure 13](figures/fig13_simplify.svg)

Mesh sections have a vertex wherever the plane crosses a triangle edge, which is far more points
than a cutter needs. Each loop is simplified with **Douglas–Peucker** at ε = 0.02 mm. The method
keeps the point farthest from the chord if it is more than ε away, and recurses on both halves. A
closed loop is first split at the vertex farthest from its first vertex, giving two open halves.
The result stays within ε of the original everywhere.

---

## 12. Labels

![Figure 14](figures/fig14_labels.svg)

Every part gets its name engraved, and each slot gets its partner's name (`place_label`,
`try_text` in `slicer.rs`).

**Font.** A small single-stroke font (`font.rs`): digits, `A B H L R S`, `-` and `^`, each glyph a
few polylines in a 0.6 × 1 box. Stroke text is engraved in one pass per stroke, with no filling.

**Placing the part name:**

1. Lay a 40 × 40 grid over the part's bounding box. For each grid point inside the part, compute
   its distance to the part's edge.
2. Try the 60 points farthest from the edge, in that order. The text box, padded by 30% of the
   height, must lie wholly inside the part and must not overlap text already placed. "Wholly
   inside" means its corners are inside, no outline vertex is in the box, and no outline edge
   crosses the box's sides.
3. If none fits, shrink the height by 0.8 and try again, down to 2 mm. Below that, the label is
   skipped.

**Partner marks** are 0.6 × the label height (at least 1.5 mm). They go just past the slot's closed
end, on the material side. In interlocked mode the offset is 0.3w + h/2 + 0.8 mm below z_s on A
parts and above it on B parts (the other way round on a turned segment). In radial mode they go along the fin or ray, beyond or before r_s.
The fit test is the same, and a mark is skipped if there's no room.

---

## 13. Nesting on sheets

![Figure 15](figures/fig15_nest.svg)

The sheet is A3 (420 × 297 mm) by default, any ISO A size from A0 to A10 (laid landscape), or a
custom width and height. Parts are packed by bounding box with a **shelf** algorithm (`nest.rs`):

1. **Orient.** Lay each part on its long side if that fits the usable sheet (sheet minus margins),
   otherwise stand it up. A part that fits neither way gets an oversize sheet of its own, with a
   warning.
2. **Sort** by height, tallest first, then by width.
3. **Place** each part on the first shelf, on any sheet, with enough height and remaining width.
   Otherwise open a new shelf on the first sheet with room left, otherwise start a new sheet.
   Parts sit a gap apart (3 mm).

Shelf packing is simple and predictable but not tight: the sphere's 12 parts fill one
600 × 400 sheet with room to spare. For tight material use, re-nest `all-sheets.dxf` in the laser
software, or turn off **Lay out the parts on sheets**: each part then gets a DXF of its own,
lying on its long side, a margin from the file's origin (`one_per_part`).

---

## 14. Writing the files

**DXF.** Release 12 (AC1009), which LightBurn, RDWorks, LaserGRBL, Inkscape and CAD programs all
read. Coordinates are written with 4 decimals, and `$INSUNITS = 4` marks millimetres. Every outline
is a `POLYLINE` with `VERTEX` records (closed flag for cuts), on one of three layers:

| Layer | Colour | Content |
|---|---|---|
| `CUT` | red (1) | outlines, holes, slots |
| `ENGRAVE` | blue (5) | labels, partner marks, layer guides |
| `SHEET_OUTLINE_NO_CUT` | grey (8) | sheet boundary, reference only |

**The sheet files.** Run writes, into the chosen folder, `sheet-NN.dxf` per sheet,
`all-sheets.dxf` (every sheet side by side), `assembly.svg` (a top view: slice lines for
interlocked, layer outlines for stacked, fins and rings for radial) and `README.txt`. The README
records the parts list, each sheet's contents, the frame used, the slot width, assembly steps,
the assembly order when it matters, and all warnings. SolidCraft takes at most 1 MiB per file
written by a plugin; a bigger file is skipped with a warning.

**STL, one per part.** Each part is sliced again with the kerf set to 0, since a printer removes
nothing: slots come out thickness + clearance wide and dowel holes the dowel's size. Every
separate polygon of the part, holes included, is cut into triangles by ear clipping (`earcut`)
for the top face at z = t and, turned over, the bottom face at z = 0. Each ring edge gives two wall
triangles. Outer rings run anticlockwise and holes clockwise, so the material is always on the
left of an edge and every wall faces out. The solid is closed: each edge is used once in each
direction. It is moved so its corner is at the origin and written as binary STL (80-byte header,
triangle count, then normal and three corners per triangle, as 32-bit floats), named after the
part's label (`A3-1.stl`).

---

## 15. The 3D preview

![Figure 16](figures/fig16_preview.svg)

The Laser Slicer command rebuilds the parts as solid plates, inside SolidCraft, while its dialog is
open (`preview_plates`, `preview_commands` in `lib.rs`).

**Back to the body's frame.** Each part keeps the plane it came from: an origin o and in-plane axes
x, y, in the slicing frame. For example, an A slice has o = (x_i, 0, 0), x = (0, 1, 0) and
y = (0, 0, 1). A radial fin has o = (c_x, c_y, 0), x = (cos θ_i, sin θ_i, 0) and y = (0, 0, 1).
These vectors are mapped back with p = e1·p₁ + e2·p₂ + e3·p₃ and divided by the scale. That
gives plates exactly where the body is.

**Commands, per slice.** All parts of one slice share its plane, so they share one sketch and one
extrude:

1. `sketch.create` on the explicit plane {origin, x_dir, y_dir}, in component coordinates (the
   frame `model.mesh` used).
2. `sketch.line`, one closed polyline per outline.
3. `solid.extrude`, symmetric by t, as a new body. The material is picked by one interior point per
   part (the most open grid point, as in §12), so holes are never filled. The extrude closes its
   sketch itself, so there is no `sketch.finish`.

Around those: create a new part "Laser slices" and make it active, hide the sliced bodies, then
make the original part active again and fit the view.

**Command budget.** SolidCraft lets a plugin run make 256 commands by default. The preview needs
about 2 + (number of outlines) per slice, plus 4, plus the reads. That is about 80 slices. The
whole job is counted before the first command is sent, because running out mid-way would fail the
run. If it doesn't fit, the form says so. Each file written counts as a call too: one per sheet
plus 3 for the DXF set, one per part for the STL set. Turning off Keep the plates frees the
preview's share for the files.

**Live vs kept.** During the live preview, outlines are simplified at 0.2 mm so each redraw is
quick. Plates kept by Run use 0.05 mm. The DXF files always use 0.02 mm.

---

## 16. Performance and limits

**Speed.** Measured on the native build, which runs the same code as the plugin:

| Model | Style | Parts | Time |
|---|---|---|---|
| Ø120 sphere, 5120 triangles | interlocked, s = 20 | 12 | 55 ms |
| Ø120 sphere | radial, 12 fins, rings 30 mm | 16 | 55 ms |
| Ø120 sphere | stacked, t = 3 | 40 | 83 ms |
| Table, 1468 triangles | interlocked, s = 10 | 29 | 115 ms |
| C profile, 16 vertices | interlocked, s = 15 | 15 | 29 ms |

Time is dominated by the polygon booleans (notches, the checks of §7.3, opening) and label
fitting, not by sectioning.

**Known limits.**

- **Interleaving parts.** Two rigid parts whose material alternates along their crossing line
  (two C shapes crossing at an angle) can't be slid together whole. The smallest possible piece
  comes off, with a warning that names it. A different spacing or grid rotation usually avoids
  it.
- **Radial axis.** The axis is the bounding-box centre seen along e3. An off-centre model should be
  centred first.
- **Nesting.** Packing is by bounding box, not true shape.
- **Frames.** Bodies in different components are sliced in their own component frames. The plugin
  warns, because they may not line up.
- **Preview budget.** The preview is limited to about 80 slices, unless the plugin's `host_calls`
  and SolidCraft's preference are both raised.

---

## 17. Appendix: source map and tests

| Step | Function | File |
|---|---|---|
| 2 | `bodies_from_inspect`, `safe_tolerance`, `mesh_from_reply` | `lib.rs` |
| 3 | `Options::basis`, `Mesh::in_basis` | `slicer.rs`, `geom.rs` |
| 4 | `section`, `section_at` | `geom.rs` |
| 5 | `rings_to_multipolygon`, `point_in_ring` | `geom.rs` |
| 6 | `positions` | `slicer.rs` |
| 7 | `interlocked`, `notch`, `plan_line`, `insertion_order`, `damage`, `line_intervals`, `build` | `slicer.rs`, `geom.rs` |
| 7.4 | `audit` (independent check of the finished parts) | `lib.rs` |
| 9 | `radial`, `line_intervals`, `strip` | `slicer.rs`, `geom.rs` |
| 10 | `stacked`, `dowel_points`, `clip_closed_polyline` | `slicer.rs` |
| 11 | `parts_of`, `simplify_ring` | `slicer.rs`, `geom.rs` |
| 12 | `place_label`, `try_text`, `font::text` | `slicer.rs`, `font.rs` |
| 13 | `nest` | `nest.rs` |
| 14 | `Dxf`, `zip`, `guide_svg`, `readme` | `out.rs` |
| 14 | `output_files`, `part_stl` | `lib.rs`, `stl.rs` |
| 15 | `preview_plates`, `preview_commands`, the command | `lib.rs`, `glue.rs` |

**Tests** (`tests/engine.rs`, run with `cargo test --release`), 24 in all:

- A sphere's mid-section area matches πr² within 1%.
- Sections exactly through vertices and faces stay closed.
- A box with a cavity keeps its hole.
- Crossing slices get slots of the asked width, with no warnings, and pass the assembly audit.
- Stacked layers cover the height and carry two dowel holes.
- Options parse and refuse invalid values.
- The zip archive is well-formed.
- The mesh tolerance grows for large curved bodies.
- For every style, every up direction (presets, angles and vectors), grid rotations and scales,
  every preview plate's material point lies inside the body.
- Radial fins and rings all interlock, and fins clear each other at the hub.
- The presets keep their frames, and every frame is orthonormal and right-handed.
- An up direction given by two angles (tilt 90°, towards 0°) is +X, and an all-zero vector is
  refused.
- A 90° grid rotation swaps the A and B rows.
- Every label character has a glyph.
- The preview spends one sketch and one extrude per slice.
- Run writes into clean folders inside the approved one, and refuses a folder with no name.
- Sheets default to A3, take every A size or a custom one, and can be turned off for one DXF
  per part.
- Run writes the sheet files and one closed STL per part, named after the parts' labels, each
  with a volume of its area times the thickness.
- The plates go into a new part.
- A slice in two areas (the C profile) is slotted area by area, and each jaw stays whole.
- Every style, on a sphere, a torus and the C profile, at grid angles 0°, 30°, 45° and 90°,
  passes the audit: no shared material, every crossing can slide together, the order works.
  The round shapes, and the C on its own axes, keep every part whole.
- When a part can't stay whole, the warning names the piece that came off and its area.
- On a sphere, the notches of a crossing meet at the middle of the chord there, with no notes.
- On the C profile, the notes give an order with B parts before some A parts, and it works.

**Regenerating the figures.** Run
`cargo run --release --example figdata -- testdata/sphere.stl testdata/torus.stl testdata/table.stl testdata/cshape.stl > docs/algorithm/tools/figdata.json`,
then `python3 docs/algorithm/tools/figs.py`.
