//! The exporter extension point (SPEC-EXP-001 FR-14 – FR-18, section 6): a
//! registered output format with its options schema, and the registry that
//! validates export requests, answers `ListExporters` and `EstimateExport`,
//! and finds the exporter of an `EncodeImage` job.
//!
//! The registry names no format: the built-in PNG and JPEG exporters are
//! registered by [`builtin`] like any other, and everything that exports
//! finds them through it.

mod jpeg;
mod png;

use std::collections::BTreeMap;

use chromavel_core::{Document, NodeId, NodeKind, Size};

use crate::protocol::{
    EngineError, ErrorParam, ExportRequest, ExportTarget, ExporterInfo, ParamKind, ParamSchema,
    ParamValue, QueryResult, Severity, codes,
};

/// Option values by parameter ID.
pub type Params = BTreeMap<String, ParamValue>;

/// What an exporter needs from the export task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportInput {
    /// The output's pixels (PNG, JPEG); `VectorScene` comes with SVG and PDF.
    Raster,
}

/// How the task renders a raster export for an exporter's options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RasterPlan {
    /// Leave the exported artboard's background paint out (FR-5).
    pub omit_artboard_background: bool,
}

/// The output's pixels: RGBA8, premultiplied, gamma-encoded sRGB, rows top to
/// bottom without padding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RasterImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width × height × 4` bytes.
    pub pixels: Vec<u8>,
}

/// A registered output format (FR-14).
pub trait Exporter: std::fmt::Debug {
    /// Its ID, namespaced: `chromavel.export.png`.
    fn id(&self) -> &str;
    /// The media type of its files.
    fn media_type(&self) -> &str;
    /// The extension of its files, without the dot.
    fn extension(&self) -> &str;
    /// Its options; the schema's ID is the exporter's.
    fn options_schema(&self) -> ParamSchema;
    /// A value for every option of the schema.
    fn defaults(&self) -> Params;
    /// Whether its files can hold transparency.
    fn alpha(&self) -> bool;
    /// What it needs from the task.
    fn input(&self) -> ExportInput;
    /// How to render for these options, which the registry has validated.
    fn raster_plan(&self, options: &Params) -> RasterPlan;
    /// A rough size of the file in bytes, from the pixel count and the options
    /// alone (FR-18).
    fn estimate(&self, size: [u32; 2], options: &Params) -> u64;
    /// The file of `image` with these validated options.
    ///
    /// # Errors
    ///
    /// `export.encode_failed` or `export.out_of_memory`.
    fn encode(&self, image: RasterImage, options: &Params) -> Result<Vec<u8>, EngineError>;
}

/// The limits of an export (FR-15, FR-22).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportLimits {
    /// Longest side of the output in pixels.
    pub max_side: u32,
    /// Most pixels of the output.
    pub max_pixels: u64,
    /// Longest side of a tile in pixels.
    pub tile: u32,
}

impl Default for ExportLimits {
    /// 16,384 px per side, 64 Mpx, tiles of 2,048 px.
    fn default() -> Self {
        Self {
            max_side: 16_384,
            max_pixels: 67_108_864,
            tile: 2_048,
        }
    }
}

/// The smallest and largest scale of FR-1.
pub const SCALE_RANGE: std::ops::RangeInclusive<f64> = 0.5..=4.0;

/// The registered exporters, in registration order.
#[derive(Debug, Default)]
pub struct ExporterRegistry {
    exporters: Vec<Box<dyn Exporter>>,
}

/// A registry with the built-in exporters: PNG, then JPEG.
#[must_use]
pub fn builtin() -> ExporterRegistry {
    let mut registry = ExporterRegistry::default();
    for exporter in [
        Box::new(png::PngExporter) as Box<dyn Exporter>,
        Box::new(jpeg::JpegExporter),
    ] {
        // Built-in IDs are distinct.
        let _ = registry.register(exporter);
    }
    registry
}

/// An export request checked against the registry and the document.
#[derive(Debug)]
pub struct CheckedRequest<'r> {
    /// The exporter.
    pub exporter: &'r dyn Exporter,
    /// Every option, with its default where the request had none.
    pub options: Params,
    /// The artboard.
    pub artboard: NodeId,
    /// The output's size in pixels.
    pub size: [u32; 2],
}

impl ExporterRegistry {
    /// Registers an exporter after the others.
    ///
    /// # Errors
    ///
    /// `param.duplicate` when an exporter of its ID is registered.
    pub fn register(&mut self, exporter: Box<dyn Exporter>) -> Result<(), EngineError> {
        if self.get(exporter.id()).is_some() {
            return Err(EngineError::new(codes::PARAM_DUPLICATE, Severity::Error)
                .with_debug(format!("exporter {}", exporter.id())));
        }
        self.exporters.push(exporter);
        Ok(())
    }

