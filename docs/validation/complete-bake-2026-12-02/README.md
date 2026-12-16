# Normal, bump and displacement review — 2 December 2026

Extends the earlier [normal export](../normal-bake-2026-12-02/README.md) and
[3D review](../normal-bake-3d-2026-12-02/README.md) evidence. See the
[current guide](../../guide/detail-baking.md) for the supported workflow.
This is technical validation, not artist acceptance or a claim that arbitrary
sculpts reconstruct without loss. Issue #13 stays In progress pending review
and merge.

## Contract

Normal output uses explicit target split normals and per-corner MikkTSpace
with either Y convention. Source normals are geometric or smoothed while
respecting hard edges. Capture supports one/four subpixel samples, retaining
failed-hit diagnostics and refusing unrelated UV-chart mixtures. Padding never
changes raw validity. A compatible outward cage changes the ray, not the scalar
displacement reference; scalar height stores its normal component.

Displacement uses signed model units along normalized interpolation of welded,
angle-weighted target vertex normals. Its explicit reference linearly refines
the current target triangles; it is not Catmull–Clark. Half EXR contains actual
F16 channels, full EXR F32, and integer PNG UNORM16. Float zero is neutral and
scale one; integer distance is `(sample - midlevel) * scale`. Unsupported or
folded reconstruction triangles retain their original reference positions and
are reported separately. Normal/bump/displacement encode full detail and are
compared separately.

## Focused checks

All heavy commands were serialized with the shared build lock. Local test
compilation used one Cargo job, test debug info disabled and incremental off;
tests ran with one thread. Full suites/lint/package checks are left to PR CI.

```sh
cargo test --locked -j 1 --lib detail_bake -- --test-threads=1
```

31 focused CPU tests pass. They cover source selection without scene edits, signed
capture and unrelated topology, thin/nearby sheets, misses/ambiguity, both
normal conventions and mirrored UVs, padding validity, antialiasing, smoothing,
cage validation, clipping/quantization, actual EXR channel types, export
transactions/cancellation, stale candidates, saved numeric settings, scene-input
reset and source-level snapshot parity with ordinary level switching. The
snapshot implementation avoids copying dormant subdivision levels. Seven core
projection and seven application projection/relaxation regressions also pass,
covering the shared source-selection path without running broad suites.

Two focused GPU checks pass on Intel HD Graphics 620 / Mesa 26.3.1 Vulkan:

```sh
cargo test --locked -j 1 --lib normal_bake_comparison_pixels \
  -- --ignored --nocapture --test-threads=1
cargo test --locked -j 1 --lib detail_bake_controls_interaction \
  -- --ignored --nocapture --test-threads=1
```

The pixel test covers both Y conventions, plain/mirrored UVs and regular/sRGB
outputs, padding versus raw validity, missed-hit colours, resource cleanup,
bounds wire, marker, bump's unchanged silhouette and displacement's changed
silhouette. The interaction test clicks Bake, Compare in 3D, bounds wire,
Displacement and the map's surface locator, while checking unchanged project
and history. Both are selected exactly once by interactions-b. The compiled
GPU selector audit passes: core 33, interactions-a 33, interactions-b 32.
Manual window capture additionally clicks Coverage/Export/Compare, orbits and
clears the candidate. Captures remain opt-in, outside routine screenshot work.

![Map review and reachable primary controls](map-review-window.png)

## Independent Blender 5.3.0 checks

Generate exports with the ignored manual fixtures and then run:

```sh
# Use a new disk-backed directory for every run; exports never overwrite.
SKETCHOTTER_BAKE_3D_REVIEW_DIR=/absolute/new/review \
  cargo test --locked -j 1 --lib normal_bake_comparison_pixels \
  -- --ignored --test-threads=1
SKETCHOTTER_DISPLACEMENT_REVIEW_DIR=/absolute/new/review \
  cargo test --locked -j 1 --lib detail_bake_displacement_export_review \
  -- --ignored --test-threads=1
SKETCHOTTER_DISPLACEMENT_REVIEW_DIR=/absolute/new/review \
  cargo test --locked -j 1 --lib detail_bake_hard_edge_export_review \
  -- --ignored --test-threads=1
blender --background --factory-startup --threads 1 --python-exit-code 1 \
  --python scripts/review-displacement-bake.py -- /absolute/new/review
blender --background --factory-startup --threads 1 --python-exit-code 1 \
  --python scripts/review-hard-edge-bake.py -- /absolute/new/review
```

