# Guide screenshots

Use real egui/wgpu captures of practice scenes. Capture a panel when the controls matter, or the full window for navigation and spatial results. Keep controls readable. Do not paint over screenshots or generate them with AI. Earlier checked-in captures used glow; regeneration now uses wgpu.

A dagger (†) marks an older interface kept for historical comparison. Leave those frames out of current walkthroughs until a replacement has been checked.

## Regenerate

On Linux with Rust and Mesa Vulkan installed, run from the repository root:

```sh
flock -n "$HOME/.cache/codex-build.lock" env CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 bash scripts/update-doc-screenshots.sh
```

After the script finishes:

1. Review the selected PNGs in this folder and the extra frames in the temporary directory printed by the script.
2. Check that guide steps, labels and captions still match. Keep the theme consistent.
3. Update the inventory below when captures change.

The script uses software rendering and defaults to two Mesa threads. It copies selected PNGs only after **all capture tests pass**, and exports the two sample reference images into `docs/examples/`.

## Refresh one workflow

If the batch stops, use the failing test name and its output variable from [the script](../../scripts/update-doc-screenshots.sh). For example, to inspect Tube on its own, run these commands from the repository root.

```sh
unset CLAY_GUIDE_SKIP_IMAGES
frames=$(mktemp -d)
CLAY_GPU_SOFTWARE=1 LP_NUM_THREADS=1 CLAY_GUIDE_PREVIEW="$frames" \
  flock -n "$HOME/.cache/codex-build.lock" cargo test -j 1 --locked --lib tube_brush_offscreen_review -- --ignored --test-threads=1
ls "$frames"
```

Compare `01-tube-point-placement.png` and `02-tube-applied.png` with the steps before copying them to `tube-preview.png` and `tube-applied.png` respectively. A saved frame only shows that step. Check the test result separately and confirm the filter ran the intended test.

For material examples, use `material_examples_manual_capture` with the same environment. Check the preset names in `materials.json` before replacing the images. The numbered files use zero-based positions in `Material::examples()`, even when the panel shows Default clay first.

