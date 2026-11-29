# Topology benchmarks

Run the manual CPU benchmarks from the repository root. They use the production
geometry entry points with deterministic fixtures and run outside routine CI.

```sh
CARGO_BUILD_JOBS=3 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
  cargo test --locked --features focused-retopology --lib topology_benchmark \
  -- --ignored --nocapture --test-threads=1
```

The initial run used base revision `a62f7ed` with this harness, Rust 1.99.0, and
the test profile above on a Linux x86-64 Intel Xeon Platinum 8573C cloud instance.

## Optimised Quads and Integer grid

Both methods receive the same closed input mesh. Optimised Quads uses remesh
resolution 16. Guided Retopology uses Integer grid with no guide curves and
requests the actual quad count produced by Optimised Quads. Compare the measured
output counts before interpreting quality or timings. The harness flags results
outside 10% of the reference count and prints solver errors for failed runs.

The report includes three CPU solve timings, summarized as median and maximum,
plus irregular quad valence and maximum sampled vertex-to-surface distance in
each direction. Vertex samples give a shape-preservation check with finite
coverage. Pole placement and edge flow still need wireframe inspection, and
viewport stalls need a desktop run.

### Initial quad results

| Fixture | Method | Quads | Irregular valence | Max output → input | Max input → output | Median / max (ms) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Icosphere | Optimised Quads | 1,092 | 139 | 0.03273 | 0.04579 | 7,262.60 / 7,399.91 |
| Icosphere | Integer grid | 1,045 | 8 | <0.00001 | 0.02814 | 853.39 / 889.96 |
| Torus | Optimised Quads | 544 | 65 | 0.04744 | 0.05958 | 2,785.60 / 2,799.19 |
| Torus | Integer grid | 531 | 14 | <0.00001 | 0.02463 | 1,280.20 / 1,312.64 |

Both pairs are within 5% by quad count. Integer grid had lower elapsed times,
fewer irregular vertices, and smaller sampled distances on both fixtures.
The focused test profile optimises the native retopology solver while leaving
the application crate unoptimised. Use the matched release-build timings below
for the speed comparison.

### Matched release-build comparison

Run the same command with `cargo test --release` to compile both geometry paths
with release optimisation. Set `CLAY_REVIEW_PROJECT=/path/to/sculpt.clay` to add
a saved project's primary mesh at its saved remesh resolution. The input must
be a closed visible surface suitable for both workflows.

| Fixture | Optimised Quads median / max (ms) | Integer grid median / max (ms) |
| --- | ---: | ---: |
| Icosphere | 1,352.78 / 1,508.83 | 748.32 / 890.84 |
| Torus | 462.33 / 467.96 | 1,303.49 / 1,371.47 |

Quad counts, irregular valences, and sampled errors matched the initial table.
Integer grid took 45% less time on the icosphere. Optimised Quads took 65% less
time on the torus, with higher sampled error and more irregular vertices on
that fixture. Keep Optimised Quads available for the demonstrated speed
advantage on this ring-shaped input.

### Saved sculpt and viewport

Generate the closed, asymmetric head fixture using Blender 4.3.2. The fixture
has 7,520 triangles and an Optimised Quads resolution of 24. It is a generated
sculpt-like input with facial features and ears.

```sh
blender -b --python docs/validation/topology-benchmarks/prepare-sculpt.py -- /tmp/head.clay
CLAY_REVIEW_PROJECT=/tmp/head.clay CLAY_GUIDE_PREVIEW=/tmp/topology-viewport \
  cargo test --release --locked --lib topology_viewport_timing_offscreen_review \
  -- --ignored --nocapture --test-threads=1
```

The manual viewport test orbits the same source at 800 × 600, records 20 warm
idle frames per workflow, and measures each completed offscreen frame from
camera update through waited GPU submission while the worker runs. Dispatch
time is recorded separately. The final wireframes use the same camera. Set
`CLAY_GPU_SOFTWARE=1` to use a Vulkan software adapter where available. The
offscreen measurement excludes desktop presentation and display vsync.

Release offscreen run on the same Intel Xeon Platinum 8573C instance with
Mesa 25.0.7 llvmpipe, Linux x86-64. The two outputs were within 5.3% by quad
count. Times are wall-clock milliseconds and use one run per workflow.

