# Change the project format

[Integration](integration.md#compatibility-and-storage) · [Artist file guide](../guide/files.md)

Start with [Document::project](../../src/document.rs). The writer takes the higher requirement from the scene and the snapshot collections. A new field on an inactive submodel can raise the version of the entire file.

## Choose the minimum readable version

These are the current writer’s thresholds in [Project](../../src/sculpt/project.rs). Several predicates can be true at once.

| Version | What selects it |
| --- | --- |
| 1–6 | Legacy inputs. Preserve missing-field defaults and version 1 fixtures |
| 7 | Current baseline, including surface-array guide identity |
| 8 | A sculpt layer stack without newer identity requirements |
| 9 | A layer with a nonzero ID or a project layer preset. From here, stacks need a model ID and unique nonzero layer IDs |
| 10 | Reader minimum for shape snapshots. The current writer selects at least 11 for these |
| 11 | Nonzero stack lineage or a shape tied to its original stack |
| 12 | A model-specific layer preset or a shape with a zero stack anchor |
| 13 | Any stored smooth-level entry with data |
| 14 | Any active or inactive model using transparent opacity |

An older file can acquire a higher version on save. Work on copies of fixtures.

## Add a field safely

1. Decide who owns it. Scene geometry participates in geometry history. Named views and saved shapes have separate project storage. Keep personal preferences and transient handles out of the project.
2. Define what a missing field means. Use a default only if it reproduces the old behaviour. If an old reader would silently misinterpret an edit, add a format requirement and guard it on read.
3. Update scene or snapshot selection and validation together. Test the active and inactive cases, a valid older fixture, an understated version and an unsupported future version. Include a scene with two competing requirements.
4. Follow [load_project and save_project](../../src/persistence.rs). Loading validates before restoring smooth surfaces. Saving validates before writing. Call `mark_saved` only after successful normal save. A failed open must preserve the current document and history.
5. Check [diagnostic stage construction](../../src/document/diagnostics.rs) separately. Historical stages are assembled from retained geometry and edit settings. Treat exported project data as private. Check all serialized collections when assessing what can be shared.

For the version 10 transition see [the saved shape migration fixtures](../../src/document/shape_snapshots/tests.rs). Start with `legacy_version_one_json_keeps_its_exact_data_shape` and `native_sculpt_layers_reject_invalid_native_files_without_replacing_document`. Add a round trip exercising the new field and compare its meaning after reopening.
