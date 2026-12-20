# Subdivide, relax and remesh

[All modeling tasks](modeling.md) · [Documentation home](../../README.md#documentation)

Save a copy before rebuilding a surface. Subdivide for more detail, relax to redistribute existing vertices or remesh for new connectivity.

[Mesh management](#mesh-management) · [Adjust the whole surface](#adjust-the-whole-surface) · [Relax stretched polygons](#relax-stretched-polygons) · [Add subdivision levels](#add-subdivision-levels) · [Remesh a whole surface](#remesh-a-whole-surface)

## Mesh management

Choose the method that fits your work:

| Method | Best for | Changes topology |
| --- | --- | --- |
| [Smooth subdivision](edges.md#control-subdivision-smoothness) | Rounding shapes while preserving creased edges | Adds a rounded editable level |
| Subdivision | Keeping several editable detail levels | Adds resolution to the whole surface |
| [Adaptive sculpt](sculpting.md#snake-brush-and-adaptive-sculpting) | Detail near the brush | Refines/simplifies locally |
| Dynamic mesh / voxel remesh | Redistributing geometry or fusing overlapping closed parts | Rebuilds the whole surface |

### Adjust the whole surface

Open **Mesh → Surface adjustments…** to edit the active submodel. Choose **Smooth** to soften bumps and round unmarked corners, or **Inflate** or **Deflate** to offset the surface along its normals. Enter the offset distance in model units. Short edges and face-quality limits can reduce the movement.

Choose **Preview**, then toggle **Show original** to compare from the same view. **Apply** records one Undo step. **Cancel** or **Escape** discards the preview.

### Relax stretched polygons

1. Mask the parts you want to keep fixed. Leave the area with stretched polygons unmasked; soft masks reduce movement gradually.
2. Open **Mesh → Surface adjustments…**, choose **Relax**, and adjust **Strength** and **Iterations**. The default is 30 iterations.
3. Set **Surface tolerance** in model units. Start small for fine detail; a larger value allows more redistribution and more surface deviation.
4. Choose **Preview relaxation**. Compare the wireframe, shaded surface, groove depth and silhouette; orbit and zoom while the preview is open.
5. Choose **Apply relaxation** for one Undo step, or **Cancel / Escape** to keep the original. Save the project to retain the result.

If the effect is subtle, increase iterations and strength first. Once the surface tolerance is reached, stronger settings cannot move those vertices further. Increase tolerance cautiously and preview again: this permits more shape deviation, so check the shaded surface as well as the wireframe.

Relaxation can tidy uneven spacing after an aggressive Inflate stroke. It preserves the inflated form and existing surface bumps; use Smooth/Polish when you also want to soften those bumps. Polygon count stays fixed, so relaxation redistributes crowded vertices rather than deleting them.

![Relaxation preview with strength, iterations, tolerance and measured deviation](../images/relaxation-controls-preview.png)

Relaxation moves existing vertices along a reference surface without changing polygon counts or connectivity. Boundaries, creases, corners sharper than 35°, hidden faces and fully masked vertices stay fixed. It works on the active submodel and subdivision level; other levels remain stored. Existing mesh and mask symmetry is followed, rather than adding mirrored copies.

Consecutive applications share the original reference until another edit, Undo, or reopening the project. This prevents each pass from treating its own small shape changes as a new target. The displayed deviation samples face centers and edge midpoints; it is not an exact bound at every point. Tight or crowded regions may remain unchanged. If the work limit is reached, reduce iterations or mask more of the model.

![Wireframe before relaxation](../images/relaxation-wire-before.png)

![Wireframe after relaxation from the same camera](../images/relaxation-wire-after.png)

*Spacing becomes more even while the recessed groove and outer form are retained.*

### Add subdivision levels

Choose **Mesh → Subdivision → Divide** from the highest level. Use **Lower / Higher** or the level slider to switch levels.

Leave **Smooth** off to add resolution without rounding, or turn it on and set **Smoothness** for a rounded editable level. Rounded levels keep continuous surface shading as you sculpt; marked creases and imported seams remain hard. These settings affect the next Divide only. Lower-level edits carry upward while retaining finer detail, and switching levels preserves the coarse cage without repeated-navigation drift. Masks, vertex paint and compatible UV/image assignments are retained. See [subdivision smoothness](edges.md#control-subdivision-smoothness).

**Delete lower** removes levels below the current one; **Delete higher** removes those above it. Save a copy first. Undo depends on the [history budget](sculpting.md#undo-and-redo). Projects store all levels; OBJ exports only the active one.

### Remesh a whole surface

Dynamic mesh rebuilds the whole surface. Use it to redistribute geometry or fuse overlapping closed parts; use [Adaptive sculpt](sculpting.md#add-detail-where-you-sculpt) for local changes near the brush.

**Before you start**, use [Keep reference copy](retopology.md#recover-detail-after-remeshing) if you want to project fine detail back later. Switching to Dynamic mesh discards the other subdivision levels. Remeshing clears masks and can lose details thinner than a voxel.

1. Show all faces and switch to **Dynamic mesh**.
2. Choose **Quads** or **Triangles** under **Remesh topology**. New models default to Quads; older projects retain triangle remeshing until you change it.
3. For Quads, choose a method from the table below.
4. Set **Resolution** to **16–96 voxels** along the model's longest bounding-box axis. A voxel is one cell in the grid used to rebuild the surface; higher resolution captures smaller details.
5. Choose **Remesh now**, then inspect the silhouette, small details and wireframe. If the result loses too much detail, undo the remesh or reopen your copy.

Remeshing happens only when requested. Finishing a sculpt stroke keeps the sculpted surface.

| Quad method | Use it for | What to expect |
| --- | --- | --- |
| **Fast quads** (default) | A quick rebuild fitted to your sculpt | Grid-based quads; grid junctions remain, and sharp or under-resolved areas may only partly fit the sculpt |
| **Optimized quads** | Improving connections and reducing crowded junctions | Takes longer, changes connectivity and may slightly change face count; small features can soften |

Older Surface nets, Relaxed quads and Voxel skin settings migrate to Fast quads. Loading a project does not alter its saved mesh.

Use moderate resolution first. Remeshing requires closed, consistently oriented surfaces and can fuse overlapping outward-facing shells. Separate volumes remain separate.

Quads are editable four-sided faces, visible in wireframe and Modeling face selection. Neither method provides guided retopology or animation-ready edge flow.

Fast quads always fits its result back to the pre-remesh sculpt. This fitting cannot recover detail that the grid resolution failed to capture.

Both quad methods require valid closed output. If the result has unresolved crossings or folded faces, SketchOtter reports an error and keeps the original model. Increase **Resolution** or explicitly choose **Triangles**; there is no automatic triangle fallback.

All remesh algorithms preserve supported vertex colours/materials and transfer vertex groups. Each quad face receives a single group assignment.

Optimized quads rebuilds and redistributes a coarse layout before refining and fitting it to the reconstructed surface. If that layout produces severely uneven quads, it tries a less aggressive layout and accepts it only when spacing improves and the same shape checks pass.

The method adapts [Practical Quad Mesh Simplification](https://vcg.isti.cnr.it/publication/2010/TPCPP10/). See the [modelling architecture](../architecture/modeling.md) for developer context.

Optimized quads checks each disconnected part separately and requires closed quad topology. Surface samples are checked in both directions against a **0.4-voxel** limit relative to its internal Surface nets reconstruction. **This is a sampled bound, not a guarantee at every point.**

If simplification, shape checks or the work limit prevent completion, the operation reports a failure and keeps the original model. Increase Resolution or select another algorithm.

Dynamic mesh and Adaptive sculpt save their topology choices independently. To refine a quad remesh locally, switch to **Adaptive sculpt → Quads**.

Enable **Adapt only unmasked areas** there to protect masked topology during local sculpting. **This does not make whole-surface remeshing local or preserve its masks.**

Mesh operations run in the background. Cancel keeps the original surface. Undo restores prior geometry and settings while the snapshot is retained. A failed remesh keeps the original model so you can adjust the settings and try again.
