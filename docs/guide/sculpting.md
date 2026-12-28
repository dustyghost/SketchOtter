# Sculpting and brushes

[Documentation home](../../README.md#documentation) · New here? [Make your first sculpt](getting-started.md).

Build a rounded form, cut a fold, or pull out a horn: choose the brush for the shape you want, then tune it with a short trial stroke. **Ctrl+Z** lets you try again. Start here:

- [Choose and adjust a brush](#brushes-alphas-and-symmetry)
- [Reset a brush](#example-reset-an-experimental-brush)
- [Draw a tube](#draw-a-tube) or [branch it](#branch-a-path-or-tube)
- [Record strokes on sculpt layers](sculpt-layers.md)
- [Cut a fine fold](#detail-brush)
- [Choose a stroke mode](#stroke-modes)
- [Guide a live brush stroke with an editable 3D path](paths.md#sculpt-along-a-saved-guide)
- [Paint colours and materials](materials.md)
- [Mirror a stroke](#symmetry)
- [Add local detail](#snake-brush-and-adaptive-sculpting)
- [Undo an edit](#undo-and-redo)

## Brushes, alphas, and symmetry

### Choose a brush

Select a tile in **Brush library**. Use **Add brush** if a brush is missing from an older project.

| Goal | Brushes to try |
| --- | --- |
| Build up or remove clay | Standard, Clay, Inflate |
| Even out a surface | Smooth, Flatten |
| Redistribute crowded or stretched polygons without smoothing the shape | Relax |
| Reduce surplus triangles | Decimate (Adaptive sculpt) |
| Polish bumps into cleaner planes while holding sharp corners | Polish |
| Tighten a fold | Pinch, Crease, Detail |
| Move or pull a form | Grab, Snake |
| Protect part of a surface | Mask |

For broad, clean planes, try **Polish** with a large radius and light pressure. It flattens local bumps while holding sharp corners and marked creases. Masks, hidden surfaces, pressure, alphas, and symmetry still apply. Reversing Polish exaggerates relief, as with Flatten.

To flatten a patch:

1. Select **Flatten** and start a stroke on the surface you want to use as a reference plane.
2. Brush back and forth across bumps. The brush brings the surface towards the average angle and height sampled at the start, even when you reverse direction.
3. Release, then start a new stroke to choose a different plane. Lower Strength or pressure for a gentler result.

The brush footprint follows your cursor while its target plane stays fixed. Each symmetry copy samples its own starting patch. Subtract exaggerates relief away from that plane; use **Polish** to preserve sharp corners and marked creases.

**Clay** builds a layer against the average surface beneath the brush. It fills hollows faster than raised spots, helping overlapping dabs form a cohesive mass. **Standard** adds depth along the picked normal and retains more of the existing small surface variations. Clay samples the surrounding patch to keep small bumps from steering each dab; repeated passes still add volume. Subtract removes a similarly controlled layer.

Try Clay on a sphere with the default Soft alpha: draw one broad stroke, then pass over it again to build up the form. Increase **Inner radius** for a wider full-strength core, or lower **Spacing** if you can see individual dabs. Subdivide or enable adaptive sculpting when the mesh is too coarse to carry the shape. Clay's drag stamps stop at their target layer even at full strength.

**Shift** temporarily uses your most recently selected Smooth preset, including its size and stroke settings. Release Shift to return to your previous brush. **Alt** reverses the operation by default; you can also choose **Add / Subtract** in Brush settings.

### Adjust the feel

Make one short stroke before changing several settings at once:

- Too strong? Lower **Strength** and build up with several passes.
- Too broad? Reduce **Radius**. Radius is measured on screen, so zoom changes how much of the model it covers.
- A dotted trail? Reduce **Spacing** for closer dabs.
- A shaky line? Try [Stroke stabilisation](#steady-a-freehand-stroke).

| Brush setting | Effect |
| --- | --- |
| Radius | Size of the affected area, in screen pixels |
| Inner radius | Full-strength core, as a fraction of the radius |
| Strength | Amount applied by each dab |
| Spacing | Distance between dabs in a continuous stroke |
| Falloff | How quickly influence fades toward the edge |
| Pressure strength / radius | Whether pen pressure controls strength or size |
| Pressure curve | Response to lighter and heavier pressure |
| Surface footprint and normal | Preview the alpha on the clay, with a tangent ring and normal indicator |

Grab follows pointer movement; spacing does not affect it. Subtracting Smooth sharpens, subtracting Flatten exaggerates relief, and subtracting Mask erases protection.

### Alpha Drag preset

Use **Alpha Drag** to place a single relief stamp:

1. Select **Alpha Drag** in a new document. In an existing project, choose **Brushes → Alpha Drag** to add it.
2. Drag to size and rotate the stamp.
3. Release to commit it.

The preset uses Standard behaviour with **Drag Rect** and **Wood grain** selected. The regular Standard preset remains available for freehand work.

### Choose an alpha

An alpha is the pattern that shapes each brush dab. To try one:

1. Open **Alpha** and select **Soft**, **Hard** or **Square** in the **Alpha library**.
2. Choose **Use on brush** and make a short test stroke.
3. Search by name or category to try a different pattern. Use **Duplicate alpha** to edit a variation, or **Place stencil** to brush through a fixed pattern.

The library includes **39 built-ins**, including **Nature’s curve** (a flowing spiral), **Leaf veins**, **Wood grain** and **Pebbles**. They remain available in older projects. Built-ins cannot be removed; saved copies can.

The library starts four rows tall. Hold and drag **Drag to resize library** up or down to change its height; clicking alone does not resize it. The centred handle stays clear of the sidebar scrollbar.

Your chosen height is retained even below other open panels. Use the outer sidebar scrollbar to bring the library into view.

| Category | Examples |
| --- | --- |
| Masonry | Weathered and broken bricks, cobbles, stone blocks, flagstones, cracked plaster |
| Circuits | Traces, circuit hub, microchip, data grid, cables, riveted plate |
| Sci-fi | Hull panels, hex armor, vent grille, reactor rings, alien glyphs, mech seams |
| Skin | Fine wrinkles, deep folds, crow’s feet, pores, fingerprint, scar tissue |
| Organic | Tree bark, rock strata, cracked earth, scales, fur |
| Materials | Woven cloth, leather grain, hammered metal |

Use **Subtract** for recessed wrinkles, pores, branching plaster cracks, and engraved details. Crow’s feet and other creases taper in width and depth at their ends. Cobbles use rounded stones, flagstones use broad slabs, and cracked earth has curled fracture edges. **Duplicate alpha** lets you invert a copy or adjust its contrast.

![Built-in patterns in the scrollable alpha library](../images/alpha-library.png)

Saved brushes and project alphas embed their height images. To use a revised built-in in an existing brush, select it in the Alpha library and choose **Use on brush** again. See the [alpha library audit](../validation/alpha-library-audit/README.md) for before/after comparisons.

### Create and reuse an image alpha

1. Open **Alpha → Import image → Choose image…**, browse to a PNG/JPEG, and choose **Preview alpha image** (or double-click the file). Images can be up to **2048 × 2048** and **32 MB**. You can also enter a path before opening the picker. Cancel leaves the brush and library unchanged.
2. Name the alpha and give it a category such as *Stone*. Compare **Source** with **Result** while adjusting the crop, black/white levels, gamma, inversion, and **Edge fade**.
3. Choose **Save alpha**. Select its thumbnail in the project library, then choose **Use on brush**. Switch brushes and choose **Use on brush** again to reuse the same image.
4. Search by name or category. Use **Edit alpha** to adjust an asset, **Duplicate alpha** for a variation, or **Export selected alpha → Export PNG** to share a 16-bit height image. Import that PNG to use it in another project.

![Source and result previews beside crop and tonal controls](../images/alpha-editor.png)

*Adjust the image privately, then save it to the project alpha library.*

White affects the surface; black protects it. Imported transparency reduces influence. Image inversion happens after transparency is combined with brightness. **Alpha rotation** turns each dab; brush falloff and inner radius soften its circular footprint. **Spacing** controls freehand and Line dab spacing, and strength and pressure control depth. Drag Rect adds its drag angle to the brush rotation; Drag Dot keeps the preset's angle.

**Copy brush alpha to library** brings an existing embedded alpha into the editor. Cancel leaves the library and brush unchanged. Brushes and stencils keep independent copies: editing or removing a library asset does not change existing strokes, brush presets, or a placed stencil. Use **Use on brush** again to adopt an edited image.

The project saves the library, categories, brush images, and stencil settings. Library edits are outside sculpt Undo/Redo, like brush settings. Exported PNGs contain the adjusted heights; names and categories stay in the project. The project library holds up to 64 saved assets and 16 million pixels in total, in addition to the built-ins.

### Brush through a placed stencil

1. Select an alpha thumbnail and choose **Place stencil**. A translucent guide appears over the model. Start with **Standard**, a **Soft** brush alpha, and either adaptive sculpting or a finely subdivided mesh.
2. Drag the amber square above the stencil to **move** it, a corner to **resize** proportionally, or the round handle above it to **rotate**. Hold **Shift** while rotating to snap to 15°; hold Shift on a corner to stretch freely. The right and bottom edge handles resize width and height separately. **Escape** cancels the current drag. For precise values, use **Horizontal**, **Vertical**, **Width**, **Height**, and **Rotation** under **Alpha → Stencil placement**. View-attached positions and sizes use fractions of the viewport's shorter side. Positive vertical moves up; positive rotation turns counterclockwise.
3. Brush back and forth through the guide. White areas permit the brush, black areas and everything outside the rectangle protect the surface. Brush alpha, falloff, pressure, strength, existing masks, and hidden geometry still apply.
4. Choose **Attach to surface…**, then click the model. Orbit to inspect it: the stencil now stays on that surface plane. Its position and size controls use model units. **Follow view** returns to a centered view stencil. Escape cancels attachment without painting.
5. Use the floating viewport controls to adjust **Guide opacity**, hide **Handles**, or **Reset placement**. Set opacity to zero to inspect the sculpt while continuing to stencil. Disable **Stencil enabled** to sculpt freely, or choose **Remove stencil** to close it. These controls remain available with the Alpha panel closed. Removing the stencil keeps the library alpha and existing sculpted strokes.

![On-canvas stencil handles and floating controls](../images/alpha-stencil-controls.png)

Placement changes save on release and stay outside sculpt Undo/Redo.

![Surface stencil stays on its plane as the camera orbits, with placement controls visible](../images/alpha-surface-stencil.png)

*The guide follows the surface plane; brush strokes only affect its bright regions.*

A view stencil stays in the viewport while you orbit, pan, or zoom. A surface stencil is a fixed planar projection in model coordinates: it follows camera changes but does not track later mesh transforms, deformations, or remeshing. Reattach it after moving the model. It projects through curved surfaces rather than wrapping along them.

Freehand, Line, Drag Rect, and Drag Dot work through the placed stencil. Dragging a stamp changes the brush footprint; the stencil stays placed. Stamp previews are private, release creates one undoable edit, and Escape cancels. Completed freehand strokes use the usual one-step Undo. Symmetry mirrors or rotates the stencil with each brush copy.

Adaptive sculpting works through stencils on closed meshes: refinement samples the projected pattern, and simplification stays inside fully white regions to protect dark gaps and edges. Lower adaptive **Edge size** for finer patterns. Stamp preview and release use the same refinement. **Grab**, **Snake**, and **Detail** require the stencil to be disabled. The viewport explains this restriction. Toggle, attachment, and removal actions can be assigned in **Settings → Key settings** or added to custom controls.

![Adaptive sculpting adds a spiral relief to a coarse cube through Nature’s curve](../images/alpha-adaptive-spiral.png)

*Nature’s curve applied through a stencil with adaptive sculpting enabled; the overlay is hidden to show the relief.*

### Example: reset an experimental brush

1. Select **Standard**, choose **Duplicate brush**, and name it **Fold study**.
2. Change **Radius** to **95**, **Strength** to **0.65**, **Spacing** to **0.30**, and enable **Stroke stabilisation**.
3. Choose **Reset settings**. The operation's defaults return; your name and icon stay.

| Before reset | After reset |
| --- | --- |
| ![Fold study with radius 95 and strength 0.65](../images/brush-reset-before.png) | ![Fold study keeps its name while radius returns to 60 and strength to 0.25](../images/brush-reset-after.png) |

*Expand Stroke settings to check spacing and stabilisation. Reset affects the selected preset. While Shift is held, it affects the temporary Smooth preset.*

Resetting brush settings does not undo a sculpt stroke. Use **Undo** for geometry changes.

### Save presets and brush icons

In **Presets**, **Import brush…** and **Import library…** open a file picker for JSON presets/libraries. Export paths remain editable in the panel. Imports update brushes with matching IDs; **Duplicate brush** creates an independent variation. Importing an unchanged library does not modify the project.

Choose **Capture model icon** under **Brush settings → Brush preset settings**, or expand **Brush library management** in the library to preview the active model as a thumbnail. Select **Use as brush icon**, optionally **Save PNG**, or cancel. **Restore default icon** brings back the built-in illustration. Icons are embedded in projects and exported presets.

## Draw a tube

1. Choose **Tube** in the **Brush library**. In **Brush settings**, choose
   **Free** to draw in a view plane or **Surface** to follow the active model.
2. Set **Radius** and **Taper**, then draw a continuous stroke. Lift the pen
   to create a live tube. Its control points stay visible.
3. Drag a point to reshape the tube. Use **Insert point** between two points,
   **Extend end** to lengthen an open tube or **Remove point** to delete the
   selected point. Draw in a clear area to start another tube.

Tube edits take effect as you finish each gesture. **Ctrl+Z** reverses the
last edit. Use **Project → Save** or **Save as…** without leaving Tube.
Open paths have solid caps. A closed loop has a welded seam.

Use **Simplify** in **Brush settings** to control how many points a new
stroke keeps. With a tube selected, open **New strokes** to change this
setting before drawing another tube or adding a branch.

- **Balanced** is the default. Long straight strokes keep a middle point
  so you can bend them. Curves keep extra points where needed.
- **Fine** keeps smaller changes in direction.
- **Fewer points** gives you fewer handles to move on gentle curves.
- **Off** keeps every sampled point.

The brush remembers your choice. For **Free** strokes, the maximum shift
in the guide from point reduction is 2% of the brush radius for **Fine**,
5% for **Balanced** and 12% for **Fewer points**. Two settings can keep
the same points. Both endpoints stay in place, including a branch junction.
Surface strokes keep their full projected route. Tight bends can keep all
their points. Changing the setting leaves existing tubes alone.
Use **Insert point** wherever you need another handle.

Turn on **Place points** to build a tube one tap at a time. Every tap is kept. The second tap
creates it. Each additional tap extends the same tube and adds one Undo step.
Choose **Stop placing** or press **Esc** to switch to reshaping. Pressing **Esc**
after only one tap cancels the starting point. Finish or clear an incomplete
guide before saving.

![Live tube with Stop placing available](../images/tube-preview.png)

Drag the points along the curve to adjust the live tube. To reuse a saved
guide, select it and choose **Tube from this path**.

![Live tube with editable points along the curve](../images/tube-applied.png)

### Choose a cross-section

Under **Profile**, choose Round, Oval, Rounded square or Triangle. For a custom
shape, use **Choose from Alpha Library…** to browse built-in and project
alphas, or **Import silhouette…** to load a PNG or JPEG up to 2048 × 2048 and
32 MB. Transparent PNGs use the alpha channel. For opaque images, use a white
shape on black.

Adjust **Cutoff** and inspect the preview. **Strict outline** needs one filled
silhouette without holes, separate islands or touching corners. **Outer
envelope** wraps the included pixels in a convex outline, filling holes and
bridging islands. The project stores the outline, so you can reopen it without
the image file. Changing a live tube’s profile keeps its curve and thickness.

### Adjust thickness, twist and ends

Select a live tube. The three tabs in **Brush settings** show one task at a time.
Switching tabs leaves the tube unchanged.

- **Shape** lets you move points, edit corners and open or close a loop.
  Change **Overall radius** to resize the whole tube, or select a point
  and change its thickness to widen just that part.
- **Thickness (×)** varies the radius along the curve. Choose **Add key**,
  then drag the key up to widen the tube or down to narrow it. At **1×**
  the tube keeps its original radius.
- **Rotation (°)** twists the cross-section. Choose an oval profile so you
  can see the effect, then drag a key or enter its **Angle**.

The left edge of each chart is the start. The right edge is the end.
On a loop the two edges meet at the seam. Drag an interior key sideways
to move it along the curve, or select it and choose **Remove key**.
**Reset thickness** and **Reset rotation** each restore just that chart.
Use **Ctrl+Z** to undo an edit. If the thickness cannot fit a bend,
choose **Fit thickness** to reduce it without changing the guide or rotation.

In **Shape**, open **Tube ends** to set **Start** and **End** independently.
Flat ends stop at the guide endpoints. Rounded and Pointed ends have a **Length**
relative to the local tube radius, so changing an end does not move the guide.
Closed loops have no end shapes.

### Convert a tube for sculpting

To use ordinary sculpt brushes or [Sculpt Layers](sculpt-layers.md), select
the live tube and choose **Make sculptable…**. It becomes a new active
submodel. The original model, guide and other live tubes remain intact.
**Undo** restores the live tube.

### Mirror a new tube

1. Choose **Free** and **Round** in Tube settings. Turn on **Enable symmetry**
   and check **Mirror new tubes**. Choose the planes and centre in the
   **Symmetry** menu. With a tube selected, expand **New strokes**
   to change mirroring for future strokes.
2. Draw an open tube to one side of the mirror plane. Check the preview,
   then lift the pen. **Linked mirrors** shows the axes and number of tubes.
3. Drag a point on either side. The other guides move with it. To add a
   point, choose **Insert point** and tap between points on any linked guide. **Extend end**,
   **Remove point**, **Add branch**, radius, profile, thickness, rotation and
   end settings also update the linked tubes. **Ctrl+Z** undoes the whole edit.
4. To work on one side alone, choose **Unlink mirrors**. This separates the
   mirrored tubes and their connected branches. **Undo** restores the links. Unlinking preserves the current shape and rotation.

Links keep the original planes and centre through saving and reopening.
Changing symmetry affects future strokes. Older independent copies stay
independent. Surface tubes, radial symmetry, other starting profiles and
closed loops cannot start a linked group. Crossing a plane does not weld
tubes together. A coincident reflection produces no extra tube.

Small freehand wobbles that would make a bend too tight can be smoothed on
creation without changing radius or endpoints. If a bend still cannot fit,
lifting ends the stroke and keeps its editable guide. Move a point to soften
the turn, or choose **Fit radius to bends** to preview a smaller radius before
applying.


## Branch a path or Tube

Select a saved path or tap a live tube. **Add branch** starts a connected
section. To add a control point to the same section, choose **Shape**
and use **Insert point**.

Choose **Add branch**, start on the highlighted guide or an existing
point, then drag away and lift to create a live Tube branch. On an attached
surface guide, start at an existing point. For a different junction,
use **Insert point** first. You can also
tap the junction first and draw away from it with a second stroke. With
**Place points**, tap the junction and then tap away from it to create the
branch. Further taps extend it. In Editable paths without Tube, place the
remaining points and choose **Finish branch**. **Cancel branch** or **Esc**
cancels an unfinished branch. Use **Undo** once it exists.

To switch branches, tap a tube in the viewport or open the section picker
beside **Add branch**. For example, **Section 2 of 3** means the second
section is active. Select a name to edit that section. Use the checkboxes
to show or hide guides while editing another section. Profile, radius,
thickness, rotation and end shapes affect the chosen section and its linked mirrors.
A ring marks a shared junction: moving it from either section moves the
shared point. Choose **Detach this section here** to edit its point
independently. Sections share the same model, path mode and offset.
Start on an unrounded control or a straight span between rounded corners;
computed rings do not support junctions.

Tubes stay separate by default. Select a junction joining at least two visible
Tubes and choose **Preview Tube weld…**. Compare the separate tubes and the
welded result before applying. A successful weld adds one sculptable submodel
and hides the live sources without deleting them. Cancel leaves the editable
tubes unchanged, and Undo reverses an applied weld. If the overlapping parts
cannot form one closed solid, the preview explains the failure; adjust the
branches and try again.

## Make a spiral or helix

Open **Editable paths** and choose **New spiral…**, or choose **Choose curve → New spiral…** in the Tube sidebar. Select the X, Y or Z axis, number of turns, start and end radius, and clockwise or counterclockwise winding. The preview is centred on the active model. Distances are in model units. **Height** at zero makes a flat spiral; nonzero height makes a helix along the chosen axis. Negative height reverses its axial travel. Orbit to inspect the preview.

**Apply spiral** saves one editable free path. Use **Move points**, **Insert point**, or **Delete point** to refine it. To make a tube, keep the spiral selected, choose **Tube** in the Brush Library, then **Tube from this path**. Or use the saved spiral as a guide in **Models Along Path**. **Cancel** leaves the project unchanged; Undo removes the saved spiral.

## Detail brush

Detail cuts a narrow groove with raised shoulders. Use Subtract for a sharp ridge. It supports alpha, pressure, masking, and symmetry.

In **Freehand**, **Spacing** sets the distance between Detail dabs along the brush path. With **Stroke stabilisation** on, the brush follows the trailing circle. If the groove looks shallower than in earlier builds, raise **Strength** slightly. Earlier builds could stack extra dabs when you slowed down.

### Example: cut a fine fold

1. Start with a fresh sphere and select **Detail**.
2. Enable **Mesh → Adaptive sculpt**. Use default Detail settings, **Freehand**, and stabilisation off.
3. Draw one slow, slightly curved stroke down the front.
4. Zoom in to inspect the fold. Use **Ctrl+Z** to undo and **Ctrl+Shift+Z** to restore it.

![A continuous narrow Detail groove with raised shoulders, viewed at 200 percent zoom](../images/detail-groove.png)

*One stroke at 200% zoom. Pressure, speed, and radius change its depth and width.*

Use subdivision or adaptive sculpting if a fine crease looks faceted. Detail's adaptive refinement concentrates resolution around the groove and shoulders.

## Stroke modes

Choose **Brush settings → Stroke settings → Stroke mode**. Each preset remembers its own mode.

To brush along a reusable surface guide:

1. Open **Mesh → Editable paths**, draw the route and choose **Save & sculpt**.
2. Enable **Guide brush strokes with paths**, then start near the saved guide and draw along it. Only the section you traverse is sculpted.
3. Inspect the stroke. The captured guide reattaches after its own stroke; unrelated surface edits require reprojection.

Pressure, masks, symmetry and the active brush still apply, including Detail, Grab and Snake with their usual stencil restrictions.

Enable **Only start strokes on paths** to ignore off-guide starts, or use **Stroke entire path** to apply the brush automatically. **New ring** creates a complete planar loop with one pen drag; choose **Auto** or a fixed **X / Y / Z** axis. See [editable 3D paths](paths.md) for editing and application settings.

| Mode | Gesture | Useful for |
| --- | --- | --- |
| Freehand | Drag a continuous stroke | Building and smoothing forms |
| Line | Drag a guide; release to apply spaced dabs | Straight creases or repeated marks |
| Drag Rect | Drag from an anchor to size and rotate one stamp | Placing a relief at a chosen scale |
| Drag Dot | Drag a fixed-size stamp into place | Repositioning a detail before release |

**Esc** cancels an unapplied line or stamp. Holding a drag stamp still does not deepen it; the preview is rebuilt from the original surface. Grab and Snake always use continuous Freehand movement.

### Steady a freehand stroke

Enable **Stroke stabilisation** and adjust **Trailing distance (px)**, from 1–200. The brush tip trails your pointer; a line shows the gap. Larger distances filter more hand movement.

The stroke ends at the trailing tip when you release. Stabilisation does not affect Grab, Snake, or the other stroke modes. Changes take effect on the next stroke.

### Stroke limits

Lines are limited to 257 dabs; drag stamps are limited to a 500-pixel radius. Relief stamps use four times one freehand dab's depth. Adaptive stamp refinement can reach its work limit at very fine detail settings.

Each completed stroke is one undo step. Switching tool or view cancels an unapplied preview; already applied dabs stay in history.

## Symmetry

To copy an existing half and replace the other, use [Mirror one side](transforms.md#mirror-one-side). The controls below repeat new brush strokes.

1. Open **Symmetry** in the editing toolbar row and check **Enable symmetry**.
2. Choose X, Y, or Z mirror planes.
3. Draw on one side of the model. The stroke repeats across the selected planes.

![Symmetry settings with X enabled and matching strokes on the left and right of a sphere](../images/symmetry-stroke.png)

*One input stroke produces two marks across the X mirror plane.*

Enable **Radial symmetry** for 2–16 repeats around an axis. Mirrors and radial repeats can be combined. Set the center in object coordinates or reset it to the origin.

Guides show X in red, Y in green, Z in blue, and other radial boundaries in gold. Adjust guide visibility/opacity in the same controls. Symmetry saves with the project; overlapping copies do not multiply stroke strength at the seam.

For Standard and Clay with the Soft alpha, closely overlapping mirrored footprints blend through the centre instead of leaving a falloff groove. Separated strokes stay separate; texture alphas keep their own pattern.

## Snake brush and adaptive sculpting

### Pull a tapered form

1. Select **Snake**, start on the clay and drag outwards.
2. Keep dragging to extend the tip; it follows your pointer after leaving the original surface.
3. Hold **Shift** to smooth the result. Enable adaptive sculpting if the stretched form needs more geometry.

You should have a tapered protrusion that joins the original surface.

Smooth can gradually soften a pulled-out bump back into the surrounding surface. Use several passes and a brush wide enough to cover its base. For a long protrusion you want to cut off cleanly, use [Slice → Trim](construction.md#trim-away-one-side) with **Cap cuts** enabled. Trim cuts through the active model; check **Keep / Remove** before releasing.

| Short Snake pull | After smoothing |
| --- | --- |
| ![A short round protrusion pulled from a sphere](../images/smooth-pull-before.png) | ![The protrusion smoothed back into the surrounding sphere](../images/smooth-pull-after.png) |

*Smooth relaxes the shape first. In Adaptive sculpt's triangle mode with Simplify enabled, it can collapse redundant short edges and compact short-edge loops. A pinched loop may separate closed surface components; a detached fragment with less than one detail-cell area is removed only when the brush fully covers it.*

### Add detail where you sculpt

Adaptive sculpting adds or removes faces near your brush, so you can add detail without subdividing the whole model. Separate parts stay separate, and mask values are preserved.

**Save a separate copy first.** Enabling Adaptive sculpt discards other subdivision levels. A large snapshot may exceed the [Undo budget](#undo-and-redo).
If you have [sculpt layers](sculpt-layers.md), keep an editable copy and bake the visible stack before changing topology. Choose the level to keep. Use a closed, consistently oriented sculpt mesh. If the mesh has creases, decide whether you can lose them before choosing [Clear all creases](edges.md#crease-and-uncrease). That removes marks on hidden edges too.

1. Enable **Mesh → Adaptive sculpt**.
2. Choose **Triangles** for triangle adaptation, or **Quads** to retain four-sided faces during refinement, simplification and stamps.
3. Make a short stroke and inspect the local density. Reduce **Edge size** for finer detail.

Mask strokes do not change topology.

For **Quads**, start with an all-quad mesh, such as the starting sphere or a **Dynamic mesh → Quads** remesh. A triangle or mixed mesh shows an explanation instead of converting silently.

Local quad refinement can create irregular junctions. It does not promise a regular grid or guided edge flow. Sharp folds, protected boundaries and per-frame work limits can prevent the requested edge size from being reached. **Smooth** never refines the mesh; with **Simplify while sculpting** enabled, it may collapse short edges in either topology mode. In triangle mode it can also compact local loops after relaxing the surface. These topology events are accepted only when the affected result remains closed. **Relax** keeps topology fixed.

Use **Adapt only unmasked areas** when masked faces must keep their existing connections. It freezes every face touching a nonzero mask weight, including soft masks and boundary faces.

Unmasked regions can still refine or simplify, but operations crossing the protected boundary are skipped. This setting protects topology, not all movement: a soft mask still permits some deformation. Fully mask an area to protect its shape too. Hidden faces remain protected regardless of this option.

![Adaptive sculpt settings with the separate Decimate brush selected](../images/adaptive-settings.png)

*Edge size controls local density; smaller values add detail.*

| Setting | Use |
| --- | --- |
| Edge size | Target edge length in screen pixels |
| Adaptive topology | Keep quads on an all-quad mesh, or generate triangles locally; untouched faces are retained |
| Adapt only unmasked areas | Protect the connectivity of faces touching any mask weight; independent of topology choice |
| Detail relative to brush size | Interpret size as a percentage of brush radius |
| Refine | Split long edges near the brush |
| Simplify while sculpting | Collapse short edges during deformation strokes and after Smooth; Smooth may also compact local loops after relaxing, but never refines |
| Simplify ratio | Threshold for collapsing edges relative to the target |

Adaptive sculpting only changes the area around a supported brush stroke. Use [whole-surface remeshing](mesh.md#remesh-a-whole-surface) when you need to rebuild or fuse the complete surface.

### Redistribute polygons with Relax

Use **Relax** to even out crowded or stretched polygons without softening the shape.

1. Choose **Relax** from the brush library, or **Add brush → Relax** in an older project.
2. After Inflate, paint over the uneven region. Radius, Strength, falloff, alpha, tablet pressure and symmetry control the local influence.
3. Compare the shaded surface and wireframe. Spacing should become more even while the form is retained.

Masks and hidden faces protect the surface. Open boundaries, creases and sharp features stay fixed. Relax keeps vertex counts, faces and attributes, even with Adaptive sculpt enabled.

**Surface tolerance** in Brush settings bounds sampled deviation from the retained surface, in model units. Start with the default 0.002; a larger tolerance allows more redistribution on curved regions. The status reports moved/protected/constrained vertices. If little moves, the tolerance or fixed topology may be limiting the result. Relax does not add missing resolution. Use Smooth/Polish when you intend to soften the shape.

Consecutive Relax strokes use the same reference surface. Releasing and pressing again does not reset the surface-error allowance, so repeated strokes cannot gradually increase the permitted deviation.

A different mesh edit, Undo/Redo, changing the active model or reopening the project captures a new reference on the next Relax stroke. Camera and brush-setting changes keep the existing reference. Geometry and presets save and reopen normally; the reference itself lasts only for the session.

![Relax brush surface tolerance and strength controls](../images/relax-brush-controls.png)

![Inflated mesh before Relax](../images/relax-brush-wire-before.png)

![The same mesh after three Relax strokes](../images/relax-brush-wire-after.png)

*Spacing becomes more even around the inflated region. The bulge, polygon count and camera are retained.*

Relax uses freehand strokes and has no subtract operation. Release commits one undo step; **Escape** cancels the current stroke and preserves redo history. Use matched shaded and wireframe views to judge both shape preservation and spacing.

### Smooth first, then reduce triangles

1. Use **Smooth**, or hold **Shift**, to relax the shape. With **Adaptive sculpt → Simplify while sculpting** enabled, short edges can collapse after each Smooth dab; a pulled-out form can flatten while its redundant density is reduced.
2. Increase **Edge size** or **Simplify ratio** for more reduction. Smooth uses conservative surface-error and fold checks, so sharp details and unsafe collapses are left alone.
3. For direct reduction without smoothing first, choose **Decimate brush** and paint over the region. It also works when **Simplify while sculpting** is off.
4. Inspect the surface with wireframe on and off. Each stroke has its own Undo step.

Decimate removes short edges without applying a smoothing pass or adding vertices. Masks, hidden faces, sharp features and local shape checks can limit reduction. It does not have a reverse operation; use Undo to restore removed triangles.

Adaptive sculpting does not fuse overlapping parts. Use [voxel remeshing](mesh.md#mesh-management) for fusion.

## Seal holes

In Sculpt mode, open **Mesh → Seal holes** to detect actual open
rims on the active submodel. Orbit to inspect the numbered rims, including those
on the far side. Use **All holes**, **None**, individual checkboxes or click the
rim highlights to keep intentional openings open. Sizes are rim perimeters in
model units.

Choose **Patch topology → Adaptive triangles** or **Quad-oriented**, then
**Preview repairs** and inspect the shaded result and viewport Wireframe.
Quad-oriented fits structured rows where possible and otherwise pairs boundary
triangles into quality-checked quads. The preview reports actual quads and
standalone triangles. Odd fixed rims need an explicitly labelled mixed patch;
a triangle-only or poor quad result is rejected. Select Adaptive yourself if
wanted: the tool never switches to it silently. Quad-oriented supports up to 128
rim edges, including supported curved rims beyond Modeling's 5% tolerance. Its
layout density follows the fixed rim. [Quad solver details and limits](../validation/sculpt-seal-holes/quad-solver.md).
**Show original openings** compares the draft with the original. In Adaptive, lower **Spacing**
adds triangles; **Interior smoothing** affects only new vertices. Every hole shows
whether it is ready, excluded or rejected and why. Changing choices requires a
fresh preview. **Apply accepted repairs** records one **Seal holes** Undo step;
**Cancel**, window close and **Escape** discard the draft.

This local repair leaves the source surface fixed and supports simple projected
curved/concave rims, including rims beyond the Modeling cap depth tolerance.
Masked and hidden rims are rejected, as are ambiguous, folded, intersecting or
extremely narrow patches. Symmetry adds no automatic copies: include each real
opening explicitly. Use one editable subdivision level and apply or disable
Thickness first. The tool explains conversion/level prerequisites instead of
silently discarding them. New cap UVs are unmapped. No whole-model remesh runs.

The proposed missing shape is estimated from the rim; inspect continuity before
brushing across the seam. Remaining rims are reported, and zero rims alone does
not establish that the model is a valid solid. See the [repair limits, attribute
policy and artist checklist](../validation/sculpt-seal-holes/README.md).

## Undo and redo

Use **Edit → Undo / Redo** or **Ctrl+Z / Ctrl+Shift+Z**. Tooltips and the Edit menu name the next action and show available steps.

| Recorded in geometry history | Outside geometry history |
| --- | --- |
| Sculpt/mask strokes, transforms, cuts, topology edits | Brush settings, symmetry settings, camera navigation, workspace preferences |
| Completed parameter drags as one step | Reference-image placement and settings |

History is temporary: **New/Open clears it, and projects do not save it**. A new geometry edit clears redo; cancelled or unchanged operations preserve it. Save a `.clay` project to keep your work, and use [Diagnostic bundles](files.md#diagnostic-bundles) to preserve retained stages for inspection.

| History limit | Default | Configurable range |
| --- | --- | --- |
| Number of edits | 24 | 1–256 |
| Estimated memory shared by undo and redo | 1024 MiB | 16–1024 MiB |

To change these limits, open **Settings → Export diagnostic bundle…**. Lowering a limit may remove steps immediately.

When the budget is full, the oldest undo steps are removed first, then the most distant redo steps. A single snapshot larger than the budget cannot be retained. The memory estimate includes geometry and captured settings; it excludes the live project and allocator overhead.

## Related guides

[Navigation](navigation.md) · [Masks and selection](selection.md) · [Mesh management](mesh.md#mesh-management) · [Files and presets](files.md)
