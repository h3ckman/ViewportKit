# The SCAD oracle, corpus and numbers probe ([h3ckman/ViewportKit#38](https://github.com/h3ckman/ViewportKit/issues/38))

**Status:** Current; the probe's findings wait for the oracle's first run · **Updated:** 2026-12-19

How we learn what OpenSCAD does without reading its code ([clean room](clean-room.md)): OpenSCAD renders our files and others' in CI, and its answers become the numbers our engine must match, within forge `docs/plans/scad-engine.md` §4's tolerances. This is S0 of that plan.

## The pieces
| Piece | Where | What it does |
|---|---|---|
| Corpus manifest | [`spec/scad/corpus.toml`](../../spec/scad/corpus.toml) | Third-party files: source, pinned commit, path, SHA-256, licence, phase, what each exercises |
| Fetch | [`scripts/scad-oracle-fetch.py`](../../scripts/scad-oracle-fetch.py) | Fetches each source at its commit into a cache and checks every SHA-256, the licence files' too |
| Fixtures | [`spec/scad/fixtures/`](../../spec/scad/fixtures) | Our own small files (MPL-2.0), one per feature the first slice needs, and a marble-run look-alike |
| Numbers probe | [`spec/scad/probe/`](../../spec/scad/probe) | Our own files that `echo` OpenSCAD's numbers bit by bit |
| Drivers | [`spec/scad/drivers/`](../../spec/scad/drivers) | Our own top-level files for libraries that draw nothing alone (threads-scad) |
| Measuring tool | `scad-measure`, in [`rust/crates/viewportkit-scad-oracle`](../../rust/crates/viewportkit-scad-oracle) | Reads an STL or 3MF, welds it, prints volume, surface, bounds and pieces as JSON |
| Runner | [`scripts/scad-oracle-run.py`](../../scripts/scad-oracle-run.py) | Renders every file, keeps its console lines in order, measures, times, writes `expectations.json` |
| The job | [`.github/workflows/scad-oracle.yml`](../../.github/workflows/scad-oracle.yml) | The only place OpenSCAD runs |

