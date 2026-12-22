# Extrude, bevel and cut loops

[All modeling tasks](modeling.md) · [Documentation home](../../README.md#documentation)

Start with the [practice cube](components.md#modeling). Select a face to raise a panel or push through to the opposite side.

**Save a copy before editing topology.** The edit replaces other subdivision levels and turns off adaptive and dynamic modes. [Undo has a memory limit](sculpting.md#undo-and-redo). Apply or disable temporary Thickness first.

[Cut a one-cell notch](#cut-a-one-cell-notch) · [Extrude a face or flat region](#extrude-a-face-or-flat-region) · [Construct a region](#construct-a-region) · [Snap and weld while moving](#snap-and-weld-while-moving) · [Ctrl-extrude: detached copies](#ctrl-extrude-detached-copies)

## Cut a one-cell notch

Choose **Cut one cell** in Face or Edge mode. Press a component to preview the full cut. Release to apply it in one Undo step, or press **Esc** while holding to cancel. For a preselected face or edge, use **Apply to selection**. Symmetry cuts matching cells together.

- **Face.** Press a rectangular grid square. Its floor moves inward by one grid layer. A middle square makes a four-walled recess. At an edge or corner, the recess opens onto the adjacent sides.
- **Edge.** On a **3 × 3 × 3** cube, press the middle segment of the top-front ridge. The cut exposes a floor, a back wall and two side walls.

![Cut one cell showing the recessed centre of a block](../images/modeling-cut-one-cell-preview.png)

![One-cell notch cut from a ridge edge](../images/modeling-cell-notch.png)

**Move** translates the selected components freely. Use **Extrude and fuse** to reach a matching loop or face at a distance.

## Extrude a face or flat region

1. Choose **Face → Extrude**.
2. Press a face and drag **up to extrude outward** or **down to push inward**. Pressing an already-selected face extrudes the selected flat region together; pressing another face extrudes that face alone.
3. Inspect the live preview and distance displayed at the bottom of the viewport.
4. Release to apply, or press Escape to discard the preview and stay in modeling mode.

Pressure does not change the distance. Each completed drag is one Undo step. For a flat-region extrusion, selected faces must share a plane and face the same way; see [region construction](#construct-a-region) for nonplanar regions.

When editing a protected or symmetric model, check these options.

- Keep **Protect mask** on to leave masked vertices fixed during Move, Rotate, Scale and Slide. Hidden faces and their vertices stay fixed too. Other topology tools still reject unsafe changes; loop cuts and loop removal stop before protected areas.
- Use symmetry when the sides have matching geometry and topology.

The highlighted rim stays on the dragged face even as the pen moves across other faces.

![A face pulled outward before release](../images/modeling-extrusion-preview.png)

## Construct a region

**Extrude** supports connected regions with shared side walls. Nonplanar regions move along averaged vertex normals; **Individual faces** makes separate extrusions. Distance is available numerically through **Apply amount**, as well as by pen drag. Matching-face tunnel joins remain available for aligned caps.

**Inset** adds a border of the chosen Width inside a flat region. **Individual faces** insets each face separately. **Chamfer boundary** makes a flat, single-segment cut around the selected face region. **Bevel boundary** makes a rounded cut; choose the **Flat island** target to bevel the connected coplanar island's perimeter, including when the seed face is inside the island. The **Face Group** target bevels boundaries between coplanar patches within the selected group, such as a cube's hard outer edges without beveling its internal subdivision lines. **Segments** controls the rounded profile for Flat island and Face Group. Widths that collapse narrow faces are rejected.

Inset and bevel retain the cap selection for the next operation. New faces inherit their source region's face label; surviving weights and creases are retained.

**Extrude and fuse** pushes selected flat face regions inward. Select nonadjacent faces with **Add** (or Shift); adjacent faces stay together as one region, and separate regions move independently. Each region stops at its first compatible intermediate loop, removes the swept exterior strips and retains the moved cap. Internal edges between selected faces do not create walls. **Join matching faces** separately permits opening a tunnel when the opposite cap has the same face layout. Dragging farther keeps the preview at the first compatible contact; release or **Apply amount** commits the same result in one Undo step.

Drag to preview a fuse, or select faces, enter **Distance**, and click **Preview**. Gold outlines the target face or edge loop. Coral shows the side walls that will be removed. Check the preview before releasing the drag or choosing **Apply amount**. **Esc** dismisses the preview. After changing the distance or join settings, click **Preview** again.

![Contact preview showing the target and walls before applying the distance](../images/modeling-fuse-contact-preview.png)

![Two neighbouring faces selected in cyan with Extrude and fuse active](../images/modeling-region-fuse-selection.png)

![Adjacent faces form one opening through the block](../images/modeling-region-fuse-result.png)

*These two adjacent faces form one region. Leave a gap between selections for separate tunnels.*

![Separated selections form two openings in one edit](../images/modeling-separate-fuse-result.png)

**Snap range** is a fraction of the local edge length, independent of sculpt brush size. Compatibility requires aligned corners and complete adjoining side strips; this does not cut arbitrary intersecting surfaces. Before a compatible contact is reached, the tool extrudes freely and reports that no fusion occurred. Unmatched or differently tessellated targets are not fused.

Each region must be flat and separate regions must not share vertices. **Individual faces** applies to ordinary Extrude, not Extrude and fuse. Regions can snap at different depths; in that case Distance retains the requested travel. If only some regions find contact, the tool reports that the others are still extruding freely. Every region and symmetry copy commits together in one Undo step. A mask, hidden face, or interfering edit that prevents any region from completing cancels the whole operation; Escape cancels its preview.

With symmetry and **Join matching faces** enabled, two matching mirrored caps facing each other across an empty gap can meet and fuse at the mirror plane. Drag either cap toward the plane once, then release the fused preview. Incompatible cap layouts are not welded automatically.

## Snap and weld while moving

Choose **Move → Snap and weld on move**:

- **Off** keeps the normal free move.
- **Vertex** attracts a moved vertex to a nearby visible vertex and welds there on release. The target stays in place; edges that become duplicates combine into one.
- **Edge** also welds a moved edge onto another nearly parallel edge when both corresponding endpoints are within the pixel radius. A nearby midpoint alone does not qualify. Vertex welding remains available in Vertex mode.

Use a free drag or the gizmo center. Hold **Shift** during the drag to bypass welding, and release Shift to restore it. A gold **Weld vertex** or **Weld edge** marker identifies the target before release. Moving away restores the free move; Escape cancels. Each completed weld is one Undo/Redo step, retains the welded target selection, and clears measured Repeat last edit.

Separate surface patches cannot join at only one vertex. Use **Edge** mode to weld compatible borders along a shared edge. An invalid weld candidate is skipped without a gold marker; releasing can still commit the ordinary unwelded move. Vertex welding remains available for loose edges and valid surface joins.

This uses one vertex or edge and its exact symmetry copies on the active mesh. Independent multiple selections, face selections, axis/plane gizmo handles and numeric moves keep their ordinary behaviour. Hidden, occluded or protected targets are skipped. Duplicate faces, collapsed geometry and obstructed joins are rejected. Existing UV corners remain attached to their surviving triangles; creases and hard edges follow the weld. A vertex does not split or attach to the middle of an edge.

The setting defaults to Off and saves in Modeling presets. The separate **Align without welding** source/target picker continues to align geometry without welding.

![Move welding a vertex onto an existing vertex](../images/move-snap-vertex.png)

![Move welding both ends of a parallel edge](../images/move-snap-edge.png)

## Ctrl-extrude: detached copies

Hold **Ctrl at any time during the drag** with **Extrude** in Face mode or **Extrude point** in Vertex mode. Release Ctrl before releasing the pen to return to attached extrusion; the preview updates immediately. The originals stay in place and a detached copy moves away. Face copies follow the normal extrusion direction, retain the selected region's connections and have no side walls. **Individual faces** gives each face its own copy. Vertex copies follow the screen plane and have no connecting edges.

Release to apply, or press **Escape** to cancel. Ctrl-clicking without dragging makes no copy. The new components stay selected; one Undo restores the original mesh. Detached point copying bypasses snap-and-join so a nearby target cannot accidentally reconnect the copy. Isolated points can be selected, moved, extruded, welded, joined into a face or deleted. Save them in `.clay` or OBJ; surface-only exports and reconstruction tools cannot preserve isolated points.

![Detached face copies](../images/detached-copy-faces.png)

## A new vertex group for each edit

Enable **New vertex group after each edit** in Modeling to group the affected surviving geometry after every successful edit. The group takes the operation's name, with a number for repeated names. It is created in the same Undo step as the geometry. The option is off by default and is stored in Modeling presets.

Transforms group only the moved vertices. Topology changes include the corner vertices of new or changed faces. Deletion groups the surviving boundary when there is one; it never creates an empty group. Selection, cancellation, failed edits and unchanged geometry do not add groups. Existing groups and masks remain available.

## Chamfer and rounded bevel

Choose **Chamfer edges** or **Bevel edges** in Edge mode, and **Chamfer vertices** or **Bevel vertices** in Vertex mode. All four are in **Q**, the Modeling menu and the Mesh panel. **Width** is measured in model units. For edge tools it is the perpendicular offset from the selected edge on each adjoining face; for vertex tools it is the distance along each incident edge to the cut ring. Chamfer uses one flat band. Bevel uses **Segments** from 2 to 8 to sample a quadratic rounded profile; more segments add geometry without changing Width.

With **Follow edge loop** on (the default), selected edges extend along their unambiguous edge loops. A selected vertex loop bevels or chamfers the connecting edges as one continuous band; isolated selected vertices still round their corners. Turn the option off to affect only the selected components. In Face mode, **Flat island** selects the connected coplanar face island; with **Bevel**, it targets the island perimeter. This is one target, not a separate bevel checkbox. The rounded profile's **Segments** slider is available beside Width for rounded Edge/Vertex bevels and for Face Bevel with the Flat island or Face Group target. **Chamfer boundary** uses one flat segment. Offset lines meet at their face-corner intersection, with a local miter limit: cuts consuming 45% of the shorter incident edge are rejected. Rounded edge profiles share their cross-sections at junctions; three-sided corner caps continue those strips as a triangular grid instead of collapsing all boundary samples into one high-valence fan.

Drag upward on the selected component to increase **Width**, then release to apply. Escape cancels. Alternatively, enter a width and choose **Apply amount**. Q also exposes the width and applicable segments for the active tool. Each cut is one Undo step and supports the optional new vertex group.

Use closed, consistently oriented surface fans with convex face corners. Open borders, loose edges, disconnected corner fans, flat/concave corners, cuts that overlap, or results that intersect nearby faces are rejected without changing the model; reduce Width or the selection when needed. Masks and hidden geometry remain protected. Unchanged face groups, UVs, seams and crease marks are retained. A bevel spanning different face groups is assigned neutral group 0; bevel-created faces have unmapped UVs, and removed crease edges are not transferred onto the rounded strip. Edited faces need unwrapping before texture painting.

![Rounded edge bevel](../images/bevel-edge.png)
![Rounded vertex bevel](../images/bevel-vertex.png)

## Construct from edges, points and face centers

Choose a component mode to reveal its construction tools. Measured tools support numeric amounts, pen previews, Escape to cancel, tap repeat and one Undo per completed edit.

| Mode | Tool | Controls and result |
| --- | --- | --- |
| Edge | Extrude edge | Drag up/down or set Distance. An open border extends into a quad strip. A surface edge creates a ridge with new side faces; hover near the desired adjacent face, or enable **Other adjacent side**, then press to lock that side. |
| Edge | Split edge | Drag along the edge to place a new vertex. **Position** runs from 0 to 1, starting at the circled endpoint nearest the initial press; insertion stays just inside the endpoints. |
| Edge | Collapse edge | Drag along the edge or choose **Marked end**, **Midpoint**, or **Other end**. This merges both endpoints at the chosen position. |
| Vertex | Split point | Set Radius or drag up/down to replace a vertex with a ring and center patch. **Double ring sides (4 to 8)** adds one corner inside each adjacent face. **Circularize ring**, **Triangulate center**, and **Crease ring** control the patch. |
| Vertex | Extrude point | Drag to add one vertex joined to the original by one edge. The new endpoint follows the cursor in the screen plane at the original vertex’s depth. Existing faces stay intact. Distance and tap-to-repeat reuse the last drag direction. |
| Face | Insert center point | Tap a face to insert its center and connect it to every corner with triangles. |
| Face | Split face | Tap to connect a new center to shared edge midpoints, producing quads inside each selected face. |

**Insert center point** and **Split face** act on a tap even when Tap to repeat is disabled. Both also offer **Apply to selection**. **Extrude point** keeps its new endpoints selected for the next extrusion or move. A snap join keeps its target selected; other construction tools clear the component selection after committing; hover or select the new geometry for the next operation. Their buttons can be added to custom menus, shelves and shortcuts, and their settings save in tool presets.

Point extrusion works on surface borders as well as interior vertices. It has no base radius or ring settings. Use **Select**, **Move**, **Delete vertices**, or the Z region tools on the new endpoint; each extrusion is one Undo/Redo step. Each new drag sets a fresh direction, including when extending a loose endpoint. Orbiting changes the drawing plane; perspective and camera roll are respected. Drag once before using Apply amount.

![Edge extrusion before release](../images/modeling-edge-construction-preview.png)

![One new vertex connected to the original by a single edge](../images/point-extrude-orthographic.png)

Loose edges save in `.clay` projects and OBJ line records. Surface-only operations such as remeshing, slicing and solidifying require those edges to be removed first. Other exchange formats currently require faces only. Use **Create face** to fill three or four selected vertices or the endpoints of selected edges, including a loose-edge outline. Edges that become part of the face are reused.

**Snap and join** is on by default for point and edge extrusion. Drag a point near a visible vertex on the active mesh, or an open edge near a compatible open edge. A gold marker shows **Join vertex** or **Join edge** before release. Release connects to the existing target without duplicating its vertices. Hold **Shift** at any time during the drag for free extrusion; releasing Shift restores snapping. Move away from the target to continue freely, or press Escape to cancel.

For **Extrude edge**, **Auto-weld nearby vertices** is on by default under **Snap and join**. Extrude one border edge, then pull the adjoining edge out to meet it. A green ring marks each endpoint that will reuse the neighbouring border vertex. Release to make a shared seam. Hold **Shift** to bypass both joining and welding, or turn off auto-weld to keep whole-edge joining only.

**Weld distance** starts at 12 px and accepts 1–40 px. Both screen distance and depth matter. A tip must meet an adjoining border on the active mesh, so unrelated vertices that line up in the view stay separate. A valid whole-edge join takes priority. Surface projection fits the tips before the weld check.

**Snap radius** controls how near the pointer must be for a gold join. Those joins use one source component and its exact symmetry copies. Hidden, obstructed, or protected targets are skipped. Edge joins require separate endpoints and a valid connecting face. Each join is one Undo/Redo step and clears the measured repeat to avoid replaying the connection. Numeric Apply and tap repeat remain ordinary extrusion.

![A point attracted to an existing vertex before release](../images/extrusion-snap-vertex-false.png)

![An open edge joining another open edge without a duplicate seam](../images/extrusion-snap-edge-false.png)

To make an eight-sided patch at a four-quad junction:

1. In the **Modeling** menu, choose **Vertex → Split point**, scroll to **Split point settings**, and enable **Double ring sides (4 to 8)**.
2. Enter **Radius** in model units, measured from the original vertex to the ring.
3. Press the vertex to preview that radius. Drag up to enlarge it or down to shrink it; the viewport shows the live amount. Release applies the patch; **Escape** cancels.
4. With **Tap to repeat** enabled, tap another compatible vertex to use the same radius and ring options. Switching tools and returning keeps the radius. Use a modeling preset to save the setup across sessions.

The ring has twice the original point's edge count, so a four-edge junction becomes eight-sided. Its center uses triangles. Radius must fit the neighborhood: oversized patches produce an error instead of silently changing size. Hidden faces and **Protect mask** still protect the surface, and each split is one Undo step.

![Eight-sided split preview with the radius and ring controls](../images/split-point-octagon-preview.png)

To turn a point into a tube base, use **Vertex → Split point**, then switch to **Face → Extrude** and drag the center patch outward. A three- or four-sided patch remains one selectable polygon unless Triangulate center is enabled; larger patches use center triangles, which can be selected together for region extrusion.

![A pair of vertices split into creased patches with matching symmetry](../images/modeling-point-split.png)

![The patches extruded into short tubes](../images/modeling-point-tube.png)

Point construction requires closed, visible vertex neighborhoods. Selected points must not share a face, and the radius must be less than half the shortest incident edge.

Surface-edge extrusion requires separate edge neighborhoods; open border chains can share endpoints. Interactive Collapse edge requires edges with separate endpoints; the **Topology → Collapse edges** command remains available for collapsing connected sets to their average position. Symmetry rejects conflicting endpoint or adjacent-side choices instead of applying only part of an edit.

New edge points propagate to neighboring faces to keep the surface connected without cracks. Polygons with more than four corners are represented by triangles; neighboring faces can therefore become triangulated.

Source masks, group weights, face labels and surviving creases are retained. Hidden faces and protected masks reject the complete operation. Component extrusion creates geometry but does not automatically fuse intersecting surfaces.

![A split face and the edges connecting to its neighbours](../images/modeling-face-split.png)

## Push through to make a tunnel

Turn a plain cube into a small architectural block with a square window. This is a useful first exercise: you get an opening with real interior walls.

1. Create a cube with **3 spans on each axis**, then convert it to a sculpting mesh.
2. In **Face → Extrude**, leave **Join matching faces** enabled.
3. Press the middle face of one side and drag downward until it reaches the opposing face.
4. Look for **Tunnel snapped**, then release. The two caps disappear and the boundaries join, leaving a through-hole.

Joining beside an existing hole removes the shared wall to make one wider opening. At an outside edge or corner, it removes the coincident side surface to leave an open notch, including side surfaces split by depth loops. The remaining walls reconnect to those loops; regular spacing stays in quads, while differing spacing may introduce triangles. Hidden adjoining faces must be shown before joining.

Tunnel joining currently works on one face at a time. Opposing faces must have matching, aligned boundaries and opposite normals; equal area alone is insufficient.

The drag snaps near the first matching face and stops there even if you overshoot. It rejects joins that collapse faces or create duplicate topology. This is a matching-face join, not a general intersection or Boolean tool; mismatched surfaces do not automatically cut each other.

A slight turn exposes the tunnel walls and the opening at the far end.

![A square through-hole with the inside walls visible](../images/modeling-tunnel.png)

![Adjacent cuts form one opening, and a boundary cut leaves an open notch without a bottom wall](../images/modeling-boundary-join.png)

The exterior depth loops remain connected to the newly exposed walls.

## Insert a loop cut

Choose **Edge → Loop cut**. Hover an edge to preview the cut across its quad strip. A tap inserts a centered cut; press, hold, and drag along the edge to slide the preview before releasing. The original edge stays targeted throughout the drag. Escape cancels.

![One centred cut previewed across the cube](../images/modeling-loop-preview.png)

Use **Loops** or the **− / +** buttons to choose 1–16 evenly spaced cuts. While holding a cut, scroll the wheel up/down to increase/decrease the count. Dragging moves the set together, stopping before the outer cuts reach an existing edge. Release commits the whole set as one Undo step.

![Three loop cuts moving together during a drag](../images/modeling-loop-drag.png)

The cuts share vertices across faces and preserve masks, group weights, and creases. It follows a closed quad ring or ends at an open boundary. Triangles, hidden faces, and self-crossing strips produce an explanation instead of a partial cut.

For loops around a hole or selected region, use the existing [support-loop controls](edges.md).
