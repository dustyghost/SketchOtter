# Guide-driven patch study

## Try guided retopology in SketchOtter

From the repository root, run `cargo run --locked -j 1`. The Python studies below are separate from the Rust implementation.

1. Open `input/elbow.clay` from the study bundle and choose Retopology. Set a target of 1,000 quads. For the hollow head use `input/soft/open.clay` at 1,850. The project has one X mirror plane.
2. Leave **Protect sharp bends** on for crease protection or turn it off for the original loop study. Select the saved closed surface paths under **Guide paths**. **Follow model symmetry** groups matching pairs. Each selected closed path now requires an edge loop, even at zero Path strength. Open paths still steer the initial layout. Density paint affects both the base and the distribution of loop edges.
3. Preview layout. Inspect the outer transition and the inside of the bend or lid. Apply as new model to keep the original. If the guides cannot be fitted safely, the operation stops. Choose **Direction** for a path to use it as a direction guide.

The loop pass works on a validated closed quad layout. It groups nearby compatible paths into strips, apportions remaining faces across patches and samples rows along the surface. Support edges can turn toward a coherent local fold estimated from surface normals. The guide itself takes precedence. There is no guaranteed maximum angle. The solver checks the resulting mesh against the original surface before returning a preview.

Scope is limited to separate or compatible nonbranching strips, up to 32 paths and 50,000 base quads. Use no mirror or the model’s single X, Y or Z mirror plane, including an offset. The positive half supplies the layout. The separate path-only mirror is unsupported. In Standard, keep each mirrored stroke entirely on one side. Sharp protection, intersecting strokes, crowded corners and incompatible row counts can prevent a result. Sampled validation and proper crossing tests cannot guarantee absence of every contact or correct deformation.

### Rounded layout

**Rounded layout** shares the same native surface grid for **Automatic**, density paint and required closed guides. Automatic pauses paths and density. Guided restores both. It leaves feature fitting and symmetry settings alone. Existing Fast and Optimized quad remeshing are separate volume operations.

The solver diffuses a copy of the input positions, maps the result onto a sphere and checks triangle orientation and total solid angle. It redistributes chart area locally using surface area, signed density and normal variation. A cubed sphere supplies a shared median row and eight initial irregular vertices. The even side count is chosen below the requested target. Each selected loop inserts two support bands along the boundary of its footprint. For a loop crossing the mirror plane twice, the positive arc and its reflection share both endpoints. The final surface uses barycentric transfer back to the original triangles. A bounded adjustment attracts nearby aligned edges to source creases and fits their signed dihedral angles. The shared strip and guide positions stay fixed during this adjustment.

After transfer and bend fitting, a convex quad below the quality threshold can receive one local signed-area correction. Only free vertices can move, with displacement bounded relative to the shorter incident edge. Moved points project back to the sculpt and mirror across the model plane. Guide vertices and seam vertices stay fixed. The final quality threshold, surface checks and intersection screen still apply. Already acceptable grids bypass the correction.

The free rows beside each guide smooth differences between adjacent offsets from the guide in the local tangent plane. The displacement is capped, projected onto the source and accepted only when the incident faces retain their orientation and meet the local quality guard. Fixed guide vertices and the mirror seam do not move.

Standard can use one simple border per assigned face group as an additional guide. It walks oriented boundary edges after cancelling internal edges. Already sharp borders go to crease fitting. The group guide is computed in memory and never added to the project path list.

Suggested uses Rounded for required loops crossing the mirror plane and for Automatic on likely sphere-like shapes. Other inputs use Standard. Advanced offers a manual override. No failed solve triggers a second attempt. Rounded layout needs a single sphere-like surface, a target of at least 96 quads and closed guides confined to local patches. The loop pass permits up to 32 paths, 4,096 samples per incoming path and 2,048 edges per patch perimeter. Additional rows can exceed the requested count. The solver rejects layouts beyond 1.5 times the target. Direction guides, through-holes, complicated overlapping patches and many bent limbs need the existing solver. Sharp fitting is approximate. Use the existing solver for mechanical edges. Neither the sampled surface check nor the proper-crossing screen proves absence of all artifacts.

### Combined crease and loop study (standard layout)

The sharp-only mode is unchanged. In combined mode, the 45° default detects candidate edges from neighboring source normals. Peel dangling edges from the graph to retain closed networks and their connecting chains. Restore open runs at least three nominal target edge lengths long on the driving side. The nominal length is the square root of surface area divided by the requested quad count. Short branches and isolated bends can influence local smoothing where a free vertex projects onto an adjacent triangle. They are not guaranteed output edges.

