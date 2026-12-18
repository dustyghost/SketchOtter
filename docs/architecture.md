# Architecture

[Documentation home](../README.md#documentation) · [Desktop and scripting API direction](design-renewal.md#api-contract-for-future-scripting)

Start here to find the owner of a change. Follow the linked references when you need an algorithm, validation rule, or interaction contract.

SketchOtter uses immediate-mode egui: controls are described each frame. One application controller coordinates actions, and one document owner holds persistent scene data.

There is no MVC framework, ECS, event bus or plugin layer. Start with the ownership table below rather than looking for those abstractions.

The main paths through the app are:

- **Controls:** UI widgets send commands to the application controller, which coordinates document edits, file operations, and tablet input.
- **Sculpting:** viewport gestures send sculpt dabs to the document, which uses the brush and mesh algorithms and records history.
- **Navigation:** viewport gestures update the camera.
- **Display:** rendering and picking read the document’s mesh data.

## Ownership and responsibilities

| If you are changing… | Start in… | Keep in mind |
| --- | --- | --- |
| Commands, files, or background jobs | `app.rs`, `app/`, `command/`, `background_job.rs` | `app/policy.rs` shares availability rules between controls and dispatch; feature handlers execute after edit-boundary checks. |
| Persistent scene state or edits | `document.rs`, `document/` | Document content is private. Views receive read-only data. |
| Undo and redo | `history.rs` | `Retention` defaults to 24 edits and 1024 MiB. Valid ranges are 1–256 edits and 16–1024 MiB. |
| Brushes, topology, or validation | `sculpt/` | Scene data lives in `sculpt/geometry.rs`; subdivision algorithms live in `sculpt/subdivision.rs`. |
| Sculpt layers, presets and shape recovery | `document/native_layers.rs`, `document/layer_snapshots.rs`, `document/shape_snapshots.rs` | Check [layer recording and recall](guide/sculpt-layers.md) and the saved format when changing layer identity. |
| Project files, image alphas, or OBJ export | `persistence.rs` | Preserve version 1 compatibility. |
| Subdivision or remesh jobs | `mesh_job.rs` | Compute privately; commit through the controller. |
| Surface relaxation | `sculpt/relaxation.rs`, `app/projection.rs`, `document/projection.rs` | Fixed local reference fans, protected features, bounded cancellable work, shared preview/apply lifecycle. |
| Detail projection | `sculpt/projection.rs`, `document/projection.rs`, `app/projection.rs` | Preserve reference submodels; preview privately and commit once. |
| Raw detail-map capture | `sculpt/detail_bake.rs`, `sculpt/projection/bake.rs`, `document/projection.rs` | Read-only candidates with signed model-unit height and explicit validity; [studio scope](research/detail-baking-studio-workflows.md). For [map export](guide/detail-baking.md#export-and-reuse), follow `ui/texture_export.rs` to `app/map_export.rs` and `persistence/map_export.rs`. |
| Navigation or projection | `camera.rs`, `viewport/projection.rs`, `saved_camera.rs` | Live navigation is session-only; explicit bookmarks are project metadata. |
| Gestures, picking, or drawing | `viewport/` | Picking and rendering share one immutable mesh snapshot per frame. |
| Controls and menus | `ui/` | File and mesh operations belong outside widgets. |
| Shortcuts, layouts, or workspaces | `preferences.rs` | Preferences are separate from the project. |
| Pen input | `tablet.rs`, `tablet/pen.rs`, `tablet/linux.rs`, [Windows input](windows-pen-input.md) | Device workers stop and join when dropped. |

Desktop startup lives in `main.rs`. See [integration details](architecture/integration.md#ownership-and-responsibilities) for ownership, symmetry blending, projection, and file-dialog behavior.

## Rules to preserve

- **One gesture, one undo step.** A stroke or continuous parameter edit records history on its first real change. No-op edits preserve redo and dirty state.
- **Validate before changing the document.** Invalid geometry, failed loads, cancelled workers, and stale drafts leave the existing document intact.
- **Preview privately.** Drafts and modifier previews do not mutate persistent geometry. Commit through a document method.
- **Keep indices in sync.** Display, picking, and surface guides use the same frame snapshot, including during adaptive topology changes.
- **Keep navigation separate.** Camera changes and temporary handles do not dirty the document or create history. Explicit saved-camera edits dirty only project metadata and preserve geometry history, including redo.
- **Respect protected geometry.** Hidden faces and their boundary vertices remain protected during edits; each algorithm's reference describes its additional checks.

## Extending the app

1. Put geometry data and algorithms in `sculpt/`.
2. Add the persistent operation to `Document`.
3. Route the user operation through a command handled by `App`.
4. Expose settings in `ui/` and gesture handling in `viewport/` as needed.
5. Check no-op, cancellation, undo, and invalid-input behavior alongside the successful edit.

For a reusable shortcut or custom control, also add an `Action`, catalogue label, availability check and dispatch mapping. Declare default shortcuts explicitly in `Action::default_shortcut`; catalogue order does not determine bindings.

See [custom interface actions](architecture/integration.md#custom-interface-actions) for the complete registration and preference rules. The result should be a command that follows the same availability, preference and dispatch rules as existing controls.

Introduce a trait when a second implementation needs one. Current concrete modules are enough for the existing app.

## Compatibility and storage

When saving a `.clay` project, `document.rs` takes the higher of the scene and snapshot format requirements. Check `Project::version_for_scene` and `Project::version_for_snapshots` in `sculpt/project.rs` when adding persisted data. The reader accepts versions 1–14 and checks that the version supports the features present.

- Version 7 is the baseline for new saves. It stores surface-array guide identity, logical face indices and a connectivity fingerprint. Deforming vertices preserves assignments. Changing connectivity suspends them until reselection.
- Sculpt layers, presets and shape snapshots can raise the required version. Smooth subdivision levels require at least 13 and transparent opacity mode requires 14.

The `.brush.json` format remains version 1. Optional fields omit defaults, keeping older single-model files valid. The live camera and undo history are not saved in a project. Explicit named views are stored in the optional `saved_cameras` field; projects without it default to an empty library. Preferences use an independent versioned JSON file.

`sculpt/instances.rs` owns bounded placement recipes and baking. `SceneSettings.instances` stores stable source references and per-slot overrides; captured meshes use `Arc<Mesh>`. `document/instances.rs` owns private previews and transactional commits. Rendering expands positions in a shared display snapshot and reuses source shading. `viewport/objects.rs` handles placement gestures; `app/instances.rs` routes commands and cancellable baking. Referenced source/path deletion is blocked until consumers are baked or removed. Previews never enter save/recovery snapshots. Source and expanded-display limits are separate.

Array recipes in `sculpt/instances/arrays.rs` compose ordered layers or refer to another array by stable ID. Format 5 adds an optional stable submodel owner, spacing units and an affine output transform. An enabled attached recipe replaces its owner's displayed surface; its count includes the source once. Legacy recipes have no owner and keep their standalone semantics. Relative spacing resolves cached source bounds through the same resolver used by display, picking, detachment and baking. Current-owner baking replaces the original rather than adding it twice. Ownership follows duplication, selection and reordering; deletion removes the owned recipe but still guards external dependants.

The resolver memoizes shared inputs, preserving leaf slots across hidden/detached parts. Layers multiply placements, never meshes; cycles, missing sources, excessive depth, counts and degenerate transforms are rejected. Old single-layer projects use identity defaults. Rigid placements keep their original frame; anisotropic transforms compose a full linear basis so rotations between scaled layers can produce shear. `viewport/arrays.rs` owns ordered handle pointer events, stopping on release even when later hover arrives in that frame. It commits one bounded history entry per completed drag; previews change recipes without cloning source meshes. Source shading persists across recipe edits in a 64 MiB cache and invalidates on source edits. Camera-only frames reuse evaluated display geometry. Panel, inline and custom-menu controls operate on the same selected-owner recipe; source and per-copy editing have separate highlights.

Named object brushes in `sculpt/instances/brushes.rs` store ordered asset IDs, so one captured mesh can belong to multiple kits. Choosing a member changes the next placement source and its orientation; an active stroke holds its source and settings through release. The asset's last-used options commit in the same transaction as the stroke. Project brushes embed their sources. The personal library stores independent, versioned `.objects.json` files beside preferences; the shelf lists encoded names without opening meshes. Import validates all members, remaps asset and texture IDs and installs the complete kit in one undo step. The palette reuses cached thumbnail geometry and draws visible rows only.

Optional path bending and neighbour welding live in `sculpt/instances/path_output.rs` and its `weld` module. The document's resolved-instance cache owns transient world-space meshes for these modes; ordinary copies retain shared source shading. End-boundary analysis is shared per source/forward axis during generation. Welds join only consecutive compatible end loops, remove internal caps, and compact the result without voxel remeshing. The renderer, picking, selection overlay, view fitting and bake worker use the same generated geometry. Generated meshes are never persisted or copied into history; recipes retain the bend/fit/join settings and tolerance.

`sculpt/instances/thickness.rs` evaluates a bounded positive cross-section multiplier by normalized arc distance. It supports uniform size, end-to-end taper and a piecewise profile; closed curves wrap continuously at the seam. `viewport/path_thickness.rs` places inline controls at endpoints, path control points and section centres, caching route samples and handle locations independently of thickness and camera edits. Dragging updates the existing private instance preview and synchronizes the sidebar editor; it neither moves the path nor records history before Apply. Profiles retain normalized distances across route and repeat edits. Source topology, shading caches for ordinary instances and generated-mesh budgets are unchanged.

Whole-path transforms use `sculpt/paths/transform.rs` for shape-preserving uniform transforms and explicit surface detachment. The path editor owns the private transform draft and pending linked-section scale. Its viewport gizmos reuse projected mesh rotation rings and cached route samples for the start pivot. Saving commits the route and optional linked recipe scaling atomically, invalidating resolved-instance geometry through the existing document revision. Source meshes remain shared and unchanged. Retained surface routes, corner rounding and normals transform with the path; Escape restores the pre-drag draft.

Use `tests/fixtures/v1-project.json` to check legacy compatibility. See [storage details](architecture/integration.md#compatibility-and-storage) for references, shared image buffers, and fixture coverage.

## Find the detailed contract

These references retain the implementation limits, data mappings, and failure behavior needed for changes in each subsystem.

| Reference | Read it when working on… |
| --- | --- |
| [Editing and history](architecture/editing.md) | Edit sessions, subdivision, remesh, adaptive sculpting, Snake, scene transforms, primitives, brush libraries |
| [Surfaces, masks, and cuts](architecture/surfaces.md) | Mask deletion, thickness, weighted groups, stroke previews, deformation safety, slices, visibility, merging |
| [Edges and modeling](architecture/modeling.md) | Edge loops, creases, smooth subdivision, component selection, construction, symmetry, modeling drafts and presets |
| [Application integration](architecture/integration.md) | Ownership, symmetry, projection, files, references, preferences, GPU lifecycle, custom menus and actions |
| [GPU rendering](gpu-rendering.md) | Render passes, offscreen correctness tests, screenshot exports, performance profiles |

<!-- Keep existing inbound section links usable after moving the detailed contracts. -->

## Continuous edit sessions

[Session boundaries, baseline masks, and history rules →](architecture/editing.md#continuous-edit-sessions)

## Mesh workflows

[Subdivision detail transport, voxel remeshing, worker commits, and history labels →](architecture/editing.md#mesh-workflows)

## Local adaptive sculpting and Snake

[Topology budgets, manifold checks, stamp refinement, and Snake behavior →](architecture/editing.md#local-adaptive-sculpting-and-snake)

## Model scenes and transforms

[Scene ordering, display revisions, protected picking, and transform gestures →](architecture/editing.md#model-scenes-and-transforms)

## Parametric primitives

[Recipe validation, conversion, brush icons, and library identities →](architecture/editing.md#parametric-primitives)

## GPU viewport

See the [wgpu migration notes](wgpu-migration.md) for background.

[Buffers, invalidation, shader agreement, and wgpu resource lifecycle →](architecture/integration.md#gpu-viewport)

## Mask edits and cuts

[Mask inversion, deletion, and empty-model behavior →](architecture/surfaces.md#mask-edits-and-cuts)

## Thickness modifier

[Shell generation, preview picking, and Apply →](architecture/surfaces.md#thickness-modifier)

### Weighted groups

[Weight/category storage, visibility, stroke modes, and deformation safeguards →](architecture/surfaces.md#weighted-groups)

## Slice tools

[Plane/path cuts, capping, rounding drafts, and shell rims →](architecture/surfaces.md#slice-tools)

## Partial mesh visibility

[Rectangle/lasso drafts, level propagation, Split Hidden, and Merge Down →](architecture/surfaces.md#partial-mesh-visibility)

### Custom interface actions

[Menus, sidebars, workspaces, shortcut registration, and gesture priority →](architecture/integration.md#custom-interface-actions)

## Edge loops, creases, and smooth subdivision

[Edge targeting, crease propagation, Catmull–Clark, and transaction rules →](architecture/modeling.md#edge-loops-creases-and-smooth-subdivision)

<a id="pen-modeling"></a>

## Modeling

[Selection, construction, joins, symmetry, transforms, measured drafts, and presets →](architecture/modeling.md#pen-modeling)

## Interaction and worker ownership

The viewport retains its renderer, path editor, model selection, and reference overlay. Temporary gesture state belongs to `viewport/interaction.rs`; cancelling drops that session and ends the document stroke. Stroke buffers and previews belong to the nested sculpt session.

Mesh, projection, and path workers use `BackgroundJob<T>` for cancellation, panic reporting, and completion. Mesh cancellation keeps the worker tracked until it finishes, preventing overlapping cancel/retry jobs. Mesh workers return `ValidatedGeometry`; document commits consume that result without rebuilding subdivision levels on the UI thread. Synchronous document operations still validate before committing.

History caches settings allocation estimates per entry and counts shared alpha/icon buffers once across undo and redo. Estimates exclude allocator overhead and the live document; diagnostic serialization retains separate export size limits.

### Saved cameras

`camera.rs` converts the live view to/from the UI-independent `saved_camera::View`. It stores angles, projection, field of view, perspective radius, zoom and pan normalised by the viewport's shorter dimension. Orbit uses the fixed model-space origin, so no separate movable pivot is introduced. Restoration validates the complete view before replacing live camera state; it uses the shared gesture teardown and waits for release.

`document/cameras.rs` validates a bounded library of named bookmarks before changing project metadata. It does not clone geometry, invalidate display caches or record sculpt history. Project save/load, recovery, new-project reset and current-stage diagnostics carry the library; geometry Undo/Redo leaves it intact. `ui/cameras.rs` emits commands through the common availability policy. The launcher remains in the viewport in Zen mode, and the window owns pointer input only within its bounds. The window confirms bookmark overwrites, retains invalid rename drafts, and keeps save controls above the scrolling list. Session UI tracks the active bookmark by its unique name (updated on rename/delete); tolerant view comparison distinguishes current framing from deliberate navigation without adding persistent camera IDs.
