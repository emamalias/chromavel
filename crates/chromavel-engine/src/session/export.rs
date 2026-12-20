//! The export task (SPEC-EXP-001 FR-9 – FR-25, section 5): `Export` is a
//! submitted command whose task the host advances with [`Session::step_export`],
//! one step at a time, between the session's other messages.
//!
//! The task draws a snapshot of the document taken when `Export` was submitted
//! (FR-10), in tiles of at most [`crate::exporters::ExportLimits::tile`] pixels
//! (FR-22), each read back and copied into one buffer of the output's size
//! (TR-5); it waits for the snapshot's images and fonts before it accepts a
//! tile (FR-20), then hands the buffer to the host as the job `EncodeImage`
//! (FR-23) and answers with the file (FR-25).

use std::fmt;

use chromavel_core::{AssetHash, Document, Node, NodeId, NodeKind, PageId};
use chromavel_render::{
    ExportArea, PendingReadback, PixelRect, RenderError, RenderMode, RenderRequest,
};

use super::Session;
use super::errors::no_document;
use super::imports::Pending;
use crate::exporters::Params;
use crate::protocol::{
    CommandOutcome, EngineError, EngineEvent, ErrorParam, ExportRequest, Exported, HostReply,
    HostRequest, HostRequestId, Job, Severity, TaskStage, codes,
};

/// Share of the progress the tiles fill; encoding is the rest (FR-9).
const RENDER_SHARE: f64 = 0.7;

/// What [`Session::step_export`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportStep {
    /// No export task runs.
    Idle,
    /// The task waits for a host reply or a readback; step again after the
    /// host has answered or a moment has passed.
    Waiting,
    /// The task did something and can do more now.
    More,
}

/// A running export task.
pub(super) struct ExportTask {
    /// The `Export`'s request ID, which names the task.
    ticket: u32,
    /// The document as it was when `Export` was submitted (FR-10).
    snapshot: Document,
    page: PageId,
    artboard: NodeId,
    scale: f64,
    format: String,
    media_type: String,
    extension: String,
    options: Params,
    omit_artboard_background: bool,
    size: [u32; 2],
    tiles: Vec<PixelRect>,
    /// Tiles copied into `buffer` so far.
    pub(super) done: usize,
    buffer: Vec<u8>,
    stage: Stage,
    /// The last `Progress` fraction sent.
    fraction: f64,
}

enum Stage {
    /// Waiting for the snapshot's images and fonts.
    Prepare,
    /// Rendering tile `done`; the readback in flight and whether the tile
    /// was drawn while content was loading.
    Render(Option<(PendingReadback, bool)>),
    /// The `EncodeImage` request in flight.
    Encode(HostRequestId),
}

impl fmt::Debug for ExportTask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stage = match &self.stage {
            Stage::Prepare => "prepare".to_owned(),
            Stage::Render(in_flight) => format!("render, in flight: {}", in_flight.is_some()),
            Stage::Encode(id) => format!("encode {id:?}"),
        };
        f.debug_struct("ExportTask")
            .field("ticket", &self.ticket)
            .field("format", &self.format)
            .field("size", &self.size)
            .field("tiles", &self.tiles.len())
            .field("done", &self.done)
            .field("stage", &stage)
            .finish_non_exhaustive()
    }
}

fn error(code: &str, severity: Severity) -> EngineError {
    EngineError::new(code, severity)
}

fn cancelled() -> EngineError {
    error(codes::EXPORT_CANCELLED, Severity::Info)
}

/// The error a renderer failure ends the task with (FR-24): a lost device,
/// and a failed readback, which is how a lost device shows on the way back,
/// are `export.device_lost`.
fn render_failure(failure: &RenderError) -> EngineError {
    let code = match failure {
        RenderError::DeviceLost(_) | RenderError::Gpu(_) => codes::EXPORT_DEVICE_LOST,
        RenderError::OutOfMemory(_) => codes::EXPORT_OUT_OF_MEMORY,
        RenderError::Unavailable(_)
        | RenderError::TargetTooLarge(_)
        | RenderError::InvalidRequest(_) => failure.code(),
    };
    error(code, Severity::Error).with_debug(failure.to_string())
}

/// The output's tiles of at most `side` pixels, left to right and top to
/// bottom (FR-22).
pub(super) fn tiles([width, height]: [u32; 2], side: u32) -> Vec<PixelRect> {
    let side = side.max(1);
    let mut tiles = Vec::new();
    for y in (0..height).step_by(side as usize) {
        for x in (0..width).step_by(side as usize) {
            tiles.push(PixelRect {
                x,
                y,
                width: side.min(width - x),
                height: side.min(height - y),
            });
        }
    }
    tiles
}