    /// The exporter of this ID.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&dyn Exporter> {
        self.exporters
            .iter()
            .find(|exporter| exporter.id() == id)
            .map(AsRef::as_ref)
    }

    /// The exporters, in registration order.
    pub fn iter(&self) -> impl Iterator<Item = &dyn Exporter> {
        self.exporters.iter().map(AsRef::as_ref)
    }

    /// `ListExporters` (FR-17).
    #[must_use]
    pub fn list(&self) -> QueryResult {
        QueryResult::Exporters {
            exporters: self
                .iter()
                .map(|exporter| ExporterInfo {
                    id: exporter.id().to_owned(),
                    media_type: exporter.media_type().to_owned(),
                    extension: exporter.extension().to_owned(),
                    schema: exporter.options_schema(),
                    defaults: exporter.defaults(),
                    alpha: exporter.alpha(),
                })
                .collect(),
        }
    }

    /// The exporter of `format` and the request's options checked against its
    /// schema, with the defaults filled in (FR-16).
    ///
    /// # Errors
    ///
    /// `export.unknown_format`; `export.invalid_options` naming the option.
    pub fn options(
        &self,
        format: &str,
        options: &Params,
    ) -> Result<(&dyn Exporter, Params), EngineError> {
        let exporter = self.get(format).ok_or_else(|| {
            EngineError::new(codes::EXPORT_UNKNOWN_FORMAT, Severity::Error)
                .with_debug(format.to_owned())
        })?;
        let schema = exporter.options_schema();
        let mut checked = exporter.defaults();
        for (id, value) in options {
            let spec = schema
                .params
                .iter()
                .find(|spec| &spec.id == id)
                .ok_or_else(|| invalid_option(id))?;
            if !accepts(&spec.kind, value) {
                return Err(invalid_option(id));
            }
            checked.insert(id.clone(), value.clone());
        }
        Ok((exporter, checked))
    }

    /// Checks `request` against the registry, the document and `limits`, in
    /// the order the errors are reported: target, scale, format, options,
    /// limits (FR-15, FR-16).
    ///
    /// # Errors
    ///
    /// `export.target_not_found`, `export.invalid_options`,
    /// `export.unknown_format` or `export.too_large`.
    pub fn check(
        &self,
        request: &ExportRequest,
        document: &Document,
        limits: &ExportLimits,
    ) -> Result<CheckedRequest<'_>, EngineError> {
        let (artboard, artboard_size) = artboard(document, &request.target)?;
        check_scale(request.scale)?;
        let (exporter, options) = self.options(&request.format, &request.options)?;
        let size = within_limits(artboard_size, request.scale, limits)?;
        Ok(CheckedRequest {
            exporter,
            options,
            artboard,
            size,
        })
    }

    /// `EstimateExport` (FR-18): never an error for an invalid request.
    #[must_use]
    pub fn estimate(
        &self,
        request: &ExportRequest,
        document: &Document,
        limits: &ExportLimits,
    ) -> QueryResult {
        let artboard_size = artboard(document, &request.target).ok().map(|(_, s)| s);
        let size = artboard_size
            .filter(|_| check_scale(request.scale).is_ok())
            .and_then(|s| output_size(s, request.scale));
        let max_scale = artboard_size.and_then(|s| max_scale(s, limits));
        let (bytes, error) = match self.check(request, document, limits) {
            Ok(checked) => (
                Some(checked.exporter.estimate(checked.size, &checked.options)),
                None,
            ),
            Err(error) => (None, Some(error)),
        };
        QueryResult::ExportEstimate {
            size,
            bytes,
            max_scale,
            error,
        }
    }
}

fn invalid_option(id: &str) -> EngineError {
    EngineError::new(codes::EXPORT_INVALID_OPTIONS, Severity::Error)
        .with_param("option", ErrorParam::Text(id.to_owned()))
}

/// Whether `value` is one `kind` accepts, with nothing clamped (FR-16).
fn accepts(kind: &ParamKind, value: &ParamValue) -> bool {
    match (kind, value) {
        (
            ParamKind::Number {
                min,
                max,
                precision,
                ..
            },
            ParamValue::Number(n),
        ) => n.is_finite() && (*min..=*max).contains(n) && (*precision != 0 || n.fract() == 0.0),
        (ParamKind::Toggle, ParamValue::Bool(_)) => true,
        (ParamKind::Color { alpha }, ParamValue::Color(rgba)) => {
            rgba.iter()
                .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
                && (*alpha || rgba[3] >= 1.0)
        }
        (ParamKind::Choice { choices }, value) => choices.contains(value),
        _ => false,
    }
}

