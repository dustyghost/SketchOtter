# Instances and paths

[Architecture](../architecture.md) · [Artist guide](../guide/instances.md)

An instance stores a recipe for placing shared geometry. A bake turns the result into a mesh.

## Follow a placement

1. `viewport/objects.rs` tracks the gesture. `app/instances.rs` routes commands and cancellable bakes.
2. `sculpt/instances.rs` evaluates bounded recipes. `SceneSettings.instances` holds stable source references and per-slot overrides. Captured meshes share an `Arc<Mesh>`.
3. `document/instances.rs` keeps previews out of saves and recovery. Commit the whole edit together.

Block deletion of a referenced source or path until its consumers are baked or removed. Check source and expanded display limits separately.

## Arrays

`sculpt/instances/arrays.rs` composes ordered layers and resolves other arrays by stable ID.
Layers multiply placements while sharing meshes. The resolver caches shared inputs and preserves leaf slots when parts are hidden or detached.

**Count the source once.** Format 5 adds an optional submodel owner, spacing units and an affine output transform.
An enabled attached array replaces the owner's displayed surface. Baking back to the owner replaces the original too.
Duplication, selection and reordering follow ownership. Deletion removes the owned recipe and still checks external dependants.

**Keep old files working.** Ownerless arrays stay standalone. Old single layers use identity defaults.
Display, picking, detachment and baking use the same cached source bounds for relative spacing.
Reject cycles, missing sources, excessive depth or counts and degenerate transforms.
Rigid copies keep their frame. Rotating between nonuniform scales can shear the result, so preserve the full linear basis.

**End the drag on release.** `viewport/arrays.rs` processes events in order, even if hover follows release in the same frame.
Preview recipe changes without cloning meshes and commit one history entry per changed drag.
Panel, inline and custom controls share the selected owner. Highlight source and copy edits separately.

Rendering expands positions in a shared snapshot. Camera changes reuse it.
The 64 MiB shading cache survives recipe changes and expires when the source changes.

## Object brushes

`sculpt/instances/brushes.rs` stores ordered asset IDs. Kits can share captured meshes.
Choosing a member sets the next source and orientation. Keep the current stroke’s source and settings until release and commit its last-used options with the stroke.

Project brushes embed sources. Personal kits live beside preferences in versioned `.objects.json` files.
Validate every member and remap asset and texture IDs before importing the kit in one undo step.
The shelf reads encoded names without opening meshes. The palette caches thumbnails and draws visible rows.

## Path assemblies

### Bend and weld

`sculpt/instances/path_output.rs` shares end analysis per source and forward axis.
Weld only compatible consecutive end loops. Remove internal caps and compact without voxel remeshing.

The document caches generated world-space meshes for drawing, picking, selection, framing and baking.
Save bend, fit, join and tolerance settings in the recipe. Keep generated meshes out of files and history.

### Adjust thickness

`sculpt/instances/thickness.rs` applies a bounded positive multiplier along normalised arc length.
Uniform size, taper and piecewise profiles wrap continuously on closed paths.
Distances survive route and repeat edits.

`viewport/path_thickness.rs` caches samples and handles at endpoints, control points and section centres independently of camera and thickness edits.
Dragging updates the private preview and sidebar. The path stays put and history waits for Apply.
Keep source topology, ordinary shading caches and generated mesh budgets intact.

### Transform a path

`sculpt/paths/transform.rs` supports uniform transforms and explicit surface detachment.
Transform retained surface routes, rounded corners and normals together.
The gizmo reuses mesh rotation rings and cached samples at the start pivot.

The editor holds the route and linked section scale privately. Escape restores the draft from before the drag.
Saving commits both together and invalidates resolved geometry through the document revision. Source meshes stay shared.
