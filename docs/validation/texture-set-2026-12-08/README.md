# Complete texture set in Blender · 8 December 2026

The ignored application test creates a flat 0–1 target, an analytic detailed ramp and a separate blocker above half of it. It uses **Bake Details → Export bake + texture set** for both normal conventions. Each export contains a linear EXR base-colour image, a 16 × 32 PNG16 ORM pack, and the full 64² normal, height/displacement, AO, validity and target/reference files. The R in the ORM fixture is a constant, not the AO map; the separately baked AO is independently checked. Both exports preserve the starting project and its undo history.

Run from the repository root with a new, not-yet-existent fixture path:

```sh
export SKETCHOTTER_TEXTURE_SET_REVIEW=/tmp/sketchotter-complete-bake-review
cargo test --locked --lib texture_set_blender_review_fixture -- --ignored --test-threads=1
blender --background --factory-startup --threads 1 --python-exit-code 1 \
  --python scripts/review-texture-set.py -- "$SKETCHOTTER_TEXTURE_SET_REVIEW"
```

Blender 5.3, Cycles CPU, 64² normal/lighting diagnostics. Denoising is disabled so the shader outputs can be compared directly instead of being altered by denoising.

| Check | Result |
| --- | --- |
| OpenGL +Y and DirectX −Y normal maps | Correct after applying the documented Y convention; worst rendered component error vs analytic normal: 0.000023. |
| Model-unit displacement | Float EXR error below 0.000000036; integer PNG with midlevel .3 and scale 2 error below 0.000015. Evaluated from Blender-loaded map samples and the manifest equation. |
| AO, imported as Non-Color | Visibility 0.1875 under the blocker and 1.0 in open space. The controlled shader applies AO only to a 40% indirect contribution: blue is 0.540 under the blocker vs 0.800 in open space. |
| Authored base colour | Source RGB (.20, .40, .80) matches loaded linear Rec.709 base colour within 0.000014 per channel. The separate AO shader does not change the colour image. |
| Custom-size packed channels | Blender reads 16 × 32 and every PNG pixel recovers exactly R=13107, G=26214, B=52428, A=65535 at 16-bit precision. |

The reproduction writes `blender-texture-set-review.json` and diagnostic EXRs to the supplied directory. It proves the conventions on a controlled single-tile fixture, not on a studio asset. It does not claim validation in Maya or Cinema 4D, production 4K AO, or UDIM support.
