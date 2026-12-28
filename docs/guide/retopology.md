# Rebuild edge flow and recover detail

[All modeling tasks](modeling.md) · [Documentation home](../../README.md#documentation)

Keep the detailed source so you can project its shape onto the rebuilt mesh. Use a guide path to steer the new edge flow.

[Build topology by hand](manual-retopology.md) · [Guide a retopology preview](#guide-a-retopology-preview) · [Try a first layout](#try-a-first-layout) · [Steer the edges](#steer-the-edges) · [Paint the density](#paint-the-density) · [Apply and recover detail](#apply-and-recover-detail)

## Guide a retopology preview

Guided retopology builds a new quad model and keeps the original. Leave one of the 64 submodel slots free.

Prepare the source before opening **Mesh → Guided retopology…**.

- Choose a closed manifold sculpt without UVs or textures. The Integer grid solver is experimental.
- Show the active model and all its faces. Convert primitives and apply or remove temporary Thickness.
- For a visible attached array, choose **Edit source** to work on its source or **Make editable** to convert the array.
- Save any Surface paths you want to use as guides. Finish or cancel unfinished paths.

### Try a first layout

1. Set **Target quads**. Large models start at 10,000. The final count can vary.
2. Check the displayed triangle count. Raise **Input triangle limit** from 200,000 if the source exceeds it.
3. Choose **Preview layout** without guides or paint. You can cancel while it runs.
4. Orbit the wireframe. Check fingers, folds and narrow gaps for coarse shapes or uneven poles. The solver cannot recognise body parts.

A difficult layout can fail or reach the solve limit. A failed preview leaves the original intact.
**Cancel** discards the draft and restores the original paths. Undo density strokes separately.

### Mirror the quad layout

1. Open [Symmetry](sculpting.md#symmetry), check **Enable symmetry**, choose one mirror axis and turn **Radial symmetry** off. Place the plane through the sculpt, then open **Guided retopology**.
2. Check **Mirror layout** and the displayed axis and centre. The tool uses the positive side for both halves. A path drawn on either side steers both. Density strokes still follow the sculpt symmetry settings.
3. Choose **Preview layout**. Look for a shared row of edges on the plane and matching quads on both sides.

If the sides have different shapes, a mirrored result can lose detail or fail the surface check. Turn off **Mirror layout** and preview again to let the sides differ. Reopening the tool reads the model settings again. Multiple axes and radial symmetry leave layout mirroring off.

### Steer the edges

Change one setting at a time and choose **Preview layout** again.

- **Sharp bends.** Protection starts on at 45° and remembers changes. Set a threshold from 1° to 180° or turn protection off to let edges cross bends. Sharp corners stay fixed under protection. Creases can form loops, but junctions and poles can interrupt them. Protection adds no support loops.
- **Surface paths.** To add a guide, cancel the preview, save a path in **Editable paths** and reopen Guided retopology. Under **Edge direction**, choose individual guides or **Select all**. Use the thumbnails to locate them. Orange highlights follow the preview. **Hide path overlay** reveals the edges underneath.
- **Path strength.** Adjust how strongly open or closed guides steer nearby edges. A closed guide cannot guarantee a loop. With **Mirror layout** off, **Mirror paths across X = 0** reflects only the guides.

### Paint the density

Under **Polygon density**, set **Shape adaptation** to zero for uniform spacing or raise it for more quads around bends.

1. Paint **More detail** (orange) or **Less detail** (blue). Adjust the paint radius and strength as needed.
2. Use **Automatic / erase** to return a region to automatic spacing (grey). **Density strength** controls how much the solver follows the paint.
3. Right-drag to orbit. Choose **Inspect** for normal navigation and preview again.

Density paint saves with the model independently of the sculpt mask.

### Apply and recover detail

**Apply as new model** moves *all* saved Surface paths on this model, including unselected paths.
Preview checks them against the **Distance** in Editable paths (initially 0.2 model units).
If a path cannot attach safely, the preview names it and leaves the document unchanged.

The new model keeps path IDs and open or closed settings. Free paths and other models’ paths stay put.
Vertex paint, sculpt mask, density and selection weights transfer by interpolation. Face-group borders may shift.
**Undo** reverses the mesh and path changes together.

The hidden original below retains its topology and subdivision levels.
Subdivide the result if needed, reduce its mask where vertices should move and [project the original detail](#recover-detail-after-remeshing).
Save the project to keep both models.

[Feasibility decision, matched wireframes and measurements](../validation/guided-retopology/README.md)

## Recover detail after remeshing

Keep an unchanged reference before rebuilding topology, then move the remeshed vertices back toward that surface.

1. In **Mesh → Detail projection**, select **Keep reference copy**. This adds a hidden reference submodel immediately below the active model and saves it with the project.
2. Remesh or adaptively sculpt the active target. The reference keeps its original surface and subdivision levels. Add resolution if the target is too coarse to represent the details you want back.
3. Open **Mesh → Detail projection → Project details…**. Choose the reference, or select **Use model below**. The dialog names the reference and the active target; only the target moves.
4. Set **Maximum distance** in model units. Start small near thin walls or nearby parts. Use **Strength** below 1 for a partial blend; target masks reduce movement further.
5. Select **Preview projection**. Drag the viewport to orbit and scroll to zoom. Read the counts of moved, protected, out-of-range, opposing, ambiguous and safety-limited vertices.
6. Select **Apply projection** to commit one undoable edit. **Cancel**, closing the window or **Escape** discards the preview. Changing reference or settings requires another preview.

![Detail projection preview with source, target, distance, strength and match counts beside the remeshed model](../images/detail-projection-preview.png)

The hidden reference stays unchanged while the active model previews the recovered surface.

You can select any other submodel as a reference, including one lower in the Submodels panel. **Use model below** follows the panel's grouped order. To project a lower submodel *from* an upper one, cancel, activate the lower target, reopen Project details, and choose the upper reference. Choose a submodel as the reference. [Sculpt layers](sculpt-layers.md) store strokes on a submodel and cannot be selected as separate references.

The reference uses its stored active surface, even when inactive models display a coarser level. A different stored subdivision level of the target is also available as a reference. Projection preserves target topology and its existing compatible level stack; switching levels uses the normal detail-preserving level behavior. Incompatible stacks are rejected. Reference and target must already line up in space. Convert a target primitive and apply or remove temporary Thickness modifiers before projecting.

Whole-model hiding keeps a reference out of the way without disabling it. Individually hidden reference faces are excluded. Hidden target faces and their boundary vertices remain fixed; fully masked vertices stay fixed too. Target masks, groups, creases and quads are retained.

Projection follows locally averaged surface directions to keep neighbouring vertices from bunching around steep rims. It does not smooth the target's positions. Vertices with no reference hit within the distance stay in place. The closest opposing sheet is skipped rather than searching through it; near-equal matches on disconnected parts are skipped as ambiguous. Triangle safety can reduce movement to prevent neighbouring faces folding back against each other. Very sharp details may need a denser target mesh. These checks cannot infer which overlapping surface you intended, so inspect folds and thin walls before applying. Projection moves existing vertices; it cannot restore detail finer than the target topology can represent.
