# Paint and texture conversion review

The reported native window showed vertex paint on a 301,058-vertex level-4
sphere and a disabled capture action. Subdivision discarded UVs while capture
required UVs on the active mesh. The private artwork and screenshot stay local;
committed fixtures and images are synthetic.

The fix retains face-corner UVs through subdivision and recovers compatible
lower-level layouts for existing detailed meshes. Capture reads active-level
vertex values. Only levels in the same continuous UV-layout family receive the
image. Existing independent layouts, including intentionally removed mappings,
retain ownership. Masks and seams interpolate per face corner. Quad interiors
use four-corner interpolation; an internal diagonal discontinuity rejects with
an actionable repair rather than stitching independent values together.

The reverse action samples the assigned paint channel into active-level vertex
materials. It retains the source image in the library and removes that image's
overlay from matching levels. Sampling uses coverage-aware linear values and
face-area weighting at joined UV seams. Other channels, geometry and source
pixels remain unchanged. Unsupported material combinations and genuinely
unrepresentable HDR values reject explicitly. Endpoint rounding is bounded;
image data is not broadly clipped into the vertex range.

## Findings and fixes

- Capture previously could not use lower-level UVs. Existing-project recovery
  and inherited subdivision mappings now cover this path.
- Independent review found that fully removed UV mappings could be treated as
  missing. Current layouts now remain ownership barriers, including a removed
  intermediate level above an older mapped layout. Rejection preserves history.
- The actual dense sphere round-trip exposed saturated raster samples outside
  the source range. Raster-edge coverage tolerances are now converted to
  nonnegative normalized interpolation weights, and image sampling normalizes
  bilinear weights before accumulating coverage. Genuine HDR input is retained
  or rejected explicitly rather than silently clipped. The earlier failure is
  retained in dense-before-rounding-fix.txt.

## Evidence scope

Focused checks cover high-only paint absent from all lower levels, source image
identity, independent layouts, channel preservation, saturated endpoints, seam
weights, cancellation, stale results, exact Undo/Redo, level switching,
save/reopen and encoded EXR export. Raw final logs beside this report state the
executed checks and counts.

The rendered control harness clicks both conversions in compact and expanded
1200 × 900 layouts on a software Vulkan adapter. Inspected captures show the
active paint/UV levels, reachable capture action, the colour image in the library
and UV preview, and removal of the converted image overlay. This establishes
those controls and rendered previews; it is not a physical pen/accessibility or
native input-latency test.

The bounded dense fixture uses the reported 301,058 vertices and 602,112
triangles with a 256 × 256 float capture. Its process high-water resident memory
is recorded in the raw manual test log. This does not establish memory usage for
larger images, the whole desktop, or representative production artwork. Debug
harness timings are diagnostic only. Full resulting-head CI remains required
before merge, followed by the user's native workflow acceptance.

Final local result: **53 unique focused CPU checks**, one dense sphere round-trip
and one rendered control test covering both layouts and both conversion
directions passed. Counts are deduplicated in test-inventory.json. The final
dense process high-water RSS was 440,748 KiB (about 430 MiB) at 256 × 256.
All final commands completed without a memory-guard stop. Earlier compiler
guard stops were followed by a smaller package compiler workload; no budgets
or mesh resolution were raised to obtain these results.
