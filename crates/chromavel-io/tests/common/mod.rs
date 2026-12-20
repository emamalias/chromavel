//! Documents shared by the integration tests.

#![allow(dead_code, reason = "each test file uses part of the module")]

use chromavel_core::{Document, Limits, document_from_value};
use serde_json::{Value, json};

/// An ID from a small number.
pub fn id(raw: u128) -> String {
    format!("{raw:032x}")
}

/// A hash from a small number.
pub fn hash(raw: u128) -> String {
    format!("{raw:064x}")
}

/// The reference document of non-functional-requirements.md as `document.json`:
/// one 3840 × 2160 artboard with 100 nodes, 10 photos of 12 MP, 40 text nodes
/// and 50 shapes; and two guides on its page (SPEC-EDT-011 T-5), so that the
/// loader fuzz test mutates them too.
pub fn reference_value() -> Value {
    let mut next = 10;
    let mut fresh = || {
        next += 1;
        id(next)
    };
    let mut children = Vec::new();
    let mut assets = serde_json::Map::new();
    for photo in 0..10u32 {
        let hash = hash(u128::from(photo) + 1);
        assets.insert(
            hash.clone(),
            json!({
                "media_type": "image/jpeg", "byte_length": 4_800_000, "name": format!("photo-{photo}.jpg"),
                "image": { "width": 4000, "height": 3000, "has_alpha": false, "orientation": 1, "has_color_profile": true }
            }),
        );
        children.push(json!({
            "id": fresh(), "kind": "image", "name": format!("Photo {photo}"), "asset": hash,
            "size": [1200.0, 900.0],
            "transform": [1.0, 0.0, 0.0, 1.0, f64::from(photo % 3) * 1250.0, f64::from(photo / 3) * 520.0]
        }));
    }
    for shape in 0..50u32 {
        let geometry = match shape % 5 {
            0 => json!({ "type": "rectangle", "corner_radii": [8.0, 8.0, 8.0, 8.0] }),
            1 => json!({ "type": "ellipse" }),
            2 => json!({ "type": "line" }),
            3 => json!({ "type": "polygon", "sides": 6 }),
            _ => json!({ "type": "star", "points": 5, "inner_ratio": 0.45 }),
        };
        children.push(json!({
            "id": fresh(), "kind": "shape", "name": format!("Shape {shape}"), "geometry": geometry,
            "size": [180.0, 120.0], "opacity": 0.9,
            "transform": [0.98, 0.17, -0.17, 0.98, f64::from(shape % 10) * 380.0, 1600.0 + f64::from(shape / 10) * 100.0],
            "fill": { "type": "solid", "color": [0.2, 0.4, 0.8, 1.0] },
            "stroke": { "paint": { "type": "solid", "color": [0.0, 0.0, 0.0, 1.0] }, "width": 2.0,
                        "cap": "round", "join": "miter", "miter_limit": 4.0 }
        }));
    }
    for text in 0..40u32 {
        children.push(json!({
            "id": fresh(), "kind": "text", "name": format!("Text {text}"),
            "content": format!("Headline {text}: the quick brown fox jumps over the lazy dog"),
            "style": { "family": "Inter", "weight": 400 + (text % 4) * 100, "italic": text % 2 == 1,
                       "size": 24.0 + f64::from(text % 5) * 8.0,
                       "fill": { "type": "solid", "color": [0.1, 0.1, 0.1, 1.0] } },
            "box": { "mode": "fixed_width", "width": 700.0 }, "align": "start",
            "transform": [1.0, 0.0, 0.0, 1.0, f64::from(text % 5) * 760.0, 2000.0 + f64::from(text / 5) * 18.0]
        }));
    }
    json!({
        "id": id(1), "name": "Reference", "color_space": "srgb",
        "assets": assets,
        "pages": [{ "id": id(2), "name": "Page 1",
          "guides": [
            { "id": id(4), "axis": "horizontal", "position": 1080.0 },
            { "id": id(5), "axis": "vertical", "position": 1920.5 }
          ],
          "children": [{
            "id": id(3), "kind": "artboard", "name": "4K", "size": [3840.0, 2160.0], "clip_content": true,
            "background": { "type": "solid", "color": [1.0, 1.0, 1.0, 1.0] },
            "children": children
        }] }]
    })
}

/// [`reference_value`] as a document.
pub fn reference_document() -> Document {
    let decoded = document_from_value(reference_value(), &Limits::default()).expect("valid");
    assert!(decoded.report.is_clean(), "{:?}", decoded.report);
    decoded.document
}
