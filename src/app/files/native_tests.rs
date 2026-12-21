use super::*;
use crate::action::Action;
use std::sync::mpsc::{Sender, channel};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "sketchotter-native-picker-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn arm(
    app: &mut App,
    seed: &Path,
    operation: ProjectOperation,
) -> Sender<crate::app::native_project_dialog::Selection> {
    app.prepare_file_picker(seed, FileOperation::Project(operation));
    app.ui.file_picker.as_mut().unwrap().native_waiting = true;
    let (sender, receiver) = channel();
    app.native_project_dialog = Some(receiver);
    sender
}

fn return_selection(
    app: &mut App,
    seed: &Path,
    operation: ProjectOperation,
    selection: crate::app::native_project_dialog::Selection,
    ctx: &egui::Context,
) {
    arm(app, seed, operation).send(selection).unwrap();
    app.poll_native_project_dialog(ctx);
}

#[test]
fn native_cancel_and_stale_selection_cannot_change_files_or_document() {
    let folder = Folder::new();
    let target = folder.0.join("do-not-save.clay");
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.document.invert_mask().unwrap();
    let original = app.document.project();
    let sender = arm(&mut app, &target, ProjectOperation::SaveAs);
    // Other project actions stay blocked while the system chooser is up.
    app.dispatch(Command::Request(PendingAction::New), &ctx);
    assert!(app.ui.pending.is_none());
    assert!(app.ui.file_picker.as_ref().unwrap().native_waiting);
    sender.send(Ok(None)).unwrap();
    app.poll_native_project_dialog(&ctx);
    assert!(app.ui.file_picker.is_none());
    assert!(app.document.is_dirty());
    assert!(app.document.project() == original);
    assert!(!target.exists());

    let abandoned = arm(&mut app, &target, ProjectOperation::SaveAs);
    app.dispatch(Command::CancelProjectFile, &ctx);
    assert!(abandoned.send(Ok(Some(target.clone()))).is_err());
    app.poll_native_project_dialog(&ctx);
    assert!(!target.exists());
}

#[test]
fn native_save_preserves_unicode_adds_suffix_and_confirms_the_effective_overwrite() {
    let folder = Folder::new();
    let filename = folder.0.join(" café 海 ");
    let destination = filename.with_extension("clay");
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.document.invert_mask().unwrap();
    return_selection(
        &mut app,
        &filename,
        ProjectOperation::SaveAs,
        Ok(Some(filename.clone())),
        &ctx,
    );
    assert_eq!(app.document.current_path(), destination.to_str().unwrap());
    assert!(destination.is_file());
    assert!(!app.document.is_dirty());

    let bytes = std::fs::read(&destination).unwrap();
    app.document.invert_mask().unwrap();
    return_selection(
        &mut app,
        &filename,
        ProjectOperation::SaveAs,
        Ok(Some(filename.clone())),
        &ctx,
    );
    assert_eq!(
        app.ui.file_picker.as_ref().unwrap().overwrite.as_ref(),
        Some(&destination)
    );
    assert_eq!(std::fs::read(&destination).unwrap(), bytes);
    app.dispatch(Command::CancelProjectFile, &ctx);
    assert!(app.document.is_dirty());
    assert_eq!(std::fs::read(&destination).unwrap(), bytes);

    return_selection(
        &mut app,
        &filename,
        ProjectOperation::SaveAs,
        Ok(Some(filename.clone())),
        &ctx,
    );
    app.dispatch(
        Command::AcceptProjectFile(crate::command::FileAcceptance::ConfirmOverwrite),
        &ctx,
    );
    assert!(!app.document.is_dirty());
    assert_ne!(std::fs::read(&destination).unwrap(), bytes);
    assert!(!folder.0.join("café 海.clay").exists());

    app.use_native_project_dialogs = true;
    app.document.invert_mask().unwrap();
    app.dispatch(Command::Action(Action::Save), &ctx);
    assert!(
        app.ui.file_picker.is_none(),
        "Save to a known project must not open a dialog"
    );
    assert!(!app.document.is_dirty());
}

#[test]
fn native_open_and_save_to_continue_use_existing_dirty_flow() {
    let folder = Folder::new();
    let target = folder.0.join("study.clay");
    persistence::save_project(target.to_str().unwrap(), &Document::default().project()).unwrap();
    let work = folder.0.join("my-work.clay");
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.document.invert_mask().unwrap();
    let original = app.document.project();
    return_selection(
        &mut app,
        &target,
        ProjectOperation::Open,
        Ok(Some(target.clone())),
        &ctx,
    );
    assert!(matches!(app.ui.pending, Some(PendingAction::Open(_))));
    assert!(app.document.is_dirty());
    assert!(app.document.project() == original);

    return_selection(
        &mut app,
        &work,
        ProjectOperation::SaveAndContinue,
        Ok(None),
        &ctx,
    );
    assert!(app.ui.pending.is_some());
    assert!(app.document.is_dirty());
    assert!(!work.exists());

    return_selection(
        &mut app,
        &work,
        ProjectOperation::SaveAndContinue,
        Ok(Some(target.clone())),
        &ctx,
    );
    assert!(
        app.ui
            .file_picker
            .as_ref()
            .unwrap()
            .error
            .contains("avoid overwriting")
    );
    app.dispatch(Command::CancelProjectFile, &ctx);
    return_selection(
        &mut app,
        &work,
        ProjectOperation::SaveAndContinue,
        Ok(Some(work.clone())),
        &ctx,
    );
    assert_eq!(
        persistence::load_project(work.to_str().unwrap())
            .unwrap()
            .mesh,
        original.mesh
    );
    assert_eq!(app.document.current_path(), target.to_str().unwrap());
    assert!(!app.document.is_dirty());
    assert!(app.ui.pending.is_none());
}

#[test]
fn native_backend_failure_falls_back_without_touching_the_document() {
    let folder = Folder::new();
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.document.invert_mask().unwrap();
    let original = app.document.project();
    let target = folder.0.join("work.clay");
    return_selection(
        &mut app,
        &target,
        ProjectOperation::SaveAs,
        Err("No file chooser".into()),
        &ctx,
    );
    let picker = app.ui.file_picker.as_ref().unwrap();
    assert!(!picker.native_waiting);
    assert!(picker.error.contains("Using SketchOtter’s file chooser"));
    assert_eq!(picker.directory, folder.0.canonicalize().unwrap());
    assert!(!target.exists());
    assert!(app.document.project() == original);
    app.dispatch(
        Command::AcceptProjectFile(crate::command::FileAcceptance::Choose),
        &ctx,
    );
    assert!(target.exists());
}
