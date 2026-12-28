# Organize parts and build primitives

[All modeling tasks](modeling.md) · [Documentation home](../../README.md#documentation)

Choose **Submodels** to work on one part. Save a copy before deleting a part or replacing its geometry.

[Submodels](#submodels) · [Select and organize parts](#select-and-organize-parts) · [Cut and combine solids with a Boolean stack](#cut-and-combine-solids-with-a-boolean-stack) · [Delete a submodel](#delete-a-submodel) · [Parametric primitives](#parametric-primitives)

## Submodels

### Select and organize parts

Open **Submodels**. Click a row or click an inactive surface with X-ray off in Sculpt mode to select it; sculpting starts on the next drag.

| Control | Result |
| --- | --- |
| Rename | Edit the name in its row, then press Enter or click Apply. Cancel discards the draft. You can also double-click the name. |
| Eye | Hide/show a model |
| X-ray | See through this part while keeping its outline visible |
| Up / down | Reorder models |
| Duplicate | Copy the active surface, mask, and subdivision levels |
| Delete submodel | Confirm the named model to remove it, including hidden geometry and stored levels. Save a copy first |
| Extract masked | Copy fully selected faces into a new unmasked model |
| Group selector | Assign the model to an organizational group |
| Ungroup | Remove the folder while keeping its models |

To sculpt an eye inside a head, select the eye’s row. Check **X-ray** below the head’s visibility button. The head becomes translucent. Brush over the eye to sculpt it through the head. The brush skips inactive X-ray parts. Other visible parts in front can still block it.

Choose **X-ray all visible submodels** to see through the whole assembly. The selected part stays editable even when translucent. Choose another row to change the sculpt target. Hidden parts stay hidden. Turn it off to return to the individual row settings. Click **X-ray** again on the head to restore its shading. These settings last only for the current session and leave saved materials and exports unchanged.

The active model is clay-colored and inactive models blue-gray unless vertex-group colors override them. Hidden models cannot be sculpted or transformed.

Enable **View → Keep inactive subdivision levels** to keep each part at its current level when you select another one. SketchOtter remembers this preference across restarts. Leave it off for a faster preview on dense scenes. By default, inactive parts without vertex materials or textures use their lowest stored level. Reselecting a part shows its editing level again. [Render scene](materials.md#render-the-scene-to-png) has separate subdivision controls.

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

1. Open **Primitive**. Choose **Basic**, **Forms** or **Mechanical** and click a shape icon.
2. If you’re replacing a sculpt, check the submodel name before confirming. Replacement removes its geometry, masks and subdivision levels. Choose **Cancel** to keep it.
3. Adjust the shape in the panel or on the model. Picking another icon while editing replaces the recipe. **Undo** restores the previous shape.
4. Choose **Convert to sculpting mesh** when ready to use brushes or mesh operations.

**Basic** includes Cube, UV sphere, Icosphere, Cylinder, Cone, Torus, Plane, Grid and Circle. **Forms** includes Capsule, Rounded Box, Prism, Pipe / Elbow, Lathe and Shell. **Mechanical** includes Gear, Spiral, Spring, Screw, Bolt, Nut and Washer.

Hover over a handle to see its value, what it changes and which way to drag. Follow **+** to increase the value or **−** to decrease it. The value updates as you drag. Diamonds adjust resolution. Click a gold square to toggle a cap. **Undo** reverses an edit.

Turn on **Show handle names** in the Primitive panel to keep names visible while you work. This setting lasts for the session. If handles are crowded, zoom in or orbit the model.

### Shape a form or gear

| Tile | Try this |
| --- | --- |
| Capsule | Drag **Straight length** to separate the rounded ends. Increase **Cap steps** to smooth them. |
| Rounded Box | Increase **Corner radius** to soften all edges. **Corner steps** adds detail along each bend. |
| Prism | Set **Sides** to 3 for a triangle or 6 for a hexagon. Reduce **Top scale** to taper it. Increase **Twist** to rotate the top. Sharp twists add extra height steps automatically. |
| Pipe / Elbow | Set **Bend** to zero for a straight open tube or 90° for an elbow. Reduce **Inner hole** to thicken the wall. |
| Lathe | Drag the six profile points from **Foot** to **Rim**. Narrow **Neck** and widen **Belly** to turn a bottle shape around the vertical axis. Use **Inner hole** to hollow it out. |
| Gear | Adjust **Teeth**, **Tooth height** and **Tooth width**. Set **Inner hole** for a centre opening. The teeth are straight-sided modelling approximations. |

### Make a tube, vase or open surface

1. Choose **Forms → Lathe**. Set **Inner hole** to **75%** or drag its teal handle to the right. The opening follows the profile from rim to foot. Orbit above and below the model to inspect it.
2. Leave **Cap top** and **Cap bottom** enabled to join the outer and inner surfaces at both rims. The hole goes all the way through.
3. Enable **Solid base** to make a vase with an open mouth and a recessed floor. This option also works on Cylinder, Cone and Prism with a hole and bottom cap.
4. For a single open surface, set **Inner hole** to zero and disable the cap at either end. With a nonzero hole, disabling a cap leaves the inner and outer edges unjoined. Keep both rims joined for a closed mesh before adaptive sculpting.

On **Circle**, enable **Fill circle** and increase **Inner hole** to make a flat ring. A pointed **Cone** opens its tip slightly when hollowed. **Pipe / Elbow**, **Spiral** and **Spring** use **Cap start** and **Cap end** along their paths. On **Screw** and **Bolt**, the hole runs down the shaft and its width is limited by the narrowest part, including the point and drive. For **Nut** and **Washer**, **Inner hole** sets the matching shaft radius before clearance and thread detail.

### Make a flat spiral, spring or screw

Pick a **Mechanical** tile. **Spiral** starts in **Flat** mode. Use **Shell → Spiral** for a growing seashell instead. Hover over teal circles to identify them and drag left or right. Press **F** to fit a long shape. Switching modes loads the new shape’s starting values, keeping shared thread settings between fasteners.

- **Flat** winds a wire in the XY plane. Set **Turns**, **Start radius** and **End radius**. If adjacent turns overlap, reduce **Wire radius**, increase the difference between the radii or use fewer turns. Equal radii retrace a circle.
- **Spring** rises along Y. **Pitch** sets the rise per turn. Match the start and end radii for a cylinder or change one for a conical spring. **Wire aspect** flattens the cross-section and **End scale** tapers it. **Phase** rotates the start.
- **Screw** builds a threaded shaft. Keep the two radii equal for a straight shaft. Set **Point length** above zero for a tapered tip. **Thread depth** raises the crest above the shaft. **Thread width** controls the fraction of each pitch covered by a thread. Try V, rounded, trapezoid or square threads. **Left handed** reverses the helix.
- Set **Starts** to 2 for two interleaved threads. Shaft length equals **Pitch** times **Turns**. The advance of one thread over a full revolution (lead) equals pitch times starts. The head adds to the length.

### Build a bolt, nut and washer

1. Pick **Bolt** for a blunt hex bolt. Use equal **Start radius** and **End radius** for a straight shaft. Set **Shank fraction** to zero for full threading or increase it to leave a smooth section below the head.
2. On **Bolt** or **Screw**, choose **Head** for the outside shape and **Drive** for the recess. Try **Button** with **Phillips**, **Countersunk** with **Flat slot**, or **Headless** with **Allen / Hex socket**. Orbit above the top to see the cut. **Security Torx** leaves a centre pin.
3. Adjust **Drive width**, **Drive depth** and **Drive rotation**. Width is limited by the top surface. Use **Head bevel** to shape the edge, **Roundness** for curved heads or **Countersink** for the underside angle.
4. Duplicate the submodel before switching the copy to **Nut**. It keeps the start radius, pitch, depth, thread width, profile, phase, starts and handedness. Set **Turns** for nut height and **Clearance** for extra room around the thread.
5. Duplicate again and choose **Washer**. The smooth opening accounts for the thread height and clearance. Adjust **Thickness** and **Outer radius ×**. Move the copies apart to inspect each one.

Settings are copied when you switch modes. Later edits are independent. These dimensions precede overall scaling. Use **Resolution** to adjust tessellation. The generator enforces minimum sampling for thread and drive detail. Check the surface in wireframe before converting. These are sculpting meshes with approximate profiles, without manufacturing tolerances.

### Shape a shell

Choose **Forms → Shell**. Select **Spiral** for a coil or horn, or **Bivalve** for one cupped half of a clam. Each mode remembers its shape settings. Both share the ridge profile, texture, lip controls and growth curves. In Sculpt mode, hover over a teal circle to see its name and value. Drag left to decrease it or right to increase it. The lines point to the part of the shell each circle controls. Use the **Primitive** panel for precise values.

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

Use the diamond handles for **Per turn** (resolution along the coil) and **Sides** (resolution around the opening). The tip starts sealed. Use **Open tip** with **Inner hole** for an opening at both ends. For a closed single-wall shell, turn off **Open tip** and click the gold square at the mouth or enable **Closed end** before converting for adaptive sculpting. Choose **Hollow wall** to keep an open mouth with a joined rim. Inspect tight coils from several angles before conversion. If turns intersect, raise **Per turn** for smoother curves or increase **Axis distance**.

#### Shape the mouth and add ridges

In **Shell → Spiral**, expand **Coil and opening**. Reverse the winding, vary the pitch of a raised spire, or choose an oval, triangular or teardrop opening. Rotate the opening or extend a **Siphonal canal**. **Whorl overlap** enlarges the turns and can create intersections. Inspect tight turns before conversion.

Choose **Hollow wall** to keep the mouth open with an inner surface, joined rim and a sealed tip by default. **Wall fraction** is relative to the local radius. A hollow shell can be converted for sculpting without a cap. Choosing **Closed end** instead removes the inner surface and fills the mouth.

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
| Teal square | Resize all dimensions together |
| Teal circle | Radius, Shell or Spiral shape |
| Gold square | Toggle an end cap or the shell mouth |
| Diamond | Drag left or right to adjust resolution |
| White hover ring | The highlighted handle |

Hover to highlight a measurement, a cross-section or the model bounds. Type precise values in the panel. Wireframe shows the axis-colored span lines. Plane/Grid and Circle lie in XY; cylinders, cones, and tori use Y as their main axis.

The recipe saves with the model and survives duplication, transforms, and reopening. Converting removes it but keeps the surface; Undo can restore the recipe while its snapshot remains. An unfilled Circle must be filled before conversion. Open surfaces need closing before adaptive sculpting or voxel remeshing.