## The corpus
- **Third-party files are never committed.** The manifest pins each source by commit; a `git` source is fetched whole at that commit, since models include their own libraries; a `raw` source (OpenSCAD's `examples/`) one file at a time. Every listed file and every licence file is checked by SHA-256, so a changed file fails the fetch.
- **Licences:** permissive only, from forge research §5's list, each read in the source's own licence file at its commit on 2026-12-19:

  | Source | Licence | Commit |
  |---|---|---|
  | Gridfinity Rebuilt | MIT (two notices in one file, hence GitHub's NOASSERTION) | `910e22d` |
  | YAPP_Box | MIT | `aaf0dc7` |
  | threads-scad | CC0-1.0 | `7ff8eb1` |
  | scadqr | MIT | `a27e1fe` |
  | Round-Anything | MIT | `061fef7` |
  | BOSL2 | BSD-2-Clause | `e3d3317` |
  | OpenSCAD's `examples/` | CC0-1.0, in each file | `2127234` (the 2026.11-RC1 tag) |
- **The first slice** (plan §4): a 2×2 Gridfinity bin, YAPP's default box, an M8 bolt from threads-scad (through our driver), a 25-module QR code from scadqr's demo, and Round-Anything's demo. The marble run is our look-alike, fixture 45.
- **Later phases:** BOSL2's test files and std.scad (S4) are pinned but not rendered: S4's runner splits their `[[test]]` blocks. OpenSCAD's CC0 examples (S4) are rendered now, since they're cheap.
- **Our own files** aren't in the manifest. Each says what it exercises and its phase in its header; `// Oracle: echo` marks a file with no geometry, which is rendered to `.echo` instead of STL. 2D features are measured through a 1 mm `linear_extrude`, so a volume is an area.

## The measuring tool
`scad-measure <file>` reads any format `viewportkit-formats` reads (STL and 3MF from OpenSCAD), in millimetres with Z up, appends every part, welds exactly equal positions, and prints one line of JSON:

```json
{"format":"stl","parts":1,"triangles":12,"vertices":8,"volume":1000.0,"surface":600.0,
 "bounds":{"min":[0.0,0.0,0.0],"max":[10.0,10.0,10.0]},"pieces":1,"watertight":true}
```

- **Volume** is signed, positive when wound outward, in mm³; **surface** in mm²; **bounds** in mm, each the shortest decimal that reads back as the file's `f32` position (101.6, not 101.59999847).
- **Pieces** are connected surfaces after welding; two solids touching at one vertex count as one.
- **Exit status:** 1 with the reason on standard error when a file can't be measured, and 2 on a usage error.
- **Why a binary of its own:** it's glue between two crates (`viewportkit-formats` reads, `viewportkit-mesh` measures), it must never ship in the XCFramework, and S1's conformance runner can reuse it. It has no library API to keep stable.
- **Tests:** `cargo test -p viewportkit-scad-oracle`, on meshes of known volume: the format fixtures, and solids from the geometry core written as binary STL. They run with the workspace in `rust.yml`.

## The job
- **Triggers:** `workflow_dispatch`, and pull requests touching `spec/scad/**`, `scripts/scad-oracle*` or the workflow.
- **OpenSCAD:** the official Linux AppImage, pinned by name and SHA-256 in the workflow's `env`, checked with `sha256sum`, extracted (no FUSE) and run headless. 2026.11's final release isn't out yet: the pin is RC1 (2026-12-15), and moving to the final release changes three lines.
- **Fonts:** `fonts-liberation`, so `text()` uses Liberation Sans as the plan requires.
- **Each render:** `--backend Manifold`, binary STL, `--summary all`, any `-D` overrides from the manifest, and `OPENSCADPATH` set to the source's checkout for drivers. Ten minutes per file at most; a timeout is recorded, not fatal.
- **Artifacts:** `scad-oracle-expectations` (90 days) and `scad-oracle-meshes`, the STLs (14 days). The run's summary page has a table of every file.

**`expectations.json`** holds:
- `openscad`: the version line, the release file and its SHA-256, the back end;
- `generated`, the runner's platform and C library, and the manifest's SHA-256;
- `files`, one per render, in order: `id` (`probe/…`, `fixture/…`, `corpus/…`), `path`, `kind`, `phase`, `defines`, `exit_code`, `timed_out`, `render_seconds`, then `echo`, `warnings`, `errors` and `trace` (console lines in OpenSCAD's order), `measure` (`scad-measure`'s JSON, or `null` with `measure_error`), `openscad_summary` (its own `--summary` JSON) and `log_tail`.

**After a run:** its `expectations.json` is reviewed and committed as `spec/scad/expectations.json`, S0's "expectations committed as numbers". From then on a run that differs is a change to explain.

**Locally:** run the fetch (`./scripts/scad-oracle-fetch.py`, into `$TMPDIR/scad-corpus`) and `scad-measure`. Never OpenSCAD: the runner takes any `--openscad` binary only so CI can pass the AppImage.

## The numbers probe
The plan's AD-5 makes our numbers portable (`libm`, degree trig exact at multiples of 90°), and its `ECHO` rule counts last-bit differences from OpenSCAD's own math library rather than failing them. The probe shows what OpenSCAD's numbers are, bit by bit:
- **[`_exact.scad`](../../spec/scad/probe/_exact.scad):** spells a number's sign, exponent and 53-bit significand as small integers, which `echo` prints exactly, using only halving, doubling, `floor` and subtraction, which are exact whatever the math library;
- **[`trig.scad`](../../spec/scad/probe/trig.scad):** `sin`, `cos`, `tan` at 0, 30, 45, 60, 90, 180, 270 and 360°, negatives, `-0`, and huge angles up to 1e300, with the signs of zeros (`1 / x` gives `inf` or `-inf`);
- **[`inverse-trig.scad`](../../spec/scad/probe/inverse-trig.scad):** `asin`, `acos`, `atan`, `atan2` at special values, `PI`, and whether radians come back as exact degrees (`acos(-1) == 180`);
- **[`echo-format.scad`](../../spec/scad/probe/echo-format.scad):** how `echo` and `str` print integers, tiny and huge numbers, `-0`, many digits, rounding boundaries, `nan` and `inf`, lists, ranges and functions;
- **[`ranges.scad`](../../spec/scad/probe/ranges.scad):** inexact steps (`[0:0.1:1]` and others): how many elements, and the last one's bits. [`ranges-degenerate.scad`](../../spec/scad/probe/ranges-degenerate.scad) holds zero, NaN and reversed steps alone, so a hang costs nothing else;
- **[`rands.scad`](../../spec/scad/probe/rands.scad):** seeded values and their bits, counts, and whether a seed carries over to the next call;
- **[`powers.scad`](../../spec/scad/probe/powers.scad):** `pow` and `^`, `exp`, `ln`, `log`, `sqrt` at edge values, and the signs of `min`, `max`, `abs`, `round`, `floor` and `ceil` around zero.

### What the probe found
*To fill after the oracle's first run.* For each group: which library the bits match (glibc's, `libm`'s, correctly rounded, or none), checked by recomputing each value in Rust with `libm` and with the runner's own C library; the angles at which OpenSCAD is exact beyond multiples of 90°; the signs of zeros; `echo`'s format rules as found; the range rule; and whether `rands` matches a known generator. The plan's §10 asks "which math library OpenSCAD uses" and "how often `libm` and glibc differ on the corpus's own calls": the answers go here, and into forge's plan through the generators manager.
