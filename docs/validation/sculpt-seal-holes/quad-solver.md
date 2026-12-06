# Quad-oriented Sculpt hole repair

Follow-up to the first #228 slice, with shared cap work relevant to #125.
Sculpt Seal holes opens with Quad-oriented selected. Adaptive triangles remains
an explicit alternative. Closing and reopening resets the choice to Quads;
Modeling defaults are unchanged.
This does not claim full acceptance of either issue.

## Controls and topology

In Sculpt, open **Mesh → Seal holes** and choose **Patch topology → Quad-oriented**.
Choose the actual openings to include, then **Preview repairs**. The preview and
Apply status show real logical quad and standalone triangle counts. Each logical
quad is rendered as two triangles; those render halves are not counted as two
standalone triangle faces. **Show wireframe** displays quad edges when triangle
wire display is disabled in Wire settings.

For rims with at most 128 edges, the solver first tries the existing structured Coons grid construction, extended
to the Sculpt curved-rim projection. Compatible even rims get interior rows with
one edge for each original boundary edge. If a sound grid does not fit, the same
Quad-oriented strategy tries the existing boundary-triangle pairing solver and
alternate interior diagonals. Its input is exclusively the boundary-only ear-cut
seed. Adaptive triangles and grids containing interior vertices never enter the
tree matcher, whose dual-tree assumption would not hold for those inputs.

The pairing path may produce a mixed patch. An odd-length fixed rim cannot bound
an all-quad disk: the preview explicitly says **Mixed patch** and reports both
counts. Even irregular rims can also retain triangles for layout quality, with
an explicit mixed label. A triangle-only result is rejected. The tool never
switches to Adaptive silently; select **Adaptive triangles** yourself if wanted.

Quad layout density follows the fixed rim; the tool does not split rim edges.
Spacing and Interior smoothing remain Adaptive controls and are hidden for
Quad-oriented. Quad fitting interpolates the rim directly rather than applying
Adaptive's interior fairing. There is no promise of global regular edge flow or
surface tangent matching.

## Limits and safety

- Quad-oriented uses a separate bounded dense solver above 128 rim edges, up to
  8,192 edges. It constrains every original edge, grades interior samples, fits
  interior heights and pairs quality-checked faces on a general graph. See
  [dense-rim validation](dense-rims.md) for results and resource/geometry limits.
  Dense Adaptive uses the same bounded constrained layout with triangle-only
  output; small seed failures can also retry it. See [default and Adaptive follow-up](default-and-adaptive.md).
- Rims must project to a simple outline and remain within Sculpt's explicit 50%
  depth/span restriction. This is not Modeling's old 5% restriction. The span is
  the maximum distance from the first rim vertex; depth uses the rim area normal.
- After fitting, every new quad must have finite projected scaled corner values
  at least 0.12, adjacent edge-length ratios no larger than 10, and agreement of
  its two rendered-half normals of at least 0.5. Every actual new render triangle
  must face the rim normal, have nonzero area and have longest-edge-squared /
  twice-area no larger than 20. A logical quad count alone cannot pass validation.
- The shared surface/weld and bounded intersection checks still run on the final
  candidate. Protected or hidden rims, folded/ambiguous boundaries, unsafe
  intersections, collapsed patches and poor quad layouts are rejected before Apply.
- Original rim vertices, connectivity, unrelated faces, other submodels, masks,
  materials/colours, groups, creases and existing UV corners remain preserved.
  New grid vertices blend attributes from opposite rim sides; added faces use
  group 0 and have unmapped custom UVs. The small pairing path introduces no vertices. Dense attributes blend the nearest
  sampled original rim edge, and dense heights use a positive-weight harmonic fit.
- Preview/Apply equality, one-step Undo/Redo, Cancel/Escape and stale mesh/model/
  symmetry/options protection continue to apply. There is no global remesh or
  automatic symmetry duplication.

## Focused fixtures and checks

The positive grid control uses #225's ten-edge rectangular tube: spans 3/2/3/2,
six actual quads, and zero standalone triangles. The main Sculpt control uses an
irregular twelve-edge curved rim beyond the 5% Modeling tolerance and requires
real interior rows. Other fixtures include an even curved concave opening, an
odd curved pentagon with explicit mixed output, a triangle-only rejection, a
severely stretched rim, intersecting thin geometry and protected rims.

Tests inspect actual rendered triangles after fitting, and again after real
`.clay` save/load. A separate regression starts with a valid logical quad and
fits it into a folded configuration with no entirely outward render diagonal;
it must fail even though its logical quad count and triangle storage still exist.
Geometry/history tests cover old Adaptive behavior and strategy-change staleness.
The manual Vulkan review operates the actual Sculpt topology selector, previews
both even and odd fixtures, compares the original, applies, and uses Undo/Redo.

## Short artist checklist

1. On the even curved fixture choose Quad-oriented, preview and inspect actual
   counts, shaded shape and polygon wireframe. Check the interior rows and seam.
2. Switch to Adaptive triangles: the old draft must become unavailable. Preview
   again and compare local density. Switch back and preview before applying.
3. On the odd fixture, expect an explicitly labelled mixed patch with nonzero
   quads and triangles, or a rejection for an unsuitable rim. Never accept an
   all-quad claim on an odd untouched boundary.
4. Cancel/Escape, then preview and Apply. Confirm one Undo/Redo step, save/reopen,
   and brush/smooth across the seam. Check other submodels and excluded rims.

Full production-asset coverage, arbitrary overhanging/nonprojectable rims,
continuity fitting, user-controlled quad density and extraordinary-vertex
optimization remain outside this slice. Native artist/stylus acceptance remains
manual even when geometry and offscreen UI checks pass.

## Local results — 6 December 2026

- 15 focused repair/workflow tests passed, including retained Adaptive cases,
  the new quad fixtures, strategy staleness, protection, attributes, one-step
  history and actual .clay save/load.
- The fitted-quad/no-outward-diagonal regression passed separately.
- 16 existing manual topology, Modeling cap/Grid Fill and preview/history regressions passed.
- The actual Sculpt topology-control Vulkan review passed on both even and odd
  curved fixtures. The even preview reported **9 quads / 0 triangles** with
  interior rows; the odd preview reported **1 quad / 1 triangle** and a mixed
  label. Original/result comparison, Apply, Undo and Redo passed.
- The previous Adaptive Sculpt Vulkan review passed, including brush/smooth
  strokes after repair.
- Changed Rust formatting and diff whitespace checks passed.

Vulkan captures used llvmpipe software rendering with two worker threads.
The large test build showed memory pressure; subsequent focused compilation
used one compiler job and
`--config 'profile.test.package.sketchotter.debug=0'` under the shared build lock.
This keeps test assertions/behavior and reduces debug data; it does not change
production release settings. No broad suites or lint runs were added.

The checked render triangle tests follow known outward fixture orientation after
fitting/fairing and again after .clay reopen. Logical quad counts are checked
against the actual stored quad faces and standalone triangle counts, not inferred
from a requested strategy.

![Curved even rim: nine welded quads and interior rows](sculpt-quad-even-wireframe.png)

![Curved odd rim: one quad and one explicitly reported triangle](sculpt-quad-odd-wireframe.png)
