//! SketchOtter: a UI-independent sculpt document with desktop input/rendering adapters.
// The focused harness retains shared test instrumentation. The default suite
// and its Clippy run still check every helper and import.
#![cfg_attr(
    all(test, feature = "focused-retopology"),
    allow(dead_code, unused_imports)
)]
#![cfg_attr(not(feature = "desktop"), allow(dead_code))]
#[cfg(feature = "desktop")]
mod action;
#[cfg(feature = "desktop")]
mod app;
mod background_job;
#[cfg(feature = "desktop")]
mod brush_icon;
#[cfg(feature = "desktop")]
pub mod camera;
#[cfg(feature = "desktop")]
mod command;
pub mod diagnostics;
pub mod document;
pub mod editing;
mod history;
#[cfg(feature = "desktop")]
mod lighting;
#[cfg(feature = "desktop")]
mod mesh_job;
pub mod persistence;
#[cfg(feature = "desktop")]
mod preferences;
#[cfg(feature = "desktop")]
mod recovery;
pub mod reference;
pub mod saved_camera;
pub mod sculpt;
#[cfg(feature = "desktop")]
mod tablet;
#[cfg(feature = "desktop")]
mod touch;
#[cfg(feature = "desktop")]
mod ui;
#[cfg(feature = "desktop")]
mod viewport;
#[cfg(feature = "desktop")]
pub use app::App;

#[cfg(feature = "desktop")]
pub use tablet::configure_native_input;
