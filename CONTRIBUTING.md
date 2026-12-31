# Contributing

Read [Intellectual property and AI-assisted contributions](IP_POLICY.md) before
opening a pull request. It explains provenance records, AI disclosure, human
review and the written exception process.

Start with the [engineering guide](docs/engineering.md) for a worked edit and the relevant tests. Read [Development](docs/development.md) and [Architecture](docs/architecture.md)
before changing code. Discuss substantial changes in an issue first, keep PRs
focused, and update the relevant guide when behaviour changes. Run focused
checks locally; the PR workflow runs the complete configured checks.

For help reviewing or updating guides, feature coverage and coding docs, see
[Documentation maintenance](docs/maintaining-documentation.md).

Submit only work you have the right to contribute under GPL-3.0-only. Your
original contributions use the project's licence; you retain your copyright.
Identify copied or adapted code, assets and their sources and preserve all
required notices. Do not contribute proprietary code, brush packs, models,
fonts, logos, credentials or private diagnostic bundles without the necessary
rights. Tool-generated material needs the same review. Disclose substantive
AI assistance and identify the human contributor who reviewed it before the
pull request is marked ready.

Every PR needs one [QA record](docs/qa-workflow.md). Start it before making
changes, then check it against your final diff.

When dependencies change, [regenerate the third-party notices](legal/README.md) and review the
licence diff. Include source, version, licence and attribution for new assets.
Do not claim support for a platform without recording its build and runtime
validation. Report bugs with the version, OS, GPU and minimal reproduction;
keep diagnostic bundles private. For vulnerabilities, follow the
[security policy](SECURITY.md).

Be respectful, constructive and welcoming. Disagreement should focus on the
work, and harassment is not acceptable.
