# Combined texture and sculpt workflow review

Consolidates former PRs #252, #261, #263 and #265 into #267 against main 87073ea36d60ac3ded305cf0f353cb6387e728a8. Original source commits are preserved; the production tree remains identical to 47941bfe8d70838a1e19902f7f49b9b3995bdc8e. Consolidation changes QA records and tracking only. The former drafts are superseded, not merged; their branches remain available.

One current change-scoped record lives at docs/qa/records/texture-sculpt-session.json. The five former records are retained byte-for-byte in historical-records, together with their original bases, fingerprints, reviewer identities, evidence and limitations. They are historical constituent reviews, not current combined fingerprints. Raw evidence remains in its original evidence directories.

- Texture workflow: 51 focused checks, actual control/visual tasks and a bounded native Blender export/reopen/render; full historical CI and all six packages passed at b5dae69.
- Clay: 23 focused checks and matched release CPU timings with 32 identical before/after outputs; historical full CI/packages passed at41de154. CPU medians exclude input/render/presentation.
- Paint conversion: 53 unique focused CPU checks plus bounded dense and real-control reviews; historical full CI/packages passed atc825a2e.
- Unified Divide: 14 focused CPU checks and actual control clicks at1280×900/900×700 with independent visual review. Optional dense stress deferred. Windows test-only capture guard and explicit snapshot-format expectation were corrected from actual CI failures; final overall CI remains required.
- Detail shading: 26 related CPU checks and final actual saved-model Vulkan comparison with unchanged geometry; independent PR/mesh/visual/reproduction review passed. This count includes related Divide/shading regressions and must not be added to the other counts as a unique total.

No new local campaign is needed merely because PRs are consolidated. One independent reviewer reassesses combined scope/evidence and final CI validates the entire main-to-head change. Historical green runs do not establish that the final combined head is green. All linked stories stay In progress pending acceptance and merge. Private model/screenshots stay local.
