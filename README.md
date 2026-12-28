# SketchOtter

![SketchOtter, a sculpted teal otter](docs/images/sketchotter-splash.jpg)

SketchOtter is a free, open-source desktop sculpting app in alpha testing. Shape a sphere with a mouse or pen, paint it and save it as an editable `.clay` project.

**New to SketchOtter?** [Download a packaged build](https://github.com/dustyghost/SketchOtter/releases) or [build from source](docs/installation.md), then [make your first sculpt](docs/guide/getting-started.md) in about ten minutes.

**Coming from Clay Form?** Open your existing projects as usual. See [migration and data locations](docs/sketchotter-migration.md) for brushes, workspaces, preferences and recovery files.

![A teal bearded head sculpt in the SketchOtter workspace](docs/images/head-sculpt-workspace.png)

The source checkout builds **0.1.0-alpha.10**. See [what changed in Alpha 10](.github/RELEASE-NOTES.md).

SketchOtter is licensed under [GPLv3](LICENSE). Official downloads
are free of charge. **Your creations belong to you:** use, sell, license or
keep your models, textures and other artwork private without crediting SketchOtter or publishing source. Imported third-party material keeps its own terms.
See [licensing and ownership](COPYRIGHT.md).

Release packages target Windows, macOS and Linux on x86-64 and ARM64.
The maintainer has tested Arch Linux; other platforms await user testing. See
[release readiness and current limits](docs/open-source-readiness.md).
[Release instructions](.github/RELEASING.md) cover
Windows, macOS, Linux and ARM64 artifacts, corresponding source and checksums.

## Run

Extract the archive for your operating system and CPU. Open `sketchotter.exe` on Windows, `SketchOtter.app` on macOS or `sketchotter` on Linux. At the development notice, choose **Continue to SketchOtter**.

Windows packages require the [Microsoft Visual C++ v14 runtime](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist/)
for their CPU architecture if it is not already installed.

Follow the [installation guide](docs/installation.md) to install the tools, get the source and launch SketchOtter. If you already have the source and Rust installed, run this from the repository root:

```sh
cargo run --locked --release
```

The first build downloads dependencies and takes longer than later builds. When it finishes, the SketchOtter window should open. Linux needs a Wayland or X11 desktop and a Vulkan-capable GPU and driver; Mesa lavapipe also supports software rendering.

## Documentation

**Start here:** [Make your first sculpt](docs/guide/getting-started.md) — turn the starting sphere into a cratered pocket moon while learning the brushes, navigation, undo and saving.

| Guide | Topics |
| --- | --- |
| [Sculpting and brushes](docs/guide/sculpting.md) | Brushes, alphas, symmetry, stroke modes, adaptive sculpting, undo/redo |
| [Sculpt layers and shape snapshots](docs/guide/sculpt-layers.md) | Record strokes separately, adjust layer strength, save presets and restore detail |
| [Tubes](docs/guide/sculpting.md#draw-a-tube) | Draw editable curves, shape the ends, branch a tube and convert it to a sculptable mesh |
| [Editable 3D paths](docs/guide/paths.md) | Surface and free paths, one-drag rings, live brush guidance, automatic strokes, seam control |
| [Reusable models and object brushes](docs/guide/instances.md) | Linked arrays, path assemblies, captured objects, placement, baking and fusion |
| [Models and mesh tools](docs/guide/modeling.md) | [Parts and primitives](docs/guide/submodels.md), [transforms](docs/guide/transforms.md), [component editing](docs/guide/components.md) and [topology repair](docs/guide/repair.md) |
| [Remeshing](docs/guide/mesh.md) and [retopology](docs/guide/retopology.md) | Subdivision, rebuilding topology and recovering detail |
| [UVs and texture painting](docs/guide/textures.md) | Unwrap UVs, edit islands and paint images |
| [Manage images and edit in GIMP](docs/guide/image-library.md) | Assign or share images, reload external edits and keep baked maps |
| [Export textures and models](docs/guide/texture-export.md) | Prepare renderer maps, OpenUSD and FBX |
| [Detail baking](docs/guide/detail-baking.md) | Transfer surface detail to maps, inspect the preview and export the result |
| [Paint colours and materials](docs/guide/materials.md) | Vertex painting, material swatches, colour palette/sampler, fill and [scene PNG rendering](docs/guide/materials.md#render-the-scene-to-png) |
| [Edge loops and creases](docs/guide/edges.md) | Hole borders, support loops, edge selection, creasing, smooth subdivision, thickness rims |
| [Masks and selection](docs/guide/selection.md) | Mask editing, vertex groups, rectangle/lasso selection, visibility, splitting and deleting faces |
| [Files and recovery](docs/guide/files.md) | Projects, brush files, OBJ import/export, diagnostic bundles, automatic recovery |
| [Navigation and tablet input](docs/guide/navigation.md) | Orbit, pan, zoom, display options, Huion setup |
| [Reference images](docs/guide/references.md) | Embedded photographs/drawings, placement, opacity, locking, visibility |
| [Workspace and shortcuts](docs/guide/workspace.md) | Pinned menus, collapsible panels, custom shelves, workspaces, key bindings |

The guides include worked examples and app screenshots. Try [comparing view projections](docs/guide/navigation.md#example-compare-orthographic-and-perspective-views), [sculpting a fine fold](docs/guide/sculpting.md#example-cut-a-fine-fold), or [importing the sample pyramid](docs/guide/files.md#example-import-the-sample-pyramid).

## For contributors

Start with [Contributing](CONTRIBUTING.md) for submission guidelines, then choose a reference.

| What you’re doing | Read |
| --- | --- |
| Setting up or checking a change | [Development](docs/development.md) and [testing](docs/testing.md) |
| Finding the code to change | [Engineering guide](docs/engineering.md) · [Architecture](docs/architecture.md) · [Worked mesh edit](docs/architecture/mesh-operation.md) |
| Changing the viewport or measuring performance | [GPU rendering and profiling](docs/gpu-rendering.md) |
| Adding or changing controls | [UI design rules](docs/ui-design.md) |
| Writing a guide or updating screenshots | [Documentation style](docs/documentation-style.md) |
| Checking delivered milestones and proposed work | [Roadmap](docs/roadmap.md) |

When a feature changes, update its user guide alongside the code.

## Scope

SketchOtter supports sculpting, subdivision, voxel remeshing and local adaptive mesh refinement. You can edit faces, edges and vertices, combine submodels with Boolean stacks, generate panels from masks or polygon groups, and reuse models through live arrays and object brushes. You can also paint colour, metallic and roughness values on vertices or textures, unwrap UVs and exchange images with GIMP. Use [guided retopology](docs/guide/retopology.md) to rebuild quad flow with symmetry, closed paths, group boundaries and density paint.

Meshes default to **1,500,000 vertices** and **3,000,000 triangles** each. Raise these limits in **Settings → Mesh capacity**, then restart SketchOtter. Settings allow up to **16 million vertices** and **32 million triangles** per mesh; usable capacity depends on your hardware and scene. Mesh and alpha file sizes remain bounded when loading. See [Change mesh capacity](docs/guide/workspace.md#change-mesh-capacity).

Meshes retain quad topology where available; triangles are used for rendering and picking. The viewport supports orthographic and perspective views with wgpu rendering. Sculpting, picking and topology operations run on the CPU, which can limit editing speed in large scenes.

For technical details, see the [architecture guide](docs/architecture.md) and [GPU rendering guide](docs/gpu-rendering.md).
