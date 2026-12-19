//! The job worker's bindings (SPEC-AST-001 section 5, "Jobs"; ADR-023): the same
//! `chromavel_engine::jobs` functions native hosts run, for a second instance of this
//! module in the browser's job worker. The worker does the store I/O (OPFS); these
//! functions only hash, probe, decode and encode, and answer with the `HostReply` to
//! send back. [`encode_job`] runs in the encode worker of an export (SPEC-EXP-001 FR-23).

use std::collections::BTreeMap;

use chromavel_engine::core::AssetHash;
use chromavel_engine::exporters;
use chromavel_engine::imaging::Limits;
use chromavel_engine::jobs;
use chromavel_engine::protocol::{EngineError, HostReply, ParamValue, Severity, codes};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const JOB_IMPORT: &str =
    r#"import type { HostReply, ParamValue } from "../src/generated/protocol";"#;

/// Hashes, probes and decodes the bytes of an `ImportAsset` job. Returns `Imported`
/// (the worker then puts the bytes under `asset.hash`) or `Failed`.
#[wasm_bindgen(js_name = importJob, unchecked_return_type = "HostReply")]
#[must_use]
pub fn import_job(bytes: &[u8], max_dimension: u32) -> JsValue {
    let reply = match jobs::import_asset(bytes, max_dimension, &Limits::default()) {
        Ok((asset, image)) => HostReply::Imported { asset, image },
        Err(error) => HostReply::Failed { error },
    };
    crate::to_js_value(&reply)
}

/// Decodes the stored bytes of asset `hash` for a `DecodeImage` job. Returns `Decoded`
/// or `Failed`; `asset.decode_failed` if the bytes do not match the hash.
#[wasm_bindgen(js_name = decodeJob, unchecked_return_type = "HostReply")]
#[must_use]
pub fn decode_job(hash: &str, bytes: &[u8], max_dimension: u32) -> JsValue {
    let reply = match hash.parse::<AssetHash>() {
        Ok(hash) => match jobs::decode_asset(hash, bytes, max_dimension, &Limits::default()) {
            Ok(image) => HostReply::Decoded { image },
            Err(error) => HostReply::Failed { error },
        },
        Err(_) => HostReply::Failed {
            error: EngineError::new(codes::ASSET_DECODE_FAILED, Severity::Error)
                .with_debug(format!("not an asset hash: {hash}")),
        },
    };
    crate::to_js_value(&reply)
}

/// Encodes an export's pixels for an `EncodeImage` job (SPEC-EXP-001 FR-23, TR-7)
/// with the built-in exporter `format` and its `options` (a record of parameter
/// values). Returns `Encoded` or `Failed` (`export.encode_failed`,
/// `export.out_of_memory`).
#[wasm_bindgen(js_name = encodeJob, unchecked_return_type = "HostReply")]
#[must_use]
pub fn encode_job(
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    format: &str,
    #[wasm_bindgen(unchecked_param_type = "Record<string, ParamValue>")] options: JsValue,
) -> JsValue {
    let reply = serde_wasm_bindgen::from_value::<BTreeMap<String, ParamValue>>(options)
        .map_err(|error| {
            EngineError::new(codes::EXPORT_ENCODE_FAILED, Severity::Error)
                .with_debug(format!("options: {error}"))
        })
        .and_then(|options| {
            jobs::encode_image(
                width,
                height,
                pixels,
                format,
                &options,
                &exporters::builtin(),
            )
        });
    crate::to_js_value(&match reply {
        Ok(bytes) => HostReply::Encoded { bytes },
        Err(error) => HostReply::Failed { error },
    })
}
