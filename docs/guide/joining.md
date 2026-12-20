# Join or merge submodels

[All modeling tasks](modeling.md) · [Documentation home](../../README.md#documentation)

Save a separate copy first. Use a local join to connect surfaces. Use Merge down to collect parts into one submodel.

[Join meshes locally](#join-meshes-locally) · [Connect open ends across a gap](#connect-open-ends-across-a-gap) · [Fuse intersecting solids](#fuse-intersecting-solids) · [Remove enclosed geometry from a closed join](#remove-enclosed-geometry-from-a-closed-join) · [Attributes and supported sources](#attributes-and-supported-sources)

## Join meshes locally

Open **Mesh → Join meshes…**. Choose two visible sculpt meshes, or choose the same model twice to connect two of its holes. The result becomes a new active **Joined** submodel; Apply hides the sources and retains their original geometry and subdivision levels. Use Undo while the snapshot is retained, or reopen your copy.

### Connect open ends across a gap

1. Choose **Open ends**, then the first and second source models.
2. Select **First source** and click its highlighted rim, or choose its numbered hole from the list. Repeat for **Second source**. Hole labels refer to the selected sources, so other nearby holes are not automatically substituted.
3. Choose **Preview join**. Inspect the purple connector in shaded and wireframe views. Orbit to inspect obscured edges; the colored overlays also show through surfaces.
4. Adjust **Connector segments**, **Alignment offset**, or **Curvature**, then preview again. Choose **Apply join** to keep it, or **Cancel join** / **Escape** to discard it.

![Selected 8- and 12-vertex openings joined across a gap](../validation/local-fusion/02-open-ends-preview.png)

The connector shares the original rim vertices. If other holes remain open, the tool keeps every source polygon. Closing the last holes also runs the enclosed-shell cleanup described below. Unequal vertex counts use a mixture of triangles and quads; aligned spans use quads. Curvature bends only the new connector toward the adjoining surfaces. It does not smooth the sources. Segment count controls divisions along the gap; the combined spacing of both rims determines intermediate ring resolution. Alignment offset changes the circular correspondence by one vertex on the second rim.

After changing **Connector segments**, **Alignment offset** or **Curvature**, press **Preview join** again. The message beside the button lists the settings and patch triangle count for the current result. Turn off **Highlight patch and rims** to inspect the shaded surface, then turn on wireframe to check how the connector meets each rim. Apply commits the previewed mesh. UV seam marks stay on retained source edges. Mark any seam you want across the new connector after applying.

**Modeling → Topology → Bridge boundaries** remains available for the existing equal-count, active-mesh workflow and its symmetry copies.

### Fuse intersecting solids

Choose **Intersections** for two overlapping, closed, outward-facing solids. Preview removes crossing and buried source polygons, extends the cut by **Extra collar rings**, and connects the resulting rims. Purple highlights the newly constructed patch; **Show removed source faces** overlays the deleted source edges in red. Several separate intersections can join together when their rim partners are unambiguous.

![Local intersection patch with untouched source topology in wireframe](../validation/local-fusion/06-intersection-wire.png)

This is a polygon-boundary reconstruction: its outline follows the source tessellation. Increasing collar rings broadens the local cut; it does not guarantee a smoother result. All retained vertices, triangles and quads remain exact. Buried faces are removed even beyond the narrow patch. The tool rejects a connector that folds into another surface; try different collar rings, alignment or source overlap. Always inspect the silhouette before applying.

### Remove enclosed geometry from a closed join

When the result closes, the preview removes separate shells fully enclosed by its outer surface. This includes sealed cavity walls and loose parts trapped inside a new connector. The preview reports how many enclosed polygons it culled. **Show removed source faces** highlights their edges, and Apply commits the preview. A surface seen through a tunnel or behind another part stays on the model if it borders the outside. Masks and face visibility protections apply to the cleanup.

### Attributes and supported sources

Untouched masks, vertex materials, group weights, creases and compatible face-corner UVs survive. Separate source groups remain separate, with duplicate names renamed. New vertices interpolate materials and group weights from both rims; new faces have no polygroup and are unmapped in UVs. New edges are not creased. Unwrap the connector afterwards. You can join before unwrapping. Marked seams on surviving edges carry over from both sources. Mapped faces from both models need matching texture bindings in each channel, including faces using vertex colour alone. Unmapped faces can join a textured model. Restore or clear stale UV mappings before joining.

Convert parametric primitives and apply or remove Thickness before joining. Disable symmetry: this tool operates on the explicitly chosen pair. It uses each source's current stored mesh level and gives the joined result a fresh subdivision stack. Higher and lower levels remain on the hidden originals. Path bindings remain attached to those originals; the joined result is an independent sculpt mesh.

Masked or hidden geometry needed by the join must be exposed and unmasked first. Invalid borders, non-manifold surfaces, collapsed faces, crossed connectors, ambiguous intersections and resource-limit failures leave the scene unchanged. Intersection mode requires a crossing seam and outward-facing exterior shells. Tangencies, coincident faces and containment alone are unsupported. It does not route a connector around obstacles. At most 4,096 vertices per rim, 64 connector segments and 16 intersection pairs are supported, subject to the application's mesh and model limits.

## Merge down

Choose **Submodels → Merge down** to combine the active model with the next one in grouped order. The tooltip names the target.

The active model keeps its name/folder. Masks, groups, visibility, and quads survive. Hidden models contribute hidden faces; duplicate group names receive suffixes.

Merge bakes primitives and thickness modifier, uses current mesh levels, and resets the result's level/topology settings. Fill unfilled Circles first. It combines surfaces **without welding or boolean union**. Use an additive Boolean stack or voxel remeshing for fusion. Undo restores both models while the [history entry](sculpting.md#undo-and-redo) is retained.
