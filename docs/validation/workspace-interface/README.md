# Workspace and interface acceptance

Base `c2b7139`. [Workspace guide](../../guide/workspace.md) · [Architecture](../../architecture/integration.md#pinned-menus) · [Review record](../../qa/records/workspace-interface.json)

## Artist workflow matrix

High means that an artist could lose access, state or an intended action. Medium means repeated work or ambiguous feedback. Test names below are filters for the Rust harness. The review record distinguishes executed tests from source walkthroughs.

| Priority and task | Steps to reproduce the friction | Change or existing behaviour retained | Evidence |
| --- | --- | --- | --- |
| High · First sculpt and files | Stroke the sphere, Undo, Redo, Save, reopen. At high scaling the picker could put confirmation below the window. | Scroll the whole picker, wrap replacement choices and require a filename for Enter as well as Save. Import and export use the same picker. Keep Blender’s light option in the normal dialog flow. | `discoverable_workspace_offscreen_review`, `viewport_lighting_offscreen_review`, `ui/files.rs` |
| Medium · Brush and material | Press S, drag Size and change Strength. Try Stroke mode on Grab. | Keep brush edits live in the shortcut popup. Associate values with their names, show keyboard help and explain fixed modes. Keep paint inputs independent of the active sculpt brush. Preserve the tall Materials window and wrap swatches before scrolling horizontally. | `brush_controls_popup_drag`, `native_pen_selects_brushes`, `appearance_default_material_uses`, `appearance_texture_controls` |
| High · Modeling and repair | Open Q, change component and target, choose a function, then reopen to reuse it. Check the boundary preview before filling. | Keep options open, close on a command unless pinned, dock directly and distinguish preview from Apply. Mesh repair keeps its existing confirmation and Undo path. Boolean method and Bake result stay together above the help text. | `app::context_menu::tests`, `workflow_quick_menu_pin_clicks`, `surface_boolean_method_offscreen_review`, `ui/modeling.rs` |
| High · Mask, visibility and Slice | Choose a Z tab, change the operation, cancel or apply, then Undo. | Preserve temporary hold semantics. Dock the corresponding persistent controls without executing the highlighted command. | `visibility_edit_controls_apply_cancel`, `workflow_selection_menu_reopens` |
| High · Paths, Tube and Spiral | Select a stale or unsaved path and try to stroke it. Move Tube controls after editing a profile. | Show the prerequisite near the stroke buttons. Scope chart feedback, end lengths and connected section state to the project and target. Keep the existing Tube inspector and single-edit spiral commit. | `tube_settings_`, `tube_symmetry_toggle`, `spiral_preview_cancels` |
| Medium · Deformation and arrays | Edit a modifier, compare Reset with Cancel and Apply, select a single copy in an array. | Wrap the action row, use the shared commit style, preserve per-edit Undo and show invalid placement in the theme error colour. | `viewport/cage/studio.rs`, `ui/instances.rs` |
| High · Surface operations and retopology | Open Project details without a reference, then preview with a reference. Open Search during preview. Try Generate panels without a group. | Give source and group guidance, show failures in place, bound the workflow window and retain the private preview while browsing. Join and Guided retopology keep specialist controls. | `projection_preview_is_private`, `dismissing_search_does_not_discard`, `guided_retopology_selection` |
| High · UV, painting and textures | Expand the editor on a short screen. Switch between UVs and Paint & images. | Keep Close editor above scrolling settings, let tabs wrap and expose stale UV and linked-image warnings in the current palette. Preserve UV diagnostic colours. Group seam marking and clearing with Select loop. | `uv_island_controls_offscreen_review`, `ui/uv.rs`, `appearance_texture_controls` |
| High · Bake and export | Choose a source, bake a small map, continue to Export and check files. | Reuse the #246 and #267 destination and recipe. Share readiness, export progress and next-action presentation. | `texture_workspace_bake_to_export` checks the manifest, candidate and unchanged geometry/history |
| High · Layers, shapes and recovery | Begin a name, move the Submodels panel, then return. Recall, rename and delete a preset. | Keep form state outside placement IDs and show Capture Shape above the explanatory text. Retain project and model guards. Recovery errors use the theme error role. | `workflow_layer_snapshots`, `workflow_shape_layers_short_window`, `ui/shape_snapshots.rs`, `app/recovery.rs` |
| High · Preferences and workspaces | Choose a backdrop, change theme, save a workspace, enter Paint focus, restore and restart. | Preserve the backdrop and measurements. Repair older saved layouts as well as live panels. Keep menu IDs, shortcuts and palette data. Skip the extra scroll container on tall displays so Tab reaches shortcut assignment. | `viewport_background_picker_previews`, `workspace_interface_repairs`, `keyboard_assignment_does_not_bind` |

## Issue acceptance

| Requirement | Implementation and verification |
| --- | --- |
| #50 · Common identity, destinations and terminology | All built-in menu variants use the toolbar content dispatcher. Custom menu IDs resolve the same items for shortcut, toolbar, shelf, window and sidebar. Both use the same placement controls. See `whole_menu_converts` and `custom_menu_converts`. |
| #50 · Pin, move, dock, switch, migrate and recover | Shared floating bounds, saved quick chooser, docked section order, legacy and Paint snapshot repair. See `workspace_recovery_tests` and `workspace_interface_restored`. |
| #50 · Input, dismissal, long lists and representative tests | Q and the Modeling panel share choices and close policy. Outside Q can select immediately. S consumes the dismissing press. The placement row stays above the list. See `app::context_menu::tests`, `custom_popup_escape`, `long_floating_custom_menu` and `workflow_quick_menu_pin_clicks`. |
| #238 · Representative tasks, obstacles and prioritisation | The task table records reproduction steps, impact, implemented fixes and evidence. The combined PR carries the fixes directly. No separate follow-up tickets were created. |
| #242 · Semantic roles and common controls | Extend #244's palette, checkbox, header, action and feedback controls across workflows. Selected tools use a fill, next actions an outline. `workspace_theme_presets` checks text, surface and edge contrast. |
| #242 · Preserve work, custom colours and viewport independence | Drafts belong to the task. Presets leave background, spacing and rounding alone. The background picker retains live preview, search and independent reset. See the Tube, layer, preview and preferences rows. |
| #242 and #238 · Scale and input | Offscreen egui pointer and key events, simulated pen input and Linux Vulkan captures. Physical stylus feel, native system pickers, platform accessibility and extreme-background grid and marker visibility require separate observation. |

## Visual evidence

Compare the [Transform menu on main at the start of this change](https://github.com/dustyghost/SketchOtter/blob/c2b7139afe2e182d22ae0d0b385a7e793da5aee9/docs/images/quick-menu-pin.png) with the [new pin and docking controls](../../images/quick-menu-pin.png).

The restored Modeling menu at 640 × 480 shows [Dark at 100%](workspace-100.png), [Light at 150%](workspace-150.png) and [Warm at 200%](workspace-200.png). These are Linux software Vulkan renders. Scroll the list for more commands. On short displays expand **Command help** for keyboard hints and unavailable actions.
