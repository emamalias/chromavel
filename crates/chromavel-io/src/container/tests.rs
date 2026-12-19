//! SPEC-ENG-004 T-6 – T-9 for archives, and the writer.

use std::io::Cursor;

use chromavel_core::{Limits as DocumentLimits, document_from_value};
use serde_json::{Value, json};

use super::*;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot really a PNG, but bytes with a hash";
const BLOB: &[u8] = b"bytes of another asset";

fn id(raw: u128) -> String {
    format!("{raw:032x}")
}

/// A document with two images, one PNG and one of another type, and an
/// unreferenced asset.
fn document() -> Document {
    let png = sha256(PNG).to_string();
    let blob = sha256(BLOB).to_string();
    let unused = sha256(b"unused").to_string();
    let image = |n: u128, hash: &str| json!({ "id": id(n), "kind": "image", "name": "Image", "asset": hash, "size": [4.0, 3.0] });
    let value: Value = json!({
        "id": id(1), "name": "Doc",
        "assets": {
            png.clone(): { "media_type": "image/png", "byte_length": PNG.len() },
            blob.clone(): { "media_type": "application/octet-stream", "byte_length": BLOB.len() },
            unused: { "media_type": "image/png", "byte_length": 6 }
        },
        "pages": [{ "id": id(2), "name": "Page 1", "children": [image(3, &png), image(4, &blob)] }]
    });
    document_from_value(value, &DocumentLimits::default())
        .expect("valid")
        .document
}

fn manifest(doc: &Document) -> Manifest {
    Manifest::new(doc, "2026-12-15T10:00:00Z", "2026-12-16T08:30:00Z")
}

/// The bytes of every asset, by hash.
fn source(hash: AssetHash) -> io::Result<Option<Vec<u8>>> {
    Ok([PNG, BLOB, b"unused"]
        .into_iter()
        .find(|bytes| sha256(bytes) == hash)
        .map(<[u8]>::to_vec))
}

fn write(doc: &Document, assets: &mut dyn AssetSource) -> (Vec<u8>, WriteSummary) {
    let (cursor, summary) = write_project(
        doc,
        &manifest(doc),
        assets,
        Some(b"thumbnail bytes"),
        Cursor::new(Vec::new()),
    )
    .expect("writes");
    (cursor.into_inner(), summary)
}

fn read(bytes: &[u8]) -> Result<LoadedProject<Cursor<&[u8]>>, FormatError> {
    read_project(Cursor::new(bytes), &Limits::default())
}

/// An archive with these entries, deflated, in this order.
fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default());
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        zip.start_file(*name, options).expect("entry");
        zip.write_all(bytes).expect("bytes");
    }
    zip.finish().expect("finish").into_inner()
}

fn manifest_json(version: u32) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "format": "chromavel", "format_version": version,
        "generator": { "name": "Chromavel", "version": "9.0.0" },
        "document_id": id(1), "created": "2026-12-15T10:00:00Z",
        "modified": "2026-12-15T10:00:00Z", "future_member": true
    }))
    .expect("bytes")
}

fn document_json() -> Vec<u8> {
    document_to_json(&document()).expect("bytes")
}

fn code(result: Result<LoadedProject<Cursor<&[u8]>>, FormatError>) -> String {
    match result {
        Ok(_) => "loaded".into(),
        Err(error) => error.code().into(),
    }
}

#[test]
fn written_project_reads_back_with_its_assets() {
    let doc = document();
    let (bytes, summary) = write(&doc, &mut source);
    assert!(summary.missing_assets.is_empty());
    // The same inputs give the same bytes.
    assert_eq!(write(&doc, &mut source).0, bytes);

    let mut project = read(&bytes).expect("reads");
    assert_eq!(project.document, doc);
    assert_eq!(project.manifest, manifest(&doc));
    assert!(project.report.is_clean(), "{:?}", project.report);
    assert_eq!(
        project.asset(sha256(PNG)).expect("reads"),
        Some(PNG.to_vec())
    );
    assert_eq!(
        project.asset(sha256(BLOB)).expect("reads"),
        Some(BLOB.to_vec())
    );
    // Unreferenced assets are not written (section 9).
    assert_eq!(project.asset(sha256(b"unused")).expect("reads"), None);
    assert_eq!(project.available_assets().count(), 2);
    assert_eq!(
        project.thumbnail().expect("reads"),
        Some(b"thumbnail bytes".to_vec())
    );
}

