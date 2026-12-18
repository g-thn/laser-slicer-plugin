# Disclaimer

This plugin was developed using Claude.ai, and tested on few cases with solidcraft.


# Laser Slicer for SolidCraft

[![CI](https://github.com/g-thn/laser-slicer-plugin/actions/workflows/ci.yml/badge.svg)](https://github.com/g-thn/laser-slicer-plugin/actions/workflows/ci.yml)

A SolidCraft plugin that does what Fusion 360's Slicer did. It takes a body from the open
design, cuts it into flat parts for a laser cutter, lays them out on sheets and writes DXF. It
can also write each part as an STL, to 3D print it instead. It is one plugin with one dialog.

It has three styles:

- **Interlocked slices (egg-crate).** Two crossing rows of upright slices. The **A** slices
  run across X and the **B** slices run across Y. Where two slices cross, the A part gets a
  notch from the top and the B part a notch from the bottom, meeting halfway, so they slide
  together. The partner's name is engraved beside every notch.
- **Stacked layers.** Horizontal layers one sheet thick, glued in order (L1 at the bottom).
  Where the next layer is smaller, its outline is engraved where it should sit. You can also
  add dowel holes to keep the layers lined up.
- **Radial fins and rings.** Upright fins (**R**) fanned evenly around the up axis, like orange
  segments, held by horizontal rings (**H**, H1 the lowest). Each ring's slots open at its outer
  rim and each fin's slots open on its edge nearest the axis, so a fin slides onto the rings
  from outside, towards the centre. The fins stop a little short of the axis, so neighbouring
  fins never touch. This suits round, turned shapes: vases, lamps, heads, domes.

## Install

In SolidCraft (0.50 or later), open **Preferences › Plugins**, choose **Install from URL…**, paste

```
g-thn/laser-slicer-plugin
```

and choose **Review package**. SolidCraft downloads the latest release, checks it against the
SHA-256 digest GitHub lists for it, and shows what the plugin asks for:

- **One folder, `exports`, with write access.** Choose (**Browse…**) the folder where the cut
  files should go. The plugin writes only there; each run can pick a sub-folder in its dialog.
  A broad folder such as your Documents works well.
- Nothing else: no network, no other files, no access to other plugins or settings.

Choose **Install**. **Laser slices** appears in the Model tab at once. When a new version is
released, the plugin's card in Preferences › Plugins offers **Update to x.y.z**.

It is also on the [SolidCraft Workshop](https://workshop.solidcraft.io), where **Open in
SolidCraft** does the same. You can also download `laser-slicer.zip` from the [latest release](https://github.com/g-thn/laser-slicer-plugin/releases/latest)
and use **Install plugin…** instead.

## One command does it all

Click **Model tab › Plugins › Laser slices**. One dialog holds every setting: style, orientation,
spacing, material, sheets, labels and output.

- **While the dialog is open**, SolidCraft previews the result live. Each slice is built as a plate of
  the material's thickness, standing where it goes, with its slots. The plates sit in a new part
  called **Laser slices**, and the sliced body is hidden so they show. Every change redraws the
  preview after a moment.
- **Run** writes the files into the folder you approved when installing (see Output below), and
  keeps the plates in their **Laser slices** part (turn off **Keep the plates in the design** if
  you only want the files). One Undo removes the plates. The files are written only if the whole
  run succeeds.
- **Cancel** leaves the design exactly as it was.

The live preview draws outlines a little simplified (0.2 mm) so it stays quick. Kept plates use
0.05 mm. The DXF and STL files are always full detail.

## Output

Everything goes inside the folder you chose for **exports** when installing (change it by
installing the plugin again). Files of the same name are replaced.

- **Write the DXF sheets** (on): into **Folder** (`laser-slices`): `sheet-01.dxf`,
  `sheet-02.dxf`…, `all-sheets.dxf` (every sheet side by side), `assembly.svg` (top view of where
  each slice goes) and `README.txt` (parts list, sheet contents, assembly steps and order,
  warnings). With **Lay out the parts on sheets** off, there is one DXF per part instead, named
  after it (`A3-1.dxf`), with the same guide and README.
- **Write an STL per part** (off): into **STL folder** (empty: `stl` inside Folder), one file per
  part named after its label: `A3-1.stl`, `B2.stl`, `L4.stl`… Each part lies flat on the bed,
  from z = 0 to the material thickness, its corner at the origin, in millimetres. Printed parts
  have no kerf, so their slots are thickness + clearance wide and dowel holes are the dowel's
  size. For a printer, set **Slot clearance** to your printer's fit (0.2–0.3 mm is typical). Labels
  and engraved guides are not in the STL.

A folder may have sub-folders (`projects/vase/cuts`); only letters, digits, spaces, `-` and `_`
are kept in each name. A single file may be at most 1 MiB, SolidCraft's limit for a plugin: a
file over it is skipped with a warning (`all-sheets.dxf` on many sheets; each sheet still has its
own file).

### DXF layers

| Layer | Colour | Use |
|---|---|---|
| `CUT` | red | cut through |
| `ENGRAVE` | blue | engrave or score (labels, slot partners, layer guides) |
| `SHEET_OUTLINE_NO_CUT` | grey | sheet boundary, for reference only (off by default in the per-sheet files) |

The files are DXF R12 in millimetres (`$INSUNITS = 4`). LightBurn, RDWorks, LaserGRBL,
Inkscape and CAD programs open them. Labels use a single-stroke font, so the laser engraves
them in one line instead of filling them.

## Options

| Option | Default | Notes |
|---|---|---|
| Style | Interlocked | or Stacked |
| Up axis | Z | the direction that points up when it stands: Z, Y or X, **tilted by two angles**, or **along a vector** |
| Tilt from Z, tilt towards | 0°, 0° | with "Tilted, by two angles": how far up leans from +Z (0–180°), and which way, seen from above (0° = towards +X, 90° = towards +Y) |
| Up vector X, Y, Z | 0, 0, 1 | with "Along a vector": any length, only the direction counts |
| Grid rotation | 0° | interlocked and radial: turns the slicing grid around the up direction (the A/B rows, or where fin R1 points) |
| Bodies | *(empty)* | comma-separated names; empty means every shown body |
| Scale | 1 | scales the model before slicing |
| Spacing across X / Y | 20 mm | interlocked: distance between A slices and between B slices |
| Fins around the axis | 12 | radial: number of fins, evenly spaced (3–180) |
| Distance between rings | 30 mm | radial: spacing of the horizontal rings |
| Fins start from the axis at | 0 (auto) | radial: auto is the closest the fins can come without touching, thickness / (2 sin(180°/fins)) + half a thickness |
| Material thickness | 3 mm | **measure your sheet**, because nominal 3 mm ply is often 2.7–3.2 mm |
| Slot clearance | 0.05 mm | interlocked and radial: added to the slot width; raise it for a looser fit |
| Laser kerf | 0.1 mm | slots and dowel holes are drawn narrower by this amount |
| Dowel holes | 0 (none) | stacked only |
| Lay out the parts on sheets | on | off: one DXF per part (`A3-1.dxf`…), to nest in your laser software |
| Sheet size | A3 (420 × 297 mm) | A0 to A10, or **Custom size…** to type a width and height (your laser bed or stock) |
| Margin, gap | 5 mm, 3 mm | |
| Engrave part names, label height | on, 5 mm | labels shrink down to 2 mm to fit; they are skipped if they still don't fit |
| Write the DXF sheets, Folder | on, `laser-slices` | see Output |
| Write an STL per part, STL folder | off, *(empty: Folder/stl)* | see Output |
| Keep the plates in the design | on | Run also adds the plates as bodies in a new part, Laser slices |
| Hide the sliced bodies | on | so the plates inside them show |
| Mesh tolerance | 0.05 mm | coarsened automatically for big curved bodies (see Limits) |

The drawn slot width is `thickness + clearance − kerf`. With the defaults that is 2.95 mm,
which the beam widens to about 3.05 mm. Cut one crossing pair as a test first, then adjust
the clearance.

## Build it yourself

You need Rust (through rustup) and `wasm-tools`:

```sh
cargo install wasm-tools
scripts/build.sh          # macOS / Linux
# or: .\scripts\build.ps1  # Windows PowerShell
```

rustup reads `rust-toolchain.toml` and fetches the toolchain and the `wasm32-unknown-unknown`
target the first time. The script writes `dist/laser-slicer/` (the package, with its test
cases) and `dist/laser-slicer.zip` (what you install). If `solidcraft-cli` is on your PATH, it
also runs `plugin check` and `plugin test` on it.

The slicing engine is plain Rust and runs without SolidCraft:

```sh
cargo test --release                                   # 24 engine tests
cargo run --release --example run_files -- testdata/sphere.stl out '{"write_stl": true}'
cargo run --release --example audit -- testdata/cshape.stl '{"spacing_x": 15, "spacing_y": 15}'
```

## Repository layout

```
plugin.json              the plugin's manifest (see PUBLISHING.md for every field)
solidcraft-workshop.json the Workshop listing (see PUBLISHING.md)
plugin-tests/            cases solidcraft-cli runs against the built plugin
src/
  lib.rs                 options, preview plates, the files Run writes, the assembly audit
  slicer.rs              interlocked, radial and stacked slicing, notches, dowels, labels
  geom.rs                mesh-plane sectioning, polygon helpers
  nest.rs                shelf packing onto sheets (parts may turn 90°)
  out.rs                 DXF R12, SVG guide, README.txt
  stl.rs                 binary STL of one flat part
  font.rs                single-stroke label font
  glue.rs                the SolidCraft side: live preview and Run (built for wasm32)
wit/plugin.wit           SolidCraft's plugin interface (craft:plugin@0.2.0)
tests/engine.rs          native tests of the engine
examples/                tools to run the engine on an STL (run_files, audit, slice_stl, ...)
testdata/                small STL models used by the examples and the documents
docs/algorithm/          how the slicer works, step by step, with figures
docs/notching/           how the notches are placed (concave shapes, assembly order)
docs/cover.png           the Workshop cover picture
scripts/build.sh, .ps1   build the plugin into dist/
.github/workflows/ci.yml test, build, check every push; publish a release for a v* tag
PUBLISHING.md            how to publish this repository and release new versions
CHANGELOG.md             what changed in each version
```

## How it works

- [The algorithm, step by step](docs/algorithm/laser-slicer-algorithm.md)
- [How the notches are placed](docs/notching/notching-algorithm.md)

## Limits and notes

- **Command budget.** SolidCraft lets a plugin run make 256 commands, and each file written
  counts as one. Drawing the plates takes about 3 per slice (a sketch, one line per outline, an
  extrude), so the live preview and **Keep the plates** handle about 80 slices. The DXF sheets
  take one per sheet plus 3; the STL files one per part. Run checks the whole budget before it
  starts and says what to turn off if it is short: usually **Keep the plates**, or writing the DXF
  and the STL files in two runs. To allow more, raise `runtime.limits.host_calls` in
  `plugin.json`, rebuild, and raise Preferences › Plugins › Max plugin host calls to
  match (press Enter or OK to save it). The plugin reads its budget from that file.
- **Mesh size.** SolidCraft's `model.mesh` refuses meshes over 8192 vertices or 1 MiB of
  JSON, and a refused command fails the whole export run. So the plugin estimates a safe
  tolerance from each body's size and area before asking. A huge, highly curved body may
  still be refused. If that happens, raise **Mesh tolerance** or slice at a smaller **Scale**.
- **Several bodies** are sliced together and their sections merged. Bodies in different
  components are read in each component's own frame, so the plugin logs a warning because
  they may not line up. The preview builds its plates in the active component's coordinates.
  So for a body inside a moved sub-component, activate that component first.
- **Notching and concave shapes.** Where two slices cross, each stretch of material they share
  along their crossing line gets a half-lap from its middle: A notched from the top, B from the
  bottom, both notches ending at the same height. Each separate area of a slice (a leg, a jaw, a
  lobe) is its own rigid part. Where a line crosses several areas, some stretches are turned over
  (B notched from the top) so that every part sits wholly on one side of the parts it crosses.
  A notch that would break a part moves along its stretch or is turned over. All parts are still
  lowered from above, but turned stretches can change the order; `README.txt` then gives it under
  ASSEMBLY NOTES. Rarely, two rigid parts interleave so that no notch can keep both whole, for
  example two C shapes crossing at an angle. Then the smallest possible piece comes off, and a
  warning names it and its size; changing the spacing or grid rotation usually avoids it. A
  slice that crosses nothing is flagged as loose. [docs/notching](docs/notching/notching-algorithm.md) explains it all.
- **Orientation.** The up direction and grid rotation set the slicing frame. A and B slices are
  spaced along the frame's two horizontal directions, and stacked layers are cut across the up
  direction. With a tilted up direction, the "horizontal" rings and layers are tilted too. The
  model is sliced where it sits; nothing is moved in the design.
- **Radial axis.** The fins turn around a line along the up direction, through the middle of the
  model's footprint (its bounding box) seen down that direction. For an off-centre model, centre it first. With radial, assembly
  needs the rings held at their heights until the first few fins are in, for example with spacer
  blocks or a helper. After that the structure holds itself.
- **Stacked guides** are engraved only where the next layer sits inside the current one.
  Where it overhangs, align by the dowels or by the guide view.
- Parts are cleaned with a 0.4 mm opening: hairlines and spikes thinner than 0.8 mm (where a
  slice only grazes a curved surface) are removed, and outside corners get a 0.4 mm round,
  which also eases each slot's mouth. Slot widths are unchanged.
- Nesting is a simple bounding-box shelf packer, not true-shape nesting. For tight material
  use, re-nest `all-sheets.dxf` in your laser software.
- Built against SolidCraft's plugin WIT `craft:plugin@0.2.0`, current as of December 2026.
  The plugin API is marked experimental, so a future SolidCraft may need a rebuild against its
  newer `crates/craft-plugin/wit/plugin.wit`.

## License

Licensed under the [MIT licence](LICENSE).
