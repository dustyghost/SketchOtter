# PR249 focused QA — 16 December2026

Reviewed head `1076ea7cc8c6b0bea49b7d3fe5fecf218908f683` against main `009fd2f035ad7026c2994aed6c23509d350606ef`. No blocking findings. Runtime evidence below was collected at that head. The follow-up changes only the empty-library label and adds this evidence and the QA record; the recorded captures remain evidence for the original tested snapshot.

## Executed evidence

Eight exact-head focused tests passed: scalar numeric authoring/capture/Fill/export and exact pixel Undo/Redo; setup cancellation; stale background result rejection; external working-file relink/reload; actual Paint target/inspection/sample/stroke/Undo/Redo/fallback interactions; UV controls; GPU scalar lit versus unlit assertions. See compile-scalar.log and the seven named test logs. Baseline binary hash and command metadata are retained. Builds used one compiler job, nonincremental application debug0/codegen512, shared build lock and a600MiB available-memory guard; no guard stop or OOM occurred. Memory pressure was transient during compilation. Full local suite was not run.

Fresh Blender5.3.1 loaded exported PNG16 roughness and EXR32 metallic as Non-Color, bound their Principled BSDF sockets, and independently checked1024opaque pixels per file. Roughness0.809994638 versus0.81 (maximum error5.362e-6), metallic0.610000074 versus0.61 (maximum error1.335e-7). See blender.log and exports/.

For image review, capture-only.patch adds12test-only save statements, without changing assertions or production. The two instrumented tests passed separately (capture-results.json). This patch was reversed; git diff --exit-code confirmed unchanged tracked source. All three Paint captures and seven GPU captures were actually viewed by root and independent reviewer /root/qa249_ux. Target/property, precision, Lit inspection, scalar value/sample and Fill controls are visible at1400x1000; roughness stroke changes the patch, and metallic switching changes its controls. Controlled planar pairs change lit output and preserve unlit colour. The lighting differs between properties by design; compare before/after within each property.

## Independent review

/root/qa249_pr reviewed the full12file source diff and raw runtime logs: PR and texture/history contract checks passed within scope, no blocking findings. /root/qa249_ux reviewed source and actual images: assigned-image Paint UX/visual checks passed within scope, no blocking findings. These were separate agents, not simulated personas.

User reported liking the native desktop test of063633c. The only changes since that tested head are merged PR253 Restore Shape fix/test/evidence; scalar production modules are unchanged. No additional physical-pen claim is inferred.

## Remote verification

Exact-head [CI](https://github.com/dustyghost/SketchOtter/actions/runs/49891785724) and [native packages](https://github.com/dustyghost/SketchOtter/actions/runs/49891785756) succeeded. PR head was rechecked unchanged after runtime execution.

## Remaining scope and optional finding

No fresh compact/scaled library-creation walkthrough, keyboard/accessibility certification, physical-pen verification, scalar-specific project save/reopen/shared-image acceptance, production-asset acceptance or matched Blender render is claimed. Cancellation/reload tests exercise inherited generic texture paths.

QA249-COPY1: the empty library says “No colour images yet” (src/ui/uv/library.rs90). “No images yet” would better include scalar images. Resolved in the follow-up: the label now reads “No images yet. Create or import one below.” The one-line text change preserves the empty-state condition and all widget behavior. Existing scalar behavior and image evidence were reassessed; no new Rust test was needed for a string literal. Final-head CI remains required before merge.
