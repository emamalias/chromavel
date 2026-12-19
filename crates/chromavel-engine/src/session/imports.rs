//! Image imports and the session's host requests (SPEC-AST-001 FR-8, FR-9,
//! FR-12, FR-13; ADR-023).
//!
//! `ImportImage` is answered later: [`Session::submit`] queues an
//! `ImportAsset` job in the outbox and returns `None`; when the host replies,
//! the session inserts the node in one undoable transaction and queues the
//! command's result for [`Session::take_completed`].

use std::collections::{BTreeMap, BTreeSet};

use chromavel_core::{
    Affine, AssetHash, AssetRef, Document, DocumentId, ImageData, KindPatch, Label, Node, NodeId,
    NodeKind, Op, ParentRef, Point, Size, Vec2,
};
use chromavel_imaging::Limits;
use chromavel_render::chromavel_text::BundledFont;

use super::Session;
use super::errors::{no_document, read_only};
use crate::protocol::{
    Command, CommandOutcome, DecodedPixels, EngineError, EngineEvent, ErrorParam, HostReply,
    HostRequest, HostRequestId, ImportedAsset, Job, Severity, codes,
};

use super::resolvers::LABELS;

/// History label of `ImportImage`.
const IMPORT_LABEL: &str = LABELS[7];

/// What the session waits for from the host.
#[derive(Debug)]
pub(super) enum Pending {
    Import(Box<PendingImport>),
    Decode(AssetHash),
    /// A bundled font file (SPEC-TYP-001 section 5).
    Font(&'static BundledFont),
    /// The asset check of a paste (SPEC-EDT-008 FR-11).
    Paste(Box<super::clipboard::PendingPaste>),
    /// The encoding of the export task with this ticket (SPEC-EXP-001 FR-23).
    Export(u32),
}

#[derive(Debug)]
pub(super) struct PendingImport {
    ticket: u32,
    name: String,
    target: Option<NodeId>,
    at: Option<[f64; 2]>,
    document: DocumentId,
}

/// The outbox, the requests awaiting replies, finished deferred commands, and
/// the state of asset decodes.
#[derive(Debug, Default)]
pub(super) struct Imports {
    next: u32,
    outbox: Vec<(HostRequestId, HostRequest)>,
    pub(super) pending: BTreeMap<HostRequestId, Pending>,
    pub(super) completed: Vec<(u32, Result<CommandOutcome, EngineError>)>,
    /// Assets with a decode in flight.
    decoding: BTreeSet<AssetHash>,
    /// Assets whose bytes the store does not have (`asset.missing`).
    pub(super) missing: BTreeSet<AssetHash>,
    /// Assets whose decode failed otherwise; not asked for again.
    pub(super) failed: BTreeSet<AssetHash>,
    /// Bundled font files asked for, each once per session.
    pub(super) fonts: BTreeSet<&'static str>,
}

impl Imports {
    pub(super) fn request(&mut self, request: HostRequest) -> HostRequestId {
        self.next = self.next.wrapping_add(1);
        let id = HostRequestId(self.next);
        self.outbox.push((id, request));
        id
    }
}

fn notice(code: &str, severity: Severity) -> EngineError {
    EngineError::new(code, severity)
}

fn number(value: u32) -> ErrorParam {
    ErrorParam::Number(f64::from(value))
}

/// The file name without its extension; the whole name if that leaves nothing.
fn base_name(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    }
}

impl Session {
    /// Executes `command` like [`Session::dispatch`], except that a command
    /// answered later (`ImportImage`, `Paste` with assets to check, `Export`) returns `None`; its result arrives in
    /// [`Self::take_completed`] under `ticket`, chosen by the caller.
    pub fn submit(
        &mut self,
        ticket: u32,
        command: Command,
    ) -> Option<Result<CommandOutcome, EngineError>> {
        match command {
            Command::ImportImage {
                bytes,
                name,
                target,
                at,
                canvas,
            } => {
                // The canvas point is taken now, in the view the user saw
                // (SPEC-EDT-004 FR-23).
                let view = self.navigation.view();
                let at = at.or_else(|| {
                    canvas.map(|[x, y]| {
                        let page = view.screen_to_page(Point::new(x, y));
                        [page.x, page.y]
                    })
                });
                self.begin_import(ticket, bytes, name, target, at)
                    .err()
                    .map(Err)
            }
            Command::Paste { content, placement } => self.submit_paste(ticket, content, placement),
            Command::Export { request } => self.start_export(ticket, &request).err().map(Err),
            command => Some(self.dispatch(command)),
        }
    }

