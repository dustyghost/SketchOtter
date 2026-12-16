# Restore Shape recovery in short windows

Base: `b4ca3b0aa8c560b8b5aa25c271b0d10a7aeeed7f` (remote main).
Synthetic disposable scene, real egui pointer/wheel events, Mesa llvmpipe Vulkan.
No user projects, native app sessions or preferences were touched.

## Reproduction and change

Capture a Shape Snapshot, select Restore Shape and create a recording layer.
Hide that layer and set its strength to zero. At 640×480 the nonscrolling
Restore Shape window placed **Show recording layer** below the viewport. The
focused interaction test failed with `Unreachable Show recording layer at scale 1`.
The actual before capture was inspected; lower controls were visibly clipped.

The session window now scrolls vertically within a height bounded by available
viewport space. The regression attempts both recovery buttons, verifies layer
visibility and strength really change, then clicks **Manage shapes and layers**
and checks the opened panel's actual **Shape Snapshots / Capture Shape** controls.
It repeats at physical-equivalent 640×480, with UI scales 1 and 1.5 (logical
640×480 and 426.67×320). Optional framebuffer captures use logical size times
pixels-per-point so scaled screenshots have the correct physical extent.

## Focused validation

Host RAM, PSI and compiler processes were checked before each heavy command.
Commands ran sequentially under the shared build lock, one compiler job and one
test thread, application debug information/incremental compilation disabled.
The application-only codegen unit override reduces per-unit LLVM work.

```sh
mkdir -p /tmp/restore-shape-review
flock -n /home/mark/.cache/codex-build.lock env \
  CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_INCREMENTAL=false \
  CLAY_WORKFLOW_CAPTURES=/tmp/restore-shape-review \
  CLAY_GPU_SOFTWARE=1 WGPU_BACKEND=vulkan LP_NUM_THREADS=1 \
  cargo test --offline --locked --features focused-retopology \
  --config profile.test.package.sketchotter.debug=0 \
  --config profile.test.package.sketchotter.codegen-units=512 \
  --lib workflow_shape_layers -j 1 -- --test-threads=1 --nocapture
```

The existing three workflow regressions passed alongside the initial version of
the new regression (four tests). Independent review then requested visible panel
evidence after Manage. An initial assertion expected the Selected submodel heading,
which is outside the intentional scroll-to-Shape-Snapshots destination; that test
expectation was corrected to the intended controls without broadening the UI fix.

Final corrected capture run: **one targeted test passed**, including both scales,
in 13.04 seconds of execution; compile plus run 62.62 seconds, sampled process-tree
peak 2700 MiB. Final `workflow_shape_layers` group: **four passed, zero failed**
in 12.09 seconds of execution; compile plus run 62.49 seconds, sampled peak
2610 MiB. No guard stopped either run. Whitespace validation passed.

Inspected actual before, recovered and Manage images. An independent agent,
`/root/review_geometry_api_prs`, reviewed source/test and all five retained images
and reported no blocking findings; root separately inspected the before and
scaled recovery/Manage evidence. This is actual independent review, not a
second persona played by the implementer.

| Evidence | Observed |
| --- | --- |
| [Before, 640×480](before-640.png) | Recovery controls clipped below the window |
| [Recovered, 640×480](after-recovery-640.png) | Recording restored; Manage reachable through scrolling |
| [Recovered, scaled](after-recovery-scaled.png) | Lower controls reachable at 1.5 scale in the same physical window |
| [Manage, 640×480](after-manage-640.png) | Shape Snapshots and Capture Shape actually visible |
| [Manage, scaled](after-manage-scaled.png) | Same destination visible at 1.5 scale |

Required remote CI has **not** been run on this uncommitted fix; it must pass on
the final commit before merge. Physical pen/native window-manager acceptance is
not claimed by the focused virtual-input checks.

Original compile attempts were stopped at an agent-selected 2200 MiB process-tree
ceiling before tests. A codegen512 retry reached that same ceiling. After explicit
user authorization, the guarded ceiling was raised to 3000 MiB while retaining
the 600 MiB host reserve and sustained-PSI guards. The before reproduction then
compiled and failed for the actual reachability defect (not a memory failure).
No OOM occurred and no user app was terminated by the agent.

Raw commands/results and captures are retained locally under
`/tmp/sketchotter-qa-fixes/restore-evidence/`. This is focused virtual-input and
rendered-image validation; physical pen, native window-manager behavior and the
full configured CI suite remain separate acceptance checks.
