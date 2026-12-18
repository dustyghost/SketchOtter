# Independent texture PR audit — 16 December 2026

Reviewer: `/root/review_texture_prs`. Read-only code/evidence review; no Cargo,
Blender, desktop or physical-device checks were executed. This is not complete
UX/visual acceptance. Skills applied: PR, UX, visual, and edit/persistence-contract
review. Reproduction is not applicable unless a concrete defect is identified;
retopology-solver comparison is not applicable to these changes.

## Exact scope

| PR | Reviewed merge base | Reviewed head | Routing |
| --- | --- | --- | --- |
| #246 | `97d2de2b830fe1f1c64fb49363c1814ffaa32641` | `6dc72bff7fcc61b0b15cb075486f3d7ea1c1217b` | PR, UX, visual; project/history preservation subset of mesh-contract review |
| #249 | `b4ca3b0aa8c560b8b5aa25c271b0d10a7aeeed7f` | `063633c71249a0a87d4c5f6dc2c34c2333dd8f07` | PR, UX, visual; paint-channel/history preservation subset |
| #252 | `3fe70a43ef2a450244cb604e1d01c789a116c4b7` | `18229c6ac9dc535cacc8cd351adc4c486fc4e6ac` | PR, UX, visual; candidate/project preservation subset |

Diffs were obtained from the verified local refs. Changed-file snapshots are
retained under `/tmp/sketchotter-qa-review-2026-12-16/{246,249,252}/`, with unified
diffs in adjacent `pr-N.diff` files. Current remote main is `b4ca3b0...`.

## Findings

No confirmed code defect identified in the inspected export, scalar-authoring,
AO, source-selection and workspace control paths. This disposition concerns
source/test design; it does not assert that the artist tasks were performed.

### #246: export recipes and AO

Reviewed filename restrictions/case-insensitive duplicate detection, required
assigned sources, native/custom dimension checks, float-to-PNG rejection,
independent packed RGBA values, linear versus sRGB conversion, cancellation and
transaction cleanup, background completion, project-preserving export dispatch,
AO work and memory bounds, source/occluder selection, and artist controls.

The new independent packed writer avoids generic EXR alpha association. The
resampling path distinguishes premultiplied image coverage from independent
scalar packing; tests contain nonuniform and transparent samples rather than
only constant opaque images. New-directory creation and Prepared::Drop protect
pre-existing exports and remove owned incomplete files. Late cancellation is
checked by BackgroundJob::poll, so the UI finishing a prepared result does not
bypass an already requested cancellation.

Historical evidence in `docs/validation/texture-set-2026-12-08/README.md` documents
synthetic Blender checks, exact ORM channel values and AO illumination behavior.
Those are recorded prior runs, not checks repeated in this audit. The document
explicitly excludes production assets, production 4K AO and UDIM support.

Remaining acceptance: perform recipe editing and export/cancel on the exact head
at compact size; inspect real AO and nonuniform packed exports on a representative
asset; validate importer setup and exported pixels; obtain current CI. Test the
new-directory failure path and no project/history change through the real UI.

### #249: scalar painting

Reviewed independent channel capture/selection, scalar startup inspection mode,
external scalar reload format restrictions, texture previews, assignment actions,
channel-specific messages, numerical export evidence and added GPU/control tests.

The new regression actually changes image state, checks one history entry,
checks other image channels unchanged, and performs exact Undo/Redo. The Vulkan
pixel test distinguishes Lit from unchanged Unlit color output. These are useful
contracts but do not by themselves establish pen feel or discoverability.

The Blender report documents 1,024 opaque scalar samples and explicit Non-Color
bindings, and correctly disclaims matched rendering or other DCC compatibility.
No contemporaneous feature-specific screenshot artifacts were found in the
tracked scalar validation directory; the README is the retained evidence there.

Remaining acceptance: run the real Roughness/Metallic create, paint, sample,
Fill, Undo and Make independent flow on the exact head, inspect a moving studio
highlight, and check compact controls plus physical pen behavior. Recheck exact-
head CI rather than accepting the PR body’s historical verification statement.

### #252: unified Textures workspace

Reviewed its own workspace/navigation changes separately from inherited #246 and
#249. Source selection is explicit and readiness explains missing UV/source or
invalid target conditions. Source identity checks clear unsafe selection after
model/target changes. Review Escape closes the child comparison without the
Cancel command that discards the candidate. Standalone baked-map export is
separate from recipe validity and therefore does not require base colour.
Tests cover full/compact entry points, retained model/image destinations and
comparison Escape with a running export.

Integration hold: the target is `integration/textures-pr-dependencies`, not main.
Do not merge into that temporary base. Land dependencies, rebase/retarget, resolve
the shared Escape fix with merged #244, then repeat affected source-selection,
export and Escape checks and CI on the resulting commit. This is a documented
integration requirement, not a newly discovered product defect.

Remaining acceptance: attempt all four tabs at 640×480 and a normal window,
create a bake from an explicitly chosen source, inspect/close/reopen comparison,
export maps with no assigned base-colour image, and verify a completed export can
be found through Open folder. Existing older bake screenshots cannot establish
this new workspace layout.

## Limits and disposition

Source/test review: no blocking implementation finding identified.
UX and visual acceptance: incomplete; no running task was attempted and no new
feature image was inspected in this audit. No fresh Rust/GPU/Blender test pass is
claimed. Physical pen/platform acceptance and representative-asset tests remain.
GitHub CI state is to be checked by the coordinating agent. No GitHub comments,
issues, status changes or branch mutations were made.

## Coordinator CI update

Fresh GitHub head-associated CI results are successful for every PR in this
report; see ci-status.json and status.json. This supersedes pending-CI wording
above. These are verified remote results, not tests rerun locally. Resulting-head
CI remains required after integration or any code change.
