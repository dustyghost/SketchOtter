---
name: sketchotter-docs-cleanup
description: Audit or remove obsolete SketchOtter documentation, duplicate pages, stale plans, broken links and unused screenshots or assets.
---

# Retire obsolete documentation

Follow the [shared workflow and removal rules](../../../docs/maintaining-documentation.md).

1. Compare tracked pages and images with navigation, screenshot inventories
   and references. Search for filenames, stems, heading fragments and old
   names with git grep. Inspect pending edits, generated paths, glob patterns,
   build scripts, packaging and embedded resources before declaring an orphan.
2. Classify each candidate as keep, consolidate, retire or investigate.
   Record the evidence and destination for unique details. A standalone
   reference or a screenshot loaded by convention may have no Markdown links.
3. Compare old plans with implementation and current scope. Remove completed
   plans from active instructions while retaining useful rationale and links
   to historical records. Preserve distinct explanations for different readers.
4. In review mode, return the proposed changes and uncertain cases. In update
   mode, move useful content and fix references before deleting confirmed
   deadwood. Limit deletions to documentation and its dedicated assets.
5. Check the diff for lost content, follow replacement links and search
   for every retired path and anchor. List what was removed, what replaced
   it and what was deliberately retained.
