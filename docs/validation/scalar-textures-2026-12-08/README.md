# Scalar texture capture and Blender sample check

The fixture creates Roughness from a mapped surface (16-bit PNG), captures
Metallic independently (32-bit float EXR), fills the roughness target and
checks one Undo/Redo. Base colour and metallic pixels do not change when the
roughness image is filled. Integer and float export round trips keep the
original precision and independently loaded scalar value.

With Blender 5.3.0, both exported images loaded as Non-Color data and connected
to the respective Principled BSDF sockets. Independent inspection of 1,024
opaque pixels per file found:

| Export | Expected | Blender pixel | Maximum absolute error |
| --- | ---: | ---: | ---: |
| Roughness PNG16 | 0.81 | 0.809994638 | 0.000005362 |
| Metallic EXR32 | 0.61 | 0.610000074 | 0.000000134 |

This verifies the numerical inputs and Blender bindings, not a matched render
or compatibility with other DCCs. The Vulkan pixel regression compares lit
and unlit output separately. The Paint-workspace interaction fixture exercises
the real widgets and pointer events; hardware pen feel still needs manual review.

Reproduce after obtaining the shared laptop build lock:

```sh
SKETCHOTTER_SCALAR_REVIEW=/absolute/new/review \
  cargo test --locked --lib -j 1 scalar_texture_authoring_capture_fill_history_and_export_preserve_other_channels -- --test-threads=1
blender --background --factory-startup --threads 1 --python-exit-code 1 \
  --python scripts/review-scalar-textures.py -- /absolute/new/review
```
