**SketchOtter Alpha 8 (0.1.0-alpha.8)**

### Changes since Alpha 7

- Draw editable hoses and cables with the Tube brush. Choose a profile, reuse spiral paths, branch a tube or weld its junctions. This release also fixes symmetry previews and bend recovery. ([#235](https://github.com/dustyghost/SketchOtter/pull/235), [#237](https://github.com/dustyghost/SketchOtter/pull/237), [#241](https://github.com/dustyghost/SketchOtter/pull/241), [#243](https://github.com/dustyghost/SketchOtter/pull/243))
- Keep sculpt edits on separate layers, capture snapshots and use Restore Shape to recover earlier details. Recovery controls now stay within reach in short windows. ([#251](https://github.com/dustyghost/SketchOtter/pull/251), [#253](https://github.com/dustyghost/SketchOtter/pull/253))
- Preview hole repairs in Sculpt, including dense quad layouts. ([#231](https://github.com/dustyghost/SketchOtter/pull/231))
- Paint roughness and metallic values, bake normal and displacement maps, and inspect reconstructed detail in 3D. Export reusable texture sets with the bakes you reviewed. ([#230](https://github.com/dustyghost/SketchOtter/pull/230), [#249](https://github.com/dustyghost/SketchOtter/pull/249), [#246](https://github.com/dustyghost/SketchOtter/pull/246), [#267](https://github.com/dustyghost/SketchOtter/pull/267))
- Open and save projects through native dialogs. Viewport controls stay behind the dialog while you choose a file. ([#233](https://github.com/dustyghost/SketchOtter/pull/233))

[All changes since Alpha 7](https://github.com/dustyghost/SketchOtter/compare/v0.1.0-alpha.7...v0.1.0-alpha.8)

### Downloads

Choose the archive for your operating system and CPU. `aarch64` means ARM64; Apple Silicon Macs use `macos-aarch64`.

Launch `sketchotter` on Linux, `sketchotter.exe` on Windows or `SketchOtter.app` on macOS. Linux packages also accept the previous `clay-form` command.

Linux archives target glibc 2.35+ desktops with a working Vulkan driver. They are not Alpine/musl builds. Windows requires the Microsoft Visual C++ v14 runtime for the selected architecture; use [Microsoft's supported redistributable installer](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist/) if needed. The runtime is not bundled.

Windows packages are unsigned. macOS packages have an ad-hoc signature and are not notarized. Operating systems may show download or launch warnings.

**Corresponding source:** `sketchotter-v0.1.0-alpha.8-source.tar.gz` contains the exact app source, build scripts, lockfile and vendored Cargo dependencies for these binaries. See its README and pinned Rust toolchain to rebuild. The compiler and operating-system SDKs are installed separately. Licence notices are included in each binary archive and in About. `SHA256SUMS` contains the archive hashes.

### Current limits

Configurable mesh limits extend to 16 million vertices and 32 million triangles per mesh. These are safety ceilings, not performance guarantees: large scenes can become slow or exceed available memory well below them. Live instances have separate project and expanded-geometry budgets; make an array editable before exporting its result. Preserve surfaces requires closed, consistently oriented solids, and local joins still need wider production-sculpt testing. Guided retopology can reject difficult inputs or reach its bounded solve limit; inspect its preview before applying.

Please include your OS, GPU and input device when reporting problems.
