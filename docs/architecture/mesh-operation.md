# Add a mesh operation

[Architecture](../architecture.md) · [Focused tests](../testing.md#choose-a-regression) · [Edit sessions](editing.md)

Trace **Delete hidden** from its button to the surviving faces. Use the same questions when adding an edit. This operation can remove every face, so the confirmation must still refer to the model the artist saw.

## From a click to a committed edit

1. **Choose a stable identity.** Find `DeleteHidden` in [action.rs](../../src/action.rs). Provide a label, help and catalog entry. Wire the [menu](../../src/ui/menus.rs) and [action mapping](../../src/app/actions.rs) to the same command. A shortcut should have the same prerequisites as the button.
2. **Explain unavailable actions.** Follow [policy.rs](../../src/app/policy.rs) to [Document::hidden_faces_unavailable](../../src/document/attributes.rs). This checks the editable source, visibility, thickness, loose geometry, UV currency and hidden face count. Split needs a free model slot and some remaining faces. Delete permits an empty result.
3. **Capture the target.** In [commands.rs](../../src/app/commands.rs), the initial command cancels viewport interaction and opens a [surface edit warning](../../src/ui/visibility.rs). Confirmation consumes the warning and waits for pointer release. Cancel exits. Reject a changed source revision or active index before editing.
4. **Build the candidate first.** `Document::delete_hidden` rechecks eligibility. An editable mesh with no hidden faces returns success without ending the gesture or consuming redo. [Mesh::visibility_part(true)](../../src/sculpt/visibility.rs) builds a compact visible subset. A failed extraction leaves the original installed.
5. **Commit once.** Replace the active model’s mesh and reset its mesh settings in the candidate list. Finish previous edits, record the old scene and install the list. This special path lets UV data disappear with the last mapped faces. A generic fallback that restores the old layout would attach stale corners.
6. **Reconcile the UI.** After success the controller synchronizes Modeling and clears the selected vertex group. Check selection and picking on the new topology as well as the saved mesh.

For a longer operation, use a [background job](../../src/background_job.rs). Poll for cancellation inside expensive loops. Cancellation sets a flag. A terminal poll joins the worker and rejects a cancelled result even if computation succeeded. Dropping the handle requests cancellation. Keep a cancelled mesh job tracked until it exits.

Validate the active stack and junctions before handing off [ValidatedGeometry](../../src/sculpt/geometry.rs). Check the target is still current and respect [native layer preservation](../../src/document/mesh.rs) before commit. A validated mesh alone cannot tell you which document the artist is editing.

## Decide what survives

Use this as a starting point for assertions. Compare values and ownership as well as counts.

| Operation | Geometry and attributes | Scene and history | Check |
| --- | --- | --- | --- |
| Delete hidden | Keep visible faces, complete quads, surviving masks, group weights, categories, UV and shading seams. Leave cuts open | Reset active mesh settings. Preserve other models. Empty result allowed | [Subset tests](../../src/sculpt/visibility.rs) |
| Split hidden | Keep both sides as separate surfaces. The extracted part starts visible and unmasked | Require a free slot. Keep a visible remainder and undo both parts together | [Visibility controls](../../src/app/tests/visibility_edits.rs) |
| Divide | Check child connectivity, creases and face-corner interpolation. Reject incompatible internal UV discontinuities | Check level ordering, smooth detail on return, stack memory and cancellation | [Divide checks](../../src/app/unified_divide.rs) |
| Adaptive brush | Verify actual splits or collapses, protected boundaries and interpolated groups and materials. Mask dabs leave topology unchanged | Enabling clears other levels and disables dynamic mode. Reject marked creases | [Adaptive settings](../../src/document/mesh.rs) and [mixed edits](../../src/app/mixed_invariant_tests/contracts.rs) |
| Voxel remesh | Expect new indices and a cleared sculpt mask. Compare transferred weights and materials against source samples | Check closed input, cancellation, history and reopen | [Mixed edit contracts](../../src/app/mixed_invariant_tests/contracts.rs) |
| Paint image | Preserve geometry. Follow image identity across levels, models and retained library uses | Commit on completion. Cancel restores pixels and dirty state | [Paint](../../src/document/paint.rs) and [shared assets](../../src/document/uv.rs) |

For every row consider dependencies outside the edited mesh. Exercise linked instance sources, saved paths, layer topology and shape snapshots where supported. Document whether an unsupported case is rejected, detached or made unavailable. Never rely on vertex indices surviving a rebuild.

## Prove the change

Run from the repository root after the [memory checks](../testing.md#before-compiling-on-linux).

```sh
flock -n "$HOME/.cache/codex-build.lock" cargo test --locked -j 1 --lib \
  visibility_edit_search_shortcuts_and_stale_confirmation -- --test-threads=1
```

Expect one named test to pass. Inspect the [fixture](../../src/app/tests/visibility_edits.rs) before adapting it. For a new edit, start with a live redo branch. Compare geometry, dirty flag, revision and history on cancel, rejection and no-op. For success, verify the intended surface actually changed, check unaffected data, then undo, redo and reopen a saved project. Use a rendered interaction for changes to controls.