// Step 5: manifest first, then the document, thumbnail and assets by hash;
// compressed images stored as they are, everything else deflated.
#[test]
fn writer_puts_the_manifest_first_and_stores_compressed_assets() {
    let (bytes, _) = write(&document(), &mut source);
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("archive");
    let mut assets = vec![
        (
            asset_entry_name(sha256(PNG), "image/png"),
            CompressionMethod::Stored,
        ),
        (
            asset_entry_name(sha256(BLOB), "application/octet-stream"),
            CompressionMethod::Deflated,
        ),
    ];
    assets.sort_by(|a, b| a.0.cmp(&b.0));
    let mut expected = vec![
        ("manifest.json".to_owned(), CompressionMethod::Deflated),
        ("document.json".to_owned(), CompressionMethod::Deflated),
        ("thumbnail.png".to_owned(), CompressionMethod::Stored),
    ];
    expected.extend(assets);
    let actual: Vec<(String, CompressionMethod)> = (0..zip.len())
        .map(|i| {
            let file = zip.by_index(i).expect("entry");
            (file.name().expect("name").into_owned(), file.compression())
        })
        .collect();
    assert_eq!(actual, expected);
    assert!(actual.iter().any(|(name, _)| name.ends_with(".png")));
    assert!(actual.iter().any(|(name, _)| name.ends_with(".bin")));
}

// T-6: a version 2 manifest is refused with both versions.
#[test]
fn t6_newer_manifest_is_refused_with_both_versions() {
    let bytes = archive(&[
        ("manifest.json", &manifest_json(2)),
        ("document.json", b"{}"),
    ]);
    match read(&bytes) {
        Err(
            error @ FormatError::TooNew {
                file: 2,
                supported: 1,
            },
        ) => {
            assert_eq!(error.code(), "format.too_new");
        }
        other => panic!("expected too new, got {:?}", other.map(|_| ())),
    }
    // The current version with an unknown manifest member opens.
    let bytes = archive(&[
        ("manifest.json", &manifest_json(1)),
        ("document.json", &document_json()),
    ]);
    assert_eq!(code(read(&bytes)), "loaded");
}

#[test]
fn files_that_are_not_projects_are_refused() {
    assert_eq!(code(read(b"not a zip archive")), "format.not_a_project");
    assert_eq!(code(read(&[])), "format.not_a_project");
    let doc = document_json();
    // The manifest must come first.
    let bytes = archive(&[
        ("document.json", &doc),
        ("manifest.json", &manifest_json(1)),
    ]);
    assert_eq!(code(read(&bytes)), "format.not_a_project");
    let other =
        serde_json::to_vec(&json!({ "format": "other", "format_version": 1 })).expect("json");
    let bytes = archive(&[("manifest.json", &other), ("document.json", &doc)]);
    assert_eq!(code(read(&bytes)), "format.not_a_project");
    let bytes = archive(&[("manifest.json", b"[1, 2"), ("document.json", &doc)]);
    assert_eq!(code(read(&bytes)), "format.not_a_project");
    // A manifest without the document, or a document that is not JSON.
    let bytes = archive(&[("manifest.json", &manifest_json(1))]);
    assert_eq!(code(read(&bytes)), "format.corrupt");
    let bytes = archive(&[
        ("manifest.json", &manifest_json(1)),
        ("document.json", b"{\"id\""),
    ]);
    assert_eq!(code(read(&bytes)), "format.corrupt");
}

