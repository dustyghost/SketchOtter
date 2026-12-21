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

Available shapes: Plane, Cube, Circle, UV sphere, Icosphere, Cylinder, Cone, Torus, Grid, Shell and Spiral.

### Make a flat spiral, spring or screw

Choose **Spiral** in the primitive shape list. Use **Shell → Spiral** for a growing seashell instead. Hover over teal circles to identify them and drag left or right. Press **F** to fit a long shape. Switching between Flat, Spring and Screw loads that mode’s starting values. Undo restores the previous settings.

- **Flat** winds a wire in the XY plane. Set **Turns**, **Start radius** and **End radius**. If adjacent turns overlap, reduce **Wire radius**, increase the difference between the radii or use fewer turns. Equal radii retrace a circle.
- **Spring** rises along Y. **Pitch** sets the rise per turn. Match the start and end radii for a cylinder or change one for a conical spring. **Wire aspect** flattens the cross-section and **End scale** tapers it. **Phase** rotates the start.
- **Screw** builds a threaded shaft. Keep the two radii equal for a straight shaft. Set **Point length** above zero for a tapered tip. **Thread depth** raises the crest above the shaft. **Thread width** controls the fraction of each pitch covered by a thread. Try V, rounded, trapezoid or square threads. **Left handed** reverses the helix.
- Set **Starts** to 2 for two interleaved threads. Shaft length equals **Pitch** times **Turns**. The advance of one thread over a full revolution (lead) equals pitch times starts. The head adds to the length. Choose **None**, **Round** or **Hex** under **Head**. Orbit above the head to see the optional **Hex socket**.

These dimensions precede overall scaling. Use **Resolution** to adjust tessellation. The screw enforces minimum sampling and rounds the side count up to a multiple of six. Check the surface in wireframe before converting. Screws are sculpting meshes with approximate profiles, without manufacturing tolerances.

### Shape a shell

Choose **Shell** in the shape list. Select **Spiral** for a coil or horn, or **Bivalve** for one cupped half of a clam. Each mode remembers its shape settings. Both share the ridge profile, texture, lip controls and growth curves. In Sculpt mode, hover over a teal circle to see its name and value. Drag left to decrease it or right to increase it. The lines point to the part of the shell each circle controls. Use the **Primitive** panel for precise values.

**Load shell preset…** replaces shape settings and growth curves while keeping size and placement. Try Ammonite for transverse ridges, Conch for spines, Turritella for an eight-turn spire or Oyster for an irregular valve.

#### Make a clam or scallop

1. Select **Bivalve**. Orbit to see the domed outside, hollow inside and joined rim. Drag the **Cupping** circle near the middle to deepen the bowl.
2. Adjust **Fan angle** to spread the lip and **Hinge width** to change the short, straight edge. **Asymmetry** bends the fan to either side.
3. Set **Roundness** to 1 and **Radial ribs** to 0 for a rounded clam with growth lines. Set **Growth rings** to 0 as well for a smooth surface. For a scallop, lower **Roundness** to 0, try 14 ribs and raise **Rib height**. **Growth rings** and **Ring height** add curved ridges across the fan. Set either count to zero to remove that pattern. Increase the count again to see changes in height. Resolution adjusts automatically.
4. Check **Wall thickness** from the side. It measures the gap between the surfaces along the local depth axis. The rim is already joined, so you can **Convert to sculpting mesh** without a cap.

Open **Hinge and pair** to move the hinge, extend the ears, shift the cup or serrate the rim. Select **Paired valves** and drag **Opening** to see the inside. The pair consists of two separate closed surfaces in one editable primitive. Ease the width curve or hinge settings if an edit would fold the lip.

For a narrow mussel, try **Fan angle** at 38, **Asymmetry** at 0.45 and **Radial ribs** at 0.

#### Make a spiral or horn

Select **Spiral** to start with a flat nautilus and an open mouth.

