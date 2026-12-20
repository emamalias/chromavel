//! The JPEG exporter (SPEC-EXP-001 FR-4, FR-8).

use chromavel_imaging::{JpegOptions, encode_jpeg_image};

use super::{
    ExportInput, Exporter, Params, RasterImage, RasterPlan, bytes_for, encode_error, number,
};
use crate::protocol::{EngineError, ParamKind, ParamSchema, ParamSpec, ParamUnit, ParamValue};

const ID: &str = "chromavel.export.jpeg";
const QUALITY: &str = "chromavel.export.jpeg.quality";
const BACKGROUND: &str = "chromavel.export.jpeg.background";
const DEFAULT_QUALITY: f64 = 90.0;

/// Bytes per pixel at these qualities, interpolated linearly between them
/// (section 6).
const ESTIMATE: [(f64, f64); 5] = [
    (1.0, 0.03),
    (50.0, 0.1),
    (75.0, 0.15),
    (90.0, 0.3),
    (100.0, 0.8),
];

/// `chromavel.export.jpeg`.
#[derive(Debug)]
pub(super) struct JpegExporter;

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a validated whole number in 1..=100"
)]
fn quality(options: &Params) -> u8 {
    number(options, QUALITY)
        .unwrap_or(DEFAULT_QUALITY)
        .clamp(1.0, 100.0) as u8
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a validated channel in 0..=1, scaled to 0..=255"
)]
fn background(options: &Params) -> [u8; 3] {
    match options.get(BACKGROUND) {
        Some(ParamValue::Color([r, g, b, _])) => {
            [*r, *g, *b].map(|c| (f64::from(c).clamp(0.0, 1.0) * 255.0).round() as u8)
        }
        _ => [255; 3],
    }
}

impl Exporter for JpegExporter {
    fn id(&self) -> &str {
        ID
    }

    fn media_type(&self) -> &str {
        "image/jpeg"
    }

    fn extension(&self) -> &str {
        "jpg"
    }

    fn options_schema(&self) -> ParamSchema {
        ParamSchema {
            id: ID.to_owned(),
            params: vec![
                ParamSpec {
                    id: QUALITY.to_owned(),
                    kind: ParamKind::Number {
                        min: 1.0,
                        max: 100.0,
                        step: 1.0,
                        precision: 0,
                        unit: ParamUnit::None,
                        slider: true,
                    },
                    wide: true,
                    default: None,
                },
                ParamSpec {
                    id: BACKGROUND.to_owned(),
                    kind: ParamKind::Color { alpha: false },
                    wide: true,
                    default: None,
                },
            ],
            switch: None,
            group: None,
        }
    }

    fn defaults(&self) -> Params {
        Params::from([
            (QUALITY.to_owned(), ParamValue::Number(DEFAULT_QUALITY)),
            (BACKGROUND.to_owned(), ParamValue::Color([1.0; 4])),
        ])
    }

    fn alpha(&self) -> bool {
        false
    }

    fn input(&self) -> ExportInput {
        ExportInput::Raster
    }

    fn raster_plan(&self, _options: &Params) -> RasterPlan {
        RasterPlan::default()
    }

    fn estimate(&self, size: [u32; 2], options: &Params) -> u64 {
        let q = f64::from(quality(options));
        let per_pixel =
            ESTIMATE
                .windows(2)
                .find(|pair| q <= pair[1].0)
                .map_or(ESTIMATE[4].1, |pair| {
                    let ((q0, b0), (q1, b1)) = (pair[0], pair[1]);
                    b0 + (b1 - b0) * (q - q0) / (q1 - q0)
                });
        bytes_for(size, per_pixel)
    }

    fn encode(&self, image: RasterImage, options: &Params) -> Result<Vec<u8>, EngineError> {
        let jpeg = JpegOptions {
            quality: quality(options),
            background: background(options),
        };
        encode_jpeg_image(image.width, image.height, image.pixels, &jpeg)
            .map_err(|error| encode_error(&error))
    }
}
