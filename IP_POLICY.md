# Intellectual property and AI-assisted contributions

This policy explains what contributors should record and review before
submitting code, assets, documentation or other material to SketchOtter. It
supports the rights and licensing statements in [COPYRIGHT.md](COPYRIGHT.md)
and [LICENSE](LICENSE) and applies to every pull request.

This is contributor guidance, not legal advice or a complete clearance. It does
not change the rights granted by GPLv3, third-party licences, or an author's
copyright. Maintainers may ask for more evidence or decline material whose
rights cannot be established.

## Original and third-party material

You may contribute work you created or have permission to submit. Original
contributions remain your copyright and are licensed to the project under
`GPL-3.0-only`.

Third-party material keeps its own copyright and licence. This includes copied
or adapted code, tests, shaders, algorithms, documentation, data, textures,
models, fonts, brushes, logos, sounds and other assets.

For copied or adapted material, record all of the following where known:

- the origin: project or author, source URL, and file or asset identifier;
- the exact version: commit, tag, release or other immutable identifier;
- the licence or written permission, using an SPDX identifier when available;
- the required copyright, attribution and licence notice, preserved verbatim;
- what changed and how the material is combined with SketchOtter; and
- what remains unknown or unverified.

If an exact version or licence cannot be established, say so explicitly. Do
not fill the gap with a likely guess. Add the material only when the available
permission supports distribution as part of SketchOtter under
`GPL-3.0-only` and with the applicable notices. Compatibility and permission
questions are for maintainer review; use the exception process below when they
remain unresolved.

Follow [Third-party notices](legal/README.md) when changing dependencies or
bundled material, but do not assume that an automated inventory is proof of
provenance. Do not remove or rewrite existing notices. For new external assets,
include the provenance details in the pull request and any notice or ledger the
repository already requires for that kind of material.

## Ideas, algorithms and protected expression

Copyright does not cover abstract ideas, mathematical facts, standard
interfaces or general techniques merely because someone described or used
them. Implementing a published technique independently is different from
copying or adapting a particular implementation, its comments, its data or its
expressive structure.

Cite papers, specifications or research when they informed an implementation.
If an implementation is ported or adapted from another project's code, record
it as third-party code with the source, version, licence and attribution
described above. Do not describe work as independent merely because it was
retyped, translated, translated by a tool or structurally rewritten.

Do not assert that material is infringing or cleared without evidence. Describe
the source and permission you actually found, and leave uncertain questions
for maintainer review.

## Confidential, leaked and unlicensed material

Do not knowingly contribute confidential, leaked, proprietary or otherwise
unlicensed material. Examples include employer or client code, private artwork,
private diagnostic bundles, credentials, internal documents and assets whose
terms prohibit redistribution. Follow [SECURITY.md](SECURITY.md) for
vulnerabilities and keep sensitive reports private.

Do not ask an AI, coding assistant or other automation tool to reproduce,
reconstruct, deobfuscate, closely paraphrase or disguise restricted material,
or to strip attribution and notice text. Do not send confidential material to
an external tool without permission. If generated output appears to reproduce
recognizable third-party code, expressive assets or restricted text, stop and
investigate its source before submitting it.

## AI-assisted work

Substantive AI or automation assistance must be disclosed in the pull request.
Describe the tools and model when known, the kind of help provided (for
example, drafting code or policy text, generating an asset, researching
sources or preparing tests), and anything that remains unverified. If any of
those details are unknown, say that. A disclosure does not by itself establish
copyright or provenance.

The person submitting the work remains responsible for it. Before a pull
request is marked ready for review or merge, a human contributor must review
substantive AI-generated or AI-edited material and confirm that:

- the claimed source, licence and attribution are supported by evidence;
- generated code, wording and assets were checked for recognizable copying;
- required notices and existing legal records are preserved;
- tests and technical claims were checked as described in the QA record; and
- uncertainty is stated rather than converted into an unverified assurance.

Record who performed that human review and what they checked in the pull
request. If the review has not happened, keep the pull request in draft and
say what is still needed. Do not label an automated self-check as independent
human review.

## Review checklist

Complete this checklist in the pull request. Mark an item as not applicable
with a short reason when it does not apply.

- [ ] I have the right to submit this work, or the relevant source, exact
  version, licence or permission, attribution and modifications are recorded.
- [ ] I preserved existing notices and updated any required dependency,
  third-party or asset-provenance records.
- [ ] The contribution does not knowingly include confidential, leaked,
  proprietary or unlicensed material, and no prompt or automation was used to
  reproduce such material.
- [ ] I disclosed substantive AI or automation assistance, including unknowns.
- [ ] A named human contributor reviewed substantive AI-generated or AI-edited
  material and recorded what remains unverified.
- [ ] Any exception is recorded under the process below before merge.

## Request an exception

Stop before posting restricted material or opening a public pull request if
this policy appears to prevent a useful contribution. Never place confidential
or leaked material in an issue, pull request, commit or public discussion.
Ask a maintainer for a private route when confidentiality is necessary.

Send the maintainer a written request that identifies:

- the proposed material and the files or assets affected;
- its origin, exact version, rightsholder and claimed licence or permission;
- the required attribution, redistribution terms or restrictions;
- why the exception is needed rather than using original or clearly licensed
  material;
- what has been verified, by whom, and what remains uncertain; and
- any sensitive facts that must stay private.

Maintainers review the request against the project's GPLv3 distribution and
notice obligations. A maintainer must approve an exception in writing before
the material is merged. For material entered into the public repository, the
decision is recorded as a new file under `legal/ip-exceptions/`; it identifies
the date, scope, decision, conditions and public supporting evidence. Keep
confidential details in an appropriate private maintainer record and refer to
them without publishing them.

Record a new decision rather than rewriting historical entries in
[review decisions](legal/review-decisions.json) or other legal records. An
exception is limited to its stated scope, does not grant rights the project
does not hold, and does not replace legal advice when the risk is material.
