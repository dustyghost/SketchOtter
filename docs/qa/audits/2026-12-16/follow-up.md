# QA follow-up implementation

This follows the [nine-PR audit](README.md). Findings below retain their original
audit IDs; this note records subsequent actions rather than rewriting history.

## A1 — texture guide conflict resolved

[PR #246](https://github.com/dustyghost/SketchOtter/pull/246) now merges current
main and resolves the guide conflict. Commit `026a6fd` preserves 4096² export,
1024² display sampling, existing work/memory limits and the separate 1024² AO
constraint. Independent review verified that original AO/export code deltas
remain intact and the shared comparison-Escape handler/test exists once.

The update and progress QA record were published at
`693cd1c8d5b705eabcfc3c2426fba004cabb6d37`. Fresh
[CI](https://github.com/dustyghost/SketchOtter/actions/runs/49875544650) and
[Native packages](https://github.com/dustyghost/SketchOtter/actions/runs/49875544633)
both passed on that exact head. The PR remains draft for its recorded acceptance gaps.

## A2 — Sculpt Layers description corrected

[PR #251](https://github.com/dustyghost/SketchOtter/pull/251)'s description now
matches the merged behavior: recording-off edits the base, new shape snapshots
use original model/topology identity independently of the current stack, older
anchored snapshots retain their compatibility restriction, and new independent
snapshots/submodel presets use format 12. Existing runtime behavior was not
changed by correcting the description.

## A3 — short-height Restore Shape defect confirmed

At main `b4ca3b0`, the new actual-interaction test failed with
`Unreachable Show recording layer at scale 1` at 640×480. The retained Vulkan
capture was actually viewed by the coordinator and shows recovery controls
clipped below the physical window. The concern is therefore confirmed, rather
than merely inferred from source.

[PR #253](https://github.com/dustyghost/SketchOtter/pull/253), commit
`67753acd491963936a642bc04f32ae8bde33582a`, adds height-bounded vertical
scrolling and a regression using real recovery and Manage clicks at 100% and
150% UI scale. The final four-test workflow group passed; the coordinator and an
independent agent inspected retained before/after images and the final source.
No blocking review finding remains for this scoped fix. The committed record
passes strict structural/freshness validation against main.

The new PR is on SketchOtter Development, verified In progress. Its fresh
[CI](https://github.com/dustyghost/SketchOtter/actions/runs/49878114304) and
[Native packages](https://github.com/dustyghost/SketchOtter/actions/runs/49878114217)
both passed, including all six platform packages. Physical pen/native desktop
acceptance is not claimed. No PR was
merged as part of preparing the fix.

Local reproduction initially hit an agent-selected 2200 MiB process-tree cap.
The workload was reduced to one job, 512 application codegen units, debug zero
and incremental disabled. After explicit user authorization to raise the memory
cap, the guarded 3000 MiB attempt completed compilation and reproduced the test
failure. Peak process-tree RSS was 2,684,408 KiB, with no guard stop or OOM.
The shared build lock, host reserve and pressure checks remained in force.

## Textures workspace dependency integration

[PR #252](https://github.com/dustyghost/SketchOtter/pull/252) now merges the
refreshed dependency base, containing current main and updated #246/#249.
Independent source review verified all seven original workspace commits remain
ancestors, source identity checking is preserved, the comparison-Escape handler
occurs once, and sampled layer/theme code matches main.

The update and progress QA record were published at
`111dca4543f87edefd6906aad3516bc6777ed724`. Fresh
[CI](https://github.com/dustyghost/SketchOtter/actions/runs/49875908404) and
[Native packages](https://github.com/dustyghost/SketchOtter/actions/runs/49875908608)
both passed on that exact head. An earlier same-head run was cancelled automatically when the
base/head updates triggered the replacement run.

Keep #252 draft and do not merge it into its temporary integration base. Its
small diff cannot target main while excluding unmerged dependency features.
After #246/#249 are accepted and merged, retarget to main and rerun affected
checks. No draft dependency was merged merely to remove this bookkeeping hold.

Stories #69, #70 and #134 were verified as members of SketchOtter Development,
moved to In progress as implementation started, and verified through GitHub.
No story has been marked Done.