| Method | Quads | Dispatch | Job total | Busy frames | Idle p50 / p95 / max | Busy p50 / p95 / max |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Optimised Quads | 1,872 | 0.24 | 2,048 | 122 | 13.77 / 15.38 / 15.42 | 16.07 / 23.24 / 38.96 |
| Integer grid | 1,774 | 0.51 | 2,805 | 147 | 15.88 / 20.37 / 23.93 | 18.44 / 23.24 / 27.97 |

| Optimised Quads | Integer grid |
| --- | --- |
| ![Optimised Quads wireframe](optimised-quads.png) | ![Integer grid wireframe](integer-grid.png) |

The CPU geometry runs on this saved head gave 56 irregular vertices and a
0.03214 maximum sampled input-to-output distance for Optimised Quads, compared
with 8 and 0.01258 for Integer grid. Median CPU time was 1,549 ms and 2,089 ms,
respectively, over three runs per method.

At the same view, the Integer grid wireframe has more continuous rows across
the forehead and cheek. The Optimised Quads wireframe has tighter changes in
edge direction around the upper face and side of the head. Both retain the
major silhouette features from this view. Optimised Quads completed the overall
job sooner, and busy-frame p95 was nearly identical. Keep both workflows
available. Artist-authored input and physical viewport presentation remain
outside this offscreen comparison.

