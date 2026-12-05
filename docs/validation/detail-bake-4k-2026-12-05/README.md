# Native 2K/4K detail baking — local validation

Base: PR #230, verified head `2133dbd1ec28785bd9748d1ca08feef8fd47744b`.
Isolated checkout: `/home/mark/source/sketchotter-detail-4k`, branch `feat/pr-230-bounded-4k`.
Validation did not change the active checkout, release test checkout/window, or viewport-dialogue checkout.

## Allocation and work audit

Previously each pass retained a full `DetailSample` (20 bytes/texel) alongside normal accumulation (22 bytes/texel). Final conversion also retained two review normals (24 bytes/texel). The preflight used 96 bytes/texel and the UI/normal options capped output at 1024.

The capture visitor now consumes hit payloads immediately and retains only status (one byte/texel) between triangles/passes. Accumulation remains 12-byte normal sum, 4-byte height, 1-byte count, 4-byte face owner and 1-byte status (22 bytes/texel). Full-resolution output adds 8 bytes/texel during conversion. Review normals are capped at 1024² (24 MiB). Accumulators are explicitly freed before padding; padding frontiers use 32-bit indices rather than native-width indices. The new conservative estimate reserves 40 bytes/export texel plus capped review normals and the original geometry allowances. A minimal 4K bake estimates 664 MiB, within the unchanged 768 MiB budget.

Both UV images and GPU textures sample nearest texel centres at at most 1024². At 1024 and below the index mapping is identical. Picking and displacement reconstruction retain full-resolution data. This display sampling can miss tiny validity failures: the UI explicitly directs users to full-resolution `validity.png`. Normal, height/displacement, validity and manifest export still use the requested dimensions and native per-texel capture, without resizing.

The 250,000,000 search-work limit, 100,000 target-triangle tangent stage, source geometry allowances, all validity classifications, conservative antialiasing aggregation and transactional export rules remain. A 4K bake with 2×2 antialiasing may exceed the work budget even on simple geometry; reduce antialiasing, resolution or projection bounds when refused. There is no promise that arbitrary 4K jobs succeed.

## Completed export location

A successful export returns its completed absolute/canonical destination to the UI. The window shows a selectable **Last completed export (this session)** path and **Open folder** action, even after a candidate is discarded. Exporting does not open a file manager automatically. Preview, in-flight work, errors and cancellation never update the completed destination. An earlier success stays separately labelled when the current operation fails. Editing the export input does not redirect Open folder.

No existing system-folder opener was found. The added platform helper invokes `xdg-open`, macOS `open`, or Windows `explorer.exe` with the directory as a single literal argument, without a shell. It runs in a background worker; launch/exit failures appear as a notice, and missing folders are rejected before launching. The action has not been exercised on macOS or Windows.

Manual UI verification: open Bake details, choose a source and current target UVs, select 2048 or 4096 (start with 1×1 antialiasing), bake and export to a new directory. Confirm the completed path appears, then explicitly click Open folder. Discard/close and reopen the dialog: the last completed path should remain for the session. Change the export input to an existing directory and attempt export: the error must not replace the last successful location. Cancel another bake/export and check the same. Native exported dimensions are recorded by `bake.json` and the PNG headers.

## Validation results

Focused `cargo test --offline --lib detail_bake -j 1 -- --test-threads=1 --nocapture`: **33 passed, 0 failed, 5 deliberately ignored**. This includes raw capture status/height/normal checks, mirrored and nonorthogonal tangent bases, smooth/geometric source normals, cage validation, antialiasing failure aggregation, padding validity, cancellation, bounded search refusal, integer/half/full displacement samples, export rollback and no-overwrite checks, read-only candidate lifecycle and the new completed-folder UI/action state. Raw test logs are retained locally and are not part of this change.

The completed-folder test performs a real 16² export, checks no location before preview/in-flight work completes, polls successful and failed/cancelled export results, verifies persistence after rebake/discard, edits the current destination without redirecting the opener, clicks the visible Open folder button in an egui frame and checks its command, then checks missing-folder refusal. It does not launch a desktop file manager.