/// The nodes of `artboard`'s subtree that are drawn: visible, with every
/// ancestor up to the artboard visible (FR-6).
fn drawn_nodes(document: &Document, artboard: NodeId) -> impl Iterator<Item = &Node> {
    std::iter::once(artboard)
        .chain(document.descendants(artboard))
        .filter(move |&id| {
            std::iter::once(id)
                .chain(document.ancestors(id).take_while(move |&a| a != artboard))
                .chain(std::iter::once(artboard))
                .all(|a| document.node(a).is_some_and(Node::visible))
        })
        .filter_map(|id| document.node(id))
}

impl Session {
    /// `Export`: validates the request and starts the task; its answer comes
    /// through [`Self::take_completed`] under `ticket`.
    pub(super) fn start_export(
        &mut self,
        ticket: u32,
        request: &ExportRequest,
    ) -> Result<(), EngineError> {
        let document = self.document.as_ref().ok_or_else(no_document)?;
        if self.export.is_some() {
            return Err(error(codes::EXPORT_BUSY, Severity::Warning));
        }
        let checked = self
            .exporters
            .check(request, document, &self.export_limits)?;
        let renderer = self.renderer.renderer.as_ref().ok_or_else(|| {
            let unavailable = RenderError::Unavailable("no renderer".to_owned());
            error(unavailable.code(), Severity::Error).with_debug(unavailable.to_string())
        })?;
        let page = document
            .page_of(checked.artboard)
            .ok_or_else(|| error(codes::EXPORT_TARGET_NOT_FOUND, Severity::Error))?;
        let side = self
            .export_limits
            .tile
            .min(renderer.info().max_texture_dimension_2d);
        let size = checked.size;
        let bytes = usize::try_from(u64::from(size[0]) * u64::from(size[1]) * 4)
            .ok()
            .filter(|&bytes| self.export_reserve_limit.is_none_or(|limit| bytes <= limit));
        let mut buffer = Vec::new();
        // TR-5: reserved fallibly before the first tile. TODO(TD-49): the whole output is
        // held and encoded at once; passing rows to the encoder lifts the 64 Mpx limit.
        bytes
            .and_then(|bytes| buffer.try_reserve_exact(bytes).ok().map(|()| bytes))
            .map(|bytes| buffer.resize(bytes, 0))
            .ok_or_else(|| error(codes::EXPORT_OUT_OF_MEMORY, Severity::Error))?;
        let plan = checked.exporter.raster_plan(&checked.options);
        self.export = Some(Box::new(ExportTask {
            ticket,
            // TODO(TD-07): a clone of the whole document, until raster layers make it large.
            snapshot: document.clone(),
            page,
            artboard: checked.artboard,
            scale: request.scale,
            format: checked.exporter.id().to_owned(),
            media_type: checked.exporter.media_type().to_owned(),
            extension: checked.exporter.extension().to_owned(),
            options: checked.options,
            omit_artboard_background: plan.omit_artboard_background,
            size,
            tiles: tiles(size, side),
            done: 0,
            buffer,
            stage: Stage::Prepare,
            fraction: 0.0,
        }));
        self.progress(TaskStage::Prepare, 0.0);
        Ok(())
    }

    /// Whether an export task runs.
    #[must_use]
    pub fn export_running(&self) -> bool {
        self.export.is_some()
    }

    /// Advances the export task by one step (SPEC-EXP-001 section 5, TR-4):
    /// one settling check, one tile's render, one readback poll with its
    /// copy, or the start of encoding. The host calls it once per turn of
    /// its message loop while it answers [`ExportStep::More`] or
    /// [`ExportStep::Waiting`].
    pub fn step_export(&mut self) -> ExportStep {
        let Some(task) = self.export.as_mut() else {
            return ExportStep::Idle;
        };
        match &mut task.stage {
            Stage::Encode(_) => ExportStep::Waiting,
            Stage::Prepare => {
                if !self.export_settled() {
                    return ExportStep::Waiting;
                }
                if let Some(task) = self.export.as_mut() {
                    task.stage = Stage::Render(None);
                }
                self.progress(TaskStage::Render, 0.0);
                ExportStep::More
            }
            Stage::Render(Some((readback, _))) => {
                let Some(result) = readback.poll() else {
                    return ExportStep::Waiting;
                };
                let Stage::Render(Some((_, refining))) =
                    std::mem::replace(&mut task.stage, Stage::Render(None))
                else {
                    return ExportStep::More;
                };
                match result {
                    Err(failure) => self.end_export(Err(render_failure(&failure))),
                    // FR-20: a tile drawn while content was loading is drawn again.
                    Ok(_) if refining => {}
                    Ok(image) => self.accept_tile(&image),
                }
                ExportStep::More
            }
            Stage::Render(None) => {
                if !self.export_settled() {
                    return ExportStep::Waiting;
                }
                self.render_tile();
                ExportStep::More
            }
        }
    }

