# Files, OBJ import, and recovery

[Documentation home](../../README.md#documentation)

Keep an editable `.clay` project, export a mesh for another app, or recover work after an interruption. **Save** is the way to keep a version you choose; recovery keeps recent backup copies.

- [Save and open projects](#projects-and-brush-files)
- [Import a mesh](#obj-import)
- [Export a mesh](#export-an-obj)
- [Exchange textures and check project compatibility](#uv-and-texture-exchange)
- [Export session evidence](#diagnostic-bundles)
- [Recover recent work](#recovery-saves)

## Projects and brush files

### Save or open a project

Before updating a project you still need in an older release, use **Project → Save as…** to work on a copy. [Newer features may require a newer file format](#uv-and-texture-exchange).

| To | Choose | What happens |
| --- | --- | --- |
| Continue a project | **Open** (Ctrl+O) | The desktop chooser starts near the current project and filters for `.clay` files. |
| Keep your changes | **Save** (Ctrl+S) | Pick an existing folder and a name the first time. Later saves update that file directly. |
| Keep both versions | **Project → Save as…** (Ctrl+Shift+S) | Pick another destination. SketchOtter asks before replacing an existing file. |

SketchOtter adds `.clay` if you omit the extension and checks the final filename before replacing it.
Editing the path in **Project** changes where the chooser starts and makes Save ask for a destination again.

If you have unsaved changes, New, Open and Quit ask what to do.
**Save and continue** opens the chooser when needed. Cancel leaves the document and files unchanged.

### If the desktop chooser does not open

On Linux, SketchOtter tries **Zenity** (GTK) or **KDialog** (preferred on KDE).
If neither opens, use **Home**, **Up** or the folder field in the built-in chooser.
To start with that chooser, set `CLAY_IN_APP_PROJECT_DIALOG=1` before launch.
Asset imports and exports use their own dialogs.

### Choose a file format

| Format | Contains |
| --- | --- |
| `.clay` | Editable scene, including submodels, layers, masks, brushes, textures, saved cameras and reference images |
| `.brush.json` | One brush preset |
| `.brushes.json` | A brush library |
| `.obj` | An exported mesh, including supported quad faces and face groups |

Older projects containing the removed Human head primitive open with their saved geometry as ordinary sculpting meshes.

Undo history and your live view are session-only. [Save a camera](navigation.md#roll-and-saved-cameras) to keep a particular view in the project. [Workspace preferences](workspace.md#where-preferences-are-stored) save separately.

## OBJ import

### Example: import the sample pyramid

1. Download [pyramid.obj](../examples/pyramid.obj), or use `docs/examples/pyramid.obj` from a checkout.
2. Open **Project → Import → OBJ…**, browse to the model, and choose **Import OBJ**. **Submodels → Import OBJ…** is also available; you can enter its path in **OBJ path** before opening that picker.
3. Wait for the new submodel to appear. Use the original sphere's eye icon to hide it when inspecting the pyramid.
4. Save a `.clay` project to keep both models, or undo the import.

![Imported pyramid on its own with the original Sphere hidden and the pyramid selected in Submodels](../images/obj-import.png)

*The sphere is hidden, not removed. The imported pyramid has a quad base and four triangular sides.*

### What import preserves

| Preserved | Not imported |
| --- | --- |
| Coordinates, scale, winding, shared vertices | Supplied normals |
| Face-corner UVs, opaque vertex colours | Material libraries and image assignments |
| Triangles, quads and OBJ face groups | Free-form geometry |

Explicit points (`p`) and lines (`l`) can also be imported as isolated vertices and loose edges. A line must contain 2–256 vertices.

Import does not center, resize, or weld the mesh. Multiple OBJ objects combine into one submodel, named from the filename. The current project path and existing models stay unchanged. Import is cancellable and creates one undo step.

### Polygon and group support

Simple planar polygons with up to **256 corners** are triangulated, including concave shapes. Triangulate non-planar, self-intersecting, or degenerate polygons in your source app; errors identify the line.

Positive/negative indices, UV/normal index forms, comments, line continuations, and UTF-8 names are accepted. Trailing NUL padding is accepted. Normals are regenerated. OBJ `g` names become full-weight vertex groups; if a face has several groups, the first supplies its color. Long names receive unique shortened versions.

### Import limits

Maximum **128 MiB**, **64 groups**, and **64 scene submodels**. Vertex and triangle counts use the active [Mesh capacity settings](workspace.md#change-mesh-capacity), defaulting to **1,500,000 vertices** and **3,000,000 triangles** after triangulation. Save higher limits and restart before importing a larger mesh. Errors and cancellation leave the original scene intact.

## Export an OBJ

**Check the path in Project first.** OBJ export changes the extension of that path to `.obj` and overwrites any existing file there without asking. For example, exporting from `moon.clay` replaces `moon.obj`.

1. Save the editable project. To keep an existing OBJ, move it or use **Project → Save as…** to give the project a new name first.
2. Select the submodel and subdivision level you want to export. Apply the Thickness modifier first if you want the shell included.
3. Choose **Project → Export → OBJ**. Check the status message for the exported path.

### Painted materials and OBJ

OBJ export stops if the mesh has painted materials. Use [PLY for vertex colours or Blender for layered materials](materials.md#exporting-paint). Keep the `.clay` project for editing.

## UV and texture exchange

OBJ preserves current face-corner UVs. If topology edits made them out of date, unwrap the mesh again before exporting. [Export texture images separately](textures.md) as PNG or EXR. For a scene with materials and texture files, see [OpenUSD and FBX export](texture-export.md#export-to-maya-cinema-4d-and-other-dccs).

SketchOtter reads `.clay` format versions 1–14. It chooses the save format based on scene content, including sculpt layers, snapshots, smooth levels and transparency. Older releases may be unable to reopen newer saves. Keep an original copy if you need to work across releases.

## Recovery saves

### Example: make a recovery checkpoint

1. Make a small sculpt edit and release the pointer.
2. Open **Settings → Recovery saves…**.
3. Click **Save recovery now** and wait for the copy to appear.

![Recovery controls showing automatic saves, retention, a manual save button, and a Recover button](../images/recovery-dialog.png)

*Recovery protects unsaved edits without changing your normal save path.*

### Choose the schedule

| Setting | Default | Range |
| --- | --- | --- |
| Automatic recovery | Enabled | On / off |
| Interval | 2 minutes | 1–60 minutes |
| Retained copies across projects | 5 | 1–20 |

Copies include the full project, including never-saved work and references. Saving waits for strokes, drags, transforms, and background mesh operations to finish. Unchanged content does not consume another version.

### Restore a copy

After an interruption, choose a retained copy at startup or open **Settings → Recovery saves…**. The newest copy appears first.

1. Choose **Recover** beside a copy.
2. Handle any Save/Discard/Cancel prompt for your current work.
3. The restored project opens as `recovered.clay`. Choose **Project → Save as…** and a new filename to keep it separately from the original.

**Continue without restoring** leaves the copies available. Saving a project successfully, or deliberately discarding it on New/Open/Quit, clears that session's copies.

### Find recovery files

Copies live beside the active preferences file, in its `recovery/` directory. New installations use `~/.config/sketchotter/recovery/`, `$XDG_CONFIG_HOME/sketchotter/recovery/` when set, or `%APPDATA%/sketchotter/recovery/` on Windows. Existing `clay-form` storage remains supported. See [data locations](workspace.md#where-preferences-are-stored). Recovery preferences are global, independent of workspaces.

If a recovery save fails, earlier copies remain available and an error stays visible. The app retries at your chosen interval. Save your project normally to a working destination before continuing.

## Diagnostic bundles

**Keep diagnostic bundles private.** New exports remove texture working-file links from every stage. Older bundles may still contain those paths. Even a new bundle can reveal artwork, names and other local paths. The bundle can also contain embedded references and system details. To report a problem, reproduce it on a disposable project with no private assets or external file links. Share only the information needed through a private channel. [Reporting guidance](../../SECURITY.md).

1. Finish any active edit or mesh operation, then choose **Settings → Export diagnostic bundle…**.
2. Check the number of undo and redo stages. **Lowering history limits here can immediately remove stages.** Leave the limits unchanged to keep your current history.
3. Enter a **new folder path** inside an existing folder. Choose **Export locally**. Nothing is uploaded.
4. Read `README.txt` first. To restore an edit, open the corresponding `.clay` file and use **Save as…** to keep a separate copy. Opening a stage resets live history.

### What the bundle contains

| File | Purpose |
| --- | --- |
| `README.txt` | Environment, current history position, labeled transitions, settings highlights, missing evidence and restore instructions |
| `manifest.json` | Schema version, chronological stage indices, stable edit IDs, retention/eviction counts, current settings and settings captured at each edit boundary |
| `stage-NNN.clay` | Each retained geometry stage, ordered oldest to newest, including the current stage and available redo stages |

The current stage includes the project. Treat every stage as sensitive, even if you unassigned an image before exporting. Other stages preserve geometry, masks, visibility, groups, submodels, primitive recipes and subdivision levels. They use the brush library and symmetry captured at the indicated edit boundary; their earlier reference images are unavailable.

`transitions[i]` describes the edit from stage `i` to `i + 1`. Its settings include brush/preset/alpha, pressure configuration, stroke mode, symmetry and topology/remesh policy. Sculpt strokes additionally record the effective brush and first effective dab's pressure/invert state. View/input state is recorded when available from the UI; background mesh operations retain the settings at launch. `current_settings` is separate from this historical evidence. Undo and redo do not restore brush or view settings.

Guided retopology diagnostics include the current method, target, selected guide IDs and constraint settings in `current_settings.view_input.guided_retopology`. `last_guided_retopology_attempt` retains the settings and source signature from the latest Preview attempt, including a rejected attempt that created no history entry. This remains separate from the current controls if you change them after a failure. The saved stage contains the path geometry; opening it does not restore these session-only controls. Older exports may contain the paths without recording which guides were selected.

Brush, symmetry and view changes are outside geometry history. Their intermediate changes and changes during a continuous edit are not reconstructed. The manifest explicitly distinguishes unavailable settings from defaults used to open a legacy stage. The retained branch is ordered by edits, not by undo/redo button clicks. It contains no full input sample stream, replay timestamps, evicted steps or discarded redo branches. New/Open clears live history; increasing retention cannot recover earlier evictions.

Export leaves the project’s save state and undo history unchanged. Existing files or folders are refused. A failed export removes the new incomplete folder. Output is limited to **128 MiB per file** and **512 MiB total**; exceeding a limit fails with an explanation. Normal `.clay` projects remain unchanged and do not contain history.

The bundle includes app version/source build identity, OS family/architecture, available renderer/backend/GPU/driver information and an input-device category. The environment summary omits project and device paths. This does not guarantee that the project data is anonymous. Up to 32 recent application-command/mesh-job warning categories and the current recovery-error category are available; detailed error text and a full log are not collected.

For tooling, `sketchotter::diagnostics::load_manifest` checks the schema version, indices, transition ordering and stage filenames. Load individual stage files with the normal validated project loader. Consumers must reject unsupported manifest versions.

## Related guides

[Submodels](submodels.md#submodels) · [Brush presets](sculpting.md#save-presets-and-brush-icons) · [Workspace](workspace.md)
