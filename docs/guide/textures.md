# UVs, texture painting and external paint apps

[Documentation home](../../README.md#documentation) · [Vertex materials](materials.md)

UVs lay out a model's surface on a flat image so you can paint details independently of mesh density. Start with one of these tasks:

- [Unwrap and arrange the surface](#unwrap-and-edit-uvs)
- [Paint on an image](#paint-an-image)
- [Capture existing vertex colour](#capture-vertex-colour)
- [Edit in an external paint app](#edit-in-an-external-paint-app)
- [Export to another 3D application](#export-to-maya-cinema-4d-and-other-dccs)

Open **Textures → Open texture library** to manage images independently of Paint. Open **UV layout** for mapping. Convert a parametric primitive to a sculpt mesh before editing UVs. The window has **UV layout** and **Texture library** tabs, with scrolling for small windows.

Choose **Expand editor** for a full-window workspace, with the canvas on the left and a scrollable control sidebar on the right. The image stays square and fits the available space; switching tools or scrolling the sidebar does not shrink it. **Restore window** returns to the floating editor, and **Close editor** returns to modelling.

## Unwrap and edit UVs

Unwrapping divides the surface into flat patches, called islands, and places them in the image. **Automatic unwrap** chooses these patches from the face directions and keeps the sculpt vertices joined together.

To choose the seams yourself, try this on a cylinder:

1. Select both cap rims and one vertical side edge in Modeling.
2. Choose **Mark UV seams** in the Modeling toolset, or **Mark selected edges** in the UV editor. Marked seams appear violet in wireframe.
3. Choose **Unwrap marked seams**. The cylinder should have one side island and two cap islands.
4. Inspect the result with the checks below. **Clear UV seams** in Modeling removes seams from selected edges.

Closed patches need a seam so they can unfold. A failed or cancelled unwrap keeps the original surface and UVs; use the toolbar's mesh-operation Cancel control to stop a running unwrap.

To refine your selection first, Modeling’s Select tool offers **Paint away selection** with an adjustable brush radius. It removes visible selected faces, edges or points under the brush; Escape cancels that stroke.

Turn on **3D checker** to judge the result on the model. **UV stretch** colours the 2D edges from green towards red as distortion increases. The editor reports degenerate triangles, overlapping triangle pairs and coordinates outside the image. On very dense layouts the overlap check reports when it reaches its work limit; this is not a guarantee of no overlaps.

To move, rotate or scale an island:

1. Click it to select it in both 2D and 3D. Shift-click adds islands; **From 3D selection** selects islands containing your selected Modeling faces.
2. Choose **Move**, **Rotate** or **Scale**, then drag the centre handle, rotation ring or square scale handle.
3. Release to apply one Undo step and update the 3D view, or press Escape to cancel. For exact values, enter U/V movement, rotation in degrees or a positive scale, then choose **Apply transform**.

To pack islands into the image, set the padding as a fraction of image width, then choose an arrangement:

| Action | Result |
| --- | --- |
| **Auto arrange all** | Straightens angled islands and packs movable islands into the 0–1 image area |
| **Arrange selected** | Arranges selected islands around the others, leaving unselected islands exactly where they are |

Masked islands stay fixed in either mode. Movable islands receive one shared scale so their relative image detail stays consistent. Packing tries tighter rectangular bounds, quarter-turn rotations and two packing orders; irregular shapes can still leave unused space.

UV operations support Undo/Redo. **Moving or packing UVs changes where existing image pixels appear; it does not repaint or reproject the image.**

**Paint mask** brushes protection onto UV points; **Erase mask** removes it and Alt reverses either brush. Purple shows the protected area. The inner brush radius fully pins points; the outer falloff reduces their movement. Masks are stored per UV corner, so a coarse mesh offers fewer points to paint. Fully masked points stay fixed during transforms; packing keeps an entire island fixed if any of its points are masked, placing other islands around it. **Clear UV mask** removes the protection. Unwrapping asks you to clear masks first so it cannot silently move pinned points.

![Expanded UV editor with transform handles and painted protection](../images/uv-island-controls.png)

**Remove islands** removes the selected UV mappings while retaining the 3D mesh and images. Unmapped faces display their vertex material and do not paint into the texture. Masked islands must be unmasked first. Undo restores removed mappings, or unwrap again to generate a fresh layout. Masks and removed mappings are saved in `.clay` projects.

Position-only sculpting and transforms retain UVs. Extraction/deletion preserve retained face corners. Topology edits that cannot transfer UVs leave the old mapping inactive; Undo restores it, or unwrap the new surface. Subdivision inherits compatible UV layouts and assigned images. You can unwrap a lower level and capture paint at a detailed level using that layout. Separately unwrapped levels retain independent mappings. Do not enable adaptive topology or remesh after texturing unless you intend to unwrap again. Old seam indices are discarded when unwrapping changed topology.

OBJ import/export retains face-corner UVs without splitting sculpt vertices. Consistent quads stay quads on export. Faces with missing UV corners are treated as unmapped and stay unmapped when exported. UV masks are a native `.clay` feature; OBJ carries mapping and seams through its face corners. OBJ does not import material libraries or image assignments. Save the editable project as `.clay` and export images separately as PNG or EXR.

## Export to Maya, Cinema 4D and other DCCs

Use **Project → Export → OpenUSD…** for an ASCII `.usda` stage, or **Project → Export → FBX…** for binary FBX. OpenUSD export is built in. FBX requires Blender 4.0 or newer on PATH. Both export the **active model at its current subdivision level**, with triangle topology, split normals, face-corner UVs and base metallic/roughness materials. Positions are Y-up; one SketchOtter unit is exported as one metre. Check scene scale on import. Maya needs its USD plug-in enabled for OpenUSD.

Keep the model beside its generated **`clay-assets-…` folder** when moving or sharing it. Texture references are relative. Every export creates a fresh folder so re-exporting cannot overwrite older texture assets. Old folders can be removed after checking that no model references them. Export cancellation leaves the existing model untouched. A filesystem failure during final publication may leave an unused companion folder.

Preview textures combine base vertex paint with image coverage, keeping the mesh opaque. Existing images keep their dimensions, including 4K; integer previews use 16-bit PNG and float previews use full 32-bit EXR without clipping HDR or negative samples. Channels without images are baked from base vertex paint at 1024². The `source_…` images retain the original paint coverage and precision. Colour PNG previews use sRGB, colour EXRs use linear Rec.709, and roughness/metallic are linear data. Importer colour management may need adjustment.

Arrange islands inside 0–1 before export. Overlapping islands share the same preview pixels; where their underlying vertex materials differ, the last face rasterized wins. Removed UV mappings keep their geometry, receive zero UV coordinates and use the untextured base material. OpenUSD uses vertex primvars for that material; FBX retains vertex colours and uses averaged base material values for untextured faces. Some FBX importers require reconnecting the supplied roughness and metallic maps.

The companion `clay_metadata.json` retains original UV corners, painted UV masks, seam pairs, removed-mapping flags and material definitions. USD also exposes masks and mapped flags as primvars; FBX points to the metadata through a custom object property. Other DCCs do **not** automatically turn this metadata into editing locks or seam tools. OpenUSD also exports emission and fixed-threshold opacity; native importer behavior still needs checking. Layered BSDFs, subsurface and scene lighting are not fully translated by these base PBR exporters. Save **`.clay` as the editing master**; use the Blender export for editable layered material definitions. Native Maya/Cinema 4D import behavior should be checked in the versions used by your production.

## Paint an image

The **Texture library** can author **Base colour**, **Roughness**, **Metallic**, **Emission** and **Opacity** independently. An image varies that one property across UVs; **Materials** changes the model's underlying material. **Paint → Target → Vertices** edits vertex values instead.

For roughness or metallic, start in **Texture library → Active model image workflow** and choose the property. **Create from model surface** can start from existing vertex values, a transparent image, or a solid brush value. **Create & paint on model** makes that image the current Paint target. **Capture vertex roughness** or **Capture vertex metallic** copies only that property into its image; an assigned image is replaced only after confirmation. Undo restores the prior image. Shared-image edits affect every model using that image; **Make independent** first to paint only one model.

Use **Paint → Inspect → Lit material** and **View → Lighting → Reset studio lighting** for a controlled comparison. Start with a curved model, paint roughness near **0** on one side and **1** on the other, then orbit or drag the Key light until its highlight crosses both regions. For metalness, use a coloured material and compare values **0** and **1** under that light. **Roughness (grayscale)** and **Metallic (grayscale)** inspect the scalar value directly; **Unlit colour** intentionally shows neither effect. Lighting and inspection do not change images. Export scalar PNG or EXR as **Non-Color** data in other renderers.

To start painting:

1. Open **Create / import image**. Name a colour image, choose dimensions, then **Create library image** or **Import PNG / JPEG / EXR…**. This adds an unassigned image without changing a model; UVs are not required yet. New images use the chosen Paint input preset’s colour, or a transparent background. Advanced precision is under **Precision and encoding**.
2. Select its thumbnail. **Selected image**, **Assigned image**, **Assignment model** and **Paint destination** distinguish the asset you are inspecting from the image currently used on the model.
3. If prompted, choose **Generate UVs for this model**. Then **Assign selected to model**. Replacing this model’s assignment keeps its previous image in the library and leaves other models’ assignments intact.
4. Choose **Paint assigned image**. The editor closes and activates the Paint preset configured through Materials/Colours. Choose **Primary** in Tool controls or the Colours menu and paint on the 3D surface. **Swap colours** exchanges Primary with the editable Secondary colour.
5. Reopen the library to **Inspect selected image** or **Export selected image**. PNG exports integer colour; EXR preserves float/HDR values. The separate **Assigned image / UV preview** displays the active model’s mapping.

Browsing thumbnails never changes an assignment or paint destination. Drag **Drag to resize images** to resize the browsing area. Switching models selects that model’s assigned image; the destination text updates with it. An unavailable image target falls back to vertices.

| Library action | Effect |
| --- | --- |
| Rename image | Renames this identity in every use; pixels and assignments stay intact |
| Duplicate image | Creates an unassigned independent copy with the same precision and pixels; disconnects external working files |
| Assign selected to model | Changes only this model’s image use; retains the previous asset |
| Unassign selected image | Removes this model’s use, retaining pixels in the library |
| Replace image pixels… | Shows shared uses before choosing a file; replaces all uses of that identity and clears its old working-file link; float images require an EXR replacement |
| Delete unused image… | Requires all model uses to be unassigned and explicit confirmation; Undo restores the pixels |

All these project edits support Undo/Redo and save/reopen. Unassigned images count towards the project pixel and history budgets. The library retains up to 256 unused or explicitly imported images.

To start from existing vertex paint instead, use **Active model image workflow → Create from model surface → Create & paint on model** when the model has no image assigned. It defaults to capturing existing surface/vertex colour; transparent and solid starting images remain available. **Capture colour to texture** updates an existing assignment with confirmation. Collapse **Project image library** to give these controls more room.

The Paint **Target** selector names the receiving image, or **Vertices**. **Paint vertices** returns to vertex painting. **Set up texture painting…** opens the texture library even when UVs are missing, with a direct action to generate them. The image canvas is a preview; paint strokes are made on the model.

Choose an application mode for continuous colour build-up:

| Mode | Result | Extra controls |
| --- | --- | --- |
| **Application → Airbrush** | Smooth colour build-up while the pen is held down | **Flow** sets build-up speed |
| **Spray dots** | Scattered droplets that accumulate even while stationary | **Flow**, **Dot density** and **Dot size** (percentage of brush radius) |

Radius sets the overall footprint. Strength, pressure, masks and alpha still apply. Continuous build-up requires **Freehand**; other paths disable Flow and place their usual dabs.

Stroke spacing and pressure interpolate along the path; airbrush flow accounts for elapsed time and weighted brush coverage. Release stops painting, Escape cancels the complete stroke, and Undo removes it as one edit. Presets retain the application mode and spray controls.

Spray can also paint vertex materials, although fine dots need enough vertices. Texture painting is independent of mesh density.

![Spray dots painted directly on a model, with target, colour, flow and droplet controls](../images/texture-spray-controls.png)

The colour image replaces base colour according to its coverage across the active model's material layers. Image detail is independent of vertex density. Pressure, strength, masks, hidden faces, alpha, stencil and symmetry affect strokes. Projection checks visible mesh surfaces for occlusion, including nearby thin sheets and other submodels. Overlapping UV islands deliberately share pixels; a change appears everywhere those coordinates are used. Coordinates must fit inside 0–1 for painting; tiled/UDIM painting is not supported.

Subtract/reverse erases image coverage, revealing the underlying material. Transparent pixels retain straight alpha, and the renderer filters premultiplied colours to avoid dark fringes. Stroke completion extends edge pixels four pixels into unused UV gutters. Choose enough atlas padding for the image resolution. Release records one Undo step; Escape cancels. Fill follows the selected target: it fills image coverage when a texture is active and vertex materials otherwise. The unmasked fill respects protected and hidden surfaces. Texture sampling reads the unlit painted colour, including image coverage.

![The texture image and a matching stroke on the model](../images/uv-texture-painting.png)

Use the Paint controls to check the active model, target, image dimensions, precision and shared uses. **Inspect** switches between lit material, unlit colour and a UV checker without modifying the project.

**UV / image view** opens the linked image preview beneath the UV edges. **Preview exposure (EV)** adjusts HDR inspection while the editor is open; it does not change saved or exported pixels.

Integer images use RGBA16 storage. Base colour is interpreted as sRGB; roughness and metallic are linear data and bypass colour-profile conversion. Embedded RGB ICC profiles are converted to sRGB internally and retained for conversion back during colour PNG export. Data-map exports preserve numeric values and omit colour profiles. Alpha controls texture coverage, not mesh transparency.

Float colour targets retain advanced brush values under **HDR colour values**. These are colour values, not another map type. Sampling preserves negative and above-one colour values for subsequent float painting and Fill.

Vertex and integer targets keep bounded material values and report when sampling clips to 0–1. Float images use RGBA32 storage; exporting one to PNG is refused instead of silently clipping its range.

| EXR detail | Supported behaviour |
| --- | --- |
| Colour space | RGB colour uses linear Rec.709/sRGB primaries; files without chromaticities assume Rec.709 |
| Values | Finite negative and above-one values are preserved |
| Alpha | Colour alpha is premultiplied on disk; import undoes this association to recover original values |
| Data maps | Bypass colour conversion; RGB(A) uses the same associated-alpha convention |
| Import | Single-layer, non-deep RGB/RGBA with half- or full-float samples, retained as 32-bit float |
| Export | 32-bit float EXR |

Convert extra AOVs, deep/multilayer files and colour files declaring other primaries before import. ICC profiles belong to the PNG workflow. Alpha remains coverage inside 0–1; additive transparent-emission rendering is not supported.

Texture pixels are embedded in `.clay`, so moving the project does not depend on an exchange directory. New saves use project version 4; versions 1–3 remain readable. Duplicated models share their texture identity: painting or reloading changes every linked use. Choose **Make independent** to give the active model a separate image.

| Capacity | Limit or memory use |
| --- | --- |
| Maximum image size | 4096 × 4096 |
| Images per project | Three 4K images, or an equivalent mix of smaller images |
| 4K RGBA16 image | 128 MiB before compression |
| 4K RGBA32 float image | 256 MiB before compression |
| Project file | 2 GiB; native pixels use lossless compression |
| Default history ceiling | 1024 MiB, with shared pixel allocations counted once |

Existing saved history preferences remain in effect. If the scene cannot fit one Undo snapshot, **Paint on model** asks you to increase the budget through diagnostic settings. The ceiling does not preallocate memory, and large image edits retain fewer Undo steps.

## Capture vertex colour

To turn detailed vertex paint into an image:

1. Create UVs on the model or a lower subdivision level using **Textures → UVs → Automatic unwrap**. UVs can be created before or after painting.
2. Switch to the subdivision level containing the paint detail you want to capture.
3. Open **Textures → Paint & images → Copy vertex colour to image**. Check **Paint source** and **UV layout**. An existing lower-level layout is inherited without separately unwrapping the detailed mesh.
4. Choose the image size and precision under **Create from model surface**, then press **Capture vertex colour**. Replacing an assigned image requires confirmation. Existing image dimensions and precision are retained unless **Override image size and precision** is selected.
5. The captured image becomes assigned and appears in the project image library. Use **Export** to include it with your other maps. Levels with the same inherited layout share the image; separately unwrapped layouts keep their own assignments.

Subdivision carries UV corners, seams, masks, removed faces and image assignments forward. Triangle UVs interpolate along their edges; quad UVs use edge midpoints and the average of the four UV corners at the centre. This preserves the island layout but can change interpolation inside non-rectangular UV quads. A UV or mask discontinuity across a quad's internal rendering diagonal cannot be inherited: triangulate that quad or unwrap its UVs before continuing.

Capture requires mapped, nondegenerate UVs inside 0–1. Arrange overlapping islands first if they need different paint. It uses vertex values from the active level, includes temporarily hidden faces and adds gutter padding. It does not capture lighting or replace vertex paint. Levels with deliberately removed UV faces remain removed.

Inherited UV recovery and image capture commit together as one Undo step. Cancel, failure or edits made while capture runs preserve the current project. Existing image identity and linked uses are retained; other map channels stay unchanged. Undo/Redo and save/reopen retain the captured image and level assignments.

To turn image paint back into vertex paint, select its channel in **Paint & images**, expand **Copy image to vertex paint**, check **Vertex destination** and **Source**, then choose **Apply image to vertices**. This samples the assigned image onto the active subdivision level, including its coverage over existing vertex values. The source image remains in the library; its overlay is removed from levels sharing this layout so it does not apply twice. Other channels remain unchanged, and one Undo restores the vertex values and assignments.

Image detail is limited by the destination vertex density. Choose a detailed level before converting. Joined vertices blend samples where UV seams use different pixels; this does not split the model. Unsupported layered or linked material combinations report a specific repair instead of changing unrelated properties. Cancel, failure and stale background results keep the original project.

Use **Bake maps** for geometric detail such as normal, displacement and AO. Use **Paint & images** to convert between vertex values and paint images, and **Export** to collect the selected maps into one texture set.

![Vertex-colour capture controls](../images/texture-bake-controls.png)

## Edit in an external paint app

To send a texture to an external paint app:

1. Assign the image to the intended model. Under **Active model image workflow**, check the image name, then expand **External painting**. These controls operate on the assigned image, independently of the thumbnail being inspected.
2. Choose an executable under **External paint app**; the default is GIMP.
3. Choose **Edit in external paint app**. The working document opens with **Texture paint** selected.
4. Paint on that layer. Keep **Clay UV guide - excluded on reload** as a separate layer with its original name.

The cyan UV guide sits above the paint and is locked. You can toggle its visibility while painting; it will be excluded when you reload.

**Automatic working format** chooses float-safe **XCF** for a 32-bit texture edited in GIMP, and **PSD** otherwise. You can explicitly choose PSD or XCF. SketchOtter writes native 16-bit and 32-bit float PSD; GIMP reads both but reduces float precision when exporting PSD, so a float PSD/GIMP combination is blocked before export. XCF retains float precision through ordinary GIMP Save. Use a float-PSD-capable editor for float PSD. **Export image** separately offers PNG for integer images and full-float EXR.

Save to the **Working document** path shown in the panel, then choose **Reload external image**. For XCF in GIMP use Save; for PSD use Export / Ctrl+E. SketchOtter excludes the guide from a disposable copy before compositing visible paint layers, even when the guide is visible. Reload leaves the layered working document intact, retains texture identity, updates linked uses, and supports Undo.

**Open working document** reopens the existing file without replacing external edits. **New snapshot** creates a fresh file from the current texture. **Choose working file…** relinks a moved PSD/XCF, or a separately exported PNG/EXR; relinking leaves image pixels unchanged until Reload. Working documents are stored beside a saved project in its `.textures` directory, or in the SketchOtter preferences directory's `external-paint` folder for an unsaved project. The linked path is saved in `.clay`; move or archive the working file separately and relink if needed. Texture pixels themselves are embedded in `.clay`.

Layered reload uses **GIMP 3 with its Python batch interpreter**; configure its executable under **Layered reader settings**. You may paint in another PSD editor while using this reader. Photoshop-specific adjustment layers, effects and smart objects may not translate through GIMP; ordinary raster layers are the supported exchange path. Photoshop itself was not available for validation.

If local paint changed after export, Reload asks whether to keep it or replace it. If the document changes during a background operation, the result is discarded. Missing guides, merged guides, incomplete files and reduced precision retain the previous pixels. The panel shows the current operation, a Cancel control, and Retry after a failure; relink a missing file or correct the reader settings before retrying. An editor launch failure retains the newly generated working file and its link so you can reopen it after correcting the executable.

![Visible UV guide above an edited paint layer in the PSD fixture](../images/psd-uv-guide.png)

Projects with older PNG/EXR exchanges still reload their original image; choose New snapshot to create a layered working document.

Geometric normal maps from a detailed source use the separate [Bake details review workflow](detail-baking.md). Colour capture below does not bake geometric detail.

### Reuse a texture-set export recipe

Open **Textures → Export model textures…** for one checklist, destination and file plan. Choose assigned paint images, a current reviewed bake, or explicit saved library images. A library thumbnail alone does not select an export source. You can include base colour, roughness, metallic, emission, opacity, normal, displacement, AO, curvature and thickness when available.

The existing per-project image budget accommodates three 4K images or all five paint maps at 2K; saved library images share that budget. Separate maps keep their source dimensions. **Capture current material surface** combines vertex material and paint coverage at **Surface / renderer capture size**. Renderer presets also capture those material values at that size; baked maps keep their own resolution. Export creates copies and leaves project sources unchanged.

**Automatic** format uses PNG16 for integer sources and EXR32 for float sources. **Use EXR** repairs an incompatible float/PNG choice without changing the source. **PNG16 copy** is an explicit conversion restricted to 0–1 values, so signed or HDR data cannot be silently clipped. Curvature, thickness and displacement can instead use an explicit black/white range to create a normalized mask copy; the manifest records that intentional clipping.

Choose a **Renderer preset** for Blender, glTF, Unreal, Unity URP Lit or specular/glossiness compatibility. Review the shown import instructions and files. glTF/Unreal pack AO, roughness and metallic into R/G/B. Unity places metallic in R and smoothness in alpha, with a separate occlusion map in G. Normal green is inverted only in export copies when required by the destination. Packed data and normal/height maps are **Non-Color**; colour PNGs use sRGB and colour EXRs use linear values.

Under **Advanced output settings**, retain separate scalar maps, set packed output size, add custom RGBA packs and preserve earlier custom recipe outputs. Packed channels sample numeric values independently of alpha. Resampling averages source footprints when shrinking and interpolates when enlarging. The filename pattern accepts `{model}` and `{map}`; Preferences retain the recipe.

Choose a parent folder and a new export-folder name, then **Export selected maps**. Existing folders are preserved. A completed set contains `textures.json`, recording source provenance, formats, dimensions and conversions. Cancellation removes the incomplete set. To retain the full reviewed bake, enable **Include current bake reference geometry and validity package**; `detail/bake.json` then describes the additional geometry, validity and displacement interpretation.

### Emission, opacity and specular maps

**Paint & images** supports **Emission** and **Opacity** as well as the original three paint channels. For emission painting, choose a colour and adjust **Emission strength**. Emission stores linear light output; use float/EXR for values above one.

Choose **Opacity rendering** next to the **Opacity image** channel in **Paint & images**, or above **Brush opacity** in the paint controls. This sets the active model’s rendering mode. **Cutout**, the default for existing projects, removes values below 0.5. **Transparent** blends partial values: zero is invisible, one is opaque and intermediate values reveal surfaces behind the model. Overlapping transparent colours use an approximation; refraction is not supported. The mode is saved with the model and included in export metadata. Invisible surfaces remain selectable and paintable.

**Brush opacity** sets the numeric value for future paint or Fill operations; changing it alone does not repaint the image. A blank opacity image has no paint coverage and uses the underlying surface opacity.

Opacity is a separate scalar map. Paint coverage alpha controls how the image blends with the underlying material; it is independent of the opacity value.

A specular map describes reflection colour/strength. In metallic/roughness workflows, base colour, metallic and dielectric reflectance already describe that response, so a separate specular image is optional. The compatibility preset converts these values to diffuse plus specular RGB and glossiness in alpha. Glossiness is one minus roughness. Default dielectric F0 is 0.04, corresponding to IOR 1.5; change it only to match the intended material. This conversion cannot represent every layered material. [Renderer convention sources](../validation/renderer-conventions-2026-12-17.md) document the assumptions. UDIM, full colour-management workflows and paint layers are separate future work.

## Where to find texture work

Open **Textures** from the toolbar. The same workspace can open directly on **UVs** from **UV layout**, or on **Bake maps** from **Textures → Bake maps…** or Search. On narrow screens, the toolbar items are under **More tools**.

- **UVs** lays out the active model's surface. Use **Automatic unwrap** for a starting layout or unwrap marked seams.
- **Paint & images** creates, assigns and paints base-colour, roughness, metallic, emission and opacity images. **Copy vertex … to image** transfers that property into an assigned map, not geometric detail.
- **Bake maps** asks for an explicit detailed source and uses the active model as the receiving target. It previews normal, displacement and optional AO, curvature and thickness maps without modifying your scene, material or paint images.
- **Export** combines chosen paint images, current bake maps and explicit saved library maps in one set. Bake-only selections never require a base-colour image.

You can switch between pages without discarding a completed bake. Escape closes the 3D comparison first; **Discard bake** is deliberate. If the scene or bake setup changes, preview again before exporting a stale result.

### Keep baked maps as project images

After **Bake detail preview**, choose **Normal**, **Displacement** and, when available, **Ambient occlusion**, **Curvature** and **Thickness**, then **Add baked maps to library**. The action is available on both **Bake maps** and **Export**. It opens **Project image library** with a saved map selected. The batch is one Undo step, and its images are embedded when you save the project.

Select an image to inspect it, rename or duplicate it, or expand **Export selected image**. **Export selected pixels** writes the image and a companion settings file, such as `normal.png.json`. Keep that settings file with the image: it records normal orientation or displacement decoding and model units. Normal and AO images retain 16-bit numeric samples. Signed displacement uses EXR; integer displacement uses the chosen 16-bit encoding. Half-precision bakes keep their quantized values in a float image. Height thumbnails adjust contrast for inspection; exported samples retain their stored values.

Saved baked maps are independent snapshots for inspection and export. Adding them leaves the current bake preview available and does not change the model's appearance or paint assignment. A later bake creates another snapshot batch. Delete unused saved maps when you no longer need them; Undo restores deleted images.
