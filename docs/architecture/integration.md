# Application integration

[Architecture](../architecture.md) · [Register an action](#register-an-action) · [File dialogs](#file-actions-and-confirmation) · [Storage](#compatibility-and-storage) · [GPU](#gpu-viewport)

## Ownership and responsibilities

To trace a button press, start with the [module map](../architecture.md#ownership-and-responsibilities).
Paths below start at `src/`.

1. The widget emits a command. Controls and dispatch share availability rules in `app/policy.rs`.
2. `App` checks edit boundaries and runs commands between panels so the viewport sees the latest document.
3. `Document` validates changes and exposes read-only scene data to views. A new mesh edit clears redo.

<a id="brush-logical-faces"></a>
For [brush face handling](editing.md#brush-logical-faces), see the editing reference.
For a stroke, the viewport sends `Dab` values to the document.
[Brush symmetry](editing.md#brush-symmetry) affects the edit. The renderer draws the guides.

## Interaction and worker ownership

**Cancel a gesture.** Use [Viewport::cancel](../../src/viewport/mod.rs). It clears transient interaction state and rolls back native layer, Relax and Paint strokes before calling `end_stroke`. Calling `end_stroke` alone can commit them. See [stroke history and cancellation](editing.md#stroke-history-and-cancellation).
Stroke buffers and previews belong to the nested sculpt session.
Keep the renderer, path editor, model selection and reference overlay alive.

**Cancel a job.** Mesh, projection and path workers use `BackgroundJob<T>` for cancellation, panics and completion.
In `app/jobs.rs`, `PendingMeshJob` pairs the worker with its edit settings. Cancellation drops those settings immediately. Keep the slot occupied until the worker exits, then discard its result so a retry cannot overlap it.
Mesh workers return `ValidatedGeometry`. Consume it without rebuilding subdivision levels on the UI thread.
Synchronous edits still validate before commit.

File and texture workers use `poll_background` in `app.rs`. A pending poll keeps the job in its slot and schedules another frame. Completion takes the job once, along with its result. Handle cancellation, stale data, output writes and busy indicators in the feature that started the job.

**Budget history.** In `history.rs`, `Retention` defaults to 24 edits and 1024 MiB across undo and redo.
Valid ranges are 1–256 edits and 16–1024 MiB.
Cache settings estimates per entry and count shared alpha and icon buffers once.
Exclude allocator overhead and the live document. Diagnostic exports have separate limits.

Device workers in `tablet/` stop and join on drop.

### Projection and picking

`viewport/projection.rs` shares projection, depth-aware screen scale, rays, and control placement. Perspective fits the eye distance to the visible scene when changing projection and uses near clipping and a scene-sized far plane; zoom enlarges the projection without moving the eye through the sculpt. Projection/FOV commands preserve visible-model framing by adjusting zoom once, rather than reframing during sculpting.

GPU surfaces and wireframe use homogeneous projection; CPU perspective picking intersects rays with the same cached triangles and interpolates world-space normals. The CPU-only test painter omits triangles crossing the near plane; the production GPU renderer clips them, and picking supports them. Perspective path cuts converge at the eye and unfold caps through the same projection.

### File actions and confirmation

Carry the same `FileOperation` through the chooser and its fallback. `ProjectOperation` distinguishes Open, Save As and Save before continuing a pending action. An overwrite requires `FileAcceptance::ConfirmOverwrite` for the captured destination.

Capture the target when requesting a destructive action. Editing the toolbar path must never redirect a pending Open.
Save-and-continue needs a separate path and refuses to overwrite the Open target.
A session flag distinguishes a suggested name from an established destination.

| Request | Route |
| --- | --- |
| Open, first Save, Save As | `app/native_project_dialog.rs` runs the system chooser on a worker. `app/files.rs` handles the result on the UI thread. |
| System dialog error | Fall back to the in-app chooser, which also handles overwrite confirmation and retries. |
| Reference, alpha, OBJ, brush or library | Use the filtered in-app chooser even from shortcuts and custom menus. Remember successful paths per type for the session. |

Dismissal preserves the document and pending unsaved-work decision. Failed loads preserve content, history and dirty state.
Block sculpting and other file actions while modal. Keep the picker open on validation errors.
Alpha selection starts a private adjustment draft. OBJ selection starts a cancellable worker.

Diagnostic export clears texture exchange links on each stage copy, including subdivision levels, submodels, library images and object assets. Keep the live project and shared history unchanged when adding a new texture owner.

## Compatibility and storage

[Check the version thresholds and migration steps](storage.md) before adding a field.

When saving a `.clay` project, `document.rs` takes the higher of the scene and snapshot format requirements. Check `Project::version_for_scene` and `Project::version_for_snapshots` in `sculpt/project.rs` when adding persisted data. The reader accepts versions 1–14 and checks that the version supports the features present.

- Version 7 is the baseline for new saves. It stores surface-array guide identity, logical face indices and a connectivity fingerprint. Deforming vertices preserves assignments. Changing connectivity suspends them until reselection.
- Sculpt layers, presets and shape snapshots can raise the required version. Smooth subdivision levels require at least 13 and transparent opacity mode requires 14.

The `.brush.json` format remains version 1. Optional fields omit defaults, keeping older single-model files valid. The live camera and undo history are not saved in a project. Explicit named views are stored in the optional `saved_cameras` field; projects without it default to an empty library. Preferences use an independent versioned JSON file.

For [sculpt layers and recovery](../guide/sculpt-layers.md), check `document/native_layers.rs`, `document/layer_snapshots.rs` and `document/shape_snapshots.rs` before changing layer identity.

### Legacy files

Test with `tests/fixtures/v1-project.json`. Missing `mesh_settings` and `symmetry` mean one subdivision level and symmetry off.
Keep positions as JSON triples and image pixels as arrays. Brush copies share immutable `Arc<[f32]>` pixels in memory.

### Reference images

Screen reference images belong to `Document` and the optional project `references` collection, separately from geometry snapshots. `reference.rs` bounds and decodes PNG/JPEG input, applies photo orientation, and shares decoded pixels and embedded PNG bytes through `Arc`. Saving and recovery reuse those bytes; legacy projects omit the empty collection.

Reference edits mark the document modified without changing sculpt history or display geometry revisions. `viewport/references.rs` caches egui textures and previews move/resize gestures until release; cancellation leaves the document intact. The shared References menu and action catalog route file access and document updates through the controller.

### Saved cameras

`camera.rs` converts between the live camera and `saved_camera::View`.
Store angles, projection, field of view, perspective radius, zoom and pan normalised by the shorter viewport dimension.
Orbit uses the model origin. Validate the whole view before restoring it, end the gesture and wait for release.

`document/cameras.rs` validates a bounded bookmark library. Changes mark metadata dirty without cloning meshes or invalidating display caches.
Save, load, recovery, reset and current-stage diagnostics handle the library. Geometry undo and redo leave it alone.

`ui/cameras.rs` uses the common command policy. Keep the launcher visible in Zen mode and capture input only inside the window.
Confirm overwrites, keep invalid rename drafts and place save controls above the list.
Track the active name through rename and deletion. Compare views with tolerance instead of persisting camera IDs.

## Extending the app

Follow [the edit sequence](../architecture.md#extending-the-app) or [register a shortcut](#register-an-action).

User preferences use their own versioned JSON file in the user configuration directory. When loading it, `preferences.rs` applies compatibility steps in `preferences/migration.rs` before checking shortcuts and layouts in `preferences/validation.rs`. UI edits bindings and layout without touching the document. The controller loads preferences at desktop startup, saves after a debounce and on exit, and translates keyboard actions into existing commands. Viewport options carry the chosen hold modifiers. Tests use explicit temporary paths and do not read or write the user configuration.


## GPU viewport

### Draw a frame

`viewport/gpu/state.rs` defines renderer-neutral view and preview inputs. `viewport/gpu.rs` owns wgpu pipelines, packed vertex/index/face-color storage buffers, lazy wireframe vertex buffers, an R32Float brush-alpha texture, and viewport-sized RGBA8/Depth32Float targets. `gpu/display.rs` builds the unchanged camera-independent display geometry and edge adjacency; `gpu/viewport.wgsl` performs projection, lighting, masking, front-facing edge rejection, and surface alpha/symmetry projection.

An `egui_wgpu` callback encodes the offscreen passes during prepare, then composites color during egui’s render pass, before overlays. The target resizes in physical pixels; egui applies viewport/scissor clipping. `gpu/composite.wgsl` preserves display-RGB shading on both linear and sRGB swapchain formats.

### Invalidate cached geometry

Geometry-changing edits, mask edits, model selection/visibility, undo/redo, topology operations, and New/Open advance the display revision. Brush settings, symmetry settings, and camera changes do not invalidate geometry buffers. The CPU scene retains projected coordinates and front-facing ownership for picking and gizmos, without sorting/shading faces or rasterizing a wireframe depth buffer in the GPU path. The CPU paint path remains available for headless interaction tests.

### Resource lifetime and overlays

`App::with_wgpu` initializes resources from eframe’s render state. Gesture cancellation preserves the renderer; `App::on_exit` releases cached resources, and wgpu reference counting handles callback lifetimes without context-dependent deletion.

GPU alpha uses explicit bilinear texture loads, preserving rotation, image interpolation, inner core and falloff without requiring float32 filtering support. Alpha and symmetry colors apply to active surfaces in the solid shader, so inactive foreground models occlude them. Tangent rings and the normal indicator remain egui controls. See [GPU rendering](../gpu-rendering.md) for offscreen checks and the load profile.

## Custom interface actions

[Register an action](#register-an-action) · [Dispatch](#action-dispatch) · [Workspace settings](#workspace-persistence)

### Pinned menus

Use `ui/menus.rs` for the placement row, floating bounds and scrolling body.
The row returns a placement request. Built-ins update their single menu identity,
tools update their existing panel and custom menus queue a change by ID until
the settings pass. Only custom menus own edge shelves. Project, confirmation
and per-item context menus remain transient because they act on a specific request.

The quick chooser saves an optional `quick_panel` (context and position) per
workspace. A missing field means no pinned chooser. Pointer capture, holds,
keyboard selection and commands stay in memory. Docking resolves the current
context to a built-in menu. Modeling uses the same choice list and close policy
in the toolbar and Q. The selection chooser retains its hold-specific dispatch.
Keep the placement row outside the scroll area and consume dismissal before
the viewport processes the same key.

`preferences/migration.rs` repairs the live layout, named snapshots and the
Paint return layout before validation. It keeps the first placement of each
kind, prefers a pin to a conflicting dock, restores missing tools and bounds
invalid sizes. Ambiguous custom menu IDs still fail validation.

`ui/design/theme.rs` derives readable surface and interaction colours without
writing adjusted values into preferences. Use `design::checkbox`,
`workflow_action` and `workflow_feedback` for settings and preview flows.
Palette changes leave editor state, viewport colour and document history alone.


`ui/menus.rs` shares built-in menu controls between toolbar popups, pinned windows and sidebar sections, using stable `BuiltinMenu` identities. Preferences and named workspaces store optional `PinnedMenu` records; old settings default to no pins. Pinned windows use the saved current position, constrain themselves to the screen, and remain available with the compact toolbar. Closing or unpinning removes only that record.

Menu-only close requests leave floating controls open. Their rectangles block viewport gestures, including on the frame a window is closed; moving or pinning controls never edits the document.

### Individually placed viewport controls

`ui/viewport_controls.rs` renders independent controls at normalized anchors with logical-pixel offsets within the drawing area. Aligned rows and columns retain measured widget sizes and pixel gaps when resizing.

Preferences and workspace snapshots store `ViewportControl` records; missing control lists use `default_viewport_controls` in `preferences/viewport_controls.rs` (Pan, Zoom, Orbit, Reset View, vertex groups, wireframe and Roll), while an explicitly empty list stays empty. Existing records without a style preserve text presentation. Style, icon overrides and alignment offsets belong to each workspace.

Camera drag controls emit navigation deltas for the controller; action widgets reuse the same rendering, availability, selected state, and commands as custom shelves. Brush value controls retain their editable widgets.

Placement mode replaces action widgets with drag handles and blocks editing. Controls capture their entire drag, including movement outside their button bounds, so navigation and layout changes cannot also sculpt. The configuration window and existing source-button context menus add catalog actions without changing the document.

### Sidebar placement

`ui/sidebar.rs` renders whole built-in menus as collapsible sections and provides header movement options plus a shared order editor. Preferences and workspaces store `MenuSection` records (menu, side and expansion) and stable `SidebarSection` identities interleaving built-in tools, custom menus and converted menus.

Absent ordering preserves legacy custom-first/panel-vector order; reordering swaps adjacent visible sections on the same side, leaving the other sidebar unchanged. Docking a pinned menu removes its floating record, and undocking leaves its controls available from the toolbar. New fields default empty when reading older layouts. The sidebar receives live camera zoom for the shared View controls.

### Gesture priority

Gizmo gestures latch the axis under the press and reserve a 6-pixel movement tolerance for taps. Ordinary orbiting starts only after crossing that threshold, applying accumulated motion once and then tracking frame deltas. The drag decision stays latched until release, so a drag returning to its start cannot snap accidentally. Modified pan/zoom gestures retain their existing direct movement.

### Action dispatch

`action.rs` provides persistent action identities shared by key bindings and custom controls. `Command::Action` resolves through `App::execute_action` against the current document, then uses the existing command dispatcher, undo, confirmation, and mesh-job checks. `UiState::action_enabled` also drives custom button availability. Brush-specific selections resolve persistent IDs rather than library indices.

### Workspace persistence

`ui/customization.rs` owns the action catalog, source-button context menus, key capture, and the menu/shelf editor. Preferences store ordered items, separators, labels, placement, floating positions, collapsed menu states, named workspaces, per-workspace appearance, and a monotonically increasing menu ID. The active named workspace synchronizes before switching and saving, so edits survive switches.

The selector offers Default and three starter layouts before other named layouts. `Preferences::starter_index` reuses an exact name or appends a normal workspace on first selection. Rendering the selector alone never creates a saved record. Starter layouts change panel and menu placement without dispatching tool or document commands. While a named layout is active, the optional `default_workspace` snapshot holds the previous Default arrangement. It goes through the same validation, migration and menu ID allocation as named layouts. Returning to Default restores that snapshot or builds stock controls for older preferences without one. `Workspace.reset_backup` distinguishes recovery copies from artist-created workspaces. Only legacy entries without that marker use the historical reset naming convention. Keep the underlying indices intact for the manager, search and recovery.

Workspace snapshots exclude key bindings. `LeftPanel`/`RightPanel` embed custom sections into the built-in sidebars; `Left`/`Right` remain separate edge shelves. Background and header context menus queue edits until the settings pass, preserving source-button hit testing. Custom item removal affects only that menu; deleting a menu keeps global bindings available for other workspaces that contain it.

Workspace appearance updates egui visuals and both CPU/GPU viewport backgrounds. Old preferences gain new unbound actions without losing existing bindings, explicit unbindings, or dock layouts. Number-row normalization is shared by shortcut capture and dispatch.

### Register an action

To add a reusable operation, add an `Action`, its label/catalog entry, availability and dispatch mapping, then attach `.customize(action)` to its source response. Add entries to `Action::ALL` for catalog discovery. Define defaults by action identity in `Action::default_shortcut`; catalog ordering cannot shift existing defaults. New actions are unbound unless a default is deliberately added. Existing saved bindings retain their identities and migration rules.

Confirmation buttons and per-object numeric editors keep their local context. Run the preference and application tests for key/layout behavior; the optional Vulkan test `custom_interface_offscreen_preview` renders the editor and key settings. Set `CLAY_CUSTOM_UI_PREVIEW=/tmp/clay-custom-ui` to export PNGs.
