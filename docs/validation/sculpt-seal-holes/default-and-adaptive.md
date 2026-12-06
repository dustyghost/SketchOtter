# Sculpt default and Adaptive triangles follow-up

Based on local dense-quad commit `4bb240109eb51892fc4e5b530533a4544f8a2e5f`.
Sculpt **Mesh → Seal holes** opens with **Quad-oriented** selected, including after
closing a previous explicit Adaptive session. **Adaptive triangles** remains in
the selector. Modeling `CapOptions` still defaults to Basic and its algorithms
and depth tolerance are unchanged.

## Scene identity and reproduced failure

At inspection, running PID **887658** resolved to the separate dense candidate's
`target/release/sketchotter`, with project argument
`local-228-dense-oay5846d/exact-working-copy.clay`. Its configuration root was that
candidate's private `config` directory. No recovery snapshot existed there.
The saved argument was read twice identically and copied to a new run directory;
it was byte-identical to the prior 546-edge master. **Unsaved current differences
cannot be independently verified.** No desktop input, saving, closing, live-file
writes or app-memory manipulation was used. This validation concerns the saved
project actually named by the running process, not an assumed new trim.

It contains **61,151 vertices, 60,877 logical faces, one 546-edge opening**.
The unmodified production repair path reproduced exactly:
`Rejected · The boundary would produce a folded or collapsed face` (0 repairs,
0 new faces/vertices, source mesh unchanged). A diagnostic using the original
projection and ear-cut construction found **49 of its 544 boundary-only seed
triangles** at or below the outward-area threshold. These are near-collinear or
stepped boundary runs; refinement and fairing never ran. The threshold was not
lowered, and no source corner is deleted to sidestep it.

## Repair behavior

Dense Adaptive rims (over 128 edges) now use the existing bounded constrained
layout with **triangle-only output**: every original edge is a constraint, exterior
faces are excluded, only interior heights are fitted, and quad matching is not
called. For small Sculpt rims the previous Adaptive path remains; if its initial
boundary-only seed fails, the same constrained construction can retry. If that
fails too, both the original seed reason and the specific constrained reason are
reported. Modeling never takes either Sculpt branch.

Spacing changes graded sample spacing and interior grid density. Coarse targets
reduce the grid budget; fine targets remain limited by the existing explicit
4,096 grid/32,768 triangulation-point and other dense budgets. The original fixed
rim cannot be subdivided or coarsened. Interior smoothing uses the existing
bounded, face-preserving fairing pass, restricted to new vertices. Final actual
render triangles are checked **after smoothing** against the unchanged dense
outward/nondegenerate/aspect-20 gate, followed by the normal welded-surface,
protection and collision checks. Unacceptable results reject rather than silently
switching topology or lowering safety thresholds. No new logical quads are added
in Adaptive mode.

## Verified geometry and workflow checks

Latest saved-scene Adaptive preview: **0 new quads, 6,998 standalone triangles,
3,227 interior vertices**, no remaining holes. Unoptimized preview **26.249 s**,
detection **3.624 s**, whole-process high-water RSS **110,568 KiB**, measured under
laptop memory pressure. These are test-build observations, not a release latency
claim. Before the fix the same saved source rejected in 7.560 s without adding
geometry; a repaired result does more work and these timings are not a speedup
comparison.

The full seam/Euler and exact-original-prefix checks pass: each original rim edge
gains exactly one oppositely wound cap render face, all original positions/faces
and attributes remain fixed, and `T = 546 + 2*3227 - 2 = 6998`. Closed-manifold,
collision/protection gates and actual final render winding/nondegeneracy pass.
A real `.clay` reload preserves the whole mesh and passes render assertions again.
The prior quad control remains **3,357 quads + 284 triangles**, 3,227 interior
vertices. Its entire reopened Project is exactly equal to the previous candidate,
including all mesh and attribute data; latest unoptimized preview **21.712 s**.

**22 repair/workflow tests plus the collinear-rim control pass.** Dense Adaptive
and Quads both exercise mid-computation cancellation, intersecting-sheet rejection
without partial geometry, attributes and unmapped new UVs. The app tests both
strategies through the worker entry point, option staleness, one-step Apply/Undo/
Redo and actual saved/reopened render meshes. Reopening-default and unchanged
Modeling Basic default assertions pass. Coarser spacing demonstrably reduces the
collinear control's triangle count; smoothing at 0/100 passes final render checks.
The 16 retained Modeling/cap/Grid Fill/preview regressions and folded-render-quad
regression also pass. Full-suite/lint/configured GPU CI remain for CI per repo
instructions.

The exact saved-scene software Vulkan UI reviews pass for the default Quads and
explicit Adaptive choices, including original comparison, Apply and Undo/Redo.
Adaptive preview became ready after **35.804 s while 137 frames rendered**;
Quads after **26.537 s while 145 frames rendered**. Shaded and wireframe captures
were inspected. These are offscreen production controls under software rendering,
not a native-window/hardware-GPU performance test. The small even/odd quad and
retained small Adaptive UI reviews also pass with their updated explicit selector
steps, making **four software Vulkan reviews** in this follow-up. Private scene/captures stay
outside source control.

## Acceptance and artist test

1. Open the new release with the new disposable saved-scene copy. Enter Sculpt
   **Mesh → Seal holes**: **Quad-oriented** must already be selected. Preview and
   compare the prior dense quad result, then Cancel.
2. Reopen: Quads must be selected again. Explicitly choose **Adaptive triangles**,
   then **Preview repairs**. Inspect real triangle counts, shaded shape, all fixed
   rim edges and triangle wireframe. Compare **Show original openings**.
3. Cancel without edits; repeat and **Apply accepted repairs**. One Undo reopens
   the hole and one Redo restores the exact preview. Save As a fresh `.clay`, reopen
   and inspect the rendered triangles; try Standard/Smooth across the seam.
4. Close and reopen Seal holes: the default is Quads again. No strategy change may
   apply an old preview. Unsafe or protected repairs must remain explicit rejections.

The separate native release is intentionally not opened over the user's window.
Native release latency, hardware GPU/stylus rendering, worst-case cancellation
latency and artist assessment remain unverified. Overhang/depth, geometric quality
and resource limits from [dense-rims.md](dense-rims.md) remain. This does not claim
all #228 or separate Modeling #125 acceptance criteria complete.
