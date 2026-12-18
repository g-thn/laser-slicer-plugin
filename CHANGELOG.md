# Changelog

## 0.4.0

First public release.

- One plugin, one dialog (**Model › Laser slices**): the plates are previewed live in a new part,
  and **Run** writes the files.
- Three styles: interlocked slices (egg-crate), radial fins and rings, stacked layers.
- Notches start from the middle of each stretch the two slices share. Slices that cross several
  separate areas (a C shape, a table's legs) stay in one piece where possible. When the parts must
  go in a particular order, it's written under ASSEMBLY NOTES in `README.txt`.
- DXF output: parts laid out on sheets (A3 by default, any A size from A0 to A10, or a custom
  size), or one DXF per part. Layers for cut, engrave and the sheet outline.
- STL output: one file per part, flat on the bed, named after the part (`A3-1.stl`), with slots
  sized for printing (no kerf).
- Install from GitHub with **Install from URL…**; later versions are offered as updates.
