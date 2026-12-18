//! Stage a numeric image and its interpretation together; roll back publication errors.
use crate::sculpt::texture::Texture;
use std::path::{Path, PathBuf};
pub(crate) fn metadata_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".json");
    name.into()
}
// Exclusive copy works on removable FAT/exFAT volumes as well as local disks.
// Clean only the file this call successfully created if copying fails.
fn copy_new(from: &Path, to: &Path) -> Result<(), String> {
    let mut source = std::fs::File::open(from).map_err(|e| e.to_string())?;
    let mut destination = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)
        .map_err(|e| e.to_string())?;
    let result = std::io::copy(&mut source, &mut destination).and_then(|_| destination.sync_all());
    drop(destination);
    if let Err(error) = result {
        let cleanup = std::fs::remove_file(to);
        return Err(match cleanup {
            Ok(()) => error.to_string(),
            Err(cleanup) => format!(
                "{error}; could not remove incomplete {}: {cleanup}",
                to.display()
            ),
        });
    }
    Ok(())
}
pub(crate) fn save(path: &Path, image: &Texture, overwrite: bool) -> Result<(), String> {
    save_with(path, image, overwrite, copy_new)
}
fn save_with(
    path: &Path,
    image: &Texture,
    overwrite: bool,
    publish: impl Fn(&Path, &Path) -> Result<(), String>,
) -> Result<(), String> {
    image.validate()?;
    let bake = image.baked.as_ref().ok_or("Choose a saved baked image")?;
    let name = path
        .file_name()
        .ok_or("Give the export an image filename")?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let metadata = metadata_path(path);
    let destinations = [path.to_path_buf(), metadata.clone()];
    for file in &destinations {
        match std::fs::symlink_metadata(file) {
            Ok(m) if !m.file_type().is_file() => {
                return Err(format!("Choose a regular output file: {}", file.display()));
            }
            Ok(_) if !overwrite => {
                return Err(format!("Export already exists: {}", file.display()));
            }
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.to_string()),
        }
    }
    let stage = parent.join(format!(
        ".sketchotter-bake-export-{}-{}",
        std::process::id(),
        Texture::new_id()
    ));
    std::fs::create_dir(&stage).map_err(|e| e.to_string())?;
    let staged_image = stage.join(name);
    let staged_metadata = metadata_path(&staged_image);
    let mut backups = Vec::<(PathBuf, PathBuf)>::new();
    let mut installed = Vec::<PathBuf>::new();
    let result = (|| {
        super::texture::save(&staged_image, image)?;
        let data = serde_json::json!({
            "schema": "sketchotter.baked-image.v1", "complete": true,
            "file": name.to_string_lossy(), "width": image.width, "height": image.height,
            "colour_space": "linear numeric data; disable sRGB", "image_origin": "top-left",
            "file_encoding": if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exr")) { "RGBA 32-bit float" } else { "RGBA UNORM16" },
            "kind": bake.kind, "source": bake.source, "target": bake.target,
            "normal_orientation": bake.normal_orientation,
            "displacement": bake.displacement,
            "units": bake.units(), "value_meaning": bake.meaning(),
            "distance_units": if matches!(bake.kind, crate::sculpt::texture::baked::BakedImageKind::Displacement | crate::sculpt::texture::baked::BakedImageKind::Thickness) { Some("model units") } else { None },
            "displacement_decode": bake.displacement.map(|s| if s.precision == crate::sculpt::detail_bake::displacement::Precision::Integer16 { "distance = (sample - midlevel) * scale" } else { "distance = sample" }),
            "numeric_alpha": "normal/scalar validity; zero is invalid. Normal padding may retain RGB at zero alpha; do not premultiply numeric channels",
        });
        super::write_bytes(
            &staged_metadata,
            &serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?,
        )?;
        if overwrite {
            for (index, file) in destinations.iter().enumerate() {
                if file.try_exists().map_err(|e| e.to_string())? {
                    let backup = stage.join(format!("previous-{index}"));
                    std::fs::rename(file, &backup).map_err(|e| e.to_string())?;
                    backups.push((file.clone(), backup));
                }
            }
        }
        for (from, to) in [
            (&staged_image, &destinations[0]),
            (&staged_metadata, &destinations[1]),
        ] {
            // Exclusive publication never overwrites a file created after preflight.
            publish(from, to)?;
            installed.push(to.clone());
        }
        #[cfg(unix)]
        std::fs::File::open(parent)
            .and_then(|file| file.sync_all())
            .map_err(|e| e.to_string())?;
        Ok::<(), String>(())
    })();
    if let Err(error) = result {
        let mut rollback = Vec::new();
        for file in installed {
            if let Err(e) = std::fs::remove_file(&file) {
                rollback.push(e.to_string());
            }
        }
        for (file, backup) in &backups {
            // Do not overwrite an independently created file while restoring.
            if let Err(e) = copy_new(backup, file) {
                rollback.push(e.to_string());
            }
        }
        if !rollback.is_empty() {
            return Err(format!(
                "{error}. Previous files retained at {}: {}",
                stage.display(),
                rollback.join("; ")
            ));
        }
        let _ = std::fs::remove_dir_all(&stage);
        return Err(error);
    }
    std::fs::remove_dir_all(&stage).map_err(|e| {
        format!(
            "Export complete; could not remove temporary files {}: {e}",
            stage.display()
        )
    })?;
    Ok(())
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::texture::{
        Channel, Precision,
        baked::{BakedImage, BakedImageKind},
    };
    fn normal() -> Texture {
        let mut image = Texture::new(Channel::Color, 16, &Default::default()).unwrap();
        image.baked = Some(BakedImage {
            kind: BakedImageKind::Normal,
            target: "Target".into(),
            source: "Source".into(),
            normal_orientation: Some(
                crate::sculpt::detail_bake::normals::NormalOrientation::DirectX,
            ),
            displacement: None,
        });
        image.pixels.u16_mut()[..4].copy_from_slice(&[12345, 54321, 65535, 0]);
        image
    }
    #[test]
    fn baked_library_export_keeps_numeric_pixels_metadata_and_collision_safety() {
        let root =
            std::env::temp_dir().join(format!("sketchotter-baked-export-{}", Texture::new_id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("normal.png");
        let image = normal();
        save(&path, &image, false).unwrap();
        assert_eq!(
            image::open(&path).unwrap().to_rgba16().as_raw(),
            image.pixels.u16()
        );
        let meta: serde_json::Value =
            serde_json::from_slice(&std::fs::read(metadata_path(&path)).unwrap()).unwrap();
        assert_eq!(meta["normal_orientation"], "DirectX");
        assert_eq!(meta["kind"], "Normal");
        let original = std::fs::read(&path).unwrap();
        assert!(save(&path, &image, false).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let mut next = image.clone();
        next.pixels.u16_mut()[0] = 45678;
        save(&path, &next, true).unwrap();
        assert_eq!(
            image::open(&path).unwrap().to_rgba16().as_raw(),
            next.pixels.u16()
        );
        let orphan = root.join("orphan.png");
        std::fs::write(metadata_path(&orphan), b"keep existing settings").unwrap();
        assert!(save(&orphan, &image, false).is_err());
        assert!(!orphan.exists());
        assert_eq!(
            std::fs::read(metadata_path(&orphan)).unwrap(),
            b"keep existing settings"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn baked_library_export_publication_failure_restores_previous_pair() {
        let root =
            std::env::temp_dir().join(format!("sketchotter-baked-rollback-{}", Texture::new_id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("normal.png");
        std::fs::write(&path, b"previous image").unwrap();
        std::fs::write(metadata_path(&path), b"previous settings").unwrap();
        let result = save_with(&path, &normal(), true, |from, to| {
            if to.extension().is_some_and(|e| e == "json") {
                Err("Simulated metadata publication failure".into())
            } else {
                copy_new(from, to)
            }
        });
        assert!(result.unwrap_err().contains("Simulated"));
        assert_eq!(std::fs::read(&path).unwrap(), b"previous image");
        assert_eq!(
            std::fs::read(metadata_path(&path)).unwrap(),
            b"previous settings"
        );
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
        let source = root.join("source");
        std::fs::write(&source, b"new").unwrap();
        assert!(
            copy_new(&source, &path).is_err(),
            "exclusive publication preserves existing file"
        );
        let source_dir = root.join("directory");
        std::fs::create_dir(&source_dir).unwrap();
        let partial = root.join("partial");
        assert!(copy_new(&source_dir, &partial).is_err());
        assert!(!partial.exists(), "failed copy leaves no incomplete file");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn baked_library_export_encoding_failure_preserves_previous_pair() {
        let root = std::env::temp_dir().join(format!(
            "sketchotter-baked-failed-export-{}",
            Texture::new_id()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("height.png");
        std::fs::write(&path, b"previous image").unwrap();
        std::fs::write(metadata_path(&path), b"previous metadata").unwrap();
        let mut image = Texture::new_with_precision(
            Channel::Color,
            16,
            &Default::default(),
            Precision::Float32,
        )
        .unwrap();
        image.baked = Some(BakedImage {
            kind: BakedImageKind::Displacement,
            target: "Target".into(),
            source: "Source".into(),
            normal_orientation: None,
            displacement: Some(Default::default()),
        });
        image.pixels.set_pixel(0, [-0.125, -0.125, -0.125, 1.]);
        assert!(
            save(&path, &image, true).is_err(),
            "signed float cannot silently become PNG"
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"previous image");
        assert_eq!(
            std::fs::read(metadata_path(&path)).unwrap(),
            b"previous metadata"
        );
        assert_eq!(
            std::fs::read_dir(&root).unwrap().count(),
            2,
            "staging cleaned after failure"
        );
        let exr = root.join("height.exr");
        save(&exr, &image, false).unwrap();
        assert_eq!(image::open(&exr).unwrap().to_rgba32f().as_raw()[0], -0.125);
        let meta: serde_json::Value =
            serde_json::from_slice(&std::fs::read(metadata_path(&exr)).unwrap()).unwrap();
        assert_eq!(meta["distance_units"], "model units");
        assert_eq!(meta["displacement_decode"], "distance = sample");
        std::fs::remove_dir_all(root).unwrap();
    }
}
