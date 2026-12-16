# Independent usability review — PR246, 693cd1c

Reviewer: /root/qa246_ux. Read-only source review using review-sketchotter-ux and review-sketchotter-visually, docs/ui-design.md and root docs/qa-workflow.md. User has separately reported a successful basic manual test but found the flow very unintuitive. I have not attempted the native task or inspected runtime images. The temporary harness I supplied has not run: no runtime UX/visual pass is established by this report. These are source-grounded usability findings, not alleged runtime failures.

Task: “Export my painted model's textures so I can use them in another renderer.” A first successful export should require choosing what to export and a destination, with a clear list of the actual files. Advanced recipe authoring should be optional.

## Changes to make before accepting246 usability

1. **High: make export discoverable as an action and separate image scope from model scope.** src/ui/uv.rs:314–319 places a collapsed Export texture set after the default-open Project image library, whose selected-image and assignment controls can be long. src/ui/uv/library.rs:302 provides a separate Export selected image task. Set export reads assigned images on the active model, regardless of selected library asset (src/ui/uv/texture_set.rs:17–19). A library-first route encourages the wrong mental model and hides the first step. Add a direct “Export model textures…” entry/action that reveals a focused exporter, headed “Textures for [model]”; list the actual assigned source image per output. Keep “Export selected image” explicitly scoped and distinct. Do not export whichever thumbnail happens to be selected.

2. **High: lead with outputs and destination, move naming/packing into optional detail.** src/ui/uv/texture_set.rs:24–25 starts with filename-token syntax;29–101 requires map-name/source/format/resolution/packing authoring. The default recipe exports only base colour (src/persistence/texture_set.rs:109–123). A user with painted scalar maps gets neither an obvious “all assigned maps” starting choice nor a source summary. Start with available assigned maps and straightforward inclusion controls, retain compatible PNG/EXR defaults (float input must stay EXR), then destination and resolved-file summary. Place custom filename pattern and RGBA packing under advanced output settings. Preserve existing recipe serialization/export semantics; changing layout need not change the backend.

3. **High: provide destination browsing and explain new-folder semantics before failure.** src/ui/uv/texture_set.rs:120–121 and src/ui/detail_bake.rs:249–250 expose manual path fields only. Users must know a valid path and that the final directory must not already exist. Use a folder chooser for a parent directory plus a proposed new export-folder name, or a chooser flow that explicitly creates a new child name. Show full resolved destination and a concise explanation that existing exports are preserved. Keep the editable field for power users; cancellation of the chooser must leave state unchanged. Prefer the existing platform dialog abstraction; scope any new directory-picker support explicitly rather than inventing filesystem behavior.

4. **Medium: label output controls and keep summary/actions close.** src/ui/uv/texture_set.rs:39,53,59 use id-only combos, so source, format and size roles depend on selected text. The complete eight-output editor precedes destination, plan and export (lines26–131), requiring repeated travel through optional detail. Give visible “Source”, “File format” and “Size” labels; collapse individual output details behind summaries such as “Roughness · roughness.png · 32×32”. Keep destination/export and progress/cancel reachable as the editor grows. Reset should clearly identify the recipe scope; preserve authored images and paint destination. Compact/full-library reachability still needs actual testing.

5. **Medium: combine the detail-bake export decision with a visible recipe summary.** src/ui/detail_bake.rs:251–263 offers Export bake candidate and Export bake + texture set, but the latter depends on a recipe edited in another window and only explains that link on hover. Show “Bake maps only” / “Bake maps + assigned textures”, the included maps, and a visible “Edit texture outputs…” route. An invalid recipe should offer a direct repair path and should not block bake-only export. Keep the reviewed candidate and normal/displacement/AO conventions unchanged. This portion should align with252's unified Textures navigation rather than duplicating a new workspace in246.

## Smaller actionable finding

**Enabled duplicate Export while busy (source-confirmed; runtime probe pending).** src/ui/uv/texture_set.rs:23 disables recipe editing but still computes plan inside the disabled closure;131 draws Export outside that scope and checks only nonempty path. A valid busy export therefore retains an enabled start action; app start_texture_set_export safely rejects a second job. Disable Export while busy and explain why; keep Cancel available. This is a misleading action/state defect, with backend protection present, not evidence of corrupt output.

## Scope recommendation

For246: improve the focused exporter itself—source clarity, simple assigned-map selection, optional advanced recipe controls, destination interaction, visible control labels/summary, and busy-state correctness. Avoid rewriting persistence or export pixel math during usability work.

For252: own the unified Textures entry, direct Export navigation, discoverability from other tools and Bake/Export routing. Coordinate labels and direct reveal hooks now; perform the full compact navigation/task pass on252 after dependencies merge. Do not claim252 resolves these246 findings without inspecting its actual exporter.

“Recipe retained in preferences” is accurately stated, but there is only one working recipe here, not a named preset library. Do not promise saving/switching named export presets unless that separate feature is implemented. It is lower priority than a clear first export.

## Acceptance checks for the resulting UI

- Starting with colour plus roughness/metallic assigned to a disposable model, find export, identify source model/images, choose outputs and a new destination, export and inspect files without learning filename tokens.
- Select an unrelated library image and verify the set still clearly exports the named model's assignments.
- Try float input, no assignments, mismatched packed sizes, invalid names and existing destination; show actionable feedback and recovery without changing the project/history.
- Create an advanced RGBA/custom-size recipe and verify the summary matches actual files; test Reset and preferences round trip separately.
- Start a slow controlled export, verify start/edit controls disabled and Cancel reachable; cancel leaves no completed bundle or edited document.
- Verify compact/scaled windows with multiple outputs using actual clicks and inspected captures; verify the complete Bake+texture workflow on252 integration.

Physical pen, keyboard/screen-reader behavior, production assets and fresh merged-main acceptance remain untested.

## Implementation follow-up

Main5eccd23 was merged in fa9fa82, retaining the generalized scalar selection helper, all export jobs, and both scalar/export regression tests. The focused exporter is reachable from Textures and the library; it lists model assignments, lets users include available maps, chooses PNG/EXR for newly added outputs according to precision, and displays destination/files/actions before optional advanced output editors. Source, File format and Size are labeled. Busy controls are disabled.

Shared destination controls provide an asynchronous parent-folder chooser, new child-folder name, resolved path and editable full path. Cancel is a no-op. A late selection cannot change a running export’s destination. Bake export shows bake-only and bake-plus-textures choices, recipe contents and an Edit texture outputs route. Existing export encoding and transaction code is unchanged. No competing Textures workspace was introduced; PR252 still owns unified workspace navigation.

Independent post-implementation source reviews: /root/qa246_source and /root/qa246_ux. Both found the source changes address the reported issues; UX reviewer’s late-picker and stale-guide follow-ups were fixed and re-reviewed. Controller regressions cover cancel, requested-mode updates and late selection. Their source was reviewed; execution is not yet established.

The earlier full test compilation at693cd1c was stopped by its RAM guard. No test execution or runtime capture pass resulted. This follow-up uses a guarded type check while no app is running; its final result is recorded separately. Actual native chooser interaction, small/scaled-window reachability, new UI task completion, physical pen and production-asset acceptance remain pending. The app must not run alongside local QA; no new app was launched during implementation.

Final local validation: `cargo check --offline --locked --lib --tests -j 1` with shared target/cache, package debug override and guarded lock passed in58.61s. This type-checks test code; it does not execute tests. See [command/result](texture-set-usability-2026-12-16-typecheck.json) and [final output](texture-set-usability-2026-12-16-typecheck.txt). `git diff --check` also passed.
