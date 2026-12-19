<a id="review-the-alpha-1-documentation"></a>
<a id="choose-the-right-release-instructions"></a>

# Review documentation and release packages

[Development](development.md) · [Documentation home](../README.md#documentation)

Use this checklist for each release candidate. It originated with the
[Alpha 1 review](readability-audit-alpha-1.md). Check the instructions at the
candidate commit before running any workflow.

- Follow [Releasing SketchOtter](../.github/RELEASING.md) for the **Native packages** workflow. Release builds produce a draft for review. PR builds produce test artifacts.
- Check [release readiness](open-source-readiness.md) and [licence verification](research/license-verification.md) for platform limits and unresolved questions.

## Review the first-time user journey

1. Start from the README with a fresh checkout or an unpacked candidate archive. Follow its installation and first-sculpt links without relying on development knowledge.
2. Check that the instructions distinguish available downloads from proposed packages. Confirm the stated OS, architecture and runtime requirements against the exact candidate.
3. Complete the first sculpt, save it, close the app and reopen the project. Check that screenshots and exact control names match what you see.
4. Follow the links for sculpting, remeshing and recovery. Confirm that destructive-operation warnings and geometry limits remain visible beside the affected steps.
5. Record the candidate commit, package filename, OS, GPU/input device, result and any confusing instruction in the review PR or issue.

The review should leave a reproducible account of the beginner journey and a short list of remaining corrections. A package that builds successfully still needs real desktop, GPU and input testing.

## Review candidate packages and notices

Use the release procedure belonging to the accepted release commit. Review the draft assets before any separate publication decision.

1. Require the final CI and native packaging jobs to pass on the candidate commit.
2. Download each candidate archive and verify its checksum. Compare its contents with the release asset table and check the recorded build identity.
3. Check that packaged documentation, offline notices and corresponding source are present and match the candidate. Follow the source rebuild instructions and record the result.
4. Run the notice verification required by the accepted workflow. Read the recorded distribution decisions as well as the pass/fail result.
5. Check that the release notes state the tested platforms, known limitations and development status. Remove unresolved checklist placeholders only after recording their outcomes.

A successful notice-hash check alone is not legal clearance. Preserve third-party notices, provenance and recorded uncertainty; refer legal questions to the maintainer rather than rewriting them as resolved. See [licensing and ownership](../COPYRIGHT.md) for the project terms.

## Record the decisions still needing human review

| Review | Evidence or decision to record |
| --- | --- |
| Real platforms and input | Launch, rendering, save/overwrite/recovery, pen pressure, non-ASCII paths and external-editor discovery on the claimed platforms |
| Clean-machine requirements | Required runtime libraries and drivers; include Windows Visual C++ runtime and Linux glibc requirements from the accepted readiness document |
| Download trust | Windows signing and macOS Developer ID/notarisation decisions; check actual OS prompts without asking users to disable security globally |
| Security preparation | Private vulnerability reporting, repository security controls, dependency-advisory scanning and a response process |
| Attribution and source | Required notices, corresponding-source availability and any updated authoritative evidence affecting recorded decisions |
| Final public review | History, artwork, author details, support expectations and release-note accuracy |

Keep unresolved items in the release review record. Publication and repository visibility require their own maintainer decisions after the review; neither is a documentation-editing step.
