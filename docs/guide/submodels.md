# Organize parts and build primitives

[All modeling tasks](modeling.md) · [Documentation home](../../README.md#documentation)

Choose **Submodels** to work on one part. Save a copy before deleting a part or replacing its geometry.

[Submodels](#submodels) · [Select and organize parts](#select-and-organize-parts) · [Cut and combine solids with a Boolean stack](#cut-and-combine-solids-with-a-boolean-stack) · [Delete a submodel](#delete-a-submodel) · [Parametric primitives](#parametric-primitives)

## Submodels

### Select and organize parts

Open **Submodels**. Click a row or click an inactive surface in Sculpt mode to select it; sculpting starts on the next drag.

| Control | Result |
| --- | --- |
| Eye | Hide/show a model |
| Up / down | Reorder models |
| Duplicate | Copy the active surface, mask, and subdivision levels |
| Delete submodel | Confirm the named model to remove it, including hidden geometry and stored levels. Save a copy first |
| Extract masked | Copy fully selected faces into a new unmasked model |
| Group selector | Assign the model to an organizational group |
| Ungroup | Remove the folder while keeping its models |

The active model is clay-colored and inactive models blue-gray unless vertex-group colors override them. Hidden models cannot be sculpted or transformed. Inactive models display their lowest stored level without losing higher detail.

Extracted boundaries stay open and use a fresh subdivision stack. The selection threshold defaults to 50%. Add an existing mesh through [OBJ import](files.md#obj-import).

To move masked faces out of the source, use [Mask → Split masked](selection.md#split-masked-geometry).
It uses the same selection threshold, including soft masks, and preserves mask
values on the remaining source. The new part starts visible and unmasked,
even if the selected faces were hidden. Undo can restore the original model while the snapshot is retained.

### Cut and combine solids with a Boolean stack

1. Put the parts in the same Submodels group. The **Ungrouped** section also works as a group.
2. Each submodel row has a role selector. Set the bottom solid to **Add**. Moving upward, use **Add** to fuse a solid, **Subtract** to cut it away, or **Intersect** to keep the volume shared with the accumulated shape. **Regular** keeps a part separate. The eye bypasses a hidden operand.
3. Toggle **Boolean result** in Submodels or the View toolbar row to see the evaluated group in the main viewport. Change roles directly on any row or use the row arrows to change the order. Moving an Add above a cutter can fill the cut back in. Select a source row and use the transform handles to move the operand. Toggle the result off to see and sculpt the source surfaces.
4. In **Boolean method**, choose how to build the result. **Voxel** is the default. Its resolution controls how finely it samples the shape. A finer grid can recover narrow cuts. **Preserve surfaces** clips the source faces at each intersection and keeps intact quads, UVs, vertex paint, groups and creases away from the cut. Both methods support all three roles.
5. Choose **Bake result** to create a sculptable submodel and hide its sources. A voxel bake uses plain clay. A surface bake carries the surviving source attributes. Undo can restore the editable stack while its snapshot is retained. To revise a saved bake, hide the baked part and show its source operands again.

The preview uses the current mesh level of each operand. Use closed, consistently wound solids and apply temporary thickness first. For **Voxel**, show all faces and clear masks. **Preserve surfaces** also checks for self-intersections and stops if a cut would change protected faces. Textured operands need a shared atlas. Bake a linked array or path assembly into submodels to use its copies as operands. The project saves the method along with the roles, order, visibility and voxel resolution.

### Delete a submodel

**Save a copy first.** A large scene can exceed the [Undo budget](sculpting.md#undo-and-redo). If the model supplies linked instances, [bake the copies](instances.md#bake-fuse-export-and-limits) or remove the dependent sets before trying again.

1. Open **Submodels** and select the row you want to remove. Hidden models can be selected from the list too.
2. Scroll down in **Submodels** and click **Delete submodel**, or find it in **Search…**. Check the model name in the dialog and choose **Confirm delete**, or **Cancel** to keep it.
3. To restore it, check **Edit** for **Undo Delete submodel** or reopen your saved copy. Save the project to keep the removal after reopening.

![Delete submodel below the selected model name in the scrolled sidebar](../images/submodel-delete.png)

![The confirmation names Projection reference 1 and offers Cancel and Confirm delete](../images/submodel-delete-confirmation.png)

If the name is wrong, choose **Cancel** and select the intended row.

Deletion removes the whole model, including masks, subdivision levels, primitive settings and modifiers. The next model in the panel becomes active, or the previous one if you removed the last row. Other models retain their geometry and visibility.

Deleting the final submodel leaves a visible **Empty model** slot. You can create a primitive there or import another model; Undo can restore the deleted model while its history entry remains available. Deleting an already empty, reset slot does nothing. Reference images and brush presets stay in the project.

The eye only hides a model; **Delete submodel** removes it from the project. After projecting detail, use this control to remove an unwanted reference copy. Deletion is unavailable during mesh jobs and projection previews; finish or cancel those first. You can also right-click **Delete submodel** to assign a shortcut or add it to a custom menu.

## Parametric primitives

### Create a base shape

1. Choose **Primitive → Create primitive…**.
2. Confirm replacement of the active submodel's geometry, masks, and levels. Reopen your copy if the original no longer appears in Undo.
3. Choose a shape and adjust its controls.
4. Choose **Convert to sculpting mesh** when ready to use brushes or mesh operations.

Available shapes: Plane, Cube, Circle, UV sphere, Icosphere, Cylinder, Cone, Torus, Grid, and Shell.

### Shape a shell

Choose **Shell** in the shape list for a flat nautilus with an open mouth. Start with **Widening / turn** at 3 and the other shell sliders at zero.

- Change **Widening / turn** to set how much larger each successive turn gets. Increase **Axis distance** to open gaps between the turns.
- Increase **Drop / turn** to raise a spire. Orbit the view to see it from the side.
- Drag **Unfurl** toward 1 to straighten the coil into a horn. Increase **Taper** to narrow the tip while keeping the mouth the same size.
- Use **Per turn** for resolution along the coil and **Sides** for resolution around the opening.
- Enable **Closed end** to cap the mouth before converting for adaptive sculpting. The narrow tip is always closed.

### Adjust dimensions and resolution

Use the **Primitive** menu or **Submodels → Primitive**. Pin/dock the menu to keep its controls visible.

![Cube with width 1.4, height 0.8, depth 1.0, two spans per axis, and colored viewport handles](../images/primitive-cube.png)

*Dimensions change the shape; spans change its resolution. This cube has two spans on each axis.*

| Handle | Controls |
| --- | --- |
| Axis-colored square | Size along X (red), Y (green), or Z (blue) |
| Teal circle | Radius |
| Diamond | Resolution; drag left/right |
| White hover ring | The highlighted handle |

Hover for a label, or type precise values in the panel. Wireframe shows the axis-colored span lines. Plane/Grid and Circle lie in XY; cylinders, cones, and tori use Y as their main axis.

The recipe saves with the model and survives duplication, transforms, and reopening. Converting removes it but keeps the surface; Undo can restore the recipe while its snapshot remains. An unfilled Circle must be filled before conversion. Open surfaces need closing before adaptive sculpting or voxel remeshing.
