# Sculpt Layers

[Documentation home](../../README.md#documentation) · [Brushes](sculpting.md)

Record strokes on separate layers to vary their strength or hide them without
losing the original shape. You can also [save combinations of layers](#layer-presets)
or [restore part of a saved shape](#shape-snapshots-and-restore-shape).

## Try a reversible repair

1. Save your work and start a **New sphere**. Open **Submodels → Shape Snapshots**, enter *Round* and choose **Capture Shape**.
2. Under **Sculpt Layers**, create a layer named *Ridge*. Check **Recording into**, then draw a broad raised line with Standard. Stop recording.
3. Capture a **Submodel Layer Preset** with the ridge visible. Lower its strength, capture a second preset and recall the first. Check that the ridge regains its height.
4. Select *Round* under **Shape Snapshots** and choose **Use Restore Shape**. Under **Paint onto**, choose **New restore layer**. Check the recording destination before brushing across the middle of the ridge.
5. Stop recording and hide just the repair layer. The full ridge should reappear. Show it again, save the project, reopen it and compare the two states.

![Restore Shape showing the recording destination and New restore layer button](../validation/restore-shape-short-2026-12-16/after-recovery-640.png)

*Here the repair goes into Repair. Check the destination before your first stroke.*

If the brush seems inactive, look under **Paint onto**. Use **Show submodel**, **Show recording layer** or **Set recording strength to 100%** when offered. **Manage shapes and layers** opens the full controls. With recording off, strokes affect the base.

## Record a layer

Open **Submodels → Sculpt Layers**. Each submodel has its own layers. Start on
a fixed-topology sculpt mesh with one subdivision level and Dynamic Mesh and
adaptive topology turned off.

1. Enter a name and choose **New layer** to start recording. Check that **Recording into** names your layer before making a stroke.
   Try Standard in **Freehand** mode.
2. Use **Strength** to adjust how much a layer contributes and **Show** to
   toggle its visibility. You can adjust either control with recording on or off.
3. Choose **Stop recording** to sculpt on the base while keeping the current
   layer values. Edits on the base stay with the submodel as you adjust layers
   or recall presets. Choose **Record** on a layer to start recording again.

Supported freehand brushes include Standard, Clay, Inflate, Smooth, Flatten, Polish, Pinch, Crease and Restore Shape.

**If a stroke changes the base sculpt**, check the recording status. Hiding the recording layer
or lowering its strength below 0.001 pauses recording. To resume, enable
**Show**, raise **Strength** to at least 0.001 and
check that **Recording into** names the right layer. Each finished stroke
is one Undo action.

**Save a separate copy before deleting or baking.** [Undo is limited by memory](sculpting.md#undo-and-redo). **Delete Layer** removes one layer. **Bake Visible…** removes the entire
editable stack, including hidden layers. Show every layer you want to keep
and check its strength before confirming **Bake Visible**. The visible result
becomes the base and you can change topology again. Reopen the copy if the stack is no longer in history.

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
on a visible layer with strength of at least 0.001. Brush size, strength, falloff,
pressure, masks, and hidden faces work as with ordinary sculpting.

The brush needs the saved vertex topology of the original submodel. Snapshots
made in older versions may additionally require their original layer stack.
If a submodel has been deleted, its saved shapes appear in **Unavailable
shapes** and can be removed from there once you no longer need them.

Save the project as `.clay` to keep your presets and snapshots. Shape snapshots can store up to 250,000
vertices per submodel, with a total of 1,000,000 vertices and 32 snapshots per
project.
