# Dense fixed-rim Sculpt repair

This extends #228's Quad-oriented choice above the small solver's 128-edge
threshold. It does not raise the expensive small-layout search budget or switch
to Adaptive. Modeling strategies, other submodels and user files are unchanged. A later
[Adaptive retry/default follow-up](default-and-adaptive.md) reuses this layout
without quad pairing for dense Adaptive rims and for invalid small-rim seeds. No global remesh is used.

## Method and supported limits

The dense path normalizes the rim into its area-normal projection and constrains
every original edge using pinned Spade 2.15.1 constrained Delaunay triangulation.
Close inward samples and geometrically graded rows connect the exact dense rim
to a bounded interior grid. These samples are vertices, not forced radial strips:
concave steps can connect locally. A flood across unconstrained edges excludes
exterior faces. Original constraints and participation of every rim vertex are
checked again. Neither boundary splitting nor rim movement is permitted.

Only interior heights are fitted, using positive inverse-distance Laplacian
weights and a preconditioned conjugate-gradient solve (384 iteration maximum,
normalized residual/diagonal tolerance 1e-6). This fits a graph over the projection;
it does not promise surface tangent matching. Newly sampled attributes interpolate
the corresponding original rim segment; grid attributes use the nearest rim
segment. Existing attributes remain exact, added faces use group 0 and unmapped
custom UVs.

Quality-ranked triangle pairing and three bounded rounds of length-three
augmenting paths produce real logical quads on the cyclic dual graph. Modeling's
boundary-only tree matcher is never used with these interior vertices. A candidate
must have at least as many quads as standalone triangles. Mixed output is explicitly
labelled, including even rims; odd rims retain odd triangle parity. No triangle-only
result can be called a quad solution. Every actual final render triangle and both
halves of every quad pass the existing outward/nondegenerate/aspect gate after
fitting. Quad corner/twist checks, welded surface validation, protected-mesh checks
and bounded intersection checks remain fail-closed.

Budgets: 8,192 rim edges, 32,768 temporary triangulation vertices, 4,096 interior
grid candidates, 16 million grid-to-rim segment comparisons and 131,072 graded
sampling attempts. All large stages poll cancellation. Height fitting, mesh
capacity and the existing 30-million candidate intersection budget have explicit
rejections. The 8,192-edge cap is a resource ceiling, not a promise that every
shape passes. The dense path bypasses the small cap's quadratic outline gate.

Rims still need a simple, noncollapsed projection within the 50% depth/span limit.
Crossing/touching runs, overhangs, severe spacing changes, poor fitted faces,
nonconverged fits, obstructions and protected rims can reject with an actionable
reason. An extreme 2,048-edge jagged fixture (0.025 height jumps every 11 edges,
0.004 alternating radial jumps) fails the unchanged rendered aspect limit of 20;
the original mesh is returned exactly. Regularize the affected local rim, divide
the opening, or explicitly try Adaptive. Dense valid rims are not blanket-rejected.

## Focused validation

Measured on mark-laptop with one compiler job, the shared build lock and serial
tests. Times below are **unoptimized test builds**, including source detection for
the scaling table. Whole-process VmHWM includes source mesh/validation, not just
solver storage. Fixed budgets bound work and memory; they do not establish linear
runtime for every source mesh.

A stable read-only recovery copy identified by the previous test process ID
contained exactly 61,151 vertices, 60,877 logical faces and one **546-edge** opening.
Its depth/span was 16.62%, with 227 reflex projected corners; it was unsuitable for
a naive star/radial fan. The original recovery and running window were untouched;
private copies/screenshots are outside the repository.

Latest exact regression: detection **1.013 s**, preview **12.043 s**, **3,357 quads +
284 standalone triangles**, **3,227 new interior vertices**, whole-process high-water
RSS **114,528 KiB**. The result is deliberately mixed, not claimed all-quad.
`2Q + T = N + 2Vinterior - 2 = 6,998` holds. Every original rim edge gains exactly
one oppositely wound cap render face. Original vertex positions, triangles,
logical quads, masks, materials, hidden flags, groups and creases stay exact.
Closed-manifold and actual outward render-face assertions pass before save and
after a real `.clay` reload. The normal safety/intersection gates also run.

