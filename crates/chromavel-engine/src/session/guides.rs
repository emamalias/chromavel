//! The guide commands and the `Guides` view model (SPEC-EDT-011 FR-21 –
//! FR-24): `AddGuide`, `SetGuide`, `RemoveGuides` and `ClearGuides` as
//! registered resolvers, each one transaction of guide ops (ADR-028) on the
//! shown page.

use std::collections::BTreeSet;

use chromavel_core::{
    Document, Guide, GuideAxis, GuideId, GuidePatch, Label, MAX_GUIDES_PER_PAGE, Op, PageId,
    guide::valid_position,
};

use super::errors::no_document;
use super::registry::{
    CommandKind, CommandResolver, Registry, Resolution, ResolveContext, wrong_command,
};
use super::resolvers::{LABELS, counted};
use super::viewport::Viewport;
use crate::protocol::{
    Command, EngineError, ErrorParam, GuideInfo, GuidesState, Severity, Unit, codes,
};

const ADD: &str = LABELS[23];
const MOVE: &str = LABELS[24];
const REMOVE: &str = LABELS[25];
const CLEAR: &str = LABELS[26];

/// Registers the four guide commands.
pub(super) fn register(registry: &mut Registry) {
    registry.register(CommandKind::AddGuide, Box::new(AddGuide));
    registry.register(CommandKind::SetGuide, Box::new(SetGuide));
    registry.register(CommandKind::RemoveGuides, Box::new(RemoveGuides));
    registry.register(CommandKind::ClearGuides, Box::new(ClearGuides));
}

/// The page whose guides are shown and edited: the first (SPEC-EDT-001
/// shows one page).
pub(crate) fn shown_page(doc: &Document) -> Option<PageId> {
    doc.pages().first().copied()
}

/// The shown page's guides, in their order (FR-24).
pub(crate) fn guides(doc: &Document) -> &[Guide] {
    shown_page(doc)
        .and_then(|page| doc.page(page))
        .map_or(&[], |page| page.guides())
}

/// The `Guides` view model (FR-24); empty without a document.
pub(crate) fn state(doc: Option<&Document>) -> GuidesState {
    GuidesState {
        guides: doc
            .map(guides)
            .unwrap_or_default()
            .iter()
            .map(|guide| GuideInfo {
                id: guide.id(),
                axis: guide.axis(),
                position: guide.position(),
            })
            .collect(),
    }
}

/// The position of an `AddGuide` without one (FR-21): the center of the
/// visible page rectangle along the guide's axis of movement (y for a
/// horizontal guide, x for a vertical one), rounded to a whole `unit`.
pub(crate) fn default_position(view: &Viewport, axis: GuideAxis, unit: Unit, dpi: f64) -> f64 {
    let center = view.visible_page_rect().center();
    let value = match axis {
        GuideAxis::Horizontal => center.y,
        GuideAxis::Vertical => center.x,
    };
    let size = unit.size(dpi);
    (value / size).round() * size
}

fn error(code: &str) -> EngineError {
    EngineError::new(code, Severity::Error)
}

fn not_found(id: GuideId) -> EngineError {
    error(codes::GUIDE_NOT_FOUND).with_param("guide", ErrorParam::Text(id.to_string()))
}

/// The shown page, which a document always has.
fn page(doc: &Document) -> Result<PageId, EngineError> {
    shown_page(doc).ok_or_else(no_document)
}

fn resolution(ops: Vec<Op>, label: Label) -> Resolution {
    Resolution {
        ops,
        label,
        selection: None,
        created: Vec::new(),
    }
}

struct AddGuide;

impl CommandResolver for AddGuide {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::AddGuide { axis, position } = command else {
            return Err(wrong_command());
        };
        // The session fills a missing position from the viewport.
        let position = position
            .ok_or_else(|| error(codes::GUIDE_INVALID).with_debug("AddGuide without a position"))?;
        let page = page(cx.document)?;
        let index = guides(cx.document).len();
        if index >= MAX_GUIDES_PER_PAGE {
            return Err(error(codes::GUIDE_LIMIT));
        }
        if !valid_position(position) {
            return Err(error(codes::GUIDE_INVALID));
        }
        let guide = Guide::new(GuideId::generate(cx.ids), *axis, position);
        Ok(resolution(
            vec![Op::InsertGuide { page, guide, index }],
            Label::new(ADD),
        ))
    }
}

struct SetGuide;

impl CommandResolver for SetGuide {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::SetGuide { id, position } = command else {
            return Err(wrong_command());
        };
        let page = page(cx.document)?;
        let guide = cx.document.guide(page, *id).ok_or_else(|| not_found(*id))?;
        if !valid_position(*position) {
            return Err(error(codes::GUIDE_INVALID));
        }
        let ops = if guide.position().to_bits() == position.to_bits() {
            Vec::new()
        } else {
            vec![Op::SetGuideProps {
                page,
                id: *id,
                patch: GuidePatch {
                    position: Some(*position),
                },
            }]
        };
        Ok(resolution(ops, Label::new(MOVE)))
    }
}

struct RemoveGuides;

impl CommandResolver for RemoveGuides {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::RemoveGuides { ids } = command else {
            return Err(wrong_command());
        };
        let page = page(cx.document)?;
        if let Some(&missing) = ids
            .iter()
            .find(|&&id| cx.document.guide(page, id).is_none())
        {
            return Err(not_found(missing));
        }
        let named: BTreeSet<GuideId> = ids.iter().copied().collect();
        let ops: Vec<Op> = guides(cx.document)
            .iter()
            .filter(|guide| named.contains(&guide.id()))
            .map(|guide| Op::RemoveGuide {
                page,
                id: guide.id(),
            })
            .collect();
        let count = ops.len();
        Ok(resolution(ops, counted(REMOVE, count)))
    }
}

struct ClearGuides;

impl CommandResolver for ClearGuides {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::ClearGuides = command else {
            return Err(wrong_command());
        };
        let page = page(cx.document)?;
        let ops: Vec<Op> = guides(cx.document)
            .iter()
            .map(|guide| Op::RemoveGuide {
                page,
                id: guide.id(),
            })
            .collect();
        let count = ops.len();
        Ok(resolution(ops, counted(CLEAR, count)))
    }
}
