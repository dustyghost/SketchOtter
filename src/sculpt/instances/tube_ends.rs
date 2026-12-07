use serde::{Deserialize, Serialize};

pub const MIN_TUBE_END_LENGTH: f32 = 0.1;
pub const MAX_TUBE_END_LENGTH: f32 = 4.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TubeEndStyle {
    #[default]
    Flat,
    Rounded,
    Pointed,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TubeEnd {
    pub style: TubeEndStyle,
    pub length: f32,
}

impl Default for TubeEnd {
    fn default() -> Self {
        Self {
            style: TubeEndStyle::Flat,
            length: 1.,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TubeEnds {
    pub start: TubeEnd,
    pub end: TubeEnd,
}

impl TubeEnds {
    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub(super) fn has_shaped_end(self) -> bool {
        [self.start, self.end]
            .into_iter()
            .any(|end| end.style != TubeEndStyle::Flat)
    }

    pub fn validate(self) -> Result<(), String> {
        if [self.start, self.end]
            .into_iter()
            .any(|end| !(MIN_TUBE_END_LENGTH..=MAX_TUBE_END_LENGTH).contains(&end.length))
        {
            return Err("Tube end length must be between 0.1× and 4× its local radius".into());
        }
        Ok(())
    }
}