Extracted hard crease vertices stay outside the editable band. A genuine sharp seam conservatively protects the entire seam. Loop patches that cannot fit can be rejected. The mirror transformation uses cyclic coordinate permutation and translation, then revalidates the result in model coordinates. Triangulation diagonals may differ on either side of mirrored quads.

Use the manual test in [docs/testing.md](../../docs/testing.md#test-closed-guide-loops) with `CLAY_LOOP_SHARP=1` and output folders `target/network/sharp-NAME`. Use names head, box, cylinder and head-y or head-z. The panel circle target is 1,536 and the barrel target is 768. To inspect saved results, pass the names of completed runs to `OPENBLAS_NUM_THREADS=1 python3 -B experiments/eyelid-strip/mechanical.py target/network head box cylinder`. This traces a regular quad cycle against each guide, checks stored triangles for proper crossings and tests the applicable rims, corners or mirror partners.

### Repeat the native comparisons

Extract the study bundle into `target/network`. From the repository root with NumPy, SciPy and Pillow installed, run the following sequentially. The study overwrites generated results in that directory.

```sh
cargo build --locked -j 1 --example closed-guide-study
cp target/debug/examples/closed-guide-study target/network/check_native
OPENBLAS_NUM_THREADS=1 python3 -B experiments/eyelid-strip/rust_trial.py target/network
OPENBLAS_NUM_THREADS=1 python3 -B experiments/eyelid-strip/render.py target/network/rust native
OPENBLAS_NUM_THREADS=1 python3 -B experiments/eyelid-strip/flex.py target/network
```

These comparisons reuse archived base layouts to isolate the patch. The nested case adds the second path from crest.txt. The app interaction check in docs/testing.md instead computes a new baseline from a saved project.

The elbow diagnostic changes the 90° arc to 60° and 120° while preserving arc length and cross sections. It checks corner orientation against the rotated original, local corner area and proper crossings using each export’s stored triangles. This synthetic warp does not test skin weights, a production rig or lid closure.

## Earlier offline studies

## Try the second prototype

Use the extracted guide-driven bundle. The input directory includes the saved hollow and solid control heads and archived OBJ baselines. The previous directory contains the first prototype's OBJ and ring indices. From the bundle root, with the Python packages listed below, use a fresh output directory. Existing files with the same names in that output directory are overwritten.

```sh
OPENBLAS_NUM_THREADS=1 python3 -B compare.py input output
OPENBLAS_NUM_THREADS=1 python3 -B render.py output previous
```

For a different model call `band.apply(m, g, v, q, target, mirror_x=False)`. Supply a source dictionary with vertices and triangular index triples, one ordered 3D polyline on that surface, and an existing connected oriented closed quad mesh as NumPy position and index arrays. Indices start at zero. The path closes implicitly. Use positive or negative X for a paired stroke on an exactly mirrored mesh with shared X=0 seam. Keep the entire stroke on one side in that mode. The return value has vertices, quads and zero-based rings on the constructed side. A nonempty reason means rejection and the original mesh arrays are returned.

## How it works

1. Measure local edge length. Find a band by distance across edge-adjacent faces. Detect whether removing a narrow corridor separates the surface. Protect the central fan on small enclosed disks.
2. A minimum cut balances distance from the stroke against boundary length. Slide straight runs of boundary edges as units when doing so reduces corner count and cost. The two passes add and remove faces, respectively.
3. Allocate rows and samples from the remaining face budget, local spacing and boundary parity. Trace sections orthogonal to the stroke tangent through source triangles. Build a resampled guide ring and regular support rows where space permits.
4. Stitch cyclic boundaries by dynamic programming, accounting for expected changes in vertex degree. Relax the outermost rows and cut boundaries, correct weak corners using the local area gradient and copy the result across the mirror if requested. The eight relaxation steps are unchanged from the first study.
5. Check exterior coordinates, guide connectivity, edge pairing, vertex fans, Euler characteristic, local quality, proper crossings, budget and optional reflection. There is one construction attempt with no solver retries.

## Scope

This supports individual simple loops with sufficient clearance and a usable annular neighbourhood. Path pinching and source fit checks are sampled. The distinction between separating and wrapping strokes, side selection by length, orientation by signed area and section tracing are heuristics. Nearby sheets, strong concavities, very small loops or tangled paths may fail. Crossing tests have the limitations described below. Existing poor corners outside the edited area may remain. This assumes valid small inputs. It does not guarantee fidelity, handle multiple interacting curves or provide production performance on dense meshes.

The hollow head comparisons use the original saved inputs, camera and error samples. The solid head and the analytic torus are separate tests. The torus has a curved asymmetric oval and a wavy wrap, run independently with symmetry off. Timings for this version include validation in apply and exclude input preparation, printing, serialization and rendering. The comparison script checks the expected guide locations, tests reversal on the reflected side, applies a rigid transform and scale to the oval and exercises rejection. Only the study metrics and renderers know the head camera and sample region.

---

# Closed guide experiment

This is a fixture-specific offline geometry experiment on the hollow Dynamic Mesh head from ae65de9. Nothing in SketchOtter imports these scripts. The saved guide and the two **unguided** symmetric OBJ previews are inputs. The stock guided runs rejected the 1,100 target and reached the solve limit at 3,200. The archived settings used resolution 24, X symmetry, flow and density 1, no painted weights, zero adaptation and sharp protection off.

## Reproduce

From this folder with the study bundle extracted into a fresh directory called data, use Python 3.14 with NumPy 2.5, SciPy 1.18 and Pillow. Alternatively extract the original eyelids.zip study there. study.py checks three input hashes and **overwrites** the two strip.obj and rings.npy outputs. Keep assertions enabled. render.py writes three PNGs. No assets are fetched.

```sh
OPENBLAS_NUM_THREADS=1 python3 -B study.py data
OPENBLAS_NUM_THREADS=1 python3 -B render.py data
```

## Design

[SketchRetopo](https://igl.ethz.ch/projects/sketch-retopo/sketch-based-generation-and-editing-of-quad-meshes-siggraph-2013-takayama-et-al.pdf) embeds curve networks into edge chains. [Reliable Feature-Line Driven Quad-Remeshing](https://air.unimi.it/bitstream/2434/869863/2/2021-Reliable-feature-driven_compressed.pdf) makes features patch boundaries and resolves subdivision compatibility. The [pinned QuadriFlow source](https://github.com/hjwdzh/QuadriFlow/blob/810b7a0967c35b0dc85b4464e3835e26a756c967/src/parametrizer-mesh.cpp) handles sharp features during mesh preparation. We borrow the idea of explicit connectivity. No external code was copied.

The cut volume, throat estimate, subdivision counts and sampling plan are specific to this head. Sample the saved guide by arclength. Follow triangle-plane sections into the hole, place a row at a prominent bend and smooth adjacent samples. Build regular quads between rows. A shortest path over boundary indices consumes two edges per quad, allowing changes in counts outside the regular rings. Mirror the replacement, sharing seam vertices. Relax the transition vertices and cut boundary on the source for eight fixed steps.

## Limits

The 24 nearest triangle centroids approximate projection. The 538 positive-X samples include the nearby interior. Distances are in model units and do not bound surface error. The crossing screen excludes shared vertices, grazing and coplanar contact and tests one diagonal. Quality measures signed corner areas relative to each quad's own normal and edge lengths. Renders use a standalone orthographic software rasterizer. Orange and mint are output edges. Timings include the outside-position check and exclude baseline solves, subsequent validation, disk IO and rendering.

The study has no general boundary detection, attribute transfer, painting, UI, cancellation, animation or production integration. Reject adoption until local fit and extra irregular vertices are addressed and general inputs tested. The only supported inputs are in the accompanying local study bundle, outside Git.

## Fold direction check for the guide-driven study

`OPENBLAS_NUM_THREADS=1 python3 -B folds.py input previous output` checks an ideal right-angle crease, a flat control and the saved positive-X head rings. Index 0 is the sampled guide. Later rows are successive support rings. At each edge midpoint, collect a connected patch of source triangles within one median ring edge length by centroid distance. Estimate the fold tangent as the least eigenvector of the area and distance weighted normal second moment. Report the unsigned 3D angular deviation in degrees. Zero runs along the fold and 90 crosses it.

Heuristics exclude weak or ambiguous directions. At least four faces are required, with second eigenvalue above 0.025 and over four times the smallest. Values over 30 degrees are listed for inspection. These thresholds are diagnostic only, with no effect on geometry. Samples differ by ring and version. A nearby bend can belong to another feature. This does not identify a specific anatomical crease or measure its positional offset. The app's 45 degree default instead measures a change in face normals to classify sharp source edges.
