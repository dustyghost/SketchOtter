# Ticket and branch reconciliation — 16 December 2026

Audited 141 repository issues, 108 PRs, project membership/status and 22 remote branches against main `87073ea36d60ac3ded305cf0f353cb6387e728a8`. This was a tracking/evidence review, not runtime or device QA. No builds, tests or app restarts were performed.

## Tickets

Updated current-delivery and remaining-acceptance sections on #13, #50, #70, #125, #134, #139, #148, #179, #228, #232, #234, #236, #238, #239 and #242. Rewrote umbrella #3 from its stale November snapshot to the current open-work list and delivery/dependency summary. Original acceptance requirements remain on implementation tickets. Each issue body was checked for concurrent changes before replacement and the API response was verified.

Added six missing project items: #79, #80, #81, #82 and #196 are closed and now Done; #232 is open and Backlog, with native dialogs recorded as shipped and its file-format/thumbnail/theme suggestions still undecided.

Corrected #125 and #228 from Next to In progress, and #148 from Ready to In progress. Their implementation or follow-up PRs are already underway. #139 stays Backlog because #245 is the shared API foundation, not the scripting editor/runtime. Broader stories remain In progress where their own full acceptance remains unrecorded. #69 was already closed/Done after the user merged #246; that acceptance was preserved.

Post-update GitHub verification: every repository issue belongs to SketchOtter Development; no closed issue has a non-Done status and no open issue is marked Done. Project contains144 items (including non-issue entries).

## Remote branch cleanup

Deleted the following unchanged merged-PR head refs:

| Branch | PR | Expected branch SHA | Merge commit verified on main |
| --- | --- | --- | --- |
| feat/234-tube-brush | #235 | 7f7bdc19d556a345de4e6d24050f16e6541694d8 | 50fd8bbfb8da680a3134ef2f14d1de5e564cb8bb |
| feat/236-tube-profiles-spiral-paths | #237 | 57cb0d07c849283d7f76ad388bb2d212f6cbb39e | 141199e9616ee676989219897a9c467d5a3bd800 |
| fix/tube-symmetry-guide-preview | #243 | 18b696a1c28d793ed5881d080b67554bbc8a33c1 | 24edb0ffe4a4e6b79c54390a2c0f1f2795a0f225 |

The original feature tips are not direct ancestors after squashing; deletion was based on the exact merged PR head, no post-merge branch changes, and verified merge-commit ancestry on main. #237's recorded base was the Tube branch, so its merge commit was explicitly checked on main too. Deletions used expected-SHA leases to reject a concurrent update. Dedicated local audit refs retain the original tips under `refs/codex/branch-audit/`; no local user branches or worktrees were removed.

Verified deletions through GitHub. Preserved main, release/0.1.0-alpha.7, all four open-PR heads and integration/textures-pr-dependencies (still #252's base). Also preserved the eight benchmark/artwork branches and four closed-but-unmerged PR branches: those are outside merged-PR cleanup and may contain distinct work. Nineteen remote branches remain.

Raw before/after inventories and mutation verification are retained at `/tmp/sketchotter-ticket-audit-*`, `/tmp/sketchotter-branch-audit*` and `/tmp/sketchotter-branch-cleanup-results.json`.
