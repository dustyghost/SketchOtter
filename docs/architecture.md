# Architecture

[Documentation home](../README.md#documentation) · [Development](development.md) · [Scripting plans](design-renewal.md#api-contract-for-future-scripting)

`App` coordinates the desktop session. `Document` owns the scene and its edit history.
For example, a brush stroke changes the mesh. Orbiting the same mesh changes only the camera.

```text
egui control ── command ──► App ── edit ──► Document ◄── dab ── viewport
                                               │                   │
                                         mesh snapshot          navigation
                                               ▼                   ▼
                                       drawing + picking         camera
```

## Ownership and responsibilities

Start in `src/main.rs` for desktop startup. All paths below are relative to `src/`.

| What are you changing? | Start here |
| --- | --- |
| Controls drawn each frame | `ui/` for egui widgets, `preferences.rs` and `preferences/` for layouts and shortcuts |
| Command availability and dispatch | `app/policy.rs`, `command.rs`, `app/` |
| Scene changes and undo | `document.rs`, `document/`, `history.rs` |
| Brushes, mesh algorithms and validation | `sculpt/`, especially `sculpt/geometry.rs` |
| Gestures, projection and picking | `viewport/`, `camera.rs` |
| Projects and asset exchange | `persistence.rs`, `persistence/` |
| Worker cancellation and completion | `background_job.rs`, `mesh_job.rs` |
| Pen pressure and diagnostics | `tablet.rs`, `tablet/pen.rs`, `tablet/linux.rs`, [Windows input](windows-pen-input.md) |

## Extending the app

[Trace Delete hidden from menu to tests](architecture/mesh-operation.md) and check the [attribute preservation table](architecture/mesh-operation.md#decide-what-survives).

To add a mesh operation, implement the algorithm in `sculpt/`. Keep it independent of egui, files and devices.
Expose a `Document` method that validates and commits the result. Have `App` handle the command.
Widgets request the operation and the viewport handles gestures.

For a shortcut or reusable button, [register an action](architecture/integration.md#register-an-action).
Introduce a trait when you need a second implementation.

## Rules to preserve

- **Undo once per gesture.** Capture the previous state before mutation. [Commit timing depends on the tool](architecture/editing.md#stroke-history-and-cancellation). A no-op preserves redo and the dirty flag.
- **Keep previews private.** Failed loads, invalid geometry, stale results and cancellation must leave the scene intact.
- **Share one snapshot per frame.** Drawing, picking and surface guides need matching indices even when a stroke changes topology.
- **Protect hidden faces** and their boundary vertices. Check the tool’s mask and selection rules too.

[Choose a test](testing.md) for the successful edit, invalid input, cancellation and undo.

## Compatibility and storage

Keep version 1 projects and brushes readable. A project’s required version depends on its scene and snapshots.
Check the [format rules and legacy fixture](architecture/integration.md#compatibility-and-storage) before adding fields.

<a id="saved-cameras"></a>
Live navigation and temporary handles leave history and project state alone.
[Saved cameras](architecture/integration.md#saved-cameras) change project metadata and preserve redo.

## Find the detailed contract

- **Editing** — <a id="continuous-edit-sessions"></a>[Edit sessions](architecture/editing.md#continuous-edit-sessions) · <a id="mesh-workflows"></a>[Mesh workflows](architecture/editing.md#mesh-workflows) · <a id="local-adaptive-sculpting-and-snake"></a>[Adaptive sculpting and Snake](architecture/editing.md#local-adaptive-sculpting-and-snake) · <a id="model-scenes-and-transforms"></a>[Scenes and transforms](architecture/editing.md#model-scenes-and-transforms) · <a id="parametric-primitives"></a>[Primitives](architecture/editing.md#parametric-primitives)
- **Surfaces** — <a id="mask-edits-and-cuts"></a>[Masks](architecture/surfaces.md#mask-edits-and-cuts) · <a id="thickness-modifier"></a>[Thickness](architecture/surfaces.md#thickness-modifier) · <a id="weighted-groups"></a>[Weighted groups](architecture/surfaces.md#weighted-groups) · <a id="slice-tools"></a>[Slice](architecture/surfaces.md#slice-tools) · <a id="partial-mesh-visibility"></a>[Visibility and merging](architecture/surfaces.md#partial-mesh-visibility)
- **Modeling** — <a id="edge-loops-creases-and-smooth-subdivision"></a>[Edges and subdivision](architecture/modeling.md#edge-loops-creases-and-smooth-subdivision) · <a id="modeling"></a><a id="pen-modeling"></a>[Modeling tools](architecture/modeling.md#pen-modeling)
- **Integration** — <a id="gpu-viewport"></a>[GPU viewport](architecture/integration.md#gpu-viewport) · <a id="custom-interface-actions"></a>[Custom controls](architecture/integration.md#custom-interface-actions)
- **Instances** — [Arrays, object brushes and path assemblies](architecture/instances.md)
- **Application** — <a id="interaction-and-worker-ownership"></a>[Gestures and workers](architecture/integration.md#interaction-and-worker-ownership) · [File dialogs](architecture/integration.md#file-actions-and-confirmation)
- **Rendering** — [GPU checks and profiles](gpu-rendering.md) · [Migration notes](wgpu-migration.md)
