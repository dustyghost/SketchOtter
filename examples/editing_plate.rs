//! Run with `cargo run --no-default-features --example editing_plate`.
use std::time::{Duration, Instant};

use sketchotter::{
    document::Document,
    editing::EditError,
    sculpt::{BooleanRole, Primitive, PrimitiveKind, Transform, Vec3},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut document = Document::default();
    let mut edit = document.editing();
    let faces = edit.batch("Build and bake plate", |edit| {
        let mut cutter = Primitive::for_kind(PrimitiveKind::Cylinder);
        cutter.radius = 0.18;
        cutter.size.1 = 1.;
        cutter.segments = 24;
        edit.replace_with_primitive(edit.active(), cutter)?;
        edit.transform(
            edit.active(),
            Transform {
                translation: Vec3(0.35, 0., 0.),
                ..Default::default()
            },
            true,
        )?;
        edit.set_boolean_role(edit.active(), BooleanRole::Subtract)?;

        let mut plate = Primitive::for_kind(PrimitiveKind::Cube);
        plate.size = Vec3(2., 0.2, 1.);
        plate.divisions = [2; 3];
        let plate = edit.append_primitive("Plate", plate)?;
        edit.set_boolean_role(plate, BooleanRole::Add)?;

        let mut job = edit.evaluate_boolean(edit.active())?;
        let deadline = Instant::now() + Duration::from_secs(15);
        let result = loop {
            if let Some(result) = job.poll() {
                break result?;
            }
            if Instant::now() >= deadline {
                job.cancel();
                return Err(EditError::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let baked = edit.bake_boolean(result)?;
        let mesh = edit.model(baked)?.mesh;
        mesh.validate_closed().map_err(EditError::Rejected)?;
        Ok(mesh.triangles.len())
    })?;
    println!("Baked plate: {faces} faces");
    assert_eq!(edit.history_counts(), (1, 0));
    assert!(edit.undo()?.changed);
    assert_eq!(edit.models().len(), 1);
    assert!(edit.redo()?.changed);
    assert_eq!(edit.model(edit.active())?.mesh.triangles.len(), faces);
    println!("One Undo or Redo restores the complete operation");
    Ok(())
}
