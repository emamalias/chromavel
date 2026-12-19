//! Hosts that perform the session's requests in-process (ADR-023): the CLI,
//! tests and command scripts.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use chromavel_imaging::Limits;
use chromavel_render::chromavel_text::bundled;

use crate::assets::{AssetStore, MemoryStore};
use crate::exporters::{self, ExporterRegistry};
use crate::jobs;
use chromavel_core::Document;
use chromavel_render::{AssetImage, Renderer};

use crate::protocol::{EngineError, HostReply, HostRequest, HostRequestId, Job, Severity, codes};
use crate::session::Session;

/// Performs host requests synchronously against an asset store.
#[derive(Debug)]
pub struct LocalHost {
    /// Where imported bytes go and decodes read from.
    pub store: Box<dyn AssetStore>,
    /// Limits on imported images.
    pub limits: Limits,
    /// Where `LoadFont` reads the bundled font files; `None` answers every
    /// request `font.unavailable`, so text shows its fallbacks.
    pub fonts: Option<PathBuf>,
    /// Bundled font files given as bytes, by file name, read before [`Self::fonts`]:
    /// where there is no directory.
    pub font_bytes: BTreeMap<String, Arc<Vec<u8>>>,
    /// The exporters `EncodeImage` jobs find formats in (SPEC-EXP-001 FR-23):
    /// the built-in ones, and those a test registers (T-13).
    pub exporters: ExporterRegistry,
    /// Requests left unanswered, for tests of pending states (SPEC-AST-001 T-8).
    held: Vec<(HostRequestId, HostRequest)>,
    hold_decodes: bool,
}

impl Default for LocalHost {
    /// An in-memory store with the default limits.
    fn default() -> Self {
        Self::new(Box::new(MemoryStore::new()))
    }
}

impl LocalHost {
    /// A host with `store` and the default limits.
    #[must_use]
    pub fn new(store: Box<dyn AssetStore>) -> Self {
        Self {
            store,
            limits: Limits::default(),
            fonts: Some(Self::repository_fonts()),
            font_bytes: BTreeMap::new(),
            exporters: exporters::builtin(),
            held: Vec::new(),
            hold_decodes: false,
        }
    }

    /// The repository's `assets/fonts/`, where the bundled fonts are kept.
    #[must_use]
    pub fn repository_fonts() -> PathBuf {
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts"))
    }

    /// Answers a `LoadFont` request from [`Self::font_bytes`] or [`Self::fonts`]:
    /// only names of the bundled set are read.
    pub(crate) fn load_font(&self, file: &str) -> HostReply {
        let unavailable = |debug: String| HostReply::Failed {
            error: EngineError::new(codes::FONT_UNAVAILABLE, Severity::Warning).with_debug(debug),
        };
        if let Some(bytes) = bundled(file).and_then(|font| self.font_bytes.get(font.file)) {
            return HostReply::Font {
                bytes: bytes.to_vec(),
            };
        }
        let (Some(font), Some(dir)) = (bundled(file), &self.fonts) else {
            return unavailable(format!(
                "{file} is not a bundled font, or no font directory"
            ));
        };
        match std::fs::read(dir.join(font.file)) {
            Ok(bytes) => HostReply::Font { bytes },
            Err(error) => unavailable(format!("{file}: {error}")),
        }
    }

    /// Performs one request.
    fn perform(&mut self, request: HostRequest) -> HostReply {
        match request {
            HostRequest::LoadFont { file } => self.load_font(&file),
            request => jobs::run_with(request, &mut *self.store, &self.limits, &self.exporters),
        }
    }

