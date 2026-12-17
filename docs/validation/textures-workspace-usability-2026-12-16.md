# Textures workspace usability review — 16 December 2026

PR #252 now integrates main `87073ea` (including accepted #246/#249) and targets main. Its original workspace commits remain in history. This review covers navigation and disposable small fixtures, not production bake-quality, physical pen, screen-reader or cross-platform acceptance.

## Findings implemented

- Preserve the current folder picker, editable child folder, destination validation, assigned-image names, file plan and advanced recipe settings inside the unified Export page.
- Use the same export preparation for menu, painting-page shortcut, Export tab and Continue to Export. Scalar-only assigned maps get a useful initial recipe; custom recipes survive navigation.
- Make Edit texture outputs scroll to the editor, including in compact windows. Give baked-map and model-texture destination controls separate egui scopes.
- Remove the duplicated project image library introduced by the merge.
- Show missing-image guidance before disabled map choices; disable Include all assigned maps when there are no assigned images.
- Keep full-resolution validity inspection guidance visible; move secondary limits and persistence notes into a collapsible section.

## Evidence

Independent reviewers `/root/qa252_source` and `/root/qa252_ux` inspected the complete diff and the affected task flow. The UX reviewer also inspected the actual full/compact rendered captures. Source-only review was not counted as interaction evidence.

Raw command output, captures and memory-guard records are in `/tmp/sketchotter-252-usability/evidence/`. The first broad test compilation was interrupted after memory pressure. The successful reduced compiler workload uses one job, no application test debug information and 512 codegen units. GPU interaction checks use software Vulkan with two software-renderer threads. The first end-to-end attempt exposed a mistaken test control label; the product label was verified and the test corrected.

Final results and remaining limitations are recorded in `docs/qa/evidence/session-consolidation/historical-records/textures-workspace-integration.json`.

## Final focused results

At source revision `c56db4d`, all 19 selected checks passed: three workspace task tests, nine bake-controller checks, three folder-result checks, menu/search discovery, export snapshot/history, and two software-Vulkan interaction regressions. One manual Blender fixture remained ignored. This is focused coverage, not the full suite.

Selected sanitized raw logs and captures are committed under `docs/qa/evidence/textures-workspace/`. No local build or QA will be left running alongside the morning app.
