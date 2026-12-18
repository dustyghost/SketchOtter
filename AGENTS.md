# Working agreements

- Run all GitHub CLI (`gh`) commands with escalated permissions as the logged-in user; do not run `gh` as the sandbox identity.

## Codex QA workflow

- For implementation work, follow [the QA workflow](docs/qa-workflow.md). Maintain one change-specific record in `docs/qa/records/`; select applicable reviews before implementation and update evidence and findings as work progresses. Ordinary advice and read-only investigation do not require records.
- Load the applicable repo skills from `.agents/skills/`. If automatic discovery is unavailable, read their `SKILL.md` files directly. Do not assume a skill was executed because it is installed.
- Substantial UI/interaction and geometry changes require an independent QA agent review when delegation is available. This rule authorizes that scoped delegation. Give reviewers acceptance criteria, the diff and raw evidence before implementation conclusions. Reviewers must not launch competing heavy builds. If delegation is unavailable, record the limitation; self-review is not independent review.
- Do not claim QA complete with blocked/pending applicable reviews, unresolved blocking findings, stale evidence, or failing required CI. Keep incomplete work reviewable and report the remaining checks without repeatedly asking for permission to continue authorized work.
- Refresh the record fingerprint only after reassessing affected evidence; it is not an automatic way to dismiss stale reviews. Final responses summarize actual checks, findings and limitations and link the record. Stories remain In progress until acceptance and merge.

## Documentation impact

- For every implementation change, assess documentation impact during planning and again against the final diff. Follow [Documentation maintenance](docs/maintaining-documentation.md). Use the relevant skills for affected topics and update the docs in the same change.
- Record the affected pages, checks and unresolved gaps in the existing PR review evidence, or give a concrete reason why no docs need changing. Keep required corrections open until verified. Documentation-only work uses the same record and does not trigger a second assessment.

## Proportionate local QA

- Start with the smallest meaningful regression check. Default to one focused local test pass and, for changed controls or appearance, one rendered interaction check. Use existing coverage before adding tests or test infrastructure.
- For substantial changes, use one independent reviewer for all applicable QA perspectives. Skill selection does not imply a separate agent or test campaign for each skill. Reviewers reuse supplied raw evidence and inspect it; coordinate any missing check with the implementer rather than duplicating builds.
- Repeat only checks affected by a relevant fix, an actual failure, or a specific unresolved risk. State that reason before broadening local QA. Dense stress tests, exhaustive fixtures, repeated captures and performance campaigns are optional unless needed for the reported problem.
- Push after focused validation and independent review; let CI run the full suite, formatting, lint and configured GPU/platform checks. Fix actual CI failures with the smallest useful local check. Do not wait for optional local campaigns before making work reviewable.
- Build a release locally when needed for requested user testing or a specific release-only investigation. Complete local QA/builds before opening the app for the user; do not run them alongside their app. Keep memory and shared-lock limits in force.

## Keep iteration fast

- Isolate a reported failure with the smallest useful reproduction before starting expensive builds or broad checks.
- During iteration, run only the focused tests relevant to the code or behavior being changed. Use lightweight visual checks when appearance matters; geometry checks alone do not establish that a visual artifact is fixed.
- Avoid overlapping Cargo builds or tests that compete for the same build lock.
- Let PR CI run the full test suite, formatting, lint, and configured GPU regression checks. Do not duplicate the full checks locally before opening or updating a PR; fix CI failures and require CI to pass on the final commit before merging.
- Leave release builds to the release workflow by default. Run broader checks or a release build locally only when explicitly requested or needed to investigate a specific failure or validate behavior that focused checks and CI do not cover.
- Keep progress updates brief and informative: state what was learned and what the next check will resolve.
- When retopology work stalls, consult primary research and the pinned original QuadriFlow code without waiting for another user prompt. Prefer controlled comparisons on the same saved input before increasing solver budgets or changing the model.

## Next work batch: trim redundant CI screenshot work

- Agreed on 24 October 2026: handle this cleanup in the next work batch; leave PR #55's test suite unchanged for now.
- Review moving `clay_buildup_offscreen_preview` and `detail_groove_offscreen_preview` out of routine PR CI into manual visual review. They render images and validate geometry but do not automatically compare visual correctness. Preserve useful capture tools and verify remaining coverage before removing CI invocations.
- Extract the Inflate screenshot sequence from `mesh_refinement_offscreen_review` into a manual capture test; retain the focused Inflate geometry regression.
- Keep core GPU checks for pixels, depth and clipping, and interactive checks that click controls. The mesh-refinement interaction test caught an inaccessible Apply button.
- Keep the distinct relaxation regressions for groove preservation, Inflate cleanup, redistribution beyond the original neighbourhood, and boundaries/masks/nearby sheets.
- Export-review tools and the load profiler are already excluded from routine CI; deleting them would not reduce CI runtime.

## Story tracking

- Add every new issue/story in `dustyghost/SketchOtter` to [SketchOtter Development](https://github.com/users/dustyghost/projects/6) as part of creating it. Do not leave project membership as a later cleanup step.
- Set new work to **Backlog** unless another status is already justified; move every story in an agreed implementation batch to **In progress** when work starts.
- Verify project membership and status through GitHub after creation or an update. If automatic addition fails or is unavailable, add the issue explicitly before reporting it as tracked.
- Keep stories **In progress** while their PR awaits review or merge; mark them **Done** only after acceptance and merge.
