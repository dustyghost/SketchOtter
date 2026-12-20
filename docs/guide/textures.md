# UVs, texture painting and external paint apps

[Documentation home](../../README.md#documentation) · [Vertex materials](materials.md)

UVs lay out a model's surface on a flat image so you can paint details independently of mesh density. Start with one of these tasks:

- [Unwrap and arrange the surface](#unwrap-and-edit-uvs)
- [Paint on an image](#paint-an-image)
- [Capture existing vertex colour](#capture-vertex-colour)
- [Edit in an external paint app](image-library.md#edit-in-an-external-paint-app)
- [Export to another 3D application](texture-export.md#export-to-maya-cinema-4d-and-other-dccs)
- [Bake geometric detail](detail-baking.md) or [save the maps](image-library.md#keep-baked-maps-as-project-images)
- [Export a texture set](texture-export.md#reuse-a-texture-set-export-recipe)

## Choose what to paint

| Goal | Where the edit goes | Check before drawing |
| --- | --- | --- |
| Block in a colour without UVs | Vertices of the active mesh | Paint target says **Vertices** |
| Add fine marks between vertices | An image mapped onto the surface | Check the model, channel and image name |
| Change several models together | The image they share | Check uses in the [image library](image-library.md) |
| Paint just one copy | A separate image | Choose **Make independent** before painting |

Selecting a thumbnail lets you inspect an image. Assigning it connects it to a model. Choosing the Paint target decides where your next stroke goes.

## Where to find texture work

Choose **Textures → Open texture library** on the toolbar. Convert a parametric primitive to a sculpt mesh before editing UVs. The same workspace can open directly on **UVs** from **UV layout**, or on **Bake maps** from **Textures → Bake maps…** or Search. On narrow screens, the toolbar items are under **More tools**.

- **UVs** lays out the active model's surface. Use **Automatic unwrap** for a starting layout or unwrap marked seams.
- **Paint & images** creates, assigns and paints base-colour, roughness, metallic, emission and opacity images. **Copy vertex … to image** transfers that property into an assigned map, not geometric detail.
- **Bake maps** asks for an explicit detailed source and uses the active model as the receiving target. It previews normal, displacement and optional AO, curvature and thickness maps without modifying your scene, material or paint images.
- **Export** combines chosen paint images, current bake maps and explicit saved library maps in one set. Bake-only selections never require a base-colour image.

You can switch between pages without discarding a completed bake. Escape closes the 3D comparison first; **Discard bake** is deliberate. If the scene or bake setup changes, preview again before exporting a stale result.

On **UVs** or **Paint & images**, choose **Expand editor** for a full-window canvas with a scrollable sidebar. **Restore window** returns to the floating editor, and **Close editor** returns to modelling.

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

*To check protection, mask one island, arrange the others and verify that the masked island stays fixed.*

**Remove islands** removes the selected UV mappings while retaining the 3D mesh and images. Unmapped faces display their vertex material and do not paint into the texture. Masked islands must be unmasked first. Undo restores removed mappings, or unwrap again to generate a fresh layout. Masks and removed mappings are saved in `.clay` projects.

Position-only sculpting and transforms retain UVs. Extraction/deletion preserve retained face corners. Topology edits that cannot transfer UVs leave the old mapping inactive; Undo restores it, or unwrap the new surface. Subdivision inherits compatible UV layouts and assigned images. You can unwrap a lower level and capture paint at a detailed level using that layout. Separately unwrapped levels retain independent mappings. Do not enable adaptive topology or remesh after texturing unless you intend to unwrap again. Old seam indices are discarded when unwrapping changed topology.

OBJ import/export retains face-corner UVs without splitting sculpt vertices. Consistent quads stay quads on export. Faces with missing UV corners are treated as unmapped and stay unmapped when exported. UV masks are a native `.clay` feature; OBJ carries mapping and seams through its face corners. OBJ does not import material libraries or image assignments. Save the editable project as `.clay` and export images separately as PNG or EXR.

## Paint an image

**Paint & images** lets you paint **Base colour**, **Roughness**, **Metallic**, **Emission** and **Opacity** independently. An image varies that one property across UVs; **Materials** changes the model's underlying material. **Paint → Target → Vertices** edits vertex values instead.

To start painting:

1. Open **Paint & images → Project image library → Create / import image**. Name a colour image, choose dimensions, then **Create library image** or **Import PNG / JPEG / EXR…**. This adds an unassigned image without changing a model; UVs are not required yet. New images use the chosen Paint input preset’s colour, or a transparent background. Advanced precision is under **Precision and encoding**.
2. Select its thumbnail. **Selected image**, **Assigned image**, **Assignment model** and **Paint destination** distinguish the asset you are inspecting from the image currently used on the model.
3. If prompted, choose **Generate UVs for this model**. Then **Assign selected to model**. Replacing this model’s assignment keeps its previous image in the library and leaves other models’ assignments intact.
4. Choose **Paint assigned image**. The editor closes and activates the Paint preset configured through Materials/Colours. Choose **Primary** in Tool controls or the Colours menu and paint on the 3D surface. **Swap colours** exchanges Primary with the editable Secondary colour.
5. Reopen the library to **Inspect selected image** or **Export selected image**. PNG exports integer colour; EXR preserves float/HDR values. The separate **Assigned image / UV preview** displays the active model’s mapping.

[Manage shared images, unassign or replace pixels](image-library.md).

### Compare roughness and metal

For roughness or metallic, start in **Paint & images → Paint an image on this model** and choose the property. **Create from model surface** can start from existing vertex values, a transparent image, or a solid brush value. **Create & paint on model** makes that image the current Paint target. **Capture vertex roughness** or **Capture vertex metallic** copies only that property into its image; an assigned image is replaced only after confirmation. Undo restores the prior image. Shared-image edits affect every model using that image; **Make independent** first to paint only one model.

Use **Paint → Inspect → Lit material** and **View → Lighting → Reset studio lighting** for a controlled comparison. Start with a curved model, paint roughness near **0** on one side and **1** on the other, then orbit or drag the Key light until its highlight crosses both regions. For metalness, use a coloured material and compare values **0** and **1** under that light. **Roughness (grayscale)** and **Metallic (grayscale)** inspect the scalar value directly; **Unlit colour** intentionally shows neither effect. Lighting and inspection do not change images. Export scalar PNG or EXR as **Non-Color** data in other renderers.

### Paint on the surface

To start from existing vertex paint instead, use **Paint & images → Create from model surface → Create & paint on model** when the model has no image assigned. It defaults to capturing existing surface/vertex colour; transparent and solid starting images remain available. To replace the pixels of an assigned image, see [Capture vertex colour](#capture-vertex-colour). Collapse **Project image library** to give these controls more room.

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

![A soft, continuous red spot from a stationary Airbrush stroke](../images/airbrush.png)

*Compare this smooth patch with the separate Spray dots above. Hold the pen still to see how Flow builds coverage.*

Use the Paint controls to check the active model, target, image dimensions, precision and shared uses. **Inspect** switches between lit material, unlit colour and a UV checker without modifying the project.

**UV / image view** opens the linked image preview beneath the UV edges. **Preview exposure (EV)** adjusts HDR inspection while the editor is open; it does not change saved or exported pixels.

### Precision and memory limits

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

Texture pixels are embedded in `.clay`, so moving the project does not depend on an exchange directory. Duplicated models share their texture identity: painting or reloading changes every linked use. Choose **Make independent** to give the active model a separate image.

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

![Copy vertex colour to image with level 4 as the source and level 1 for UVs](../qa/evidence/paint-subdivision-texture/paint-level-capture-false-before.png)

*Compare Paint source with UV layout. Here the detailed paint can use the original mapping.*

## Emission, opacity and specular maps

For emission painting, choose **Emission image** in **Paint & images**, pick a colour and adjust **Emission strength**. Emission stores linear light output; use float/EXR for values above one.

Choose **Opacity rendering** next to the **Opacity image** channel in **Paint & images**, or above **Brush opacity** in the paint controls. This sets the active model’s rendering mode. **Cutout**, the default for existing projects, removes values below 0.5. **Transparent** blends partial values: zero is invisible, one is opaque and intermediate values reveal surfaces behind the model. Overlapping transparent colours use an approximation; refraction is not supported. The mode is saved with the model and included in export metadata. Invisible surfaces remain selectable and paintable.

**Brush opacity** sets the numeric value for future paint or Fill operations; changing it alone does not repaint the image. A blank opacity image has no paint coverage and uses the underlying surface opacity.

![Cutout shows a solid teal face in front of a checkerboard](../qa/evidence/opacity-rendering/followup/opacity-900-cutout.png)

*Cutout keeps this face opaque because its opacity passes the threshold.*

![The same face in Transparent mode lets the checkerboard show through](../qa/evidence/opacity-rendering/followup/opacity-900-transparent.png)

*Transparent reveals the background through the same paint. Compare the Opacity rendering control on the right.*

Opacity is a separate scalar map. Paint coverage alpha controls how the image blends with the underlying material; it is independent of the opacity value.

A specular map describes reflection colour/strength. In metallic/roughness workflows, base colour, metallic and dielectric reflectance already describe that response, so a separate specular image is optional. The compatibility preset converts these values to diffuse plus specular RGB and glossiness in alpha. Glossiness is one minus roughness. Default dielectric F0 is 0.04, corresponding to IOR 1.5; change it only to match the intended material. This conversion cannot represent every layered material. [Renderer convention sources](../validation/renderer-conventions-2026-12-17.md) document the assumptions. UDIM, full colour-management workflows and paint layers are separate future work.

## More texture tasks

### [Manage images and external edits](image-library.md)

- <a id="edit-in-an-external-paint-app"></a>[Edit in an external paint app](image-library.md#edit-in-an-external-paint-app)
- <a id="keep-baked-maps-as-project-images"></a>[Keep baked maps as project images](image-library.md#keep-baked-maps-as-project-images)

### [Export textures and exchange models](texture-export.md)

- <a id="reuse-a-texture-set-export-recipe"></a>[Reuse a texture-set export recipe](texture-export.md#reuse-a-texture-set-export-recipe)
- <a id="export-to-maya-cinema-4d-and-other-dccs"></a>[Export to Maya, Cinema 4D and other DCCs](texture-export.md#export-to-maya-cinema-4d-and-other-dccs)