Scripts load exported files, metadata, UVs and normals without importing
SketchOtter's reconstruction code. Numeric thresholds are analytic fixture
bounds: maximum dome distance <0.0015 model units, 64² ramp <0.003 (including
clamped border sampling), signed constants <0.0001, independent reconstruction
versus exported preview <0.00001, and hard-edge normals <0.05 degrees.

The hard-edge fixture is an L corner with a separate mirrored wall UV island,
a 0.05 welded-normal source offset, optional 0.15 cage, 128² output and four
subpixel samples. Blender generates its own MikkTSpace basis from explicit
imported split normals. Twelve interior samples per case cover both handedness
signs. With/without cage and both Y conventions all pass: maximum angular error
**0.000894 degrees**. This measures a controlled hard-edge fixture, not a whole
production prop. See [full normal measurements](blender-hard-edge-review.json).

Scalar fixtures cover `z = .05 + .1x + .2y`, constant +0.1875, constant −0.12345
and a curved dome `z = .45 exp(-4(x²+y²))`, each in all three precisions. The
nonsymmetric ramp checks row orientation as well as sign and scale. All twelve
exports pass. Dome measurements in model units:

| Precision | RMS | 95th percentile | Maximum |
| --- | ---: | ---: | ---: |
| Full float | 0.000131100 | 0.000330976 | 0.000680977 |
| Half float | 0.000133061 | 0.000328954 | 0.000718835 |
| Integer 16 | 0.000131100 | 0.000329836 | 0.000681523 |

Blender's independently displaced positions agree with the producer's preview
within 0.000000090 model units. The 64² ramp's worst error is 0.002347 at a
clamped border. Negative half-float maximum error is 0.000024122; the integer
negative case is 0.000003111. No sign reversal or silent range clipping occurs.
See [all scalar measurements](blender-displacement-review.json).

Blender Cycles renders use CPU, one thread, 16 samples, 256², orthographic
camera `(3, -0.1, 0.85)` aimed at `(0,0,0.15)`, scale 2.8, matched transforms,
a neutral material and shared sun. Images are Non-Color; there is no renderer
subdivision. Displacement uses the imported explicit reference normals, then
recalculates geometric shading. Source/displacement silhouette intersection over
union is **0.999056**. Target/normal and target/bump are **1.0**; target versus
true displacement is **0.876576**, demonstrating actual geometry change.

| Analytic source | Unchanged reference | Displaced reference |
| --- | --- | --- |
| ![Source](blender-source-render.png) | ![Target](blender-target-render.png) | ![Displacement](blender-displacement-render.png) |

## In-app visual evidence

The dome's source/target/reconstruction panes share one camera and common bounds.
The displaced result restores the bulge while normal and bump preserve the flat
reference's silhouette. These are diagnostic previews, not full scene materials.

![Normal comparison](normal-dome.png)

![Bump comparison](bump-dome.png)

![True displacement comparison](displacement-dome.png)

The curved sinusoidal fixture uses separated UV islands with one mirrored.
The 3D comparison retains fine shading detail across the split; raw coverage
remains available independently of padded lighting support.

![Curved seamed comparison](curved-seamed-comparison.png)

![Curved seamed coverage](curved-seamed-coverage.png)

## Remaining acceptance

Representative organic sculpt and multipart prop review by an artist remains.
The independent cases establish encoding, scale, hard-edge/mirror orientation
and controlled reconstruction; they do not establish arbitrary-asset accuracy.
Scalar displacement cannot recover overhangs/lateral detail. Custom cages must
retain target vertex order/topology. These fixtures used the then-current
1024² output cap. The current baker supports up to 4096² export within its work
and memory limits, as shown by the later
[native 2K/4K validation](../detail-bake-4k-2026-12-05/README.md). The
100,000-target-triangle and 500,000-refined-reference-triangle limits still
apply. AO, reusable export presets and channel packing remain #69 follow-ups.
