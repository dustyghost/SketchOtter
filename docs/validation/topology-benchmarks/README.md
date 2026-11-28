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
the application crate unoptimised, so the timings establish harness behavior
and should be repeated with equivalent optimisation before comparing speed.
Keep Optimised Quads available while [#133](https://github.com/dustyghost/SketchOtter/issues/133)
adds representative saved sculpts, wireframe inspection, and viewport stall
measurements.

## Local adaptive topology

The fixture adds distant disconnected cubes while keeping the edited cube, dab
position, and brush settings constant. The cases exercise refinement,
simplification, a dab that misses the mesh, and a broader footprint. Each
repetition starts from a fresh fixture and applies eight topology updates with a
fresh frame budget for each dab. The timer excludes fixture cloning, validation,
brush deformation, display preparation, and rendering.

The first-dab report includes visits in the candidate broad phase and collapse
adjacency. Candidate vertex visits count both the coordinate-magnitude scan and
outcode classification. Adjacency vertex visits count the outer loop that
sorts and deduplicates relevant neighbor lists. The visit counts exclude other
full-array loops, including protection, exact membership checks, and topology
rewrites. Net vertex changes confirm the workload reaches refinement or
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
Allocation counts, peak memory, quad-adaptive and fixed-topology controls, and
before/after comparison are still needed for that issue's full acceptance.
