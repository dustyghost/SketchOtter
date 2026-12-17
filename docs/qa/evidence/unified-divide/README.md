# Unified Divide QA — issue #264

Base: `c825a2eb46f85ea6e4e0b47f59041bbfd3f7b4f2`. Evidence belongs to the accompanying change, whose QA record fingerprints the complete diff.

14 focused CPU contracts passed; see [raw output](cpu.txt) and [command](cpu-command.json). These cover effective hidden-face policy, legacy action and Ctrl+D routing, exact history, mixed smooth/linear levels, repeated navigation, independent rounding expectations and nonuniform attribute transport, frozen crease operators, triangle topology, invalid/disconnected fans, cancellation, masked transforms, save/reopen, trimming/modes and both paint-conversion directions.

The [rendered interaction](controls.txt) passed at 1280×900 and 900×700 with Vulkan llvmpipe. At compact size the harness clicks Panels → Right sidebar before the same task. It clicks Smooth without geometry/history change, Divide to add a rounded editable level, Lower to restore the original cage, Higher to restore the exact fine mesh, then turns Smooth off and divides linearly. Every image was inspected by the implementing agent: visible single Divide, readable Smooth/amount, rounded committed silhouette, original coarse cage and finer linear wireframe. The compact route is reachable. Captures use the same disposable cube and camera; panel width settles between frames.

Initial capture attempts incorrectly assumed sidebars were already visible below 960 pixels. They exposed a harness setup error, not a product layout defect; the corrected run uses actual compact controls. Independent review also found that Smoothness 0 was incorrectly blocked on hidden faces. Policy now follows effective smoothing, with a passing real-dispatch regression.

Limits: local focused harness, not the complete suite; no native pen/screen-reader or platform campaign, no level-4 performance claim. The optional dense stress test was not run. Full default Rust tests, lint, GPU regressions and platform packaging are delegated to resulting-head CI. See the QA record for the independent review disposition.

Follow-up after review: added proportional local QA rules to AGENTS.md and refreshed the manifest input hash through the notice generator. The reviewed dependency report reproduces identical 303 notice records and HTML; Cargo.lock and dependency declarations are unchanged. `python3 scripts/check-notices.py` passes. These instruction/notice changes require no repeated geometry or rendered tests. The local workspace QA workflow and five skill files also carry the proportional-review rule; their existing uncommitted workflow setup is preserved separately.

Windows CI found the manual UI capture referenced Linux-only UiCapture. The test now has the matching target_os=linux guard. All 14 CPU tests remain cross-platform; production source and Linux capture behavior are unchanged. No local rebuild while the user's release app is open; Windows CI validates the platform fix.
