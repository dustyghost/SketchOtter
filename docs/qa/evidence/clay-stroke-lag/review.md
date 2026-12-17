# Clay level-4 CPU latency

Reported on a fresh New sphere: 301,058 vertices, 301,056 quads and 602,112
rendering triangles. The release app was saved and closed before profiling.
Baseline is PR #252 at b5dae694768c84ad894ebc9a816abb09767b8005.

The same laptop, without rebooting, ran the original and optimized libraries
with the same standalone harness and Rust 1.99.0 optimized build settings.
The baseline executable was linked before replacing the release library;
provenance JSON records each library hash and harness command.
`examples/clay_profile.rs` is the formatted, equivalent reusable harness.

Each of 32 cases runs six successful dabs: levels 3/4, Standard/Clay,
mesh/document path, symmetry off/on, and two trials. First-dab timings are
separate; the table summarizes the median of the two trial medians for the
remaining five dabs on the level-4 document path. Raw CSV retains all timings.

| Brush | Symmetry | Before | After |
| --- | --- | --- | --- |
| Standard | Off | 8.49 ms | 7.07 ms |
| Clay | Off | 305.85 ms | 18.55 ms |
| Standard | On | 10.71 ms | 10.23 ms |
| Clay | On | 310.80 ms | 31.06 ms |

All 32 output position fingerprints match. These are CPU dab timings, excluding
native input scheduling, rendering and presentation. They demonstrate the Clay
CPU bottleneck and its improvement, not a measured interactive frame rate.

Clay previously reconstructed logical polygons for every batch, building a
triangle hash map, used-face tree and per-face allocations on a pure quad mesh.
The fix uses existing logical sculpt-face enumeration for fully visible pure
quad/triangle topology. Mixed or hidden topology retains the original polygon
reconstruction once per batch. Dab-relative arithmetic and iteration order are
preserved; no resolution, sampling, memory or safety budgets are reduced.

## Focused validation

23 unique tests passed: nine Clay tests (six existing plus three new), three
sculpt-face tests, four overlap tests, three document Flatten tests and four
app Clay interaction/history tests. The strengthened visibility run repeats the
same nine Clay tests and is not counted again. Three unrelated manual visual
capture tests remain ignored. See the raw logs and guard JSON beside this file.

An independent original-body oracle checks exact float bits for planes and
actual Clay/Flatten strokes across pure quads/triangles, mixed topology,
reordered/alternate diagonals, masks, hidden triangles and hidden polygroups,
symmetry and tiny radii. Hidden fixtures explicitly change the sampled plane,
so visibility comparisons exercise contributing faces. Full attributes/topology
remain identical. A structural regression requires zero polygon reconstructions
on the fast path and only one per mixed/hidden symmetry batch.

App tests exercise pointer navigation, fixed/adaptive/mirrored strokes and
Undo/Redo contracts. No GPU or native input-latency pass is claimed. Rendering
and interaction controls are unchanged; manual responsiveness acceptance remains
for the updated native release. Full configured CI is required before merge.
