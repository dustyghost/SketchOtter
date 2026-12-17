//! A single explicit export recipe across paint, current bakes and saved images.
use super::{
    map_conventions::ExportTarget,
    texture_set::{self, Format, Output, Preset, Resolution},
};
use crate::sculpt::texture::{Channel, Precision, Texture, baked::BakedImageKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Paint(Channel),
    Bake(BakedImageKind),
}
impl Role {
    pub fn all() -> Vec<Self> {
        Channel::ALL
            .into_iter()
            .map(Self::Paint)
            .chain(
                [
                    BakedImageKind::Normal,
                    BakedImageKind::Displacement,
                    BakedImageKind::AmbientOcclusion,
                    BakedImageKind::Curvature,
                    BakedImageKind::Thickness,
                ]
                .into_iter()
                .map(Self::Bake),
            )
            .collect()
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Paint(c) => c.label(),
            Self::Bake(k) => k.label(),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Paint(Channel::Color) => "base_colour",
            Self::Paint(Channel::Roughness) => "roughness",
            Self::Paint(Channel::Metallic) => "metallic",
            Self::Paint(Channel::Emission) => "emission",
            Self::Paint(Channel::Opacity) => "opacity",
            Self::Bake(BakedImageKind::Normal) => "normal",
            Self::Bake(BakedImageKind::Displacement) => "displacement",
            Self::Bake(BakedImageKind::AmbientOcclusion) => "ambient_occlusion",
            Self::Bake(BakedImageKind::Curvature) => "curvature",
            Self::Bake(BakedImageKind::Thickness) => "thickness",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Missing,
    Assigned(Channel),
    Surface(Channel),
    Saved(u64),
    Current(BakedImageKind),
}
#[derive(Clone, Debug)]
pub struct SourceInfo {
    pub key: Source,
    pub role: Role,
    pub label: String,
    pub dimensions: [u32; 2],
    pub precision: Precision,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputFormat {
    #[default]
    Auto,
    Png16,
    Exr32,
    Png16Copy,
}
impl OutputFormat {
    pub const ALL: [Self; 4] = [Self::Auto, Self::Png16, Self::Exr32, Self::Png16Copy];
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Preserve source precision",
            Self::Png16 => "PNG · 16-bit",
            Self::Exr32 => "EXR · 32-bit float",
            Self::Png16Copy => "PNG · 16-bit export copy (0–1 only)",
        }
    }
    pub fn resolved(self, precision: Precision) -> Format {
        match self {
            Self::Auto if precision == Precision::Float32 => Format::Exr32,
            Self::Exr32 => Format::Exr32,
            _ => Format::Png16,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub role: Role,
    pub enabled: bool,
    pub source: Source,
    pub format: OutputFormat,
    /// Explicit numeric-to-mask remapping; source pixels and metadata are unchanged.
    pub mask_range: Option<[f32; 2]>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PackComponent {
    Constant(f32),
    Map {
        role: Role,
        channel: u8,
        invert: bool,
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub name: String,
    pub rgba: [PackComponent; 4],
    pub size: u32,
    pub format: OutputFormat,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub target: ExportTarget,
    pub filename: String,
    pub maps: Vec<Choice>,
    pub legacy_outputs: Vec<Output>,
    pub packs: Vec<Pack>,
    pub pack_size: u32,
    #[serde(default = "default_surface_size")]
    pub surface_size: u32,
    pub keep_separate: bool,
    pub dielectric_f0: f32,
    pub include_reference: bool,
}
#[derive(Clone, Debug)]
pub struct PlannedFile {
    pub file: String,
    pub dimensions: [u32; 2],
    pub description: String,
}
fn default_surface_size() -> u32 {
    1024
}
impl Recipe {
    pub fn from_legacy(preset: &Preset, infos: &[SourceInfo]) -> Self {
        let mut legacy_outputs = preset.outputs.clone();
        let maps = Role::all()
            .into_iter()
            .map(|role| {
                let assigned = infos.iter().find(|i| {
                    i.role == role && matches!(i.key, Source::Assigned(_) | Source::Current(_))
                });
                let surface = infos
                    .iter()
                    .find(|i| i.role == role && matches!(i.key, Source::Surface(_)));
                let mut format = OutputFormat::Auto;
                if let Role::Paint(channel) = role
                    && let Some(index) = legacy_outputs.iter().position(|o| {
                        o.source == texture_set::Source::Image { channel } && o.name == role.name()
                    })
                {
                    let output = legacy_outputs.remove(index);
                    format = if *preset == Preset::default() && assigned.is_none() {
                        OutputFormat::Auto
                    } else {
                        match output.format {
                            Format::Png16 => OutputFormat::Png16,
                            Format::Exr32 => OutputFormat::Exr32,
                        }
                    };
                }
                Choice {
                    role,
                    enabled: assigned.is_some(),
                    source: assigned.or(surface).map_or(Source::Missing, |i| i.key),
                    format,
                    mask_range: None,
                }
            })
            .collect();
        Self {
            target: ExportTarget::Generic,
            filename: preset.filename.clone(),
            maps,
            legacy_outputs,
            packs: vec![],
            pack_size: 0,
            surface_size: default_surface_size(),
            keep_separate: false,
            dielectric_f0: crate::persistence::map_conventions::dielectric_f0(1.5, 0.5)
                .unwrap_or(crate::persistence::map_conventions::DEFAULT_DIELECTRIC_F0),
            include_reference: false,
        }
    }
    pub fn apply_target(&mut self, target: ExportTarget) {
        self.target = target;
        if target == ExportTarget::Blender {
            for row in &mut self.maps {
                row.format = OutputFormat::Auto;
            }
        }
        if matches!(
            target,
            ExportTarget::Gltf
                | ExportTarget::Unreal
                | ExportTarget::UnityUrpMetallic
                | ExportTarget::SpecularGlossiness
        ) {
            for row in &mut self.maps {
                if matches!(row.role, Role::Paint(_)) {
                    row.format = OutputFormat::Png16Copy;
                }
            }
        }
    }
    pub fn add_orm_pack(&mut self) {
        self.packs.push(Pack {
            name: "orm_custom".into(),
            rgba: [
                PackComponent::Map {
                    role: Role::Bake(BakedImageKind::AmbientOcclusion),
                    channel: 0,
                    invert: false,
                },
                PackComponent::Map {
                    role: Role::Paint(Channel::Roughness),
                    channel: 0,
                    invert: false,
                },
                PackComponent::Map {
                    role: Role::Paint(Channel::Metallic),
                    channel: 0,
                    invert: false,
                },
                PackComponent::Constant(1.),
            ],
            size: 1024,
            format: OutputFormat::Auto,
        });
    }
    pub fn plan(&self, model: &str, infos: &[SourceInfo]) -> Result<Vec<PlannedFile>, String> {
        plan(self, model, infos)
    }
}
fn stem(pattern: &str, model: &str, map: &str) -> Result<String, String> {
    let slug = |name: &str| {
        name.chars()
            .take(64)
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>()
    };
    if pattern.is_empty() || pattern.len() > 100 {
        return Err("Use a filename pattern of 1–100 characters.".into());
    }
    let result = pattern
        .replace("{model}", &slug(model))
        .replace("{map}", map);
    if result.is_empty()
        || result.len() > 180
        || !result
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(
            "Use letters, digits, underscores, hyphens, {model} and {map} in filenames.".into(),
        );
    }
    Ok(result)
}

#[derive(Clone, Copy)]
enum ActionKind {
    Single(usize),
    Orm,
    UnityMetal,
    UnityAo,
    BaseAlpha,
    Diffuse,
    SpecGloss,
    Pack(usize),
}
struct Action {
    name: String,
    dimensions: [u32; 2],
    format: Format,
    kind: ActionKind,
}
fn renderer(recipe: &Recipe) -> bool {
    recipe.target != ExportTarget::Generic
}
fn info(recipe: &Recipe, row: &Choice, infos: &[SourceInfo]) -> Result<SourceInfo, String> {
    if let Some([lo, hi]) = row.mask_range {
        if !lo.is_finite() || !hi.is_finite() || lo >= hi {
            return Err("Mask mapping needs finite black < white values.".into());
        }
    }
    let mut found = infos
        .iter()
        .find(|i| i.key == row.source && i.role == row.role)
        .cloned()
        .ok_or_else(|| format!("Choose an available source for {}.", row.role.label()))?;
    if matches!(row.source, Source::Surface(_))
        || renderer(recipe) && matches!(row.role, Role::Paint(_))
    {
        found.dimensions = [recipe.surface_size; 2];
        found.precision = Precision::Float32;
    }
    if row.mask_range.is_some() {
        found.precision = Precision::U16;
    }
    if found.dimensions.into_iter().any(|v| v == 0 || v > 4096) {
        return Err("Source image dimensions must be1–4096.".into());
    }
    Ok(found)
}
fn enabled(recipe: &Recipe, role: Role) -> bool {
    recipe.maps.iter().any(|r| r.enabled && r.role == role)
}
fn action_plan(recipe: &Recipe, infos: &[SourceInfo]) -> Result<Vec<Action>, String> {
    if !(16..=4096).contains(&recipe.surface_size) {
        return Err("Surface resolution must be16–4096.".into());
    }
    let mut roles = Vec::new();
    for row in &recipe.maps {
        if roles.contains(&row.role) {
            return Err("Each map role can appear only once in the recipe.".into());
        }
        roles.push(row.role);
    }
    let mut actions = Vec::new();
    let paint = |c| Role::Paint(c);
    let ao = Role::Bake(BakedImageKind::AmbientOcclusion);
    let packed_target = matches!(
        recipe.target,
        ExportTarget::Gltf
            | ExportTarget::Unreal
            | ExportTarget::UnityUrpMetallic
            | ExportTarget::SpecularGlossiness
    );
    for (index, row) in recipe.maps.iter().enumerate().filter(|(_, r)| r.enabled) {
        let found = info(recipe, row, infos)?;
        if let Some([lo, hi]) = row.mask_range {
            if !lo.is_finite() || !hi.is_finite() || lo >= hi {
                return Err("Mask mapping needs finite black < white values.".into());
            }
        }
        if row.format == OutputFormat::Png16 && found.precision == Precision::Float32 {
            return Err(format!(
                "{} is float. Choose EXR or an explicit 16-bit export copy.",
                row.role.label()
            ));
        }
        let replaced = packed_target
            && match recipe.target {
                ExportTarget::Gltf => matches!(
                    row.role,
                    Role::Paint(
                        Channel::Color | Channel::Opacity | Channel::Roughness | Channel::Metallic
                    ) | Role::Bake(BakedImageKind::AmbientOcclusion)
                ),
                ExportTarget::Unreal => matches!(
                    row.role,
                    Role::Paint(Channel::Roughness | Channel::Metallic)
                        | Role::Bake(BakedImageKind::AmbientOcclusion)
                ),
                ExportTarget::UnityUrpMetallic => matches!(
                    row.role,
                    Role::Paint(
                        Channel::Color | Channel::Opacity | Channel::Roughness | Channel::Metallic
                    ) | Role::Bake(BakedImageKind::AmbientOcclusion)
                ),
                ExportTarget::SpecularGlossiness => matches!(
                    row.role,
                    Role::Paint(
                        Channel::Color | Channel::Opacity | Channel::Roughness | Channel::Metallic
                    )
                ),
                _ => false,
            };
        if !replaced || recipe.keep_separate {
            actions.push(Action {
                name: if replaced {
                    format!("{}_separate", row.role.name())
                } else {
                    row.role.name().into()
                },
                dimensions: found.dimensions,
                format: row.format.resolved(found.precision),
                kind: ActionKind::Single(index),
            });
        }
    }
    let dimensions = |roles: &[Role]| -> Result<[u32; 2], String> {
        let mut size = 16;
        for role in roles {
            if let Some(row) = recipe.maps.iter().find(|r| r.role == *role && r.enabled) {
                let i = info(recipe, row, infos)?;
                size = size.max(i.dimensions[0]).max(i.dimensions[1]);
            }
        }
        if recipe.pack_size != 0 {
            size = recipe.pack_size;
        }
        if !(16..=4096).contains(&size) {
            return Err("Packed resolution must be16–4096.".into());
        }
        Ok([size; 2])
    };
    let mut add = |name: &str, roles: &[Role], kind| -> Result<(), String> {
        actions.push(Action {
            name: name.into(),
            dimensions: dimensions(roles)?,
            format: Format::Png16,
            kind,
        });
        Ok(())
    };
    if matches!(recipe.target, ExportTarget::Gltf | ExportTarget::Unreal)
        && [ao, paint(Channel::Roughness), paint(Channel::Metallic)]
            .into_iter()
            .any(|r| enabled(recipe, r))
    {
        add(
            "orm",
            &[ao, paint(Channel::Roughness), paint(Channel::Metallic)],
            ActionKind::Orm,
        )?;
    }
    if matches!(
        recipe.target,
        ExportTarget::Gltf | ExportTarget::UnityUrpMetallic
    ) && enabled(recipe, paint(Channel::Color))
    {
        add(
            "base_colour",
            &[paint(Channel::Color), paint(Channel::Opacity)],
            ActionKind::BaseAlpha,
        )?;
    }
    if matches!(
        recipe.target,
        ExportTarget::Gltf | ExportTarget::UnityUrpMetallic
    ) && enabled(recipe, paint(Channel::Opacity))
        && !enabled(recipe, paint(Channel::Color))
    {
        return Err(
            "Enable Base colour to pack the selected opacity into its alpha channel.".into(),
        );
    }
    if recipe.target == ExportTarget::UnityUrpMetallic {
        if enabled(recipe, paint(Channel::Metallic)) || enabled(recipe, paint(Channel::Roughness)) {
            add(
                "metallic_smoothness",
                &[paint(Channel::Metallic), paint(Channel::Roughness)],
                ActionKind::UnityMetal,
            )?;
        }
        if enabled(recipe, ao) {
            add("occlusion", &[ao], ActionKind::UnityAo)?;
        }
    }
    if recipe.target == ExportTarget::SpecularGlossiness {
        if !enabled(recipe, paint(Channel::Color)) {
            return Err("Enable Base colour for specular/glossiness conversion.".into());
        }
        if !recipe.dielectric_f0.is_finite() || !(0. ..=1.).contains(&recipe.dielectric_f0) {
            return Err("Dielectric F0 must be inside0–1.".into());
        }
        let roles = [
            paint(Channel::Color),
            paint(Channel::Opacity),
            paint(Channel::Metallic),
            paint(Channel::Roughness),
        ];
        add("diffuse", &roles, ActionKind::Diffuse)?;
        add("specular_glossiness", &roles, ActionKind::SpecGloss)?;
    }
    for (index, pack) in recipe.packs.iter().enumerate() {
        if !(16..=4096).contains(&pack.size) {
            return Err("Packed resolution must be16–4096.".into());
        }
        for c in pack.rgba {
            match c {
                PackComponent::Constant(v) if !v.is_finite() || !(0. ..=1.).contains(&v) => {
                    return Err("Packed constants must be inside0–1.".into());
                }
                PackComponent::Map { role, channel, .. } => {
                    if channel > 3 {
                        return Err("Packed channel must be0–3.".into());
                    }
                    let row = recipe
                        .maps
                        .iter()
                        .find(|r| r.role == role)
                        .ok_or("Choose a source for the packed map")?;
                    info(recipe, row, infos)?;
                }
                _ => (),
            }
        }
        actions.push(Action {
            name: pack.name.clone(),
            dimensions: [pack.size; 2],
            format: {
                let float = pack.rgba.iter().any(|c| match c {
                    PackComponent::Map { role, .. } => recipe
                        .maps
                        .iter()
                        .find(|r| r.role == *role)
                        .and_then(|r| info(recipe, r, infos).ok())
                        .is_some_and(|i| i.precision == Precision::Float32),
                    _ => false,
                });
                if float && pack.format == OutputFormat::Png16 {
                    return Err(
                        "Packed float inputs need EXR or an explicit16-bit export copy.".into(),
                    );
                }
                pack.format.resolved(if float {
                    Precision::Float32
                } else {
                    Precision::U16
                })
            },
            kind: ActionKind::Pack(index),
        });
    }
    if actions.len() + recipe.legacy_outputs.len() > 32 {
        return Err("Choose at most32 texture outputs per export.".into());
    }
    if actions.is_empty() && recipe.legacy_outputs.is_empty() {
        return Err("Choose at least one available map.".into());
    }
    Ok(actions)
}
fn legacy_plan(
    recipe: &Recipe,
    model: &str,
    infos: &[SourceInfo],
) -> Result<Vec<PlannedFile>, String> {
    let mut files = Vec::new();
    for o in &recipe.legacy_outputs {
        let candidates: Vec<&SourceInfo> = match o.source {
            texture_set::Source::Image { channel } => vec![
                infos
                    .iter()
                    .find(|i| i.key == Source::Assigned(channel))
                    .ok_or_else(|| {
                        format!(
                            "Assign {} before exporting its custom recipe.",
                            channel.label()
                        )
                    })?,
            ],
            texture_set::Source::Asset { id } | texture_set::Source::RawAsset { id } => vec![
                infos
                    .iter()
                    .find(|i| i.key == Source::Saved(id))
                    .ok_or("Custom recipe image is missing")?,
            ],
            texture_set::Source::Packed { rgba } => {
                let mut v = Vec::new();
                for c in rgba {
                    let found = match c {
                        texture_set::Component::Roughness => infos
                            .iter()
                            .find(|i| i.key == Source::Assigned(Channel::Roughness)),
                        texture_set::Component::Metallic => infos
                            .iter()
                            .find(|i| i.key == Source::Assigned(Channel::Metallic)),
                        texture_set::Component::Image { id, .. } => {
                            infos.iter().find(|i| i.key == Source::Saved(id))
                        }
                        texture_set::Component::Constant { .. } => None,
                    };
                    if let Some(i) = found {
                        v.push(i);
                    } else if !matches!(c, texture_set::Component::Constant { .. }) {
                        return Err("Custom packed source is missing.".into());
                    }
                }
                v
            }
        };
        let dims = match o.resolution {
            Resolution::Fixed { width, height } => [width, height],
            Resolution::Native => {
                let d = candidates
                    .first()
                    .map(|i| i.dimensions)
                    .ok_or("Constant-only packing needs explicit dimensions.")?;
                if candidates.iter().any(|i| i.dimensions != d) {
                    return Err(
                        "Custom packed images need matching native sizes or explicit dimensions."
                            .into(),
                    );
                }
                d
            }
        };
        if o.format == Format::Png16
            && !matches!(o.source, texture_set::Source::Packed { .. })
            && candidates.iter().any(|i| i.precision == Precision::Float32)
        {
            return Err("Custom float output needs EXR.".into());
        }
        files.push(PlannedFile {
            file: format!(
                "{}.{}",
                stem(&recipe.filename, model, &o.name)?,
                extension(o.format)
            ),
            dimensions: dims,
            description: "Preserved custom recipe".into(),
        });
    }
    Ok(files)
}
fn extension(format: Format) -> &'static str {
    if format == Format::Exr32 {
        "exr"
    } else {
        "png"
    }
}
fn plan(recipe: &Recipe, model: &str, infos: &[SourceInfo]) -> Result<Vec<PlannedFile>, String> {
    let actions = action_plan(recipe, infos)?;
    let mut files = actions
        .iter()
        .map(|a| {
            Ok(PlannedFile {
                file: format!(
                    "{}.{}",
                    stem(&recipe.filename, model, &a.name)?,
                    extension(a.format)
                ),
                dimensions: a.dimensions,
                description: match a.kind {
                    ActionKind::Single(i) => info(recipe, &recipe.maps[i], infos)?.label,
                    _ => format!(
                        "{} export convention; unchecked scalar channels use neutral defaults",
                        recipe.target.label()
                    ),
                },
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    files.extend(legacy_plan(recipe, model, infos)?);
    let mut seen = std::collections::HashSet::new();
    for f in &files {
        if !seen.insert(f.file.to_lowercase()) {
            return Err(format!("Two outputs would write {}", f.file));
        }
    }
    if recipe.include_reference {
        if !infos
            .iter()
            .any(|i| i.key == Source::Current(BakedImageKind::Normal))
        {
            return Err("A checked current bake is required for the full review package.".into());
        }
        files.push(PlannedFile{file:"detail/bake.json".into(),dimensions:[0;2],description:"Complete original checked review package, including reference geometry and validity; not restricted to selected maps".into()});
    }
    Ok(files)
}

pub struct Snapshot {
    pub model: String,
    pub mesh: crate::sculpt::Mesh,
    pub assigned: Vec<Texture>,
    pub assets: Vec<Texture>,
    pub current: Option<texture_set::DetailBundle>,
}
fn snapshot_infos(snapshot: &Snapshot, recipe: &Recipe) -> Vec<SourceInfo> {
    let mut infos = Vec::new();
    for t in &snapshot.assigned {
        infos.push(SourceInfo {
            key: Source::Assigned(t.channel),
            role: Role::Paint(t.channel),
            label: t.name.clone(),
            dimensions: [t.width, t.height],
            precision: t.pixels.precision(),
        });
    }
    for t in &snapshot.assets {
        infos.push(SourceInfo {
            key: Source::Saved(t.id),
            role: t
                .baked
                .as_ref()
                .map_or(Role::Paint(t.channel), |b| Role::Bake(b.kind)),
            label: t.name.clone(),
            dimensions: [t.width, t.height],
            precision: t.pixels.precision(),
        });
    }
    for c in Channel::ALL {
        infos.push(SourceInfo {
            key: Source::Surface(c),
            role: Role::Paint(c),
            label: format!("Current material {}", c.label()),
            dimensions: [recipe.surface_size; 2],
            precision: Precision::Float32,
        });
    }
    if let Some(d) = &snapshot.current {
        let map = &d.map;
        for kind in [
            BakedImageKind::Normal,
            BakedImageKind::Displacement,
            BakedImageKind::AmbientOcclusion,
            BakedImageKind::Curvature,
            BakedImageKind::Thickness,
        ] {
            let size = match kind {
                BakedImageKind::Normal | BakedImageKind::Displacement => {
                    Some(map.options.capture.size)
                }
                BakedImageKind::AmbientOcclusion => map.ambient.as_ref().map(|m| m.size),
                BakedImageKind::Curvature => map.curvature.as_ref().map(|m| m.size),
                BakedImageKind::Thickness => map.thickness.as_ref().map(|m| m.size),
            };
            if let Some(size) = size {
                infos.push(SourceInfo {
                    key: Source::Current(kind),
                    role: Role::Bake(kind),
                    label: format!("Current {}", kind.label()),
                    dimensions: [size; 2],
                    precision: if kind == BakedImageKind::Normal
                        || kind == BakedImageKind::AmbientOcclusion
                        || kind == BakedImageKind::Displacement
                            && d.settings.precision
                                == crate::sculpt::detail_bake::displacement::Precision::Integer16
                    {
                        Precision::U16
                    } else {
                        Precision::Float32
                    },
                });
            }
        }
    }
    infos
}
fn check(cancel: &dyn Fn() -> bool) -> Result<(), String> {
    if cancel() {
        Err("Texture export cancelled.".into())
    } else {
        Ok(())
    }
}
fn unit(v: f32, label: &str) -> Result<f32, String> {
    if v.is_finite() && (0. ..=1.).contains(&v) {
        Ok(v)
    } else {
        Err(format!(
            "{label} contains values outside0–1; choose EXR/separate maps or an explicit range mapping."
        ))
    }
}
fn needed(recipe: &Recipe) -> Vec<usize> {
    let mut v = Vec::new();
    for (i, r) in recipe.maps.iter().enumerate() {
        if r.enabled
            || recipe.packs.iter().any(|p| {
                p.rgba
                    .iter()
                    .any(|c| matches!(c,PackComponent::Map{role,..}if *role==r.role))
            })
        {
            v.push(i);
        }
    }
    v
}
pub fn export(
    directory: &std::path::Path,
    recipe: &Recipe,
    snapshot: Snapshot,
    cancel: &dyn Fn() -> bool,
) -> Result<std::path::PathBuf, String> {
    use crate::sculpt::texture::{Pixels, bake::BakeOptions};
    use std::sync::Arc;
    check(cancel)?;
    let infos = snapshot_infos(&snapshot, recipe);
    let actions = action_plan(recipe, &infos)?;
    plan(recipe, &snapshot.model, &infos)?;
    let indices = needed(recipe);
    let mut bytes = 0usize;
    for i in &indices {
        let d = info(recipe, &recipe.maps[*i], &infos)?.dimensions;
        bytes = bytes.saturating_add(
            d[0] as usize
                * d[1] as usize
                * if info(recipe, &recipe.maps[*i], &infos)?.precision == Precision::U16 {
                    8
                } else {
                    16
                },
        );
    }
    // Include working encode/resample buffers, derived output copies and a conservative mesh snapshot allowance.
    for a in &actions {
        bytes = bytes.saturating_add(
            a.dimensions[0] as usize
                * a.dimensions[1] as usize
                * if a.format == Format::Png16 { 16 } else { 32 },
        );
    }
    if indices.iter().any(|&i| {
        matches!(recipe.maps[i].source, Source::Surface(_))
            || renderer(recipe) && matches!(recipe.maps[i].role, Role::Paint(_))
    }) {
        bytes = bytes
            .saturating_add(snapshot.mesh.vertices.len().saturating_mul(96))
            .saturating_add(snapshot.mesh.triangles.len().saturating_mul(128))
            .saturating_add(
                snapshot
                    .mesh
                    .materials
                    .len()
                    .saturating_mul(std::mem::size_of::<crate::sculpt::Material>()),
            );
    }
    for f in legacy_plan(recipe, &snapshot.model, &infos)? {
        bytes = bytes.saturating_add(f.dimensions[0] as usize * f.dimensions[1] as usize * 32);
    }
    if recipe.include_reference {
        bytes = bytes.saturating_add(256 * 1024 * 1024);
    }
    if bytes > 768 * 1024 * 1024 {
        return Err("Export needs more than768MiB working memory; reduce resolution or export fewer maps together.".into());
    }
    let mut current_images = Vec::new();
    if indices
        .iter()
        .any(|&i| matches!(recipe.maps[i].source, Source::Current(_)))
    {
        let d = snapshot
            .current
            .as_ref()
            .ok_or("Checked bake is no longer available")?;
        let selected = |k| {
            indices
                .iter()
                .any(|&i| recipe.maps[i].source == Source::Current(k))
        };
        current_images = crate::sculpt::texture::baked::images(
            &d.map,
            d.settings,
            &snapshot.model,
            &d.source_description,
            crate::sculpt::texture::baked::Selection {
                normal: selected(BakedImageKind::Normal),
                displacement: selected(BakedImageKind::Displacement),
                ambient_occlusion: selected(BakedImageKind::AmbientOcclusion),
                curvature: selected(BakedImageKind::Curvature),
                thickness: selected(BakedImageKind::Thickness),
            },
        )?;
    }
    let mut selected = Vec::<(Role, Texture)>::new();
    let mut provenance = Vec::new();
    for i in indices {
        check(cancel)?;
        let row = &recipe.maps[i];
        let original = match row.source {
            Source::Assigned(c) => snapshot.assigned.iter().find(|t| t.channel == c).cloned(),
            Source::Saved(id) => snapshot.assets.iter().find(|t| t.id == id).cloned(),
            Source::Current(k) => current_images
                .iter()
                .find(|t| t.baked.as_ref().is_some_and(|b| b.kind == k))
                .cloned(),
            Source::Surface(_) => None,
            Source::Missing => return Err("Choose an available source".into()),
        };
        let capture = matches!(row.source, Source::Surface(_))
            || renderer(recipe) && matches!(row.role, Role::Paint(_));
        let mut t = if capture {
            let Role::Paint(channel) = row.role else {
                return Err("Only paint channels can capture the material surface".into());
            };
            let mut mesh = snapshot.mesh.clone();
            if let Some(image) = &original {
                mesh.uv.textures.retain(|t| t.channel != channel);
                mesh.uv.textures.push(image.clone());
            }
            mesh.bake_texture_channels(
                &[channel],
                BakeOptions {
                    size: recipe.surface_size,
                    precision: Precision::Float32,
                    preserve_existing: false,
                    composite: true,
                },
                cancel,
                &|_| {},
            )?
            .remove(0)
        } else {
            original.clone().ok_or("Selected image is missing")?
        };
        t.validate()?;
        provenance.push(serde_json::json!({"role":row.role,"source":row.source,"original_bake":t.baked,"source_units":t.baked.as_ref().and_then(|b|b.units()),"value_meaning":t.baked.as_ref().map(|b|b.meaning()),"output_units":if row.mask_range.is_some(){Some("unitless 0–1 mask")}else{t.baked.as_ref().and_then(|b|b.units())},"mask_range":row.mask_range,"captured_material":capture}));
        t.id = Texture::new_id();
        t.exchange = None;
        if let Some([lo, hi]) = row.mask_range {
            let mut p = Vec::with_capacity(t.pixels.len());
            for pixel in 0..t.width as usize * t.height as usize {
                if pixel % 1024 == 0 {
                    check(cancel)?;
                }
                let s = t.pixels.pixel(pixel);
                let value = ((s[0] - lo) / (hi - lo)).clamp(0., 1.);
                let v = (value * 65535.).round() as u16;
                p.extend([v, v, v, (s[3] * 65535.).round() as u16]);
            }
            t.pixels = Pixels::U16(Arc::new(p));
            t.baked = None;
            t.channel = Channel::Opacity;
            t.profile.clear();
        }
        if let Some(meta) = &mut t.baked {
            if meta.kind == BakedImageKind::Normal {
                if let (Some(from), Some(to)) =
                    (meta.normal_orientation, recipe.target.normal_orientation())
                {
                    if from != to {
                        match &mut t.pixels {
                            Pixels::U16(p) => {
                                for (index, px) in Arc::make_mut(p).chunks_exact_mut(4).enumerate()
                                {
                                    if index % 1024 == 0 {
                                        check(cancel)?;
                                    }
                                    let value = [px[0], px[1], px[2], px[3]];
                                    px.copy_from_slice(&super::map_conventions::orient_normal_u16(
                                        value, from, to,
                                    ));
                                }
                            }
                            Pixels::Float32(p) => {
                                for (index, px) in Arc::make_mut(p).chunks_exact_mut(4).enumerate()
                                {
                                    if index % 1024 == 0 {
                                        check(cancel)?;
                                    }
                                    let value = [px[0], px[1], px[2], px[3]];
                                    px.copy_from_slice(
                                        &super::map_conventions::orient_normal_float(
                                            value, from, to,
                                        )?,
                                    );
                                }
                            }
                        }
                        meta.normal_orientation = Some(to);
                    }
                }
            }
        }
        selected.push((row.role, t));
    }
    let scalar =
        |role: Role, x: usize, y: usize, d: [u32; 2], fallback: f32| -> Result<f32, String> {
            let t = selected
                .iter()
                .find(|(r, _)| *r == role && enabled(recipe, *r));
            let v = t.map_or(fallback, |(_, t)| {
                crate::sculpt::texture::bake::resample_raw(t, x, y, d[0], d[1])
            });
            unit(v, role.label())
        };
    let mut pool = snapshot.assigned.clone();
    let mut outputs = Vec::new();
    let mut outputmeta = Vec::new();
    for action in &actions {
        check(cancel)?;
        let mut image = match action.kind {
            ActionKind::Single(index) => selected
                .iter()
                .find(|(role, _)| *role == recipe.maps[index].role)
                .ok_or("Selected map missing")?
                .1
                .clone(),
            _ => {
                let mut pixels = Vec::with_capacity(
                    action.dimensions[0] as usize * action.dimensions[1] as usize * 4,
                );
                for y in 0..action.dimensions[1] as usize {
                    check(cancel)?;
                    for x in 0..action.dimensions[0] as usize {
                        let s = |r, f| scalar(r, x, y, action.dimensions, f);
                        let base = || -> Result<[f32; 3], String> {
                            let t = &selected
                                .iter()
                                .find(|(r, _)| {
                                    *r == Role::Paint(Channel::Color) && enabled(recipe, *r)
                                })
                                .ok_or("Enable Base colour")?
                                .1;
                            let p = crate::sculpt::texture::bake::resample(
                                t,
                                x,
                                y,
                                action.dimensions[0],
                                action.dimensions[1],
                            );
                            Ok([p[0], p[1], p[2]])
                        };
                        let value = match action.kind {
                            ActionKind::Orm => super::map_conventions::pack_orm(
                                s(Role::Bake(BakedImageKind::AmbientOcclusion), 1.)?,
                                s(Role::Paint(Channel::Roughness), 1.)?,
                                s(Role::Paint(Channel::Metallic), 0.)?,
                            )?,
                            ActionKind::UnityMetal => {
                                super::map_conventions::pack_unity_metallic_smoothness(
                                    s(Role::Paint(Channel::Metallic), 0.)?,
                                    s(Role::Paint(Channel::Roughness), 1.)?,
                                )?
                            }
                            ActionKind::UnityAo => super::map_conventions::pack_unity_occlusion(
                                s(Role::Bake(BakedImageKind::AmbientOcclusion), 1.)?,
                            )?,
                            ActionKind::BaseAlpha => super::map_conventions::base_with_opacity(
                                base()?,
                                s(Role::Paint(Channel::Opacity), 1.)?,
                            )?,
                            ActionKind::Diffuse | ActionKind::SpecGloss => {
                                let converted = super::map_conventions::metal_rough_to_spec_gloss(
                                    base()?,
                                    s(Role::Paint(Channel::Metallic), 0.)?,
                                    s(Role::Paint(Channel::Roughness), 1.)?,
                                    s(Role::Paint(Channel::Opacity), 1.)?,
                                    recipe.dielectric_f0,
                                )?;
                                if matches!(action.kind, ActionKind::Diffuse) {
                                    [
                                        converted.diffuse[0],
                                        converted.diffuse[1],
                                        converted.diffuse[2],
                                        converted.opacity,
                                    ]
                                } else {
                                    [
                                        converted.specular[0],
                                        converted.specular[1],
                                        converted.specular[2],
                                        converted.glossiness,
                                    ]
                                }
                            }
                            ActionKind::Pack(index) => {
                                let mut v = [0.; 4];
                                for (c, component) in recipe.packs[index].rgba.iter().enumerate() {
                                    v[c] = match *component {
                                        PackComponent::Constant(v) => v,
                                        PackComponent::Map {
                                            role,
                                            channel,
                                            invert,
                                        } => {
                                            let t = &selected
                                                .iter()
                                                .find(|(r, _)| *r == role)
                                                .ok_or("Packed map source missing")?
                                                .1;
                                            let v = texture_set::resample_component(
                                                t,
                                                x,
                                                y,
                                                action.dimensions[0],
                                                action.dimensions[1],
                                                channel as usize,
                                            );
                                            if invert { 1. - v } else { v }
                                        }
                                    };
                                }
                                v
                            }
                            _ => unreachable!(),
                        };
                        pixels.extend(value);
                    }
                }
                let mut t = Texture::new_with_precision(
                    Channel::Opacity,
                    16,
                    &Default::default(),
                    Precision::Float32,
                )?;
                t.width = action.dimensions[0];
                t.height = action.dimensions[1];
                t.pixels = Pixels::Float32(Arc::new(pixels));
                t.channel = if matches!(
                    action.kind,
                    ActionKind::BaseAlpha | ActionKind::Diffuse | ActionKind::SpecGloss
                ) {
                    Channel::Color
                } else {
                    Channel::Opacity
                };
                t
            }
        };
        image.id = Texture::new_id();
        image.name = action.name.clone();
        let original_metadata = image.baked.clone();
        if action.format == Format::Png16 && image.pixels.precision() == Precision::Float32 {
            let allow = match action.kind {
                ActionKind::Single(i) => {
                    recipe.maps[i].format == OutputFormat::Png16Copy
                        || recipe.maps[i].mask_range.is_some()
                }
                _ => true,
            };
            if !allow {
                return Err(format!(
                    "{} needs EXR or explicit PNG export copy.",
                    action.name
                ));
            }
            let mut data = Vec::with_capacity(image.pixels.len());
            for i in 0..image.width as usize * image.height as usize {
                if i % 1024 == 0 {
                    check(cancel)?;
                }
                let mut p = image.pixels.pixel(i);
                for v in &mut p {
                    unit(*v, &action.name)?;
                }
                if image.is_colour() {
                    for v in &mut p[..3] {
                        *v = crate::sculpt::material::linear_to_srgb(*v);
                    }
                }
                data.extend(p.map(|v| (v * 65535.).round() as u16));
            }
            image.pixels = Pixels::U16(Arc::new(data));
            if image.baked.is_some() {
                image.baked = None;
                image.channel = Channel::Opacity;
            }
        }
        image.validate()?;
        outputmeta.push(serde_json::json!({"name":action.name,"bake":original_metadata,"dimensions":action.dimensions}));
        outputs.push(Output {
            name: action.name.clone(),
            source: if !matches!(action.kind, ActionKind::Single(_)) || matches!(action.kind,ActionKind::Single(i) if recipe.maps[i].mask_range.is_some() || matches!(recipe.maps[i].role,Role::Bake(_))) {texture_set::Source::RawAsset{id:image.id}} else {texture_set::Source::Asset { id: image.id }},
            format: action.format,
            resolution: Resolution::Native,
        });
        pool.push(image);
    }
    // Preserve explicit legacy sources, but never let an unrelated saved colour fill a missing assigned channel.
    legacy_plan(recipe, &snapshot.model, &infos)?;
    for o in &recipe.legacy_outputs {
        match o.source {
            texture_set::Source::Asset { id } | texture_set::Source::RawAsset { id } => {
                if !pool.iter().any(|t| t.id == id) {
                    pool.push(
                        snapshot
                            .assets
                            .iter()
                            .find(|t| t.id == id)
                            .ok_or("Custom saved image missing")?
                            .clone(),
                    );
                }
            }
            texture_set::Source::Packed { rgba } => {
                for c in rgba {
                    if let texture_set::Component::Image { id, .. } = c {
                        if !pool.iter().any(|t| t.id == id) {
                            pool.push(
                                snapshot
                                    .assets
                                    .iter()
                                    .find(|t| t.id == id)
                                    .ok_or("Custom packed image missing")?
                                    .clone(),
                            );
                        }
                    }
                }
            }
            _ => (),
        }
    }
    outputs.extend(recipe.legacy_outputs.clone());
    let preset = Preset {
        filename: recipe.filename.clone(),
        outputs,
    };
    let mut prepared = texture_set::prepare(
        directory,
        &snapshot.model,
        &preset,
        &pool,
        if recipe.include_reference {
            snapshot.current.as_ref()
        } else {
            None
        },
        cancel,
    )?;
    prepared.annotate("workflow",serde_json::json!({"target":recipe.target,"instructions":recipe.target.instructions(),"dielectric_f0":recipe.dielectric_f0,"sources":provenance,"outputs":outputmeta,"surface_resolution":recipe.surface_size,"opacity_cutoff":0.5,"unchecked_scalar_defaults":{"ambient_occlusion":1,"roughness":1,"metallic":0,"opacity":1}}));
    check(cancel)?;
    prepared.finish()?;
    Ok(directory.to_path_buf())
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{
        Material,
        texture::{Pixels, baked::BakedImage},
    };
    use std::{path::PathBuf, sync::Arc};
    fn directory(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!("map-export-{label}-{}", Texture::new_id()))
    }
    fn snapshot(material: Material) -> Snapshot {
        let mut mesh = crate::sculpt::detail_bake::tests::plane(0.);
        mesh.materials = vec![material; mesh.vertices.len()];
        Snapshot {
            model: "Review".into(),
            mesh,
            assigned: vec![],
            assets: vec![],
            current: None,
        }
    }
    fn recipe(snapshot: &Snapshot) -> Recipe {
        let preset = Preset {
            filename: "{model}_{map}".into(),
            outputs: vec![],
        };
        Recipe::from_legacy(
            &preset,
            &snapshot_infos(
                snapshot,
                &Recipe {
                    target: ExportTarget::Generic,
                    filename: preset.filename.clone(),
                    maps: vec![],
                    legacy_outputs: vec![],
                    packs: vec![],
                    pack_size: 16,
                    surface_size: 16,
                    keep_separate: false,
                    dielectric_f0: crate::persistence::map_conventions::dielectric_f0(1.5, 0.5)
                        .unwrap_or(crate::persistence::map_conventions::DEFAULT_DIELECTRIC_F0),
                    include_reference: false,
                },
            ),
        )
    }
    fn row(recipe: &mut Recipe, role: Role, source: Source) {
        let r = recipe.maps.iter_mut().find(|r| r.role == role).unwrap();
        r.enabled = true;
        r.source = source;
        r.format = OutputFormat::Auto;
    }
    fn baked(kind: BakedImageKind, size: u32, value: f32) -> Texture {
        let mut t = Texture::new(Channel::Color, size, &Default::default()).unwrap();
        t.pixels = Pixels::U16(Arc::new(
            [(value * 65535.).round() as u16; 4].repeat((size * size) as usize),
        ));
        for p in Arc::make_mut(match &mut t.pixels {
            Pixels::U16(p) => p,
            _ => unreachable!(),
        })
        .chunks_exact_mut(4)
        {
            p[3] = 65535;
        }
        t.baked = Some(BakedImage {
            kind,
            target: "Review".into(),
            source: "Detailed source".into(),
            normal_orientation: if kind == BakedImageKind::Normal {
                Some(crate::sculpt::detail_bake::normals::NormalOrientation::OpenGl)
            } else {
                None
            },
            displacement: None,
        });
        t
    }
    #[test]
    fn unified_export_mixed_saved_and_assigned_pixels_collision_cancel_and_plan() {
        let mut s = snapshot(Default::default());
        let colour = Texture::new(
            Channel::Color,
            16,
            &Material::from_srgb([0.3, 0.5, 0.7], 0.4, 0.),
        )
        .unwrap();
        let normal = baked(BakedImageKind::Normal, 16, 0.25);
        let source = normal.clone();
        s.assigned.push(colour.clone());
        s.assets.push(normal.clone());
        let mut r = recipe(&s);
        row(
            &mut r,
            Role::Paint(Channel::Color),
            Source::Assigned(Channel::Color),
        );
        row(
            &mut r,
            Role::Bake(BakedImageKind::Normal),
            Source::Saved(normal.id),
        );
        let planned = r.plan("Review", &snapshot_infos(&s, &r)).unwrap();
        assert_eq!(planned.len(), 2);
        let out = directory("mixed");
        export(&out, &r, s, &|| false).unwrap();
        assert_eq!(
            image::open(out.join("Review_base_colour.png"))
                .unwrap()
                .to_rgba16()
                .as_raw(),
            colour.pixels.u16()
        );
        assert_eq!(
            image::open(out.join("Review_normal.png"))
                .unwrap()
                .to_rgba16()
                .as_raw(),
            normal.pixels.u16()
        );
        assert_eq!(normal, source);
        for f in planned {
            assert!(out.join(f.file).is_file());
        }
        let old = std::fs::read(out.join("textures.json")).unwrap();
        let mut again = snapshot(Default::default());
        again.assigned = vec![colour];
        again.assets = vec![normal];
        assert!(export(&out, &r, again, &|| false).is_err());
        assert_eq!(std::fs::read(out.join("textures.json")).unwrap(), old);
        let cancelled = directory("cancelled");
        assert!(export(&cancelled, &r, snapshot(Default::default()), &|| true).is_err());
        assert!(!cancelled.exists());
        std::fs::remove_dir_all(out).unwrap();
    }

    #[test]
    fn unified_export_current_bake_reference_bundle_matches_plan_and_cancels_created_output() {
        let mut s = snapshot(Default::default());
        let target = crate::sculpt::detail_bake::tests::plane(0.);
        let source = crate::sculpt::detail_bake::tests::plane(0.05);
        let mut options = crate::sculpt::detail_bake::normals::NormalBakeOptions::default();
        options.capture.size = 16;
        let map = target
            .bake_normal_map(&source, options, &|| false, &|_| {})
            .unwrap();
        s.current = Some(texture_set::DetailBundle {
            target,
            map: Arc::new(map),
            settings: Default::default(),
            source_description: "Detailed source".into(),
        });
        let mut r = recipe(&s);
        r.include_reference = true;
        row(
            &mut r,
            Role::Bake(BakedImageKind::Normal),
            Source::Current(BakedImageKind::Normal),
        );
        let plan = r.plan("Review", &snapshot_infos(&s, &r)).unwrap();
        let out = directory("current");
        export(&out, &r, s, &|| false).unwrap();
        for p in plan {
            assert!(out.join(p.file).is_file());
        }
        assert!(out.join("detail/target.obj").is_file());
        assert!(out.join("detail/validity.png").is_file());
        std::fs::remove_dir_all(out).unwrap();
        let mut s = snapshot(Default::default());
        let image = Texture::new(Channel::Roughness, 16, &Default::default()).unwrap();
        s.assigned.push(image);
        let mut r = recipe(&s);
        row(
            &mut r,
            Role::Paint(Channel::Roughness),
            Source::Assigned(Channel::Roughness),
        );
        let out = directory("late-cancel");
        assert!(export(&out, &r, s, &|| out.exists()).is_err());
        assert!(!out.exists(), "cancelled created output must be cleaned");
    }
    #[test]
    fn unified_export_gltf_orm_resamples_ao_and_captures_material_under_paint_coverage() {
        let material = Material {
            base_color: [0.2, 0.4, 0.8],
            roughness: 0.4,
            metallic: 0.8,
            opacity: 0.25,
            ..Default::default()
        };
        let mut s = snapshot(material);
        let mut rough = Texture::new(Channel::Roughness, 16, &Default::default()).unwrap();
        for p in Arc::make_mut(match &mut rough.pixels {
            Pixels::U16(p) => p,
            _ => unreachable!(),
        })
        .chunks_exact_mut(4)
        {
            p.copy_from_slice(&[58982, 58982, 58982, 0]);
        }
        let before = rough.clone();
        s.mesh.uv.textures.push(rough.clone());
        s.assigned.push(rough);
        let ao = baked(BakedImageKind::AmbientOcclusion, 32, 0.2);
        s.assets.push(ao.clone());
        let mut r = recipe(&s);
        r.surface_size = 16;
        r.pack_size = 16;
        row(
            &mut r,
            Role::Paint(Channel::Color),
            Source::Surface(Channel::Color),
        );
        row(
            &mut r,
            Role::Paint(Channel::Opacity),
            Source::Surface(Channel::Opacity),
        );
        row(
            &mut r,
            Role::Paint(Channel::Roughness),
            Source::Assigned(Channel::Roughness),
        );
        row(
            &mut r,
            Role::Paint(Channel::Metallic),
            Source::Surface(Channel::Metallic),
        );
        row(
            &mut r,
            Role::Bake(BakedImageKind::AmbientOcclusion),
            Source::Saved(ao.id),
        );
        r.apply_target(ExportTarget::Gltf);
        let plan = r.plan("Review", &snapshot_infos(&s, &r)).unwrap();
        assert!(plan.iter().all(|p| p.dimensions == [16; 2]));
        let out = directory("gltf");
        export(&out, &r, s, &|| false).unwrap();
        let orm = image::open(out.join("Review_orm.png")).unwrap().to_rgba16();
        let p = orm.get_pixel(8, 8).0;
        for (v, want) in p.into_iter().zip([0.2, 0.4, 0.8, 1.]) {
            assert!((v as f32 / 65535. - want).abs() < 0.00004);
        }
        let base = image::open(out.join("Review_base_colour.png"))
            .unwrap()
            .to_rgba16();
        assert!((base.get_pixel(8, 8).0[3] as f32 / 65535. - 0.25).abs() < 0.00004);
        assert_eq!(
            before.pixels.u16()[3],
            0,
            "original paint coverage unchanged"
        );
        for f in plan {
            assert!(out.join(f.file).is_file());
        }
        std::fs::remove_dir_all(out).unwrap();
    }
    #[test]
    fn unified_export_packed_exr_retains_independent_alpha_and_zero_alpha_rgb() {
        let mut s = snapshot(Default::default());
        let mut t = Texture::new_with_precision(
            Channel::Roughness,
            16,
            &Default::default(),
            Precision::Float32,
        )
        .unwrap();
        t.pixels = Pixels::Float32(Arc::new([0.8, 0.8, 0.8, 0.25].repeat(256)));
        s.assets.push(t.clone());
        let mut r = recipe(&s);
        r.maps
            .iter_mut()
            .find(|r| r.role == Role::Paint(Channel::Roughness))
            .unwrap()
            .source = Source::Saved(t.id);
        for (name, alpha) in [("packed", 0.25), ("zero", 0.)] {
            r.packs.push(Pack {
                name: name.into(),
                rgba: [
                    PackComponent::Map {
                        role: Role::Paint(Channel::Roughness),
                        channel: 0,
                        invert: false,
                    },
                    PackComponent::Constant(0.4),
                    PackComponent::Constant(0.2),
                    PackComponent::Constant(alpha),
                ],
                size: 16,
                format: OutputFormat::Exr32,
            });
        }
        let out = directory("independent-alpha");
        export(&out, &r, s, &|| false).unwrap();
        for (name, alpha) in [("packed", 0.25), ("zero", 0.)] {
            let pixels = image::open(out.join(format!("Review_{name}.exr")))
                .unwrap()
                .to_rgba32f();
            assert_eq!(pixels.get_pixel(8, 8).0, [0.8, 0.4, 0.2, alpha]);
        }
        assert_eq!(t.pixels.pixel(0), [0.8, 0.8, 0.8, 0.25]);
        std::fs::remove_dir_all(out).unwrap();
    }
    #[test]
    fn unified_export_specular_glossiness_matches_independent_conversion_values() {
        let material = Material {
            base_color: [0.6, 0.4, 0.2],
            metallic: 1.,
            roughness: 0.25,
            opacity: 0.5,
            ..Default::default()
        };
        let s = snapshot(material);
        let mut r = recipe(&s);
        r.surface_size = 16;
        r.pack_size = 16;
        for c in [
            Channel::Color,
            Channel::Roughness,
            Channel::Metallic,
            Channel::Opacity,
        ] {
            row(&mut r, Role::Paint(c), Source::Surface(c));
        }
        r.apply_target(ExportTarget::SpecularGlossiness);
        let out = directory("specgloss");
        export(&out, &r, s, &|| false).unwrap();
        let diffuse = image::open(out.join("Review_diffuse.png"))
            .unwrap()
            .to_rgba16()
            .get_pixel(8, 8)
            .0;
        assert_eq!(&diffuse[..3], &[0, 0, 0]);
        assert!((diffuse[3] as f32 / 65535. - 0.5).abs() < 0.00004);
        let spec = image::open(out.join("Review_specular_glossiness.png"))
            .unwrap()
            .to_rgba16()
            .get_pixel(8, 8)
            .0;
        for (v, linear) in spec[..3].iter().zip([0.6, 0.4, 0.2]) {
            assert!(
                (*v as f32 / 65535. - crate::sculpt::material::linear_to_srgb(linear)).abs()
                    < 0.00004
            );
        }
        assert!((spec[3] as f32 / 65535. - 0.75).abs() < 0.00004);
        std::fs::remove_dir_all(out).unwrap();
    }
    #[test]
    fn unified_export_unreal_flips_only_export_normal_and_default_surface_recipe_repairs_precision()
    {
        let mut s = snapshot(Default::default());
        let normal = baked(BakedImageKind::Normal, 16, 0.25);
        let original = normal.pixels.u16()[1];
        s.assets.push(normal.clone());
        let mut r = recipe(&s);
        row(
            &mut r,
            Role::Bake(BakedImageKind::Normal),
            Source::Saved(normal.id),
        );
        r.apply_target(ExportTarget::Unreal);
        let out = directory("normal-y");
        export(&out, &r, s, &|| false).unwrap();
        let raw = image::open(out.join("Review_normal.png"))
            .unwrap()
            .to_rgba16();
        assert_eq!(raw.get_pixel(0, 0).0[1], 65535 - original);
        assert_eq!(normal.pixels.u16()[1], original);
        std::fs::remove_dir_all(out).unwrap();
        let s = snapshot(Default::default());
        let mut infos = snapshot_infos(&s, &r);
        let mut initial = Recipe::from_legacy(&Default::default(), &infos);
        let colour = initial
            .maps
            .iter_mut()
            .find(|m| m.role == Role::Paint(Channel::Color))
            .unwrap();
        assert_eq!(colour.format, OutputFormat::Auto);
        colour.enabled = true;
        initial.surface_size = 16;
        infos = snapshot_infos(&s, &initial);
        assert!(initial.plan("Review", &infos).is_ok());
    }
}
