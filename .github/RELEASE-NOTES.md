**SketchOtter Alpha 10 (0.1.0-alpha.10)**

### Changes since Alpha 9

- Rebuild a sculpt with [guided retopology](https://github.com/dustyghost/SketchOtter/blob/v0.1.0-alpha.10/docs/guide/retopology.md). Choose **Automatic** for a first preview or **Guided** to paint where you want more detail. Use a closed path to require an edge loop or steer nearby edges. Eligible vertex group borders can guide the layout too. [#303](https://github.com/dustyghost/SketchOtter/pull/303)
- Follow the model’s mirror plane and share vertices along the seam. Draw one eye guide for both eyes. For a lip contour that crosses the centre twice, use the Rounded layout. [#302](https://github.com/dustyghost/SketchOtter/pull/302) and [#303](https://github.com/dustyghost/SketchOtter/pull/303)
- [Move, rotate, stretch or smooth a whole path](https://github.com/dustyghost/SketchOtter/blob/v0.1.0-alpha.10/docs/guide/paths.md). Send a saved surface path straight to guided retopology.
- Edit either side of a [linked Tube](https://github.com/dustyghost/SketchOtter/blob/v0.1.0-alpha.10/docs/guide/sculpting.md), simplify new freehand strokes and save the project while editing. [#301](https://github.com/dustyghost/SketchOtter/pull/301)
- Cleaned up compiler warnings in Windows builds and pen tests. [#305](https://github.com/dustyghost/SketchOtter/pull/305)

[All changes since Alpha 9](https://github.com/dustyghost/SketchOtter/compare/v0.1.0-alpha.9...v0.1.0-alpha.10)

### Downloads

Choose the archive for your operating system and CPU. `aarch64` means ARM64; Apple Silicon Macs use `macos-aarch64`.

Launch `sketchotter` on Linux, `sketchotter.exe` on Windows or `SketchOtter.app` on macOS. Linux packages also accept the previous `clay-form` command.

Linux archives target glibc 2.35+ desktops with a working Vulkan driver. They are not Alpine/musl builds. Windows requires the Microsoft Visual C++ v14 runtime for the selected architecture; use [Microsoft's supported redistributable installer](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist/) if needed. The runtime is not bundled.

Windows packages are unsigned. macOS packages have an ad-hoc signature and are not notarized. Operating systems may show download or launch warnings.

**Corresponding source** `sketchotter-v0.1.0-alpha.10-source.tar.gz` contains the exact app source, build scripts, lockfile and vendored Cargo dependencies for these binaries. See its README and pinned Rust toolchain to rebuild. The compiler and operating-system SDKs are installed separately. Licence notices are included in each binary archive and in About. `SHA256SUMS` contains the archive hashes.

### Current limits

Configurable mesh limits extend to 16 million vertices and 32 million triangles per mesh. These are safety ceilings, not performance guarantees: large scenes can become slow or exceed available memory well below them. Live instances have separate project and expanded-geometry budgets; make an array editable before exporting its result. Preserve surfaces requires closed, consistently oriented solids, and local joins still need wider production-sculpt testing. Guided retopology can reject difficult inputs or reach its bounded solve limit; inspect its preview before applying. Rounded layouts can soften sharp bends. Layout symmetry supports one mirror plane.

The maintainer has tested SketchOtter on Arch Linux. Other platforms still need hands-on testing. Please include your OS, GPU and input device when reporting problems.
