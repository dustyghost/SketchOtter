---
name: review-sketchotter-visually
description: Inspect SketchOtter rendering, layout and previews through controlled captures and actual image review after visible changes.
---

# Review Sketchotter Visually

Read AGENTS.md, docs/qa-workflow.md and relevant capture instructions in
docs/gpu-rendering.md or docs/development.md. Update the visual review record.

Compare the same saved input, camera, lighting, viewport size and relevant
settings; disclose uncontrolled differences. Use copies of private inputs and
retain sanitized evidence only.

Generate the smallest relevant capture or inspect the app, then actually view
the images. Geometry assertions and successful capture generation are not visual
inspection. Choose views exposing affected silhouette, shading, seams, wireframe,
clipping, selection/preview readability and layout. Compare preview with the
committed result when affected.

Distinguish pixel/depth/clipping assertions, real control-click tests, manual
image inspection and desktop/device interaction; they support different claims.
Do not add routine CI screenshots without automatic correctness assertions.
Preserve manual capture tools and useful distinct regressions.

Record artifact paths/links, revision, settings and actual observations. Give
concrete evidence for defects. If rendering or image inspection is unavailable,
record blocked checks instead of a pass. After fixes, inspect comparable views.

Keep this review proportionate under AGENTS.md and docs/qa-workflow.md. Reuse
existing focused results and captures; one independent reviewer may cover all
applicable skills. Do not launch a separate test campaign just because this skill
was selected. Request only the smallest missing check for a specific acceptance
gap or confirmed risk, and coordinate builds with the implementer. Optional stress
or device campaigns are disclosed limits, not routine completion gates.
