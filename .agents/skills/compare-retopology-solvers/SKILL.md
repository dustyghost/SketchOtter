---
name: compare-retopology-solvers
description: Compare SketchOtter retopology on identical saved inputs with pinned upstream references and bounded quality/performance measurements.
---

# Compare Retopology Solvers

Use the geometry-investigator perspective. Read AGENTS.md, docs/qa-workflow.md,
docs/testing.md and current native integration validation notes. Historical
guided-retopology results can describe replaced backends; verify commands.

Pin input, camera, settings, solver revision, toolchain/profile and machine
conditions. Compare baseline and candidate on identical input. Separate solver
time from preparation, rendering and I/O; identify small individual measurements.
Use existing capture/profiling tools where suitable.

Measure real quads, topology/fans, shape/silhouette, guide alignment, density
response, attribute transport, cancellation and preview isolation where relevant.
Report target/count differences, unsupported input and measurement limitations.
Inspect visual evidence; sampled error is not a continuous surface bound.

When progress stalls, consult primary research and pinned original QuadriFlow
code without waiting for another prompt. Discover the actual revision/location
from the repo; do not silently substitute latest upstream. Open primary sources
for external claims and record provenance. Inspect actual licenses before code
reuse; this skill does not authorize vendoring/dependency changes.

Find the first meaningful divergence using controlled experiments before raising
budgets or changing the model. Follow shared memory/build limits and bound
retries. Record reproducible commands/results and unproven claims. Update solver
review/findings and route mesh, UX and visual claims to their matching reviews.