    /// Results of deferred commands finished since the last call, with their
    /// tickets, in order.
    pub fn take_completed(&mut self) -> Vec<(u32, Result<CommandOutcome, EngineError>)> {
        std::mem::take(&mut self.imports.completed)
    }

    /// Requests for the host queued since the last call, in order (ADR-023).
    pub fn take_host_requests(&mut self) -> Vec<(HostRequestId, HostRequest)> {
        std::mem::take(&mut self.imports.outbox)
    }

    /// The host's answer to request `id`; answers to unknown or already
    /// answered requests are ignored.
    pub fn host_reply(&mut self, id: HostRequestId, reply: HostReply) {
        let Some(pending) = self.imports.pending.remove(&id) else {
            return;
        };
        match pending {
            Pending::Decode(hash) => self.decoded(hash, reply),
            Pending::Font(font) => self.font_loaded(font, reply),
            Pending::Paste(paste) => self.paste_checked(&paste, reply),
            Pending::Export(ticket) => self.export_encoded(ticket, id, reply),
            Pending::Import(import) => {
                let ticket = import.ticket;
                let result = match reply {
                    HostReply::Imported { asset, image } => {
                        self.finish_import(&import, &asset, image)
                    }
                    HostReply::Failed { error } => Err(error),
                    HostReply::Decoded { .. }
                    | HostReply::Font { .. }
                    | HostReply::AssetsChecked { .. }
                    | HostReply::Encoded { .. } => {
                        Err(EngineError::new(codes::MALFORMED_MESSAGE, Severity::Error)
                            .with_debug("another reply to an import request"))
                    }
                };
                if result.is_ok() {
                    self.publish(false);
                }
                self.imports.completed.push((ticket, result));
            }
        }
    }

    /// Queues a `DecodeImage` job for each of `hashes` that is neither being
    /// decoded nor known to fail (SPEC-AST-001 section 5, "Asset textures").
    pub(super) fn request_decodes(&mut self, hashes: Vec<AssetHash>) {
        let max_dimension = self.working_dimension();
        for hash in hashes {
            let imports = &mut self.imports;
            if imports.decoding.contains(&hash)
                || imports.missing.contains(&hash)
                || imports.failed.contains(&hash)
            {
                continue;
            }
            imports.decoding.insert(hash);
            let id = imports.request(HostRequest::Job {
                job: Job::DecodeImage {
                    hash,
                    max_dimension,
                },
            });
            imports.pending.insert(id, Pending::Decode(hash));
        }
    }

    /// The reply to a decode of `hash`: pixels go to the renderer; a missing
    /// asset is listed in `DocumentInfo.missingAssets`, other failures are
    /// sent as notices (edge case "decode fails after the node exists").
    fn decoded(&mut self, hash: AssetHash, reply: HostReply) {
        self.imports.decoding.remove(&hash);
        match reply {
            HostReply::Decoded { image } => self.image_decoded(hash, image),
            HostReply::Failed { error } if error.code == codes::ASSET_MISSING => {
                self.imports.missing.insert(hash);
                // The placeholder shows the missing-image icon (SPEC-EDT-009 FR-74).
                if let Some(renderer) = &mut self.renderer.renderer {
                    renderer.set_asset_missing(hash, true);
                }
                self.publish(false);
            }
            HostReply::Failed { error } => {
                self.imports.failed.insert(hash);
                self.events.push(EngineEvent::Notice { notice: error });
            }
            HostReply::Imported { .. }
            | HostReply::Font { .. }
            | HostReply::AssetsChecked { .. }
            | HostReply::Encoded { .. } => {}
        }
    }

    /// Forgets which assets failed to decode: for another document or renderer.
    pub(super) fn reset_decodes(&mut self) {
        self.imports.missing.clear();
        self.imports.failed.clear();
        if let Some(renderer) = &mut self.renderer.renderer {
            renderer.clear_missing_assets();
        }
    }

