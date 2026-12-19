# Build panels, shells and cuts

[All modeling tasks](modeling.md) · [Documentation home](../../README.md#documentation)

Use polygon groups for panels, Thickness for a shell or Slice to trim the model. Save a separate copy before applying a cut or shell. [Large snapshots may exceed the Undo budget](sculpting.md#undo-and-redo).

[Generate panels from polygon groups](#generate-panels-from-polygon-groups) · [Cut panel outlines into the surface](#cut-panel-outlines-into-the-surface) · [Thickness modifier](#thickness-modifier) · [Preview a shell](#preview-a-shell) · [Apply the shell](#apply-the-shell)

## Generate panels from polygon groups

Use **Generate panels…** in **Mesh** or the **Submodels → Vertex groups** controls (also available in Search). The active model needs polygon-group face assignments. Select faces with a mouse or pen first to seed the group list, or check groups in the panel window. The initial preview isolates the chosen surfaces and draws their original perimeters in gold, including holes and disconnected islands.

With a painted mask, **Use mask as panel selection** is enabled automatically. Complete faces whose corners meet the model’s **Selection threshold** become a new **Mask panel** vertex group on the generated output. Preview and Apply perform the group-to-panel workflow together; Cancel creates neither. The original source and mask stay intact, and one Undo restores the entire operation. Disconnected masked islands share the new group. Turn this option off to use existing polygon groups; **Protect mask** then retains its usual protection behavior. Hidden geometry is always protected.

Initial border, gap and bevel defaults are reduced on dense meshes to fit source edge spacing. **Fit border to mesh** reduces those three widths together when a painted staircase boundary rejects wider settings; it leaves thickness and normal offset unchanged. Requested dimensions are still validated and can be rejected. While editing settings or rebuilding, the previous preview stays visible with Apply disabled; choose **Preview panels** to update it.

1. Set **Thickness** and **Normal offset**. Thickness is the total front-to-back distance; offset locates its centre along the source normal. **Inward**, **Centred** and **Outward** set that centre once. Subsequent thickness changes do not change the offset.
2. Set **Gap**. Each panel retreats by half this amount, so two adjacent panels share the requested gap. **Bevel width** controls equal lateral width and depth and must be smaller than half the thickness. Choose **Flat bevel** or **Rounded bevel**, and the number of **Bevel segments**. Zero width produces a straight wall.
3. Set **Border width**, **Surface border loops** and **Loop spacing**. These are welded strips on the front and back surfaces. Spacing 1 is uniform; higher values concentrate support near the bevel. **Wall support loops** run through the straight wall. Changing loop or segment counts keeps the specified dimensions.
4. For a painted staircase boundary, **Round outline** sets smoothing to 1 and **Preserve turns ≥** to 120°, then rebuilds the preview immediately and hides the gold original outline so the rounded result is clear. To tune it manually, raise **Outline smoothing** to relax uneven boundary samples on the source surface. **Preserve turns ≥** keeps turns at or above the chosen angle; crease endpoints always stay fixed. Raise the angle deliberately to clean staircase outlines. **Source outlines** shows the original unsmoothed boundary in gold; enable it for comparison and disable it to judge the panel’s actual silhouette. Changes invalidate the previous shell; choose **Preview panels** again.
5. Inspect **Wireframe** as well as shading. **Apply panels** adds one editable submodel per selected group, named `Panel · group name`, with all of that group's islands in the same submodel. The original model, subdivision stack, attributes and saved paths remain on a hidden source below the panels. **Cancel**, Escape and closing the window discard the preview. Apply is one **Generate panels** Undo/Redo step; saving and reopening retains the panels and source.

![Curved adjacent panels with thickness and bevel controls](../validation/panels-161/panels-adjacent-shaded.png)

![Surface border and bevel loops around curved adjacent panels](../validation/panels-161/panels-adjacent-wire.png)

The reconstruction moves the original boundary vertices inward and inserts continuous quad strips between that inset ring and the cleaned outline. Original faces incident to those vertices form the inner transition; vertices and connectivity outside this one-ring region stay unchanged before the requested normal offset. Existing interior triangles remain triangles, so a mixed source retains mixed topology at the inner transition. A rectangular quad panel keeps a valence-three corner fan on each cap: these eight poles close the shell, and the support strips separate them from the bevel. This is local perimeter reconstruction, not a whole-model remesh. Inspect a smooth subdivision of the result when sharp corner behavior matters.

Source vertex materials/colour, soft group weights and masks follow their original boundary vertex onto each new ring and wall; retained interior attributes remain exact. New faces inherit the selected polygon-group ID. Retained front UV corners and their masks are copied exactly; back corners use reversed winding. Existing seams and creases survive on retained edges. New border, bevel and wall faces are explicitly **unmapped**, and need a UV layout before texture painting. Texture images remain attached.

**Protect mask** rejects regions touching any masked vertex; hidden selected faces and vertices touching hidden faces are always protected. Enabled modelling symmetry includes matching whole polygon groups on the other sides. If the source topology or group boundaries do not match, fix the groups or disable symmetry explicitly. Convert parametric primitives and make instances/arrays editable first; apply or remove temporary Thickness. Panel output uses the current stored subdivision level and starts with no subdivision stack; the hidden source keeps its stack.

If smoothing succeeds at one thickness but a thicker panel reports a source intersection, increase **Normal offset** to give the back surface clearance. Offset is independent of thickness: on the painted-sphere example, thickness 0.11 with offset 0.05 intersects, while offset 0.065 clears it. **Round outline** changes only outline controls and display; it does not silently move the panel outward.

Widths that cross holes, pinch narrow areas, reverse faces, or intersect another panel or unselected source surface are rejected with no scene edit. Adjust gap, border width, smoothing, bevel, thickness or normal offset as indicated by the error. Touching/branching outlines, a group with no open perimeter, and inactive UV layouts are unsupported. Source limits are 250,000 triangles; the combined output is limited to 500,000 triangles/vertices and the configured mesh budget. Intersection searches are bounded and cancellable. The complete scene, including retained sources, must fit the existing 64-submodel limit.

See the [panel visual review](../validation/panels-161/README.md) for holes, concave and narrow regions, islands, irregular boundaries, profile comparisons and subdivision examples.

### Cut panel outlines into the surface

Choose **Panel cut** at the top of **Generate panels** to rebuild the cleaned outline and its support loops on the active mesh. This is a topology cut inspired by ZBrush’s [Edgeloop Masked Border and GroupsLoops](https://help.maxon.net/zbr/en-us/Content/html/reference-guide/tool/polymesh/geometry/geometry.html). It uses the same complete-face mask threshold or polygon-group selection as panel extraction.

1. Set **Added loops** (1–8), **Support width** and **Loop spacing**. Added loops are welded surface edges inside the selected region; they do not make a separate panel.
2. Use **Round outline**, or tune smoothing and preserved turns, then **Preview cut**. Wireframe and polygon-group colours switch on when entering this mode. Source outlines remain the original, unsmoothed comparison.
3. Inspect the entire surface, then **Apply cut**. The active submodel keeps its name and identity. While retained, **Panel cut** in Undo restores the original mesh and subdivision stack. Save the project to keep the cut.

![Four added cut loops on the existing surface](../validation/panels-161/panels-cut-detail-wire.png)

Thickness, normal offset, gap, bevel/profile/segments and wall loops are disabled in this mode. There is no intentional depth or raised panel: these controls describe a shell, while Panel cut adds topology to the existing surface. Like Slice, this edit uses the current stored subdivision level and resets its subdivision stack on Apply.

Smoothing reprojects the outline onto the source and adjusts its adjoining faces. Where an old diagonal would fold, a small number of adjoining faces may become triangles. Faces across protected, hidden, categorical or UV/shading/crease boundaries cannot be retessellated; incompatible corners are rejected. Other vertex positions remain unchanged. Existing vertex attributes and retained UV corners survive; new support-strip faces are explicitly unmapped. Holes, islands and shared group boundaries remain welded, and the result is checked for closure when the source is closed, winding and self-intersections. Cancel, a stale preview or any failed check leaves the document unchanged.

## Thickness modifier

### Preview a shell

In **Submodels → Thickness · open meshes**, enable **Thickness modifier** and set its total thickness in model units. Choose **Inward**, **Outward** or **Both** under Direction. Inward follows the opposite of the face normals, Outward follows them, and Both adds half to each side. Walls close boundary loops. The direction is saved with the project and restored by Undo.

Use **Rim loops** to add wall segments and **Crease rim edges** to preserve the joins during later smooth subdivision. See the [illustrated thickness example](edges.md#add-loops-and-creases-to-thickness).

Orbit to inspect tight folds for intersections. The original surface, masks, levels, and picking remain unchanged. OBJ export uses the original surface while the shell is temporary.

### Apply the shell

Choose **Apply Thickness modifier** to make the preview real geometry. This converts primitives, preserves masks/quads, and resets levels and topology modes. Check Undo for the original surface and settings or reopen the saved copy.

Thickness requires consistently oriented open surfaces with nonbranching boundaries. Closed meshes and outlines without faces are not eligible. Front/back/rim groups and masks can be generated in the same controls.

## Slice

For temporary slicing, press **Z**, choose **Slice**, then hold **Ctrl+Shift**. Choose the cut options in that same menu. Release the hold to restore your previous tool; an unfinished cut is discarded. See [Slice with the shared hold](selection.md#slice-with-the-shared-hold).

For a non-destructive selection, choose **Mask through · Line** in the Slice controls. It switches to [through-depth line masking](selection.md#protect-one-side-through-the-model), with Add/Erase and Flip side controls. This changes mask weights only and retains subdivision levels. The cutting results below remain separate.

### Trim away one side

Before slicing, convert primitives, apply/remove thickness modifier, and show all faces of the active model.

1. Open **Slice**, select **Line**, and choose **Trim**.
2. Leave **Cap cuts** on for a closed result.
3. Drag across the model and inspect **Keep / Remove**. Use **Flip kept side** if needed.
4. Release to apply, then choose **Done slicing** and orbit to inspect the cap.

![Vertical Slice line with Keep and Remove labels and Cap cuts enabled](../images/slice-trim-preview.png)

*Before release: check which side will remain.*

![Trimmed sphere viewed at an angle to expose the new flat cap](../images/slice-trim-result.png)

*After release and orbit: the cut is closed with a flat cap in a new Cut vertex group.*

### Choose a cut result

| Result | What remains |
| --- | --- |
| Vertex groups | One connected surface, divided into face groups |
| Trim | The chosen side only |
| Separate | Both sides as separate submodels, initially in place |

Cuts extend through all depths of the active model. Masks and symmetry do not restrict them. Hold **Space** during a line drag to move it; **Esc** cancels and exits Slice. Right-drag orbits between cuts.

### Make a bent or rounded path

Choose **Path**. Click to add up to **24 points**, click an edge to insert one, and drag points to reshape the cut.

| Control | Action |
| --- | --- |
| Interior point's blue diamond | Drag away to round, toward the point to sharpen |
| Tangent handles | Adjust the rounding |
| Sharp / Rounded | Set corner style |
| Turn / Round (px) | Set precise corner values |
| Shift-drag | Snap to 15° |
| Space-drag | Move the entire path |
| Delete point / Delete / Backspace | Remove the selected point |
| Apply cut / Enter | Commit |
| Clear / Esc | Discard; Esc also exits Slice |

The camera stays fixed while editing a path. Clear/apply it before orbiting. Paths and their extensions must not cross; failed cuts retain the draft for correction.

### Caps, projection, and undo

Caps require closed, consistently oriented input. Turn **Cap cuts** off for open surfaces, or apply thickness first.

Cuts follow the [view projection](navigation.md#perspective-view): parallel planes in orthographic, planes converging at the eye in perspective. Changing projection/FOV discards the draft. A perspective path through geometry crossing the eye is rejected; use orthographic and redraw it.

A cut uses the active level and resets that model's subdivision and adaptive/voxel settings. Uncut quads remain; intersections and caps use triangles. Other submodels stay intact. Each completed cut is one undo step; cancellation keeps the original surface.
