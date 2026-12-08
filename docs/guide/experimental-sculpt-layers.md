# Experimental Sculpt Layers

Sculpt Layers is an opt-in, fixed-topology workspace. Start a local build with
`CLAY_EXPERIMENTAL_SCULPT_LAYERS=1`, then select **Try Sculpt Layers
(experimental)**. It edits a working copy, not the ordinary project behind it.

1. Start with a single-level sculpt mesh with Dynamic Mesh and adaptive
   topology off. Create a named layer, then draw on the model.
2. Create a second layer and add a different detail. Select any layer to
   change its strength, or toggle its visibility. Set both strengths to zero
   to see the untouched base. **Undo** rolls back the most recent action;
   one completed brush gesture is one Undo step.
3. **Save editable layers** takes a path ending in `.claylayers`. To test
   reopening, return to the ordinary editor and choose **Open editable layers**.
   This format deliberately cannot be opened or silently flattened by the
   ordinary `.clay` reader.
4. The experimental workspace periodically saves a separate checkpoint
   after completed edits when Recovery is enabled. **Restore latest layer
   checkpoint** is an explicit action: it opens an editable working copy
   and does not replace the ordinary project or the checkpoint.
5. If you want to subdivide, remesh, or make other topology changes, save
   the editable file first. **Bake visible layers…** asks for confirmation and
   transfers only the displayed geometry to a new unsaved ordinary project.
   **Cancel** leaves the workspace and layers intact. The baked result has no
   editable layer stack or layer Undo history.

## Current limits

- This is a separate workspace, not a normal sculpting panel. It has one
  fixed-topology Inflate brush, with radius and strength controls.
- Short strokes on modest scenes can show live deformation. On scenes with
  more than 24,000 displayed triangles, or after 96 sampled dabs, a coloured
  trail replaces the mesh preview. The whole accepted stroke is still
  applied on release, as one action. A cancelled stroke is not saved.
- Checkpoints use separate storage and are not ordinary project versions.
  The experimental starter offers the most recent layer checkpoint, not a
  checkpoint history browser. Layer editing Undo/Redo history is not saved.
- The preview uses the CPU canvas, not the main GPU renderer. The automated
  test feeds the same pointer release/disappearance sequence as the tablet
  adapter; it does not measure latency on a physical tablet.
