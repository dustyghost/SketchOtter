# Renderer map conventions — 17 December 2026

These presets describe exported images and their intended shader wiring. They do not create native materials or guarantee identical lighting in another renderer. Source assets remain unchanged. Pure sample transforms live in `src/persistence/map_conventions.rs`; integration and encoded-image tests belong to the unified exporter.

| Target | Packed data | Normal input | Colour/opacity |
|---|---|---|---|
| Blender Principled | Separate maps | Tangent-space +Y, Normal Map node, Non-Color | Base/emission use colour encoding; scalar/bake maps use Non-Color |
| glTF 2.0 metallic/roughness | R AO, G roughness, B metallic; same image may serve occlusion and metallicRoughness | Tangent-space +Y | Base RGB colour and material opacity in alpha |
| Unreal ORM material wiring | R AO, G roughness, B metallic; disable sRGB | DirectX −Y; use normal import settings | Connect mask to Opacity Mask in a Masked material |
| Unity URP Lit, Metallic workflow | Metallic in R; smoothness in A; separate AO sampled from G | +Y file imported as Normal Map | Base Map alpha is opacity; enable Alpha Clipping for cutouts |
| Legacy specular/glossiness | Specular colour RGB, glossiness in alpha; separate diffuse colour | +Y convention chosen for this compatibility preset | Diffuse alpha is material opacity |

Unity preset explicitly selects **Smoothness Source: Metallic Alpha**, with smoothness multiplier one. It is not the HDRP Mask Map layout and does not reuse Base Map alpha for smoothness, leaving opacity independent. Unity uses +Y input normal files even when rendering through DirectX.

Normal conversion inverts only encoded green, including padded RGB at zero coverage alpha. It preserves red, blue and alpha. Generic separate export retains the source normal convention. Base/emission colour encoding must be applied only to RGB, not to glossiness/opacity alpha. Packed numeric output stays linear. Signed height remains accompanied by encoding/model-unit metadata and a matching reference surface; a height image alone does not configure displacement in every shader.

## Specular/glossiness assumptions

Conversion accepts linear base colour, metallic, roughness, opacity and an explicit scalar dielectric F0 (default0.04). It rejects out-of-range/nonfinite physical inputs rather than silently clipping HDR/negative values. Export-only compatibility does not alter project paint or material values.

Specular reflectance interpolates dielectric F0 and metal base reflectance. Diffuse follows the energy-scaled convention from Microsoft's glTF SDK: its product with `1-max(specular)` equals `base*(1-F0)*(1-metallic)`. Pure dielectrics retain their base colour; pure metals have black diffuse and coloured specular. Glossiness is `1-roughness`. An IOR/specular-level helper uses the material's normal-incidence Fresnel equation; level0.5 leaves IOR reflectance unmodified.

This converts the shared isotropic metallic/roughness model, not layered coatings, anisotropy, transmission, per-pixel variable IOR or arbitrary artist-authored specular effects. The old glTF specular/glossiness extension is archived; the preset is explicitly legacy compatibility rather than modern glTF default. Prefer current metallic/roughness where supported.

## Primary references

- [glTF 2.0 specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html): metallic/roughness, occlusion, tangent normals and base-colour alpha.
- [Khronos glTF Blender integration](https://github.com/KhronosGroup/glTF-Blender-IO/blob/main/docs/blender_docs/scene_gltf2.rst): packed channels and +Y tangent normals.
- [Blender Normal Map node](https://docs.blender.org/manual/en/3.0/render/shader_nodes/vector/normal_map.html): matching UVs and Non-Color tangent input.
- [Unity URP Lit material inspector](https://docs.unity.com/en-us/engine/6000.7/manual/materials-and-shaders/built-in/shaders-in-universalrp/reference/lit-shader): smoothness source and alpha workflow.
- [Unity normal-map convention](https://docs.unity.com/en-us/engine/6000.6/manual/materials-and-shaders/built-in/shader-built-in-configure-properties/standard-shader-texture-maps/material-parameter-normal-map/map): +Y input.
- [Epic ORM material wiring](https://dev.epicgames.com/community/learning/tutorials/wPwX/unreal-engine-materials-module-materials-for-the-obstacles) and [Epic asset preparation](https://dev.epicgames.com/documentation/en-us/fortnite/fortniteready-assets-best-practices-in-fortnite): ORM wiring and DirectX normal choice. Fortnite's optional alternative packing is not this ORM preset.
- [Microsoft glTF SDK PBR utilities](https://github.com/microsoft/glTF-SDK/blob/master/GLTFSDK/Inc/GLTFSDK/PBRUtils.h): published MR-to-SG energy convention.
- [Archived Khronos specular/glossiness extension](https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Archived/KHR_materials_pbrSpecularGlossiness/README.md): colour channels, gloss alpha and legacy status.

Pure helper tests cover distinct packed channel signatures, opacity separation, exact integer normal inversion/roundtrip including zero alpha, dielectric/metal endpoints and a mixed-metal diffuse-energy oracle. Root runs these with the integrated exporter; this document does not claim test execution, renderer import or visual verification.
