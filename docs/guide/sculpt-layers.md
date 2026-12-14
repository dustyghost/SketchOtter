# Sculpt Layers

Open **Sculpt Layers** in the ordinary **Submodels** sidebar. Each submodel
has its own layers. Start on a single-level sculpt mesh with Dynamic Mesh and
adaptive topology off.

1. Enter a name and choose **New layer**. A new layer starts recording.
2. Sculpt using the ordinary viewport and a supported freehand geometry
   brush, such as Standard, Clay, Inflate, or Smooth. Camera controls, tablet
   pressure, and symmetry use the normal sculpting workflow. A finished
   stroke is one Undo action.
3. Use **Record** to arm or disarm a layer, **Show** to hide it, and
   **Strength** to blend its geometry into the model. Zero strength removes
   that layer's contribution without deleting it.
4. Save, reopen, or recover through the ordinary project controls. Editable
   layers and snapshots now save in format 9. Format 8 layer projects still
   open normally and are upgraded the next time you save.
   Unlayered projects still save in format 7.
5. To change the topology of a layered model, first use **Bake Visible** or
   choose **Cancel** and keep editing. Bake flattens the current visible
   blend; Undo restores the editable stack. Then run the topology operation
   separately.

This geometry-only pass does not record paint, masking, transforms,
topology changes, patterned stamps, or subdivision-level changes as layer
data. Unsupported operations are blocked rather than allowed to silently
drop a layer stack. The earlier experimental separate workspace is no
longer shown.

## Layer Presets

In **Submodels → Layer Presets**, enter a name and
choose **Capture**. Set your layer sliders and visibility differently and
capture a second look. Pick either snapshot and choose **Recall** to flip
between the looks across all submodels, including ones you aren't editing.
You can rename or delete snapshots without changing the current sculpt.

Snapshots store only slider strengths and visibility, not the strokes or
editable base. A recall leaves new layers as they are and reports missing
saved layers rather than applying their settings to a replacement. Recall
undoes as one sculpt edit. Capturing, renaming or deleting a snapshot is
saved with the project and is not part of sculpt Undo. Recall never arms
recording; it disarms the current layer if you recalled it hidden or at zero.

## Shape Snapshots and Restore Shape

**Submodels → Shape Snapshots** saves the visible, composed shape of the
selected submodel, unlike **Layer Presets**, which saves sliders across the
project. Accept or edit the suggested name and choose **Capture Shape**.
The Submodels controls follow this order: Sculpt Layers, Shape Snapshots, then
whole-project Layer Presets. **Record** chooses the layer receiving your brush
strokes; it does not choose a saved snapshot.

After changing the sculpt, choose the saved shape and **Use Restore Shape**.
This selects the source and opens the brush settings without arming a layer or
changing the sculpt. The brush shows the current source and destination in its two-step panel,
with inline readiness and recovery controls. Use **Manage shapes and layers**
to return to the management controls.
Arm a visible layer at nonzero strength, ideally a new layer so the repair
stays editable. Paint over just the areas you want to bring back. Brush size,
strength, falloff, pressure, masks and hidden faces behave as with ordinary
sculpting. Each finished stroke is one Undo.

Shape snapshots can be renamed or deleted without changing the sculpt. They
only work on their original fixed-topology layer stack, not on a copy, a
remesh, or a newly baked stack. Files with frozen shapes use format 11;
projects with only layers and slider presets use format 9 until explicit
stack lineage is needed (see below). A
single shape can store up to 250,000 vertices, with up to 1,000,000 vertices
and 32 shapes in a project.

Restore Shape's brush settings are for the current session. They aren't
exported with regular brush presets. If you delete a submodel, its frozen
shapes stay available to Undo. After you no longer need them, remove each
one explicitly from **Shape Snapshots → Unavailable shapes**.

## Restore Shape workflow refinements (format 11)

With Restore Shape selected, a compact, non-collapsing session window stays
available independently of the Brush dock. Its two-step controls show **Restore
from** this submodel’s Shape Snapshot and **Paint onto** the actual recording
Sculpt Layer. Capture current shape has an editable suggested name and selects
that source immediately. Capture on a fresh fixed-topology sculpt establishes
an empty stack; it does not create a visible layer or arm recording.

**New restore layer** creates and arms the named layer. **Record on existing
layer…** explicitly chooses an eligible visible layer at nonzero strength. A
source change never changes the destination. Hidden and zero-strength recording
layers remain identified with inline recovery controls; recording off, a missing
source, an empty stack, a hidden submodel, and incompatible topology/stack each
show their own blocker. Fully masked vertices and missed brush footprints never
produce the “already match” feedback. That feedback requires a nonzero brush
influence on eligible, unmasked vertices and no resulting positional change.

**Delete Layer** removes that layer’s contribution, including the first or last
layer, and is undoable. Other contributions remain unchanged. Deleting the
recording layer turns recording off; removing an earlier row preserves the
actual destination’s identity. Undo/Redo and reopening always leave recording
off. **Bake Visible** remains the distinct flattening operation.

An empty stack retains its base positions, connectivity and original lineage.
Saved shapes remain eligible through first/final deletion and save/reopen; create
and arm a layer to continue restoring. Ordinary base sculpt and topology/edit
operations stay guarded even with no live layers. To return to ordinary base
editing, explicitly Bake Visible; this ends that lineage and makes its saved
shapes unavailable. Undo of the bake restores compatibility. Copies, replacement
geometry and remeshed/baked stacks do not gain compatibility merely by matching
vertex counts or names.

Whole-project slider/visibility recalls are labelled **Layer Presets**, distinct
from saved geometry in Shape Snapshots. Presets match stable model and layer IDs,
skip deleted layers, and leave unrelated/new layers alone even if names match.
New layers, shape snapshots and presets have editable unique suggested names.

The on-disk adapter uses JSON, not a positional binary serializer. Format 11 adds
an optional `lineage` field to the sculpt stack; old v10 stacks read without it
and derive lineage from their original first layer. Deletion persists that ID
independently before removing the layer. Empty stacks require a nonzero lineage.
Saves containing explicit lineage use v11 even when presets are present. Older
readers reject v11 rather than silently interpreting a new first layer as the
original stack. Existing v7–v10 files remain readable.
