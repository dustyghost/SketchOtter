# Manage images and external edits

[All texture tasks](textures.md) · [Documentation home](../../README.md#documentation)

Open **Textures → Open texture library → Paint & images**. Check **Assignment model** before changing an image. Choose **Make independent** first if other models must keep their current pixels. To start from scratch, [create and assign your first image](textures.md#paint-an-image).

[Edit in an external paint app](#edit-in-an-external-paint-app) · [Keep baked maps as project images](#keep-baked-maps-as-project-images)

## Choose which models change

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

## Edit in an external paint app

To send a texture to an external paint app:

1. Assign the image to the intended model. In **Paint & images**, select the assigned channel under **Paint an image on this model**, check the image name, then expand **External painting**. These controls operate on the assigned image, independently of the thumbnail being inspected.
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

## Keep baked maps as project images

After **Bake detail preview**, choose **Normal**, **Displacement** and, when available, **Ambient occlusion**, **Curvature** and **Thickness**, then **Add baked maps to library**. The action is available on both **Bake maps** and **Export**. It opens **Project image library** with a saved map selected. The batch is one Undo step, and its images are embedded when you save the project.

Select an image to inspect it, rename or duplicate it, or expand **Export selected image**. **Export selected pixels** writes the image and a companion settings file, such as `normal.png.json`. Keep that settings file with the image: it records normal orientation or displacement decoding and model units. Normal and AO images retain 16-bit numeric samples. Signed displacement uses EXR; integer displacement uses the chosen 16-bit encoding. Half-precision bakes keep their quantized values in a float image. Height thumbnails adjust contrast for inspection; exported samples retain their stored values.

Saved baked maps are independent snapshots for inspection and export. Adding them leaves the current bake preview available and does not change the model's appearance or paint assignment. A later bake creates another snapshot batch. Delete unused saved maps when you no longer need them; Undo restores deleted images.