fn exceeded(bytes: &[u8], limits: &Limits) -> &'static str {
    match read_project(Cursor::new(bytes), limits) {
        Err(FormatError::LimitExceeded { limit, .. }) => limit,
        other => panic!("expected a limit, got {:?}", other.map(|_| ())),
    }
}

// T-7: each limit, triggered by a crafted archive.
#[test]
fn t7_each_limit_is_enforced() {
    let manifest = manifest_json(1);
    let doc = document_json();
    let base = archive(&[("manifest.json", &manifest), ("document.json", &doc)]);
    let with = |change: fn(&mut Limits)| {
        let mut limits = Limits::default();
        change(&mut limits);
        limits
    };
    assert_eq!(exceeded(&base, &with(|l| l.max_entries = 1)), "max_entries");
    assert_eq!(
        exceeded(&base, &with(|l| l.max_document_bytes = 100)),
        "max_document_bytes"
    );
    assert_eq!(
        exceeded(&base, &with(|l| l.max_manifest_bytes = 10)),
        "max_manifest_bytes"
    );
    assert_eq!(
        exceeded(&base, &with(|l| l.max_total_bytes = 100)),
        "max_total_bytes"
    );
    let (bytes, _) = write(&document(), &mut source);
    assert_eq!(
        exceeded(&bytes, &with(|l| l.max_asset_bytes = 10)),
        "max_asset_bytes"
    );
    let deep = format!("{}{}", "[".repeat(500), "]".repeat(500));
    let nested = archive(&[
        ("manifest.json", &manifest),
        ("document.json", deep.as_bytes()),
    ]);
    assert_eq!(exceeded(&nested, &Limits::default()), "max_json_depth");

    // A decompression bomb: 64 MB of spaces as `document.json` deflates to
    // well under 1 MB, past the 200:1 ratio long before the size limit.
    let spaces = vec![b' '; 64 << 20];
    let bomb = archive(&[("manifest.json", &manifest), ("document.json", &spaces)]);
    assert!(bomb.len() < 1 << 20);
    assert_eq!(
        exceeded(&bomb, &with(|l| l.max_document_bytes = 1 << 30)),
        "max_ratio"
    );
}

// T-8: names outside the format, including path traversal, are ignored;
// duplicate names make the archive corrupt.
#[test]
fn t8_path_traversal_is_ignored_and_duplicates_refused() {
    let manifest = manifest_json(1);
    let doc = document_json();
    let bytes = archive(&[
        ("manifest.json", &manifest),
        ("document.json", &doc),
        ("../escape.json", b"x"),
        ("/etc/passwd", b"x"),
        ("assets/../../document.json", b"x"),
        ("assets/not-a-hash.png", b"x"),
        ("notes.txt", b"x"),
    ]);
    let project = read(&bytes).expect("loads");
    assert_eq!(
        project.report.ignored_entries,
        [
            "../escape.json",
            "/etc/passwd",
            "assets/../../document.json",
            "assets/not-a-hash.png",
            "notes.txt"
        ]
    );
    // Nothing under `assets/` matched, so both images are missing.
    assert_eq!(project.report.missing_assets.len(), 2);

    // Two entries with one name: written under names of the same length,
    // then renamed in both headers.
    let mut bytes = archive(&[
        ("manifest.json", &manifest),
        ("document.json", &doc),
        ("thumbnail.png", b"one"),
        ("thumbnaiX.png", b"two"),
    ]);
    let (from, to) = (b"thumbnaiX.png", b"thumbnail.png");
    let mut at = 0;
    while let Some(offset) = bytes[at..].windows(from.len()).position(|w| w == from) {
        let start = at + offset;
        bytes[start..start + to.len()].copy_from_slice(to);
        at = start + to.len();
    }
    assert_eq!(code(read(&bytes)), "format.corrupt");
}

