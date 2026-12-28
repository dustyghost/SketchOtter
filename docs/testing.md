# Testing on a memory-limited development machine

[Development](development.md) · [GPU checks](gpu-rendering.md#validation) · [Replay a failure](#replay-a-failure)

Run commands from the repository root. Choose the smallest check that exercises your change.

| Change | Local check |
| --- | --- |
| One behaviour | [Filter by test name](development.md#checks-and-profiling) and confirm it ran |
| Retopology | [Run the smaller CPU suite](#focused-retopology-partition) |
| Divide | [Run geometry or control checks](#focused-divide-qa) |
| Several edits in sequence | [Check history and persistence](#mixed-edit-sequences) |

Check visible changes in a rendered interaction. Arrange an independent review for substantial UI or geometry changes.
Repeat a check after a relevant fix, failure or unresolved risk. Leave broad checks to CI.

## Choose a regression

Use one filter at a time in the default harness. Check for a named pass. The smaller retopology harness excludes many of these modules.

| Change | Test filter | What to inspect |
| --- | --- | --- |
| Undo budget | `oversized_snapshots_are_evicted_and_redo_shares_the_budget` | Eviction and nearest retained redo |
| Controls and shortcuts | `visibility_edit_search_shortcuts_and_stale_confirmation` | Search, dispatch and changed targets |
| Brush | `relax_brush_pressure_masks_hidden_faces_creases_and_symmetry` | Protected regions and mirrored effects |
| Cancellation | `relax_brush_cancel_preserves_dirty_history_and_redo` | Restoration with a live redo branch |
| Texture sharing | `texture_stroke_shared_assets_undo_save_and_reload_are_atomic` | Identity and pixels across uses |
| Layer strength | `native_sculpt_layers_strength_preview_is_reversible_and_commits_once` | Reversible preview and single commit |
| File compatibility | `legacy_version_one_json_keeps_its_exact_data_shape` | Version 1 representation |
| Remesh | `fast_remeshing_is_explicit_and_undoable` | Stroke release and legacy project settings |
| Worker | `worker_reports_success_panics_and_cancellation_and_joins` | Completion and cancellation |
| GPU | `gpu_offscreen_depth_wireframe_and_cache` | Use [GPU prerequisites and ignored tests](gpu-rendering.md#validation) |

After the memory check below, substitute the relevant filter in this example.

```sh
flock -n "$HOME/.cache/codex-build.lock" cargo test --locked -j 1 --lib \
  relax_brush_cancel_preserves_dirty_history_and_redo -- --test-threads=1
```

For a control change also exercise the actual widget, including a disabled or cancelled action. [Trace a complete operation](architecture/mesh-operation.md) for the distinction between handler and interaction checks.

## Before compiling on Linux

```sh
mkdir -p "$HOME/.cache"
free -h
cat /proc/pressure/memory
```

Check for other builds on the host. Reuse an existing `CARGO_TARGET_DIR` if available.
Wait if the lock is busy or memory is exhausted. Use at most two Cargo jobs, one under pressure.
Heavy tests also need `--test-threads=1`.

For commands elsewhere that use Cargo defaults, apply the same lock and job limit. For example, build first and launch the finished binary after the lock is released.

```sh
flock -n "$HOME/.cache/codex-build.lock" cargo build --release --locked -j 1
```

After a successful build, run `"${CARGO_TARGET_DIR:-target}/release/sketchotter"` from the repository root. Leave release builds to CI unless you need one for testing.

## Test closed guide loops

The [closed guide study](../experiments/eyelid-strip/README.md) uses the normal preview worker. Choose **Guided retopology**, choose **Guided → Select all** and check the closed paths show **Loop**. Try **Preview layout** before applying. **Follow model symmetry** inherits one enabled model axis and its offset. Disable radial symmetry to use it. Check matching pairs share one row. A rejected patch leaves the document unchanged. Choose **Direction** for individual paths to steer nearby edges.

With **Standard** selected, keep **Protect sharp bends** enabled for a combined preview. It fixes closed crease networks and long chains. Short open fragments can pull nearby free vertices toward the crease. A required loop needs room to pass clear of a protected crease.

To exercise the manual capture test, use a saved project from the study bundle. Keep the focused retopology partition off for this GPU test. Use a fresh capture folder because the test writes images and an applied project.

```sh
flock -n "$HOME/.cache/codex-build.lock" env CLAY_GPU_SOFTWARE=1 LP_NUM_THREADS=1 \
  CLAY_REVIEW_PROJECT=target/network/input/elbow.clay CLAY_LOOP_TARGET=1000 \
  CLAY_GUIDE_PREVIEW=target/network/app-arm \
  cargo test --locked -j 1 --lib closed_loop_project_review \
  -- --ignored --test-threads=1 --nocapture
```

To test both constraints on the head, use the following profile. It removes app test debug symbols and optimizes the numeric dependencies. An earlier ordinary debug run hit the 60-second solve deadline on this fixture. The deadline and acceptance checks are identical.

```sh
flock -n "$HOME/.cache/codex-build.lock" env CLAY_GPU_SOFTWARE=1 LP_NUM_THREADS=1 \
  CLAY_REVIEW_PROJECT=target/network/input/soft/open.clay CLAY_LOOP_TARGET=1850 \
  CLAY_LOOP_SHARP=1 CLAY_GUIDE_PREVIEW=target/network/sharp-head \
  cargo --config 'profile.test.package.sketchotter.debug=0' \
    --config 'profile.test.package.clarabel.opt-level=3' \
    --config 'profile.test.package.amd.opt-level=3' \
    test --locked -j 1 --lib closed_loop_project_review \
    -- --ignored --test-threads=1 --nocapture
```

The harness leaves the default 45° threshold and full path strength on. Use `target/network/input/soft/open.clay` for the 1,850-quad head. Generate the mechanical and offset projects from the study bundle with `python3 -B experiments/eyelid-strip/mechanical.py target/network`. This writes box.clay, cylinder.clay, head-y.clay and head-z.clay in that directory. Use a different capture folder for each project. The test runs Preview, Apply, save/reopen and Undo/Redo. Check the saved quad edges separately using the [study instructions](../experiments/eyelid-strip/README.md).

### Check the optional rounded layout

Use the same capture command with a mirrored painted head, closed paths around both eyes and one across the mouth. Set the target to 3600. Add `CLAY_ROUNDED=1 CLAY_LOOP_SHARP=1 CLAY_DUPLICATE="Opposite rim"` using the name of the redundant eye guide. The test checks the suggested layout, grouped eye row, blocked Direction conflict and reversible Automatic switch before Preview, Apply, reload and history. Use a separate output folder with `CLAY_AUTOMATIC=1` for the 1050 × 735 automatic comparison. Leave the rounded and duplicate variables unset for standard layout tests.

For the lower-density lip regression, repeat Guided at 1,700 on the same painted head. Check the two lower lip corners, all three closed loops and the shared seam. Count the sides of each face separately from the number of edges meeting at a vertex. Three or five edges can meet at a pole in an all-quad mesh.

For the group boundary check, use a closed mesh with no saved paths and two triangulated cut caps, one above and one below 45°. Add `CLAY_LOOP_SHARP=1 CLAY_GROUP_RIMS=1` and leave the rounded variables unset. The capture checks that one group loop is active, toggles the checkbox and applies the result. Compare with `CLAY_GROUP_OFF=1` in another output folder. Inspect both rims and verify the group labels survive.

For the combined case, use a copy with a saved closed surface path around a separate recess near the shallower cut. Use the same flags with a target of 586 and leave `CLAY_GROUP_OFF` unset. The capture selects the saved path and turns on group guidance. Check for two required loops, a protected sharp cut and two separate cycles with the overlay hidden. Verify Apply, save and reload, Undo and Redo.

For a flow comparison, keep the input, target and camera fixed. Compare the two saved quad index lists and guide positions, then inspect the wireframes with the overlay off. Measure turns between opposite edges at four-edge vertices in and immediately beside the changed region. Compare the worst turn and the mean, since a straighter row can move a kink to its neighbour.

## Focused retopology partition

A name filter still compiles the full harness. This feature skips unrelated test modules to reduce memory use.

```sh
flock -n "$HOME/.cache/codex-build.lock" env \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_INCREMENTAL=false \
  cargo test --locked -j 1 --lib --features focused-retopology -- --test-threads=1
```

## Focused Divide QA

`qa-divide` adds Divide geometry, controller and shading checks to the smaller harness.

```sh
flock -n "$HOME/.cache/codex-build.lock" cargo test --locked --lib -j 1 \
  --features qa-divide --config profile.test.package.sketchotter.debug=0 \
  --config profile.test.package.sketchotter.codegen-units=512 \
  unified_divide_ -- --test-threads=1
```

For a rendered check on Linux with Vulkan, replace the last line with
`unified_divide_controls_review -- --ignored --test-threads=1`.

## Mixed edit sequences

Exercise sculpting, adaptive edits, remeshing, undo and reopening saved projects together.

```sh
flock -n "$HOME/.cache/codex-build.lock" env \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_INCREMENTAL=false \
  cargo test --locked -j 1 --lib --features focused-retopology mixed_ -- --test-threads=1
```

### Replay a failure

Look in `target/invariant-failures/` or download the `mixed-invariant-replays` CI artifact.
The JSON contains the original project and every step. Keep the failure description alongside it.
Replace `SEED` below with the number in the filename. `CLAY_SEQUENCE_ARTIFACTS` overrides the output directory.

```sh
flock -n "$HOME/.cache/codex-build.lock" timeout 180s env \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_INCREMENTAL=false \
  CLAY_SEQUENCE_REPLAY=target/invariant-failures/mixed-SEED-original.json \
  cargo test --locked -j 1 --lib --features focused-retopology \
  mixed_sequence_campaign -- --ignored --nocapture --test-threads=1
```

To reduce a failure, insert `CLAY_SEQUENCE_REDUCE=1` after `env`.
The reducer tries up to 16 single-step deletions and keeps only reproductions of the same failure.
A different rejected prerequisite or missing successful edit does not qualify.

To generate new cases, replace the replay assignment with `CLAY_SEQUENCE_SEED=1000 CLAY_SEQUENCE_CASES=8`.
Choose 1–32 cases. The campaign has a 120-second deadline inside the 180-second timeout.

## Test coverage

<details>
<summary>Which tests run in CI?</summary>

`cargo test --locked` runs the default harness and skips ignored tests.
Keep the default suite and Clippy checks. `--all-features` selects a smaller test harness.
Neither focused feature changes production code. CI also checks the native solver and selected GPU tests.

The application test crate uses 256 code-generation units even without incremental compilation.
The focused harness excludes unrelated test modules with `cfg` guards.
Both harnesses share instrumentation. Only the focused test crate allows unused instrumentation and imports.

Use these modules to find a relevant retopology test:

| Owning module | Cases | Contract |
| --- | ---: | --- |
| `app::retopology_tests` | 8 | Private preview, Apply, source and attribute preservation, cancellation, failure/staleness, input limits, default Integer grid, open-surface rejection, selected/unselected path reprojection, single-axis symmetry inheritance and unsupported setting rejection, history and project round trip |
| `document::retopology::tests` | 4 | Density Undo/save/subdivision, mask/group independence across levels, group-all replacement, atomic replacement at the group limit |
| `sculpt::retopology::tests` | 8 | Mirrored quad pairs and shared seam, exact solver coordinates, real quads, sculpt-mask independence, multiple/mirrored/stale guides, cancellation/limits, signed density, opt-in whole-sculpt adapter |
| `app::tests::guide_captures` (default harness) | 3 | `native_retopology_controls_offscreen_review`, `native_retopology_whole_sculpt_offscreen_review`, `guided_retopology_offscreen_review` |

CI runs the Integer grid controls test in the full graphics harness. The other
two captures, the whole-sculpt adapter and the starter sphere mirror check are opt-in.
For a smooth model with no guides, run `guided_mirror_starter_smoke` with
`-- --ignored --test-threads=1` and verify Preview, Apply and Undo. CI also runs the focused
CPU tests. [The inventory check](../scripts/check-test-partitions.py) verifies
that they are a subset of the full test list, contain no offscreen tests and
include all tests from the first three modules above, `app::mixed_invariant_tests`
and `sculpt::test_support`.

See the [measurement record](validation/testing-batch-2026-11-22/README.md) for
compiler/profile, guarded memory measurements and comparison with staging.

</details>

<details>
<summary>Which mesh failures do the sequence tests catch?</summary>

Nine seeded recipes cover cube spheres, a closed high-valence bicone from #170, open fans and grids, and nearby sheets.
They vary scale (0.01, 1, 100), symmetry, masks, visibility, groups and materials.
Replay uses the saved steps even if the generator later changes.

For a narrower regression check, start with the relevant module under `src/`:

| Existing tests | Retained responsibility |
| --- | --- |
| `sculpt/adaptive/tests.rs`, `sculpt/adaptive/group_tests.rs` | Local split/collapse, group transport, candidate selection, protection and differential broad-phase/relaxation checks |
| `sculpt/adaptive/quads.rs` | True quad refine/coarsen, repeated adaptation, partial masks, hidden regions, symmetry and stencil protection |
| `sculpt/remesh.rs`, `sculpt/group_tests.rs` | Closed reconstruction, resolution, unions/disconnected volumes, cancellation/open-input rejection, material/group transfer and repeated surface drift |
| `document/tests.rs`, `document/stroke.rs` | Adaptive mode/history, invalid projects/settings, numeric setting updates and stroke boundaries |
| `sculpt/modeling/invariant_tests.rs` | #170's 36 Split/Weld sequences and pinched-vertex regressions; fixtures/oracle now shared in `sculpt/test_support.rs` |

The runner uses `Document::set_adaptive`, `apply_dab`/`end_stroke`, Dynamic
Mesh's real `App::start_mesh_job`/poll/commit path, Undo/Redo, and the real project
save/load/reopen functions. Every undoable edit is checked for one history entry,
exact Undo/Redo and persistence. Rejection/no-op probes keep a live Redo branch
and compare the complete project, history counts, dirty flag and revision.

Expectations follow the operation:

- Adaptive closed cases must actually refine **and** simplify. Protected face
  connectivity, quad metadata, visibility and attributes are checked using
  nonuniform channel signatures across vertex renumbering. Mask/group/material
  relationships independently check interpolation, rather than constant fields.
- Plain sculpting must move geometry while retaining topology/attributes and
  keeping fully masked and hidden vertices fixed.
- Dynamic remesh must actually reconstruct a closed surface. It intentionally
  clears the sculpt mask and may change vertex IDs and component counts. Named
  group samples are checked against a brute-force nearest-source oracle; material
  variation and relationships between independently stored channels must survive.
- Open surfaces use successful sculpt/history/save transitions and explicit
  adaptive/remesh rejection checks. They are never forced through closed-surface
  guards. Successful closed remesh results are reopened and adapted again.
- The independent triangle/link flood oracle checks indices, finite coordinates,
  nonzero areas, duplicate faces, winding, connected fans and the actual triangles
  owned by each quad. Known-invalid fixtures include the #170 pinched vertex,
  reversed winding, invalid indices, nonfinite coordinates and invalid quad data.

These are sampled, bounded correctness checks. Manifold incidence and connected
fans do **not** prove that a surface has no self-intersections, and these tests
provide no continuous surface-error bound or general remeshing quality proof.

</details>
