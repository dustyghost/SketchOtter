---
name: sketchotter-docs-verify
description: Fact-check SketchOtter documentation against behaviour, screenshots, code, tests and commands. Use for verification after edits or to correct unsupported claims.
---

# Verify claims from evidence

Follow the [shared workflow](../../../docs/maintaining-documentation.md).
Start with the target revision and reader instructions before consulting
the author's conclusions. An independent reviewer stays read-only and
returns findings to the author, who makes any requested updates.

1. List the claims that affect a reader's next action. Prioritise data
   loss, compatibility, prerequisites and likely blockers. Include missing
   limitations and conditions under which a control is disabled.
2. Try the documented task on disposable data where possible. Compare menus,
   shortcuts, defaults and outcomes with the UI, bindings, handlers and
   focused tests. Check platform and customised settings before concluding
   a default is wrong. Inspect screenshots beside current rendered evidence
   for labels, state, framing and result.
3. Check contributor commands, paths, options and examples against manifests,
   toolchains and CI. Run the smallest safe relevant example where feasible.
   Keep source inspection, executed tests and hands-on observations distinct.
4. For each disputed claim, report location, expected and observed behaviour,
   evidence and verdict (confirmed, contradicted or unverified). State what
   would resolve a gap. Source alone cannot confirm screenshot fidelity,
   physical device behaviour or a successful interactive walkthrough.
5. In standalone update mode, fix supported discrepancies and repeat the
   affected checks. Record the reviewed revision and reviewer. Explicitly
   label self-review and any checks still needing a separate reviewer.
