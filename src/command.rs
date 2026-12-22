//! UI intent; execution and file access belong to the application controller.
mod instances;
mod path;
pub(crate) use instances::InstanceCommand;
pub(crate) use path::PathCommand;

use crate::sculpt::{AdaptiveSettings, Brush, Kind, Symmetry};
#[derive(Clone)]
pub(crate) enum PendingAction {
    New,
    Open(String),
    Recover(crate::recovery::Entry),
    Quit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AssetKind {
    Texture,
    ReplaceTexture(u64),
    PaintWorking,
    Reference,
    Alpha,
    TubeSilhouette(Option<u64>),
    Obj,
    Brush,
    BrushLibrary,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProjectOperation {
    Open,
    SaveAs,
    SaveAndContinue,
}

impl ProjectOperation {
    pub(crate) fn is_save(self) -> bool {
        !matches!(self, Self::Open)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileOperation {
    Project(ProjectOperation),
    Import(AssetKind),
    Export(crate::persistence::material_export::ExportFormat),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileAcceptance {
    Choose,
    ConfirmOverwrite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectionResize {
    Grow,
    Shrink,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectionHistoryStep {
    Undo,
    Redo,
}

pub(crate) enum CameraCommand {
    Save(String),
    Update(usize),
    Recall(usize),
    Rename(usize, String),
    Delete(usize),
    Roll(f32),
}

pub(crate) enum Command {
    SculptLayers(crate::document::LayerCommand),
    LayerSnapshot(crate::document::SnapshotCommand),
    ShapeSnapshot(crate::document::ShapeCommand),
    SealHoles,
    DetailBake(crate::ui::detail_bake::BakeCommand),
    Camera(CameraCommand),
    Instances(InstanceCommand),
    Texture(crate::app::textures::TextureCommand),
    ExportTextureMaps(crate::persistence::map_export::Recipe, String),
    CancelTextureMapsExport,
    UvUnwrap(bool, f32),
    UvSeams(bool),
    UvPack(f32),
    UvPackSelected(Vec<usize>, f32),
    UvTransform(Vec<usize>, [f32; 2], f32, f32),
    UvSelect(Vec<usize>),
    UvReplace(Box<crate::sculpt::uv::UvMap>),
    UvRemove(Vec<usize>),
    UvClearMask,
    Path(PathCommand),
    Action(crate::action::Action),
    Request(PendingAction),
    Save,
    BrowseProject(ProjectOperation),
    BrowseTextureExportFolder(bool),
    BrowseAsset(AssetKind),
    NavigateProjectFiles(String),
    AcceptProjectFile(FileAcceptance),
    CancelProjectFile,
    Export,
    BrowseExport(crate::persistence::material_export::ExportFormat),
    CancelExport,
    AssignModelMaterial(crate::sculpt::Material),
    SaveMaterial(crate::sculpt::material::layers::Asset),
    SaveMaterialToLibrary(crate::sculpt::material::layers::Asset),
    RemoveMaterial(u64),
    FillMaterial(Brush),
    FillAllMaterial(Brush),
    OpenProjection,
    OpenPanels,
    OpenFusion,
    DiscoverFusion,
    PreviewFusion,
    ClearFusion,
    ApplyFusion,
    CancelFusion,
    OpenRelaxation,
    OpenRetopology,
    KeepProjectionReference,
    PreviewProjection,
    ClearProjectionPreview,
    ApplyProjection,
    CancelProjection,
    AddReference(eframe::egui::DroppedFile),
    ArrangeReferences(bool),
    PlaceReference(usize, crate::reference::Placement),
    RemoveReference(usize),
    ModelingMode(bool),
    ModelingComponent(crate::viewport::ComponentMode),
    ModelSnap,
    ModelSnapApply,
    ModelSnapCancel,
    ModelSnapRetarget,
    ClearModelSelection,
    ModelResizeSelection(SelectionResize),
    ModelSelectionHistory(SelectionHistoryStep),
    ModelSelectLoop,
    ModelDissolveLoops,
    ModelApply,
    ModelPreviewFuse,
    ModelPreviewBoundary,
    ModelBuildPaths,
    ModelAcceptPaths,
    ModelDiscardPaths,
    ModelApplyBoundary,
    ModelCancelBoundary,
    ModelCompareBoundary,
    ModelRepeat,
    ModelTopology(crate::sculpt::TopologyEdit),
    ModelBoundary,
    GroupModelSelection(crate::document::SelectionGroupEdit),
    Undo,
    Redo,
    ClearMask,
    InvertMask,
    DeleteMasked,
    SplitMasked,
    SplitSelectedFaces,
    SplitDisconnectedIslands,
    SliceTool(bool),
    SelectTool(Option<crate::viewport::SelectionTool>),
    ShowAllFaces,
    InvertVisibility,
    SplitHidden,
    DeleteHidden,
    ConfirmSurfaceEdit(bool),
    SetTemporaryThickness(f32),
    ApplyThickness,
    GrowMask(bool),
    BlurMask,
    SharpenMask,
    MaskIntensity(f32),
    MaskThreshold(f32),
    CreateVertexGroup(String, bool),
    AssignMaskToGroup(usize, bool),
    MaskVertexGroup(usize),
    RenameVertexGroup(usize, String),
    DeleteVertexGroup(usize),
    VertexGroupVisible(usize, bool),
    RequestPrimitive,
    RequestShape(crate::sculpt::Primitive),
    RequestModelingPrimitive,
    ConfirmPrimitive,
    CancelPrimitive,
    UpdatePrimitive(crate::sculpt::Primitive),
    ConvertPrimitive,
    ToggleBooleanResult,
    BooleanResolution(u32),
    BooleanMethod(crate::sculpt::BooleanMethod),
    BakeBoolean,
    SelectSubmodel(usize),
    ToggleXray(Option<usize>),
    EditSubmodel(usize, String, crate::sculpt::ModelMetadata),
    ReorderSubmodel(usize, usize),
    AddGroup(String),
    RemoveGroup(String),
    ReorderGroup(usize, usize),
    GroupVisible(String, bool),
    TransformMode(crate::viewport::TransformMode),
    TransformOperation(crate::viewport::TransformOperation),
    TransformSpace(crate::viewport::TransformSpace),
    RespectTransformMask(bool),
    ResetTransformPivot,
    EditGizmo(bool),
    ResetTransformAxes,
    ResetTransformGizmo,
    DuplicateModel,
    DeleteSubmodel,
    ConfirmDeleteSubmodel(bool),
    MergeDown,
    ExtractMasked,
    ResetView,
    SetPerspective(bool),
    SetFieldOfView(f32),
    ZoomIn,
    ZoomOut,
    SetZoom(f32),
    Subdivide,
    SetMeshLevel(usize),
    DeleteLowerLevels,
    DeleteHigherLevels,
    SetDynamicMesh(bool),
    SetAdaptive(AdaptiveSettings),
    SetRemeshResolution(u32),
    SetRemeshTopology(crate::sculpt::Topology),
    SetQuadRemeshAlgorithm(crate::sculpt::QuadRemeshAlgorithm),
    Remesh,
    CancelMeshJob,
    EditEdges(crate::sculpt::EdgeEdit),
    SetSymmetry(Symmetry),
    Mirror(crate::sculpt::Axis, bool),
    AddBrush(Kind),
    AddAlphaDragBrush,
    DuplicateBrush(usize),
    UpdateBrush(usize, Brush),
    SaveAlpha(Option<usize>, crate::sculpt::alpha::Asset),
    RemoveAlpha(usize),
    UseAlpha(usize, usize),
    ChooseTubeAlpha(Option<u64>, crate::sculpt::instances::tube::ProfileSource),
    ExportAlpha(usize, bool),
    SetStencil(Option<crate::sculpt::alpha::Stencil>),
    AttachStencil,

    SavePreset(usize),
    CaptureBrushIcon(usize),
    ExportIconImage(String, crate::sculpt::BrushIcon),
    ExportBrushLibrary,
    SaveAndContinue,
    DiscardAndContinue,
    CancelPending,
}

impl Command {
    /// Only consecutive updates of the same continuous control share history.
    pub(crate) fn edit_kind(&self) -> Option<crate::document::EditKind> {
        use crate::document::EditKind;
        match self {
            Self::SaveMaterial(asset) => Some(EditKind::Material(asset.id)),
            Self::UpdateBrush(_, brush) => brush.material.primary_asset().map(EditKind::Material),
            Self::UpdatePrimitive(_) => Some(EditKind::Primitive),
            Self::SetTemporaryThickness(_) => Some(EditKind::Thickness),
            Self::MaskIntensity(_) => Some(EditKind::MaskIntensity),
            Self::MaskThreshold(_) => Some(EditKind::MaskThreshold),
            _ => None,
        }
    }
}
