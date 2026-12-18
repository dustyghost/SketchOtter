---
name: sketchotter-docs
description: Review or update SketchOtter documentation across guides, feature coverage and coding docs. Use for whole-project audits, documentation cleanup or a change that spans audiences.
---

# Maintain SketchOtter documentation

Read [the shared workflow](../../../docs/maintaining-documentation.md) and follow
it once for the whole request. Keep the same mode and scope throughout.

1. Inventory the requested pages or changes. For a full pass, start with the
   README and CONTRIBUTING links, then compare them with tracked Markdown,
   crate READMEs and public Rust docs. Include unlinked material in the inventory.
2. Read and apply the relevant instructions directly. Use all three by default.
   - [Features](../sketchotter-features/SKILL.md) establishes what ships and where coverage is missing.
   - [Guides](../sketchotter-guides/SKILL.md) checks whether an artist can complete each task.
   - [Coding docs](../sketchotter-coding-docs/SKILL.md) checks how contributors build, change and test it.
3. Reconcile shared facts before editing. For example, if an export option
   changed, trace its availability once, then check the README summary, artist
   steps and contributor references against that evidence.
4. Apply the [editor](../sketchotter-docs-editor/SKILL.md) to the prose
   and [cleanup](../sketchotter-docs-cleanup/SKILL.md) to obsolete material.
   Cover both across the inventory for a full audit.
5. Finish with [verification](../sketchotter-docs-verify/SKILL.md). For a
   comprehensive update, use a separate read-only reviewer when available
   and authorised. Supply the scope, final diff and raw evidence. Resolve
   findings and recheck affected claims. Otherwise run a separate pass
   yourself and disclose the lack of independent review.
6. Combine overlapping findings, edits and checks into one report. For large
   reviews, work by topic and track what remains. Never imply that a sample
   covers the whole repository.
