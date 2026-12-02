# Normal-map candidate validation — 2 December 2026

Historical slice evidence. Current capabilities and validation are described in
[complete bake validation](../complete-bake-2026-12-02/README.md).

Extends PR #230's read-only geometric capture with per-corner MikkTSpace normal
encoding, a separate Bake details review window, and transactional candidate
export. The [user guide](../../guide/detail-baking.md) documents the supported
workflow and limits. Issue #13 remains In progress.

## Focused CPU checks

Ran sequentially with the shared build lock, one compiler job, a disk-backed
Cargo target, test debug information disabled and incremental compilation off:

```sh
cargo test --locked -j 1 --lib detail_bake -- --test-threads=1
```

17 passed; the manual GPU capture is ignored by default. Coverage includes the
11 original capture/document checks plus normal orientation and mirrored UVs,
16-bit quantization, the inverse of nonorthogonal interpolated tangent bases,
padding without masking failures, cancellation, PNG round-trip, no-overwrite
export, changed-target rejection, incomplete-file cleanup, read-only history,
stale scene/settings results and cancellation followed by rebaking.

The 7 existing surface-projection regressions and 2 existing material/colour
bake regressions also passed against the final compiled test binary.

## Manual GPU review

The manual test is excluded from routine PR CI:

```sh
SKETCHOTTER_BAKE_REVIEW_DIR=/absolute/new/review-directory \
  cargo test --locked -j 1 --lib \
  ui::detail_bake::tests::detail_bake_manual_review \
  -- --exact --ignored --nocapture --test-threads=1
```

It uses a 1100×1000 offscreen window, exports an analytic slope in both normal
orientations with plain and mirrored UVs, captures the window, clicks Coverage,
and checks the Export control is visible and clickable without scrolling.
The capture and both click checks passed. Visual review moved export above the
image and kept Discard outside the scroll area. This capture used Intel HD
Graphics 620, Mesa 26.3.1 and Vulkan.

![Normal candidate window](normal-review.png)

![Coverage view](coverage-review.png)

## Independent Blender check

```sh
blender --background --factory-startup --threads 1 --python-exit-code 1 \
  --python scripts/review-normal-bake.py -- /absolute/review-directory
```

Blender 5.3.0, Cycles CPU, one sample and one render thread. Four cases cover
OpenGL/DirectX and plain/mirrored UVs. The receiving mesh is read from the exported
OBJ, retaining UVs, triangles and explicit normals. PNGs are loaded as Non-Color
data; DirectX green is inverted before the Tangent Space Normal Map node.

Blender independently generates target tangents and decodes the map against the
analytic source `z = 0.1x + 0.2y`. It also renders normal-as-emission for source
and baked target and compares the central 32×32 pixels. The latter compares
rendered values with rendered values, avoiding an assumption that Blender's
colour output is a raw vector diagnostic. Thresholds were 0.001 per component.

All four cases passed. Maximum decoded normal component error was
0.000007608; maximum rendered emission component difference was 0.00002724.
Full figures and the renderer version are in
[blender-normal-review.json](blender-normal-review.json).

## Limits

These are small planar analytic fixtures, not artist acceptance. The UV lighting
view does not establish 3D seam continuity or silhouette reconstruction. Curved
seamed organic/hard-surface assets, smoothed source normals, a full 3D comparison,
antialiasing, saved bake settings and displacement/float output remain.
MikkTSpace generation and image encoding/flush stages are bounded but do not
provide an internal cancellation callback. Review caps are 1024² and 100,000
target triangles. Full tests, lint and configured GPU regressions remain with CI.

The dependency inventory was regenerated offline with cargo-about 0.9.3 and the
existing reviewed overrides. The two added MIT records and the original
Mikkelsen notice were retained; existing records were unchanged. Notice hash
verification passed.
