# Detail baking for studio workflows

Research and proposed implementation scope for [issue #13](https://github.com/dustyghost/SketchOtter/issues/13), 29 November 2026.

For the shipped controls and limits, see [Detail baking](../guide/detail-baking.md). The milestones below describe the original proposal.

The proposed feature transfers a detailed sculpt onto a lighter, UV-mapped model while preserving both inputs. Success means that another application can reconstruct the intended appearance at a known scale. A completed image export alone does not establish this.

These requirements are inferred from documented production tools and SketchOtter's existing contracts. They need validation with artists and representative assets; they are not findings from studio interviews.

## Artist needs and proposed responses

| Workflow | What the artist needs | Proposed SketchOtter response |
| --- | --- | --- |
| Game characters and props | Preserve sculpt detail on an economical render mesh | Tangent-space normals, explicit normal orientation, consistent tangent generation and an exported target matching the bake |
| Film and animation assets | Recover folds, relief and silhouette in a subdividing renderer | Signed scalar displacement with declared units, reference surface, subdivision and UV smoothing settings |
| Multipart assets | Keep a buckle, eyelid or garment from contaminating nearby surfaces | Explicit source-to-target pairing, bounded projection and visible ambiguous/missed samples |
| Iterative sculpt revisions | Recheck changed detail without damaging approved work | Quick preview, retained settings and separate candidate results; accept or discard as one operation |
| Asset handoff | Reproduce the result without guessing shader settings | Maps, target identity and machine-readable encoding/settings metadata, with a short renderer setup guide |

Adobe documents separate normal orientations in its [normal baker](https://experienceleague.adobe.com/en/docs/substance-3d/bakers/bakers-settings/normal-map-from-mesh). This supports exposing **OpenGL (+Y)** and **DirectX (−Y)** as explicit choices. Propose MikkTSpace as the initial tangent basis, and verify the actual receiving application's configuration rather than relying on the orientation label alone. Epic exposes MikkTSpace in its [mesh utilities](https://dev.epicgames.com/documentation/unreal-engine/API/Developer/MeshUtilities/IMeshUtilities).

ZBrush's [Multi Map Exporter](https://help.maxon.net/zbr/en-us/Content/html/user-guide/zbrush-plugins/multi-map-exporter/multi-map-exporter.html) exposes subdivision, UV smoothing, midlevel and scale, and distinguishes integer from float displacement output. SketchOtter should carry these choices through the bake and handoff. In particular, the reference for displacement must match the surface the receiving renderer subdivides; differences in subdivision or UV interpolation can change the reconstructed shape.

Adobe's [mesh matching](https://experienceleague.adobe.com/en/docs/substance-3d/bakers/features/matching-by-name) isolates corresponding parts to prevent unwanted transfer. Start with an explicit pair of submodels or stored levels; do not query every visible scene object. Part-level restrictions within a combined mesh still need a defined policy. Name-based batch matching can follow explicit pairing.

## Proposed artist flow

1. Open **Bake details** from mesh tools. Show **Detailed source** and **Target receiving the maps**, with names, subdivision levels and mesh counts. Keep normal/displacement work separate from colour painting.
2. Choose **Normal — shading detail**, **Height — bump shading**, or **Displacement — changes geometry**. Height and displacement can share scalar data, with different preview interpretation. Explain that scalar displacement cannot reproduce every overhang or sideways surface change.
3. Check the target UVs and reference surface. Explain invalid, overlapping or unsupported coordinates before allocating the bake. Never silently repack an authored layout.
4. Show projection bounds/cage in the viewport. Begin with independent outward/inward distances, a declared distance unit and a low-resolution coverage preview. Keep projection directions separate from the target shading normals. Retain an implementation path for a custom cage; uniform distances alone may be inadequate for tight folds and thin shells.
5. Inspect source, unmodified target and reconstructed target under the same camera and lighting. Show missed, opposing and ambiguous samples in both UV space and on the model. Clicking a problem should locate it. Preserve a validity mask: padded pixels must not conceal missing surface samples.
6. Run the final bake with resolution, precision, antialiasing and padding visible. Show progress and Cancel. Revalidate source/target revisions before accepting a result.
7. Accept a candidate or discard it. Export through staging files, validate dimensions and finite values, and publish a completion manifest last. A cancelled or failed job must not replace an existing completed export.

Adobe's [bake visualization](https://experienceleague.adobe.com/en/docs/substance-3d-painter/using/baking/baking-visualization-settings) makes projection coverage and hard-edge seam problems visible. This supports treating diagnostics as part of the initial workflow. Its [common parameters](https://experienceleague.adobe.com/en/docs/substance-3d/bakers/bakers-settings/common-parameters) also document antialiasing and pixel dilation; expose these as quality controls and verify results at reduced texture sizes.

## Encoding and reconstruction contract

- Normal maps are linear data. Declare tangent basis, channel order, Y sign, image origin and the exact target triangulation, UVs and shading normals. Preserve mirrored-island handedness. Bake and preview must use the same basis.
- Compute displacement against an explicit reference surface. Use positive values outward along its declared normal field. Record object transforms and model-unit conversion; do not label a distance as centimetres without a unit mapping.
- For full-float EXR, propose signed model-unit distances with neutral value zero and scale one. Do not normalize each map independently.
- For normalized integer height, record the decoding equation `distance = (sample - midlevel) * scale`, including units and measured range. Reject clipping unless the artist explicitly chooses a narrower range.
- Issue #13 requires 16/32-bit float validation. Distinguish half-float EXR from 16-bit integer PNG in both controls and tests. Quantization and maximum representable values need checks before half-float output.
- Record subdivision algorithm, level, boundary/crease rules and UV smoothing. A preview on displaced triangles cannot by itself certify a different renderer's subdivision surface.
- If normal and displacement are used together, define whether normals encode all source detail or only the residual after displacement. Do not apply the same detail twice by default.

The [Blender displacement node](https://docs.blender.org/manual/en/latest/render/shader_nodes/displacement/displacement.html) distinguishes bump from geometry displacement and exposes midlevel, scale and displacement space. The reconstructed preview must identify which effect is being shown and use enough tessellation for the requested detail.

## Existing code and implementation boundaries

Reviewed local commit `e123bec`:

- [Material texture bake](../../src/sculpt/texture/bake.rs) rasterizes UVs, interpolates material values, supports cancellation and progress, and pads output. It does not compare geometric surfaces. Reuse suitable rasterization infrastructure after checking its coverage and sampling rules.
- [Document projection](../../src/document/projection.rs) resolves separate submodels and stored subdivision levels. Reuse its selection concepts, with stable model identities/revisions for background work. Its current target checks and cloning behavior need review for baking.
- [Surface projection](../../src/sculpt/projection.rs) provides spatial queries, component information and projection diagnostics. Audit and extend it for bounded bake rays and hit policy; nearest-point projection is not automatically equivalent to a cage bake.
- [Texture assets](../../src/sculpt/texture.rs) expose only colour, roughness and metallic channels, a 4096 maximum dimension and a scene pixel budget. [Pixel storage](../../src/sculpt/texture/pixels.rs) distinguishes integer U16 and Float32; it does not represent half-float output as a separate precision choice.
- [Texture jobs](../../src/app/textures.rs) and [UV/image workflow notes](uv-textures.md) provide existing transactional and export behavior to preserve. New normal/displacement data needs its own semantics and usable previews before ordinary paint controls expose it.

Start with one source/target pair and one 0–1 UV tile within current texture limits. This is useful for individual game assets and bounded displacement studies, but does not establish full film asset support. Multi-tile UDIM layouts and larger textures require deliberate storage, preview and export work; reject them clearly in the first slice and keep tile identity in the design. Validate demand with a hero-asset artist before promising production suitability.

Keep memory bounded: process output regions and maps sequentially, accumulate supersamples within a region, and estimate mesh, acceleration structure, preview and image allocations before starting. A single 4096² RGBA32F buffer occupies 256 MiB, before copies and geometry. Do not implement antialiasing by unconditionally allocating a full oversized image.

## Implementation sequence

The first implementation slice provides a read-only CPU capture API in
`sculpt::detail_bake` and `Document::bake_detail_map`. It samples the current
triangulated target along interpolated display normals, records signed model-unit
height and geometric source normals, and retains per-texel validity plus a summary
report. Shared UV edges have one raster owner; actual overlapping coverage is
invalid. Multiple distinct ray intersections are conservatively ambiguous.
Normalized integer height encoding rejects clipping. A bounded search budget and
cancellation fail without publishing a partial result.

The initial foundation did not provide a Bake details panel, tangent-space normal
encoding, cage editing, padding, antialiasing, map files, or a reconstructed
render preview. Its triangle reference is not a renderer subdivision limit surface.
The proposal split the remaining work into four stages.

1. **Projection and encoding contract:** deterministic small fixtures for flat/raised/inset detail, separate topology, both source-selection routes, bounded hits, signed height and validity diagnostics. No production UI until the map semantics are established.
2. **Normal workflow:** tangent generation, both Y orientations, candidate preview, cancellation, padding, export metadata and independent shading comparison. Preserve the existing material bake as a regression baseline.
3. **Displacement workflow:** explicit reference evaluation, float output, bump and geometry previews, units/range controls, and independent renderer reconstruction. Include an asset with meaningful silhouette change.
4. **Artist review and hardening:** inspect a seamed organic sculpt and a multipart hard-surface prop; refine cage control and diagnostics using observed failures. Confirm UDIM, custom cage and batch priorities with the artists.

These are proposed slices within #13, not additional tracked stories. AO, reusable export presets and channel packing remain with #69; roughness/metallic authoring remains with #70. Curvature and vector displacement are outside this core baker.

## Acceptance evidence

| Fixture or check | Required evidence |
| --- | --- |
| Flat target with known raised and inset source | Signed height and normal direction match analytic expectations, including after export/import |
| Separate topology and stored subdivision source | Same contract works without matching vertex indices; both selection paths are demonstrated |
| Seamed and mirrored UVs, hard edges | Matching tangent handedness, documented normal splits, visible continuity under moving light and reduced-resolution sampling |
| Thin shell and nearby unrelated surface | Constrained hit selection; misses and ambiguity remain visible rather than silently accepting a wrong sheet |
| Rounded, displaced silhouette | Source and reconstructed surface compared at fixed cameras with matched subdivision and units |
| Normal, bump and true displacement | Separate visual evidence of shading-only effects and geometry change; combined use avoids double detail |
| Cancellation, scene revision and file failure | Inputs and existing maps preserved; Undo restores accepted changes; incomplete outputs lack a valid completion manifest |
| Independent renderer | Record renderer/version, target mesh, transforms, shader settings, normal convention, UV/subdivision settings and actual integer/half/full-float formats |

Measure normal angular error, displacement reconstruction RMS/95th-percentile/maximum distance, valid coverage and seam discontinuity. Report invalid samples separately from error on valid samples. Choose numerical pass thresholds from analytic fixtures and representative asset scale before implementing acceptance tests. Do not substitute a single average error or screenshot for the other evidence.

For artist review, observe whether an artist can identify the source/target, diagnose a deliberately missed region, rebake after a sculpt revision and reproduce the result in their receiving application. The key unanswered priorities are primary receiving engine/renderer, normal versus displacement frequency, typical asset sizes, UDIM use and custom cage frequency.

## Normal candidate slice — 2 December 2026

The separate Bake details review window now selects a submodel/stored-level
source, generates per-corner MikkTSpace tangent-space normals in either Y
orientation, retains explicit coverage diagnostics, pads only uncovered RGB,
and exports a 16-bit PNG, validity mask, exact triangulated target and completion
manifest. Candidates run in a cancellable background worker and are invalidated
by scene/settings changes. The UV lighting check decodes the quantized map with
the same inverse basis; it is not a full 3D preview. See the
[normal review guide](../guide/detail-baking.md) for limits and receiving settings.

This advances slice 2 without completing it. Full 3D source/target comparison,
curved seam and hard-edge independent renderer acceptance, antialiasing, and
saved bake settings remain before artist acceptance. Displacement is still
slice 3. The output is a separate candidate, so there is no scene texture
assignment or Undo transaction to commit in this increment.

## 3D normal comparison slice — 2 December 2026

The candidate now includes immutable GPU review snapshots and an optional
three-view comparison of detailed source, unmodified target and baked target.
The views share an orthographic camera, bounds, light and neutral material.
The fragment shader decodes the exported 16-bit image using interpolated,
unnormalized MikkTSpace T/B/N and the declared Y orientation. It samples padding
for lighting while retaining the raw coverage mask for diagnostics. Geometry
and silhouette are never displaced by this normal preview.

This delivers the in-app 3D normal comparison portion of slice 2. Controlled
curved/seamed capture and pixel regressions supplement the existing planar
Blender check; they do not replace independent curved-asset or artist acceptance.
Smoothed source normals, antialiasing, retained settings and displacement remain.

## Scalar reconstruction and quality — 2 December 2026

The current implementation supersedes the limitations of the earlier slices
above. It includes signed half/full-float EXR or normalized integer height,
separate normal/bump/displacement comparisons, explicit linearly refined
reference meshes, smooth source normals, four-sample antialiasing, compatible
custom cages, bounds wire, pixel-to-surface diagnostics and saved numeric
settings. Displacement follows welded angle-weighted reference normals, while
normal shading retains split corner normals and MikkTSpace tangents. The
reference is explicitly not a renderer subdivision limit surface.

See the [current guide](../guide/detail-baking.md) and
[complete validation](../validation/complete-bake-2026-12-02/README.md) for limits,
encoding, measured independent reconstruction, and remaining artist acceptance.
