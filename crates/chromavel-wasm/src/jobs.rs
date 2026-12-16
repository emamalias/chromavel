//! The job worker's bindings (SPEC-AST-001 section 5, "Jobs"; ADR-023): the same
//! `chromavel_engine::jobs` functions native hosts run, for a second instance of this
//! module in the browser's job worker. The worker does the store I/O (OPFS); these
//! functions only hash, probe and decode, and answer with the `HostReply` to send back.

use chromavel_engine::core::AssetHash;
use chromavel_engine::imaging::Limits;
use chromavel_engine::jobs;
use chromavel_engine::protocol::{EngineError, HostReply, Severity, codes};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const JOB_IMPORT: &str = r#"import type { HostReply } from "../src/generated/protocol";"#;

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
