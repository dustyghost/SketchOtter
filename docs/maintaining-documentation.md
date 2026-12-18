# Review and update SketchOtter documentation

In Codex, open the SketchOtter checkout and use one of these prompts.
Replace the topic with a page, feature, PR or branch comparison to narrow the work.

| Goal | Prompt |
| --- | --- |
| Find problems across the project | `$sketchotter-docs Review all documentation and prioritise the gaps.` |
| Fix a walkthrough | `$sketchotter-guides Update the recovery steps for a first-time user.` |
| Check feature coverage | `$sketchotter-features Review detail baking against the current implementation.` |
| Fix contributor instructions | `$sketchotter-coding-docs Update the local testing instructions and remove obsolete commands.` |

Every skill accepts **review** or **update**. For a combined cleanup, try
`$sketchotter-docs Update the docs for this branch and remove superseded advice.`
If discovery is unavailable, ask Codex to read the corresponding
[`.agents/skills/<name>/SKILL.md`](../.agents/skills/) and follow it.

## Shared workflow for all four skills

### Set the scope

Read [AGENTS.md](../AGENTS.md) and the [documentation style guide](documentation-style.md).
Identify the audience, topic and target revision. Use the current checkout
unless a different target is specified. For a PR, inspect its full diff
against the merge base, including removed names and affected links.

- **Review** is the default. Report findings and suggested fixes without editing files or creating a QA record.
- **Update** means review, make supported documentation fixes and verify them.
  Follow the [QA workflow](qa-workflow.md) from the start, with one record
  per change and the existing PR review skill. These documentation skills
  introduce no extra QA review IDs.

### Check the facts and the writing

Compare the reader's task with current code, tests and, where needed, observed
behaviour. Cite a path and symbol, test or observed result for disputed claims.
If sources conflict, describe the conflict and leave uncertain claims for
verification. Never present a planned feature as available.

Use the same name for the same thing across pages. Match interface labels
exactly. Define unfamiliar terms on first use, cut filler and lead with the
action or answer. Check that prerequisites, outcomes and important limits are
clear to the intended reader. Add missing information where readers need it.

### Remove deadwood in update mode

1. Search for old names, duplicate passages, abandoned instructions and links
   to the affected pages, headings and images. Check both tracked files and
   pending edits. Age or a missing inbound link alone does not prove obsolescence.
2. Keep the clearest current explanation. Move unique, still-useful details
   there and replace repetition with a link. Remove disproved instructions,
   stale placeholders and empty sections. Retire a page or asset only after
   checking its purpose and references, including scripts and packaging.
3. Preserve useful anchors and repair incoming links, navigation and image
   inventories in the same change. Keep historical QA evidence, research,
   legal notices and migration guidance intact. Flag ambiguous cases.

### Verify and report

Follow changed links from their entry pages. Check relative paths, case,
heading fragments, images and code examples. Search again for outdated terms.
Review the final diff for accidental deletions and unrelated edits.

Lead with anything that could cause data loss or stop a reader completing
a task. Give the location, reader impact, evidence and proposed or applied
fix for each finding. Summarise coverage, additions, removals, checks run
and remaining uncertainties. If nothing needs changing, say what you checked.
