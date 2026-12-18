---
name: verify-mesh-edit-contracts
description: Verify SketchOtter geometry, attributes, history and persistence with operation-specific expectations and independent invariants.
---

# Verify Mesh Edit Contracts

Use the geometry-investigator perspective. Read AGENTS.md, docs/qa-workflow.md,
docs/testing.md and the owning module's contract. Update the mesh review.

State what the operation preserves and intentionally changes. Sculpting,
adaptive refinement, remeshing and retopology have different topology, mask and
component contracts. Exercise the real edit/commit path when integration matters;
check preview isolation/agreement and atomic rejection where affected.

Choose relevant small fixtures: closed/open input, high-valence fans, boundaries,
nearby sheets, nonuniform attributes, masked/hidden regions, symmetry and scale.
Require actual successful changes; validity after a no-op is insufficient.
Check failed/cancelled edits preserve project/history/dirty state. Verify exact
Undo/Redo and save/reopen when those contracts are affected.

Use independent oracles for actual triangle/link incidence, connected fans, quad
ownership, finite positions, positive area, winding and channel transport.
Nonuniform signatures reveal transport defects hidden by constant fields.
Reuse existing shared test support. Manifold checks do not certify absence of
intersections; sampled distances do not prove continuous surface-error bounds.

Retain complete initial projects and explicit steps for sequence failures, then
replay/reduce the same failure. Keep campaigns bounded, respect memory/build
locks, and prefer focused checks. Record inputs, outcomes and limits. Visual
claims still require inspected rendered evidence.

Keep this review proportionate under AGENTS.md and docs/qa-workflow.md. Reuse
existing focused results and captures; one independent reviewer may cover all
applicable skills. Do not launch a separate test campaign just because this skill
was selected. Request only the smallest missing check for a specific acceptance
gap or confirmed risk, and coordinate builds with the implementer. Optional stress
or device campaigns are disclosed limits, not routine completion gates.
