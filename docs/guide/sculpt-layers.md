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

Under **Sculpt Layers → Layer Snapshots · whole project**, enter a name and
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
