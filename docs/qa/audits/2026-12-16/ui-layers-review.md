# Independent workspace, sculpt-layer and reference-plane review

Reviewer: `/root/qa_behavior_review`, 16 December 2026. Read-only source review;
no source edits, builds, worktrees, desktop interaction or GitHub mutations.

## Revisions and routing

Authoritative metadata: `metadata.json` in this directory. Remote main examined:
`b4ca3b0aa8c560b8b5aa25c271b0d10a7aeeed7f`.

| PR | Original diff inspected | Review routing |
| --- | --- | --- |
| #244, merged | `24edb0ffe4a4e6b79c54390a2c0f1f2795a0f225` → `7b878845e764796adce81dacb998198ae4ad0545`; merge `a4c24ff594a80964f6979475ee8f10d4164c8d79` | UX, visual and PR; reproduction for the reported workspace/interaction fixes; mesh/solver not applicable to this UI slice |
| #251, merged | `a4c24ff594a80964f6979475ee8f10d4164c8d79` → `1941f0eef319eb1aaaea6e8b5fb67ef499441cc3`; merge `667139723fa5c2bd0a30d9078e92f9e14138ff53` | UX, visual, PR and mesh/history/persistence; reproduction for specific reported defects; solver not applicable |
| #248, draft/open | Merge base `97d2de2b830fe1f1c64fb49363c1814ffaa32641` → `9f36e4e97696ad677efc3b642160e3893a678c7c` | UX, visual and PR; persistence and nonmutation checks relevant, but planes are not mesh edits; no retopology solver review |

Applied current repo AGENTS.md, docs/qa-workflow.md, and the UX, visual, PR and
mesh-contract skill instructions. Actual user-task execution remains unperformed;
static review does not count as a completed live UX review.

## Disposition

No confirmed new blocking runtime defect identified in the paths inspected.
This is not full artist acceptance. One focused layout concern remains suspected
and is described below. Historical visual assets do not establish final-head
appearance. The parent separately verified successful CPU/GPU GitHub checks on
the exact heads (`ci-status.json`); those were not rerun by this reviewer.

## #244: workspace usability

Inspected toolbar/short-layout changes; editable header search and IME/Enter/Escape
handoff; compact sidebars and Tube dock tracking; custom fixed/shortcut surfaces;
pin/dock scrolling; viewport sublayer placement; operation notices; semantic theme
and contrast logic; Join/Retopology feedback; Bake comparison Escape preservation;
related workspace/search/customization/control tests and design notes.

The header forwards committed input into the existing search rather than a
second command engine. Compact menus identify actual panel contents. Pin/dock
chrome is outside menu-body scrolling. The added long-menu test actually scrolls
the first item out of view and clicks the stationary Unpin action. Background
reset tests verify active-workspace-only persistence and no geometry/history
change. Bake Escape test checks pointer identity of the candidate/review and a
running export, rather than merely checking a closed boolean. Workspace tests
include 640×480 and increased UI scale, with real pointer input.

Compared the relevant search/menu/theme/customization files against remote main;
these paths are unchanged there. No confirmed persistent defect found.

Actual image inspection: extracted and viewed retained
`docs/validation/ui-discoverability/workspace-small.png` and
`workspace-compact-search-cut.png`, saved in this report directory as
`workspace-small.png` and `workspace-compact-search.png`.
The small image has four toolbar rows and two help/status lines; search shows
legible results and bottom actions. However the accompanying README states
baseline `c02f0b0e`, and images still say CLAY FORM/use button-only Search. They
predate #244's header and short-layout work. They establish historical problems,
not final-head validation. PR-body/research claims of newer inspected captures
are historical claims, not images reviewed here.

Remaining checks: reproduce the short/scaled default workspace and a customized
layout with long menus on current main; inspect the final two-row short toolbar,
IME input across more than one composition frame, modal-over-viewport input and
pen contact release. No need to repeat all green CPU/GPU CI merely for this review.

## #251: native Sculpt Layers, presets and Restore Shape

Inspected layer-command routing and compatibility gate, topology Bake modal,
supported brush selection, ordinary viewport stroke integration, live stroke
rollback/commit, strength draft/finish/cancel, base-versus-layer destination,
snapshot capture/recall and stable identity allocation, project-version selection,
Restore Shape blending and readiness, session-only brush persistence, UI source/
destination forms and workflow navigation. Read the relevant document/app/UI
regression bodies and assertions, including ordinary viewport paint/Undo,
per-submodel scope, stale connectivity rejection, recording-off base editing,
first/final-layer deletion, save/reopen, masks/hidden faces and old-format migration.

