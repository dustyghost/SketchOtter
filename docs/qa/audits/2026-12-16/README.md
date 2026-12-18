# Recent PR QA audit — 16 December 2026

Reviewed the last three merged PRs and all six open PRs found at the start of this
audit. Remote main was `b4ca3b0aa8c560b8b5aa25c271b0d10a7aeeed7f`; the local
working tree and its existing changes were preserved. Exact heads, bases,
fingerprints, file scopes, review dispositions and verified CI runs are recorded
in [status.json](status.json). This is a retrospective/source-and-evidence audit,
not a retroactive claim that these PRs completed the new QA workflow.

Subsequent fixes, actual runtime reproduction and published PR updates are
tracked in [the implementation follow-up](follow-up.md).

## Findings and decisions

No confirmed application-code blocker was found in the inspected changed paths.
There is one confirmed integration blocker and several outstanding acceptance
checks. A completed source review does not mean that UX or visual acceptance passed.

| PR | Source/evidence review | Required next check or action |
| --- | --- | --- |
| [#247 — 4K guide](https://github.com/dustyghost/SketchOtter/pull/247), merged | No finding. All changed-document relative links resolve at the exact head. Resolution, preview sampling, memory/work bounds and completed-folder behavior agree with the implementation. | Production-asset, full-4K hardware review and actual desktop folder-opening acceptance remain outside this documentation audit. |
| [#251 — Sculpt Layers / Restore Shape](https://github.com/dustyghost/SketchOtter/pull/251), merged | No confirmed runtime defect. PR-body version/compatibility claims are stale; retained screenshots predate final behavior. | Update acceptance/release prose; test the Restore Shape recovery window at 640×480 and increased UI scale, then final-head artist/pen and dense-mesh tasks. |
| [#244 — workspace usability](https://github.com/dustyghost/SketchOtter/pull/244), merged | No confirmed defect. Relevant paths persist unchanged on current main. Retained workspace images predate this PR. | Inspect current short/scaled/custom layouts, multi-frame IME input, modal routing and physical pen release. |
| [#245 — editing API](https://github.com/dustyghost/SketchOtter/pull/245), draft | No confirmed defect in API identity, batch rollback or desktop parity paths. | Validate the current-main integration against newer Sculpt Layer/history contracts; inspect desktop primitive/Boolean flows. |
| [#246 — texture sets / AO](https://github.com/dustyghost/SketchOtter/pull/246), draft | No confirmed runtime defect. **Confirmed conflict with current main in the bake guide.** | Resolve the guide conflict without losing the 4K correction or AO instructions, rerun resulting-head CI, then production export/AO and compact UI acceptance. |
| [#248 — reference planes](https://github.com/dustyghost/SketchOtter/pull/248), draft | No confirmed defect in placement, projection, input or persistence paths. Refreshed mergeability is true; read-only three-way inspection found no conflict markers. | Validate integration, inspect six signed views/transparency/occlusion, and exercise actual native picker and physical pen placement. |
| [#249 — scalar paint](https://github.com/dustyghost/SketchOtter/pull/249), open | No confirmed defect. Actual state changes, channel isolation and exact Undo/Redo are asserted by the added tests. | Perform Roughness/Metallic create/paint/sample/Fill/independence and studio-highlight tasks, including compact layout and pen behavior. |
| [#250 — background boundary caps](https://github.com/dustyghost/SketchOtter/pull/250), draft | No confirmed defect in cancellation, stale-candidate gating, rim preservation or bounded fairing. | Inspect representative dense seams and compact Preview/Cancel/Apply interaction, and validate current-main integration. |
| [#252 — Textures workspace](https://github.com/dustyghost/SketchOtter/pull/252), draft | No confirmed defect in its own diff against the temporary dependency base. **Held for dependency integration.** | Land #246/#249 first, retarget/rebase to main, preserve the shared Escape fix, and repeat source-selection/no-base-colour export/compact-tab checks plus CI. |

### A1 — confirmed integration blocker: #246

Current main's `docs/guide/detail-baking.md:133` has the merged 4096² export /
1024² display distinction and artist acceptance instructions from #247. #246
changes the same end section to add AO documentation while retaining the older
1024² output-cap wording. Read-only three-way inspection produces an explicit
conflict; refreshed GitHub metadata also reports the branch unmergeable.

Resolve by preserving current 4K limits/validation instructions and appending the
AO section with its distinct 1024² bound. Do not resolve by taking either whole
side. This is an integration finding, not a demonstrated runtime export defect.

Reproduce without changing the working tree:

```sh
git merge-base refs/codex/qa-review/main refs/codex/qa-review/pr-246
# Pass that SHA as BASE below:
git merge-tree BASE refs/codex/qa-review/main refs/codex/qa-review/pr-246
```

### A2 — confirmed stale acceptance prose: #251

The PR description says frozen shapes require the original fixed-topology layer
stack and use format v10. Final-head `src/document/shape_snapshots.rs:141` stores
new independent shapes with `stack_anchor: 0`; `src/sculpt/project.rs` selects
format v12 for them. Tests allow reuse after Bake Visible/new stack when original
model/topology identity is preserved. Current main retains this behavior and the
current guide is correct. Update the PR/release summary when it is used as
acceptance guidance; do not infer a runtime compatibility failure from stale prose.

### A3 — suspected short-height UX problem: #251

`src/ui.rs:935–948` creates a noncollapsible, nonresizable Restore Shape window
without explicit vertical scrolling. Retained 800×720 screenshots show a roughly
400-point body, with older text. At 640×480, especially with scaled UI or inline
hidden/zero-strength recovery, source/destination/navigation controls may become
unreachable. This is **unconfirmed**: no exact-head short-height render was
available and no runtime reproduction was performed.

Attempt that recovery task on current main. If clipping is observed, add a
height-bounded scroll strategy and verify the actual controls can be clicked.
Do not mark this as a confirmed bug from source or geometry measurements alone.

## Evidence and execution limits

The coordinator fetched all nine PR heads into dedicated review refs and verified
their full SHAs against fresh GitHub metadata. All three merge commits are on
the fetched main. Three independent agents reviewed the assigned complete diffs,
relevant owning code and test assertions; the coordinator reviewed #247, verified
CI and performed read-only integration checks. Reports:

- [Workspace, layers and reference planes](ui-layers-review.md)
- [Texture export, scalar painting and Textures workspace](textures-review.md)
- [Boundary caps and headless editing API](geometry-api-review.md)

GitHub CI was fetched by exact PR head SHA, not inferred from PR descriptions.
Every head has a successful CI run with Format/test/lint, GPU core, both GPU
interaction groups and the aggregate GPU job. Eight heads also have successful
Native packages runs; the docs-only #247 has no packaging run in the returned
head-associated PR runs. Run URLs are in status.json. These are **verified remote
results**, not new local test executions or proof of a future integrated commit.
This supersedes older “CI pending” wording in PRs or reviewer notes.

The reviewer actually viewed four retained images: Restore Shape compact left
and right, workspace-small, and workspace-compact-search-cut. The coordinator
also viewed Restore Shape right and workspace-small. Their historical provenance
is explicitly discussed in the report; none proves final-head appearance.
No application, Cargo, Blender or physical-device checks were run. No user
artwork was opened or copied, and no GitHub comments, issues, tracking statuses,
branches or PR state were changed. Fetching created only dedicated local review
refs and refreshed origin/main; the checked-out branch/files were left in place.

The source/evidence audit is complete. Artist UX, current visual output, physical
devices and representative production assets remain incomplete where listed.
Keep these dispositions distinct from merge readiness and rerun affected checks
on any changed or integrated commit. Review fingerprints must be regenerated
only after reassessing the changed scope.
