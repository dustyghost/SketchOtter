# Detail bake foundation validation

Issue #13, first implementation slice, based on main `a338ed8`.

The read-only `Mesh::bake_detail_map` and `Document::bake_detail_map` APIs capture
raw signed height and geometric source normals onto the current triangulated
target. They do not yet expose artist controls or export render-ready maps.
See the [studio workflow proposal](../../research/detail-baking-studio-workflows.md).

## Focused checks

Both commands ran sequentially with the shared build lock, one compiler job,
the existing disk-backed target directory, `CARGO_PROFILE_TEST_DEBUG=0` and
`CARGO_PROFILE_TEST_INCREMENTAL=false`:

```sh
cargo test --locked -j 1 --lib detail_bake -- --test-threads=1
cargo test --locked -j 1 --lib sculpt::projection::tests:: -- --test-threads=1
```

All 11 new tests and all 7 existing projection regressions passed. Formatting
checks on the changed Rust files, diff whitespace and research-note local links
also passed. Full tests, Clippy and configured GPU checks are left to PR CI.

The new tests check analytic flat and sloped surfaces, inward/outward limits,
signed raised/recessed height, source face normals, top-left image origin,
different triangulation, BVH traversal across model scales 0.01/1/100, and
integer-height quantization against its decoding equation. They also check
opposing sheets, multiple sheets in separate and connected components,
coincident surfaces, shared triangle edges, mirrored UVs, overlapping UVs,
hidden/unmapped faces, sculpt-mask independence, cancellation, search-budget
failure and invalid options/UVs. Document tests exercise a hidden reference
submodel and a stored subdivision level without changing project content.
An existing target colour texture is preserved exactly.

## Limits of this evidence

These are small CPU fixtures, not artist acceptance or independent-renderer
validation. No UI or viewport behavior changes in this slice. Tangent-space
normal encoding, smoothing of source normals, a subdivision-limit reference,
cage controls, antialiasing, padding, float image export and reconstruction
previews remain to be implemented and verified. Multiple distinct intersections
are conservatively invalid even if a later artist-controlled cage could resolve
them. UV overlap diagnostics describe sampled texel coverage, not a continuous
proof that all UV triangles are disjoint.
