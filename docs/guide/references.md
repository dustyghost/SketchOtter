# Reference images

[Documentation home](../../README.md#documentation)

Keep a silhouette study, anatomy sketch, or photograph beside your sculpt so you can check proportions without switching windows. Keep images fixed to the screen, or attach drawings to signed scene planes to sculpt against them.

- [Add an image](#add-a-reference)
- [Place two studies](#example-keep-two-studies-beside-the-sculpt)
- [Align front, side, and rear drawings](#example-align-three-drawings-to-the-model)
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
3. Select the side image, set **Opacity** to **70%**, and enable **Lock placement**.
4. Choose **Done**. Orbit the model; the images stay in place.

![Front and side ellipsoid references beside the sculpt with Side study selected and locked at 70 percent opacity](../images/reference-images.png)

*The supplied images show two views of the same ellipsoid, made by scaling a UV sphere. Replace them with your own drawings or photos for a project.*

## Example: align three drawings to the model

1. Add a side study and choose **Right (+X)** instead of **Screen-pinned**. Click **X** on the viewport gizmo to look at it straight on. Do the same for a top study (**Top (+Y)**) and a rear study (**Back (−Z)**). Left/right are distinct, as are front/back.
2. Align a common landmark with the small origin cross on every drawing. In **Arrange images**, drag a visible image to move it, its **solid lower-right handle** to resize, or its **hollow upper-right handle** to rotate. Use **Across**, **Up**, **Width**, **Height**, **Angle** and **Depth** to make precise corrections. Flip a scan if needed. **Centre on scene origin** resets translation and depth without altering scale or angle.
3. Use a length shared by two drawings, such as wheelbase, to scale them consistently. **Lock aspect ratio** preserves source proportions; **Lock placement** prevents accidental moves. Choose **Done arranging**.
4. Orbit or select another standard view. Images fade in between 55° and 35° from the named view, and are never shown from the back. Use **Widen view range** to keep an individual image visible farther around its named side; use its row checkbox for explicit hide/show. Perspective visibility is opt-in per image; if a plane crosses the eye, move its depth back.

```text
                         hollow ◯  Rotate
                 ┌─────────────┐
                 │    drawing  │
                 │      +      │  Drag inside to move
                 └─────────────┘
                         solid ●   Resize
              + = scene-plane origin cross
```

Plane placement uses the fixed scene axes and origin, not the active model’s transform. A model moved away from the origin moves relative to the drawings. Pan, zoom, roll and saved camera views move the drawings with the scene. Even if you move a reference plane forward, opaque clay is drawn in front; opacity and PNG transparency show the viewport background through the drawing. Planes are not sculpt geometry and never enter mesh export.

## Sculpt with references

### Move and resize

Choose **Arrange images** to edit placements. Primary drags move images; they do not sculpt. Right-drag orbit, middle-drag pan, and wheel zoom still work.

**Done** returns to sculpting. **Escape** cancels an unfinished placement and exits Arrange mode. Completed placements stay. Focus loss, tool changes, or viewport resizing cancel an unfinished drag.

### Lock, fade, or hide

| References control | Use |
| --- | --- |
| Image row | Select that image's controls |
| Opacity | Fade it to reveal clay underneath |
| Size | Set width as a proportion of the viewport |
| Center image | Move it to the viewport center |
| Lock placement | Prevent accidental movement while arranging |
| Row visibility checkbox | Hide/show one image |
| Show references | Temporarily hide/show the collection |
| Remove image, beside the selected image name | Remove it from the project, including hidden or locked images |

**Remove image** removes the embedded copy and frees its project image allowance. It leaves the original file on disk untouched; save the project to keep the removal. Use the visibility checkboxes when you only want to hide an image.

Choose **Done** before sculpting again. Outside Arrange mode, images let sculpting and navigation gestures pass through them. If images overlap, select the one you need in the list; later images appear on top.

## Save and customize

Images, placements, individual visibility, opacity, and locks save in `.clay` projects and recovery copies. Screen-pinned positions and widths are relative to the viewport. Scene plane transforms stay in scene units. Older projects open with their original screen-pinned placements.

**Reference edits are outside sculpt Undo/Redo.** Escape cancels an unfinished drag; after release, reposition the image to change it. Arrange mode and the overall Show references toggle are session-only.

Pin/dock the References menu like other menus. Reference controls and actions can be added to custom menus or shortcuts; they have no default keys.

### Image limits

- Up to **8 images** per project.
- Up to **2048 × 2048** and **16 MB** per source image.
- Up to **8 megapixels** and **16 MB** of embedded PNG data combined.

Invalid/oversized images report an error without being added.

## Related guides

[Navigation](navigation.md) · [Workspace](workspace.md) · [Files and recovery](files.md)