    /// Exports with `session` (SPEC-EXP-001 section 7): submits `Export` for
    /// `request`, steps its task to the end while performing its requests,
    /// and answers with its file. Results of other deferred commands that
    /// finish meanwhile are dropped; the task's events stay in the session.
    ///
    /// Native only: it blocks on the task's readbacks.
    ///
    /// # Errors
    ///
    /// The export's error; `export.encode_failed` when the task waits for a
    /// request this host holds (see [`Self::hold_decodes`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn run_export(
        &mut self,
        session: &mut Session,
        request: crate::protocol::ExportRequest,
    ) -> Result<crate::protocol::Exported, EngineError> {
        use crate::protocol::Command;
        use crate::session::ExportStep;
        /// The ticket `Export` is submitted under.
        const EXPORT_TICKET: u32 = u32::MAX;
        let exported = |outcome: crate::protocol::CommandOutcome| {
            outcome.exported.ok_or_else(|| {
                EngineError::new(codes::EXPORT_ENCODE_FAILED, Severity::Error)
                    .with_debug("an export answered without a file")
            })
        };
        if let Some(result) = session.submit(EXPORT_TICKET, Command::Export { request }) {
            return result.and_then(exported);
        }
        loop {
            self.run(session);
            if let Some((_, result)) = session
                .take_completed()
                .into_iter()
                .find(|(ticket, _)| *ticket == EXPORT_TICKET)
            {
                return result.and_then(exported);
            }
            match session.step_export() {
                ExportStep::More => {}
                ExportStep::Waiting => match session.export_readback() {
                    Some(readback) => readback.block(),
                    None if !self.held.is_empty() => {
                        return Err(
                            EngineError::new(codes::EXPORT_ENCODE_FAILED, Severity::Error)
                                .with_debug("the export waits for a held request"),
                        );
                    }
                    None => {}
                },
                ExportStep::Idle => {
                    return Err(EngineError::new(codes::EXPORT_CANCELLED, Severity::Info));
                }
            }
        }
    }

    /// Leaves decode requests unanswered until [`Self::release`]: a decode
    /// that takes long (T-8).
    pub fn hold_decodes(&mut self, hold: bool) {
        self.hold_decodes = hold;
    }

    /// Performs every request of `session`, and those its replies cause, until
    /// none is left; held decodes stay unanswered.
    pub fn run(&mut self, session: &mut Session) {
        loop {
            let requests = session.take_host_requests();
            if requests.is_empty() {
                return;
            }
            for (id, request) in requests {
                if self.hold_decodes
                    && matches!(
                        &request,
                        HostRequest::Job {
                            job: Job::DecodeImage { .. }
                        }
                    )
                {
                    self.held.push((id, request));
                    continue;
                }
                let reply = self.perform(request);
                session.host_reply(id, reply);
            }
        }
    }

    /// Answers the held requests, then runs as [`Self::run`].
    pub fn release(&mut self, session: &mut Session) {
        self.hold_decodes = false;
        for (id, request) in std::mem::take(&mut self.held) {
            let reply = self.perform(request);
            session.host_reply(id, reply);
        }
        self.run(session);
    }

    /// Decodes every image asset of `document` from the store and uploads it
    /// to `renderer`, for renderers that draw outside a session (exports, the
    /// golden scenes): without it, image nodes draw their placeholders. Assets
    /// the store lacks are marked missing, so their images show the
    /// missing-image icon (SPEC-EDT-009 FR-74).
    ///
    /// # Errors
    ///
    /// The first asset whose decode fails for another reason, or
    /// `asset.decode_failed` for an upload the renderer refuses.
    pub fn upload_images(
        &mut self,
        renderer: &mut Renderer,
        document: &Document,
    ) -> Result<(), EngineError> {
        let max_dimension = Limits::WORKING_DIMENSION.min(renderer.info().max_texture_dimension_2d);
        for asset in document.assets().filter(|asset| asset.image().is_some()) {
            let request = HostRequest::Job {
                job: Job::DecodeImage {
                    hash: asset.hash(),
                    max_dimension,
                },
            };
            match jobs::run(request, &mut *self.store, &self.limits) {
                HostReply::Decoded { image } => renderer
                    .upload_image(
                        asset.hash(),
                        &AssetImage {
                            width: image.width,
                            height: image.height,
                            levels: image.levels,
                            pixels: &image.pixels,
                        },
                    )
                    .map_err(|error| {
                        EngineError::new(codes::ASSET_DECODE_FAILED, Severity::Error)
                            .with_debug(error.to_string())
                    })?,
                // Drawn as the placeholder with the missing-image icon (SPEC-EDT-009
                // FR-74).
                HostReply::Failed { error } if error.code == codes::ASSET_MISSING => {
                    renderer.set_asset_missing(asset.hash(), true);
                }
                HostReply::Failed { error } => return Err(error),
                HostReply::Imported { .. }
                | HostReply::Font { .. }
                | HostReply::AssetsChecked { .. }
                | HostReply::Encoded { .. } => {}
            }
        }
        Ok(())
    }
}
