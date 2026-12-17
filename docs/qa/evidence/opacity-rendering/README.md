# Emission and gradual opacity review

PR #267, stories #268 and #269. Synthetic geometry only; no private artwork.

`focused-final.txt/json`: four focused CPU checks pass (mode/history/project compatibility, per-model face ownership and muted vertex opacity, bounded targets, export intent/USD threshold). `rendered-final.txt/json`: the Vulkan pixel campaign and actual control interactions pass. Pixel oracles use independent linear-colour expectations, not only implementation output comparisons.

The UI pass found cramped strength controls and misleading sampling labels. After UI-only fixes, `ui-final.txt/json` passes at 1280×900 and 900×700. The fresh six UI captures use a checker backdrop to demonstrate the mode difference and show the actual open emission picker with fractional colour. Root inspected all six. The four small pixel captures belong to the unchanged renderer campaign.

No broad local suite or physical GPU/pen campaign. Weighted blended overlap colour is approximate; no refraction or new HDR tone mapper. Native importer/render parity is unexecuted; export metadata and USD threshold have focused checks, and the Python exporters received syntax/source review. Full final-head CI is required before merge.

The first optimized release compile exposed a production dead-code warning: the resolved texture owner was read directly only by test capture. Its field was renamed `_color` (and the test accessor updated), retaining ownership/lifetime without a warning suppression or behavior change. The outdated build was stopped before launch. Existing rendered evidence remains applicable to the field rename.

Final CI found a real legacy faint-backface regression: the new ordinary/wire entry points overwrote viewer alpha with one. `ci-backface-failure.txt` preserves that failure. Returning the original surface alpha restores Cutout ghosts while partial Transparent surfaces still use OIT. The unchanged existing regression passes (`backface-fixed.txt/json`), as does the affected opacity pixel campaign (`opacity-backface-fixed.txt/json`). The small pixel captures were refreshed. Final compile has no warnings; previous layout/picker evidence is unaffected.
