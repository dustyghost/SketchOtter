//! Native file pickers. Only the dialog runs off-thread; the UI thread owns
//! the selected path, unsaved-change flow and all document reads/writes.
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};

pub(super) type Selection = Result<Option<PathBuf>, String>;

#[derive(Clone, Copy)]
pub(super) enum Purpose {
    Project { save: bool },
    Reference,
}

impl Purpose {
    fn save(self) -> bool {
        matches!(self, Self::Project { save: true })
    }

    fn title(self) -> &'static str {
        match self {
            Self::Project { save: true } => "Save SketchOtter project as",
            Self::Project { save: false } => "Open SketchOtter project",
            Self::Reference => "Add reference image",
        }
    }
}

pub(super) fn spawn(
    initial: PathBuf,
    purpose: Purpose,
    ctx: egui::Context,
) -> Result<mpsc::Receiver<Selection>, String> {
    let (send, receive) = mpsc::channel();
    std::thread::Builder::new()
        .name("native-file-dialog".into())
        .spawn(move || {
            if send.send(choose(&initial, purpose)).is_ok() {
                ctx.request_repaint();
            }
        })
        .map_err(|error| format!("Could not start the system file chooser: {error}"))?;
    Ok(receive)
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn choose(initial: &Path, purpose: Purpose) -> Selection {
    let save = purpose.save();
    let dialog = rfd::FileDialog::new().set_title(purpose.title());
    let mut dialog = match purpose {
        Purpose::Project { .. } => dialog.add_filter("SketchOtter projects", &["clay"]),
        Purpose::Reference => dialog.add_filter("PNG / JPEG images", &["png", "jpg", "jpeg"]),
    }
    .add_filter("All files", &["*"]);
    if initial.is_dir() {
        dialog = dialog.set_directory(initial);
    } else {
        if let Some(parent) = initial.parent().filter(|parent| parent.is_dir()) {
            dialog = dialog.set_directory(parent);
        }
        if save && let Some(name) = initial.file_name().and_then(|name| name.to_str()) {
            dialog = dialog.set_file_name(name);
        }
    }
    Ok(if save {
        dialog.save_file()
    } else {
        dialog.pick_file()
    })
}

#[cfg(target_os = "linux")]
fn choose(initial: &Path, purpose: Purpose) -> Selection {
    use std::process::Command;

    let save = purpose.save();
    let (label, pattern) = match purpose {
        Purpose::Project { .. } => ("SketchOtter projects", "*.clay *.CLAY"),
        Purpose::Reference => (
            "PNG / JPEG images",
            "*.[pP][nN][gG] *.[jJ][pP][gG] *.[jJ][pP][eE][gG]",
        ),
    };

    // These helpers use the system's GTK or KDE chooser and require no GTK or
    // Qt build dependencies. Prefer the desktop's usual chooser when known.
    let preferred = if std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktop| {
        desktop
            .split(':')
            .any(|name| name.eq_ignore_ascii_case("KDE"))
    }) {
        ["kdialog", "zenity"]
    } else {
        ["zenity", "kdialog"]
    };
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return Err("No graphical desktop is available for the system file chooser.".into());
    }

    let mut errors = Vec::new();
    for helper in preferred {
        let mut command = Command::new(helper);
        if helper == "zenity" {
            command
                .args(["--file-selection", "--title", purpose.title()])
                .arg(format!("--file-filter={label} | {pattern}"))
                .arg("--file-filter=All files | *")
                .arg("--filename")
                .arg(chooser_start(initial, save));
            if save {
                // SketchOtter confirms the final path itself, after adding .clay.
                command.arg("--save");
            }
        } else {
            command
                .args(["--title", purpose.title()])
                .arg(if save {
                    "--getsavefilename"
                } else {
                    "--getopenfilename"
                })
                .arg(chooser_start(initial, save))
                .arg(format!("{pattern}|{label}\n*|All files"));
        }
        match command.output() {
            Ok(output) => match linux_selection(helper, output) {
                Ok(selection) => return Ok(selection),
                Err(error) => errors.push(error),
            },
            Err(error) => errors.push(format!("{helper}: {error}")),
        }
    }
    Err(format!(
        "Could not open the system file chooser ({}). Install Zenity or KDialog to enable it.",
        errors.join("; ")
    ))
}

#[cfg(target_os = "linux")]
fn chooser_start(initial: &Path, save: bool) -> PathBuf {
    let mut start = if initial.is_dir() || save {
        initial.to_owned()
    } else {
        initial.parent().unwrap_or(Path::new(".")).to_owned()
    };
    if start.is_dir() {
        // GTK treats a filename ending in a separator as a starting folder.
        start.push("");
    }
    start
}

