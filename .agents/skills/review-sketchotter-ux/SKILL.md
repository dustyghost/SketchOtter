---
name: review-sketchotter-ux
description: Review SketchOtter user tasks for discoverability, feedback, accessibility, consistency and recovery after interaction changes.
---

# Review Sketchotter Ux

Use the working-artist perspective. Read AGENTS.md, docs/qa-workflow.md and
docs/ui-design.md. Update the ux review and findings.

Start with the user's task and acceptance criteria. Attempt the task before
reading implementation explanations where possible. Use the changed revision
and disposable scenes. Verify control names and setup; do not invent behavior.

Assess discovery, labels, defaults, selection and preview feedback, task
completion, and recovery. Choose relevant checks for reachable Apply/Cancel
controls, keyboard paths/focus, readability, small-window layout, disabled-state
explanations, progress/errors and consistency with neighboring tools.

Actual interaction or a control-clicking harness establishes behavior within its
scope. Still images support layout/readability claims only. Source inspection
can reveal suspected defects but does not prove usability. Pen, screen-reader
and platform claims need matching device evidence. Required access unavailable
means blocked, with the remaining task recorded; unit tests do not replace it.

For each finding give the confusing step, user impact, observed evidence and a
specific improvement. Distinguish defects from preferences. Avoid unrelated
redesigns and exposing internal solver/build details to users. After fixes,
repeat affected tasks and recovery paths.

Keep this review proportionate under AGENTS.md and docs/qa-workflow.md. Reuse
existing focused results and captures; one independent reviewer may cover all
applicable skills. Do not launch a separate test campaign just because this skill
was selected. Request only the smallest missing check for a specific acceptance
gap or confirmed risk, and coordinate builds with the implementer. Optional stress
or device campaigns are disclosed limits, not routine completion gates.
