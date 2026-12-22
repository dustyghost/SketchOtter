//! SketchOtter: a UI-independent sculpt document with desktop input/rendering adapters.
// The focused harness retains shared test instrumentation. The default suite
// and its Clippy run still check every helper and import.
#![cfg_attr(
    all(test, feature = "focused-retopology"),
    allow(dead_code, unused_imports)
)]
mod action;
mod app;
mod background_job;
mod brush_icon;
pub mod camera;
mod command;
pub mod diagnostics;
pub mod document;
mod history;
mod lighting;
mod mesh_job;
pub mod persistence;
mod preferences;
mod recovery;
pub mod reference;
pub mod saved_camera;
pub mod sculpt;
mod spatial;
mod tablet;
mod touch;
mod ui;
mod viewport;
pub use app::App;

pub use tablet::configure_native_input;