Useful coverage: live geometry previews do not serialize as committed strokes;
finished strokes record one history entry; hidden/zero-strength selections pause
recording and subsequent supported strokes edit base; Undo/Redo disarm recording;
new shapes use original model/topology rather than current layer-stack identity;
old anchored shapes retain the conservative lineage policy. Independent preset
recall changes only matching stable layer IDs. These are supported by actual test
assertions, not just PR prose. Tests deliberately assert successful deformations.

Confirmed evidence/prose discrepancy (nonblocking documentation follow-up):
PR body says frozen shapes require the original layer stack and save as v10;
final head's `src/document/shape_snapshots.rs:141` writes `stack_anchor: 0`,
`src/sculpt/project.rs` chooses v12 for new independent shapes, and the scoped
roundtrip regression explicitly permits selection after Bake Visible/new stack.
The current user guide correctly documents topology identity and format 12.
Update the historical PR summary if it is used as release/acceptance guidance.
This is not a demonstrated runtime compatibility defect. The actual final-head
behavior persists on remote main.

Actual image inspection: viewed both retained
`docs/validation/restore-shape-compact-left.png` and
`restore-shape-compact-right.png`, extracted into this report directory. Both
800×720 images show visible Record controls and a separate Restore Shape window
clear of the selected sidebar. They also say recording-off requires choosing a
layer, unlike final-head base-editing behavior. Their validation note references
baseline `aa6b591...` and historical runs. Do not treat them as proof of final-head
wording or recording semantics.

### Suspected issue requiring a rendered check

`src/ui.rs:935-948` on both PR head and current remote main creates the Restore
Shape window with `collapsible(false)`, `resizable(false)`, constrain-to-viewport,
but no vertical scrolling or max-height strategy. The retained normal compact
window body is already roughly 400 points high; hidden/zero-strength recovery,
long source names or increased UI scale can add height. At 640×480 the toolbar
and operation strip leave less than this for the viewport.

Trigger to try: 640×480 (then scaled UI), choose Restore Shape, select a hidden
or zero-strength recording destination, and attempt source/destination recovery
and Manage shapes and layers. Potential impact: bottom recovery/navigation
controls unavailable while the noncollapsible window occupies most of the canvas.
Suggested fix if confirmed: height-bounded scrolling while preserving source and
destination feedback. Existing workflow tests use 800×720/1400×1000; they do not
resolve this short-height question. Not classified as a confirmed defect without
rendered evidence; parent notified for an inexpensive existing-app/capture check.

Remaining acceptance: actual final-head capture/base-edit/recorded-layer flow;
short-height recovery; dense mesh responsiveness; real pen pressure/contact and
stroke cancellation; reopening a representative artist file. Existing source
tests and historical screenshots do not cover every one of these.

## #248: signed scene reference planes

Inspected scene-plane basis/placement serialization and validation, projection
and inverse hit mapping, angular opacity, perspective opt-in/eye clipping,
perspective tessellation, compositing, pointer drag/move/resize/rotate/cancel,
screen-reference coexistence, layout controls and native file-chooser integration.
Read plane view/camera inversion, real pointer arrangement, save/reopen,
input-pass-through, native async picker and GPU compositing test bodies.

Useful coverage: all six signed view orientations are distinguished, inverse
coordinates are checked after camera changes, the real drag test verifies
translation/size/rotation/Escape/locking and later sculpt input, and the Vulkan
test requires actual changed canvas pixels while model pixels remain identical
with and without the reference. Native picker tests inject async responses and
verify cancel, stale response, corrupt/wrong files, capacity and Unicode paths.
These are meaningful behavior checks; the injected native responses do not test
actual Zenity/KDialog/rfd desktop interactions.

No confirmed runtime defect found in those paths. No accessible newly retained
reference-plane images were identified from the PR diff, and no current plane
render or native picker was operated in this review. The existing screen-pinned
reference illustration does not validate signed-plane appearance. The draft
also predates merged workspace and layers work. Coordinator refresh: GitHub now
reports it mergeable and read-only three-way inspection found no conflict markers.
The original head's passing CI still does not establish integrated behavior on main.

Remaining checks: validate integration with current main, then inspect all six asymmetric
drawings and transitional angles, perspective camera/roll/pan, PNG transparency
and clay occlusion, mixed screen/scene overlaps and numeric placement at compact
width. Exercise actual native Cancel/failure/fallback on supported desktops and
physical pen placement versus sculpt input. Reference edits intentionally remain
outside sculpt Undo; verify Escape/reposition affordances rather than expecting
sculpt-history Undo to restore a completed reference drag.

## Coverage limits

This was independent focused source-and-evidence review, not execution of the
full application. No new tests were run. Not every pre-existing helper or every
test body in these large PRs was exhaustively audited; inspection concentrated
on changed behavior, integration gates and regressions named above. No claim is
made about physical devices, native dialogs, production dense models, unseen
final-head captures or the resolved combination of unmerged branches. Leave those
QA dispositions pending/blocked where their acceptance criteria require them.
