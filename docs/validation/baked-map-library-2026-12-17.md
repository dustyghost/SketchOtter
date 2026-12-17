# Saved baked-map library images — 17 December 2026

Story #254 extends PR #252 with independent saved Normal, Displacement and AO image assets.

The artist chooses maps after a completed preview on Bake maps or Export, then uses **Add baked maps to library**. The project library opens with the first new image selected and visible. Images retain their original numeric samples and bake interpretation through project save/reopen. Adding a batch is one Undo step; mesh, material, UV assignment and paint destination remain unchanged. The checked candidate remains usable after this library-only edit.

Selected-image export writes PNG16 or float EXR plus `image.ext.json` with orientation or displacement interpretation. Staging and portable exclusive publication preserve existing output on refused overwrites and restore the previous pair on publication errors. Signed displacement cannot be silently reduced to PNG. These are individual image snapshots; model-assigned painting textures keep their existing behavior.

## Review findings resolved

- Independent source review identified hard-link publication/rollback as unsuitable for removable filesystems. Portable exclusive copy replaces it, with an injected second-file failure checking restoration and partial-copy cleanup.
- Independent rendered review identified a post-add landing failure at compact width. Focus now repeats while the new page settles. The interaction regression asserts the selected normal tile is visible after settling, with no manual scroll before that assertion/capture.

## Evidence and scope

`docs/qa/evidence/baked-map-library/` contains selected sanitized captures and raw command results. Nine feature tests cover exact numeric images/metadata, legacy image schema, integer encoding/clipping rejection, all three maps' actual selected export at 1400×900 and 700×555, batch Undo/Redo, actual disk project save/reopen, stale/empty rejection, collision handling and export failure recovery. Nearby existing regressions cover library sharing/history/budgets, workspace routes, bake invalidation/cancel/comparison Escape and export snapshots.

Independent `/root/baked_library_review` reviewed source and actual images; implementing agents `/root/baked_library_model` and `/root/baked_library_ui` were not counted as independent QA. All heavy local commands ran sequentially under the build lock, with one compiler job and explicit software Vulkan for offscreen captures. The app was closed for local QA.

Physical pen, native file chooser, screen-reader and representative production-asset acceptance remain outside this small-fixture pass. Normal/displacement external-renderer quality was not re-established by these library changes. Half displacement retains half-quantized values in float32 image storage and EXR export, with the original precision setting retained in metadata.

Final local result: **34 focused tests passed** (nine feature tests plus 25 nearby regressions); the unrelated manual Blender fixture was ignored. Full configured CI is separate resulting-head evidence.
