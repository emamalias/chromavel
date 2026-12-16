// Saving a project as the browser will (SPEC-ENG-004 T-11): the document goes
// through the session (`LoadDocument`, then `SerializeDocument`), the assets
// through an asset store, and `chromavel-io` writes the archive. Included by
// `chromavel-cli/tests/format_fixtures.rs` natively and by
// `chromavel-wasm/tests/project.rs` in WebAssembly, which must write the same
// bytes.

use std::io::Cursor;

use chromavel_engine::assets::{AssetStore, MemoryStore};
use chromavel_engine::io::{
    Limits, Manifest, document_from_json, document_to_json, read_project, write_project,
};
use chromavel_engine::protocol::{Command, Query, QueryResult, SessionConfig};
use chromavel_engine::session::{SequentialHost, Session};

/// The project file `file`, opened and saved again through a session.
fn save_through_session(file: &[u8]) -> Vec<u8> {
    let mut project = read_project(Cursor::new(file), &Limits::default()).expect("opens");
    let mut store = MemoryStore::new();
    let hashes: Vec<_> = project.available_assets().collect();
    for hash in hashes {
        let bytes = project.asset(hash).expect("readable").expect("present");
        store.put(hash, &bytes).expect("stored");
    }
    let thumbnail = project.thumbnail().expect("readable");
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session
        .dispatch(Command::LoadDocument {
            bytes: document_to_json(&project.document).expect("writes"),
            format_version: None,
        })
        .expect("loads");
    let Ok(QueryResult::Document {
        bytes,
        format_version,
    }) = session.query(&Query::SerializeDocument)
    else {
        panic!("SerializeDocument failed");
    };
    let (document, _) =
        document_from_json(&bytes, format_version, &Limits::default()).expect("reads");
    let manifest = Manifest::new(
        &document,
        project.manifest.created.clone(),
        project.manifest.modified.clone(),
    );
    let mut source = |hash| Ok(store.get(hash).expect("store"));
    write_project(
        &document,
        &manifest,
        &mut source,
        thumbnail.as_deref(),
        Cursor::new(Vec::new()),
    )
    .expect("writes")
    .0
    .into_inner()
}