As an additional probe, the Stanford Bunny `bun_zipper_res2` scan was normalized,
closed with Blender's 0.045-unit voxel remesh, smoothed three iterations, and
reduced to its largest connected component (21,428 triangles). Optimised Quads
rejected nearby sheets at both resolutions 24 and 40, leaving the source
intact. Integer grid also returned no valid layout at an exploratory target of
1,900 quads. A matched comparison was unavailable for this preparation of the
scan. [Stanford 3D Scanning Repository](https://graphics.stanford.edu/data/3Dscanrep/)

### Saved seed pod

Generate the second closed sculpt-like fixture with Blender 4.3.2. The seed
pod has five shallow ribs that turn around a tapered silhouette, 7,520
triangles, and an Optimised Quads resolution of 24. The generator stabilizes
triangle ordering while preserving winding. Two independent generations
produced byte-identical projects.

```sh
blender -b --python docs/validation/topology-benchmarks/prepare-sculpt.py -- /tmp/seed-pod.clay seed-pod
CLAY_REVIEW_PROJECT=/tmp/seed-pod.clay CLAY_GUIDE_PREVIEW=/tmp/seed-pod-viewport \
  cargo test --release --locked --lib topology_viewport_timing_offscreen_review \
  -- --ignored --nocapture --test-threads=1
```

Both workflows used the same project and Integer grid requested the 1,344
quads produced by Optimised Quads. The actual outputs were within 5.7% of one
another. The CPU figures are three release runs per workflow.

| Method | Quads | Irregular valence | Max output → input | Max input → output | CPU median / max (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Optimised Quads | 1,344 | 42 | 0.02365 | 0.02895 | 1,088.96 / 1,148.35 |
| Integer grid | 1,267 | 8 | <0.00001 | 0.00859 | 1,573.53 / 1,661.04 |

One 800 × 600 offscreen run per workflow used Mesa 25.0.7 llvmpipe on a Linux
x86-64 Xeon Platinum 8573C. The frame timings exclude desktop presentation.

| Method | Job total (ms) | Busy frames | Idle p50 / p95 / max (ms) | Busy p50 / p95 / max (ms) |
| --- | ---: | ---: | ---: | ---: |
| Optimised Quads | 1,316 | 78 | 13.60 / 14.30 / 15.20 | 16.35 / 20.37 / 28.99 |
| Integer grid | 1,993 | 98 | 16.07 / 20.85 / 21.97 | 19.29 / 27.28 / 41.18 |

![Seed pod wireframes at the same view, Optimised Quads on the left and Integer grid on the right](seed-pod-comparison.png)

Both layouts preserve the tapered silhouette from this view. Optimised
Quads redirects rows around the ribs, with irregular vertices across the
flanks. Integer grid carries longer rows over the ribs and places its
visible pole transitions near the ends. It also stays closer to the input
surface in the sampled distance checks.

Keep both workflows. Optimised Quads completed the seed pod sooner and had
lower busy-frame times in the offscreen run. Integer grid remains the
guided default for the more regular layouts and smaller sampled shape error
seen on both the head and seed pod.

## Local adaptive topology

The fixture adds distant disconnected cubes while keeping the edited cube, dab
position, and brush settings constant. The cases exercise refinement,
two overlapping mirrored refinement dabs, simplification, a dab that misses
the mesh, and a broader footprint. Each
repetition starts from a fresh fixture and applies eight topology updates with a
fresh frame budget for each dab. The timer excludes fixture cloning, validation,
brush deformation, display preparation, and rendering.

The first-dab report includes visits in the candidate broad phase and collapse
adjacency. Candidate vertex visits count both the coordinate-magnitude scan and
outcode classification. In the optimised path, adjacency vertex visits count
slot lookup preparation and the pass that sorts and deduplicates selected
neighbor lists. The visit counts exclude protection, exact membership checks,
and topology rewrites. Net vertex changes confirm the workload reaches refinement or
simplification. Phase timings cover the two instrumented functions.

### Initial adaptive results

Times are CPU-side wall-clock milliseconds for the adaptive topology operation.

| Case | Input triangles | First dab p50 / p95 (ms) | Subsequent dabs p50 / p95 (ms) | First-dab candidate face visits | First-dab adjacency face visits |
| --- | ---: | ---: | ---: | ---: | ---: |
| Split | 6,912 | 14.76 / 15.99 | 19.97 / 28.55 | 35,840 | 0 |
| Split | 27,648 | 34.14 / 37.02 | 26.87 / 63.29 | 139,520 | 0 |
| Split | 110,592 | 98.41 / 106.53 | 54.07 / 129.62 | 554,240 | 0 |
| Collapse | 6,912 | 4.58 / 4.71 | 4.14 / 4.69 | 6,912 | 6,912 |
| Collapse | 27,648 | 12.88 / 14.89 | 12.53 / 13.94 | 27,648 | 27,648 |
| Collapse | 110,592 | 50.36 / 58.50 | 46.22 / 58.35 | 110,592 | 110,592 |
| No edit | 6,912 | 1.06 / 1.19 | 1.03 / 1.22 | 13,824 | 0 |
| No edit | 27,648 | 4.15 / 5.32 | 4.21 / 5.32 | 55,296 | 0 |
| No edit | 110,592 | 17.00 / 19.42 | 17.19 / 20.78 | 221,184 | 0 |
| Broad | 6,912 | 35.30 / 36.47 | 47.75 / 87.96 | 35,840 | 0 |
| Broad | 27,648 | 52.77 / 62.35 | 66.18 / 125.91 | 139,520 | 0 |
| Broad | 110,592 | 118.78 / 142.79 | 135.55 / 185.60 | 554,240 | 0 |

At all three sizes the first local refinement added 256 vertices and the first
local collapse removed three. Candidate visits for the no-edit case and
adjacency visits for collapse rose exactly with input size. The measurements
establish a baseline for [#178](https://github.com/dustyghost/SketchOtter/issues/178).

### Release before/after comparison

The first optimisation enumerated conservative candidates in face order.
Split and collapse selection only reread those triangles. When one brush-box plane excludes every
vertex, candidate selection skips face traversal entirely. Collapse still
scans all faces to gather the full incident rings, but allocates adjacency
buckets only for candidate vertices and the neighboring vertices needed by
the fold check. Hidden geometry and masks still use their protection checks.

The table reports the median statistic from three alternating release runs per
version. Each run uses five fresh meshes per case with eight dabs each. The
baseline uses commit `4f36ce5`. Both versions ran on the same cloud instance.

| Case | Input triangles | First p50 before → after (ms) | First p95 before → after (ms) | Subsequent p50 before → after (ms) | Subsequent p95 before → after (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Split | 6,912 | 1.764 → 1.769 | 2.080 → 1.998 | 2.219 → 2.163 | 3.241 → 3.432 |
| Split | 27,648 | 3.266 → 3.372 | 3.663 → 4.124 | 2.868 → 2.678 | 5.222 → 4.928 |
| Split | 110,592 | 10.538 → 9.911 | 21.923 → 13.005 | 5.254 → 4.292 | 12.614 → 11.779 |
| Collapse | 6,912 | 0.355 → 0.347 | 0.590 → 0.484 | 0.346 → 0.331 | 0.441 → 0.476 |
| Collapse | 27,648 | 1.152 → 0.815 | 1.417 → 1.112 | 0.791 → 0.678 | 1.180 → 0.998 |
| Collapse | 110,592 | 4.469 → 3.470 | 5.516 → 3.537 | 2.899 → 2.164 | 4.330 → 2.959 |
| No edit | 6,912 | 0.059 → 0.019 | 0.072 → 0.020 | 0.058 → 0.019 | 0.088 → 0.048 |
| No edit | 27,648 | 0.255 → 0.075 | 0.354 → 0.101 | 0.250 → 0.074 | 0.343 → 0.165 |
| No edit | 110,592 | 1.086 → 0.300 | 1.440 → 0.302 | 1.111 → 0.296 | 1.437 → 0.358 |
| Broad | 6,912 | 3.700 → 3.813 | 4.213 → 4.478 | 5.154 → 5.357 | 7.321 → 7.285 |
| Broad | 27,648 | 5.517 → 5.616 | 6.540 → 5.916 | 6.725 → 7.023 | 8.874 → 8.729 |
| Broad | 110,592 | 12.435 → 11.897 | 13.258 → 12.714 | 13.258 → 12.074 | 17.158 → 17.651 |

On the largest mesh, the missed dab's candidate phase visited 0 faces, down
from 221,184. The collapse phase still visited all 110,592 faces, with adjacency
buckets for 239 vertices plus a flat index lookup for the mesh. First-dab
collapse adjacency took 1.109 → 0.349 ms in the recorded first-dab phase sample
(median of three runs). Median process peak RSS for the entire adaptive
benchmark was 27,112 → 26,116 KiB, measured in the test executable with mesh
export disabled. Small split and broad cases showed mixed timings.

Set `CLAY_ADAPTIVE_REVIEW_OUTPUT` to a directory to serialize one final mesh
per case and size after timing. The same export hook on the baseline and
optimised builds produced 12 byte-identical mesh pairs. Candidate classification,
adjacency gathering on a hit, and topology rewriting still have mesh-wide
work. Allocation counts and measured quad-adaptive and fixed-topology controls
remain for [#178](https://github.com/dustyghost/SketchOtter/issues/178).

### Collapse adjacency by face block

The candidate traversal collects the vertex-index bounds of each 128-face
block. The collapse halo and adjacency passes skip blocks whose bounds contain
none of the vertices they need. Face IDs and neighbor order are preserved. The
bounds are scoped to one collapse, so compaction, deformation, or history
cannot leave them stale. A block whose range overlaps a requested vertex is
scanned normally, including on meshes with scattered vertex IDs.

The first collapse's adjacency pass visited 1,024 faces at each of 6,912,
27,648, and 110,592 input triangles. Previously it visited every face. On the
110,592-face fixture, the instrumented adjacency sample was 0.078 ms, down from
0.349 ms in the prior release comparison. The first-dab p50 was 3.191 ms, down
from 3.470 ms, with candidate traversal now also building the block bounds.
These are local topology timings, and the new phase values are from one release
run. All 12 serialized benchmark outputs matched the prior geometry byte for
byte. Candidate classification and successful topology rewrites still visit
mesh-wide data.

### Adaptive candidate scans with symmetry

Candidate selection classifies each vertex for two active brush boxes and
stores the outcodes as two bytes. One traversal tests the face against both
boxes. Larger symmetry groups repeat in pairs and union the candidates in
face order. The exact footprint checks still decide whether to edit each
candidate.

The fixture keeps both mirrored dabs on the same cube while adding distant
cubes. The table compares baseline commit `bf616dc` with paired classification.
Each figure is the median statistic of three alternating release runs on a
Linux x86-64 Xeon Platinum 8573C. Candidate phase time is instrumented on the
first update. Total timings include the rest of the adaptive topology
operation.

| Input triangles | First candidate face visits | First candidate phase (ms) | First p50 / p95 (ms) | Subsequent p50 / p95 (ms) |
| --- | ---: | ---: | ---: | ---: |
| 6,912 | 71,680 → 35,840 | 0.184 → 0.117 | 2.28 / 2.70 → 2.18 / 2.78 | 4.20 / 5.49 → 4.14 / 6.41 |
| 27,648 | 279,040 → 139,520 | 0.717 → 0.462 | 4.12 / 4.93 → 3.71 / 3.89 | 5.62 / 7.37 → 5.32 / 7.07 |
| 110,592 | 1,108,480 → 554,240 | 3.278 → 2.107 | 11.64 / 13.55 → 10.23 / 10.86 | 12.54 / 15.97 → 11.10 / 14.36 |

All 15 final serialized meshes matched the baseline byte for byte, including
single-dab split, collapse, broad, and missed-dab controls. Single-dab face
visits were unchanged. The smallest mirrored fixture had mixed tail timings.
Vertex classification and topology rewrites still scale with total mesh
size. This is one measured reduction for
[#178](https://github.com/dustyghost/SketchOtter/issues/178).
