# Move, deform and mirror a model

[All modeling tasks](modeling.md) · [Documentation home](../../README.md#documentation)

Select the part in **Submodels**. Use Transform to reposition it, a frame to reshape it, or Mirror to replace one side. Save a copy before mirroring because the other levels will be lost.

[Model transforms](#model-transforms) · [Universal transform gizmo](#universal-transform-gizmo) · [Edit the gizmo without moving the model](#edit-the-gizmo-without-moving-the-model) · [Deform a model with a frame](#deform-a-model-with-a-frame) · [Example: rotate a cube and keep its recipe](#example-rotate-a-cube-and-keep-its-recipe)

## Model transforms

Open **Transform** and select **World axes**.

To duplicate a submodel in **Affect model**, hold **Ctrl** when you start
dragging a Move, Rotate, or Scale handle. The original stays in place and the
copy becomes the active submodel. Release to commit both changes in one Undo
step, or press **Escape** to discard the copy. Ctrl-clicking a handle without
moving it makes no copy. Ctrl-drag still controls navigation away from the handles
with the default bindings.

Choose **World space** for fixed scene axes or **Screen space** for axes that
follow the current view, including camera roll. Screen X points right, Y up,
and Z towards the viewer. The diagonal Z move/scale handle controls depth (it
does not move diagonally across the surface). Rotation rings use the same axes
as the indicated space in perspective and orthographic views. Changing space
does not move the model or pivot. Action Line and Deformation frame retain their
own direction/axis controls.

![Screen-aligned Transform axes after orbit and camera roll](../images/transform-screen-space.png)

| Operation | Gesture |
| --- | --- |
| Move | Drag an axis, or the center for view-plane movement |
| Scale | Drag an axis, or the center for uniform scale |
| Rotate | Drag a colored ring; watch the signed angle |
| Place pivot | Click the active surface, then drag to adjust |
| Reset pivot | Return to the model's bounding-box center |

Orbit to expose an axis facing the camera. Edge-on rotation rings accept a straight drag along the projected ring. Drag outside handles to orbit; choose **Done** to sculpt again.

### Universal transform gizmo

Press **T** to show the universal gizmo for the active object. All handles are available together: colored arrows move along X/Y/Z, colored squares scale along an axis, and colored rings rotate around an axis. The white circle moves freely in the view plane; the white square scales uniformly.

Drag the **centre diamond** to move the pivot in the view plane without moving the mesh or adding an Undo step. Rotation and scaling then use that pivot. **Reset pivot** returns it to the model centre; **Place pivot** remains available for clicking a point on the surface. Pivot placement is session-only. The existing Respect mask setting applies to geometry transforms.

Press **T** again to return to sculpting. T also returns to sculpting from the other object transform modes. Each geometry drag remains one Undo step. The shortcut can be rebound or cleared in Key settings; an existing custom T binding is preserved.

### Edit the gizmo without moving the model

Choose **Edit gizmo** in World axes or Universal Transform, or use the compact
icon selector beside the gizmo. The cube icon selects **Affect model**; the axes
icon selects **Edit gizmo**. The active target is highlighted, and hovering an
icon explains its action. The selector follows the pivot. Drag arrows to move
the pivot or colored rings to rotate the axes. **Place pivot** reuses surface
placement; **Move / rotate** returns to the combined controls. Scaling is hidden
while editing the gizmo. Geometry, parametric primitive settings, saved project
state and Undo/Redo history stay unchanged.

Choose **Affect model** to move, rotate or scale the model using that pivot and
those axes. Each geometry drag remains one Undo step; Undo/Redo retain the
session gizmo. **Esc** during a gizmo drag restores its starting position and
orientation; releasing, changing operation, camera or focus keeps the edit so
far and requires a fresh press.

**Reset… → Reset pivot** restores the active model's centre and keeps the axes.
**Reset axes** restores the selected space's axes and keeps the pivot.
**Reset gizmo** restores both. Changing space resets edited axes while preserving
the pivot. Edited axes stay fixed in the scene when the camera moves, including
axes edited from Screen space; reset axes to resume following the view. Changing
submodel or opening a project discards the session pivot and axes. Action Line
and Deformation frame keep their own controls; switching away from World axes
leaves gizmo-edit mode.

### Deform a model with a frame

Select a sculptable submodel, press **T** and choose **Deformation frame**. The **E** quick menu and **Submodels** panel offer the same command. You can also search for a tool such as Taper or Pose and choose **Deformation frame**. Convert a parametric primitive to a sculpting mesh first. Drag a teal corner in the view plane to pull or push the nearby surface. Orbit to pull in a different direction. Overlapping corner handles have short leader lines in face-on views.

Under **Rotate frame**, drag the X, Y or Z angle or click to type degrees. The cage turns around its centre while the model stays still. **Zero angles** aligns it with the model axes again. The frame keeps its size, so parts of a long model may extend outside it.

Choose **X**, **Y** or **Z** in the frame controls. Drag **B** sideways to bend the model along that axis, or **T** to twist it. Deformation increases toward the positive end of the axis. The viewport shows the signed angle as you drag. Release to commit once, or press **Esc** to discard the preview.

**Respect mask** reduces each vertex’s displacement by its mask weight. Hidden faces and all stored subdivision levels follow the frame. The frame works independently of brush symmetry. Each commit refits the frame to the new bounds. Toggle **Deformation frame** again to hide it. Projects store the resulting geometry, and linked instances follow edits to their source.

#### Edit a deformation before applying it

1. Choose a tool under **Preview and combine**. Each tool starts a new operation. To revisit the last one with its saved frame, choose **Resume** followed by its name. In **Deform · Preview**, use **Rotate frame** to turn the selected operation’s axes and handles together. The preview follows the new direction.
2. Choose **Add** to keep the previous operation and start another. Choose a tool. Switching tools on the selected row replaces that operation.
3. Choose an axis. Drag the teal control on the model, or enter an exact value in the panel. Hover over a control to see its name and value. Move the panel by its title bar or collapse it with the title arrow if it covers a handle. In short windows, scroll inside the panel for more settings.
4. Drag the two square handles along the line beside the model to set **Start** and **End**. The line matches the axis colour. Drag the purple diamond towards the middle to increase **Soft falloff** at both edges. At 25%, each blend occupies a quarter of the interval. Hard limits can leave a sharp step.
5. Use **Undo edit** or **Redo edit** to step through changes, including removing or reordering a modifier. While the panel is open, the usual Undo and Redo commands also work on the preview. The counts show available undo and redo steps. Preview retains up to 32 edits or your configured history depth, whichever is higher. **Reset** restores defaults for just the selected modifier.
6. Choose **Apply** to commit the preview. **Undo** now steps back one shape change at a time, including separate drags on the same modifier. Changes that leave the shape unchanged between drags add no extra steps. Model history uses your usual edit and memory limits. **Cancel**, **Esc** or leaving the tool discards the preview. Apply before saving if you want to keep your changes.

The gold **Origin** diamond slides along the model axis. It sets the fixed cross section as a percentage of the active interval. For Pose this is the **Joint**. On Bend, Pose and Shear, drag the outer gold **Direction** diamond sideways to rotate the working plane or choose **Flip**. When looking straight down the axis, drag vertically to adjust the interval or origin.

| Tool | How to use it |
| --- | --- |
| Bend and Twist | Drag around the teal arc to set a signed angle. Bend limits the angle using the width of the frame. Turning off the limit can fold the inside surface. Inspect tight bends, especially with masks or several modifiers. |
| Taper and Flare | Drag the end ring outwards to widen the model or inwards to narrow it. Flare builds up more quickly near the far end. |
| Bulge | Drag the middle ring out to expand the shape or in to pinch it. |
| Stretch | Pull the arrow along the axis to stretch, or push it back to squash. **Preserve volume** compensates across the other two axes for a full, unmasked stretch. |
| Shear | Drag the arrow to offset the far end in model units. |
| Pose | Slide the joint into position and drag around the arc. The positive side rotates with a soft transition. Choose **End** to move the negative side. |
| Curve | Drag four points to shape a cubic curve. The first and last anchor its ends. The middle two steer the tangents. |
| Lattice | Choose a 2³, 3³ or 4³ grid. Drag points, or select a point by number and enter X, Y and Z offsets. Reducing resolution can change the shape. |

For Curve and Lattice, Shift-click to add or remove points from a selection. Drag an unselected point to start a new selection. Use **Select all** to move the whole grid or curve together. **Only first** keeps just the first selected point. **Motion** constrains dragging to one axis. Orbit if the axis points straight at you. **Mirror** reflects the positive side across the middle of the chosen frame axis. Edit points on the positive side when mirroring. **Respect mask** is stored separately on each modifier.

Select a numbered operation to change it. Use **Earlier** or **Later** to reorder, clear **Enabled** to compare, or **Remove** to delete it. Each operation keeps its original frame. The stack stores up to 64 operations per submodel and saves the original positions with the project. This increases file size. Removing all operations and applying restores the original shape.

Save a project copy before sculpting, changing masks or changing topology if you need to revisit the stack. When the mesh or mask changes, the next stack starts from the current shape to protect the newer work. Bake sculpt layers before deforming.

### Example: rotate a cube and keep its recipe

1. Create the cube shown above: **1.4 × 0.8 × 1.0**, with **2** spans per axis.
2. Choose **Transform → Rotate** and drag the blue Z ring.
3. Release, choose **Done**, then change a cube dimension.

![Cube rotated around Z with colored axis rings and a live angle of about 46 degrees](../images/rotation-controls.png)

*Changing a primitive's dimensions keeps its rotated placement. Each changed drag is one undo step.*

### Use an Action Line

Choose **Action Line → Set line** and drag. The start is the pivot; the line supplies the axis.

Move with the middle handle. Scale with the end for axial stretch or the middle for uniform scaling. Rotate with the amber ring. **Reset pivot** recenters the start while keeping direction and length. Extend a zero-length line before rotating.

### Protect a masked region

Enable **Respect mask**. Full masks stay fixed; soft masks reduce the transformation. All stored subdivision levels follow.

Pivot/line placement does not change geometry or consume undo. These controls are session-only and reset after actions such as changing models, opening projects, and undo/redo.

## Mirror one side

### Replace the opposite half

1. Open **Symmetry → Mirror one side**.
2. Choose **X**, **Y**, or **Z**. The displayed plane uses that axis of the symmetry center below.
3. Choose the source direction: **-X to +X**, for example, keeps the negative-X half and replaces the positive-X half.

This works with brush symmetry turned off. Directions use object coordinates; rotating the camera does not change them.

Enable **Bridge with quads (experimental)** on an untextured, closed all-quad mesh to try an all-quad join across the plane. **Add centreline** divides the bridge into quad rows on either side.

The active submodel becomes symmetric across the plane. Source masks, vertex-group weights, and face colors are copied too; masks do **not** protect the destination. Crossing faces are cut and joined at a shared center seam. Open surfaces can remain open.

### Example: repeat an existing sculpted fold

![A sphere with a fold only on its negative-X side and the Mirror one side controls open](../images/mirror-before.png)

*Before: the left half contains the fold we want to keep.*

![The same sphere after negative X was mirrored to positive X, with matching folds on both halves](../images/mirror-after.png)

*After **-X to +X**: the opposite half matches, including the fold. The camera has not moved.*

### Mesh levels and undo

Mirror keeps the current mesh level and discards its other subdivision levels. It also turns off dynamic/adaptive mesh modes. Other submodels are unchanged. If the previous state fits in history, **Undo** restores the geometry, masks, groups and levels in one step.

Convert parametric primitives first, show all faces of the active model, and apply or remove thickness modifier. A source half with no surface produces an error and leaves the model unchanged. Large operations can be cancelled from the status controls.
