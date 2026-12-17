# Texture workflow batch — 17 December 2026

PR #252 extends the Textures workspace with one explicit export recipe, independent AO size, renderer map presets, emission/opacity authoring, geometry masks and specular/glossiness compatibility. Stories #255–259 remain In progress until acceptance and merge.

## Acceptance and scope

The exporter combines assigned images, checked current bake maps and explicitly selected library snapshots. One file plan drives output names and dimensions. Generic separate export retains native sizes; renderer material capture uses the displayed capture size. Sources and edit history are unchanged. Missing sources and incompatible precision fail before publication. Cancelling removes the incomplete new set; existing directories remain intact.

AO has its own bounded ray capture, not a resized normal bake. Curvature is signed cotangent mean curvature in inverse model units. Thickness is a local inward-normal exit distance in model units; it requires closed consistently outward-wound indexed components. Neither is a substitute for production-asset acceptance. Transparent scalar texels denote unavailable measurements.

Emission stores radiance, with float/EXR needed for HDR. Integer-image construction, capture and Paint/Fill reject out-of-range radiance. Opacity R is a distinct material value with fixed 0.5 cutout, while paint alpha remains coverage. New channels append to the material/GPU layout. Saved baked maps stay protected from painting.

Renderer image presets document normal Y, numeric versus colour encoding, independent packed alpha and their material assumptions. They export maps and instructions, not complete game-engine scenes. The native Blender bridge also connects the new maps; OpenUSD exposes opacity/emission. FBX and other importer acceptance remain outside the offscreen pass.

## Focused evidence

**44 focused Rust checks passed:** 6 encoded-export tests, 29 focused CPU/history/persistence/control regressions, 6 software-Vulkan GPU checks, 1 new rendered UI task at two sizes, and 2 nearby interchange checks. One unrelated manual interoperability fixture remained ignored. A separate Blender 5.3.1 scenario exported, reopened, checked shader links and rendered emission/cutout with numeric alpha assertions. Raw results are retained under `docs/qa/evidence/texture-workflow-batch/`; the change-specific record is `docs/qa/records/textures-workspace-integration.json`.

The synthetic controls harness configures assigned/current/saved source inputs and destination programmatically, then clicks Use EXR, the glTF preset and Export at 1400×900 and 700×555. This establishes those controls and task completion; it does not establish native folder-dialog or every source-picker interaction. Physical pen, screen-reader and all-platform desktop acceptance require matching devices.

## Independent findings and repairs

- Added cancellation/work bounds to geometry preparation, conservative peak-memory accounting and real UV-slab thickness oracles.
- Exported numeric pack/specular alpha independently, including nonzero RGB with zero alpha in EXR.
- Rejected HDR emission for integer constructors, capture and real paint/fill, including inverted subtract and Fill All.
- Connected emission/opacity in the native Blender bridge and matched the base-only emission override used by the viewport.
- Checked winding for each connected shell, preventing a larger outward component from hiding a smaller reversed component.
- Wrapped the saved AO choice without an overflowing nested child layout.

See [renderer convention sources](renderer-conventions-2026-12-17.md) for primary format documentation and conversion assumptions.

Independent `/root/texture_batch_review` read the final raw evidence, inspected all changed UI/GPU/native Blender captures and reassessed the fixes. Scoped PR, mesh, usability and visual reviews passed with the stated limitations. No implementation agent was counted as independent. The reviewer found no remaining blocker in the reviewed snapshot. Full resulting-head CI and user acceptance remain separate.

The native Blender fixture is a simple base material, 128×128 Cycles render at eight samples, not broad layered-material or cross-renderer quality acceptance. GPU captures demonstrate the baseline, an emission-driven colour change and full cutout; CPU/GPU tests assert stored/rendered values and original material/depth/clipping behavior.

## Resulting-head CI finding

The first broader CI run at `5e85f4e` caught an extended-material inspection regression beyond the original focused checks. The basic indexed vertex path did not populate the barycentric fields used by the new opacity lookup; opaque extended surfaces were discarded in fast Color/Roughness/Metallic inspection. The existing indexed/general comparison failed its independent nonempty-depth assertion.

The exact failure was reproduced locally. Opacity now travels as a per-vertex varying through both vertex paths, including wire drawing; the cutout threshold and texture mixing are unchanged. The indexed regression passed after the fix. Five related GPU checks were rerun successfully, and the emission/cutout test now also asserts opaque/transparent vertex opacity and full indexed/general pixel agreement in all three inspection modes. Fresh captures were inspected, and the independent reviewer cleared the affected correction. Raw before/after evidence is in `indexed-*` and `opacity-shader-regressions.*`.

The unchanged CPU, UI and native Blender evidence was reassessed for this shader-only fix. Final new-head CI remains required; the failed first run is historical evidence, not a passing result.
