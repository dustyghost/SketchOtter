# Editing API (initial Rust surface)

The supported starting point is `Document::editing()`. This borrows the document
mutably for the session; model queries borrow domain data read-only. It does not
construct an application, window, renderer, tablet device or file dialog.

```sh
cargo run --locked --no-default-features --example editing_plate
cargo test --locked --no-default-features --lib editing::tests
cargo tree --locked --no-default-features -e normal
```

Default features still build the desktop application. A downstream Rust caller
can set `default-features = false` to exclude the desktop dependency graph.
That graph does not include egui, eframe, wgpu, winit or native dialogs. No
geometry implementation is copied between targets.

## Operations and handles

- Query the current model order, selected model, model metadata and mesh,
  scene display revision, dirty state, and history counts.
- Select a model; replace the selected model with an ordinary polygon mesh
  generated from a `Primitive`; append a new primitive; transform the
  selected model; set a model's Boolean role.
- Evaluate the current group's Boolean stack on a cancellable worker, inspect
  a read-only result, and bake a new submodel. Bake hides participating
  sources instead of deleting them. Use Undo or Redo to move within the
  document's existing history.
- World positions and sizes are in scene units. Rotation uses a unit axis
  and a right-handed angle in radians. `Transform::default()` is identity;
  `respect_mask` is an explicit choice. Primitives use the same recipes and
  capacity limits as desktop tools; replacing a non-empty target centres the
  mesh on its previous bounds, while appending honours its supplied centre.
- Handles belong to one in-memory document and one scene revision. They are
  not serialized model IDs. Reacquire after any mutation (including
  selection, reordering, deletion, Undo, Redo, or replacing/reopening the
  project). An older handle, even if its index or name is reused, cannot
  operate on the replacement. Operations that must target the active model
  reject an unselected handle rather than silently switching targets.

The desktop and headless paths share Document validation, mutation, history
and display revision. The desktop keeps its own confirmation dialogs and
gestures. Modeling primitive confirmation and Boolean Bake use the same typed
editing methods as a Rust caller; a Boolean result keeps the target captured at
worker launch even if ending a desktop gesture changes the current revision.
Interactive transforms share the document mutator but retain their desktop
drag lifetime so a drag is still one Undo. The Boolean worker snapshot and solver are shared with desktop
preview, but the headless caller controls results without egui polling.
Poll a job until it yields one terminal result. Its state also reports
evaluating, cancelling, or finished. Dropping or explicitly
cancelling it requests cancellation. An edit may make a running preview
obsolete; its eventual result cannot be baked into another revision. A
failure, cancellation or stale Bake never commits geometry. Polling and
read-only queries do not mark the document dirty or clear Redo.

`Editor::batch` groups up to 64 supported modelling commands into one named
Undo entry. Use `?` to propagate a rejection or return `EditError::Cancelled`
to roll back. The exclusive editor borrow prevents concurrent document calls;
history traversal and nesting are rejected. A shared batch baseline snapshot
replaces individual history snapshots, and preflight checks its estimated
retained bytes against the document's configured Undo budget. Tools may still
allocate temporary geometry while computing and validating individual edits.
No-op batches preserve dirty state and Redo; a failed batch that changed the
scene temporarily invalidates old handles.

## Initial scope and compatibility

The editing surface is an alpha Rust API; keep consumers pinned to a
compatible crate revision. Error variants distinguish stale targets, busy
documents, cancellation and empty results. Text inside a generic domain
rejection is diagnostic, not a machine-readable contract. There is no
script interpreter, plugin ABI, or language binding in this slice.

The API does not expose direct mutable mesh arrays, implicit persistence,
dialogs, sculpt strokes or arbitrary commands. Scene editing does not save
or export files. File writes, when requested through explicit persistence
APIs, are separate from scene Undo. Transforms of attached-array sources and
numerical Boolean progress are not yet supported by this surface.
