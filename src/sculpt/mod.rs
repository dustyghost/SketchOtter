//! Sculpting data and algorithms, independent of windowing and UI.
mod adaptive;
mod brush;
pub(crate) mod cage;
pub(crate) mod capacity;
mod paint_effect;
pub use paint_effect::{PaintEffect, PaintMode};
mod clay;
pub(crate) mod corners;
mod deformation;
mod detail;
mod geometry;
pub mod material;
mod math;
mod mesh;
pub(crate) mod object_stamp;
mod wire;
pub use material::{Material, PaintChannels};
pub mod layer_snapshots;
mod overlap;
mod polish;
mod project;
mod remesh;
pub mod sculpt_layers;
pub mod shape_snapshots;
mod topology;
#[cfg(test)]
mod topology_benchmarks;
pub use topology::{QuadRemeshAlgorithm, Topology};
mod sculpt_faces;
mod smooth;
mod stamp_normals;
mod subdivision;
mod symmetry;
pub use adaptive::AdaptiveSettings;
pub(crate) use adaptive::{AdaptivePhase, Budget as AdaptiveBudget, Region as AdaptiveRegion};
pub use brush::{Alpha, Brush, BrushIcon, Kind, StrokeMode, validate_brush};
pub use geometry::Geometry;
pub(crate) use geometry::ValidatedGeometry;
pub use math::Vec3;
pub use mesh::{Dab, Mesh};
pub use project::{
    BooleanMethod, BooleanRole, ModelMetadata, OpacityMode, Project, SceneSettings, Submodel,
    ThicknessDirection,
};
pub(crate) use remesh::boolean;
pub use subdivision::{MeshSettings, SmoothedLevel};
pub(crate) use subdivision::{max_triangles, max_vertices};
mod import;
pub use symmetry::{Axis, GuidePlane, Symmetry};
#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests;

mod transform;
pub use transform::Transform;

mod primitive;
pub use primitive::{
    Aperture, Drive, Growth, Head, RidgeProfile, Spiral, SpiralMode, Thread, Valve,
};
pub(crate) use primitive::{Dial, SpiralControl};
pub use primitive::{Primitive, PrimitiveKind};
pub(crate) use primitive::{ShellControl, ValveControl};

mod panels;
mod thickness;
pub use panels::{
    GeneratedPanel, PanelBorder, PanelCutPreview, PanelOptions, PanelPreview, PanelProfile,
    PanelRegion, PanelSelection,
};

mod groups;
pub use groups::{GroupPurpose, VertexGroup, mask_selected};

mod group_transfer;

mod slice;
mod slice_path;
pub use slice::{SliceMode, SliceOptions, SlicePlane};
pub use slice_path::SlicePath;
mod shading;
pub use shading::ShadingSeams;
pub(crate) use shading::{SurfaceShading, SurfaceShadingTopology};

#[cfg(all(test, not(feature = "focused-retopology")))]
mod group_tests;

mod visibility;

pub(crate) mod fusion;
mod merge;
mod mirror;
pub use mirror::MirrorOptions;

#[cfg(all(test, not(feature = "focused-retopology")))]
mod mirror_tests;

mod edges;
pub use edges::{BorderTarget, EdgeEdit};
pub(crate) mod manual;
pub use manual::ink::TopologyDrawing;
mod modeling;
pub(crate) use modeling::FusePreview;
pub use modeling::{
    ComponentBuild, ComponentBuildOptions, ComponentTransform, Construction, ExtrudeContact,
    Extrusion, LoopCut, ModelingSymmetry, TopologyEdit,
};

pub(crate) mod projection;
pub use projection::{ProjectionOptions, ProjectionReport};
pub mod detail_bake;

pub mod alpha;
pub mod texture;
pub mod uv;

pub mod instances;
pub mod path_geometry;
pub mod paths;

mod relaxation;
pub(crate) mod retopology;
pub(crate) use relaxation::RelaxationSurface;
pub use relaxation::{RelaxationOptions, RelaxationReport};

#[cfg(test)]
pub(crate) use relaxation::{inflated_relaxation_fixture, relaxation_fixture};

#[cfg(test)]
mod brush_loop_profile;

#[cfg(test)]
mod stamp_profile;

#[cfg(test)]
pub(crate) mod test_support;

pub(crate) use modeling::{CapOptions, CapStrategy};

pub(crate) mod repair;

#[cfg(all(test, target_os = "linux"))]
pub(crate) use shading::detail_review::MODE as DETAIL_REVIEW_MODE;