1. Start with **Taper** at 1 for natural growth. Drag it to 0 for the same base width from tip to mouth before growth curves, flaring and surface detail. The inner turns spread out to make room. Above 1 the tip narrows further. The mouth stays put.
2. Set **Turns** for the length of the coil. Try 0.5 for a short curl. Lower **Widening / turn** to 2 to reach eight turns, or reduce **Turns** to allow faster growth.
3. Increase **Axis distance** to open gaps. Drag **Drop / turn** away from zero to raise a spire. Negative values reverse the direction. Orbit to see the height.
4. Set **Mouth aspect** below 1 to flatten the opening or above 1 to stretch it along the coil axis. A value of 1 gives a circle before scaling.
5. Drag **Unfurl** to 1 to straighten the coil. Try **Turns** at 0.5 and **Taper** at 0 for a short tube, then raise **Taper** for a horn.

If the shell grows beyond the view, press **F** to fit the visible models from the front. **Undo** reverses a handle drag. Projects saved with the earlier Shell controls keep their shape. Their old Taper values read one unit higher.

Use the diamond handles for **Per turn** (resolution along the coil) and **Sides** (resolution around the opening). The tip is always sealed. Click the gold square at the mouth or enable **Closed end** in the panel to cap the mouth before converting for adaptive sculpting, or choose **Hollow wall** to keep an open mouth. Inspect tight coils from several angles before conversion. If turns intersect, raise **Per turn** for smoother curves or increase **Axis distance**.

#### Shape the mouth and add ridges

In **Shell → Spiral**, expand **Coil and opening**. Reverse the winding, vary the pitch of a raised spire, or choose an oval, triangular or teardrop opening. Rotate the opening or extend a **Siphonal canal**. **Whorl overlap** enlarges the turns and can create intersections. Inspect tight turns before conversion.

Choose **Hollow wall** to keep the mouth open with an inner surface, joined rim and sealed tip. **Wall fraction** is relative to the local radius. A hollow shell can be converted for sculpting without a cap. Choosing **Closed end** instead removes the inner surface and fills the mouth.

1. Expand **Ridges and texture**. Set **Longitudinal ribs** above zero for fluting and **Growth ridges** above zero for bands around the spiral. Bivalves use **Radial ribs** and **Growth rings** in the main panel.
2. Change **Profile**, **Rib width** and **Sharpness**. Twist shifts the ribs along the growth path. **Growth bias** redistributes the bands. **End falloff** softens both ends. Add spines along ribs or change **Seed** to vary noise and irregularity.
3. Use **Lip and interior** to flare the rim, thicken the lip and add waves. **Smooth inside** reduces relief on the inside of a wall.
4. Under **Growth curves**, choose Width, Ridge height, Ridge spacing, Twist or Wall thickness. Drag keys on the chart or use **Add key**. Curves run from tip or hinge to rim. The 1× line leaves the underlying control unchanged. A multiplier needs a nonzero setting, so set Twist before shaping its curve. Use **Reset curve** to restore a flat multiplier.

### Adjust dimensions and resolution

Use the **Primitive** menu or **Submodels → Primitive**. Pin/dock the menu to keep its controls visible.

![Cube with width 1.4, height 0.8, depth 1.0, two spans per axis, and colored viewport handles](../images/primitive-cube.png)

*Dimensions change the shape; spans change its resolution. This cube has two spans on each axis.*

| Handle | Controls |
| --- | --- |
| Axis-colored square | Size along X (red), Y (green), or Z (blue) |
| Teal circle | Radius or shell shape |
| Diamond | Resolution; drag left/right |
| White hover ring | The highlighted handle |

Hover for a label, or type precise values in the panel. Wireframe shows the axis-colored span lines. Plane/Grid and Circle lie in XY; cylinders, cones, and tori use Y as their main axis.

The recipe saves with the model and survives duplication, transforms, and reopening. Converting removes it but keeps the surface; Undo can restore the recipe while its snapshot remains. An unfilled Circle must be filled before conversion. Open surfaces need closing before adaptive sculpting or voxel remeshing.
