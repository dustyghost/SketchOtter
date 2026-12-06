use crate::sculpt::paths::PathMode;

pub(crate) enum PathCommand {
    Open,
    ActivateBrush,
    ActivateTube,
    ApplyTube,
    New(PathMode),
    NewRing,
    Select(u64),
    Save,
    SaveAndNext,
    SaveAndSculpt,
    Discard,
    Delete(u64),
    Reproject,
    Detach,
    Preview,
    StrokeEntirePath,
    Apply,
    CancelPreview,
    Close,
}
