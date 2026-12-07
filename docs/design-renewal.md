# SketchOtter design renewal

The goal is a calmer, predictable sculpting workspace, not fewer features. A
theme change isn't finished if an artist still has to guess what is selected,
where a result went, or whether Escape will discard work.

## Work streams

| Stream | First slice | Remaining work |
| --- | --- | --- |
| Artist workflows ([#238](https://github.com/dustyghost/SketchOtter/issues/238)) | Walk core tasks, document failing steps, and make Detail Bake safer and easier to enter. | Fix confirmed blockers in compact/custom docks, selection and visibility, modelling, retopology and export; preserve Tube's connected sections. |
| Workspace presentation ([#50](https://github.com/dustyghost/SketchOtter/issues/50)) | Retain the existing toolbar, docks and preferences while improving the visual system underneath. | Consolidate placement, lifecycle and dismissal incrementally. Retain custom shelves, saved layouts, search, Zen and shortcuts. |
| Theme and components ([#242](https://github.com/dustyghost/SketchOtter/issues/242)) | Establish semantic roles for layered surfaces, text, focus, selection and feedback. Pilot consistent progress, preview and next-action controls in Join Meshes and Guided Retopology. | Migrate remaining panels by workflow. Cover Dark, Light, Warm and saved custom palettes; model/viewport colours and materials are separate. |
| Editing boundary ([#179](https://github.com/dustyghost/SketchOtter/issues/179)) | Give saved cameras a read-only view and typed controller intents. Start a shared modelling operation for desktop and later scripting. | Make a headless editing build with no desktop renderer/toolkit dependencies. Expand explicit scene queries, primitives, transforms, Boolean operations and bounded transactions for the plate-and-cutters example. |
| Scripting ([#139](https://github.com/dustyghost/SketchOtter/issues/139)) | Treat the shared editing API as a prerequisite. | Choose a runtime, bind its operations, and add Run/Stop and examples. No second mutation path and no widget automation. |

## Interaction rules

- One obvious home for each task. Show the current target, active mode, and what
  the next action will affect. A disabled action has a visible reason and a way
  forward where one exists.
- Distinguish selected controls from an immediate action. Make progress, preview
  readiness, blocked actions and errors legible without relying on colour alone.
  Do not repaint diagnostic maps, model colours or the viewport to match chrome.
- Escape belongs to the frontmost control or transient surface. Closing a
  comparison must not discard its underlying candidate. Preview and Cancel don't
  alter the scene; Apply names one undoable change. Explicit file exports are
  outside scene Undo.
- Preserve specialist controls and shortcuts. Menus supplement shortcuts; a
  pen user shouldn't need modifier keys for a common workflow.
- Use live workspace checks as well as focused tests. A screenshot demonstrates
  layout, not gesture input; simulated pointer input is not a pressure or hover
  test on a physical tablet.

## Viewport background and colour customisation

Today a solid viewport colour already lives in **Customize workspace →
Workspace colours and style → Model view**. Searching for **Workspace
appearance** reaches that section. The name doesn't read as a background
control, and the swatch is mixed in with panel, button and text colours.

- Give it a clearly labelled **Viewport background** control in Appearance and
  a searchable entry under “background”, “viewport colour” and “backdrop”.
  Use the same workspace preference, not a second setting elsewhere.
- Keep solid colours and per-workspace persistence. Show changes live and
  provide a targeted reset without changing the app theme, model/clay
  material, lighting, or other workspace settings.
- Consider optional **Solid / Gradient** with top and bottom swatches and a
  few useful neutral presets. Keep existing saved solid colours compatible
  and make gradients optional, not a default forced on existing projects.
- Check marker, grid and wireframe legibility against very light and dark
  backgrounds. Don't let this silently change bake diagnostic colours,
  scene materials or exported maps.

**Candidate for the visual check:** Frame the same primitive dimension controls
and selection guides on the bundled Light and Dark backgrounds. At the source
colour level, the existing teal, purple and amber strokes contrast only
1.02:1, 1.23:1 and 1.06:1 against Light, versus 10.19:1, 8.17:1 and 10.59:1
against Dark. Marker fills and label backing are already dark; this is a reason
to check exposed lines in a real frame, not a measurement of the rendered UI.
If they blend into the backdrop, test a contrasting outline or backing stroke
without changing their semantic colours or hit targets.

## API contract for future scripting

The desktop interprets gestures, renders tool state, opens pickers and presents
feedback. It should read simple view data and submit typed intents, not drive
document internals. Reusable editing operations don't take an egui context,
window, GPU, file picker or a desktop shortcut.

Keep authoritative validation, stable target identity, document mutation,
result revision and Undo in shared code. Desktop-only modal or gesture locks
belong in its adapter, not in the script-facing interface. A stale target or
result must fail explicitly without mutating another model. Distinguish editing a
document from desktop-only actions like recalling a viewport camera. A saved
camera's current unique name is not a durable ID across rename or name reuse;
do not promise stable script references for it until identity is designed.

Before bindings, prove that the same actions and failures apply through desktop
and headless paths. Successful multi-step script edits should commit one named
transaction; cancellation or failure leaves the scene and history unchanged.
Validate data and capacity once in the shared entry point. Keep files, runtime
choice, permissions and cancellation limits explicit and separately documented.

## Acceptance walkthroughs

| Task | Check on a disposable scene |
| --- | --- |
| Start, save and reopen | Fresh preferences; first sculpt; Save As; cancel dirty replacement; reopen and restore. Compare normal, narrow and scaled windows. |
| Sculpt, mask and visibility | Pen brush → Shift Smooth → mask visible/through → hide/show → Undo. Exiting a dialog with a contact held never adds a stroke. |
| Model and repair | Select face and extrude; switch component type; preview, cancel, apply and undo. Blocked edits explain the missing selection or subdivision constraint. |
| Guided retopology | Preview valid and rejected inputs, change source/settings, and verify no stale Apply. Cancel preserves source; Apply creates an identifiable result. |
| Bake and export | Missing UVs point directly to UV Layout; detailed source to lower target; inspect 3D, close with Escape, then export the same candidate. Compare display limit against exported dimensions and find the completed folder. |
| Tube and custom workspace | Insert stays in one section, Add branch previews the attachment, selected section owns its controls, and the junction remains editable. Re-dock at the narrow breakpoint, restore the workspace, use Search/Zen. |

Check the default 1440×1000 workspace, just above and below the 960-point compact
breakpoint, and a small 800×720 window at increased UI scale. Verify all bundled
themes and a custom palette. Physical Huion hover, pressure and contact at
panel/viewport boundaries, plus native dialogs on Windows/macOS, remain manual
acceptance. Keep each PR small enough to test through one coherent workflow.

## First review checkpoint

The initial patch was built and exercised against the current main baseline.
Offscreen workspace checks passed at 1280×900, 800×720 and 640×480. The
standard-size check sculpted, undid/redid, saved and reopened a disposable
scene; the compact checks exercised Project, Search and Zen. At 640×480 the
viewport still competes with several rows of toolbar and help text. Make that
a shell-layout priority rather than making every control smaller.

Focused checks passed for saved cameras, the named controller intent, theme
contrast and saved palette switching, Join/Retopo action styling primitives,
Bake Escape/export and UV readiness, modelling replacement with Undo and
rejected edits, and the existing Tube chart interactions. A full GitHub CI
run, physical Huion, and native cross-platform checks are not established by
this checkpoint. Continue with compact/custom docking and a discoverable
background control before expanding the theme migration to more panels.
