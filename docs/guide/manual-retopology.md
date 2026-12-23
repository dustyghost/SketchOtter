# Manual retopology

Use **Modeling** to build a separate low-resolution mesh over a sculpt. Save a copy of the project first. Work on a single subdivision level and turn off symmetry for projection.

## Draw with Topology Brush

1. Select the sculpt in **Submodels**. On a fresh sphere, choose **Topology Brush** beside **Tube** in the **Brush Library**. You can also open it from **Modeling → Manual retopology**. The brush works directly on the active sculpt.
2. Draw two parallel strokes. Cross both with two more strokes, letting each run a little beyond the others. Lift after each stroke. Green dots mark corners. An orange patch previews a quad and red marks a triangle. Open outlines and cells with more than four corners stay unfilled.
3. Orbit using the viewport **Orbit** control or the secondary mouse button. Keep drawing on the visible surface. For a second quad, extend the parallel strokes from their ends and draw one more crossing stroke.
4. Leave **Thickness** at zero for a single surface. For a solid accessory, enter a positive thickness in model units. The coloured preview shows the surface layout. Walls are added on creation.
5. In **Draw** mode, tap the sculpt without dragging, or choose **Create submodel**. The new mesh opens in Modeling with projection aimed at the original sculpt. Save your project to keep both submodels.

### Refine and repair a drawing

**Straight** or Shift-drag projects a straight screen line onto the sculpt. Start or end within nine screen pixels of a visible line or dot to snap. End on a line to make a T-junction. The brush samples a freehand stroke at roughly six to nine screen pixels. Intersections and joined endpoints form the corners. Small bends between them do not add mesh vertices.

Choose **Move** and drag a green dot to reshape its connected strokes, or drag between dots to bend a curve. Press Escape during a drag to cancel. Draw on one connected, visible part at a time. The brush follows the active surface even in masked areas. It leaves the source geometry and masks intact. It draws only the strokes you make, without mirroring them. Switch off symmetry before editing the projected mesh.

Try drawing a diagonal between opposite dots of an orange quad. Both halves turn red. Hold Alt and swipe across the diagonal to remove it. The adjacent quad stays intact. To remove a vertex and its incident spans, Alt-tap a green dot. **Erase** offers the same gestures without a modifier. Release Alt to return to the previous tool.

![Two red triangles sharing a diagonal next to one orange quad](../images/topology-brush-diagonal.png)

Redraw the diagonal to repair the triangles or choose **Fill erased cells** to fill the enclosed gap as a quad. **Undo** and **Redo** in the brush step through stroke edits.

![The erased diagonal leaves an empty cell beside the surviving quad](../images/topology-brush-hole.png)

### Keep a drawing and reopen it

Choose **Keep strokes** and save the project as a .clay file. Reopen it, select the original sculpt in **Submodels**, then choose **Topology Brush**. Each sculpt holds one drawing. Creating a submodel also keeps the drawing on the sculpt. Saving keeps the current layout and settings. The Undo list lasts only for the session.

**Close → Discard strokes** drops changes since you last kept the drawing. After generating a mesh, choose **Continue drawing topology** or use the app’s **Undo** while creation is the latest edit. The mesh returns to editable strokes. If you open a kept drawing later and generate again, you get another submodel.

Changes to the sculpt’s geometry or hidden faces can make the saved drawing stale. Restore the original surface to resume it or choose **Start new drawing**. Keeping or generating the new drawing replaces the old one. Deleting the sculpt also deletes its drawing. Use Undo to recover it.

## Start with a strip

1. On the sculpt, use [Path Brush → Surface](paths.md) to place a short path along a feature such as a brow. Choose **Complete path**.
2. Enable **Modeling** and open **Manual retopology**. Choose **Quad strip from last path**. Set **Segments** and **Width**.
3. Choose **Preview topology**. Check both sides of the strip as you orbit. If the strip folds, reduce its width and preview again. **Cancel preview** discards the draft.
4. Choose **Create submodel**. The new mesh becomes active. The original sculpt stays visible and serves as the projection target. Save the project to keep both meshes and the original paths. Undo reverses creation in one step.
5. Choose **Edge → Extrude edge** and drag an open edge outwards. Orbit and continue from another view. Use **Move** to adjust the spacing. Use **Escape** to cancel a live edit.

To see the new edges over a shaded sculpt, turn on **Show wireframe** and choose [Wire settings → Active submodel only](navigation.md#choose-a-wireframe-mode). Choose **Transparent** to see the sculpt through the new mesh.

You can also start from a four-point perimeter path, [closed rings](paths.md#draw-a-ring-with-one-pen-drag) made in order along a limb, or intersecting paths. **Bridge closed contours** uses every closed path on the active model. Use **Segments** to set the common ring count.

Enable **Preview path intersections** in **Path Brush → Surface** to see enclosed faces after each stroke. Complete each path. To create the editable mesh, choose **Modeling → Manual retopology → Fill path intersections** and use the same join tolerance. This uses the straight segments between path control points. Draw two parallel paths and cross them with two more. Adjust **Join tolerance** in model units to join nearby crossings. Inspect the result from several angles before applying. Keep the tolerance smaller than gaps between folds. Triangles and quads keep their boundaries. Larger cells are triangulated and the extra edges are visible. Open strokes remain on the sculpt. Editing a path later does not change a mesh you already created.

## Extend and refine

With **Project onto surface** enabled, choose **Select** and open **Manual retopology**.

- Choose **Quad Draw** and tap four corners in perimeter order. A green marker indicates an existing vertex. Reuse both ends of a border to share it. Escape clears pending corners. Hold Alt and click a highlighted edge or vertex to remove it and its incident faces.
- Choose **Grab** to drag a local patch. **Pinch** and **Spread** adjust spacing. Drag along the intended line with **Straighten**. **Relax** averages neighbouring positions and **Reproject** refits the patch. Each gesture affects the area around its starting point on release.
- **Pin** sets the sculpt mask. Shift removes the mask in the affected area. Choose **Off** to resume ordinary selection.
- Turn on **Inspect topology** to see borders in gold, triangles in pink, irregular interior vertices in violet and non-manifold edges in red. Use **X-ray** to inspect obscured geometry. **Check reference penetration** marks face centres behind a front-facing reference with red circles. Check several views because this samples only the centre of each face.

## Project an existing mesh

Enable **Project onto surface** in Modeling. **Visible submodels** excludes the active mesh. Hide unrelated models or choose a named target with a saved path identity. Use a small positive **Surface offset** to lift edited vertices above the reference. Movement, rotation, scaling, edge and point extrusion, loop edits, bridges and boundary fills fit changed vertices to the reference. Face extrusion keeps its depth.

**Select through references** is on by default while projecting. You can pick vertices, edges and faces even where a flat quad dips under the sculpt at zero offset. With **Show wireframe** in **Visible surface** mode, cyan lines show covered edges. Hover over an edge to highlight it, then drag with **Extrude edge** or **Move**.

Only projection targets let clicks through. Choose a named reference to keep other parts in front from passing clicks through, or turn off **Select through references** to let every foreground surface block picking. The active mesh still hides its own rear components. Picking through a reference leaves the mesh and **Surface offset** unchanged.

Projection uses nearby surface points. A large move around a sharp fold can be rejected or land on a different part of the same sheet. Work in small steps. A coarse face can pass through a curved sculpt even when its corners touch the surface. Add divisions where necessary. Disable projection to resume free editing.
