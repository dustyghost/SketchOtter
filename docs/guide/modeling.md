# Models and mesh tools

[Documentation home](../../README.md#documentation)

Start with [a primitive](submodels.md#parametric-primitives) to sculpt, or [cut a square tunnel](extrusion.md#push-through-to-make-a-tunnel) to practise modeling.

| Goal | Tools |
| --- | --- |
| Arrange parts | [Submodels](submodels.md#submodels) · [Move, scale and rotate](transforms.md#model-transforms) · [Mirror](transforms.md#mirror-one-side) |
| Edit components | [Pen modeling](components.md#pen-modeling) · [Q menu](components.md#switch-functions-beside-the-model) · [Edges and creases](edges.md) |
| Improve a surface | [Add detail](mesh.md#mesh-management) · [Relax polygons](mesh.md#relax-stretched-polygons) · [Remesh](mesh.md#remesh-a-whole-surface) |
| Rebuild the mesh | [Manual retopology](manual-retopology.md) · [Guided retopology](retopology.md#guide-a-retopology-preview) · [Recover detail](retopology.md#recover-detail-after-remeshing) |
| Change the shape | [Thickness](construction.md#thickness-modifier) · [Panels](construction.md#generate-panels-from-polygon-groups) · [Slice](construction.md#slice) |
| Combine parts | [Merge down](joining.md#merge-down) · [Join locally](joining.md#join-meshes-locally) |

## Check the next action

The persistent operation strip names the active tool and its target, even with the tool panels collapsed or in Zen mode. Modeling includes the component type and selection count. Slice includes its operation and whether it uses a line or a path.

- Read the short instruction before starting a gesture. Previewed edits explain how to apply or cancel them.
- Choose **Return to sculpt** to leave Modeling, Slice, selection or transform mode through the normal tool switch.
- An unavailable action explains its prerequisite in Search. In a quick menu, tap **Unavailable actions** with your pen. The number tells you how many actions are disabled. Keyboard selection shows the same explanation above the choices. On very short screens, expand **Command help** first.

## Related guides

[Brushes and adaptive detail](sculpting.md) · [Masks and selection](selection.md) · [Import/export](files.md)

## Find a modeling task

Before replacing geometry, save a separate project with **Project → Save as…**.
[Undo has a memory limit](sculpting.md#undo-and-redo) and a large edit can exceed it.

### [Organize parts and build primitives](submodels.md)

- <a id="submodels"></a>[Submodels](submodels.md#submodels)
- <a id="select-and-organize-parts"></a>[Select and organize parts](submodels.md#select-and-organize-parts)
- <a id="cut-and-combine-solids-with-a-boolean-stack"></a>[Cut and combine solids with a Boolean stack](submodels.md#cut-and-combine-solids-with-a-boolean-stack)
- <a id="delete-a-submodel"></a>[Delete a submodel](submodels.md#delete-a-submodel)
- <a id="parametric-primitives"></a>[Parametric primitives](submodels.md#parametric-primitives)
- <a id="create-a-base-shape"></a>[Create a base shape](submodels.md#create-a-base-shape)
- <a id="adjust-dimensions-and-resolution"></a>[Adjust dimensions and resolution](submodels.md#adjust-dimensions-and-resolution)

### [Move, deform and mirror a model](transforms.md)

- <a id="model-transforms"></a>[Model transforms](transforms.md#model-transforms)
- <a id="universal-transform-gizmo"></a>[Universal transform gizmo](transforms.md#universal-transform-gizmo)
- <a id="edit-the-gizmo-without-moving-the-model"></a>[Edit the gizmo without moving the model](transforms.md#edit-the-gizmo-without-moving-the-model)
- <a id="deform-a-model-with-a-frame"></a>[Deform a model with a frame](transforms.md#deform-a-model-with-a-frame)
- <a id="example-rotate-a-cube-and-keep-its-recipe"></a>[Example: rotate a cube and keep its recipe](transforms.md#example-rotate-a-cube-and-keep-its-recipe)
- <a id="use-an-action-line"></a>[Use an Action Line](transforms.md#use-an-action-line)
- <a id="protect-a-masked-region"></a>[Protect a masked region](transforms.md#protect-a-masked-region)
- <a id="mirror-one-side"></a>[Mirror one side](transforms.md#mirror-one-side)
- <a id="replace-the-opposite-half"></a>[Replace the opposite half](transforms.md#replace-the-opposite-half)
- <a id="example-repeat-an-existing-sculpted-fold"></a>[Example: repeat an existing sculpted fold](transforms.md#example-repeat-an-existing-sculpted-fold)
- <a id="mesh-levels-and-undo"></a>[Mesh levels and undo](transforms.md#mesh-levels-and-undo)

### [Select and move components](components.md)

<a id="pen-modeling"></a>
- <a id="modeling"></a>[Modeling](components.md#modeling)
- <a id="switch-functions-beside-the-model"></a>[Switch functions beside the model](components.md#switch-functions-beside-the-model)
- <a id="select-faces-edges-or-vertices"></a>[Select faces, edges, or vertices](components.md#select-faces-edges-or-vertices)
- <a id="select-many-components-with-a-region"></a>[Select many components with a region](components.md#select-many-components-with-a-region)
- <a id="grow-and-shrink-a-component-selection"></a>[Grow and shrink a component selection](components.md#grow-and-shrink-a-component-selection)
- <a id="shared-targets-and-component-transforms"></a>[Shared targets and component transforms](components.md#shared-targets-and-component-transforms)
- <a id="snap-components-to-a-precise-target"></a>[Snap components to a precise target](components.md#snap-components-to-a-precise-target)
- <a id="model-with-symmetry"></a>[Model with symmetry](components.md#model-with-symmetry)
- <a id="when-symmetry-cannot-match"></a>[When symmetry cannot match](components.md#when-symmetry-cannot-match)
- <a id="keep-useful-tool-setups-and-inspect-the-smooth-result"></a>[Keep useful tool setups and inspect the smooth result](components.md#keep-useful-tool-setups-and-inspect-the-smooth-result)
- <a id="repeat-an-edit-across-several-targets"></a>[Repeat an edit across several targets](components.md#repeat-an-edit-across-several-targets)
- <a id="check-the-rounded-shape"></a>[Check the rounded shape](components.md#check-the-rounded-shape)
- <a id="save-a-component-selection-as-a-vertex-group"></a>[Save a component selection as a vertex group](components.md#save-a-component-selection-as-a-vertex-group)
- <a id="put-frequent-actions-within-reach"></a>[Put frequent actions within reach](components.md#put-frequent-actions-within-reach)

### [Extrude, bevel and cut loops](extrusion.md)

- <a id="cut-a-one-cell-notch"></a>[Cut a one-cell notch](extrusion.md#cut-a-one-cell-notch)
- <a id="extrude-a-face-or-flat-region"></a>[Extrude a face or flat region](extrusion.md#extrude-a-face-or-flat-region)
- <a id="construct-a-region"></a>[Construct a region](extrusion.md#construct-a-region)
- <a id="snap-and-weld-while-moving"></a>[Snap and weld while moving](extrusion.md#snap-and-weld-while-moving)
- <a id="ctrl-extrude-detached-copies"></a>[Ctrl-extrude: detached copies](extrusion.md#ctrl-extrude-detached-copies)
- <a id="a-new-vertex-group-for-each-edit"></a>[A new vertex group for each edit](extrusion.md#a-new-vertex-group-for-each-edit)
- <a id="chamfer-and-rounded-bevel"></a>[Chamfer and rounded bevel](extrusion.md#chamfer-and-rounded-bevel)
- <a id="construct-from-edges-points-and-face-centers"></a>[Construct from edges, points and face centers](extrusion.md#construct-from-edges-points-and-face-centers)
- <a id="push-through-to-make-a-tunnel"></a>[Push through to make a tunnel](extrusion.md#push-through-to-make-a-tunnel)
- <a id="insert-a-loop-cut"></a>[Insert a loop cut](extrusion.md#insert-a-loop-cut)

### [Repair openings and edit topology](repair.md)

<a id="dissolve-selected-loops"></a>
- <a id="click-to-delete"></a>[Click to delete](repair.md#click-to-delete)
- <a id="delete-loops"></a>[Delete loops](repair.md#delete-loops)
- <a id="connect-vertices-and-create-faces"></a>[Connect vertices and create faces](repair.md#connect-vertices-and-create-faces)
- <a id="bridge-two-partial-boundary-chains"></a>[Bridge two partial boundary chains](repair.md#bridge-two-partial-boundary-chains)
- <a id="flip-or-dissolve-face-regions"></a>[Flip or dissolve face regions](repair.md#flip-or-dissolve-face-regions)
- <a id="slide-and-repair-topology"></a>[Slide and repair topology](repair.md#slide-and-repair-topology)

### [Subdivide, relax and remesh](mesh.md)

- <a id="mesh-management"></a>[Mesh management](mesh.md#mesh-management)
- <a id="adjust-the-whole-surface"></a>[Adjust the whole surface](mesh.md#adjust-the-whole-surface)
- <a id="relax-stretched-polygons"></a>[Relax stretched polygons](mesh.md#relax-stretched-polygons)
- <a id="add-subdivision-levels"></a>[Add subdivision levels](mesh.md#add-subdivision-levels)
- <a id="remesh-a-whole-surface"></a>[Remesh a whole surface](mesh.md#remesh-a-whole-surface)

### [Rebuild edge flow and recover detail](retopology.md)

- <a id="guide-a-retopology-preview"></a>[Guide a retopology preview](retopology.md#guide-a-retopology-preview)
- <a id="try-a-first-layout"></a>[Try a first layout](retopology.md#try-a-first-layout)
- <a id="steer-the-edges"></a>[Steer the edges](retopology.md#steer-the-edges)
- <a id="paint-the-density"></a>[Paint the density](retopology.md#paint-the-density)
- <a id="apply-and-recover-detail"></a>[Apply and recover detail](retopology.md#apply-and-recover-detail)
- <a id="recover-detail-after-remeshing"></a>[Recover detail after remeshing](retopology.md#recover-detail-after-remeshing)

### [Build panels, shells and cuts](construction.md)

- <a id="generate-panels-from-polygon-groups"></a>[Generate panels from polygon groups](construction.md#generate-panels-from-polygon-groups)
- <a id="cut-panel-outlines-into-the-surface"></a>[Cut panel outlines into the surface](construction.md#cut-panel-outlines-into-the-surface)
- <a id="thickness-modifier"></a>[Thickness modifier](construction.md#thickness-modifier)
- <a id="preview-a-shell"></a>[Preview a shell](construction.md#preview-a-shell)
- <a id="apply-the-shell"></a>[Apply the shell](construction.md#apply-the-shell)
- <a id="slice"></a>[Slice](construction.md#slice)
- <a id="trim-away-one-side"></a>[Trim away one side](construction.md#trim-away-one-side)
- <a id="choose-a-cut-result"></a>[Choose a cut result](construction.md#choose-a-cut-result)
- <a id="make-a-bent-or-rounded-path"></a>[Make a bent or rounded path](construction.md#make-a-bent-or-rounded-path)
- <a id="caps-projection-and-undo"></a>[Caps, projection, and undo](construction.md#caps-projection-and-undo)

### [Join or merge submodels](joining.md)

- <a id="join-meshes-locally"></a>[Join meshes locally](joining.md#join-meshes-locally)
- <a id="connect-open-ends-across-a-gap"></a>[Connect open ends across a gap](joining.md#connect-open-ends-across-a-gap)
- <a id="fuse-intersecting-solids"></a>[Fuse intersecting solids](joining.md#fuse-intersecting-solids)
- <a id="remove-enclosed-geometry-from-a-closed-join"></a>[Remove enclosed geometry from a closed join](joining.md#remove-enclosed-geometry-from-a-closed-join)
- <a id="attributes-and-supported-sources"></a>[Attributes and supported sources](joining.md#attributes-and-supported-sources)
- <a id="merge-down"></a>[Merge down](joining.md#merge-down)
