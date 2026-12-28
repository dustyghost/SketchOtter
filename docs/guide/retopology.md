# Rebuild edge flow and recover detail

[All modeling tasks](modeling.md) · [Documentation home](../../README.md#documentation)

Keep the detailed source so you can project its shape onto the rebuilt mesh. Use a guide path to steer the new edge flow.

[Build topology by hand](manual-retopology.md) · [Guide a retopology preview](#guide-a-retopology-preview) · [Try a first layout](#try-a-first-layout) · [Steer the edges](#steer-the-edges) · [Paint the density](#paint-the-density) · [Apply and recover detail](#apply-and-recover-detail)

## Guide a retopology preview

Guided retopology builds a new quad model and keeps the original. Leave one of the 64 submodel slots free.

Prepare the source before opening **Mesh → Guided retopology…**.

- Choose a closed manifold sculpt without UVs or textures.
- Show the active model and all its faces. Convert primitives and apply or remove temporary Thickness.
- For a visible attached array, choose **Edit source** to work on its source or **Make editable** to convert the array.
- Save any Surface paths you want to use as guides. Finish or cancel unfinished paths.

### Try a first layout

1. Set **Target quads**. Large models start at 10,000. The final count can vary.
2. Check the displayed triangle count. Raise **Input triangle limit** from 200,000 if the source exceeds it. Find this limit under **Advanced**.
3. Choose **Preview layout** without guides or paint. You can cancel while it runs.
4. Orbit the wireframe. Check fingers, folds and narrow gaps for coarse shapes or uneven poles. The solver cannot recognise body parts.

Check the guide count and density paint status above **Preview layout**. A zero next to a strength setting means that input is inactive.
If the starting grid fails, change **Target quads** and preview again. Your saved guides and paint stay in place.
**Cancel** discards the draft and restores the original paths. Undo density strokes separately.

### Try an automatic layout

**Automatic** pauses guide paths and density paint. It keeps symmetry and sharp bend settings. Choose **Guided** to restore your selection and paint strength.

For a head with recessed sockets, start at 3,600 quads. Choose **Guided → Select all** to try the saved loops. Check the layout shown above **Preview layout**.

- **Rounded** fits a single closed shape. The count changes in steps and loops can add rows. Sharp bends may soften.
- **Standard** suits hard edges, through-holes, long bent limbs and direction guides.

**Advanced → Layout** lets you override the suggestion. The tool runs one layout per preview. If Rounded fails on a deep undercut, choose Standard and set any path crossing the mirror plane to Direction. Fast and Optimized Quad Remesh are separate tools.

### Mirror the quad layout

1. Open [Symmetry](sculpting.md#symmetry), check **Enable symmetry**, choose one mirror axis and turn **Radial symmetry** off. Place the plane through the sculpt, then open **Guided retopology**.
2. Check **Follow model symmetry** and the displayed axis. The tool uses the positive side for both halves. A path drawn on either side steers both. Density strokes still follow the sculpt symmetry settings.
3. Choose **Preview layout**. Look for a shared row of edges on the plane and matching quads on both sides.

If the sides have different shapes, a mirrored result can lose detail or fail the surface check. Turn off layout mirroring and preview again to let the sides differ. Reopening the tool reads the model settings again. Multiple axes and radial symmetry leave layout mirroring off.

### Steer the edges

Change one setting at a time and choose **Preview layout** again.

- **Sharp bends.** Protection starts on at 45° and remembers changes. Set a threshold from 1° to 180° or turn protection off to let edges cross bends. The standard layout holds sharp corners in place. **Rounded layout** only pulls nearby edges towards bends and can soften corners. Creases can form loops, but junctions and poles can interrupt them. Protection adds no support loops.
- **Surface paths.** To add a guide, cancel the preview and draw on the active model with **Path Brush → Surface**. **Close loop** closes the draft. **Save & guide** saves and selects it here. Choose **Use as guide** for a saved surface path. For a free path, use **Attach saved path to surface** in Editable paths first. Under **Guide paths**, choose individual guides or **Select all**. Use the thumbnails to locate them. Orange highlights follow the preview. **Hide path overlay** reveals the edges underneath.
- **Path strength.** Adjust how strongly open or closed guides steer nearby edges. A direction guide alone cannot guarantee a loop. With **Follow model symmetry** off, **Mirror paths across X = 0** reflects only the guides.

A selected closed path starts as **Loop**. Choose **Direction** beside a path to steer nearby edges without requiring a complete loop. Open paths always use Direction. **Advanced → Path strength** only affects direction guides.

With **Follow model symmetry** enabled, matching eye guides with the same point count share one row. If separate eye rows appear, select just one. Both paths stay saved. A single eye guide also mirrors automatically. For a mouth, choose one closed lip contour that crosses the plane exactly twice. Rounded uses the positive half to build both sides. Standard requires each loop to stay on one side of the plane.

If you need a lip loop and a direction guide together, choose which to keep. Deselect the direction guide to keep the lip loop, or change the lip to Direction and use Standard to keep both guides.

### Follow a cut or group boundary

If the mesh has a vertex group with one closed border around its assigned faces, **Guide group boundaries** appears. The panel lists the groups and how their borders will be treated. The setting starts on for simple triangulated caps when there are no saved surface paths. It works in both Guided and Automatic. Toggle it off to compare the result without group loops.

- **Loop** asks Standard to build an edge loop along that border. The orange overlay shows the requested contour. No saved path is created.
- **Sharp crease** leaves a border already covered by **Protect sharp bends** to crease fitting. A partly sharp border is skipped to avoid competing constraints.
- With **Follow model symmetry**, group loops must lie on the positive side. Their reflection supplies the other side. The panel marks borders outside that source half as skipped.

To guide two nearby openings, select the saved path as **Loop** and enable **Guide group boundaries** for the other rim. Check the required loop count. Nearby openings can share surrounding grid edges when each loop still has room for its own strip of quads. If the strips cannot fit, raise **Target quads** or change one path to **Direction**.

Paint alone has no precise face border. Groups with multiple disconnected rims or branching edges need a saved surface path instead. If a loop cannot fit, turn off **Guide group boundaries** and draw a guide for just the region you want.

### Paint the density

Under **Advanced**, set **Shape adaptation** to zero for uniform spacing or raise it for more quads around bends.

1. Paint **More detail** (orange) or **Less detail** (blue). Adjust the paint radius and strength as needed.
2. Use **Erase** to return a region to automatic spacing (grey). **Density strength** controls how much the solver follows the paint.
3. Right-drag to orbit. Choose **Inspect** to stop painting.
4. Turn on **Show weights** above **Preview layout** to check the colours without painting. This shows the saved weights even when **Density strength** is zero. Preview switches back to the layout view.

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
