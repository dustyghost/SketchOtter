# Sculpt hole sealing

Local implementation for #228; shared cap quality work contributes to #125.
This does not close either issue's full acceptance checklist. PR #225 already
shipped Modeling cap previews, Basic, Quad-oriented, Adaptive, and Grid Fill.
Those controls remain the Modeling baseline.

The quad-oriented follow-up is documented in [Quad-oriented Sculpt hole repair](quad-solver.md).
The validation below records the original Adaptive slice; follow-up evidence is
recorded separately.

## Artist workflow

In Sculpt, open the Mesh panel and choose **Seal holes**.
Detection reads actual edges of the active submodel, including hidden faces, so
visibility, masks, and selections cannot invent openings. Numbered rim lines
show through the model. Orbit to inspect the far side; yellow rims are included
and teal rims excluded. Click a rim or its checkbox, or use All holes / None.
Perimeter is the sum of rim edge lengths in model units; there is no small-hole
filter or implied millimetre conversion.

Choose **Preview repairs**. Every opening reports Ready, Rejected (with a reason),
or Left open by choice. Inspect the shaded patch and viewport Wireframe; use
**Show original openings** for comparison. Spacing is a percentage of the median
rim edge length: lower values add triangles locally. Interior smoothing moves
only newly created vertices, with a bounded step. Changing choices or settings
invalidates the draft. Apply accepted repairs commits exactly that draft in one
**Seal holes** Undo step. Cancel, the window close button, or Escape discards it.
Detection and preview run in a cancellable background worker. Changing the active
mesh, model, stack, entering Modeling, or symmetry invalidates the operation.

## Geometry and attributes

Patches use the existing welded adaptive cap builder, with projected ear clipping,
interior refinement, local edge improvement and bounded interior fairing. The
original vertices, faces and rim edges stay fixed. Sculpt allows curved rims
beyond Modeling's 5% depth tolerance, up to 50% of span (span is the greatest
vertex distance from the first rim vertex; depth is measured along the rim's
area normal). The projected rim must be simple. This estimates a piecewise
surface from the rim, not the original missing shape, nor guaranteed tangent
continuity. Review creases/pinching before continuing a detailed sculpt.

The builder rejects collapsed/crossing outlines, over-deep rims, invalid seams,
non-manifold/ambiguous surfaces, duplicate or degenerate faces, and intersections
between patches and retained geometry, including thin opposing sheets. Candidate
intersection work is bounded. It rejects a hole independently before Apply;
previously accepted patches remain visibly represented in the preview. Remaining
openings are counted separately. Zero remaining rims is not a proof of an
intersection-free, outward-oriented solid: existing distant self-intersections
are not scanned by this workflow.

Masked rim vertices (any positive weight) and rims touching hidden/group-hidden
faces are rejected. There is no protection override or fairing of source vertices.
Symmetry does not duplicate repairs: include each real opening explicitly. Other
submodels and intentional openings remain unchanged. New vertices interpolate
mask, material/colour values and vertex-group weights from the source seed
triangle. Existing attributes, hard shading edges and UV corners remain; added
faces use group 0, are visible and start unmapped for custom UVs. No new creases
or custom UV layout is inferred.

Use one editable sculpt subdivision level. For primitives choose Convert to
sculpting mesh; for attached arrays use Edit source or Make editable. Apply or
disable Thickness. To choose a stored sculpt level explicitly, select it and use
Delete lower levels / Delete higher levels before repair; this workflow never
discards a stack. Dynamic/adaptive sculpt settings are preserved on Apply.
No global remesh runs automatically.

## Manual artist checklist

- Open a mixed/quad sculpt with a puncture and a larger curved/concave hole.
  Detect in Sculpt; orbit behind it, exclude an intentional opening, then preview.
- Inspect shaded and wireframe results, compare the original, and try coarser and
  denser spacing. Confirm the seam uses shared vertices and the surrounding detail
  stays fixed. Reject an unsatisfactory inferred shape by cancelling.
- Confirm masks and hidden faces reject affected repairs; try a thin sheet crossing
  the proposed patch and check its rejection is shown before Apply.
- Apply, Undo, Redo, save and reopen. Check the other submodel and excluded hole.
  Brush and Shift-smooth across each repaired seam; judge continuity and density.