    /// The readback the task waits for, so that a native host can block on
    /// it instead of polling.
    pub fn export_readback(&self) -> Option<&PendingReadback> {
        match &self.export.as_ref()?.stage {
            Stage::Render(Some((readback, _))) => Some(readback),
            Stage::Prepare | Stage::Render(None) | Stage::Encode(_) => None,
        }
    }

    /// Asks for the fonts and image decodes the snapshot's artboard needs;
    /// whether all of them have arrived or are known to be unavailable (FR-20).
    fn export_settled(&mut self) -> bool {
        let Some(task) = self.export.as_ref() else {
            return true;
        };
        let mut images = Vec::new();
        for node in drawn_nodes(&task.snapshot, task.artboard) {
            match node.kind() {
                NodeKind::Text(text) => {
                    self.typesetter.layout(node.id(), text);
                }
                NodeKind::Image(image) => images.push(image.asset()),
                _ => {}
            }
        }
        self.request_wanted_fonts();
        let renderer = self.renderer.renderer.as_ref();
        let wanted: Vec<AssetHash> = images
            .into_iter()
            .filter(|&hash| {
                !(renderer.is_some_and(|r| r.has_asset(hash))
                    || self.imports.missing.contains(&hash)
                    || self.imports.failed.contains(&hash))
            })
            .collect();
        let settled = wanted.is_empty()
            && !self
                .imports
                .pending
                .values()
                .any(|pending| matches!(pending, Pending::Font(_)));
        self.request_decodes(wanted);
        settled
    }

    /// Renders the next tile of the snapshot and starts its readback.
    fn render_tile(&mut self) {
        let Some(task) = self.export.as_mut() else {
            return;
        };
        let Some(renderer) = self.renderer.renderer.as_mut() else {
            let lost = RenderError::DeviceLost("the renderer was detached".to_owned());
            self.end_export(Err(render_failure(&lost)));
            return;
        };
        let result = renderer.render_to_image_settled(&RenderRequest {
            document: &task.snapshot,
            page: task.page,
            mode: RenderMode::Export {
                area: ExportArea::Artboard(task.artboard),
                scale: task.scale,
                background: None,
                omit_artboard_background: task.omit_artboard_background,
                tile: Some(task.tiles[task.done]),
            },
            text: &self.typesetter,
            adjustments: &self.adjustments,
            unadjusted: chromavel_render::NO_NODES,
        });
        let wanted = renderer.take_wanted_assets();
        match result {
            Ok(in_flight) => task.stage = Stage::Render(Some(in_flight)),
            Err(failure) => self.end_export(Err(render_failure(&failure))),
        }
        self.request_decodes(wanted);
    }

    /// Copies a tile's pixels into the output and starts encoding after the last.
    fn accept_tile(&mut self, image: &chromavel_render::Image) {
        let Some(task) = self.export.as_mut() else {
            return;
        };
        let tile = task.tiles[task.done];
        if (image.width, image.height) != (tile.width, tile.height) {
            let failure = RenderError::Gpu(format!(
                "tile of {} × {} read back as {} × {}",
                tile.width, tile.height, image.width, image.height
            ));
            self.end_export(Err(render_failure(&failure)));
            return;
        }
        let row = tile.width as usize * 4;
        let stride = task.size[0] as usize * 4;
        for (y, source) in image.rgba.chunks_exact(row).enumerate() {
            let start = (tile.y as usize + y) * stride + tile.x as usize * 4;
            task.buffer[start..start + row].copy_from_slice(source);
        }
        task.done += 1;
        #[expect(clippy::cast_precision_loss, reason = "tile counts are far below 2^52")]
        let fraction = RENDER_SHARE * task.done as f64 / task.tiles.len() as f64;
        let last = task.done == task.tiles.len();
        self.progress(TaskStage::Render, fraction);
        if last {
            self.start_encode();
        }
    }