See [Development](../development.md#update-guide-screenshots) for prerequisites and [documentation style](../documentation-style.md#make-every-screenshot-answer-a-question) for composition and review guidance.

## Captures reused from review evidence

Follow these images in the guide before replacing them. Keep the original review files intact.

| Task | What to check |
| --- | --- |
| [Compare smooth and linear Divide](../guide/edges.md#control-subdivision-smoothness) | [Rounded level](../qa/evidence/unified-divide/900-smooth.png) and [linear level](../qa/evidence/unified-divide/900-linear.png) |
| [Opacity rendering](../guide/textures.md#emission-opacity-and-specular-maps) | [Cutout](../qa/evidence/opacity-rendering/followup/opacity-900-cutout.png) and [Transparent](../qa/evidence/opacity-rendering/followup/opacity-900-transparent.png) |
| [Restore Shape](../guide/sculpt-layers.md#try-a-reversible-repair) | [Recording destination](../validation/restore-shape-short-2026-12-16/after-recovery-640.png) and recovery buttons |
| [Capture vertex colour](../guide/textures.md#capture-vertex-colour) | [Different source and UV levels](../qa/evidence/paint-subdivision-texture/paint-level-capture-false-before.png) |
| [Bake maps](../guide/detail-baking.md#try-one-ridge-before-baking-a-whole-sculpt) | [Missing UV warning](../qa/evidence/textures-workspace/workspace-bake-700x555.png) |
| [Export textures](../guide/texture-export.md) | [Map sources and output plan](../qa/evidence/texture-workflow-batch/ui/bundle-file-plan-700x555.png) |

The earlier `texture-bake-controls.png` shows the retired Clay Form panel. Keep it as historical evidence only.

## Inventory

The script refreshes a selection of images. For other captures, use the
listed test or update them separately. Keep comparison frames together
even when the guide shows only one result.

| Images | What they explain | Capture test |
| --- | --- | --- |
| `path-ring.png` | [Ring around a cylinder](../guide/paths.md#draw-a-ring-with-one-pen-drag) | `one_drag_ring_authoring_offscreen_preview` |
| `airbrush.png`, `texture-spray-controls.png` | [Compare continuous paint and dots](../guide/textures.md#paint-on-the-surface) | `paint_modes_offscreen_review` |
| `modeling-region-fuse-selection.png` | [Neighbouring faces for one tunnel](../guide/extrusion.md#construct-a-region) | `modeling_region_fuse_offscreen_review` |
| `precision-selection-growth.png`, `precision-snap-preview.png` | [Grow/shrink selections](../guide/components.md#grow-and-shrink-a-component-selection) and [explicit source/target snapping](../guide/components.md#snap-components-to-a-precise-target) | `precision_modeling_offscreen_review` |
| `camera-overwrite-1100.png` | [Saved-camera framing and overwrite confirmation](../guide/navigation.md#roll-and-saved-cameras) | `saved_cameras_offscreen_review` |
| `surface-keep.png`, `surface-replace.png`, `progressive-rotation.png` | [Selected-face surface arrays and signed per-copy rotation](../guide/instances.md#cover-selected-faces-with-a-captured-part) | `surface_array_controls_offscreen_review` |
| [Guided retopology comparisons](../validation/guided-retopology/README.md) | Matched cylinder and bulb wireframes with the path and painted density controls | `guided_retopology_offscreen_review` |
| `mesh-capacity.png` | [Mesh capacity](../guide/workspace.md#change-mesh-capacity): saved limits, active session limits and restart notice | `gpu_mesh_capacity_settings_capture` |
| `alien-cone-head-workspace.png` | Earlier README capture: alien head with teal material and three-point lighting | User-supplied application screenshot; retained reference |
| `head-sculpt-workspace.png` | [README lead image](../../README.md): a teal bearded head sculpt with the material and colour strip, brush library and mesh management controls | User-supplied application screenshot; not generated by the capture script |
| `alpha-library.png`, `alpha-editor.png`, `alpha-surface-stencil.png`, `alpha-adaptive-spiral.png`, `alpha-stencil-controls.png` | [Reusable image alphas and a placed surface stencil](../guide/sculpting.md#create-and-reuse-an-image-alpha) | `alpha_library_stencil_offscreen_review` |
| `submodel-delete.png`, `submodel-delete-confirmation.png` | [Deleting a selected hidden reference submodel](../guide/submodels.md#delete-a-submodel) | `delete_submodel_offscreen_review` |
| `detail-projection-preview.png` | [Reference-to-target detail transfer with match feedback before Apply](../guide/retopology.md#recover-detail-after-remeshing) | `detail_projection_offscreen_review` |
| `modeling-separate-fuse-result.png` | [Nonadjacent faces fused into separate tunnels in one edit](../guide/extrusion.md#construct-a-region) | `modeling_region_fuse_offscreen_review` |
| `modeling-cell-notch.png`, `modeling-face-cell-notch.png` | [One-cell notch and recess cut from a grid edge or face](../guide/extrusion.md#cut-a-one-cell-notch) | `project_file_offscreen_review` |
| `modeling-cut-one-cell-preview.png`, `modeling-fuse-contact-preview.png` | [Cut one cell](../guide/extrusion.md#cut-a-one-cell-notch) and [Extrude and fuse](../guide/extrusion.md#construct-a-region) viewport previews | `modeling_cut_and_fuse_offscreen_review` |
| `modeling-region-fuse-result.png` | [Connected faces fused into one open tunnel](../guide/extrusion.md#construct-a-region) | `modeling_region_fuse_offscreen_review` |
| `modeling-boundary-join.png` | [Joining adjacent holes and opening exterior notches across depth loops](../guide/extrusion.md#push-through-to-make-a-tunnel) | `modeling_boundary_join_offscreen_review` |
| `modeling-selection.png`, `modeling-extrusion-preview.png`, `modeling-tunnel.png`, `modeling-loop-preview.png`, `modeling-loop-drag.png` | [Component groups, extrusion previews, and matching-face tunnels](../guide/components.md#pen-modeling) | `modeling_workflow_offscreen_review` |
| `edge-loops-before.png`, `edge-loops-after.png` | [Support loops around an open hole](../guide/edges.md#add-support-loops-around-a-hole) | `edge_tools_offscreen_preview` |
| `crease-smooth-before.png`, `crease-smooth-after.png` | [Smoothness with and without creases](../guide/edges.md#control-subdivision-smoothness) | `edge_tools_offscreen_preview` |
| `crease-selection.png` | [Select and remove creases](../guide/edges.md#select-edges-and-loops) | `edge_tools_offscreen_preview` |
| `thickness-modifier.png` | [Rim loops and rim creases](../guide/edges.md#add-loops-and-creases-to-thickness) | `edge_tools_offscreen_preview` |
| `first-sculpt-before.png`, `first-sculpt-after.png` | Basic Standard stroke with a consistent camera (retained capture; the [first sculpt tutorial](../guide/getting-started.md) now makes a moon) | `guide_workflows_offscreen_preview` |
| `brush-reset-before.png`, `brush-reset-after.png` | [Reset](../guide/sculpting.md#example-reset-an-experimental-brush) changes settings but keeps the name | `guide_workflows_offscreen_preview` |
| `mirror-before.png`, `mirror-after.png` | [Replace one half from the other](../guide/transforms.md#mirror-one-side) with a consistent camera | `mirror_guide_offscreen_preview` |
| `symmetry-stroke.png` | [One input stroke, two mirrored marks](../guide/sculpting.md#symmetry) | `guide_workflows_offscreen_preview` |
| `adaptive-settings.png` | [Adaptive detail settings](../guide/sculpting.md#snake-brush-and-adaptive-sculpting), with the separate Decimate brush selected | `smooth_decimate_offscreen_review`, `cleanup-decimate-controls` |
| `smooth-pull-before.png`, `smooth-pull-after.png` | A short Snake pull smoothed back into the surface with fixed topology | `smooth_decimate_offscreen_review`, `cleanup-before` and `cleanup-smoothed` |
| `primitive-cube.png` | [Dimensions versus spans](../guide/submodels.md#parametric-primitives) | `guide_workflows_offscreen_preview` |
| `slice-trim-preview.png`, `slice-trim-result.png` | [Keep/remove preview and the resulting cap](../guide/construction.md#slice); the result is orbited to expose the cap | `guide_workflows_offscreen_preview` |
| `reference-images.png` | [Placement, locking, and opacity](../guide/references.md) using front/side ellipsoid studies | `guide_workflows_offscreen_preview` |
| `obj-import.png` | [Sample pyramid](../guide/files.md#example-import-the-sample-pyramid) with the original sphere hidden | `guide_workflows_offscreen_preview` |
| `recovery-dialog.png` | [Recovery controls](../guide/files.md#recovery-saves) in a focused window | `guide_workflows_offscreen_preview` |
| `menu-placement.png` | [Docked versus pinned controls](../guide/workspace.md#example-keep-frequently-used-controls-open) | `guide_workflows_offscreen_preview` |
| `view-orthographic.png`, `view-perspective.png` | [Projection comparison](../guide/navigation.md#perspective-view) | `perspective_view_offscreen_preview` |
| `detail-groove.png` | [A narrow fold with raised shoulders](../guide/sculpting.md#detail-brush) | `detail_groove_offscreen_preview` |
| `mask-lasso-preview.png`, `mask-lasso-result.png` | [Protection before/after release](../guide/selection.md#example-protect-a-region-with-a-lasso) | `gpu_lasso_preview_and_commit` |
| `hide-lasso-preview.png`, `hide-lasso-result.png` | [Hiding before/after release](../guide/selection.md#hide-with-a-lasso) | `gpu_lasso_preview_and_commit` |
| `rotation-controls.png` | [Rotation rings and the live angle](../guide/transforms.md#example-rotate-a-cube-and-keep-its-recipe) | `gpu_rotation_controls_and_primitive_regeneration` |
| `modeling-paint-selection.png`, `modeling-face-loop.png`, `modeling-edge-ring.png`, `modeling-edge-loop.png` | [Paint selection and loop patterns](../guide/components.md#select-faces-edges-or-vertices) | `modeling_selection_offscreen_review` |
| `modeling-symmetry-selection.png`, `modeling-symmetry-extrude.png`, `modeling-dissolve-before.png`, `modeling-dissolve-after.png` | [Symmetry and dissolving loops](../guide/repair.md#dissolve-selected-loops) | `modeling_symmetry_dissolve_offscreen_review` |
| `modeling-tap-repeat.png`, `modeling-milestone-inset.png`, `modeling-milestone-smooth.png`, `modeling-milestone-preset.png` | [Integrated construction, presets and smooth preview](../guide/components.md#keep-useful-tool-setups-and-inspect-the-smooth-result) | `modeling_milestones_offscreen_review` |
| `modeling-face-group-gap.png` | [Exact face selection groups](../guide/components.md#save-a-component-selection-as-a-vertex-group) | `modeling_face_group_gap_offscreen_review` |
| `modeling-point-split.png`, `modeling-point-tube.png`, `modeling-edge-construction-preview.png`, `modeling-face-split.png` | [Edge, point and face-center construction](../guide/extrusion.md#construct-from-edges-points-and-face-centers) | `modeling_component_construction_offscreen_review` |
| `relax-brush-wire-before.png`, `relax-brush-wire-after.png`, `relax-brush-controls.png` | [Paint local surface-preserving redistribution](../guide/sculpting.md#redistribute-polygons-with-relax) | `relax_brush_manual_capture` (manual only) |
| `modeling-new-mesh-warning.png`, `modeling-move-gizmo.png`, `modeling-scale-gizmo.png`, `modeling-rotate-gizmo.png` | [Modeling initialization and selection-local transforms](../guide/components.md#shared-targets-and-component-transforms) | `modeling_transform_gizmo_offscreen_review` |
| `split-point-octagon-preview.png` | [Adjust and repeat eight-sided vertex patches](../guide/extrusion.md#construct-from-edges-points-and-face-centers) | `mesh_refinement_offscreen_review` |
| `relaxation-controls-preview.png`, `relaxation-wire-before.png`, `relaxation-wire-after.png` | [Redistribute stretched polygons while preserving the groove](../guide/mesh.md#relax-stretched-polygons) | `mesh_refinement_offscreen_review` |
| `material-copper.png`, `material-painted-stroke.png`, `material-warm-skin.png`, `material-ivory-wax.png` | [Example materials and a local paint stroke](../guide/materials.md) | `material_examples_manual_capture` |
| `create-face-applied.png`, `connect-vertices-applied.png` | [Manual face construction with Undo/Redo](../guide/repair.md#connect-vertices-and-create-faces) | `manual_topology_offscreen_review` |
| `modeling-topology-q-1100.png`, `modeling-selection-z-1100.png` | [Q topology shortcuts and Z component regions](../guide/components.md#select-many-components-with-a-region) | `region_selection_offscreen_review` |
| `delete-loop-options-1100.png`, `delete-loop-keep-surface-1100.png`, `delete-loop-leave-gap-1100.png` | [Delete loops while keeping the surface or leaving a gap](../guide/repair.md#delete-loops) | `delete_loop_offscreen_review` |
| `delete-vertices-options-1100.png` | [Delete selected vertices or faces](../guide/repair.md#slide-and-repair-topology) | `component_delete_offscreen_review` |
| `point-extrude-orthographic.png` | [Extrude a vertex connected by an edge](../guide/extrusion.md#construct-from-edges-points-and-face-centers) | `point_extrude_offscreen_review` |
| `partial-chain-bridge-applied.png` | [Bridge two partial boundary chains](../guide/repair.md#bridge-two-partial-boundary-chains) | `topology_regions_offscreen_review` |
| `face-region-selected.png`, `face-region-dissolve-applied.png` | [Flip or dissolve face regions](../guide/repair.md#flip-or-dissolve-face-regions) | `topology_regions_offscreen_review` |
| `move-snap-vertex.png`, `move-snap-edge.png` | [Weld a vertex or an edge](../guide/modeling.md) | `move_snap_weld_offscreen_review` |
| `extrusion-snap-vertex-false.png`, `extrusion-snap-edge-false.png` | Join an extrusion to existing geometry | `extrusion_snap_join_offscreen_review` |
| `detached-copy-faces.png`, `detached-copy-vertex.png` | Copy faces or a vertex separately | `detached_copy_offscreen_review` |
| `bevel-edge.png`, `bevel-vertex.png`, `chamfer-edge.png`, `chamfer-vertex.png` | Rounded bevels and flat chamfers | `component_bevel_offscreen_review` |
| `create-selected-face-edges-applied.png` | Create a face from selected edges | `create_selected_face_offscreen_review` (extra frame) |
| `adaptive-boundary-cap-preview.png` | [Inspect the cap](../guide/repair.md#slide-and-repair-topology) | `manual_topology_offscreen_review` |
| `tube-preview.png`, `tube-applied.png` | [Draw a tube](../guide/sculpting.md#draw-a-tube) | `tube_brush_offscreen_review` |

### Images maintained separately

| Images | Where to check them |
| --- | --- |
| `sketchotter-splash.jpg` | [README](../../README.md) and application branding |
| `quick-menu-pin.png` | [Pinned quick menu with left and right docking](../guide/workspace.md) |
| `workspace-selector.png` | [Default and named workspaces](../guide/workspace.md) |
| `transform-screen-space.png` | [Screen-aligned axes](../guide/modeling.md) |
| `lighting-controls.png`, `paint-focused-workspace.png`† | [Material examples, lighting and painting](../guide/materials.md) |
| `uv-texture-painting.png`†, `uv-island-controls.png`, `psd-uv-guide.png` | [Image painting, UV editing and external exchange](../guide/textures.md) |

## Example assets

[pyramid.obj](../examples/pyramid.obj) contains the imported sample. [Front study](../examples/front-study.png) and [Side study](../examples/side-study.png) are original renders of a scaled UV sphere, exported by the same model-icon renderer used in the app. They are input assets, not screenshots of controls.

The recovery screenshot uses an isolated temporary directory whose name may change between captures. Readers' workspace and project names can differ too.
