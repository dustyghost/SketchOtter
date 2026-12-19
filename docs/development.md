# Development

[Install from source](installation.md#get-the-source-and-start-the-app) · [Engineering guide](engineering.md) · [Architecture](architecture.md) · [Testing](testing.md)

## Set up a contribution

1. Launch SketchOtter from your checkout. Rustup uses `rust-toolchain.toml`.
2. Agree substantial work in an issue. Create a branch for one change.
3. Reproduce the problem and identify [which module owns it](architecture.md#ownership-and-responsibilities).
4. Choose a focused check and [start a QA record](qa-workflow.md#execute-and-record) before editing. You need Python 3 and Git.

## Checks and profiling

Run commands from the repository root. On a memory-limited machine, [check available memory and use the build lock](testing.md#before-compiling-on-linux) first.

On Linux, for example, check that retopology rejects an open surface without changing the document.

```sh
flock -n "$HOME/.cache/codex-build.lock" cargo test --locked -j 1 --lib \
  --features focused-retopology guided_retopology_rejects_open_surfaces_without_changing_the_document \
  -- --test-threads=1
```

Look for the named test and `1 passed`. A misspelled filter can succeed with zero tests.
For changes to controls or appearance, [check a rendered interaction](gpu-rendering.md#validation).

Run `python3 scripts/check-docs.py` for documentation changes. It checks local links and the regression index. Inspect screenshots and try the actual steps separately.

[PR CI](../.github/workflows/ci.yml) runs formatting, the full suite, Clippy, the native solver and three Mesa Vulkan groups.
It also checks the focused test inventory, GPU selection and benchmark comparisons.

## Prepare a pull request

1. Check success, cancellation, invalid input and undo where relevant. Preserve version 1 project and brush compatibility.
2. [Update affected docs](maintaining-documentation.md). Check the diff for unrelated edits, private paths, artwork and diagnostic bundles.
3. Refresh and validate the QA record against the final diff. Commit it with the change.
4. Describe the problem, resulting behaviour and checks. Link the issue and flag outstanding device or platform checks.

Before publishing, follow the [documentation checklist](release-checklist.md) and [release instructions](../.github/RELEASING.md).

## Use the Taskfile

If you have Go Task installed, run `task --list` from the repository root.
Use `task build` for a locked release build and `task run` (or
`task build-and-run`) to build and launch it. For routine checks, the Taskfile
provides `task check`, `task test`, `task fmt-check` and `task clippy`.
These tasks use Cargo defaults. On constrained Linux hosts use the [locked, single-job commands](testing.md#before-compiling-on-linux) for builds and focused tests. Use `task fmt` to apply formatting. You can also run Cargo directly.

## Change the Rust toolchain

`rust-toolchain.toml` pins the compiler, Clippy and rustfmt for local work, CI and releases. Rustup installs that toolchain when needed.

Upgrade the pin deliberately. Check formatting, tests, Clippy and GPU validation before committing a new pin.

## Measure performance

See [GPU rendering and profiling](gpu-rendering.md) for viewport measurements. To measure document transforms and mask edits without a window:

```sh
cargo run --release --locked --example edit_profile
```

## Update guide screenshots

1. On Linux, install the [Mesa Vulkan prerequisites](gpu-rendering.md#validation).
2. Run:

   ```sh
   flock -n "$HOME/.cache/codex-build.lock" env CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 bash scripts/update-doc-screenshots.sh
   ```

3. Inspect the images in `docs/images/` and any extra frames in the temporary directory printed by the script.
4. Update affected guide steps and captions, then the [screenshot inventory](images/README.md). Follow the [documentation style](documentation-style.md) before committing.

The script captures the real app UI and wgpu renderer offscreen using synthetic scenes. It needs no desktop window, uses software rendering and defaults to two Mesa worker threads. It copies selected PNGs only after **every capture test passes**.

The edge workflow review also clicks the real controls: selection, navigation, crease removal, both subdivision operations, loop targets, thickness application and Undo. These captures check appearance and behaviour; use the profiling tools for performance measurements.

### Render a project for investigation

1. Set `CLAY_REVIEW_PROJECT` to the local `.clay` file and `CLAY_GUIDE_PREVIEW` to an output directory.
2. Optionally set `CLAY_REVIEW_MANIFEST` to a diagnostic bundle's `manifest.json` to restore its current camera.
3. Run the ignored project review test:

   ```sh
   cargo test --locked --lib project_file_offscreen_review -- --ignored --test-threads=1
   ```

The test writes `project-review.png` and `project-shaded.png` without editing the project. Inspect both images before using them as evidence. Keep private artwork out of the repository and public reports.

## Architecture and roadmap

- [Architecture](architecture.md): document ownership, sculpting algorithms, UI commands, camera/navigation, rendering/picking, persistence and tablet input.
- [Roadmap](roadmap.md): delivered milestones, acceptance checks and proposals. See [SketchOtter Development](https://github.com/users/dustyghost/projects/6) for current priorities.
- [Adaptive sculpt research review](research/adaptive-sculpt-review.md): smoothing export findings, published methods, and proposed quality and performance work.
- [UI design rules](ui-design.md): requirements for new or changed controls.