    /// The live assets (FR-12): hashes referenced by an image node, or by an
    /// image node or image patch that undoing a recorded step would restore.
    #[must_use]
    pub fn live_assets(&self) -> BTreeSet<AssetHash> {
        let mut live = BTreeSet::new();
        let Some(doc) = self.document.as_ref() else {
            return live;
        };
        for page in doc.pages() {
            for &top in doc.children(ParentRef::Page(*page)) {
                for id in std::iter::once(top).chain(doc.descendants(top)) {
                    if let Some(NodeKind::Image(image)) = doc.node(id).map(Node::kind) {
                        live.insert(image.asset());
                    }
                }
            }
        }
        for tx in self.history.undo_transactions() {
            for op in &tx.ops {
                match op {
                    Op::InsertSubtree { nodes, .. } => {
                        live.extend(nodes.iter().filter_map(|node| match node.kind() {
                            NodeKind::Image(image) => Some(image.asset()),
                            _ => None,
                        }));
                    }
                    Op::SetProps { patch, .. } => {
                        if let Some(KindPatch::Image(image)) = &patch.kind {
                            live.extend(image.asset);
                        }
                    }
                    _ => {}
                }
            }
        }
        live
    }

    fn begin_import(
        &mut self,
        ticket: u32,
        bytes: Vec<u8>,
        name: String,
        target: Option<NodeId>,
        at: Option<[f64; 2]>,
    ) -> Result<(), EngineError> {
        if self.config.read_only {
            return Err(read_only());
        }
        let doc = self.document.as_ref().ok_or_else(no_document)?;
        if let Some(target) = target {
            container(doc, target)?;
        }
        let document = doc.id();
        self.commit_active();
        let max_dimension = self.working_dimension();
        let id = self.imports.request(HostRequest::Job {
            job: Job::ImportAsset {
                bytes,
                max_dimension,
            },
        });
        self.imports.pending.insert(
            id,
            Pending::Import(Box::new(PendingImport {
                ticket,
                name,
                target,
                at,
                document,
            })),
        );
        Ok(())
    }

    /// Inserts the imported image: `AddAsset` if the document lacks the
    /// asset, then the node, in one transaction; selects the node.
    fn finish_import(
        &mut self,
        import: &PendingImport,
        asset: &ImportedAsset,
        image: DecodedPixels,
    ) -> Result<CommandOutcome, EngineError> {
        let doc = self
            .document
            .as_ref()
            .filter(|doc| doc.id() == import.document)
            .ok_or_else(no_document)?;
        if self.config.read_only {
            return Err(read_only());
        }
        let (parent, index) = match (import.target, import.at, doc.pages().first()) {
            (Some(target), _, _) => {
                container(doc, target)?;
                let parent = ParentRef::Node(target);
                (parent, doc.children(parent).len())
            }
            // SPEC-EDT-004 FR-2, FR-3, FR-23: the target at the point, chosen
            // now that the import has finished.
            (None, Some([x, y]), Some(&page)) => {
                super::creation::target(doc, page, Point::new(x, y), &self.selection)
            }
            (None, _, _) => {
                let parent = default_parent(doc).ok_or_else(no_document)?;
                (parent, doc.children(parent).len())
            }
        };
        let (size, transform) = placement(doc, parent, asset, import.at);
        let id = NodeId::generate(&mut self.ids);
        let node = Node::new(
            id,
            parent,
            base_name(&import.name),
            NodeKind::Image(ImageData::new(asset.hash, size)),
        )
        .with_transform(transform);
        let mut ops = Vec::new();
        if doc.asset(asset.hash).is_none() {
            ops.push(Op::AddAsset {
                asset: AssetRef::new(asset.hash, asset.media_type.clone(), asset.byte_length)
                    .with_name(import.name.clone())
                    .with_image(asset.image),
            });
        }
        ops.push(Op::InsertSubtree {
            nodes: vec![node],
            root: id,
            parent,
            index,
        });
        self.commit_user(ops, Label::new(IMPORT_LABEL), Some(vec![id]))?;
        self.import_notices(asset);
        self.image_decoded(asset.hash, image);
        Ok(CommandOutcome {
            created: vec![id],
            fonts: Vec::new(),
            report: None,
            exported: None,
        })
    }

