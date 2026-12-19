//! Fonts through the host (SPEC-TYP-001 section 5, FR-2, FR-10): after each
//! change the session lays out the document's text, asks the host once for each
//! bundled file a layout wants, and registers the reply; layouts, bounds and
//! content follow the registry's new revision.

use std::sync::Arc;

use std::collections::BTreeMap;

use chromavel_core::{Document, NodeKind};
use chromavel_render::chromavel_text::{
    BUNDLED_FONTS, BundledFont, Coverage, FontFaceInfo, FontRegistry, FontSource, TextError,
    bundled_family,
};

use super::Session;
use super::imports::Pending;
use crate::protocol::{
    CommandOutcome, EngineError, EngineEvent, ErrorParam, FontFace, FontFamily, HostReply,
    HostRequest, QueryResult, Severity, codes,
};

fn face(info: &FontFaceInfo) -> FontFace {
    FontFace {
        family: info.family.clone(),
        weight: [info.weight.0, info.weight.1],
        italic: info.italic,
    }
}

/// Every text node of `document`, pages in order.
fn text_nodes(
    document: &Document,
) -> impl Iterator<Item = (chromavel_core::NodeId, &chromavel_core::TextData)> {
    document
        .pages()
        .iter()
        .filter_map(|&page| document.page(page))
        .flat_map(|page| page.children().iter().copied())
        .flat_map(|root| std::iter::once(root).chain(document.descendants(root)))
        .filter_map(
            |id| match document.node(id).map(chromavel_core::Node::kind) {
                Some(NodeKind::Text(text)) => Some((id, text)),
                _ => None,
            },
        )
}

/// Families text nodes of `document` ask for that `registry` lacks and the
/// bundled set does not offer, in name order, each once.
pub(super) fn missing_fonts(document: &Document, registry: &FontRegistry) -> Vec<String> {
    let mut missing: Vec<String> = text_nodes(document)
        .map(|(_, text)| text.style().family())
        .filter(|family| !registry.has_family(family) && bundled_family(family).next().is_none())
        .map(str::to_owned)
        .collect();
    missing.sort();
    missing.dedup();
    missing
}

/// The bridge error of a font the registry refused.
pub(super) fn font_error(error: &TextError) -> EngineError {
    let code = match error {
        TextError::FontTooLarge { .. } => codes::FONT_TOO_LARGE,
        TextError::InvalidOffset { .. } => codes::TEXT_INVALID_OFFSET,
        TextError::InvalidFont => codes::FONT_INVALID,
    };
    EngineError::new(code, Severity::Error).with_debug(error.to_string())
}

impl Session {
    /// Lays out every text node of the document, then queues a `LoadFont`
    /// request for each bundled file the layouts want that was not asked for.
    pub(super) fn request_fonts(&mut self) {
        if let Some(document) = &self.document {
            for (id, text) in text_nodes(document) {
                self.typesetter.layout(id, text);
            }
        }
        self.request_wanted_fonts();
    }

    /// Queues a `LoadFont` request for each bundled file the layouts asked
    /// for that was not asked for before.
    pub(super) fn request_wanted_fonts(&mut self) {
        for font in self.typesetter.take_wanted() {
            if self.imports.fonts.insert(font.file) {
                let id = self.imports.request(HostRequest::LoadFont {
                    file: font.file.to_owned(),
                });
                self.imports.pending.insert(id, Pending::Font(font));
            }
        }
    }

    /// The host's answer to a `LoadFont` request: the font is registered and
    /// everything that shows text follows; a failure is a notice, and the text
    /// keeps its substitutes and missing-glyph boxes.
    pub(super) fn font_loaded(&mut self, font: &'static BundledFont, reply: HostReply) {
        let file = || ErrorParam::Text(font.file.to_owned());
        let notice = match reply {
            HostReply::Font { bytes } => {
                match self
                    .typesetter
                    .register(Arc::new(bytes), FontSource::Bundled(font))
                {
                    Ok(_) => {
                        self.fonts_changed();
                        self.publish(false);
                        return;
                    }
                    Err(error) => font_error(&error).with_param("file", file()),
                }
            }
            HostReply::Failed { error } => {
                EngineError::new(codes::FONT_UNAVAILABLE, Severity::Warning)
                    .with_param("file", file())
                    .with_debug(format!(
                        "{}: {}",
                        error.code,
                        error.debug.unwrap_or_default()
                    ))
            }
            HostReply::Imported { .. }
            | HostReply::Decoded { .. }
            | HostReply::AssetsChecked { .. }
            | HostReply::Encoded { .. } => {
                EngineError::new(codes::MALFORMED_MESSAGE, Severity::Error)
                    .with_debug("another reply to a font request")
            }
        };
        self.events.push(EngineEvent::Notice { notice });
    }

    /// `RegisterFont`: registers the faces in `bytes` (FR-1); text that asked
    /// for their family is laid out again.
    pub(super) fn register_font(&mut self, bytes: Vec<u8>) -> Result<CommandOutcome, EngineError> {
        let faces = self
            .typesetter
            .register(Arc::new(bytes), FontSource::Registered)
            .map_err(|error| font_error(&error))?;
        self.fonts_changed();
        Ok(CommandOutcome {
            created: Vec::new(),
            fonts: faces.iter().map(face).collect(),
            report: None,
            exported: None,
        })
    }

    /// `ListFonts`: the registered families with their faces, and the bundled
    /// families not loaded yet, in name order. Fallback-only fonts (scripts,
    /// emoji) are not offered.
    pub(super) fn list_fonts(&self) -> QueryResult {
        let registry = self.typesetter.registry();
        let mut families: BTreeMap<String, FontFamily> = BTreeMap::new();
        for info in registry.faces() {
            families
                .entry(info.family.clone())
                .or_insert_with(|| FontFamily {
                    name: info.family.clone(),
                    faces: Vec::new(),
                    bundled: matches!(info.source, FontSource::Bundled(_)),
                })
                .faces
                .push(face(info));
        }
        for font in BUNDLED_FONTS
            .iter()
            .filter(|font| font.coverage == Coverage::Family)
        {
            families
                .entry(font.family.to_owned())
                .or_insert_with(|| FontFamily {
                    name: font.family.to_owned(),
                    faces: Vec::new(),
                    bundled: true,
                });
        }
        QueryResult::Fonts {
            families: families.into_values().collect(),
        }
    }
}
