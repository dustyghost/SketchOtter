# Repair openings and edit topology

[All modeling tasks](modeling.md) · [Documentation home](../../README.md#documentation)

Open [Modeling](components.md#modeling) on an editable mesh. Save a copy before editing topology. Other subdivision levels can be lost and [Undo is bounded](sculpting.md#undo-and-redo). To close a hole, [select its rim and preview a cap](#slide-and-repair-topology).

[Click to delete](#click-to-delete) · [Delete loops](#delete-loops) · [Connect vertices and create faces](#connect-vertices-and-create-faces) · [Bridge two partial boundary chains](#bridge-two-partial-boundary-chains) · [Flip or dissolve face regions](#flip-or-dissolve-face-regions)

## Click to delete

Choose **Delete components** in Q or Mesh → Modeling, then choose Face, Edge or Vertex and the desired Target. Click the target to remove it directly. **Keep unused vertices** retains vertices left behind by face or edge deletion; turn it off to remove them. Deleting an edge also removes its attached faces. Protected components and their symmetry partners are skipped. Each click is one Undo step. The immediate Topology delete actions remain available for an existing selection.

<a id="dissolve-selected-loops"></a>

## Delete loops

Choose **Edge → Select → Loop**, then select the complete loop to remove. Use **Add** for several separate loops. Open **Q → Topology**, the toolbar **Modeling** menu, or **Mesh → Modeling → Topology** and choose:

| Option | Result |
| --- | --- |
| **Delete loop (keep surface)** | Dissolves the selected edges and redundant vertices, joining surrounding faces into quads without opening holes |
| **Delete loop (leave gap)** | Deletes the adjoining face strip on both sides of the selected edges, leaving an opening |

Both apply immediately as one normal **Undo/Redo** step. **Protect mask**, hidden-face protection and exact symmetry apply to both. Use Undo to restore the operation, including stored subdivision levels.

Both require noncrossing interior quad loops. They stop before masked or hidden areas, retaining the boundary vertices needed to keep the untouched surface connected. Keep surface uses triangles at a protected stopping point. Unprotected partial loops, selected boundary edges and intersections are rejected without changing the mesh. Keep surface also rejects merging different face-group labels. Remaining vertex masks/group weights and boundary creases are preserved. Removing a curved loop with Keep surface can simplify the shape.

![Both Delete loop options in Q's Edge topology section](../images/delete-loop-options-1100.png)

| Keep surface | Leave gap |
| --- | --- |
| ![Larger connected quads after dissolving the loop](../images/delete-loop-keep-surface-1100.png) | ![The adjoining face strip removed to leave a gap](../images/delete-loop-leave-gap-1100.png) |

## Connect vertices and create faces

**Modeling → Topology** provides three construction actions:

| Action | Selection | Result |
| --- | --- | --- |
| **Connect vertices** | In Vertex mode, select opposite corners of one quad | Split the quad along the chosen diagonal; existing edges are never duplicated |
| **Create face** | Select three or four vertices, or edges with three or four distinct endpoints; for larger openings select the complete boundary | Create a triangle, quad or triangulated patch, reusing existing vertices |
| **Fill boundary** | In Edge mode, choose Open boundary and select a complete opening | Fill the selected loop; other holes remain open |

Choose an action to apply it immediately. Each successful action creates one Undo step and clears the old component selection; Modeling returns to **Select** ready for the next edit. **Delete faces** also applies immediately as one Undo step. Undo restores the previous geometry and subdivision levels; Redo restores the result. Save the project to keep the edits.

Invalid selections or protected geometry leave the mesh and history unchanged. Hidden and masked boundary vertices remain protected; **Protect mask** can be turned off deliberately before running an action. Switching to a sculpt brush after construction needs no additional confirmation.

For example, select four vertices around an opening or a loose outline and choose **Q → Create face**. You can also select two opposite edges to use their four endpoints. A convex rim produces one quad. A triangular rim produces one triangle; concave four-sided and larger rims produce a triangulated patch with visible internal edges. Only the selected boundary is welded. The tool does not add loose edges or vertices. To extend an open surface instead, use **Extrude edge**.

Existing edges determine the new face order, and adjoining faces determine its winding. A standalone outline uses a consistent orientation. Crossed, branched, collapsed, obstructed or highly nonplanar openings are rejected without changing the mesh. Basic filling supports up to 1,024 vertices per loop and mild nonplanarity within 5% of the rim span; it does not optimise quad flow or patch density. Advanced hole caps are tracked in [#125](https://github.com/dustyghost/SketchOtter/issues/125).

Existing masks, materials, groups, creases and unaffected UV corners remain intact. New caps have no face group and start unmapped; unwrap them before texture painting. Connecting a quad preserves compatible corner UVs and UV masks. A seam or a mixture of mapped/unmapped triangles across its internal diagonal needs repair before connecting.

![A quad cap created from the four boundary vertices](../images/create-face-applied.png)

![A face filled from the endpoints of two selected loose edges](../images/create-selected-face-edges-applied.png)

![An explicit diagonal connecting opposite quad vertices](../images/connect-vertices-applied.png)

## Bridge two partial boundary chains

Use this to fill the gap between two open edge runs on the active model.

1. Enable **Modeling**, choose **Edge → Select → Individual**, and use **Add** to select the edges in two separate chains. Each chain needs two endpoints and the same number of edges. Leave the rest of each opening unselected.
2. Expand **Topology** and set **Bridge segments** (1–16). This divides the distance across the gap; it does not add edges along either source chain.
3. Choose **Bridge partial chains** to apply the quad strip immediately. Orbit to inspect it; Undo restores the original opening in one step.

Endpoints pair in opposite boundary directions so the strip shares the neighbouring winding. There is no twist offset for an open chain: reversing one pair would twist the strip or break its orientation. To change alignment after applying, Undo and select different endpoints. Unequal counts need an explicit edge split or a revised selection. Crossings, folded strips, obstructions, shared endpoints and branching chains are rejected.

Existing vertex attributes and face UVs stay intact. New vertices interpolate masks, materials and group weights between paired endpoints; new faces have no face group and are unmapped until unwrapped. Exact mirror/radial copies must form an unambiguous set of pairs. An edit accepts at most 2,048 selected edges including symmetry copies and respects mesh capacity.

![A three-segment quad bridge between two selected open edge runs](../images/partial-chain-bridge-applied.png)

Use **Bridge boundaries** for complete equal-count loops. [Join meshes locally](joining.md#join-meshes-locally) owns full open ends on separate submodels. Partial-chain bridging does not select face regions, fuse solids or remesh the source.

## Flip or dissolve face regions

In **Modeling → Face → Select**, choose the region and expand **Topology**. Both actions apply immediately with one-step Undo/Redo. They are also available in **Q** for Face mode.

| Action | How to select | What changes |
| --- | --- | --- |
| **Flip face orientation** | Use **Connected** to select every face of an open or closed shell | Reverse its winding and normals, keeping corner UVs attached to the same vertices |
| **Dissolve face region** | Use **Add** or **Flat island** to select at least two adjoining flat faces | Remove their internal boundaries and redundant interior vertices, retaining the outer outline |

Flipping only part of an attached surface is rejected because it would make its shared edges disagree. After a flip, orbit to the opposite side to inspect a sheet that previously faced the camera. Flipping twice restores the original orientation.

Dissolve preserves the surface rather than deleting a hole. A convex four-corner outline becomes one quad; concave and larger outlines are tessellated into triangles, so some internal edges remain. Separate selected islands are handled independently. Holes, branches and curvature are rejected. If a boundary cannot be tessellated while retaining every corner, select a smaller region.

Dissolve rejects face-group boundaries, internal creases, hard shading edges and UV seams. Masks, painted materials and vertex-group weights must be uniform within each region; this prevents the new triangulation from changing painted detail. Mapped UVs and UV masks must form one continuous affine map across the flat region. Unmapped regions remain unmapped. Unrelated faces and their attributes are preserved.

![Selected triangles around an interior vertex before dissolution](../images/face-region-selected.png)

![The same outline after immediate dissolution into one quad](../images/face-region-dissolve-applied.png)

All three operations respect hidden geometry, **Protect mask** and exact symmetry. Each face-region edit supports up to 4,096 selected faces including symmetry copies and 1,024 corners per outline. Each successful edit replaces stored subdivision levels; Undo restores them. Failed edits preserve the selection and history. The actions are also available in Q, Search, shelves and configurable shortcuts, and support **New vertex group after each edit**.

## Slide and repair topology

Choose **Slide components** to drag individual faces, edges or vertices along their original neighbouring surface. A numeric distance and axis are also available. The movement stops at the local surface boundary and rejects collapsed or flipped faces. Masked and hidden vertices remain fixed. One release is one Undo step.

Use **Edge → Select → Loop**, then **Slide loop**. Drag along the neighbouring surface rails to preview; the grabbed edge follows the rail's direction in the current view. Reverse the drag to slide back. On a tapered surface, following the rails can legitimately change the loop's circumference; this is not a scale operation. Alternatively, enter a fraction between -1 and 1 and choose **Apply amount**. For numeric sliding, the chosen axis determines the positive rail on the reference side; symmetry mirrors that movement. Sliding keeps the same topology and selection. It requires a complete interior quad loop with unambiguous rails; selected loops must not share a face.

Expand **Topology** for operations on the current selection:

| Mode | Action | Result and limits |
| --- | --- | --- |
| Face | Delete faces | Removes the selected faces and opens holes |
| Face | Flip face orientation | Reverses winding on complete connected shells |
| Face | Dissolve face region | Removes redundant internal topology from flat patches |
| Vertex | Delete vertices | Removes the selected vertices and all attached faces, leaving an opening |
| Edge | Delete loop (keep surface) | Dissolves complete interior quad loops and joins the surrounding faces |
| Edge | Delete loop (leave gap) | Removes the faces touching complete interior quad loops and leaves an opening |
| Edge | Fill boundary | Quickly cap a complete planar or mildly nonplanar opening with the basic strategy |
| Edge | Bridge boundaries | Connects two equal-count open boundaries and their symmetry copies with a strip of quads |
| Edge | Bridge partial chains | Connects equal-count open edge runs with 1–16 segments across the gap |
| Edge | Split edges | Adds midpoint vertices; adjoining polygons may become triangles |
| Edge | Collapse edges | Merges each connected set of selected edge endpoints at their average position |
| Vertex | Connect vertices | Immediately splits a quad between two opposite corners |
| Vertex or Edge | Create face | Immediately fills three or four vertices or edge endpoints; larger selections require a complete opening |
| Vertex | Weld vertices | Merges two vertices at their midpoint, including corresponding symmetry pairs |

For more control, select a complete edge loop in Modeling and use **Cap strategy** and **Preview boundary fill**. Basic uses the original cap. **Quad-oriented** pairs triangles into convex quads and tries alternative interior diagonals. The preview reports any remaining triangles. An odd number of rim edges requires at least one non-quad face. **Adaptive** adds interior vertices according to the target spacing, measured as a percentage of the median rim edge length, and fairs only the added vertices. Lower spacing produces more faces. The **Interior fairing** slider controls the amount of smoothing. Look for a warning if the rim or spacing yields narrow triangles.

**Grid Fill** adds a structured quad grid to an even rim. Opposite sides use the same number of rim edges, so the grid continues existing rows without splitting the rim. Leave **First side** at zero to fit the corners automatically, or enter an edge count and adjust **Corner offset** to try a different alignment. The rim determines the total number of rows and columns. The tool rejects folded grids and odd edge counts. Use Quad-oriented for irregular openings that do not fit a grid.

![Adaptive preview with interior triangles inside the highlighted rim](../images/adaptive-boundary-cap-preview.png)

Inspect the cap with the viewport wireframe controls. Use **Show opening** and **Show cap** to compare without losing the draft. Choose **Apply boundary fill** to commit the cap. **Cancel boundary preview** or **Escape** discards the draft. The strategies retain the original rim vertices and edges. Adaptive blends vertex attributes from the source triangle for each new vertex. New cap faces start unmapped for custom UVs.

The quad strategy draws on [Blossom-Quad](https://orbi.uliege.be/handle/2268/113152) for triangle pairing. The adaptive strategy uses the refinement and fairing sequence described in [Filling Holes in Meshes](https://diglib.eg.org/items/bd5c3658-4de6-4336-a7bd-0baf4f5618ac).

Use **Target → Open boundary** to select a complete hole. For two boundaries or vertices, use **Add** to select the second. These edits preserve surviving weights and creases, respect **Protect mask**, and reject invalid or ambiguous results as a whole. Complete-loop Bridge boundaries does not detect arbitrary intersections with other surfaces; Bridge partial chains checks its new strip for crossings. Delete and collapse change the surface; **Delete loop (keep surface)** removes redundant loops while keeping it connected; **Delete loop (leave gap)** removes their adjoining face strips. Each completed edit is one Undo step.

To remove selected components, choose **Vertex → Q → Topology → Delete vertices** or **Face → Q → Topology → Delete faces**. Vertex deletion also removes every attached face; face deletion removes only the selected faces. Both apply immediately with normal Undo/Redo, preserve protected geometry, and include matching symmetry components. Use the Z selection tools with Ctrl+Shift to select many components before deleting.

![Delete vertices in the Q popup](../images/delete-vertices-options-1100.png)
