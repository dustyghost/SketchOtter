//! Persisted project and submodel Sculpt Layer presets.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub(crate) const MAX_SNAPSHOTS: usize = 32;
const MAX_STATES: usize = 64 * super::sculpt_layers::MAX_SCULPT_LAYERS;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayerSnapshot {
    pub(crate) id: u64,
    pub(crate) name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) model: Option<u64>,
    pub(crate) states: Vec<LayerState>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LayerState {
    pub model: u64,
    pub layer: u64,
    pub strength: f32,
    pub visible: bool,
}

pub(crate) fn validate_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.len() > 96 || name.chars().any(char::is_control) {
        return Err(
            "Snapshot names must be between 1 and 96 bytes without control characters".into(),
        );
    }
    Ok(())
}

pub(crate) fn validate(snapshots: &[LayerSnapshot]) -> Result<(), String> {
    if snapshots.len() > MAX_SNAPSHOTS {
        return Err("Keep up to 32 layer snapshots".into());
    }
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for snapshot in snapshots {
        validate_name(&snapshot.name)?;
        if snapshot.id == 0
            || !ids.insert(snapshot.id)
            || snapshot.model == Some(0)
            || !names.insert((snapshot.model, snapshot.name.as_str()))
            || !(1..=MAX_STATES).contains(&snapshot.states.len())
        {
            return Err("Invalid or duplicate layer snapshot".into());
        }
        let mut layer_ids = HashSet::new();
        for state in &snapshot.states {
            if state.model == 0
                || snapshot.model.is_some_and(|model| model != state.model)
                || state.layer == 0
                || !layer_ids.insert(state.layer)
                || !state.strength.is_finite()
                || !(0. ..=1.).contains(&state.strength)
            {
                return Err("Invalid or duplicate state in layer snapshot".into());
            }
        }
    }
    Ok(())
}