| Fixed rim edges | Detection + preview | Quads | Standalone triangles | New interior vertices |
| ---: | ---: | ---: | ---: | ---: |
| 256 | 1.528 s | 2,052 | 160 | 2,005 |
| 512 | 2.802 s | 2,993 | 334 | 2,905 |
| 1,024 | 4.933 s | 3,618 | 804 | 3,509 |
| 2,048 | 9.855 s | 4,833 | 1,782 | 4,701 |
| 2,049 | 10.032 s | 4,838 | 1,791 | 4,710 |

Scaling fixtures hold the same smooth curved, unevenly sampled shape at each
resolution; discontinuity frequency is not increased with sample count. This
process peaked at **50,296 KiB** RSS. Separate 512/513-edge jagged/stepped nonplanar
fixtures pass with exact seams and correct parity. A synthetic trimmed sphere
has 58,515 vertices, 58,264 logical faces and a 500-edge opening; it closes while
preserving far-side masks and hidden faces. An intersecting internal sheet rejects
without partial geometry. Mid-computation cancellation, asynchronous dispatch,
option-change staleness, Cancel, one-step Apply/Undo/Redo and `.clay` reload are
covered through the app repair entry point. Existing small-quad, Adaptive and
Modeling regressions are retained.

The software Vulkan review clicked the actual Sculpt controls on the exact copy,
showed the preview after 18.936 s while rendering 148 frames, inspected shaded
and polygon-wireframe captures, compared the original, applied and used Undo/Redo.
This is the production UI path in an offscreen harness, not a desktop-window or
hardware-GPU test.

Manual measurement commands (after building the focused test binary):

```sh
CLAY_DENSE_REPAIR_PROJECT=/absolute/private/copy.clay \
CLAY_DENSE_REPAIR_OUTPUT=/absolute/private/repaired-copy.clay \
cargo test --locked -j 1 --lib dense_quad_exact_recovery_review -- --ignored --test-threads=1 --nocapture
CLAY_DENSE_SCALING_OUTPUT=/absolute/private/scaling.json \
cargo test --locked -j 1 --lib dense_quad_scaling_review -- --ignored --test-threads=1 --nocapture
```

Use the shared build lock and memory preflight per AGENTS.md. Optional visual
capture: `dense_quad_holes_offscreen_review`, with `CLAY_DENSE_REPAIR_PROJECT`
pointing at a private copy and `CLAY_GUIDE_PREVIEW` a private output directory.

## Artist test

1. Open the disposable exact sculpt copy, choose **Sculpt → Mesh → Seal holes**,
   then **Patch topology → Quad-oriented → Preview repairs**. Check the numbered
   546-edge hole and real mixed counts. Inspect shaded curvature and polygon
   wireframe around the entire welded seam.
2. Toggle **Show original openings**. Cancel must leave the original untouched.
   Preview again and **Apply accepted repairs**; one Undo reopens, one Redo closes.
3. Save As a new `.clay` file, reopen and inspect both rendered quad halves. Try
   Standard/Smooth across the seam. Assess the mixed layout for your sculpt use.
4. In the separate even/odd disposable scene preview the 512/513-edge openings.
   Both can be mixed; the odd rim must explicitly say so. Compare Adaptive by
   selecting it yourself and generating a fresh preview.

Native release latency, hardware GPU rendering and an artist's assessment of the
exact sculpt remain manual acceptance criteria. The software-rendered UI review
is evidence for controls/preview/history, not hardware-driver coverage. More
regular all-quad layouts, tangent matching and overhanging/nonprojectable repairs
remain future work. Separate Modeling #125 strategies are not claimed complete.
