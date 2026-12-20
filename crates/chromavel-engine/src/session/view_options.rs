//! The view options (SPEC-EDT-011 FR-1 – FR-3): editor state that says which
//! layout aids are shown, the rulers' unit, the grid's spacing, whether guides
//! are locked and whether gestures snap. Not saved in the document and not
//! undoable; the interface remembers them per device.

use crate::protocol::{
    CommandOutcome, EngineError, ErrorParam, Severity, ViewOptions, ViewOptionsPatch, codes,
};

use super::Session;

/// The range of `gridSpacing`, page units (FR-1).
pub const GRID_SPACING: (f64, f64) = (0.01, 100_000.0);
/// The range of `gridMajor` (FR-1).
pub const GRID_MAJOR: (u32, u32) = (1, 100);

/// `options` with the members `patch` names set (FR-2).
///
/// # Errors
///
/// `view.invalid_option`, with the member as `option`, for a value out of
/// range or not finite; nothing is set then.
pub fn patched(options: ViewOptions, patch: &ViewOptionsPatch) -> Result<ViewOptions, EngineError> {
    let invalid = |option: &str| {
        EngineError::new(codes::VIEW_INVALID_OPTION, Severity::Error)
            .with_param("option", ErrorParam::Text(option.to_owned()))
    };
    if let Some(spacing) = patch.grid_spacing
        && !(spacing.is_finite() && (GRID_SPACING.0..=GRID_SPACING.1).contains(&spacing))
    {
        return Err(invalid("gridSpacing"));
    }
    if let Some(major) = patch.grid_major
        && !(GRID_MAJOR.0..=GRID_MAJOR.1).contains(&major)
    {
        return Err(invalid("gridMajor"));
    }
    let mut out = options;
    let flags = [
        (&mut out.rulers, patch.rulers),
        (&mut out.grid, patch.grid),
        (&mut out.pixel_grid, patch.pixel_grid),
        (&mut out.guides, patch.guides),
        (&mut out.guides_locked, patch.guides_locked),
        (&mut out.snapping, patch.snapping),
        (&mut out.snap_guides, patch.snap_guides),
        (&mut out.snap_grid, patch.snap_grid),
        (&mut out.snap_objects, patch.snap_objects),
    ];
    for (slot, value) in flags {
        if let Some(value) = value {
            *slot = value;
        }
    }
    if let Some(unit) = patch.unit {
        out.unit = unit;
    }
    if let Some(spacing) = patch.grid_spacing {
        out.grid_spacing = spacing;
    }
    if let Some(major) = patch.grid_major {
        out.grid_major = major;
    }
    Ok(out)
}

impl Session {
    /// The view options (FR-1).
    #[must_use]
    pub fn view_options(&self) -> &ViewOptions {
        &self.view_options
    }

    /// `SetViewOptions` (FR-2).
    pub(super) fn set_view_options(
        &mut self,
        patch: &ViewOptionsPatch,
    ) -> Result<CommandOutcome, EngineError> {
        self.view_options = patched(self.view_options, patch)?;
        Ok(CommandOutcome::default())
    }

    /// The resolution that converts units: the document's, else 96 (FR-6).
    pub(super) fn dpi(&self) -> f64 {
        self.document.as_ref().map_or(
            chromavel_core::Document::DEFAULT_DPI,
            chromavel_core::Document::dpi,
        )
    }
}
