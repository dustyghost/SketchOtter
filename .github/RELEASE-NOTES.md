**SketchOtter Alpha 10 (0.1.0-alpha.10)**

### Changes since Alpha 9

Build a separate low-resolution mesh over a sculpt with **Topology Brush**. Draw crossing strokes to preview triangles and quads, then choose **Create submodel** to edit the result in Modeling. You can also build a strip of quads along an existing path. [Manual retopology guide](https://github.com/dustyghost/SketchOtter/blob/v0.1.0-alpha.10/docs/guide/manual-retopology.md) · [#296](https://github.com/dustyghost/SketchOtter/pull/296)

[Compare Alpha 9 with Alpha 10](https://github.com/dustyghost/SketchOtter/compare/fbd6fe68dd4ba367ed76a31e9e1e406e9f0303b9...v0.1.0-alpha.10)

### Upgrading from Alpha 8

Alpha 9 was a draft. If you last used Alpha 8, you’ll also find these changes in Alpha 10.

- Shape coils, spires and horns with the new Shell primitive. [#281](https://github.com/dustyghost/SketchOtter/pull/281)
- See through a single submodel or all visible parts with temporary X-ray transparency. [#277](https://github.com/dustyghost/SketchOtter/pull/277)
- Combine lattice, pose and curve edits in the deformation stack. Rotate the frame to line up with your model and undo individual changes after Apply. [#282](https://github.com/dustyghost/SketchOtter/pull/282), [#283](https://github.com/dustyghost/SketchOtter/pull/283)
- Draw more evenly spaced freehand Detail strokes. Spacing now follows the distance the brush travels across frames. [#279](https://github.com/dustyghost/SketchOtter/pull/279)
- Explore the expanded workspace menus and choose a theme for the interface. [#284](https://github.com/dustyghost/SketchOtter/pull/284)

[Compare Alpha 8 with Alpha 10](https://github.com/dustyghost/SketchOtter/compare/v0.1.0-alpha.8...v0.1.0-alpha.10)

### Downloads

Choose the archive for your operating system and CPU. `aarch64` means ARM64; Apple Silicon Macs use `macos-aarch64`.

Launch `sketchotter` on Linux, `sketchotter.exe` on Windows or `SketchOtter.app` on macOS. Linux packages also accept the previous `clay-form` command.

Linux archives target glibc 2.35+ desktops with a working Vulkan driver. They are not Alpine/musl builds. Windows requires the Microsoft Visual C++ v14 runtime for the selected architecture; use [Microsoft's supported redistributable installer](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist/) if needed. The runtime is not bundled.

Windows packages are unsigned. macOS packages have an ad-hoc signature and are not notarized. Operating systems may show download or launch warnings.

**Corresponding source:** `sketchotter-v0.1.0-alpha.10-source.tar.gz` contains the exact app source, build scripts, lockfile and vendored Cargo dependencies for these binaries. See its README and pinned Rust toolchain to rebuild. The compiler and operating-system SDKs are installed separately. Licence notices are included in each binary archive and in About. `SHA256SUMS` contains the archive hashes.

### Current limits

Configurable mesh limits extend to 16 million vertices and 32 million triangles per mesh. These are safety ceilings, not performance guarantees: large scenes can become slow or exceed available memory well below them. Live instances have separate project and expanded-geometry budgets; make an array editable before exporting its result. Preserve surfaces requires closed, consistently oriented solids, and local joins still need wider production-sculpt testing. Guided retopology can reject difficult inputs or reach its bounded solve limit; inspect its preview before applying.

Please include your OS, GPU and input device when reporting problems.
