# Independent audit: geometry and editing API

Reviewed 16 December 2026 by `/root/review_geometry_api_prs`.

This is a read-only source/test-coverage audit. No Cargo build, app launch,
interaction replay or image inspection was performed. Historical PR test claims
are not new test executions. Neither PR receives a complete UX/visual acceptance
pass from this audit.

## PR #250 — dense Modeling boundary caps

Head `1ad292df25128a26760591d32dccee65d18ab93c`; base/merge base
`97d2de2b830fe1f1c64fb49363c1814ffaa32641`. Inspected all 15 changed files,
including solver integration, background lifecycle, UI/search changes and tests.

Routing: PR, reproduction (existing dense-cap limitation), UX, visual and mesh.
Retopology solver comparison is not applicable: this is boundary filling.

No confirmed code defect found in inspected paths.

Positive evidence from source inspection:

- Dense Quad/Adaptive requests retain their selected rim, options, protection,
  group and symmetry settings and document revision. Polling discards results
  when these conditions change. Apply independently checks readiness/options.
- Cancelling drops the BackgroundJob, whose Drop requests cancellation; candidate
  meshes remain private until commit. Request polling schedules another repaint.
- The >128-edge solver preserves Modeling projection restrictions. Fairing is one
  bounded pass over newly created interior vertices; original rim vertices cannot
  move. Zero movement limit disables fairing. Tests compare same-connectivity
  unfared/faired output and require the larger limit to actually permit movement.
- The dense interaction test verifies actual background execution, cancellation,
  option-change invalidation, unchanged source geometry/history, both strategies,
  preservation of the untouched opening, actual new vertices and actual quads,
  preview/commit agreement and Undo/Redo.
- The compact 760x720 search test clicks Show in UI, rim setup, an actual boundary,
  strategy, Preview and Apply. It checks geometry isolation and one-step Undo;
  these are meaningful interactions rather than screenshots alone.
- UI offers an explicit Cancel while busy and reports the movement limit as a
  bound against the unfared cap rather than a surface-fitting tolerance.

Remaining acceptance: run the relevant existing tests on the exact reviewed head
if runtime verification is wanted; inspect shaded/wireframe dense caps and seams
on representative saved production openings; attempt compact-width workflow and
Cancel while computing; confirm physical pen input. Reviewed code/tests support
these checks but do not replace them. No visual artifact was available in this
review that I actually viewed.

This feature is open and not on current remote main; current main is not a runtime
substitute for this head. Main integration/conflicts and final-head CI must be
checked separately.

## PR #245 — headless editing API

Head `d11be5a57f72cbeb8900b88970e703bab6ed7b9a`; base/merge base
`97d2de2b830fe1f1c64fb49363c1814ffaa32641`. Inspected all 29 changed files,
including complete new editing API and batch guard, feature gating, desktop
adapters, example, documentation and changed tests.

Routing: PR and mesh/history. UX/visual are relevant to the changed desktop
primitive and Boolean adapter paths, even though the public API is headless.
No reported defect reproduction or retopology comparison is required.

No confirmed code defect found in inspected paths.

Positive evidence from source inspection:

- Handles combine document identity, display revision and index. Mutation paths
  reject foreign/stale/unselected targets rather than retarget silently.
- Batch rollback owns a geometry baseline, suppresses intermediate history entries,
  restores session state and dirty status, and invalidates handles after temporary
  changes. Undo/Redo and nested batches are rejected. No-op batches preserve Redo.
- Boolean results retain their submitting typed target. Desktop gesture cancellation
  cannot re-stamp old output with a newer revision. Cancelled, stale and empty jobs
  cannot bake; polling consumes a terminal result once.
- Tests cover worker cancellation/staleness, foreign/expired handles, no-op dirty
  and Redo preservation, batch success/rollback/cancellation/command limit and
  desktop/headless primitive, transform and surface-Boolean parity.
- The headless dependency audit checks desktop crates are absent, and CI executes
  the API tests and a plate/cutter example with one Undo/Redo. Desktop remains the
  default feature. Documentation explains alpha compatibility and unsupported API
  scope rather than implying scripting bindings exist.

Remaining acceptance: exact-head headless tests/example and desktop adapter tests
must execute successfully in CI; independently verify failed and successful
batch behavior at runtime if further investigation is needed. Review primitive
confirmation and Boolean preview/Bake in the real app because source parity is
not a UX/visual acceptance test. Future focused coverage could explicitly test
panic unwind rollback and document reopen/replace invalidating handles; these are
coverage opportunities, not observed defects.

This feature is open and absent from current remote main. The merge/rebase onto
current main must preserve newer Sculpt Layer/history contracts and rerun CI.

## Disposition

Source/test-coverage review completed without confirmed actionable defects.
Runtime, image, production-asset and physical-device acceptance remain unverified;
do not mark all applicable QA stages passed on the strength of this report.

## Coordinator CI update

Fresh GitHub head-associated CI results are successful for every PR in this
report; see ci-status.json and status.json. This supersedes pending-CI wording
above. These are verified remote results, not tests rerun locally. Resulting-head
CI remains required after integration or any code change.