/// The artboard a target names and its size.
fn artboard(document: &Document, target: &ExportTarget) -> Result<(NodeId, Size), EngineError> {
    let ExportTarget::Artboard { id } = *target;
    match document.node(id).map(chromavel_core::Node::kind) {
        Some(NodeKind::Artboard(data)) => Ok((id, data.size())),
        _ => Err(
            EngineError::new(codes::EXPORT_TARGET_NOT_FOUND, Severity::Error)
                .with_debug(id.to_string()),
        ),
    }
}

fn check_scale(scale: f64) -> Result<(), EngineError> {
    if SCALE_RANGE.contains(&scale) {
        Ok(())
    } else {
        Err(invalid_option("scale"))
    }
}

/// One side of the output (FR-2): rounded up, except that a product within
/// 0.000001 of a whole number is that number; at least 1.
fn output_side(side: f64, scale: f64) -> Option<f64> {
    let product = side * scale;
    if !product.is_finite() || product < 0.0 {
        return None;
    }
    let nearest = product.round();
    let whole = if (product - nearest).abs() <= 1e-6 {
        nearest
    } else {
        product.ceil()
    };
    Some(whole.max(1.0))
}

/// The output's size in pixels for an artboard of `size` at `scale` (FR-2);
/// `None` when a side does not fit in `u32` or is not a number.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "checked to be a whole number in 1..=u32::MAX"
)]
pub fn output_size(size: Size, scale: f64) -> Option<[u32; 2]> {
    let side = |length| {
        output_side(length, scale)
            .filter(|whole| *whole <= f64::from(u32::MAX))
            .map(|whole| whole as u32)
    };
    Some([side(size.width)?, side(size.height)?])
}

/// The output's size within `limits`, or `export.too_large` with its params.
fn within_limits(size: Size, scale: f64, limits: &ExportLimits) -> Result<[u32; 2], EngineError> {
    let output = output_size(size, scale);
    if let Some(output) = output.filter(|output| fits(*output, limits)) {
        return Ok(output);
    }
    let [width, height] =
        [size.width, size.height].map(|side| output_side(side, scale).unwrap_or(f64::INFINITY));
    let mut error = EngineError::new(codes::EXPORT_TOO_LARGE, Severity::Warning)
        .with_param("width", ErrorParam::Number(width))
        .with_param("height", ErrorParam::Number(height))
        .with_param("maxSide", ErrorParam::Number(f64::from(limits.max_side)))
        .with_param("maxPixels", ErrorParam::Number(limits.max_pixels as f64));
    if let Some(max) = max_scale(size, limits) {
        error = error.with_param("maxScale", ErrorParam::Number(max));
    }
    Err(error)
}

fn fits([width, height]: [u32; 2], limits: &ExportLimits) -> bool {
    width <= limits.max_side
        && height <= limits.max_side
        && u64::from(width) * u64::from(height) <= limits.max_pixels
}

/// The largest scale of FR-1, to two decimals rounded down, at which an
/// artboard of `size` stays within `limits`; `None` when none does.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the hundredths of a scale of at most 4"
)]
pub fn max_scale(size: Size, limits: &ExportLimits) -> Option<f64> {
    let side = size.width.max(size.height);
    let area = size.width * size.height;
    if !(side.is_finite() && side > 0.0 && area > 0.0) {
        return None;
    }
    let bound = (f64::from(limits.max_side) / side)
        .min((limits.max_pixels as f64 / area).sqrt())
        .min(*SCALE_RANGE.end());
    let mut hundredths = (bound * 100.0 + 1e-9).floor() as i64;
    // Rounding up a side can still exceed a limit at the bound: step down.
    while hundredths >= 50 {
        let scale = hundredths as f64 / 100.0;
        if output_size(size, scale).is_some_and(|output| fits(output, limits)) {
            return Some(scale);
        }
        hundredths -= 1;
    }
    None
}

/// The value of a toggle option, `false` if absent.
fn toggle(options: &Params, id: &str) -> bool {
    matches!(options.get(id), Some(ParamValue::Bool(true)))
}

/// The value of a number option.
fn number(options: &Params, id: &str) -> Option<f64> {
    match options.get(id) {
        Some(ParamValue::Number(n)) => Some(*n),
        _ => None,
    }
}

/// An encoder's failure as the export error of FR-24.
fn encode_error(error: &chromavel_imaging::EncodeError) -> EngineError {
    let code = match error {
        chromavel_imaging::EncodeError::OutOfMemory => codes::EXPORT_OUT_OF_MEMORY,
        _ => codes::EXPORT_ENCODE_FAILED,
    };
    EngineError::new(code, Severity::Error).with_debug(error.to_string())
}

/// The bytes of `pixels` pixels at `per_pixel` bytes each, rounded.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an estimate of at most 64 Mpx at a few bytes each"
)]
fn bytes_for([width, height]: [u32; 2], per_pixel: f64) -> u64 {
    ((f64::from(width) * f64::from(height) * per_pixel).round()).max(0.0) as u64
}

#[cfg(test)]
mod tests;