    /// The notices of section 7 for a finished import.
    fn import_notices(&mut self, asset: &ImportedAsset) {
        let (width, height) = (asset.image.width, asset.image.height);
        let limit = self.working_dimension();
        let longest = width.max(height);
        let mut notices = Vec::new();
        if longest > limit {
            let scale = |side: u32| {
                u32::try_from(u64::from(side) * u64::from(limit) / u64::from(longest))
                    .unwrap_or(limit)
                    .max(1)
            };
            notices.push(
                notice(codes::ASSET_DOWNSCALED, Severity::Info)
                    .with_param("width", number(width))
                    .with_param("height", number(height))
                    .with_param("workingWidth", number(scale(width)))
                    .with_param("workingHeight", number(scale(height))),
            );
        }
        if asset.animated {
            notices.push(notice(codes::ASSET_ANIMATION_UNSUPPORTED, Severity::Info));
        }
        if asset.image.has_color_profile {
            notices.push(notice(codes::ASSET_COLOR_PROFILE_IGNORED, Severity::Info));
        }
        if asset.cmyk {
            notices.push(notice(codes::ASSET_CMYK_CONVERTED, Severity::Info));
        }
        self.events.extend(
            notices
                .into_iter()
                .map(|notice| EngineEvent::Notice { notice }),
        );
    }

    /// Longest side of working copies: the default limit, or the attached
    /// renderer's texture limit if lower (FR-6).
    pub(super) fn working_dimension(&self) -> u32 {
        let device = self
            .renderer_info()
            .map_or(u32::MAX, |info| info.max_texture_dimension_2d);
        Limits::WORKING_DIMENSION.min(device)
    }
}

/// `Ok` if `id` is an artboard or group of `doc`.
fn container(doc: &Document, id: NodeId) -> Result<(), EngineError> {
    match doc.node(id).map(Node::kind) {
        Some(NodeKind::Artboard(_) | NodeKind::Group(_)) => Ok(()),
        Some(_) => Err(EngineError::new(codes::NOT_A_CONTAINER, Severity::Error)
            .with_param("id", ErrorParam::Text(id.to_string()))),
        None => Err(super::errors::node_error(
            chromavel_core::OpErrorCode::NodeNotFound,
            id,
        )),
    }
}

/// The first page's first artboard, else the first page.
fn default_parent(doc: &Document) -> Option<ParentRef> {
    let page = *doc.pages().first()?;
    let artboard = doc
        .children(ParentRef::Page(page))
        .iter()
        .copied()
        .find(|&id| matches!(doc.node(id).map(Node::kind), Some(NodeKind::Artboard(_))));
    Some(artboard.map_or(ParentRef::Page(page), ParentRef::Node))
}

/// Size and local transform of the new node (FR-9): pixel size, scaled down
/// to fit the artboard that contains `parent`, centered on `at` or on that
/// artboard's center.
fn placement(
    doc: &Document,
    parent: ParentRef,
    asset: &ImportedAsset,
    at: Option<[f64; 2]>,
) -> (Size, Affine) {
    let pixels = Size::new(f64::from(asset.image.width), f64::from(asset.image.height));
    let artboard = match parent {
        ParentRef::Node(id) => doc.artboard_of(id),
        ParentRef::Page(_) => None,
    };
    let artboard_size = artboard.and_then(|id| match doc.node(id).map(Node::kind) {
        Some(NodeKind::Artboard(data)) => Some(data.size()),
        _ => None,
    });
    let fit = artboard_size.map_or(1.0, |frame| {
        (frame.width / pixels.width)
            .min(frame.height / pixels.height)
            .min(1.0)
    });
    let size = Size::new(pixels.width * fit, pixels.height * fit);
    let center = match (at, artboard, artboard_size) {
        (Some([x, y]), _, _) => Point::new(x, y),
        (None, Some(id), Some(frame)) => {
            doc.local_to_page(id).unwrap_or(Affine::IDENTITY)
                * Point::new(frame.width / 2.0, frame.height / 2.0)
        }
        _ => Point::ORIGIN,
    };
    let to_page = super::resolvers::parent_to_page(doc, parent);
    let local = to_page.inverse() * center;
    let origin = local - Vec2::new(size.width / 2.0, size.height / 2.0);
    (size, Affine::translate(origin.to_vec2()))
}
