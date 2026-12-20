# Reference images

[Documentation home](../../README.md#documentation)

Keep a silhouette study, anatomy sketch, or photograph beside your sculpt so you can check proportions without switching windows. Images stay fixed on screen while you orbit the model.

- [Add an image](#add-a-reference)
- [Place two studies](#example-keep-two-studies-beside-the-sculpt)
- [Lock, fade, or hide images](#sculpt-with-references)
- [Save and customize](#save-and-customize)

## Add a reference

Under **References**, choose **Add image…** to browse PNG/JPEG files. Double-click a folder to open it, then double-click an image or select it and choose **Add reference image**. **Home**, **Up**, and the editable **Folder** field help you navigate. You can still enter an image path before opening the picker.

The picker works inside the application, including on Sway/Wayland where native file drops may not be delivered. **Cancel** or **Escape** leaves the project unchanged. Invalid images show an error in the picker so you can choose another file.

Where the desktop supports file drops, you can also drop a PNG/JPEG anywhere in the application window. Drops do not require a current pointer position. Finish any open modal dialog before dropping. The current native Wayland backend does not deliver file drops; use **Add image…** there. X11/XWayland supports file-manager drops.

Adding enters **Arrange images**. The file is embedded in the project, so moving/deleting its source later will not break it. PNG transparency and JPEG orientation metadata are supported.

## Example: keep two studies beside the sculpt

1. Add a front and a side study. Try the supplied [front](../examples/front-study.png) and [side](../examples/side-study.png) images of a simple ellipsoid.
2. In **Arrange images**, drag them to the upper-left and lower-left corners. Resize with each image's lower-right handle.
3. Select the side image, set **Opacity** to **70%**, and enable **Lock position and size**.
4. Choose **Done arranging**. Orbit the model; the images stay in place.

![Front and side ellipsoid references beside the sculpt with Side study selected and locked at 70 percent opacity](../images/reference-images.png)

*The supplied images show two views of the same ellipsoid, made by scaling a UV sphere. Replace them with your own drawings or photos for a project.*

## Sculpt with references

### Move and resize

Choose **Arrange images** to edit placements. Primary drags move images; they do not sculpt. Right-drag orbit, middle-drag pan, and wheel zoom still work.

**Done arranging** returns to sculpting. **Escape** cancels an unfinished placement and exits Arrange mode. Completed placements stay. Focus loss, tool changes, or viewport resizing cancel an unfinished drag.

### Lock, fade, or hide

| References control | Use |
| --- | --- |
| Image row | Select that image's controls |
| Opacity | Fade it to reveal clay underneath |
| Size | Set width as a proportion of the viewport |
| Center image | Move it to the viewport center |
| Lock position and size | Prevent accidental movement while arranging |
| Row visibility checkbox | Hide/show one image |
| Show references | Temporarily hide/show the collection |
| Remove image, beside the selected image name | Remove it from the project, including hidden or locked images |

**You cannot undo removal.** To hide a reference temporarily, clear its visibility checkbox. **Remove image** deletes the embedded copy and frees its project image allowance. It leaves the original file on disk untouched; save the project to keep the removal.

Choose **Done arranging** before sculpting again. Outside Arrange mode, images let sculpting and navigation gestures pass through them. If images overlap, select the one you need in the list; later images appear on top.

## Save and customize

Images, placements, individual visibility, opacity, and locks save in `.clay` projects and recovery copies. Positions/widths are relative to the viewport, so images fit when the window changes size.

**Reference edits are outside sculpt Undo/Redo.** Escape cancels an unfinished drag; after release, reposition the image to change it. Arrange mode and the overall Show references toggle are session-only.

Pin/dock the References menu like other menus. Reference controls and actions can be added to custom menus or shortcuts; they have no default keys.

### Image limits

- Up to **8 images** per project.
- Up to **2048 × 2048** and **16 MiB** per source image.
- Up to **8,388,608 pixels** and **16 MiB** of embedded PNG data combined.

Invalid/oversized images report an error without being added. These are screen overlays; attaching images to 3D front/side planes is not implemented.

## Related guides

[Navigation](navigation.md) · [Workspace](workspace.md) · [Files and recovery](files.md)

