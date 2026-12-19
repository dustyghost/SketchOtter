# Edge loops and creases

[Documentation home](../../README.md#documentation)

Keep a rim sharp, add supporting geometry around an opening, or even out a rough border with **Mesh → Edges and creases**. Convert parametric primitives before editing their edges.

For a sharp corner, start with **Add crease**. For extra geometry around a hole, use **Support loops**. Hover over a disabled action, or focus it with Tab, to find out what it needs.

- [Choose a target](#choose-a-target)
- [Select edges and loops](#select-edges-and-loops)
- [Add support loops around a hole](#add-support-loops-around-a-hole)
- [Clean up an uneven border](#clean-up-an-uneven-border)
- [Crease and uncrease](#crease-and-uncrease)
- [Control subdivision smoothness](#control-subdivision-smoothness)
- [Add loops and creases to thickness](#add-loops-and-creases-to-thickness)

**Save a copy first**, then choose the level to keep. Changing creases or borders discards other stored levels. A large snapshot can exceed the [Undo budget](sculpting.md#undo-and-redo).

## Choose a target

| Target | Affected edges |
| --- | --- |
| Hole borders | Actual open mesh boundaries, including outer outlines |
| Masked region borders | Borders of complete masked polygons, using the submodel's selection threshold |
| Visible polygroup borders | Boundaries between visible groups, around isolated visible regions, and open borders |
| Selected edges | The current edge selection |

For these tools, a mask chooses the region to work on. **Select target borders** highlights its edges and changes the target to **Selected edges**. This is useful for checking the scope before applying an edit.

## Select edges and loops

1. Enable **Edge selection**. Wireframe turns on.
2. Click a visible edge. Hold **Shift** to add or **Ctrl** to remove an edge.
3. Choose **Expand loop** to extend along a crease/border chain or an unambiguous quad loop. Expansion stops at junctions.
4. Press **Escape** to return to sculpting.

**Select creases** selects existing visible crease edges and enters Edge selection mode. **Select target borders** and **Expand loop** also enter this mode, so the next click adjusts the selection. **Clear selection** clears the highlight without removing creases. Orange wire edges are creased; cyan overlays are selected. Selected overlays can be seen through the model, while clicking picks the visible surface.

![Creased edges selected on the subdivided cube](../images/crease-selection.png)

*Selected edges light up in cyan. Check the selection count before applying a change.*

Drag empty space to orbit while selecting, using the same pan and zoom modifiers as usual. A drag that starts on the model stays in edge selection. Right-drag and the navigation frame also orbit. Edge selections are temporary: mesh edits clear them, and saving does not preserve them.

## Add support loops around a hole

**Hole borders includes the outside edge of an open sheet.** To check which edges will change, choose **Select target borders** after choosing the target. The highlighted edges become the selection.

1. Set **Affected edges → Hole borders**.
2. Open **Support loops** and choose **Loop count**, from 1 to 8.
3. Set **Inset width**. Start around **0.15**; this is a fraction of nearby border-edge length.
4. Choose **Add support loops**.

![Open grid with a square hole before support loops are added](../images/edge-loops-before.png)

*Before: the inner hole and outer outline are both open borders.*

![The same grid with two inset quad loops around its hole and outer outline](../images/edge-loops-after.png)

*After: two support loops at width 0.30. The hole remains open and its original outline stays in place.*

Use **Masked region borders** or **Visible polygroup borders** for the same operation around those regions. Selected edges must form closed, nonbranching borders that separate a region. A random edge selection cannot be inset. Narrow or folded regions may require a smaller width; an invalid result leaves the original mesh intact.

## Clean up an uneven border

Choose the affected edges, open **Border cleanup**, set **Relax amount**, then choose **Relax borders**. This evens out positions along the existing border while keeping corners, junctions, and vertices touching hidden faces fixed. It does not fill holes, dissolve loops, or rebuild the whole mesh.

## Crease and uncrease

Choose **Add crease** to mark the targeted edges as permanently sharp during smooth subdivision. This adds no vertices. Smooth brushing also protects vertices on crease edges; other sculpt brushes can still reshape them.

To remove creases:

- **Remove crease** removes marks only from the current target.
- **Select creases**, then **Remove crease**, removes the selected visible creases.
- **Clear all creases** removes every crease on the active submodel, including hidden ones.

Removing a crease does not undo previous subdivision or restore an earlier shape. The next smoothing operation can round that edge.

Compare two smooth divisions of the same cube. The first cube has no crease marks. On the second, all twelve original edges were creased before dividing.

![The cube rounds off after two smooth divisions with no creases](../images/crease-smooth-before.png)

![The same cube keeps its corners when the original edges are creased](../images/crease-smooth-after.png)

## Control subdivision smoothness

1. Open **Mesh → Subdivision** and switch to the highest level.
2. Turn **Smooth** on to round the next level and set **Smoothness**, or leave **Smooth** off to add resolution without rounding.
3. Choose **Divide**. Changing the settings alone does not edit the model.

| Value | Result |
| --- | --- |
| Smooth off, or amount 0 | Add an editable level without rounding the shape |
| 0–1 | Blend between the original shape and subdivision smoothing |
| 1 | Full smoothing of uncreased areas; hard creases remain sharp |

![Level 2 of a rounded cube with Smooth enabled and 24 faces](../qa/evidence/unified-divide/900-smooth.png)

*Start with a cube. Turn on Smooth, set Smoothness to 1 and choose Divide. The corners round off.*

![Level 3 of the same cube with Smooth disabled and 96 faces](../qa/evidence/unified-divide/900-linear.png)

*Turn Smooth off and choose Divide again. The wireframe gains faces while the silhouette stays the same. To keep a sharp rim during a smooth Divide, crease it on the original level first.*

**Divide always adds an editable level.** Lower/Higher retains the coarse cage and finer sculpt detail, including when smooth and unsmoothed levels are mixed. Quads retain quad refinement and triangles retain triangle refinement. UVs, assigned paint images, masks and groups are carried forward. Undo restores the previous stack.

Mark creases before dividing; each rounded level retains the crease rule used when it was created. Show all faces before dividing with Smooth on. If the surface has disconnected vertex fans or inconsistent manifold edges, repair it or turn Smooth off. See [editable subdivision levels](mesh.md#add-subdivision-levels).

## Add loops and creases to thickness

Open **Submodels → Thickness · open meshes** to give an open surface a wall and rim.

1. Enable the modifier and choose a thickness.
2. Set **Rim loops** to add up to eight loops through the wall thickness.
3. Enable **Crease rim edges** to keep the front/rim and back/rim joins sharp.
4. Inspect the preview. **Apply Thickness modifier** converts primitives and resets subdivision levels. Choose it when ready to edit or smoothly subdivide the resulting shell.

Changes update the preview. Set Rim loops to zero or turn off Crease rim edges to remove them before applying. After applying, use edge selection and Remove crease normally.

![Thickness preview with two loops and rim creases](../images/thickness-modifier.png)

## Undo, saving, and limits

Each changed edge operation is one undo step. It keeps the active mesh level, discards stored levels, and disables adaptive/dynamic modes; Undo can restore the previous state while its snapshot is retained. Other submodels are unchanged. No-op crease edits do not add history entries.

Projects save crease marks and modifier settings. Creases survive linear/smooth subdivision, mirroring, slicing, extraction, and merging. OBJ does not store crease marks. Clear creases before enabling adaptive sculpt or voxel remeshing, which rebuild topology.

Loop insertion and smooth subdivision use the existing mesh-size limits and cancellable worker. These tools do not provide automatic retopology or general self-intersection repair.
