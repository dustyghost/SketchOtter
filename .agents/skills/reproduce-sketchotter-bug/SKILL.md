---
name: reproduce-sketchotter-bug
description: Isolate reported SketchOtter defects using saved inputs, exact actions and the smallest meaningful regression check.
---

# Reproduce Sketchotter Bug

Use the geometry-investigator perspective. Read AGENTS.md and docs/qa-workflow.md.
Update the change's reproduction review and findings.

Preserve the original diagnostic project; work on a disposable copy. Retain its
camera/settings where relevant. Establish the affected revision, exact input and
steps, expected result and observed failure. Separate reproduction from a
suspected explanation. Never commit private artwork or diagnostic bundles.

Find the earliest meaningful divergence. Prefer the saved failing input over a
convenient primitive. Reduce only while retaining the same failure contract.
For sequence failures, use the replay/reducer in docs/testing.md instead of
regenerating a potentially different fixture.

Choose a focused test or controlled comparison before building. Follow host
memory checks, shared build locking and compiler limits; let CI run broad suites.
A test-name filter alone may not reduce compilation memory. Inspect visible
failures visually, even when numerical checks pass.

After fixing, replay the original failure and a relevant nearby case. Record
commands, inputs, revision, before/after observations and artifact locations.
If reproduction is unavailable, record the limitation; do not claim confirmed
root cause. Do not weaken assertions or raise budgets just to obtain a pass.

Keep this review proportionate under AGENTS.md and docs/qa-workflow.md. Reuse
existing focused results and captures; one independent reviewer may cover all
applicable skills. Do not launch a separate test campaign just because this skill
was selected. Request only the smallest missing check for a specific acceptance
gap or confirmed risk, and coordinate builds with the implementer. Optional stress
or device campaigns are disclosed limits, not routine completion gates.
