# Editing and history

[Architecture overview](../architecture.md) · [Documentation home](../../README.md#documentation)

Use this reference to decide when to capture history, how to validate an edit and when a worker can commit a result.

[Edit sessions](#continuous-edit-sessions) · [Mesh jobs](#mesh-workflows) · [Brushes](#brush-logical-faces) · [Adaptive editing](#local-adaptive-sculpting-and-snake) · [Transforms](#model-scenes-and-transforms) · [Primitives](#parametric-primitives)

## Continuous edit sessions

Record history on the first changed update. Reuse that entry until the session ends.
An unchanged control adds nothing.

| Event | Session behaviour |
| --- | --- |
| Same `Command::edit_kind` | Continue editing the same target |
| Different kind, material ID, model or discrete edit | Finish the previous edit |
| Release or focus loss | Finish at the frame boundary |
| Command blocked by a modal or job | Leave the session open |

`document/edit.rs` tracks material properties, primitive parameters, thickness, mask intensity and threshold.
Keep the original peak and masks so dragging intensity through zero can restore soft values.
`end_primitive_edit` ends only primitive gestures.

See `app/parameter_tests.rs` for dispatch, undo, stored masks and clearing an empty mask.

## Stroke history and cancellation

| Edit | When history changes | On interruption |
| --- | --- | --- |
| [Ordinary sculpt or mask](../../src/document/stroke.rs) | First deformation, topology or mask change | Applied dabs remain. Discard any uncommitted preview |
| [Paint](../../src/document/paint.rs) | Finish after a changed stroke, including texture padding and shared uses | Restore the before-image and prior dirty flag |
| [Relax brush](../../src/document/relax.rs) | Finish after deformation | Restore the provisional state and preserve redo |
| [Native layer stroke](../../src/document/native_layers.rs) | Finish recording the layer delta | Roll back the layer stroke before ending the gesture |
| [Surface edit confirmation](../../src/app/commands.rs) | After checking the captured model and revision and preparing the result | Discard cancelled or stale requests |

Freehand Detail and Paint share [distance sampling](../../src/viewport/interaction.rs). Sample Detail after stabilisation, carry partial spacing across frames and interpolate pressure at each dab. A radius change preserves progress towards the next dab. Large jumps are limited to 128 Detail dabs per frame. Release drops any partial step. Continuous Paint uses its own timed deposition.

The viewport [cancellation path](../../src/viewport/mod.rs) performs tool-specific rollback first. The Boolean from `end_stroke` reports deformation, including adaptive topology. A mask-only edit can create history while returning false.

[Retention](../../src/history.rs) is shared across undo and redo. An oversized snapshot can evict itself immediately. If recovery is essential, check capacity first, as [texture edits](../../src/document/uv.rs) do.

## Mesh workflows

`Geometry` owns the active `Mesh` and `MeshSettings`: lower levels in ascending order, higher levels in reverse order, and dynamic remesh settings. `sculpt/subdivision.rs` shares edge midpoints and retains original vertex indices. Going down samples that original-vertex prefix; going up interpolates the difference from the saved parent's vertices and adds it to the stored high mesh.

This preserves high-level residual detail rather than replacing the level with a fresh subdivision. The approach uses linear triangle refinement, with no Loop smoothing or tangent-frame displacement transport. Mesh-stack topology is validated against deterministic refinement at load and before topology commits.

### Voxel remeshing

The following describes triangle output. For Fast quads and Optimized quads, see [quad reconstruction](modeling.md#dynamic-mesh-quad-reconstruction).

`sculpt/remesh.rs` rasterizes oriented triangles onto yz scanlines, fills their nonzero winding intervals along x, and extracts the voxel boundary using six consistently arranged tetrahedra per grid cube. A global grid-edge cache shares surface vertices; each triangle is oriented toward the outside. Winding occupancy supplies the sign for a narrow-band distance field measured against the input triangles.

Surface crossings interpolate these distances instead of using grid-edge midpoints, avoiding quantized voxel bands. Two mild relaxation passes regularize the triangulation. Subvoxel details and masks are still lost.

For background on tetrahedral isosurface extraction, see [Paul Bourke's polygonisation reference](https://www.paulbourke.net/geometry/polygonise/); for multiresolution editing concepts, see [Zorin, Schröder, and Sweldens](https://graphics.stanford.edu/~dzorin/multires/meshed/). The implementation here is a simpler linear refinement and world-space detail scheme.

### Detail projection

`sculpt/projection.rs` builds a median-split triangle AABB tree over visible reference faces. Eight neighbour-averaging passes over target normals produce coherent projection directions without smoothing vertex positions. Double-precision triangle queries find the nearest hit in either direction along that field, within the world-distance bound and a 30-million-node visit budget per operation. This avoids the sideways bunching of unrestricted closest-point matching and the inconsistent directions of raw normals around steep rims.

The nearest opposing face (agreement with the projection direction below 0.2) is rejected without looking through it. A closest-point query excludes the first connected component and rejects another component within 1.25 times the hit distance plus a small tolerance, capped by the requested distance. This is a conservative ambiguity heuristic, not global collision detection. Mask-weighted proposals pass through the triangle-deformation limiter with an additional shared-edge check: neighbouring faces must not become opposing, and existing folds must not become sharper. Unsafe movement is reduced locally. Reports distinguish misses, protection, orientation rejection, ambiguity, and limited movement.

`document/projection.rs` preserves references as ordinary hidden submodels, so the project format needs no new fields. Submodel references use the stored active mesh, not the low-detail display. A level reference is materialized through `Geometry::set_level` on a private copy after validating correspondence. Position-only commits retain attributes and the compatible subdivision stack.

`app/projection.rs` owns a cancellable worker and an immutable draft. The projection dialog blocks scene edits while retaining viewport navigation. Apply checks the display revision and exact topology/attribute compatibility, then commits one history entry with launch settings; no-op results preserve redo and dirty state. Cancel, Escape and dialog close discard the draft without editing the document. The separate Keep reference copy command is itself an undoable scene edit.

### Relaxation and detail maps

`sculpt/relaxation.rs` uses fixed local reference fans to protect features.
Relaxation and projection share the bounded, cancellable preview and Apply path in `app/projection.rs` and `document/projection.rs`.

`sculpt/detail_bake.rs` and `sculpt/projection/bake.rs` capture read-only candidates with signed height in model units and explicit validity.
Follow [map export](../guide/detail-baking.md#export-and-reuse) from `ui/texture_export.rs` through `app/map_export.rs` to `persistence/map_export.rs`.
See the [studio workflow research](../research/detail-baking-studio-workflows.md) for context.

### Worker and history boundaries

The controller locks geometry edits while a worker holds its snapshot. New/Open/Quit and explicit cancellation discard the in-flight result. Mode changes, level changes, and worker completions record the entire geometry stack in history. Brush, symmetry, camera, and file actions retain their existing separate responsibilities.

**Remeshing is explicit.** Releasing a deformation stroke leaves the sculpted surface in place, even when a legacy project enabled `auto_remesh`. Saving omits that old setting. Check `fast_remeshing_is_explicit_and_undoable` and `optimized_remeshing_is_explicit_and_undoable` in [the controller tests](../../src/app/tests.rs).

History entries pair a geometry snapshot with an action label shared by undo and redo. The document exposes read-only labels and counts for UI feedback. An ordinary sculpt stroke transfers its provisional snapshot on the first real change. An unchanged stroke discards the snapshot and preserves redo. Completed background jobs supply explicit subdivision/remesh labels when the controller commits their results.


## Brush logical faces

`sculpt/sculpt_faces.rs` supplies geometry-only logical faces to brush normals,
Smooth and deformation guards. Validated meshes containing only triangles or
only quads are read directly, without rebuilding triangle-to-polygon tables for
every dab. On a validated mesh, two render triangles per quad imply complete
quad coverage; triangle ordering and render diagonals do not affect this path.
Mixed triangle/quad meshes retain the general polygon reconstruction. No face
cache persists across dabs, so topology edits and Undo cannot leave stale indices.
Both quad triangulations still participate in smoothing and safety checks.

## Brush symmetry

`sculpt/symmetry.rs` transforms dabs across mirror planes and radial sectors around an object-space center. The mesh evaluates all copies against one geometry snapshot and blends their displacement directions by influence, normalized to the strongest per-vertex influence. Opposing mirrored motion cancels at the symmetry seam, avoiding sideways drift and folds without multiplying brush strength.

Standard blends the direction separately from depth, retaining the strongest pressure/mask-weighted displacement length so diverging normals do not weaken the seam. For soft Standard alphas, `sculpt/overlap.rs` joins closely overlapping footprints along short segments through their influence-weighted centre, bounded by the contributing centres and tapering the correction by footprint spread and contribution.

It fills the central falloff valley up to the usual pressure/mask-weighted peak without accumulating depth; coincident and separated copies keep their profiles, and image/hard/square alphas are unchanged. Other tools retain displacement averaging (including intentional cancellation for mirrored Grab motion). Mask opacity retains the strongest influence.

The renderer independently intersects those symmetry planes with visible surface triangles for guides.

## Clay buildup

Clay samples an area-weighted local surface plane with a smooth spatial taper, excluding hidden and back-facing faces and weighting out masked regions. This reduces dependence on the single picked normal and avoids bias toward densely refined areas. It fills toward a plane offset by a fifth of the brush radius; additive and subtractive strokes use matching signed distances. Each dab bounds its correction, and stamp strength is clamped before application so a high-strength drag stamp cannot overshoot its target layer. Alphas still control the footprint, and the common symmetry blending and deformation safety checks remain in effect. The reference is sampled anew for each dab, so repeated passes can build further volume.

## Local adaptive sculpting and Snake

`sculpt/adaptive.rs` coordinates the brush passes and frame budget. In `sculpt/adaptive/`, `refinement.rs` handles triangle splits and flips, `collapse.rs` checks and applies contractions, `collapse/cycles.rs` handles short loops and pinched fans, and `relaxation.rs` redistributes vertices. Quad-specific operations live in `quads.rs`.

Candidate faces intersect the brush footprint and front-facing dab hemisphere (Snake uses a volumetric tip); masks, pressure, and alpha eligibility restrict work. Every selected edge midpoint is reused across incident faces, and triangles with one, two, or three split edges are triangulated consistently.

Collapses require the closed-manifold link condition, nonduplicated faces, similar masks, smooth edge normals, and no nearby triangle flips. Accepted collapses have disjoint affected vertex neighborhoods. Compaction remaps the entire index array while leaving untouched vertex coordinates intact.

### Density and work budgets

`AdaptiveSettings` is an optional, default-omitted mesh-settings field. Its mode is mutually exclusive with subdivision stacks and voxel mode. Density uses a screen-pixel target converted through the world-space dab radius, or a fraction of brush radius. Each adaptive pass considers all symmetry-transformed dabs together.

Document strokes and detailed stamp previews use the same two `AdaptivePhase` values. Keep the order in `document/stroke.rs` and `viewport/stroke/preview.rs` aligned when changing a brush.

- `BeforeDeformation` allows ordinary brushes to collapse short edges. Decimate only coarsens in this phase.
- `AfterDeformation` lets Smooth move vertices before considering them for collapse. Snake centres this pass on the displaced tip.

Triangle and quad meshes share the collapse timing. Brushes that refine can split edges in both phases, subject to the same frame budget. Smooth and Decimate skip refinement.

The shared frame budget allows eight refinement scans and up to 256 new vertices. Triangle meshes also allow two quality scans with up to 128 edge flips in total. Each frame allows one ordinary collapse batch of up to 32 triangle edges or 16 quad collapses. Decimate raises those limits to 256 and 64 respectively and skips flips. Large density changes can take several frames.

Drag Rect and Drag Dot can spend an additional 32 scans refining the undeformed footprint. The limits below count new vertices.

| Stamp | Per scan | Total |
| --- | ---: | ---: |
| Standard on triangles with an image alpha or stencil | 1,024 | 16,384 |
| Other eligible triangle stamps | 512 | 8,192 |
| Eligible quad stamps | 1,024 | 16,384 |

Edges crossing a strong alpha transition target half the normal edge length. This lets newly inserted vertices sample the original alpha instead of interpolating an already jagged stamp; preview and commit share this pass. Extremely large stamps or very fine detail may still reach the bound. A provisional stroke snapshot covers topology and deformation together, yielding one undo step.

Continuous density-parameter edits do not fill geometry history; entering/leaving the mode records a geometry edit.

### Frame consistency and Snake

The renderer shares its cached geometry snapshot with picking in each frame. Picks and surface guides use the same geometry snapshot as projected coordinates, preventing stale face/vertex indices when a dab changes topology. Guides are painted before mesh edits.

`Viewport` seeds Snake's handle from the nearest unmasked surface vertex once, keeps its world-space tip, mask mobility, and starting normal for the duration of a stroke, continues dabs outside the original surface, and advances a continuous handle by the pressure/alpha-weighted motion rather than snapping between vertices. `Kind::Snake` supplies alpha/pressure-weighted drag displacement with a small outward lift; subtract reverses it.

Its influence has smooth volumetric support and includes the sides of a bent tip. Soft alpha uses a rigid inner core with falloff applied to the surrounding volume, preventing repeated dabs from pinching every off-center vertex into a needle. Other alphas retain their projected pattern inside that volume.

Adaptive Snake also redistributes nearby vertices tangentially with face-inversion checks, and protects the tip core from collapse and redistribution. Drag interpolation limits Snake steps to a tenth of the brush radius. This is a hook-style deformation brush, without a separate tube-generation or curve system.

For the manifold safety principle, see [CGAL's edge-collapse reference](https://doc.cgal.org/Manual/3.6.1/doc_html/cgal_manual/Surface_mesh_simplification_ref/Function_Surface_mesh_simplification--edge_collapse.html). SketchOtter implements its own bounded CPU routines with no added dependencies.

### Smooth and Decimate

Smooth and temporary Shift smoothing relax the surface while preserving the edit protections below. With Adaptive sculpt and automatic simplification enabled, they may collapse short edges after the position update; they never refine the mesh. In triangle mode, Smooth may also compact a locally short edge loop. A loop contraction is tested transactionally and accepted only if the result stays closed and consistently oriented. A disconnected vertex fan is split into separate closed surfaces. A detached component is discarded only when its area is below one detail-cell area and every face is visible, unmasked and inside the brush region. Masks, hidden faces and creases remain protected, and ordinary edge contractions use surface-error, triangle-quality and fold checks. With simplification off, Smooth remains fixed-topology.

`sculpt/smooth.rs` uses local implicit surface fairing: it solves for a smoother surface over the brush area while keeping neighbouring boundary vertices fixed. The numerical contract is:

| Part | Behaviour |
| --- | --- |
| Area and timestep | Lumped triangle area and a brush-radius-scaled timestep |
| Edge weights | Sum the two cotangent contributions and clamp negative totals |
| Solver | Bounded, diagonally preconditioned solve on active vertices; fixed neighbouring vertices supply the boundary |
| Displacement | The same operator solves all three coordinates, allowing steep sidewalls to relax instead of squeezing vertices along their old normals |
| Front-facing eligibility | Uses a one-ring average of vertex normals so an isolated turned normal does not permanently pin a groove; disconnected opposing sheets remain separate |

Masks, visibility, creases, pressure, alpha and symmetry constrain the solve. Shared deformation checks limit triangle inversion and collapse.

Smooth does not restrict adjacent face normals to less than 90 degrees. Valid sharp grooves can cross that angle while relaxing, so enforcing it can pin an already-smoothed patch. Projection and decimation retain their separate adjacent-face checks.

Smooth uses the standard 0.02 triangle-quality collapse floor, or the original quality for an existing worse triangle. It does not require each triangle to maintain its former aspect ratio. Failed proposals are pinned locally before their neighbours are rechecked.

The flow changes shape and can shrink a protrusion. It does not guarantee volume preservation or implement an exact cotangent curvature flow.

The separate Decimate brush uses bounded collapses without deformation, splits or flips. It doubles the ordinary collapse ratio, capped at 95% of the target edge length, independently of the automatic simplify toggle.

Both endpoints must lie in the same brush footprint, with a pressure/strength/mask/falloff-dependent length threshold. Existing link, visibility and attribute checks remain; triangle quality and a local incident-plane error guard protect shape. The plane test is not a global surface-distance bound.

Decimation reports actual removal counts and has its own undo step. Older projects can add/select the new brush through the Adaptive sculpt panel without changing the project schema.


## Submodel deletion

[The controller](../../src/app/commands/scene.rs) rejects linked instance sources before showing confirmation and checks the display revision again on acceptance. `Document::delete_submodel` removes the active model as one scene history entry and selects the next row in grouped panel order, falling back to the previous row. Other model data and visibility remain exact. The final model becomes an empty mesh with default metadata/settings, retaining the required active-model slot and version 1 file compatibility. Repeating deletion on the reset empty slot preserves history, redo and dirty state. The controller cancels gestures, clears component/group selections and the index-based projection source, and blocks deletion while jobs or modal workflows own the scene.

## Model scenes and transforms

Transforms prepare new vertex coordinates for the active surface and its stored levels without cloning inactive submodels or rebuilding unchanged topology. Every resulting coordinate is checked before any mutation. The first changed update captures a complete scene snapshot for undo; later updates in the same drag retain the existing face, mask, and group buffers. Parametric primitives still regenerate and validate their recipe before commit. Invalid updates leave geometry, dirty state, and history intact.

### Scene storage and display

`Geometry` snapshots contain the active surface and its subdivision stack plus inactive `Submodel` records and `SceneSettings`. Inactive records retain full geometry; display uses the lowest existing level. The active index describes its position among the ordered inactive records, so selection preserves scene order. Per-model metadata owns visibility and group membership; scene settings own group order. Optional default-omitted project fields preserve the legacy single-model JSON fixture. Model organization and transforms use the same bounded scene history as sculpting.

The viewport caches merged visible display surfaces, normals, and triangle ownership by a session-only document display revision. wgpu draws model geometry with a depth buffer; CPU picking projects the same immutable geometry snapshot. Active faces alone supply symmetry guides. A pick on an inactive foreground surface cannot sculpt the active model behind it; a selection click waits for release before permitting a new sculpt stroke.

### Transform gestures

`sculpt/transform.rs` provides positive affine scale, translation, directional stretch, and axis-angle rotation around a pivot. Rotation uses `Vec3::rotated`, also shared by radial symmetry. Direction transforms omit translation and keep primitive basis vectors independent of center-coordinate precision.

Soft mask mobility scales a rotation angle, so repeated updates preserve the radius and reversing a drag restores soft-weight positions. `Document::apply_transform` applies increments to all stored active levels, optionally weighted by mask mobility, validates before mutation, and records a single history entry per drag. World handles constrain movement/scale to an axis or provide view-plane movement/uniform scale.

Action Line stores temporary world-space endpoints in the viewport and reuses its start and direction for scale and rotation. World mode has an optional placed pivot; both modes share the same ring implementation in `viewport/transform/rotation.rs`. Ring drags intersect the projected rotation plane, falling back to a latched screen tangent for edge-on views.

Signed incremental angles cross the ±π boundary without jumping; the accumulated angle is shown during a drag. Releasing or losing focus ends the drag. Operation switches preserve pivot/line placement, while document/history resets clear viewport state. Placement is session-only and does not create history or dirty the document.

`ui/transform.rs` renders one shared operation row for the floating toolbar and sidebar, using the existing action/command catalog. The renderer and UI retain no ownership of persistent transforms or organization.


## Parametric primitives

`sculpt/primitive.rs` defines bounded, serializable primitive recipes and deterministic welded triangle generators. Cube axis spans share integer lattice keys; UV surfaces share poles and seams; icospheres refine a convex icosahedron and project vertices onto the unit sphere. Cylinder/cone poles avoid duplicate tip vertices. Positive affine placement lets ordinary transform tools move, scale, or rotate a recipe without baking it.

The removed Human head primitive has no generator or controls. When loading projects or recovery copies, `MeshSettings` drops only its legacy `HumanHead` recipe and preserves the stored mesh as sculptable geometry. Other primitive recipes still deserialize and validate normally; unknown kinds remain errors.

An optional default-omitted `MeshSettings::primitive` keeps the recipe beside its preview surface, including inactive submodels. Validation regenerates the recipe and requires the stored preview to match, with no subdivision stack, masks, or adaptive/voxel mode. Conversion removes only the recipe; the surface stays exact. Document operations gate brush and topology edits until conversion, and parameter drags record one history entry until release.

The UI captures the active model for a modal replacement warning. The collapsible Primitive section within Submodels emits validated updates; viewport handles edit the same recipe. Shape, resolution, wireframe and conversion share one inline section, rendered only for an active primitive. The former parameter window and floating resolution panel are removed. Sidebar input cannot also manipulate the viewport.

Parameter editing and conversion are persistent document operations, while section expansion and handle gestures stay session-only. Legacy projects still omit default primitive fields and retain their original JSON shape.

### Brush icons and library identity

Brush icons use bounded square RGBA buffers shared through `Arc`, stored as compressed PNG data in optional brush fields. `brush_icon.rs` generates default illustrations and renders an auto-fitted capture of the active mesh using the camera basis, interpolated lighting and a depth buffer. The capture modal previews the snapshot before assigning it; it blocks viewport gestures and shortcuts while open.

Brush IDs persist across edits and file exports. Built-in brushes have stable IDs, duplicates receive new random IDs, and legacy brushes derive deterministic IDs from their contents. `Document::import_brushes` validates a complete batch and merges by identity before committing, so errors leave the library intact and repeated imports do not add copies. `.brushes.json` libraries use a versioned wrapper around the same brush schema.

## Alpha library and stencil projection

`sculpt/alpha.rs` owns bounded assets, image adjustments, validated stencil settings, and projection sampling. Optional `Project.alphas` and `Project.stencil` preserve version 1 compatibility; `Document` owns them separately from geometry history, like brushes. Library changes mark the project dirty. Brush and stencil images are independent shared-buffer snapshots, so asset deletion cannot leave dangling references. A fresh scene retains the library like the existing brush library and clears the stencil. Project Open replaces both.

The Alpha panel uses private drafts; controller commands perform image IO and validated commits. PNG export uses 16-bit grayscale and the atomic writer. Import bounds image dimensions and file size. Export requests confirmation before replacing a file. Texture caches are bounded. The 39 built-ins (Soft/Hard/Square, four nature patterns, and 32 masonry, circuit, sci-fi, skin, organic, and material patterns) are cached by `sculpt/alpha/builtins.rs`; selecting them does not modify projects, while using or duplicating one stores its independent alpha snapshot.

`viewport/stencil/interaction.rs` owns on-canvas move, rotate, corner, and axis resize handles plus a floating enable/opacity/reset/remove palette. Handle drags keep a private preview and commit validated settings on release; Escape, focus loss, and modal cancellation discard it. Pointer capture prevents drags and palette clicks from reaching sculpting. Surface handles intersect the pointer ray with the stencil plane in both camera modes.

`viewport/stencil.rs` converts view coordinates (fractions of the shorter viewport side) or a fixed surface plane (model units) into a projector. Perspective sampling agrees with screen projection. Each original dab and its stencil produce corresponding symmetry copies before `stamp_many_stenciled` blends influence. This keeps mask, hidden-face and overlap behavior in the existing sculpt path. Soft seam joining is disabled for stencils so it cannot fill protected pattern gaps. Adaptive refinement shares each dab’s matching stencil projector. Conservative projected image bounds discover thin bright features between existing vertices; sharp combined brush/stencil transitions receive finer edges. Collapses and flips require fully white stencil coverage across affected faces, preserving black gaps. Automatic remeshing remains suspended while stenciling; Grab/Snake/Detail are explicitly unavailable. Pending stamps snapshot the projector and share sampling with committed edits.

Run `cargo test --locked --lib alpha` for focused alpha coverage and `cargo test --locked --lib stencil_controls` for placement interactions. For a rendered UI and gesture review, set `CLAY_GUIDE_PREVIEW` and run `alpha_library_stencil_offscreen_review` with `--ignored`; it uses real controls, GPU rendering, synthetic mouse strokes, and a surface attachment click. `stencil_controls_offscreen_review` renders just the floating palette and handle workflow for faster visual iteration.
