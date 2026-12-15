# Restore Shape workflow refinements

Baseline: PR #251, `aa6b591bc24192bf2fef63d3cc725b043f282512`.
Work was confined to the isolated checkout. No native app was launched or closed,
and no user projects/preferences, remote branch, PR or merge state were changed.

## Behavior and persistence decisions

- Restore Shape has a non-collapsing session window, independent of dock visibility.
  Capture selects the source; creating a restore layer or selecting an eligible
  existing layer explicitly changes the recording destination.
- Hidden/zero-strength recording destinations remain identified for inline recovery.
  Deleting the destination disarms recording; deleting an earlier row retains the
  same destination by adjusting its row. Undo/Redo and reopening disarm recording.
- Delete Layer removes its contribution, including first/final layers. Empty stacks
  retain the base/connectivity/lineage with no placeholder layer. Create a layer to
  continue; explicitly Bake Visible to return to base editing. Baking ends the
  lineage; Undo restores it. Existing topology/replacement guards remain in place.
- The actual adapter is JSON (`serde_json`), with strict stack fields. Optional
  stack `lineage` is read as zero for v8–v10; its effective value is then the original
  first layer ID. Before deletion that ID is persisted independently. Explicit
  lineage requires v11, including projects with presets but no saved shapes.
  Old readers reject this format rather than silently reinterpreting the stack.
- Whole-project slider/visibility definitions are labelled Layer Presets. Their
  existing stable-ID matching skips deleted layers and leaves new/unrelated layers
  unchanged. The serialized field names remain compatible.
- Already-matching feedback requires actual nonzero influence on eligible,
  unmasked vertices, all of which already equal the selected target. A miss, fully
  masked footprint, zero pressure, or rounding-limited movement cannot claim this.

## Validation commands

All Cargo tests are offline, locked, one compiler job and one test thread. The
existing shared development target was reused without cleaning it. Host memory,
pressure and processes were checked before builds. Builds/tests were serialized
with `/home/mark/.cache/codex-build.lock`.

```sh
CARGO_TARGET_DIR=/home/mark/source/sketchotter/target CARGO_BUILD_JOBS=1 \
  flock -n /home/mark/.cache/codex-build.lock \
  cargo test --offline --locked --features focused-retopology \
  --config 'profile.test.package.sketchotter.debug=0' --lib FILTER \
  -j 1 -- --test-threads=1
cargo fmt --all -- --check
git diff --check
```

The `focused-retopology` feature is the repository's test compilation partition;
production behavior is unchanged. It retains these document, UI and viewport
regressions. Only the application package's test debug information was disabled.
An initial default-harness Restore Shape run passed 9 tests. A subsequent default
build was stopped by the agent when host memory stalls rose; no OOM occurred.
Final validation uses the smaller harness above.

## Results

Final combined run: **24 passed, zero failed**; formatting and whitespace checks
passed. Exact filters/results:

| Filter | Passed | Coverage |
| --- | ---: | --- |
| `restore_shape_snapshots` | 10 | Restore onto only the armed contribution; masks/hidden faces/pressure; model scope; replacement/topology/bake rejection; first/final deletion, re-arm, Undo/Redo and filesystem save/reopen; empty stack with only presets; actual v10 JSON layout and v11 migration; precise matching/masked/missed feedback |
| `native_sculpt_layers` | 6 | Ordinary viewport recording/Undo; strength previews; persistence/recovery; invalid-file rejection; guarded bake and existing dialogs |
| `layer_snapshot` | 4 | Real preset controls; two-submodel recall/Undo; missing/replacement IDs and unrelated new layers; v7/v8 compatibility |
| `workflow_shape_layers` | 3 | Real Capture → New restore layer → viewport paint → Undo; capture detail → delete final → re-arm → viewport restore → Undo/Redo/save/reopen; hidden Brush dock; hidden/zero/off destinations, explicit existing-layer choice and hidden-submodel recovery; wide and both compact docks |
| `layer_workflow_suggestions` | 1 | Empty/existing/removed names across layers, restore layers, shapes and presets |

The source/brush navigation regression retains the document's submodel-scoped
names and the UI uses per-project-session/per-model form keys. Existing document
coverage captures the same shape name on distinct submodels. The new fresh UI
flow verifies successive generated shape names and an editable prefilled restore
layer name through actual capture/create buttons.

The full three-test UI group was additionally run with:

```sh
CLAY_WORKFLOW_CAPTURES=/tmp/sketchotter-restore-refinements-captures \
CLAY_GPU_SOFTWARE=1 WGPU_BACKEND=vulkan LP_NUM_THREADS=1 \
CARGO_TARGET_DIR=/home/mark/source/sketchotter/target CARGO_BUILD_JOBS=1 \
  flock -n /home/mark/.cache/codex-build.lock \
  cargo test --offline --locked --features focused-retopology \
  --config 'profile.test.package.sketchotter.debug=0' --lib workflow_shape_layers \
  -j 1 -- --test-threads=1
```

Result: **3 passed**, llvmpipe/Mesa Vulkan software adapter. Inspected the actual
1400×1000 and 800×720 output, including both compact docks. The captures exposed
an initial window-placement obstruction over the compact right sidebar; constraining
the workflow window to the available viewport fixed it, and the real Record
click now passes. The inline recovery test settles the initial egui layout before
checking visibility. Preserved compact evidence:

- [Right sidebar: Record remains accessible](restore-shape-compact-right.png)
- [Left sidebar: Record remains accessible](restore-shape-compact-left.png)

One final test process received SIGTERM without an assertion failure. The visible-
output retry completed all 24 tests and formatting successfully. No user app was
terminated to make room.

## Limits

No full suite, release build, CI, native-app preview, physical tablet test or
interactive user-file test was run. Root retains review/push/preview responsibility.