// T-9: missing and hash-mismatched assets are reported; the document opens.
#[test]
fn t9_missing_and_mismatched_assets_are_reported() {
    let doc = document();
    let (bytes, summary) = write(&doc, &mut |hash: AssetHash| {
        Ok((hash == sha256(PNG)).then(|| PNG.to_vec()))
    });
    assert_eq!(summary.missing_assets, [sha256(BLOB)]);
    let mut project = read(&bytes).expect("opens");
    assert_eq!(project.document, doc, "the reference is kept");
    assert_eq!(project.report.missing_assets, [sha256(BLOB)]);
    assert!(project.report.damaged_assets.is_empty());
    assert_eq!(project.asset(sha256(BLOB)).expect("reads"), None);

    // The PNG's entry holds other bytes.
    let (bytes, _) = write(&doc, &mut |hash: AssetHash| {
        Ok(Some(if hash == sha256(PNG) {
            b"tampered".to_vec()
        } else {
            BLOB.to_vec()
        }))
    });
    let mut project = read(&bytes).expect("opens");
    assert_eq!(project.report.damaged_assets, [sha256(PNG)]);
    assert!(project.report.missing_assets.is_empty());
    assert!(!project.report.is_clean());
    assert_eq!(project.asset(sha256(PNG)).expect("reads"), None);
    assert_eq!(
        project.asset(sha256(BLOB)).expect("reads"),
        Some(BLOB.to_vec())
    );
}

#[test]
fn asset_entries_may_omit_the_extension() {
    let doc = document_json();
    let png = format!("assets/{}", sha256(PNG));
    let blob = format!("assets/{}.dat", sha256(BLOB));
    let bytes = archive(&[
        ("manifest.json", &manifest_json(1)),
        ("document.json", &doc),
        (&png, PNG),
        (&blob, BLOB),
    ]);
    let mut project = read(&bytes).expect("opens");
    assert!(project.report.is_clean(), "{:?}", project.report);
    assert_eq!(
        project.asset(sha256(PNG)).expect("reads"),
        Some(PNG.to_vec())
    );
}

/// SPEC-EDT-009 T-4: the stepped writer gives `write_project`'s bytes, with
/// all, some and none of the assets and without a thumbnail.
#[test]
fn project_writer_gives_the_bytes_of_write_project() {
    let doc = document();
    let manifest = manifest(&doc);
    let available = [None, Some(sha256(PNG))];
    for only in available {
        for thumbnail in [Some(&b"thumbnail bytes"[..]), None] {
            let mut assets = |hash: AssetHash| -> io::Result<Option<Vec<u8>>> {
                match only {
                    Some(only) if only != hash => Ok(None),
                    _ => source(hash),
                }
            };
            let (expected, expected_summary) = write_project(
                &doc,
                &manifest,
                &mut assets,
                thumbnail,
                Cursor::new(Vec::new()),
            )
            .expect("writes");
            let mut writer =
                ProjectWriter::new(&doc, &manifest, thumbnail, Cursor::new(Vec::new()))
                    .expect("starts");
            assert_eq!(writer.pending(), {
                let mut both = [sha256(PNG), sha256(BLOB)];
                both.sort();
                both
            });
            while let Some(&hash) = writer.pending().first() {
                writer
                    .add_asset(hash, assets(hash).unwrap().as_deref())
                    .expect("adds");
            }
            let (bytes, summary) = writer.finish().expect("finishes");
            assert_eq!(bytes.into_inner(), expected.into_inner());
            assert_eq!(summary, expected_summary);
        }
    }
}

#[test]
fn project_writer_refuses_assets_out_of_order_and_counts_the_rest_missing() {
    let doc = document();
    let manifest = manifest(&doc);
    let mut writer =
        ProjectWriter::new(&doc, &manifest, None, Cursor::new(Vec::new())).expect("starts");
    let second = writer.pending()[1];
    let error = writer
        .add_asset(second, Some(b"x"))
        .expect_err("out of order");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert_eq!(writer.pending().len(), 2, "nothing was added");
    let (bytes, summary) = writer.finish().expect("finishes");
    assert_eq!(summary.missing_assets.len(), 2);
    let project = read(bytes.get_ref()).expect("opens");
    assert_eq!(project.report.missing_assets.len(), 2);
}
