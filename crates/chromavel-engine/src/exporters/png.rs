//! The PNG exporter (SPEC-EXP-001 FR-3, FR-5, FR-8, FR-26).

use chromavel_imaging::{PngCompression, PngOptions, encode_png_image};

use super::{
    ExportInput, Exporter, Params, RasterImage, RasterPlan, bytes_for, encode_error, toggle,
};
use crate::protocol::{EngineError, ParamKind, ParamSchema, ParamSpec, ParamValue};

const ID: &str = "chromavel.export.png";
const TRANSPARENT: &str = "chromavel.export.png.transparent";
const COMPRESSION: &str = "chromavel.export.png.compression";
const LEVELS: [&str; 3] = ["fast", "balanced", "small"];

/// `chromavel.export.png`.
#[derive(Debug)]
pub(super) struct PngExporter;

fn compression(options: &Params) -> PngCompression {
    match options.get(COMPRESSION) {
        Some(ParamValue::Text(level)) if level == "fast" => PngCompression::Fast,
        Some(ParamValue::Text(level)) if level == "small" => PngCompression::Small,
        _ => PngCompression::Balanced,
    }
}

impl Exporter for PngExporter {
    fn id(&self) -> &str {
        ID
    }

    fn media_type(&self) -> &str {
        "image/png"
    }

    fn extension(&self) -> &str {
        "png"
    }

    fn options_schema(&self) -> ParamSchema {
        ParamSchema {
            id: ID.to_owned(),
            params: vec![
                ParamSpec {
                    id: TRANSPARENT.to_owned(),
                    kind: ParamKind::Toggle,
                    wide: true,
                    default: None,
                },
                ParamSpec {
                    id: COMPRESSION.to_owned(),
                    kind: ParamKind::Choice {
                        choices: LEVELS
                            .map(|level| ParamValue::Text(level.to_owned()))
                            .to_vec(),
                    },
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
            (TRANSPARENT.to_owned(), ParamValue::Bool(false)),
            (
                COMPRESSION.to_owned(),
                ParamValue::Text("balanced".to_owned()),
            ),
        ])
    }

    fn alpha(&self) -> bool {
        true
    }

    fn input(&self) -> ExportInput {
        ExportInput::Raster
    }

    fn raster_plan(&self, options: &Params) -> RasterPlan {
        RasterPlan {
            omit_artboard_background: toggle(options, TRANSPARENT),
        }
    }

    fn estimate(&self, size: [u32; 2], options: &Params) -> u64 {
        let alpha = if toggle(options, TRANSPARENT) {
            1.25
        } else {
            1.0
        };
        let level = match compression(options) {
            PngCompression::Fast => 1.6,
            PngCompression::Balanced => 1.0,
            PngCompression::Small => 0.95,
        };
        bytes_for(size, 0.5 * alpha * level)
    }

    fn encode(&self, image: RasterImage, options: &Params) -> Result<Vec<u8>, EngineError> {
        let png = PngOptions {
            compression: compression(options),
            keep_alpha: toggle(options, TRANSPARENT),
        };
        encode_png_image(image.width, image.height, image.pixels, &png)
            .map_err(|error| encode_error(&error))
    }
}
