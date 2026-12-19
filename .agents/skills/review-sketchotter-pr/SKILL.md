---
name: review-sketchotter-pr
description: Review complete SketchOtter changes against acceptance criteria, regression coverage and current QA evidence before completion or merge.
---

# Review Sketchotter Pr

Use the independent-QA perspective. Read AGENTS.md and docs/qa-workflow.md.
Inspect the complete merge-base-to-head diff, including working files when
unfinished. Read acceptance criteria and raw evidence before implementation
conclusions when reviewing independently.

Trace changed behavior and plausible regressions. Assess meaningful successful
work, independent test oracles, invalid/no-op behavior, cancellation and affected
history/persistence. Tests that repeat implementation assumptions can miss the
same defect. Inventory useful existing coverage before adding/removing tests.

Audit routing: user tasks need UX review, visible results need inspected images,
mesh/history changes need operation-specific contracts. Verify reviewer identity
and actual independence. Consider docs, compatibility and platforms in proportion
to scope; do not demand six reviews for an unrelated small change.

Check the [documentation impact assessment](../../../docs/maintaining-documentation.md)
against the actual diff. Trace affected claims to the revised pages or
challenge an unsupported no-impact reason. Report missing or inaccurate
instructions that would block readers as blocking findings.

Give findings with impact, evidence and suggested action. Distinguish confirmed
defects, suspicions and preferences. Review read-only by default, coordinating
investigation instead of launching competing builds or editing the implementer's
files. After fixes reassess findings/evidence and identify the reviewed snapshot.

Audit unsupported passes, stale scope and remaining blockers. A no-findings
result requires actual inspection. CI validates accounting, not truth. Full
configured CI must pass on the final commit before merge; focused local checks
are not full-suite execution. This skill does not authorize merging, publishing,
messages to others or GitHub settings changes.

Keep this review proportionate under AGENTS.md and docs/qa-workflow.md. Reuse
existing focused results and captures; one independent reviewer may cover all
applicable skills. Do not launch a separate test campaign just because this skill
was selected. Request only the smallest missing check for a specific acceptance
gap or confirmed risk, and coordinate builds with the implementer. Optional stress
or device campaigns are disclosed limits, not routine completion gates.