    /// Hands the output to the host as the job `EncodeImage` (FR-23).
    fn start_encode(&mut self) {
        let Some(task) = self.export.as_mut() else {
            return;
        };
        let job = Job::EncodeImage {
            width: task.size[0],
            height: task.size[1],
            pixels: std::mem::take(&mut task.buffer),
            format: task.format.clone(),
            options: task.options.clone(),
        };
        let ticket = task.ticket;
        let id = self.imports.request(HostRequest::Job { job });
        self.imports.pending.insert(id, Pending::Export(ticket));
        if let Some(task) = self.export.as_mut() {
            task.stage = Stage::Encode(id);
        }
        self.progress(TaskStage::Encode, RENDER_SHARE);
    }

    /// The host's answer to the encode request `id` of the task named
    /// `ticket`; a reply for a task that has ended is dropped (FR-9).
    pub(super) fn export_encoded(&mut self, ticket: u32, id: HostRequestId, reply: HostReply) {
        let current = self.export.as_ref().is_some_and(|task| {
            task.ticket == ticket && matches!(task.stage, Stage::Encode(pending) if pending == id)
        });
        if !current {
            return;
        }
        let result = match reply {
            HostReply::Encoded { bytes } => Ok(bytes),
            HostReply::Failed { error } => Err(error),
            HostReply::Imported { .. }
            | HostReply::Decoded { .. }
            | HostReply::Font { .. }
            | HostReply::AssetsChecked { .. } => {
                Err(error(codes::EXPORT_ENCODE_FAILED, Severity::Error)
                    .with_debug("another reply to an encode request"))
            }
        };
        self.end_export(result);
    }

    /// FR-21: the images drawn as placeholders and the texts drawn with a
    /// substitute font.
    fn export_warnings(&self, task: &ExportTask) -> Vec<EngineError> {
        let registry = self.typesetter.registry();
        let (mut images, mut texts) = (0_u32, 0_u32);
        for node in drawn_nodes(&task.snapshot, task.artboard) {
            match node.kind() {
                NodeKind::Image(image)
                    if self.imports.missing.contains(&image.asset())
                        || self.imports.failed.contains(&image.asset()) =>
                {
                    images += 1;
                }
                NodeKind::Text(text) if !registry.has_family(text.style().family()) => {
                    texts += 1;
                }
                _ => {}
            }
        }
        [
            (codes::EXPORT_MISSING_ASSETS, images),
            (codes::EXPORT_MISSING_FONTS, texts),
        ]
        .into_iter()
        .filter(|&(_, count)| count > 0)
        .map(|(code, count)| {
            error(code, Severity::Warning).with_param("count", ErrorParam::Number(f64::from(count)))
        })
        .collect()
    }

    /// Ends the task with the file's bytes or an error, and queues the answer.
    fn end_export(&mut self, result: Result<Vec<u8>, EngineError>) {
        let Some(task) = self.export.take() else {
            return;
        };
        self.imports
            .pending
            .retain(|_, pending| !matches!(pending, Pending::Export(t) if *t == task.ticket));
        let result = result.map(|bytes| CommandOutcome {
            exported: Some(Exported {
                bytes,
                media_type: task.media_type.clone(),
                extension: task.extension.clone(),
                size: task.size,
                warnings: self.export_warnings(&task),
            }),
            ..CommandOutcome::default()
        });
        self.imports.completed.push((task.ticket, result));
    }

    /// `CancelTask` (FR-9): ends the export task named `task` with
    /// `export.cancelled`; nothing when no such task runs.
    pub(super) fn cancel_task(&mut self, task: u32) -> CommandOutcome {
        if self.export.as_ref().is_some_and(|t| t.ticket == task) {
            self.end_export(Err(cancelled()));
        }
        CommandOutcome::default()
    }

    /// Ends a running export with `export.cancelled`: the document it was
    /// made from was replaced (FR-24).
    pub(super) fn cancel_export(&mut self) {
        self.end_export(Err(cancelled()));
    }

    /// Queues a `Progress` event, keeping the fraction from decreasing.
    fn progress(&mut self, stage: TaskStage, fraction: f64) {
        let Some(task) = self.export.as_mut() else {
            return;
        };
        task.fraction = task.fraction.max(fraction);
        self.events.push(EngineEvent::Progress {
            task: task.ticket,
            fraction: task.fraction,
            stage,
        });
    }

    /// Fails the next export's buffer reservation above `limit` bytes, as a
    /// refused allocation would (T-16).
    #[cfg(test)]
    pub(super) fn limit_export_reservation(&mut self, limit: usize) {
        self.export_reserve_limit = Some(limit);
    }
}
