//! One explicit source checklist, destination and output plan.
use super::*;
use crate::{
    persistence::{
        map_conventions::ExportTarget,
        map_export::{Choice, OutputFormat, PackComponent, Recipe, Role, Source, SourceInfo},
        texture_set::Format,
    },
    sculpt::{
        detail_bake::{displacement, normals::NormalMap},
        texture::{Channel, Precision, baked::BakedImageKind},
    },
};
#[derive(Default)]
pub(crate) struct Controls {
    pub busy: bool,
    pub notice: String,
    pub recipe: Option<Recipe>,
    known_current: Vec<Role>,
    unresolved_current: Vec<Role>,
}

/// Descriptors borrow no pixel buffers. A saved map is never automatically
/// substituted for a missing current bake or an unrelated model's image.
pub(crate) fn source_infos(
    document: &Document,
    candidate: Option<&NormalMap>,
    displacement_settings: displacement::Settings,
    surface_size: u32,
) -> Vec<SourceInfo> {
    let mut infos = Vec::new();
    let mesh = document.mesh();
    for image in &mesh.uv.textures {
        if image.is_paintable() {
            infos.push(SourceInfo {
                key: Source::Assigned(image.channel),
                role: Role::Paint(image.channel),
                label: format!("Assigned: {}", image.name),
                dimensions: [image.width, image.height],
                precision: image.pixels.precision(),
            });
        }
    }
    if mesh.uv.current(mesh)
        && (0..mesh.triangles.len()).any(|f| mesh.face_visible(f) && mesh.uv.mapped(f))
    {
        for channel in Channel::ALL {
            infos.push(SourceInfo {
                key: Source::Surface(channel),
                role: Role::Paint(channel),
                label: "Capture current material surface".into(),
                dimensions: [surface_size; 2],
                precision: Precision::Float32,
            });
        }
    }
    for image in document.texture_assets() {
        let role = image
            .baked
            .as_ref()
            .map_or(Role::Paint(image.channel), |b| Role::Bake(b.kind));
        let origin = image
            .baked
            .as_ref()
            .map_or(String::new(), |b| format!(" · {}", b.target));
        infos.push(SourceInfo {
            key: Source::Saved(image.id),
            role,
            label: format!("Library: {}{origin}", image.name),
            dimensions: [image.width, image.height],
            precision: image.pixels.precision(),
        });
    }
    if let Some(map) = candidate {
        let size = map.options.capture.size;
        let mut add = |kind, size, precision| {
            infos.push(SourceInfo {
                key: Source::Current(kind),
                role: Role::Bake(kind),
                label: "Current reviewed bake".into(),
                dimensions: [size; 2],
                precision,
            })
        };
        add(BakedImageKind::Normal, size, Precision::U16);
        add(
            BakedImageKind::Displacement,
            size,
            if displacement_settings.precision == displacement::Precision::Integer16 {
                Precision::U16
            } else {
                Precision::Float32
            },
        );
        if let Some(ao) = &map.ambient {
            add(BakedImageKind::AmbientOcclusion, ao.size, Precision::U16);
        }
        if let Some(curvature) = &map.curvature {
            add(
                BakedImageKind::Curvature,
                curvature.size,
                Precision::Float32,
            );
        }
        if let Some(thickness) = &map.thickness {
            add(
                BakedImageKind::Thickness,
                thickness.size,
                Precision::Float32,
            );
        }
    }
    infos
}
impl UiState {
    pub(crate) fn texture_export_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        let surface_size = self
            .texture_export
            .recipe
            .as_ref()
            .or(self.preferences.texture_bundle_preset.as_ref())
            .map_or(1024, |recipe| recipe.surface_size);
        let mut infos = source_infos(
            document,
            self.detail_bake.candidate.as_deref(),
            self.detail_bake.displacement,
            surface_size,
        );
        let model = document.model(document.active_model_index()).unwrap();
        ui.heading(format!("Export textures for {}", model.name));
        ui.weak("Choose each map's source, review the files, then export one set. Library images remain independent snapshots.");
        if self.texture_export.recipe.is_none() {
            self.texture_export.recipe = Some(
                self.preferences
                    .texture_bundle_preset
                    .clone()
                    .unwrap_or_else(|| {
                        Recipe::from_legacy(&self.preferences.texture_set_preset, &infos)
                    }),
            );
        }
        let busy = self.texture_export.busy || self.uv.texture_set_busy;
        if let Some(map) = self.detail_bake.candidate.clone() {
            ui.add_enabled_ui(!busy, |ui| {
                super::detail_bake::saved_map_controls(&mut self.detail_bake, &map, ui, commands);
            });
        }
        if ui.button("Bake maps…").clicked() {
            commands.push(Command::Action(Action::OpenBakeMaps));
        }
        let current_roles: Vec<_> = infos
            .iter()
            .filter(|i| matches!(i.key, Source::Current(_)))
            .map(|i| i.role)
            .collect();
        let fresh_roles: Vec<_> = current_roles
            .iter()
            .copied()
            .filter(|r| !self.texture_export.known_current.contains(r))
            .collect();
        let unresolved = self.texture_export.unresolved_current.clone();
        self.texture_export.known_current = current_roles;
        let recipe = self.texture_export.recipe.as_mut().unwrap();
        for row in &mut recipe.maps {
            if fresh_roles.contains(&row.role)
                && (row.source == Source::Missing || unresolved.contains(&row.role))
                && let Some(info) = infos
                    .iter()
                    .find(|i| i.role == row.role && matches!(i.key, Source::Current(_)))
            {
                row.source = info.key;
                row.enabled = true;
            }
        }
        self.texture_export.unresolved_current = recipe
            .maps
            .iter()
            .filter(|row| {
                matches!(row.source, Source::Current(_))
                    && !infos
                        .iter()
                        .any(|i| i.role == row.role && i.key == row.source)
            })
            .map(|row| row.role)
            .collect();
        // Ensure preferences from an earlier version expose newly supported roles.
        for role in Role::all() {
            if !recipe.maps.iter().any(|row| row.role == role) {
                recipe.maps.push(Choice {
                    role,
                    enabled: false,
                    source: Source::Missing,
                    format: OutputFormat::Auto,
                    mask_range: None,
                });
            }
        }
        ui.add_enabled_ui(!busy,|ui| {
            let previous=recipe.target;
            egui::ComboBox::from_label("Renderer preset").selected_text(recipe.target.label()).show_ui(ui,|ui|{for target in ExportTarget::ALL {ui.selectable_value(&mut recipe.target,target,target.label());}});
            if recipe.target!=previous {recipe.apply_target(recipe.target);}
            ui.weak(recipe.target.instructions());
            ui.horizontal_wrapped(|ui| {
                ui.label("Surface / renderer capture size");
                egui::ComboBox::from_id_salt("surface_capture_size")
                    .selected_text(format!("{} × {}", recipe.surface_size, recipe.surface_size))
                    .show_ui(ui, |ui| { for size in [64,128,256,512,1024,2048,4096] {
                        ui.selectable_value(&mut recipe.surface_size, size, size.to_string());
                    }});
            });
            ui.weak("Separate maps keeps assigned/saved image sizes. Renderer presets capture paint and material values at this size. Baked maps retain their own resolution.");
            ui.separator();
            ui.strong("Choose maps and sources");
            for (index,row) in recipe.maps.iter_mut().enumerate() {
                ui.push_id(("map",index),|ui| {
                    ui.horizontal_wrapped(|ui| {
                        design::checkbox(ui,&mut row.enabled,row.role.label());
                        let label=infos.iter().find(|i|i.key==row.source&&i.role==row.role).map_or("Choose source / unavailable",|i|i.label.as_str());
                        egui::ComboBox::from_id_salt("source").width(230.).selected_text(label).show_ui(ui,|ui| {
                            ui.selectable_value(&mut row.source,Source::Missing,"Choose source");
                            for info in infos.iter().filter(|i|i.role==row.role) {ui.selectable_value(&mut row.source,info.key,&info.label);}
                        });
                    });
                    if let Some(info)=infos.iter().find(|i|i.key==row.source&&i.role==row.role) {
                        ui.horizontal_wrapped(|ui| {
                            ui.weak(format!("{} × {} · {}",info.dimensions[0],info.dimensions[1],if info.precision==Precision::Float32 {"float"}else{"16-bit"}));
                            egui::ComboBox::from_id_salt("format").selected_text(row.format.label()).show_ui(ui,|ui|{for format in OutputFormat::ALL {ui.selectable_value(&mut row.format,format,format.label());}});
                        });
                        if row.enabled && info.precision==Precision::Float32 && row.format==OutputFormat::Png16 {
                            ui.horizontal_wrapped(|ui| {ui.label("This float source needs EXR to preserve its values.");if ui.button("Use EXR").clicked(){row.format=OutputFormat::Exr32;}});
                        }
                        if matches!(row.role,Role::Bake(BakedImageKind::Curvature|BakedImageKind::Thickness|BakedImageKind::Displacement)) {
                            let mut remap=row.mask_range.is_some();
                            if crate::ui::design::checkbox(ui,&mut remap,"Map numeric values to a 0–1 mask copy").changed(){row.mask_range=remap.then_some([0.,1.]);}
                            if let Some(range)=&mut row.mask_range {ui.horizontal_wrapped(|ui|{ui.add(egui::DragValue::new(&mut range[0]).prefix("Black ").speed(0.01));ui.add(egui::DragValue::new(&mut range[1]).prefix("White ").speed(0.01));});ui.weak("Only the exported copy is remapped and clipped to this range. Raw bake data remains unchanged.");}
                        }
                    } else if row.enabled {ui.colored_label(ui.visuals().warn_fg_color,"Choose an available source for this map. Create or select its bake if needed.");}
                });
                ui.add_space(5.);
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Include assigned images and current bake").clicked(){for row in &mut recipe.maps {if let Some(info)=infos.iter().find(|i|i.role==row.role&&matches!(i.key,Source::Assigned(_)|Source::Current(_))) {row.source=info.key;row.enabled=true;}}}
                if ui.button("Use precision-safe formats").clicked(){for row in &mut recipe.maps {row.format=OutputFormat::Auto;}}
            });
            ui.collapsing("Advanced output settings",|ui| {
                ui.label("Filename pattern");ui.text_edit_singleline(&mut recipe.filename).on_hover_text("Use {model} and {map}; no extension.");
                crate::ui::design::checkbox(ui,&mut recipe.keep_separate,"Keep separate scalar maps alongside packed outputs");
                crate::ui::design::checkbox(ui,&mut recipe.include_reference,"Include current bake reference geometry and validity package");
                if recipe.include_reference&&self.detail_bake.candidate.is_none(){ui.label("Bake a current candidate to include its reference package.");}
                ui.add(egui::DragValue::new(&mut recipe.dielectric_f0).prefix("Dielectric F0 ").range(0. ..=1.).speed(0.001));
                ui.weak("Specular/glossiness conversion assumes this dielectric reflectance. Default 0.04 corresponds to IOR 1.5.");
                ui.horizontal_wrapped(|ui|{ui.label("Preset packed size (0 = source size)");ui.add(egui::DragValue::new(&mut recipe.pack_size).range(0..=4096));});
                if ui.button("Add custom AO / roughness / metallic pack").clicked(){recipe.add_orm_pack();}
                let mut remove=None;
                for (index,pack) in recipe.packs.iter_mut().enumerate(){ui.push_id(("pack",index),|ui|{ui.collapsing(format!("Packed output: {}",pack.name),|ui|{
                    ui.text_edit_singleline(&mut pack.name);ui.add(egui::DragValue::new(&mut pack.size).prefix("Pixels ").range(16..=4096));
                    egui::ComboBox::from_id_salt("pack_format").selected_text(pack.format.label()).show_ui(ui,|ui|{for format in OutputFormat::ALL {ui.selectable_value(&mut pack.format,format,format.label());}});
                    for (c,component) in pack.rgba.iter_mut().enumerate(){ui.push_id(c,|ui|{ui.horizontal_wrapped(|ui|{
                        ui.label(["R","G","B","A"][c]);
                        let label=match *component{PackComponent::Constant(_)=>"Constant",PackComponent::Map{role,..}=>role.label()};
                        egui::ComboBox::from_id_salt("channel_source").selected_text(label).show_ui(ui,|ui|{
                            if ui.selectable_label(matches!(component,PackComponent::Constant(_)),"Constant").clicked(){*component=PackComponent::Constant(1.);}
                            for role in Role::all(){if ui.selectable_label(matches!(*component,PackComponent::Map{role:r,..}if r==role),role.label()).clicked(){*component=PackComponent::Map{role,channel:0,invert:false};}}
                        });
                        match component {PackComponent::Constant(value)=>{ui.add(egui::DragValue::new(value).range(0. ..=1.).speed(0.01));},PackComponent::Map{channel,invert,..}=>{egui::ComboBox::from_id_salt("sample_channel").selected_text(["R","G","B","A"][(*channel).min(3)as usize]).show_ui(ui,|ui|{for (i,label) in ["R","G","B","A"].into_iter().enumerate(){ui.selectable_value(channel,i as u8,label);}});crate::ui::design::checkbox(ui,invert,"Invert");}}
                    });});}
                    if ui.button("Remove packed output").clicked(){remove=Some(index);}
                });});}
                if let Some(i)=remove{recipe.packs.remove(i);}
                if !recipe.legacy_outputs.is_empty(){ui.strong("Preserved custom recipe outputs");ui.weak("These existing outputs are retained in addition to the map checklist.");let mut remove=None;for(index,output)in recipe.legacy_outputs.iter_mut().enumerate(){ui.push_id(("legacy",index),|ui|{ui.horizontal_wrapped(|ui|{ui.text_edit_singleline(&mut output.name);egui::ComboBox::from_id_salt("legacy_format").selected_text(format!("{:?}",output.format)).show_ui(ui,|ui|{ui.selectable_value(&mut output.format,Format::Png16,"PNG · 16-bit");ui.selectable_value(&mut output.format,Format::Exr32,"EXR · float");});if ui.button("Remove").clicked(){remove=Some(index);}});});}if let Some(i)=remove{recipe.legacy_outputs.remove(i);}}
                if ui.button("Reset checklist from assigned images").clicked(){*recipe=Recipe::from_legacy(&self.preferences.texture_set_preset,&infos);}
            });
        });
        let recipe = self.texture_export.recipe.as_ref().unwrap().clone();
        for info in &mut infos {
            if matches!(info.key, Source::Surface(_)) {
                info.dimensions = [recipe.surface_size; 2];
            }
        }
        self.preferences.texture_bundle_preset = Some(recipe.clone());
        ui.separator();
        let destination_ready = self.texture_export_destination(ui, false, commands);
        ui.separator();
        ui.strong("Files to export");
        let plan = recipe.plan(model.name, &infos);
        match &plan {
            Ok(files) => {
                for file in files {
                    ui.label(format!(
                        "{} · {} × {}",
                        file.file, file.dimensions[0], file.dimensions[1]
                    ));
                    ui.weak(&file.description);
                }
            }
            Err(error) => {
                ui.colored_label(ui.visuals().warn_fg_color, error);
            }
        }
        if design::workflow_action(ui,Glyph::Export,"Export selected maps",!busy&&destination_ready&&plan.is_ok(),true).on_disabled_hover_text("Choose available maps, resolve the file plan above and choose a new destination folder.").clicked(){commands.push(Command::ExportTextureMaps(recipe,self.uv.texture_set_path.trim().to_owned()));}
        if busy {
            design::workflow_feedback(ui, design::Feedback::Working, "Exporting selected maps…");
            if ui.button("Cancel texture export").clicked() {
                commands.push(Command::CancelTextureMapsExport);
            }
        }
        if !self.texture_export.notice.is_empty() {
            ui.label(&self.texture_export.notice);
        }
    }
}
