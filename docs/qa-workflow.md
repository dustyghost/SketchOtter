# Codex QA workflow

Codex owns review selection, execution, evidence collection and follow-up for each
implementation change. The human receives a concise account of results and gaps.
Use one JSON record per PR in `docs/qa/records/`; keep the record with the code.
Do not make records for ordinary questions, advice or read-only investigations.

## Select reviews

Start with acceptance criteria and the smallest useful reproduction. Select from
these repo-local skills; every review has an explicit disposition in the record.

| Review ID / skill | Applies when |
| --- | --- |
| `reproduction` / `reproduce-sketchotter-bug` | Fixing a reported defect; preserve the input and exact failing steps |
| `ux` / `review-sketchotter-ux` | Changing controls, interaction, defaults, messages or task flow |
| `visual` / `review-sketchotter-visually` | Changing rendered appearance, layout or visible preview behavior |
| `pr` / `review-sketchotter-pr` | Every implementation change, including tooling and documentation |
| `mesh` / `verify-mesh-edit-contracts` | Changing geometry, mesh attributes, edit history or persistence |
| `solver` / `compare-retopology-solvers` | Changing retopology solver behavior or investigating solver quality/performance |

Judge actual behavior rather than filenames alone. Documentation/tooling changes
can mark unrelated reviews `not_applicable` with a reason. A small label fix does
not require six agents. Read only applicable skill instructions from
`.agents/skills/<skill>/SKILL.md`; these skills work without other global skills.

## Keep review proportionate

Default to one focused local pass, one rendered interaction check when relevant,
and one independent reviewer covering all applicable skills. Reuse raw evidence;
selecting several reviews does not require several agents or duplicate test runs.
Repeat only checks affected by a fix, an actual failure or a specific unresolved
risk. Identify that reason before broadening local QA. Optional dense stress,
exhaustive fixture and performance campaigns must not hold up a reviewable PR.
Let CI run full tests, formatting, lint, configured GPU checks and platform builds.
Record optional checks as deferred or not run; do not turn them into claimed passes
or mandatory gates. Keep required acceptance checks and actual failures visible.

## Execute and record

Run the commands from the repository root. Replace `short-change-name` with
a unique lowercase name using letters, digits and hyphens. Use the intended
PR base throughout. For example, use `origin/main` if you have fetched it
but your local `main` is behind.

1. Create a record before implementation:
   `python3 scripts/qa-record.py init short-change-name --base main`.
   Fill in the summary and acceptance criteria, choose applicable reviews and
   record pending work. Link an existing issue if there is one; story creation
   and GitHub Project membership follow `AGENTS.md`.
2. Implement and run focused technical checks. Follow host memory/locking rules
   and [testing guidance](testing.md); leave full Rust/GPU suites to PR CI.
3. Attempt real tasks for UX; inspect actual rendered evidence for visual review.
   A successful capture is not an inspection. Record manual, offscreen and
   physical-device evidence accurately. Missing UI access means `blocked` for
   checks that need it, not an invented pass. Keep private artwork local; use
   sanitized evidence and do not commit private bundles.
4. For substantial UI/interaction or geometry changes, delegate an independent
   review when available. Supply acceptance criteria, complete diff, relevant
   skills and raw evidence. Ask the reviewer to attempt the task before reading
   implementation conclusions. Reviewers investigate read-only by default and
   send concrete findings; the implementing agent resolves them. Serialize heavy
   commands across all agents. Record each reviewer and limitation. When an
   independent agent is unavailable, set independence `blocked`; report the gap.
5. Retest affected behavior after fixes. Each finding records impact, evidence,
   a suggested action, resolution and verification. Blocking findings must be
   resolved before QA completion. Nonblocking preferences can be `deferred` with
   a reason and a follow-up reference when tracked. Never silently downgrade a
   defect to a preference to finish the workflow.
6. After reassessing evidence against the final diff, run
   `python3 scripts/qa-record.py refresh docs/qa/records/short-change-name.json`.
   Add `--include path` for each new untracked file belonging to this change;
   tracked modifications are discovered automatically. The helper never scans
   unrelated untracked projects or artwork. Review its `files` list. If the base
   changed, supply `--base main` and reassess the new diff.
7. Run `python3 scripts/qa-record.py check --base main --record docs/qa/records/short-change-name.json`
   (repeat the same `--include` arguments until files are tracked). Summarize
   results and limitations in the final response and PR. Keep blocked work as a
   draft rather than claiming readiness. Required CI must pass on the final
   commit before merge; Project stories remain In progress until accepted/merged.

Record review states are `pending`, `passed`, `blocked`, or `not_applicable`.
Every disposition needs a reason; passed reviews also need reviewer identity and
nonempty evidence. Evidence entries state what was attempted, observed and where
the supporting artifact or command result can be found. Historical PR claims
are not checks performed during this run. Acceptance criteria and evidence can
be concise strings; do not pad the record with boilerplate.

Independence is `required`, `not_required`, or `blocked` while planning; set it to
`passed` with a reviewer and evidence after the required independent review.
`not_required` needs a reason explaining why the change is small or outside the
substantial UI/geometry triggers. Agent names describe real reviewers, not
personas simulated by the implementer. Use working-artist, geometry-investigator
and independent-QA perspectives in the corresponding skills.

## Automated tracking and limits

The lightweight **QA record** PR job checks that exactly one record was added or
updated for the change, every review is accounted for, blocking findings are
resolved, and the fingerprint matches the current diff. It uses the PR head
and merge base, not GitHub's synthetic merge commit. Renames, deletions and
executable modes are included. Record files are excluded from the fingerprint
to avoid a self-referential commit hash. Existing records remain historical;
update only the record for the current PR. A record-only follow-up still needs
one updated, complete record.

CI validates structure and freshness, not truth or usability quality. GitHub
branch protection must separately require **QA record** if hard merge enforcement
is wanted; adding the workflow does not change repository protection settings.
Never refresh a fingerprint without reviewing what changed. A pass means the
record is complete for the selected checks, not that every platform was tested.

For local progress, `check --allow-incomplete` validates a fresh record's structure
without treating pending/blocked work as ready. Strict CI never uses that flag.
The tooling uses only Python's standard library and Git; no Cargo build is needed.
