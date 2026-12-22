# Select and move components

[All modeling tasks](modeling.md) · [Documentation home](../../README.md#documentation)

Start with a practice cube to learn selection and snapping. Save a separate copy before replacing a part or editing topology. Changing topology discards other subdivision levels. To keep an existing mesh, skip the **New mesh…** step.

[Modeling](#modeling) · [Switch functions beside the model](#switch-functions-beside-the-model) · [Select faces, edges, or vertices](#select-faces-edges-or-vertices) · [Select many components with a region](#select-many-components-with-a-region) · [Grow and shrink a component selection](#grow-and-shrink-a-component-selection)

<a id="pen-modeling"></a>

## Modeling

Use modeling to build deliberate forms: a raised panel, a tube, or a hole through a block. You edit faces (surface patches), edges (their borders), and vertices (their corner points).

1. Choose the active part in **Submodels**.
2. Open **Mesh → Modeling**.
3. **New mesh…** will replace the active part after confirmation. To start over, click it. Keep the cube's **3 spans per axis**, or adjust X/Y/Z spans.
4. Choose **Replace and start modeling**. The cube opens in Face selection mode.

**Cancel** keeps the part unchanged. If the [previous state fits in history](sculpting.md#undo-and-redo), one **Undo** restores its geometry, masks, subdivision levels, and temporary Thickness. Other submodels stay intact.

![The modeling starter warning, with span controls and explicit replacement confirmation](../images/modeling-new-mesh-warning.png)

To start from a different shape, create it through **Primitive**, adjust its controls, and convert it to a sculpting mesh before enabling Modeling.

### Switch functions beside the model

Open **Modeling** in the toolbar, or press **Q** over the viewport for its quick popup. Choose **Face**, **Edge** or **Vertex** under **Component**, then choose a **Target** such as Individual, Loop, Connected or Flat island. Targets follow the current component mode, just like the Modeling panel. Component changes convert the selection; target changes keep the current tool and selection. These controls leave the menu open so you can then choose a function.

The same controls are also in **Model → Modeling** on the top bar. Use its placement buttons to pin a movable window or dock a collapsible section on the left or right. These placements are saved with your workspace. Pinned and docked controls stay open when you choose a function. Q also has a **Pin menu open** pushpin near the header: click it to use the viewport while the menu stays visible, and drag its title to reposition it. The crossed-pin **Unpin menu** button restores quick-menu behaviour. Opening, pinning or moving the menu alone does not edit the model. The [workspace](workspace.md#pin-a-menu-open) remembers the pinned chooser and its position.

The Q menu shows functions and **Topology** actions for the current component mode and marks the active choices. Vertex mode includes **Delete vertices**, **Create face**, **Connect vertices** and **Weld vertices**; Edge mode includes **Create face**, both **Delete loop** options, **Fill boundary**, **Bridge boundaries**, **Split edges** and **Collapse edges**; Face mode includes **Delete faces**. Topology actions apply immediately with normal Undo/Redo. The Mesh panel also places Topology beside the Modeling functions. Choose with the mouse/pen or use Up/Down and Enter. Picking a function closes the menu unless it is pinned. An outside click closes an unpinned menu and immediately starts the chosen viewport action, so selection needs only one click. Escape closes the menu. Losing focus dismisses an unpinned menu. Q shares the panel’s tool options and **Tool presets** section; scroll down to reach them. Finish the current drag before opening it.

![Q menu with topology actions beside Modeling functions](../images/modeling-topology-q-1100.png)

Change or clear **Modeling quick menu** in **Settings → Key settings**. Its displayed tooltip follows the assigned shortcut; the default Q does not replace right-drag orbit or middle-drag pan. Existing custom bindings remain intact when preferences upgrade; if Q is already assigned, the new menu starts unbound.

By default, **Q** opens Modeling and **Z** opens the Select / Mask / Visibility / Slice chooser. **Select** is available while Modeling is enabled; the selected tab decides whether Ctrl+Shift selects components, masks, changes visibility or slices. The shared hold and all three quick-menu bindings can be changed, cleared and reset in Key settings. Hold shortcuts support modifier-only and key-plus-modifier chords. Release the hold to restore the previous tool; unfinished gestures are cancelled. **Alt** temporarily reverses Add/Erase masking or Hide/Isolate visibility, or removes components in Select (adds when Remove is chosen).

**E** opens transform options. In Modeling it offers Move/Rotate/Scale, Free/Gizmo/Axis interaction and applicable axis choices. Otherwise it offers object transforms, World axes/Action Line, pivot controls and Respect mask. Opening the menu makes no geometry edit; choose options and then an operation to begin using it.

### Select faces, edges, or vertices

1. Choose **Face**, **Edge**, or **Vertex**, then **Select**.
2. Choose **Replace**, **Add**, or **Remove**. Replace starts a fresh selection; Add and Remove adjust it. Hold Shift at pen-down to add, or Ctrl to remove.
3. Hover for a gold preview, then tap or **drag across components** to select them in cyan. Release to keep the selection; Escape cancels the whole stroke and restores the previous selection.
4. Use **Clear selection** to start over. In Edge mode, **Select loop** follows an unambiguous edge loop or border.

Fast strokes collect components between pen samples. Replace clears the old selection only once, at the start of the stroke. Individual selection picks the visible surface, including in perspective view.

Choose the selection pattern below Replace/Add/Remove:

- **Individual:** paint faces, edges, or vertices under the pen.
- **Loop** in Face mode: selects a strip of quads. Hover near a face edge to choose the direction across that edge; the full strip previews in gold. Move near a perpendicular edge to choose the other direction.
- **Loop** in Edge mode: follows connected edges along an unambiguous loop, crease, or border chain. To select one side of a subdivided rectangle, enable **Stop at corners**, leave **Turn angle** at 45° and tap any segment on that side. The gold preview stops in both directions before a turn of 45° or more. The angle measures the change of direction between consecutive edges in 3D. Straight is 0° and a square corner is 90°. Disable **Stop at corners** for the full loop. **Select loop** uses the same limit while **Loop** is the active target.
- **Loop** in Vertex mode: selects the vertices along that loop. Hover slightly toward an incident edge to choose its direction.
- **Parallel edges** in Edge mode: selects an edge ring by following opposite edges across connected quads. It follows topology, including around curved surfaces.

Loop selections can wrap around the model, including its far side. Face loops and edge rings stop at hidden faces, triangles, open boundaries, or non-manifold branches. Add/Remove and drag selection also work with these patterns. Each crossed component is visited once per stroke, so retracing does not toggle it.

![A row of faces selected by dragging across the mesh](../images/modeling-paint-selection.png)

![A perpendicular face loop previews in gold beside the existing cyan selection](../images/modeling-face-loop.png)

**Switching component modes:** faces select entire quads, including their corners and edges. Returning to Face selects only faces whose corners are all selected. **Select region boundary** keeps only the outer edges of the chosen faces.

**Keeping a selection:** navigation keeps it; topology, visibility, or model changes clear it. Drag the navigation frame or empty space to orbit, or use secondary-button navigation. Escape exits modeling when no preview is active.

Try both patterns on the same vertical edge of a five-by-five grid. Choose **Replace** first. **Parallel edges** crosses the five faces and selects six edges. **Loop** follows the column and selects five connected edges.

![Six parallel edges selected across a strip of five quads](../images/modeling-edge-ring.png)

![The same starting edge with Loop selecting a continuous row](../images/modeling-edge-loop.png)

### Select many components with a region

While Modeling is enabled, press **Z** and choose **Select**. Choose **Replace**, **Add** or **Remove**, then **Visible only** or **Through mesh**, and a **Rectangle**, **Lasso** or **Line** shape.

Hold **Ctrl+Shift** while drawing in the viewport, then release the pen to keep the selection. Release Ctrl+Shift to restore the previous Modeling function and options. Releasing the hold before the pen, pressing Escape or losing focus cancels an unfinished region. **Alt** temporarily removes components (or adds when Remove is selected).

**Visible only** selects the surface you can see. **Through mesh** also selects occluded and rear-facing components; rear-facing selections are drawn muted so they are easier to distinguish from front-facing ones. A region tests vertex positions, edge midpoints or face centres. Explicitly hidden geometry and its boundary vertices remain excluded; **Protect mask** also excludes masked components. Exact symmetry adds matching components when the whole matching set is unprotected.

The Select tab remembers its shape, operation and depth choice. It is available only in Modeling. **Undo selection change** and **Redo selection change** in Z restore region selections without changing geometry or consuming sculpt Undo/Redo.

![Z menu with region shape, operation and depth controls](../images/modeling-selection-z-1100.png)

### Grow and shrink a component selection

Select a face, edge, or vertex, then use **Grow selection** or **Shrink selection** in Modeling. Both actions are also in Search and can be assigned to a shelf or shortcut. They preserve the current component mode and tool.

Each click takes one step through the mesh's logical polygons. Faces cross shared edges, vertices follow real polygon edges, and edges reach other edges sharing an endpoint. Rendering diagonals inside quads do not count. Disconnected islands stay separate. Shrink removes the outer layer at open borders as well as beside unselected components; a fully selected closed island stays selected.

Hidden faces block growth through their vertices. With **Protect mask** enabled, any nonzero mask blocks growth through that vertex too. Grow retains existing protected selections without expanding through them; Shrink removes protected components. Exact symmetry applies to whole matching sets, including when protection blocks one side. Hidden faces no longer make the whole mesh fail symmetry matching. Protected matching sets stay fixed while other sets can change.

**Undo selection change** and **Redo selection change** restore growth and region-selection steps without consuming sculpt Undo/Redo. The selection history belongs to the current mesh and selection; changing geometry or choosing a different selection invalidates it. It is temporary and is not saved with a project. Geometry changes made afterwards keep their usual single Undo step.

![A centre face grown to its four polygon neighbours, with selection history controls](../images/precision-selection-growth.png)

### Shared targets and component transforms

Hover before pressing to check what the edit will affect. Pressing an already-selected component uses the current selection; pressing elsewhere uses the hovered **Target**.

| Target | What it includes |
| --- | --- |
| Connected | Connected visible faces |
| Flat island | Connected coplanar faces within **Island angle** of the starting face; with Face **Bevel**, the island perimeter |
| Face group | Visible polygons with the same face label |
| Open boundary | Connected open mesh edges in Edge mode (each has one adjacent face); not the outline of the current selection |

Loop and parallel-edge targets remain available where applicable.

**Island angle** ranges from 0° (flat faces) to 180°. Each face is compared with the original face normal, so a chain of small bends cannot gradually wrap the selection around a curved surface.

Hidden faces stop the flood; disconnected surfaces are excluded. Hover previews the result as you adjust the slider. The angle applies to the next selection or edit target and is saved in tool presets.

Choose **Move**, **Rotate**, or **Scale** in any component mode, then choose an interaction:

| Interaction | Move | Rotate | Scale |
| --- | --- | --- | --- |
| **Free** (default) | Drag a target with the pen in the view plane; works in orthographic and perspective views | Drag with a virtual trackball around the selection center | Drag up/down for uniform scaling |
| **Gizmo** | Drag colored X/Y/Z arrows, XY/YZ/XZ plane squares, or the center for free movement | Drag a colored axis ring, or the center for trackball rotation | Drag an axis box to stretch, or the center up/down to scale uniformly |
| **Axis / amount** | Choose X/Y/Z or Normal, then drag up/down or enter Distance | Choose the axis and enter degrees or drag up/down | Choose an axis or Uniform, then enter the factor or drag up/down |

In Gizmo mode, select components first, or tap a target to make it the selection. Merely tapping a gizmo handle never applies an edit; drag to begin.

Axis handles pointing almost directly into the screen are hidden because their direction cannot be dragged reliably; orbit the view or use Axis / amount for that axis. Edge-on rotation rings use a stable tangent drag.

![Selection-local move arrows and plane handles](../images/modeling-move-gizmo.png)

![Axis scaling handles and the uniform center handle](../images/modeling-scale-gizmo.png)

![Rotation rings around the selected region](../images/modeling-rotate-gizmo.png)

Release to apply, or Escape to cancel. Each completed drag is one Undo step and keeps the selection. Rotate and scale use the selection center; with symmetry, the gizmo uses the reference-side center and the other copies follow the same edit. Symmetry keeps shared seam vertices on their planes. Hidden faces and, by default, masked vertices are protected.

These edits replace stored subdivision levels. To recover them, use Undo if available or reopen a saved copy.

A free or gizmo drag remembers its direction and amount. **Apply amount** reuses that direction with the displayed value; move and rotation need an initial drag to establish a direction. **Repeat last edit** also retains it. Free scaling stays uniform. Free mode supports **Tap to repeat** after establishing the edit; Gizmo mode reserves taps for selecting targets and handles.

Transform modes, directions and amounts save in presets; older presets retain Axis / amount behavior. Right-click Free, Gizmo or Axis / amount to add it to a custom menu or shelf, or assign a shortcut.

### Snap components to a precise target

1. Select the components to transform and choose **Move**, **Rotate**, or **Scale**.
2. In **Align without welding**, choose **Vertex**, **Edge**, or **Surface**. Set the pick radius in screen pixels for vertex/edge targets; Surface picks the point directly under the pointer.
3. Click **Pick snap source**, then click a visible vertex belonging to your selection. Click a visible target on the active mesh. The highlighted candidate shows which point will be used.
4. Inspect the preview while orbiting or zooming. **Pick another target** retains the source; **Pick snap source** starts again. **Apply snap** commits one geometry Undo step. **Cancel snap** or Escape leaves the mesh and history intact.

| Operation | Result |
| --- | --- |
| Move | Aligns the source vertex to the target. With an axis constraint, only the displacement along that axis is used. |
| Rotate | Aims the source's direction from the selection centre toward the target. The source's radius stays fixed. With an axis constraint, both directions are projected into its rotation plane. |
| Scale | Matches the source's distance from the selection centre to the target distance. With an axis constraint, it matches their signed axis distances. Direction stays fixed; zero, negative and excessive scales are rejected. |

**Free** and **Gizmo** use unrestricted click snapping. **Axis / amount** uses the selected X/Y/Z or region-normal axis; Uniform scales uniformly. For rotation and scale, a target is a direction or distance reference: it need not coincide with the resulting source point. The source/target markers and connecting line show any remaining separation. **Apply amount** always uses the numeric value without snapping and discards the click preview.

Targets are visible, unselected geometry on the active mesh. Selected vertices, their symmetry copies and incident target geometry are excluded; back or occluded surfaces are not picked through. Masks can be used as stationary references, while Protect mask still prevents moving masked source vertices. Snapping changes positions, preserves polygon connectivity and attributes, and does not weld coincident vertices. Exact symmetry can constrain a source on a mirror seam.

Use a single subdivision level and an editable mesh. Convert primitives or arrays explicitly and apply or disable temporary Thickness first. Changing the target mesh, selection, symmetry or snap settings cancels a stale preview. Switching to a sculpt brush offers Apply, Discard or Keep editing. Save the project after applying to preserve the geometry; unfinished snap previews are not saved.

![A source vertex aligned to an unselected target with the snap preview awaiting Apply](../images/precision-snap-preview.png)

### Model with symmetry

Open **Symmetry**, check **Enable symmetry**, and choose mirror axes or radial settings. Modeling uses the same center and axes for component selection, loop/ring selection, group assignment, extrusion/tunnels, loop cuts, and dissolve.

Each copy needs matching vertex positions, polygon connections, loose edges and face winding. Hiding faces does not break symmetry matching. Tools protect hidden components and may skip their matching copies too. A small automatic tolerance accommodates floating-point rounding; it does not approximate asymmetric shapes or remesh mismatched sides. If correspondence fails, the tool displays an explanation and leaves geometry unchanged. Disable symmetry to work on unmatched geometry.

**Check the preview:** it shows the matching components. Symmetry copies of an edit commit together as one Undo step.

Shared center-plane cuts are deduplicated; sliding a cut off center creates its reflected counterpart. Intersecting symmetric cuts form a quad grid. Adjacent coplanar extrusion copies share walls, while copies meeting at an ambiguous corner are rejected. Changing symmetry settings cancels an active preview.

![A face selection mirrored across the symmetry plane](../images/modeling-symmetry-selection.png)

![Two matching faces extruded together using symmetry](../images/modeling-symmetry-extrude.png)

For a mirrored repair, compare the [two highlighted loops](../images/modeling-dissolve-before.png) with the [wider quads after deletion](../images/modeling-dissolve-after.png). Use [Delete loop (keep surface)](repair.md#delete-loops) to leave the sheet intact.

### When symmetry cannot match

A fresh, centred 3×3×3 cube supports ordinary X mirror symmetry after conversion to an editable mesh. Exact symmetry still needs matching positions and topology. If it cannot match, Q and the Modeling panel show the reason and a **Turn symmetry off** button. Select remains available so you can inspect the mesh. Check mirror axes, radial settings and centre before trying the edit again.

### Keep useful tool setups and inspect the smooth result

Save a setup you use often, such as a small inset for panels:

1. Set the tool and its options.
2. Expand **Tool presets**, enter a name, and choose **Save tool preset**.
3. Choose **Use …** to restore it later without changing geometry.

Presets include component mode, action, target, transform interaction/direction, axis, amount, loop count, flat-island angle, edge loop corner limit, construction/contact options, and protection/preview settings. They save in application preferences, independently of the project. Right-click a preset to add it to a menu or shelf, or assign a shortcut. Deleting a preset leaves its old shelf entry unavailable; a new preset will not take its place.

![The Inset tool restored on the extruded faces](../images/modeling-milestone-preset.png)

#### Repeat an edit across several targets

1. Drag to establish the amount, or enter it numerically. Free move and rotation need an initial drag to set their direction.
2. Tap another target to apply the displayed amount and current options.
3. Tap a selected component to edit the selection, or tap elsewhere to use the hovered target.

![The first inset mirrored across the model](../images/modeling-milestone-inset.png)

![A tap repeats the same inset on another pair of faces](../images/modeling-tap-repeat.png)

**Tap to repeat** is on by default for Extrude, Extrude and fuse, Inset, Bevel boundary, Chamfer boundary, Move, Rotate, Scale, Slide loop, and measured edge/point tools. Each remembers its amount during the session, even when you switch tools. Gizmo transforms use drag handles instead.

Each completed tap is one Undo step; Escape cancels. Pen movement within three screen pixels counts as a tap. Once you drag farther, returning to the starting point does not trigger repeat.

Turn **Tap to repeat** off for drag-only editing. The toggle saves in presets and can go on a menu, shelf, or shortcut. Select keeps its tap/paint behavior, and a Loop cut tap stays centered.

**Repeat last edit** explicitly applies the previous measured operation to the current selection; its tooltip names the operation and amount. It uses the current mask-protection setting and current document symmetry. Tap selection remains selection. After tunnel/fusion snapping, the remembered distance is the snapped distance. Topology buttons such as Delete and Weld are direct commands and are not recorded as measured repeats.

#### Check the rounded shape

**Smooth preview** shows one Catmull–Clark level over the editable cage, respecting creases. It changes neither geometry, history nor saved subdivision levels. Picking and the faint cage overlay refer to the original mesh.

During a drag the operation preview takes priority; the smooth result returns on release. Show all faces first; this interactive preview supports cages up to 20,000 triangles. Turn it off to inspect the unsmoothed geometry.

![The rounded preview over the editable cage](../images/modeling-milestone-smooth.png)

### Save a component selection as a vertex group

Save a region you want to target again—for example, the panels around a window.

1. Use a single subdivision level for component-to-group assignment.
2. Choose **Select** and build a face, edge, or vertex selection.
3. Expand **Selection to vertex group**.
4. Enter a name and choose **Create group from selection**, or pick an existing group and choose **Add to group** / **Remove from group**.

![The selected face remains outlined in cyan after creating the group](../images/modeling-selection.png)

Face selections assign colors and face-group targets to exactly those faces, including symmetry copies. Gaps and neighboring faces keep their labels, even if they share every corner with selected faces. This applies to creating, adding, and removing. Vertex weights include all selected face corners; edge selections include both endpoints.

![The two selected strips belong to the group while the middle strip stays outside](../images/modeling-face-group-gap.png)

Creating or adding replaces previous membership in the selected region. Any remainder stays in the old group; full replacement removes that group. Shared boundary corners remain available to adjacent face groups. Removing the last membership removes the empty group.

These changes undo together and leave sculpt masks unchanged.

#### Put frequent actions within reach

Right-click a modeling button and choose **Add to custom menu / shelf…** or **Assign shortcut…**. Component modes, Select/Extrude/Loop cut, selection modes and patterns, join toggle, loop-count buttons, selection clearing/loop expansion, dissolve, and group actions are available in the action catalog.

Extrude and Loop cut on a custom shelf automatically enter the appropriate modeling mode. Group actions use the name and group currently chosen in the Mesh panel. For solid fusion, use the ordered Boolean stack in Submodels. Intersecting-face bridging remains outside the component tools.
