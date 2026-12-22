//! Session-only head tracking. Keep capture and detection off the UI thread.
use eframe::egui::{self, Vec2};
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Default)]
pub(crate) struct Tracker {
    worker: Option<Worker>,
    neutral: Option<Vec2>,
    last: Option<Instant>,
}

struct Worker {
    child: Child,
    latest: Arc<Mutex<(Instant, Option<Vec2>)>>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Worker {
    fn start() -> std::io::Result<Self> {
        let python = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .map(|p| p.join(".local/share/sketchotter/spatial-venv/bin/python"))
            .filter(|p| p.is_file())
            .unwrap_or_else(|| "python3".into());
        let mut child = Command::new(python)
            .args(["-I", "-u", "-c", include_str!("spatial.py")])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let output = child.stdout.take().unwrap();
        let worker = Self {
            child,
            latest: Arc::new(Mutex::new((Instant::now(), None))),
        };
        let latest = worker.latest.clone();
        std::thread::Builder::new()
            .name("head-position".into())
            .spawn(move || {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    let position = line.split_once(' ').and_then(|(x, y)| {
                        let p = Vec2::new(x.parse().ok()?, y.parse().ok()?);
                        (p.is_finite() && p.length() < 1.).then_some(p)
                    });
                    *latest.lock().unwrap() = (Instant::now(), position);
                }
            })?;
        Ok(worker)
    }
}

pub(crate) struct Settings {
    enabled: bool,
    centre: bool,
    strength: f32,
    status: &'static str,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            centre: false,
            strength: 20.,
            status: "",
        }
    }
}
impl Settings {
    pub fn controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Spatial View");
            if self.enabled {
                if ui.button("Stop webcam").clicked() {
                    self.enabled = false;
                }
                if ui.button("Recenter").clicked() {
                    self.centre = true;
                }
            } else if ui
                .button("Start webcam")
                .on_hover_text("Track one face locally for subtle parallax. No video is saved.")
                .clicked()
            {
                self.enabled = true;
                self.status = "Starting webcam…";
            }
        });
        if self.enabled {
            ui.add(
                egui::Slider::new(&mut self.strength, 0.0..=100.)
                    .suffix("%")
                    .text("Strength"),
            );
        }
        if !self.status.is_empty() {
            ui.label(self.status);
        }
    }
}

impl Tracker {
    pub fn update(&mut self, ctx: &egui::Context, settings: &mut Settings, offset: &mut Vec2) {
        let frozen = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
        if !settings.enabled {
            if self.worker.take().is_some() {
                settings.status = "";
            }
            if !frozen {
                *offset = Vec2::ZERO;
            } else if *offset != Vec2::ZERO {
                ctx.request_repaint_after(Duration::from_millis(33));
            }
            self.neutral = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(33));
        if self.worker.is_none() {
            match Worker::start() {
                Ok(worker) => self.worker = Some(worker),
                Err(_) => {
                    settings.enabled = false;
                    settings.status =
                        "Cannot start Python 3. See Spatial View in the navigation guide.";
                    return;
                }
            }
        }
        let worker = self.worker.as_mut().unwrap();
        let (stamp, position) = *worker.latest.lock().unwrap();
        let error = match worker.child.try_wait() {
            Ok(Some(exit)) if exit.code() == Some(2) => {
                Some("Install OpenCV 4 for Python. See Spatial View in the navigation guide.")
            }
            Ok(None) if stamp.elapsed() < Duration::from_secs(5) => None,
            _ => Some("Webcam unavailable. Check permissions and close other camera apps."),
        };
        if let Some(message) = error {
            self.worker = None;
            settings.enabled = false;
            settings.status = message;
            return;
        }
        egui::Area::new("spatial_indicator".into())
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-12., -32.])
            .show(ctx, |ui| {
                if ui.button("Webcam on · Stop").clicked() {
                    settings.enabled = false;
                }
            });
        if std::mem::take(&mut settings.centre) {
            self.neutral = None;
        }
        let face = position.filter(|_| stamp.elapsed() < Duration::from_millis(350));
        settings.status = if face.is_some() {
            "Tracking · Paused during strokes"
        } else {
            "Looking for one face…"
        };
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0., |t| (now - t).as_secs_f32().min(0.1));
        if !frozen {
            self.follow(face, settings.strength, dt, offset);
        }
    }

    fn follow(&mut self, face: Option<Vec2>, strength: f32, dt: f32, offset: &mut Vec2) {
        let target = face.map_or(Vec2::ZERO, |p| {
            let delta = p - *self.neutral.get_or_insert(p);
            // Ignore small detector jitter and cap the orbit at ten degrees.
            let movement = (delta.length() - 0.008).clamp(0., 0.25);
            delta.normalized() * movement * (strength * 0.007)
        });
        *offset += (target - *offset) * (1. - (-dt / 0.14).exp());
        if (*offset - target).length() < 0.0001 {
            *offset = target;
        }
    }
}

#[test]
fn spatial_view_tracks_without_moving_bookmarks() {
    let mut tracker = Tracker::default();
    let mut camera = crate::camera::Camera::default();
    let size = Vec2::splat(600.);
    let saved = camera.saved_view(size).unwrap();
    tracker.follow(Some(Vec2::ZERO), 20., 0.1, &mut camera.head_offset);
    tracker.follow(
        Some(Vec2::new(0.2, -0.1)),
        20.,
        0.1,
        &mut camera.head_offset,
    );
    let view = camera.basis().2;
    assert!(view.0 > 0. && view.1 > 0. && view.2 > 0.99);
    assert_eq!(camera.saved_view(size).unwrap(), saved);
    camera.orbit(Vec2::new(12., 3.));
    let mut manual = crate::camera::Camera::default();
    manual.orbit(Vec2::new(12., 3.));
    for _ in 0..15 {
        tracker.follow(None, 20., 0.1, &mut camera.head_offset);
    }
    assert_eq!(camera, manual);
}

#[test]
fn spatial_view_camera_failure_preserves_stroke_until_after_release() {
    let ctx = egui::Context::default();
    let mut tracker = Tracker::default();
    let mut settings = Settings::default();
    let initial = Vec2::new(0.02, -0.01);
    let mut offset = initial;
    for pressed in [Some(true), Some(false), None] {
        let mut input = egui::RawInput::default();
        if let Some(pressed) = pressed {
            input.events.push(egui::Event::PointerButton {
                pos: egui::pos2(20., 20.),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let _ = ctx.run(input, |ctx| tracker.update(ctx, &mut settings, &mut offset));
        assert_eq!(
            offset,
            if pressed.is_some() {
                initial
            } else {
                Vec2::ZERO
            }
        );
    }
}
