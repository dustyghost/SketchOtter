# Review and export a normal-map candidate

[Documentation home](../../README.md) · [UV layout](textures.md)

**Bake details…** in **Mesh management** captures geometric normals from a detailed
source onto the active, UV-mapped target. Search for **Bake details** to find the
Mesh management controls. It changes shading only; it does not displace geometry
or change the silhouette. This is a candidate review/export workflow, separate
from ordinary colour painting. Neither input nor existing textures is replaced.

## Set up a pair

1. Start with **New sphere** and sculpt a few broad ridges and grooves.
2. In Mesh management, expand **Detail projection** and choose **Keep reference
   copy**. This saves the detailed surface as a hidden reference submodel.
3. Remesh or simplify the active target using the existing mesh tools. Leave the
   reference unchanged. Alternatively, choose another stored subdivision level
   as the source in the bake window; it must differ from the active target level.
4. Open **UV layout** and choose **Automatic unwrap**, or use authored seams.
   Baking uses the current authored UV layout and never repacks it. The first
   review supports one 0–1 tile and rejects degenerate or out-of-tile UVs.
5. Return to Mesh management and open **Bake details…**. Check the target name
   and level, then explicitly select the **Detailed source**.

## Inspect a candidate

Choose independent **Inward** and **Outward** projection distances in model units,
resolution, **OpenGL (+Y)** or **DirectX (−Y)** orientation, and padding in pixels.
Choose **Bake normal preview**. Start at 256 pixels and increase bounds only as
needed. Distance zero on one side is allowed; both distances cannot be zero.

- **Normal image** shows linear RGB encoded normals. Neutral is approximately
  `(0.5, 0.5, 1)`. Padding extends RGB into uncovered pixels only.
- **Coverage** shows green valid, red missed, orange opposing, magenta ambiguous,
  yellow overlapping UVs, cyan invalid directions and dark uncovered pixels.
  Multiple distinct intersections are rejected rather than silently selecting a
  sheet. Padding never turns these failed samples into valid ones.
- **Target lighting** and **Baked lighting** compare target normals with normals
  reconstructed from the quantized map at the same UV sample centres. Move
  **Light angle** to inspect changes. These are UV-space lighting diagnostics;
  they do not establish correct 3D seams, silhouette, or renderer compatibility.

### Compare the actual surfaces in 3D

Choose **Compare in 3D…** after baking. The separate window shows the detailed
source, unmodified target, and target with the decoded normal image under the
same orthographic camera, light and neutral material. All three use the same
position, scale and framing; models are not individually fitted or moved.

Drag to orbit all views together, right/middle drag to pan, and use the wheel to
zoom. **Comparison light** moves the shared light. **Reset comparison view**
restores the review camera without changing the project's camera. The source
uses the geometric face normals captured by this baker. The baked target uses
its original positions and split normals, per-corner MikkTSpace tangents, and
bilinear sampling of the actual 16-bit image. Its silhouette must remain the
same as the unmodified target: normal maps cannot restore geometric relief.

Failed projection samples remain coloured on the baked surface. Padded RGB can
support lighting at island borders, but **Show coverage on target** still shows
those texels as uncovered. Padding never becomes a valid hit. Hidden faces are
excluded, and unmapped target faces remain diagnostic rather than silently
receiving a normal. Inspect seams while orbiting and moving the light; the
UV-space views remain available in the original bake window.

Closing the comparison keeps the candidate for export. Discarding the bake,
closing the bake window, or changing its scene/options closes the comparison
and releases its snapshots. 3D comparison supports sources up to 1,000,000
triangles; larger sources can still produce an export candidate, with the
3D-review limit reported explicitly. Offscreen review buffers are capped at
3072×1536 pixels.

Changing geometry, the active target, source selection or bake settings discards
the candidate. **Cancel operation**, Escape, the window close button, or
**Discard and close** preserves the original project. Read-only baking and
export do not add an Undo step. Existing sculpt edits retain their normal history.

## Export and receiving application

Enter a **new directory** and choose **Export normal candidate…**. An existing
directory is never overwritten. A completed export contains:

- `normal.png`: linear RGB 16-bit normalized integers, with alpha 65535 only for
  valid samples. Padding copies RGB but leaves alpha zero. Ignore alpha when
  using the RGB normal map for shading; consult the validity image separately.
- `validity.png`: lossless status codes, listed in `bake.json`.
- `target.obj`: exact target triangles, per-corner UVs and split shading normals.
- `bake.json`: completion marker written last, source description, projection
  units/bounds, MikkTSpace basis, normal orientation, sampling and coverage report.

Use the exported OBJ as the receiving mesh. Preserve its triangulation and import
its explicit normals without recalculation. Generate MikkTSpace tangents from
those normals and UVs. Load the normal image as **Non-Color/data**, without sRGB
decoding, and use the declared Y orientation. For Blender's Tangent Space Normal
Map node, use OpenGL (+Y); a DirectX map needs its green channel inverted first.
Do not subdivide or retriangulate this reference. Increasing texture resolution
cannot recover source shape the projection did not hit.

A failed/cancelled export removes its newly created incomplete files; previous
export directories remain unchanged. Export runs on a frozen candidate, so later
scene edits cannot alter the files being written.

## Current limits

Review is bounded to 1024² output and 100,000 target triangles. Projection samples
once at each pixel centre, with no antialiasing or custom cage. Source normals
are geometric face normals, not smoothed source normals. MikkTSpace generation
has no cancellation callback and completes its bounded stage before cancellation
is observed. Image compression and file flushing also complete their current
stage before cancellation. Artist acceptance and independent-renderer checks with seamed, curved organic
assets and hard-surface props are still required. The current planar Blender
check, when run, only validates an analytic orientation/handedness fixture.

Displacement/bump output, float EXR, subdivision-limit reference evaluation,
problem picking, custom cages and saved bake settings
are not delivered by this slice. Issue #13 remains In progress.
