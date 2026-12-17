# Independent review

Reviewer: `/root/texture_batch_review`, independent of implementation. Reviewed the complete working diff on `1dd0388f78d64b94c34b1bf6bddcfea8c6a3bc14`, including new opacity renderer, schema/history/export, controls, tests and documentation. Existing combined review scope retained after reassessment.

Verdict: PR, mesh/history, usability and visual review pass; no confirmed blocker remains. Reviewer read the four CPU results, the actual Vulkan pixel campaign and fresh UI-only pass, and actually inspected all six final 900/1280 Cutout, Transparent and open emission-picker captures. Checker is concealed by Cutout and revealed by Transparent; model/brush distinction, fractional colour, strength and sampling labels are readable.

The rendered review found cramped emission strength and misleading Sample metallic labels; these were fixed and fresh UI evidence reassessed. No duplicate GPU campaign was required after UI-only fixes.

Limits: overlap colour is approximate; existing LDR display policy remains; no refraction. Native importer execution is unperformed. Final-head CI and user acceptance remain required before merge.

Follow-up: reviewer inspected the production ownership field rename to `_color` and matching test readback accessor. Allocation, lifetime and rendering are unchanged; existing pixel/UI evidence remains valid. Compile/lint must confirm the warning is cleared; no repeated rendered campaign is needed.

Final shader reassessment: reviewer read the actual existing backface pass (7.42s) and opacity pixel campaign pass (6.75s), both without a guard stop, after preserving legacy surface alpha. No remaining blocker. The prior controls/layout review is unaffected; final-head CI remains required.
