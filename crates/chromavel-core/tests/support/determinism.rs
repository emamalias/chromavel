// SPEC-COL-001 T-3 support, included with `include!` by the native test
// (`chromavel-core/tests/determinism.rs`), the WebAssembly test
// (`chromavel-wasm/tests/determinism.rs`) and the fixture writer (in
// `chromavel-core/src/remote.rs`), so that all three replay and print a
// document the same way.

/// The document every transaction log starts from.
pub(crate) fn initial_document() -> chromavel_core::Document {
    chromavel_core::Document::new(
        &mut chromavel_core::SequentialIds::new(),
        "Determinism",
        "Page 1",
    )
}

/// Replays a log, one transaction per line in op format version 1, from
/// [`initial_document`].
#[allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test support: clippy.toml exempts only #[test] functions and #[cfg(test)] modules"
)]
pub(crate) fn replay(log: &str) -> chromavel_core::Document {
    let mut doc = initial_document();
    // Inverse transaction IDs only; they do not reach the document.
    let mut ids = chromavel_core::SequentialIds::new();
    for (number, line) in log.lines().enumerate() {
        let tx = chromavel_core::decode_transaction(line)
            .unwrap_or_else(|reason| panic!("line {}: {reason}", number + 1));
        doc.apply_transaction(&tx, chromavel_core::ApplyMode::Strict, &mut ids)
            .unwrap_or_else(|error| panic!("line {}: {error}", number + 1));
    }
    doc
}

/// The document as pretty JSON: its properties, then every page with its
/// nodes in pre-order, then its assets. Node and page members use the op
/// format's encoding.
#[allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test support: clippy.toml exempts only #[test] functions and #[cfg(test)] modules"
)]
pub(crate) fn dump(doc: &chromavel_core::Document) -> String {
    use chromavel_core::ParentRef;

    let pages: Vec<serde_json::Value> = doc
        .pages()
        .iter()
        .map(|&id| {
            let mut nodes = Vec::new();
            for &top in doc.children(ParentRef::Page(id)) {
                for node in std::iter::once(top).chain(doc.descendants(top)) {
                    nodes.push(serde_json::to_value(doc.node(node)).expect("serializable"));
                }
            }
            serde_json::json!({ "page": doc.page(id), "nodes": nodes })
        })
        .collect();
    let assets: Vec<&chromavel_core::AssetRef> = doc.assets().collect();
    let value = serde_json::json!({
        "id": doc.id(),
        "name": doc.name(),
        "dpi": doc.dpi(),
        "extensions": doc.extensions(),
        "unknown": doc.unknown_members(),
        "pages": pages,
        "assets": assets,
    });
    serde_json::to_string_pretty(&value).expect("serializable") + "\n"
}
