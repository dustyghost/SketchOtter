---
name: sketchotter-features
description: Audit or update SketchOtter feature coverage, defaults, limitations and availability. Use for missing features, stale claims or documentation drift after a code change.
---

# Check what SketchOtter actually offers

Follow [the shared workflow](../../../docs/maintaining-documentation.md).

1. For the requested scope, list user-visible commands, tools, settings,
   shortcuts and file formats from the UI and command handlers. For a diff,
   include renamed and removed controls and their previous search terms.
2. Trace each entry from the visible label through availability rules
   (including src/app/policy.rs where relevant) to the implementation and
   focused tests. Check defaults, required selection, platform restrictions,
   preview versus apply, undo and what survives save or export when relevant.
   An internal algorithm alone does not establish that users can invoke it.
3. Compare in both directions. Map each capability to a reachable explanation
   in README.md or docs/guide/, then test each documented claim against the
   current implementation. Keep a compact working table of feature, evidence,
   page and gap. Flag contradictions with developer docs.
4. Separate shipped behaviour from roadmap proposals, experiments and past
   releases. In update mode, put missing instructions in the closest task
   guide, link to it from the appropriate index and retire superseded claims.
   Keep the README concise. Avoid a second catalogue that can drift.
5. Recheck the table for unexplained gaps and search for obsolete labels.
   Report any capabilities whose availability still needs runtime evidence.
