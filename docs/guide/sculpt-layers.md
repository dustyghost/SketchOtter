# Sculpt Layers

Open **Submodels → Sculpt Layers**. Each submodel has its own layers. Start on
a fixed-topology sculpt mesh with one subdivision level and Dynamic Mesh and
adaptive topology turned off.

1. Enter a name and choose **New layer** to start recording. Use a supported
   freehand brush such as Standard, Clay, Inflate, or Smooth.
2. Use **Strength** to adjust how much a layer contributes and **Show** to
   toggle its visibility. You can adjust either control with recording on or off.
3. Choose **Stop recording** to sculpt on the base while keeping the current
   layer values. Edits on the base stay with the submodel as you adjust layers
   or recall presets. Choose **Record** on a layer to start recording again.

The Layers section shows where your strokes go. A hidden layer or a layer at
zero strength pauses recording. Each finished stroke is one Undo action.

**Delete Layer** removes that layer's contribution. **Bake Visible** flattens
the visible result into the base and lets you use topology-changing operations
again. Either action can be undone.

## Layer Presets

**Submodel Layer Presets** saves the selected submodel's layer strengths and
visibility settings. **Project Layer Presets** saves those settings across
all submodels. Use **Capture** to save the settings and **Recall** to apply a
preset. For example, save the settings for a T-pose and for a second pose,
stop recording, and add surface detail. Move the sliders or recall either
pose and continue sculpting with those edits in place.

A recall applies to the matching layers in one Undo step. Layers added since
capture keep their current values. If a saved layer is gone, recall skips it
and reports how many were skipped. Capturing, renaming, and deleting presets
are saved with the project independently of sculpt Undo.

## Shape Snapshots and Restore Shape

**Submodels → Shape Snapshots → Capture Shape** saves the visible shape of the
selected submodel, including any strokes made with recording off. You can
capture a shape on a submodel with or without layers.

Select a saved shape and choose **Use Restore Shape**. The Restore Shape
window shows the source under **Restore from**, and where your strokes will go
under **Paint onto**. With recording off, brush over the areas you want to
bring back on the base sculpt. To keep your repairs in a layer, start recording
on a visible layer with nonzero strength. Brush size, strength, falloff,
pressure, masks, and hidden faces work as with ordinary sculpting.

The brush needs the saved vertex topology of the original submodel. Snapshots
made in older versions may additionally require their original layer stack.
If a submodel has been deleted, its saved shapes appear in **Unavailable
shapes** and can be removed from there once you no longer need them.

Submodel layer presets and new shape snapshots save in project format 12.
Earlier projects open normally. Shape snapshots can store up to 250,000
vertices per submodel, with a total of 1,000,000 vertices and 32 snapshots per
project.
