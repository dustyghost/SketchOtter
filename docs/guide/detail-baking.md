# Bake and review geometric detail

[Documentation home](../../README.md#documentation) · [UV layout](textures.md)

**Textures → Bake maps…** captures a detailed source onto the
active UV-mapped target. Normal and bump change shading; displacement moves an
explicit reference surface and can change its silhouette. Baking and export
preserve both models, authored textures and Undo history.

- [Prepare the two surfaces](#prepare-source-and-target)
- [Inspect the result](#inspect-the-candidate)
- [Export maps](#export-and-reuse) or [keep them in the project](#keep-a-bake-in-the-project)
- [Add ambient occlusion](#optional-ambient-occlusion) or [geometry masks](#ao-and-geometry-masks)

## Try one ridge before baking a whole sculpt

Follow the setup below with one broad ridge on a sphere. Keep a detailed reference, then simplify the receiving sphere until the ridge is softer but still recognisable. Start at 256 pixels. Leave AO off for this first comparison.

![Bake maps panel with the missing UV warning, source chooser and disabled preview](../qa/evidence/textures-workspace/workspace-bake-700x555.png)

*If preview is disabled here, open UV layout, map a visible face and select a detailed source.*

After baking, inspect **Coverage** at the crest and on both sides. If the ridge projects beyond the receiving surface and the crest is red, increase **Outward** a little and rebake. For a missed depression, try **Inward**. If a nearby fold starts contributing, back off and inspect the cage. Compare the shading with the detailed reference before increasing resolution.

## Prepare source and target

1. Sculpt broad ridges and grooves on a **New sphere**.
2. In Mesh management, expand **Detail projection** and choose **Keep reference
   copy** to retain the detailed surface as a reference submodel.
3. Remesh or simplify the active target. Leave the reference unchanged. You can
   instead use a different stored subdivision level as the detailed source.
4. In **UV layout**, use **Automatic unwrap** or authored seams. Baking uses the
   current layout without repacking. Use one 0–1 tile with nondegenerate UVs.
5. Open **Textures → Bake maps…**, check the receiving target name/level, and choose
   **Detailed source** explicitly. Source topology may differ from the target.

Set **Inward** and **Outward** distances in model units. Start with a 256-pixel
map and modest bounds; increasing bounds can introduce ambiguous intersections
with nearby sheets. Either distance may be zero, but not both. Choose normal Y
orientation and seam padding, then **Bake detail preview**.

**Quality and displacement output** contains smoothed/geometric source normals,
one or four subpixel samples, scalar precision, integer encoding and reference
refinement. Smoothed source normals respect hard edges. Four-sample capture
averages covered valid samples, conservatively rejects any failed covered
sample, and never averages unrelated UV charts. Numeric settings are saved in
preferences. Source/cage selections are session-specific and reset on New/Open.

### Optional custom cage

Choose a separate submodel under **Projection cage**. Make it from a copy of the
current target, retain exactly its vertex order and triangles, and move its
vertices outward to enclose the source. Remeshing or changing topology makes it
incompatible. Inward vertices, collapsed directions and reversed/folded cage
triangles are rejected. The cage replaces the uniform outward bound; **Inward**
still controls the inward search. Height records the ray hit's signed component
along the welded reference normal, so lateral cage movement is not vector
displacement. **Show bounds / cage wire** in 3D displays cyan outward/cage lines
and orange inward lines.

## Inspect the candidate

- **Normal image** shows linear RGB encoded tangent normals. Neutral is
  approximately `(0.5, 0.5, 1)`.
- **Coverage** shows green valid, red missed, orange opposing, magenta ambiguous,
  yellow overlapping UVs, cyan invalid directions, and dark uncovered texels.
  Distinct intersections are rejected instead of choosing a nearby sheet.
- **Signed height** shows negative relief in blue and positive relief in orange.
- **Target lighting** / **Baked lighting** compare UV-space shading from the
  decoded map. **Light angle** moves their light.

Padding extends normal RGB and height into uncovered texels only. It does not
turn failed or uncovered samples into valid hits. Click an image pixel to show
its status and locate its target reference point in 3D. Overlapping UVs offer
**Next target location** for up to 32 distinct surface locations.

### Compare in 3D

**Compare in 3D…** shows source, unchanged target and selected reconstruction
under the same camera, light, neutral material, scale and framing. Drag to orbit,
right/middle drag to pan, and wheel to zoom. **Comparison light** and **Reset
comparison view** affect this review without changing the project camera.

Choose the effect that matches the map you want to check.

| Effect | What to look for |
| --- | --- |
| **Normal — shading detail** | Surface detail under changing light. The preview decodes the 16-bit tangent normal image with split normals and MikkTSpace tangents. |
| **Height — bump shading** | Relief from gradients in the quantized height image. The silhouette stays fixed. |
| **Displacement — changes geometry** | A changing silhouette. Adjust **Preview amount** to scale how far the quantized height moves the refined reference along interpolated, welded, angle-weighted vertex normals. |

Displacement uses linear refinement of the current triangles, not a subdivision
limit surface. The selected edge refinement is reduced if needed to stay below
500,000 reference triangles. Folded/reversed triangles or triangles without
valid sampling support retain their original positions and are diagnostic.
Inspect seams, thin walls, misses and grazing silhouettes while orbiting.
Coverage remains available on the reconstructed target.

Changing geometry, target, source, cage or output settings discards the
candidate. Use **Cancel operation** to stop a running bake or **Discard bake**
to remove a completed preview. Switching workspace tabs keeps the preview. Normal/tangent generation and image
compression finish their current bounded stage before observing cancellation.

## Export and reuse

1. Choose **Continue to Export…** and select the maps you want.
2. If you need the reference meshes or full-resolution validity image, open
   **Advanced output settings** and enable **Include current bake reference geometry and validity package**.
3. Choose a new destination folder and select **Export selected maps**.
   Existing directories are never overwritten.
4. Check for `textures.json` in the exported folder. If you requested the
   reference package, also check for `detail/bake.json`.

The optional `detail/` folder contains:

- `normal.png`: linear RGB UNORM16, with alpha 65535 only for valid samples.
  Padding copies RGB while keeping alpha zero. Ignore alpha for normal shading;
  use the validity image to inspect capture quality.
- `validity.png`: lossless status codes documented in `bake.json`.
- `target.obj`: exact target triangles, UVs and explicit split shading normals.
- `displacement.exr`: actual 16-bit half or 32-bit float channels, signed distances
  in model units, zero neutral, scale one. RGB channels contain identical values.
  Alternatively `height.png` is a 16-bit normalized integer scalar image.
- `reference.obj` and `displaced-preview.obj`: the exact refined linear
  reference and its quantized reconstruction. Their explicit normals describe
  the displacement directions. Invalid triangles are grouped and kept original.
- Optional `cage.obj`, and `bake.json`, the completion marker written last.

Load images as **Non-Color/data**, with sRGB decoding disabled. For integer
height, `distance = (sample - midlevel) * scale`; the UI's **Neutral** is midlevel
and **Model-unit range** is scale. Values outside that representable range are
rejected rather than clipped. Half-float overflow is also rejected. The manifest
records precision, signed range, quantization error, refinement and conventions.

For tangent normals, import `target.obj` with its explicit normals, preserve
triangulation and generate MikkTSpace tangents. Use OpenGL (+Y) for Blender's
Tangent Space Normal Map node; DirectX needs green-channel inversion. For
geometric displacement, use `reference.obj` and its explicit direction normals,
with the declared height units/encoding. Do not silently substitute Catmull–Clark
or another reference surface. Normal, bump and displacement each encode the
full detail: combining their full strengths doubles detail; the normal image
is not a residual after displacement.

Export freezes the candidate. Later scene edits cannot change files in flight.
Failed/cancelled export removes its newly created incomplete files.

## Limits and validation

Export resolution goes up to 4096², with a 100,000-triangle target limit.
The image displays sample at most 1024², so inspect the full-resolution
`validity.png` for small failures. For 4K, start with **Antialiasing → 1 sample**
under **Quality and displacement output**.

- If capture exceeds the shared 250-million query-work budget, use fewer
  samples, tighten the projection bounds around the detail, or lower the
  resolution.
- If the working-memory estimate exceeds 768 MiB, lower the resolution, use a
  lighter source, or choose **Geometric source faces** under
  **Source normals**.

The 3D review supports up to 1,000,000 source triangles and 3072×1536 offscreen
pixels. If capture succeeds, you can still export the bake when the source
exceeds the 3D review limit. Scalar displacement cannot represent overhangs or
lateral detail.

For a quick artist check, capture a broad bump and fine grooves from either a
reference submodel or a higher stored level. Orbit the 3D comparison at a grazing
angle: Normal and Bump should preserve the target outline; Displacement should
change it. Check coverage and a seam before exporting. Compare with the
[measured Blender and GPU checks](../validation/complete-bake-2026-12-02/README.md)
and [native 2K/4K fixture](../validation/detail-bake-4k-2026-12-05/README.md).
Those fixtures establish encoding and bounded capture, not a guarantee for
every production asset. For optional AO, see below. Reusable export recipes are
described in the
[Texture library guide](texture-export.md#reuse-a-texture-set-export-recipe).

## Optional ambient occlusion

In **Bake maps**, enable **Include ambient occlusion (AO)** when you want nearby geometry to darken indirect lighting. Start with AO at 256². AO has an independent resolution up to 1024², so it can accompany 2K/4K normal and displacement. Set the maximum ray distance in model units. A distance smaller than a gap leaves it unoccluded. More rays reduce sampling variation but cost more; use 16 for checks and try 32 or 64 for the final map. At high resolutions or on dense geometry, the job can hit its work budget; reduce distance, samples or resolution, or exclude nearby meshes.

With **Include other visible models** off, only the detailed source casts occlusion, even if it is a hidden reference copy. Turn it on for nearby visible editable meshes. The receiving target, projection cage, hidden faces and hidden unrelated models are excluded. Unapplied instances are not occluders. Finish or remove any Thickness preview on an included model before baking.

Use **AO grayscale** to inspect visibility independently of lighting. White is open, black is fully occluded, and invalid samples keep their coverage colours. **AO shaded** shows how the map affects the indirect contribution under a simple preview light. Its strength slider changes only the preview. Neither the bake nor the review edits your base-colour image.

Select AO in the unified Export checklist to write it at its own resolution. It is linear grayscale UNORM16 in the same top-left image convention and UV layout as normal and height. Uncovered and invalid texels are neutral white except in padded uncovered areas. Load it as **Non-Color**, and use it as a multiplier on indirect light rather than base colour or a directional shadow. The optional full reference package also includes `ambient-occlusion.png` and validity information under `detail/`. Its manifest records ray distance, count, exclusion rules and map interpretation.

## Keep a bake in the project

Use **Add baked maps to library** to keep selected normal, displacement, AO, curvature and thickness images without exporting a package first. Saved maps appear in **Project image library**, survive project save/reopen, and can be inspected or exported individually with their interpretation settings. The entire saved batch is one Undo step. See [Keep baked maps as project images](image-library.md#keep-baked-maps-as-project-images).

### AO and geometry masks

Under **AO resolution**, choose the matching option to use the bake size up to 1024². A lower AO resolution reduces ray work. The library and exported AO file retain that actual resolution.

**Curvature mask** stores signed cotangent mean curvature of the detailed source, interpolated onto target UVs. With outward winding, convex regions are positive; values use inverse model units. **Thickness mask** stores the nearest exit distance along the inward geometric source normal, in model units. Thickness requires a closed source with two incident triangles per indexed edge; open or non-manifold input is refused. It is a local ray measurement rather than a global minimum thickness or a guarantee for intersecting shells. Transparent pixels mark unavailable measurements.

Choose **Mask resolution** from 64, 128, 256, 512 or 1024 pixels per side. The source can have up to 500,000 vertices and 500,000 triangles. EXR files preserve the measured values. The preview adjusts contrast only for inspection. Selected masks can be kept in the project library with the rest of the bake.
