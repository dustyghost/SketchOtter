# Export textures and exchange models

[All texture tasks](textures.md) · [Documentation home](../../README.md#documentation)

For a set of maps, start with Export. For a scene with linked textures, choose OpenUSD or FBX. Keep the editable `.clay` project.

1. Open **Textures → Export model textures…**.
2. Choose the maps and check each source. Select a renderer preset only if you need its packing and conversion rules.
3. Review **Files to export**. Choose a parent folder and a new folder name, then **Export selected maps**. Check for `textures.json`.

![Export file plan showing the source for each map and the final export button](../qa/evidence/texture-workflow-batch/ui/bundle-file-plan-700x555.png)

*Check which files come from assigned images, library images or the current bake before exporting.*

[Reuse a texture-set export recipe](#reuse-a-texture-set-export-recipe) · [Export to Maya, Cinema 4D and other DCCs](#export-to-maya-cinema-4d-and-other-dccs)

## Reuse a texture-set export recipe

Choose assigned paint images, a current reviewed bake, or explicit saved library images. A library thumbnail alone does not select an export source. You can include base colour, roughness, metallic, emission, opacity, normal, displacement, AO, curvature and thickness when available.

The existing per-project image budget accommodates three 4K images or all five paint maps at 2K; saved library images share that budget. Separate maps keep their source dimensions. **Capture current material surface** combines vertex material and paint coverage at **Surface / renderer capture size**. Renderer presets also capture those material values at that size; baked maps keep their own resolution. Export creates copies and leaves project sources unchanged.

**Automatic** format uses PNG16 for integer sources and EXR32 for float sources. **Use EXR** repairs an incompatible float/PNG choice without changing the source. **PNG16 copy** is an explicit conversion restricted to 0–1 values, so signed or HDR data cannot be silently clipped. Curvature, thickness and displacement can instead use an explicit black/white range to create a normalized mask copy; the manifest records that intentional clipping.

Choose a **Renderer preset** for Blender, glTF, Unreal, Unity URP Lit or specular/glossiness compatibility. Review the shown import instructions and files. glTF/Unreal pack AO, roughness and metallic into R/G/B. Unity places metallic in R and smoothness in alpha, with a separate occlusion map in G. Normal green is inverted only in export copies when required by the destination. Packed data and normal/height maps are **Non-Color**; colour PNGs use sRGB and colour EXRs use linear values.

Under **Advanced output settings**, retain separate scalar maps, set packed output size, add custom RGBA packs and preserve earlier custom recipe outputs. Packed channels sample numeric values independently of alpha. Resampling averages source footprints when shrinking and interpolates when enlarging. The filename pattern accepts `{model}` and `{map}`; Preferences retain the recipe.

Existing folders are preserved. A completed set contains `textures.json`, recording source provenance, formats, dimensions and conversions. Cancellation removes the incomplete set. To retain the full reviewed bake, enable **Include current bake reference geometry and validity package**; `detail/bake.json` then describes the additional geometry, validity and displacement interpretation.

## Export to Maya, Cinema 4D and other DCCs

Use **Project → Export → OpenUSD…** for an ASCII `.usda` stage, or **Project → Export → FBX…** for binary FBX. OpenUSD export is built in. FBX requires Blender 4.0 or newer on PATH. Both export the **active model at its current subdivision level**, with triangle topology, split normals, face-corner UVs and base metallic/roughness materials. Positions are Y-up; one SketchOtter unit is exported as one metre. Check scene scale on import. Maya needs its USD plug-in enabled for OpenUSD.

Keep the model beside its generated **`clay-assets-…` folder** when moving or sharing it. Texture references are relative. Every export creates a fresh folder so re-exporting cannot overwrite older texture assets. Old folders can be removed after checking that no model references them. Export cancellation leaves the existing model untouched. A filesystem failure during final publication may leave an unused companion folder.

Preview textures combine vertex values with image paint according to its coverage. A separate opacity channel controls transparency. Existing images keep their dimensions, including 4K; integer previews use 16-bit PNG and float previews use full 32-bit EXR without clipping HDR or negative samples. Channels without images are baked from base vertex paint at 1024². The `source_…` images retain the original paint coverage and precision. Colour PNG previews use sRGB, colour EXRs use linear Rec.709, and roughness/metallic are linear data. Importer colour management may need adjustment.

Arrange islands inside 0–1 before export. Overlapping islands share the same preview pixels; where their underlying vertex materials differ, the last face rasterized wins. Removed UV mappings keep their geometry, receive zero UV coordinates and use the untextured base material. OpenUSD uses vertex primvars for that material; FBX retains vertex colours and uses averaged base material values for untextured faces. Some FBX importers require reconnecting the supplied roughness and metallic maps.

The companion `clay_metadata.json` retains original UV corners, painted UV masks, seam pairs, removed-mapping flags and material definitions. USD also exposes masks and mapped flags as primvars; FBX points to the metadata through a custom object property. Other DCCs do **not** automatically turn this metadata into editing locks or seam tools. OpenUSD exports emission and opacity. Its opacity threshold is 0.5 for **Cutout** and 0 for **Transparent**. Layered BSDFs, subsurface and scene lighting are not fully translated by these base PBR exporters. Save **`.clay` as the editing master**; use the Blender export for editable layered material definitions. Native Maya/Cinema 4D import behavior should be checked in the versions used by your production.
