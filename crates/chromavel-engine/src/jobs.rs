//! Host jobs (SPEC-AST-001 section 5, ADR-023): the work behind
//! [`Job`]s, the same natively and in the browser's job worker.
//!
//! [`import_asset`] and [`decode_asset`] are the store-free halves, which the
//! browser's job worker calls around its asynchronous store; [`run`] composes
//! them with a native [`AssetStore`]. [`encode_image`] is the export's
//! encoding (SPEC-EXP-001 FR-23), which the browser's encode worker calls.

pub mod project;

pub use project::{document_summary, new_document, rewrite_document};

use chromavel_core::AssetHash;
use chromavel_imaging::{ImageError, Limits};

use crate::assets::{AssetStore, StoreError};
use crate::exporters::{self, ExportLimits, ExporterRegistry, Params, RasterImage};
use crate::protocol::{
    DecodedPixels, EngineError, HostReply, HostRequest, ImportedAsset, Job, Severity, codes,
};

fn image_error(error: &ImageError) -> EngineError {
    EngineError::new(error.code(), Severity::Error).with_debug(error.detail())
}

fn store_error(error: &StoreError) -> EngineError {
    EngineError::new(codes::ASSET_STORAGE_FAILED, Severity::Error).with_debug(error.0.clone())
}

/// Hashes, probes and decodes imported `bytes`; the caller then stores them.
///
/// # Errors
///
/// `asset.too_large`, `asset.unsupported_format` or `asset.decode_failed`.
pub fn import_asset(
    bytes: &[u8],
    max_dimension: u32,
    limits: &Limits,
) -> Result<(ImportedAsset, DecodedPixels), EngineError> {
    let probe = chromavel_imaging::probe(bytes, limits).map_err(|e| image_error(&e))?;
    let image = decode_asset(probe.hash, bytes, max_dimension, limits)?;
    let asset = ImportedAsset {
        hash: probe.hash,
        media_type: probe.media_type.as_str().to_owned(),
        byte_length: probe.byte_length,
        image: probe.meta,
        animated: probe.animated,
        cmyk: probe.cmyk,
    };
    Ok((asset, image))
}

/// Decodes the stored `bytes` of an image.
///
/// # Errors
///
/// `asset.decode_failed` (also when the bytes do not match `hash`),
/// `asset.too_large` or `asset.unsupported_format`.
pub fn decode_asset(
    hash: AssetHash,
    bytes: &[u8],
    max_dimension: u32,
    limits: &Limits,
) -> Result<DecodedPixels, EngineError> {
    if chromavel_imaging::hash(bytes) != hash {
        return Err(
            EngineError::new(codes::ASSET_DECODE_FAILED, Severity::Error)
                .with_debug("stored bytes do not match their hash"),
        );
    }
    let image =
        chromavel_imaging::decode(bytes, max_dimension, limits).map_err(|e| image_error(&e))?;
    Ok(DecodedPixels {
        width: image.width,
        height: image.height,
        levels: image.levels,
        pixels: image.pixels,
        downscaled_from: image.downscaled_from.map(|(w, h)| [w, h]),
    })
}

fn encode_failed(debug: impl Into<String>) -> EngineError {
    EngineError::new(codes::EXPORT_ENCODE_FAILED, Severity::Error).with_debug(debug)
}

/// Encodes an export's pixels with exporter `format` of `registry` (SPEC-EXP-001
/// FR-23, TR-7): the buffer must hold `width × height × 4` bytes, the size
/// lie within the export limits, and the options pass the exporter's schema.
///
/// # Errors
///
/// `export.encode_failed` for a request that fails those checks or an encoder
/// error, `export.out_of_memory` when the encoder cannot reserve its buffer.
pub fn encode_image(
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    format: &str,
    options: &Params,
    registry: &ExporterRegistry,
) -> Result<Vec<u8>, EngineError> {
    let limits = ExportLimits::default();
    let pixel_count = u64::from(width) * u64::from(height);
    if width == 0
        || height == 0
        || width > limits.max_side
        || height > limits.max_side
        || pixel_count > limits.max_pixels
    {
        return Err(encode_failed(format!("size {width} × {height}")));
    }
    if u64::try_from(pixels.len()).ok() != Some(pixel_count * 4) {
        return Err(encode_failed(format!(
            "{} bytes for {width} × {height} pixels",
            pixels.len()
        )));
    }
    let (exporter, options) = registry
        .options(format, options)
        .map_err(|error| encode_failed(format!("{}: {format}", error.code)))?;
    exporter.encode(
        RasterImage {
            width,
            height,
            pixels,
        },
        &options,
    )
}

/// Performs `request` against `store`, with the built-in exporters.
pub fn run(request: HostRequest, store: &mut dyn AssetStore, limits: &Limits) -> HostReply {
    run_with(request, store, limits, &exporters::builtin())
}

/// [`run`] with the exporters of `registry`, for hosts that register their own
/// (SPEC-EXP-001 T-13).
pub fn run_with(
    request: HostRequest,
    store: &mut dyn AssetStore,
    limits: &Limits,
    registry: &ExporterRegistry,
) -> HostReply {
    let job = match request {
        HostRequest::Job { job } => job,
        HostRequest::LoadFont { .. } => {
            return HostReply::Failed {
                error: EngineError::new(codes::MALFORMED_MESSAGE, Severity::Error)
                    .with_debug("a font load is not a job"),
            };
        }
    };
    let result = match job {
        Job::ImportAsset {
            bytes,
            max_dimension,
        } => import_asset(&bytes, max_dimension, limits).and_then(|(asset, image)| {
            store
                .put(asset.hash, &bytes)
                .map_err(|e| store_error(&e))
                .map(|()| HostReply::Imported { asset, image })
        }),
        Job::DecodeImage {
            hash,
            max_dimension,
        } => match store.get(hash) {
            Ok(Some(bytes)) => decode_asset(hash, &bytes, max_dimension, limits)
                .map(|image| HostReply::Decoded { image }),
            Ok(None) => Err(EngineError::new(codes::ASSET_MISSING, Severity::Warning)
                .with_param("hash", crate::protocol::ErrorParam::Text(hash.to_string()))),
            Err(e) => Err(store_error(&e)),
        },
        Job::CheckAssets { hashes } => hashes
            .into_iter()
            .filter_map(|hash| match store.contains(hash) {
                Ok(true) => Some(Ok(hash)),
                Ok(false) => None,
                Err(e) => Some(Err(store_error(&e))),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(|present| HostReply::AssetsChecked { present }),
        Job::EncodeImage {
            width,
            height,
            pixels,
            format,
            options,
        } => encode_image(width, height, pixels, &format, &options, registry)
            .map(|bytes| HostReply::Encoded { bytes }),
    };
    result.unwrap_or_else(|error| HostReply::Failed { error })
}
