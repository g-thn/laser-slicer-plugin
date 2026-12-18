# Notching crossing slices from the middle of each segment

This note reviews the notching rule you proposed for the interlocked (waffle) style, lists where it is incomplete or breaks, and gives the complete version now in the slicer. Figures 5 and 8 are drawn from the slicer's real output. The other figures are exact schematics.

## 1. The proposal

1. Take a slice of the first direction (A).
2. Imprint on it the line where each slice of the other direction (B) crosses it.
3. Mark the middle of each imprinted line. Cut a notch from that middle up to the top edge.
4. Repeat for every A slice.
5. Do the same for the B slices, but cut each notch from the middle down to the bottom edge.

![Figure 1](figures/fig01_proposed.svg)

*Figure 1. The proposal on a dome. A2 is notched from the middle of each line upwards, and B2 from the bottom up to the middle.*

## 2. Does it work?

**For a convex body, yes, and the notch bottoms do line up.** You expected them not to, but on every crossing the two bottoms meet exactly.

Here is why. The A plane and the B plane both contain the crossing line L. Read along L, A's section is "where the body is on L", and B's section is the same thing. So both slices see the same stretch [lo, hi] on L, with the same middle c. A keeps lo..c and B keeps c..hi. Together they fill the stretch with no gap and no overlap (Figure 2).

![Figure 2](figures/fig02_same_segment.svg)

*Figure 2. Both slices hold the same stretch on their shared line, so the two notches end at the same height.*

What does change is the height of c from one crossing to the next, since it follows the middle of the body there (the dots in Figure 1 sit at different heights). That is fine, and even good: each joint is a half-lap at the middle of its own material, which is the strongest place for it.

There is one practical caveat. The cleaned-up outlines (0.4 mm opening, 0.02 mm simplification) can move the ends of the stretch by a hair, differently on A and on B. So the middle has to be computed **once**, from the shared segment, and used for both parts. It must not be computed separately on each part.

**Where it breaks:** concave bodies, crossings on sloping edges, and thin places. The gaps are listed next.

## 3. Gaps and inconsistencies

### Gap 1: "the middle of the line" is ambiguous

On a concave body, a crossing line can enter and leave the section several times. If "the line" means the whole chord from its lowest to its highest point, its middle can fall in the air. A notch from there then cuts a whole stretch of material clean through (Figure 3, left). This is the failure you saw with "center of area".

**Fix:** imprint the line as its **segments**, the stretches inside material, and give each segment its own notch from its own middle (Figure 3, right).

![Figure 3](figures/fig03_segments.svg)

*Figure 3. A line through both jaws of a C. One middle for the whole chord cuts the jaw off; one notch per segment does not.*

### Gap 2: with several segments, two rigid parts can interleave

Parts can only slide along their crossing line. Two parts can pass each other only if, along that line, everything one keeps is below everything the other keeps.

With one segment, "A keeps the lower half, B the upper half" always meets that rule. With two segments, A keeps the lower half of each and B the upper half of each. If A is one rigid part and B is one rigid part, B's lower piece has to pass through A's upper piece on the way down, so the two jam (Figure 4).

![Figure 4](figures/fig04_interleave.svg)

*Figure 4. The proposal applied segment by segment on a line through two jaws. B cannot reach its place.*

There are two fixes, tried in this order:

**a) Turn a segment over.** When a slice has *separate* areas on the line (A4 through a C is two separate bars), swap the roles on some segments: B keeps the lower half and A the upper. In Figure 5, the lower bar A4-1 then sits wholly below the C (B3) and the upper bar A4-2 wholly above it, so all three slide together. The slicer tries every combination of turned segments, fewest turns first, and keeps the first one where every pair of areas can slide past each other.

![Figure 5](figures/fig05_turn_over.svg)

*Figure 5. Real output for a C profile. The upper segment is turned over, and the parts go in as A4-1, then B3, then A4-2.*

**b) One height for the whole line.** If both parts are rigid and both cover every segment (a C crossing a C), no turning helps. The line then gets a single notch-bottom height H: A keeps everything below H and B everything above. One part is cut through at the other segments. If that frees a piece, the piece comes off, and a warning names it and gives its area. The slicer picks H as the middle of the longest segment for which nothing breaks, if there is one, and otherwise the choice that loses the least area (Figure 6).

![Figure 6](figures/fig06_one_height.svg)

*Figure 6. The last resort: one height for the line.*

### Gap 3: the order of assembly is not defined

The proposal implies "stand all A parts, then lower all B parts". That stays true as long as no segment is turned. A turned segment means some B part has to go in *before* some A part.

**Fix:** every part is lowered from above, one at a time, and each goes in after every part that sits below it on a shared line. These "sits below" links form a graph. The slicer sorts it, keeping the usual order wherever it is free (A before B, lower slice numbers first). When the result differs from "all A, then all B", it writes the order in ASSEMBLY NOTES.

If the links ever go round in a circle, no order exists. In that case, the lines that caused the reversal get one height each (fix 2b), which never reverses anything.

### Gap 4: the notch has a width, and "up to the top edge" is not precise

The imprinted line has no width, but the notch is t + clearance − kerf wide and centred on it. Where the edge slopes, a notch that stops where the edge crosses the line leaves a corner of material on the uphill side, and that corner hits the other part (Figure 7).

There is a second problem with "up to the top edge": the *top edge of the part* can be another segment higher up. For a segment that isn't the topmost, the notch must stop before it.

