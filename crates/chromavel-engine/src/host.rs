//! Hosts that perform the session's requests in-process (ADR-023): the CLI,
//! tests and command scripts.

use chromavel_imaging::Limits;

use crate::assets::{AssetStore, MemoryStore};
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
            held: Vec::new(),
            hold_decodes: false,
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
                let reply = jobs::run(request, &mut *self.store, &self.limits);
                session.host_reply(id, reply);
            }
        }
    }

    /// Answers the held requests, then runs as [`Self::run`].
    pub fn release(&mut self, session: &mut Session) {
        self.hold_decodes = false;
        for (id, request) in std::mem::take(&mut self.held) {
            let reply = jobs::run(request, &mut *self.store, &self.limits);
            session.host_reply(id, reply);
        }
        self.run(session);
    }

    /// Decodes every image asset of `document` from the store and uploads it
    /// to `renderer`, for renderers that draw outside a session (exports, the
    /// golden scenes): without it, image nodes draw their placeholders.
    ///
    /// # Errors
    ///
    /// The first asset whose decode fails (`asset.missing` for bytes the store
    /// lacks), or `asset.decode_failed` for an upload the renderer refuses.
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
                HostReply::Failed { error } => return Err(error),
                HostReply::Imported { .. } => {}
            }
        }
        Ok(())
    }
}