Measured debug-profile runs (single test thread, shared build lock):

| Native size | Valid texels | Capture | Complete fixture | Peak RSS |
| --- | ---: | ---: | ---: | ---: |
| 1024² | 1,048,576 | 6.82 s | 9.63 s | 94.0 MiB |
| 2048² | 4,194,304 | 46.72 s | 64.74 s | 212.7 MiB |
| 4096² | 16,777,216 | 119.69 s | 170.39 s | 605.9 MiB |

These measured runs invoke the compiled test executable directly. An earlier 1K run also passed, but its process RSS included an incremental build; it is excluded from this table. The initial 4K run received SIGTERM during height export, leaving no completion manifest; its files are retained separately in `target/detail-bake-validation/4096-interrupted`. That attempt is not a passing bake/export result. The passing 4K retry used a temporary user service with the same shared lock and a 15-minute maximum runtime, which completed normally. RSS is the maximum child-process resident set from Python `resource.getrusage(RUSAGE_CHILDREN)`, in KiB, with wall time from a monotonic clock. The complete fixture includes export, export cancellation and a second cancelled capture while retaining the completed candidate, as well as runtime/allocator overhead; it is not an isolated estimate of capture buffers. Measurements are not release-build performance claims.

Actual maps are in `/home/mark/source/sketchotter-detail-4k/target/detail-bake-validation/{1024-measured,2048,4096}`. The test checks PNG headers and manifest dimensions after export succeeds; it does not substitute a large synthetic map for capture.

The opt-in `native_resolution_detail_bake_and_export` test performs actual ray capture and tangent conversion on a two-triangle target/source analytic slope, checks signed height at every native texel, validates alpha/status and encoded-normal error, then performs transactional PNG export and checks all three image dimensions and the completed manifest. It also checks an export cancellation after output has begun and an in-progress bake cancellation. This fixture establishes bounded completion, not performance on production meshes.

Independent header/manifest inspection also confirmed all three PNGs are 1024², 2048² and 4096² respectively, each completed manifest records the requested size and full valid-texel count, and cancellation directories do not remain. At 4K the capture completed 16,777,216 independent ray samples (1×1 antialiasing); the test passed signed-height checks at every texel before export.

Reproduce native runs after compiling focused tests (choose a new output directory each time):

```sh
SKETCHOTTER_BAKE_SIZE=2048 \
SKETCHOTTER_BAKE_OUTPUT=/absolute/new/output/folder \
flock -n /home/mark/.cache/codex-build.lock \
  target/debug/deps/sketchotter-34f7125d30e15f16 \
  native_resolution_detail_bake_and_export --ignored --test-threads=1 --nocapture
```

The executable hash is specific to this local build. The same ignored test can be selected through `cargo test --offline --lib native_resolution_detail_bake_and_export -j 1 -- --ignored --test-threads=1 --nocapture`, but Cargo may rebuild after documentation or index changes; exclude compilation when measuring bake RSS. A runner must permit the full debug bake/export duration. All CPU-heavy commands are serialized by `/home/mark/.cache/codex-build.lock`.

## Display regression and remaining manual checks

The existing `normal_bake_comparison_pixels --ignored --test-threads=1 --nocapture` regression passed with Vulkan llvmpipe (software rendering), checking decoded normal lighting, mirrored/orientation conventions, coverage and displacement/bump behaviour. It took 3.12 s and peaked at 171.2 MiB. This is the existing small-map GPU regression, not a hardware-performance or full-4K GUI interaction measurement. The raw renderer log is retained locally.

Remaining manual checks: large production assets, interactive full-4K review on hardware graphics, actual desktop file-manager launch, and the macOS/Windows folder opener. The visible Open folder click/command and missing-folder error are tested without launching another app. Full repository suites, release builds, CI and independent Blender validation were not run for this narrow local change.

All final source files passed focused rustfmt checks and `git diff --check`. No source changes were made after the passing test build; later edits only update validation notes; generated maps and raw logs remain local.
