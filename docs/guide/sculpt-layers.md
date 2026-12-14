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

## Layer Snapshots

In **Submodels → Layer Snapshots**, enter a name and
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
selected submodel, unlike **Layer Snapshots**, which saves sliders across the
project. Add a Sculpt Layer, enter a name and choose **Capture Shape**.
The Submodels controls follow this order: Sculpt Layers, Shape Snapshots, then
whole-project Layer Snapshots. **Record** chooses the layer receiving your brush
strokes; it does not choose a saved snapshot.

After changing the sculpt, choose the saved shape and **Use Restore Shape**.
This selects the source and opens the brush settings without arming a layer or
changing the sculpt. The brush shows the current named **Restore source**, the
**Record destination**, and any reason it cannot paint yet. Use **Show Shape
Snapshots** in the brush settings to return to the source controls.
Arm a visible layer at nonzero strength, ideally a new layer so the repair
stays editable. Paint over just the areas you want to bring back. Brush size,
strength, falloff, pressure, masks and hidden faces behave as with ordinary
sculpting. Each finished stroke is one Undo.

Shape snapshots can be renamed or deleted without changing the sculpt. They
only work on their original fixed-topology layer stack, not on a copy, a
remesh, or a newly baked stack. Files with frozen shapes use format 10;
projects with only layers and slider snapshots still save as format 9. A
single shape can store up to 250,000 vertices, with up to 1,000,000 vertices
and 32 shapes in a project.

Restore Shape's brush settings are for the current session. They aren't
exported with regular brush presets. If you delete a submodel, its frozen
shapes stay available to Undo. After you no longer need them, remove each
one explicitly from **Shape Snapshots → Unavailable shapes**.
