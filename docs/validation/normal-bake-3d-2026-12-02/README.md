# Three-dimensional normal comparison — 2 December 2026

Historical slice evidence. Current capabilities and validation are described in
[complete bake validation](../complete-bake-2026-12-02/README.md).

Extends the [normal candidate review/export slice](../normal-bake-2026-12-02/README.md)
with a separate GPU comparison window. This advances issue #13; it does not
complete displacement or artist/independent-renderer acceptance.

## Implementation contract

All three views share the same orthographic camera, common scene bounds, light
and neutral material. The actual detailed source uses geometric face normals,
matching the current bake contract. The unmodified target and baked target use
identical target positions. The baked fragment shader samples the actual
16-bit image and reconstructs model-space normals from interpolated,
unnormalized per-corner MikkTSpace T/B/N and the declared Y sign.

The renderer bilinearly samples valid/padded RGB support. Failed samples remain
diagnostic colours, including failures touched by the filter footprint. Padding
has its own support mask; it never changes raw validity and remains uncovered in
coverage mode. The exported validity codes and image alpha are unchanged.

Snapshots are prepared in the existing cancellable candidate worker. Scene or
option changes close the comparison and release both snapshots and GPU resources.
The renderer is lazy and independent of the sculpt viewport buffers, camera,
authored textures and document history. Comparison is capped at 1,000,000 source
triangles, 100,000 target triangles and proportionally downscaled offscreen
buffers no larger than 3072×1536. An unsupported review size leaves the candidate
available for export and reports the review limit.

## Focused checks

Commands ran sequentially with the shared build lock and a disk-backed target;
compilation used one job, test debug info disabled, incremental compilation off,
and tests used one thread:

```sh
cargo test --locked -j 1 --lib detail_bake -- --test-threads=1
cargo test --locked -j 1 --lib normal_bake_comparison_pixels \
  -- --ignored --test-threads=1
```

19 focused CPU tests passed; the manual window capture remains ignored by
default. The GPU pixel regression and manual window interaction check also
passed. The focused CPU checks cover raw capture, normal/export regressions, history and
stale candidates, comparison snapshot geometry/common bounds, cancellation,
changed-target rejection, and aspect preservation under the resolution cap.
The pixel regression is included in routine GPU CI's interactions-b group.

GPU checks use actual readback pixels and cover both normal Y orientations,
plain/mirrored UVs, and regular/sRGB render targets. In each of eight cases,
source and decoded-target colour components differ by at most two byte values,
while the unmodified target differs visibly (over ten values in at least one
component). Further checks retain lit padding support without turning it into
green valid coverage, show missed hits in red, and release GPU state on discard.
These use a small analytic slope, not a claim of general asset equivalence.
The compiled-harness selector audit confirmed that the new regression resolves
exactly once in interactions-b, with no missing or overlapping existing selectors.

## Visual and interaction review

Opt-in captures, excluded from routine screenshot work:

```sh
SKETCHOTTER_BAKE_3D_REVIEW_DIR=/absolute/new/3d-review \
  cargo test --locked -j 1 --lib normal_bake_comparison_pixels \
  -- --ignored --nocapture --test-threads=1
SKETCHOTTER_BAKE_REVIEW_DIR=/absolute/new/window-review \
  cargo test --locked -j 1 --lib \
  ui::detail_bake::tests::detail_bake_manual_review \
  -- --exact --ignored --nocapture --test-threads=1
```

The curved fixture uses a 12×12-cell target and 72×72-cell source, with a curved
base and sinusoidal relief. The target has separated UV islands and mirrors the
second island. At 256², inward/outward bounds 0.3 and eight-pixel padding, visual
inspection shows reconstructed detail through the UV split while retaining the
lower-detail target's geometry. The coverage image retains the raw mask.

![Curved, seamed source and target comparison](curved-seamed-comparison.png)

![Coverage on the curved target](curved-seamed-coverage.png)

The window test clicks Coverage, Export and Compare in 3D, verifies pointer-driven
orbiting, then clears the candidate and checks that comparison state is released.
The original candidate/export tests continue to verify unchanged document history.
Captures used Intel HD Graphics 620, Mesa 26.3.1 and Vulkan.

![Actual comparison window](three-dimensional-comparison.png)

## Remaining limits

This is normal shading, not displacement or a reconstruction of the source
silhouette. Source normals remain geometric, sampling has no antialiasing, and
this renderer uses a neutral diagnostic material rather than the full scene
material stack. Curved/seamed independent-renderer measurements and representative
organic/hard-surface artist acceptance are still required. The prior planar
Blender checks remain valid evidence for orientation, not those later acceptance
criteria. Saved bake settings, custom cages and displacement/float output remain.