- Close the final valid hole, inspect for other defects and try an explicit supported
  Dynamic mesh → Remesh now. Inspect its separate topology/detail trade-offs.
- Escape during detection/preview; change submodel or geometry before Apply and
  confirm no stale draft enters history. Try an already closed mesh and None.

## Staged acceptance

Broader reconstruction of overhanging/projectively ambiguous rims, fitting tangent
continuity to nearby surface, decimation/error controls and improved density
transitions remain future work. Brush/smooth artistic acceptance, remesh suitability
and broader production model coverage require separate evidence. #125 retains its
separate Modeling strategy/quality acceptance; this change does not re-deliver
its already merged features. No #178 performance or #13 baking changes are included.

## Local validation — 6 December 2026

Base: `origin/main` at `3e56c433e310d0351c036661de886c7d198b0f47`.
Branch: `feat/228-sculpt-seal-holes`. Isolated checkout:
`/home/mark/source/sketchotter-seal-holes`.

| Check | Result |
| --- | --- |
| Repair/workflow tests (`repair::`) | 9 passed |
| Existing manual topology tests | 12 passed; existing manual Vulkan review left ignored |
| Existing cap strategy, Grid Fill geometry, Modeling preview/history tests | 4 passed |
| New Sculpt Vulkan review | Passed; actual Mesh → Seal holes button, per-hole exclusion, comparison, Apply, Undo/Redo and viewport Inflate/Smooth strokes |
| Existing Grid Fill Vulkan review | Passed on flat and mildly curved fixtures; comparison, Apply and Undo |
| Formatting of changed Rust files; `git diff --check` | Passed |

Repair fixtures cover small triangle/quad punctures, uneven concave curved rims
beyond Modeling's tolerance, all-triangle and mixed surfaces, protection and
attributes, crossing rims and an intersecting thin sheet. Workflow checks include
no-op/closed meshes, cancelled workers, stale geometry/model/symmetry/options,
subdivision and editability prerequisites, unchanged other submodels, one-step
Undo/Redo, actual `.clay` save/load, final closed-surface validation, brush/smooth
dabs and explicit resolution-16 remeshing.

Builds used one Cargo compiler job and the shared
`/home/mark/.cache/codex-build.lock`, with RAM/pressure/host process checks.
An initial `cargo check --locked -j 1 --lib` passed; final test compilation also
checks the changed production code. Focused tests can be reproduced with:

```sh
flock -n /home/mark/.cache/codex-build.lock cargo test --locked -j 1 --lib repair:: -- --test-threads=1
```

Other focused filters: `manual_topology`, `boundary_cap`, `grid_fill_`, and
`modeling_boundary_preview_cancels_and_applies_as_one_edit`. After compilation,
these regressions were run from the generated test executable under the same lock.
The Vulkan reviews are ignored manual tests:
`sculpt_seal_holes_offscreen_review` and `boundary_grid_offscreen_review`.
Set `CLAY_GUIDE_PREVIEW` to the desired capture directory, and run with
`--ignored --test-threads=1 --nocapture`.

Renderer: software Vulkan, llvmpipe / LLVM 23.1.5 / Mesa 26.3.1. The first Grid
review stopped with exit 143 without an assertion report after the flat capture.
The retry passed with `LP_NUM_THREADS=2` and `CLAY_GUIDE_SKIP_IMAGES=1`, retaining
control interactions and GPU work while avoiding optional image copies. The new
Sculpt review saved and inspected shaded/wireframe and post-stroke captures.

The visible patch is welded and the excluded opening remains open. The
wireframe shows the coarse rim-driven triangulation; density transitions and
tangent continuity are still staged rather than artist-approved. Captures below
are synthetic fixtures, not production artist acceptance. Hardware GPU/native
window/stylus behavior, large-production-model cancellation latency, and broader
artistic quality remain unverified. Full suite/lint/configured GPU CI were left to
CI per repository instructions; no PR or remote branch was created.

![Curved concave repair preview](sculpt-seal-curved-shaded.png)

![The same preview with triangle wireframe](sculpt-seal-curved-wireframe.png)

![After actual viewport brush and smooth strokes](sculpt-seal-smoothed.png)

Dense Quad-oriented follow-up: [method, fixtures, results and limits](dense-rims.md).

Current opening default and Adaptive seed retry: [validation and limits](default-and-adaptive.md).