#[cfg(target_os = "linux")]
fn linux_selection(helper: &str, output: std::process::Output) -> Selection {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        // Both helpers use 1 for cancellation. GTK can also return 1 when
        // startup fails, so allow the other helper if no display was opened.
        let diagnostic = stderr.to_lowercase();
        if ![
            "cannot open display",
            "could not connect to display",
            "unable to init server",
            "failed to initialize gtk",
            "cannot connect to display",
        ]
        .iter()
        .any(|failure| diagnostic.contains(failure))
        {
            return Ok(None);
        }
    }
    if !output.status.success() {
        let diagnostic = stderr.trim().chars().take(240).collect::<String>();
        return Err(if diagnostic.is_empty() {
            format!("{helper} exited with {}", output.status)
        } else {
            format!("{helper}: {diagnostic}")
        });
    }
    // Strip exactly the helper's delimiter, not whitespace in the filename.
    let path = output.stdout.strip_suffix(b"\n").unwrap_or(&output.stdout);
    if path.is_empty() {
        return Err(format!("{helper} returned no file path"));
    }
    Ok(Some(PathBuf::from(OsString::from_vec(path.to_vec()))))
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn choose(_initial: &Path, _purpose: Purpose) -> Selection {
    Err("A system file chooser is not available on this platform.".into())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::{
        os::unix::process::ExitStatusExt,
        process::{ExitStatus, Output},
    };

    fn result(code: i32, stdout: &[u8], stderr: &[u8]) -> Selection {
        linux_selection(
            "zenity",
            Output {
                status: ExitStatus::from_raw(code << 8),
                stdout: stdout.to_vec(),
                stderr: stderr.to_vec(),
            },
        )
    }

    #[test]
    fn helper_results_distinguish_choice_cancellation_and_failure() {
        assert_eq!(
            result(0, "/tmp/海 study \n".as_bytes(), b"").unwrap(),
            Some(PathBuf::from("/tmp/海 study "))
        );
        assert_eq!(
            result(0, b"/tmp/line\n\n", b"").unwrap(),
            Some(PathBuf::from("/tmp/line\n"))
        );
        assert_eq!(
            result(
                1,
                b"",
                b"Gtk-Message: GtkDialog mapped without a transient parent"
            )
            .unwrap(),
            None
        );
        assert!(result(1, b"", b"Gtk-WARNING: cannot open display:").is_err());
        assert!(result(255, b"", b"failed").is_err());
        assert!(result(0, b"", b"").is_err());
    }
}

/// Select an existing parent folder; the exporter creates a new child folder.
pub(super) fn spawn_folder(
    initial: PathBuf,
    ctx: egui::Context,
) -> Result<mpsc::Receiver<Selection>, String> {
    let (send, receive) = mpsc::channel();
    std::thread::Builder::new()
        .name("texture-export-folder-dialog".into())
        .spawn(move || {
            if send.send(choose_folder(&initial)).is_ok() {
                ctx.request_repaint();
            }
        })
        .map_err(|error| format!("Could not start the folder chooser: {error}"))?;
    Ok(receive)
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn choose_folder(initial: &Path) -> Selection {
    Ok(rfd::FileDialog::new()
        .set_title("Choose a parent folder for the new export")
        .set_directory(initial)
        .pick_folder())
}

#[cfg(target_os = "linux")]
fn choose_folder(initial: &Path) -> Selection {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return Err("No graphical desktop is available. Enter the export path manually.".into());
    }
    let helpers = if std::env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|s| s.split(':').any(|n| n.eq_ignore_ascii_case("KDE")))
    {
        ["kdialog", "zenity"]
    } else {
        ["zenity", "kdialog"]
    };
    let mut errors = Vec::new();
    for helper in helpers {
        let mut command = std::process::Command::new(helper);
        if helper == "zenity" {
            command
                .args([
                    "--file-selection",
                    "--directory",
                    "--title",
                    "Choose a parent folder for the new export",
                    "--filename",
                ])
                .arg(chooser_start(initial, false));
        } else {
            command
                .args([
                    "--title",
                    "Choose a parent folder for the new export",
                    "--getexistingdirectory",
                ])
                .arg(initial);
        }
        match command.output() {
            Ok(output) => match linux_selection(helper, output) {
                Ok(selection) => return Ok(selection),
                Err(error) => errors.push(error),
            },
            Err(error) => errors.push(format!("{helper}: {error}")),
        }
    }
    Err(format!(
        "Could not open the folder chooser ({}). Enter the export path manually, or install Zenity/KDialog.",
        errors.join("; ")
    ))
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn choose_folder(_initial: &Path) -> Selection {
    Err("Enter the export path manually; a folder chooser is unavailable on this platform.".into())
}
