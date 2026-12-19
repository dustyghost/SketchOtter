#!/usr/bin/env bash
# Render synthetic example scenes through the real application/wgpu code.
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
capture_dir=$(mktemp -d "${TMPDIR:-/tmp}/clay-doc-screenshots.XXXXXX")
unset CLAY_GUIDE_SKIP_IMAGES
export CLAY_GPU_SOFTWARE=1
export LP_NUM_THREADS=${LP_NUM_THREADS:-2}
export CLAY_PERSPECTIVE_PREVIEW="$capture_dir/perspective"
export CLAY_DETAIL_PREVIEW="$capture_dir/detail"
export CLAY_NAVIGATION_PREVIEW="$capture_dir/navigation"
export CLAY_LASSO_PREVIEW="$capture_dir/lasso"
export CLAY_REFERENCE_PREVIEW="$capture_dir/references.png"
export CLAY_OBJ_PREVIEW="$capture_dir/obj-import.png"
export CLAY_MESH_CAPACITY_PREVIEW="$capture_dir/mesh-capacity.png"
export CLAY_MENU_PREVIEW="$capture_dir/menu-placement.png"
export CLAY_RECOVERY_PREVIEW="$capture_dir/recovery.png"
export CLAY_ROTATION_PREVIEW="$capture_dir/rotation"
export CLAY_GUIDE_PREVIEW="$capture_dir/guides"

cargo test --locked --lib gpu_mesh_capacity_settings_capture -- --ignored --test-threads=1
cargo test --locked --lib offscreen_preview -- --ignored --test-threads=1
cargo test --locked --lib edge_workflow_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib precision_modeling_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib modeling_transform_gizmo_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib modeling_component_construction_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib modeling_face_group_gap_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib modeling_milestones_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib modeling_workflow_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib modeling_symmetry_dissolve_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib modeling_selection_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib manual_topology_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib topology_regions_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib region_selection_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib delete_loop_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib component_delete_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib point_extrude_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib extrusion_snap_join_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib create_selected_face_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib move_snap_weld_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib detached_copy_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib component_bevel_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib modeling_boundary_join_offscreen_review -- --ignored --test-threads=1
env -u CLAY_REVIEW_PROJECT -u CLAY_REVIEW_MANIFEST -u CLAY_REVIEW_SWEEP -u CLAY_REVIEW_STRENGTH cargo test --locked --lib smooth_decimate_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib surface_array_controls_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib saved_cameras_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib delete_submodel_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib mesh_refinement_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib relax_brush_manual_capture -- --ignored --test-threads=1
cargo test --locked --lib detail_projection_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib alpha_library_stencil_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib modeling_cut_and_fuse_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib material_examples_manual_capture -- --ignored --test-threads=1
cargo test --locked --lib modeling_region_fuse_offscreen_review -- --ignored --test-threads=1
cargo test --locked --lib gpu_lasso_preview_and_commit -- --ignored
cargo test --locked --lib gpu_rotation_controls_and_primitive_regeneration -- --ignored

# Copy only the documentation selections after every capture succeeds.
mkdir -p docs/images
cp "$capture_dir/mesh-capacity.png" docs/images/mesh-capacity.png
cp "$capture_dir/perspective-orthographic.png" docs/images/view-orthographic.png
cp "$capture_dir/perspective-ui.png" docs/images/view-perspective.png
cp "$capture_dir/detail-solid.png" docs/images/detail-groove.png
cp "$capture_dir/lasso-mask-4.png" docs/images/mask-lasso-preview.png
cp "$capture_dir/lasso-mask-6.png" docs/images/mask-lasso-result.png
cp "$capture_dir/lasso-hide-4.png" docs/images/hide-lasso-preview.png
cp "$capture_dir/lasso-hide-6.png" docs/images/hide-lasso-result.png
cp "$capture_dir/rotation-4.png" docs/images/rotation-controls.png
for name in partial-chain-bridge-applied face-region-selected face-region-dissolve-applied point-extrude-orthographic delete-vertices-options-1100 delete-loop-options-1100 delete-loop-keep-surface-1100 delete-loop-leave-gap-1100 modeling-topology-q-1100 modeling-selection-z-1100 create-face-applied connect-vertices-applied camera-overwrite-1100 precision-selection-growth precision-snap-preview surface-keep surface-replace progressive-rotation relax-brush-wire-before relax-brush-wire-after relax-brush-controls split-point-octagon-preview relaxation-controls-preview relaxation-wire-before relaxation-wire-after alpha-library alpha-editor alpha-surface-stencil alpha-adaptive-spiral alpha-stencil-controls submodel-delete submodel-delete-confirmation detail-projection-preview modeling-cut-one-cell-preview modeling-fuse-contact-preview modeling-region-fuse-selection modeling-separate-fuse-result modeling-region-fuse-result modeling-new-mesh-warning modeling-move-gizmo modeling-scale-gizmo modeling-rotate-gizmo modeling-point-split modeling-point-tube modeling-edge-construction-preview modeling-face-split modeling-face-group-gap modeling-tap-repeat modeling-milestone-inset modeling-milestone-smooth modeling-milestone-preset modeling-symmetry-selection modeling-symmetry-extrude modeling-dissolve-before modeling-dissolve-after modeling-paint-selection modeling-face-loop modeling-edge-ring modeling-edge-loop modeling-loop-drag modeling-boundary-join modeling-loop-preview modeling-selection modeling-extrusion-preview modeling-tunnel edge-loops-before edge-loops-after crease-smooth-before crease-smooth-after crease-selection thickness-modifier mirror-before mirror-after brush-reset-before brush-reset-after first-sculpt-before first-sculpt-after symmetry-stroke primitive-cube slice-trim-preview slice-trim-result reference-images obj-import menu-placement recovery-dialog; do
    cp "$capture_dir/guides/$name.png" "docs/images/$name.png"
done
# Material::examples order is also the built-in asset ID order (zero-based here).
cp "$capture_dir/guides/material-4.png" docs/images/material-copper.png
cp "$capture_dir/guides/material-8.png" docs/images/material-ivory-wax.png
cp "$capture_dir/guides/material-9.png" docs/images/material-warm-skin.png
cp "$capture_dir/guides/material-painted-stroke.png" docs/images/material-painted-stroke.png
cp "$capture_dir/guides/cleanup-decimate-controls.png" docs/images/adaptive-settings.png
cp "$capture_dir/guides/cleanup-before.png" docs/images/smooth-pull-before.png
cp "$capture_dir/guides/cleanup-smoothed.png" docs/images/smooth-pull-after.png
cp "$capture_dir/guides/front-study.png" docs/examples/front-study.png
cp "$capture_dir/guides/side-study.png" docs/examples/side-study.png

cp "$capture_dir/guides/move-snap-vertex-false.png" docs/images/move-snap-vertex.png
cp "$capture_dir/guides/move-snap-edge-false.png" docs/images/move-snap-edge.png
for name in detached-copy-faces detached-copy-vertex bevel-edge bevel-vertex chamfer-edge chamfer-vertex extrusion-snap-vertex-false extrusion-snap-edge-false; do
    cp "$capture_dir/guides/$name.png" "docs/images/$name.png"
done
printf 'Documentation screenshots updated. Extra captures remain in %s\n' "$capture_dir"