**Fix:** each notch runs past its segment's end to halfway to the next material along the line, or 1 mm past all material if there is none.

![Figure 7](figures/fig07_width_slope.svg)

*Figure 7. The notch must run past the edge, not stop at it.*

### Gap 5: a notch can break a part

A notch can run next to an outline (along a thin leg, or through a thin bridge). It can then cut a piece off, or leave a neck thinner than 0.8 mm that the clean-up breaks. The proposal fixes the notch at the middle, so it has no way out.

**Fix, in order:**

1. **Move the notch bottom along the segment** (0.4, 0.6, 0.3, 0.7, 0.2, 0.8 of its length). Both notches move together, so they still meet.
2. If every position breaks a part, **turn the segment over**. This is only done if the line and the order of assembly still allow it.

In the table in Figure 8, B3 and B4 run along the sides of A2's leg. Notched from the middle up, A2 would lose both ends of its table top. Turned over, it keeps them, and A2 goes in after B3 and B4.

![Figure 8](figures/fig08_turn_to_keep_whole.svg)

*Figure 8. Real output for the table. A2's two notches along the leg are turned over to keep it whole.*

### Gap 6: smaller points

- **Short segments.** Where a line only grazes the section, the segment can be a few tenths of a millimetre long. It must still be notched, or the parts collide there. But it is not counted as a joint, and no partner name is engraved for it, if it is shorter than half the thickness (0.5 mm at least).
- **Material on only one side.** Along L, one slice can have a sliver of material that the other doesn't, because a crumb was dropped from one section. That sliver still has to clear the other part. The notch overshoot from Gap 4 covers it, because it runs to the next material of *either* slice.
- **"Top" for the radial style.** In radial mode, a ring and a fin cross along a ray from the axis, so "top" means "outward". The rings keep the inner half (notched from the outside) and the fins the outer half, so each fin slides in from outside. The same algorithm runs with the rings as the first family.

## 4. The complete algorithm

![Figure 9](figures/fig09_steps.svg)

*Figure 9. The steps. 1, 2 and 4 are the proposal; the others fill its gaps.*

In detail, for each pair of crossing slices (A_i, B_j) with crossing line L, written as o + t·d in each slice's own 2D frame:

```
segments  = for every area a of A_i and every area b of B_j:
              intervals(a along L) ∩ intervals(b along L)          # longer than 1 µm
            sorted by t
for each segment k:
    up_k   = min(halfway to the next material along L,             # Gap 4
                 halfway to segment k+1)          or end of material + 1 mm
    down_k = the same, downwards
plan: try turn masks m over the segments, fewest turned first:     # Gap 2a
    for each segment k: h_k = middle
        not turned: A cuts [h_k, up_k], B cuts [down_k, h_k]
        turned:     A cuts [down_k, h_k], B cuts [h_k, up_k]
    for every area a on L and every area b on L:
        what a keeps along L vs what b keeps along L:
            all of a below all of b -> link a before b
            all of b below all of a -> link b before a  (reversed)
            otherwise               -> this mask fails
    first mask with no failure wins
    none: single height for the line                               # Gap 2b
order: sort every area by the links (A first, then by slice, then by area where free)
       circle -> lines with reversed links get a single height     # Gap 3
cut, line by line:
    each segment: h at 0.5, 0.4, 0.6, ... of its length, the first that breaks nothing;
                  if none, the same turned over (if the line and the order still allow it);
                  else the one that loses least area                # Gap 5
    single-height line: H at segment middles (longest first), then along them, then in
                        the gaps; the first that breaks nothing and still engages
engrave the partner names next to each notch bottom
if any link is reversed: ASSEMBLY NOTES gets the full order
```

"Breaks" means: after the cut, the area falls into more pieces, either as cut or after the 0.4 mm clean-up. A quick check comes first: if a cut grown by 0.8 mm all round breaks nothing, nothing can break, and the costly exact check is skipped.

## 5. Results

The slicer's own audit checks every finished pair of parts along their line. It checks that the two never share material, that one sits wholly below the other, that the "below" links have no circle, and that the order given in the notes (or the usual one) respects every link. Every case below passes all four checks. "Splits" counts slices that came out in more pieces than their section had areas.

| Model (15 mm grid unless noted) | Previous engine | Proposal as stated, with fix 2b | Now |
|---|---|---|---|
| Sphere, torus, arch, dumbbell, pot | all whole | all whole | all whole |
| Table | 16 parts, 0 splits | 20 parts, 2 splits | 16 parts, 0 splits |
| Table, 10 mm grid | 29 parts, 2 splits (20 mm² slivers) | 29 parts, 2 splits | 29 parts, 2 splits (same slivers) |
| C profile | 15 parts, 0 splits | 35 parts, 7 splits | 15 parts, 0 splits |
| C profile, grid turned 30° | 27 parts, 2 splits | 39 parts, 7 splits | 25 parts, 2 splits |
| C profile, grid turned 45° | 6 splits | — | 3 splits |
| Radial: sphere, torus, pot, table, dumbbell | all whole | all whole | all whole |

The remaining splits are the C-crossing-a-C case of fix 2b, where no notch can keep both parts whole. A grid at 0° or 90° avoids it on the C. Slicing takes 9–150 ms on these models.

The engine tests (22) include two for this algorithm:

- On a sphere, the notches of A3 × B3 meet at the middle of the sphere's chord there, and no assembly notes are needed.
- On the C profile, the notes give an order with B parts before some A parts, and the audit confirms that order works.
