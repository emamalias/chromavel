//! The host: what the engine needs from the platform it runs on (SPEC-ENG-003
//! section 5): a random source for new identifiers, and frame requests
//! (SPEC-RND-001), and a clock for latency statistics (SPEC-EDT-001); asset
//! requests and jobs are added by the milestones that use them.

use std::fmt;

use chromavel_core::IdGenerator;

/// Platform services for one session.
pub trait Host: fmt::Debug {
    /// A value from a cryptographically secure random source, for new node,
    /// page, document, transaction and session identifiers (SPEC-COL-001 TR-2).
    fn random_u128(&mut self) -> u128;

    /// Asks for a call of [`crate::session::Session::render_frame`] on the next display
    /// frame (SPEC-RND-001 FR-9): the document, the viewport or pending
    /// content needs one. Requests before that frame may be coalesced. Hosts
    /// without a display ignore it.
    fn request_frame(&mut self) {}

    /// The host clock in milliseconds, the clock `input` times use
    /// (SPEC-EDT-001 section 6), for latency statistics only; never for
    /// document content, which must stay deterministic. `None` on hosts
    /// without one.
    fn now_ms(&self) -> Option<f64> {
        None
    }
}

/// A [`Host`] whose "random" values are 1, 2, 3 and so on, so that tests and
/// tools get the same identifiers on every run and platform.
///
/// Never use it for documents that leave the process: its values collide
/// across sessions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SequentialHost {
    last: u128,
}

impl SequentialHost {
    /// A host whose first value is 1.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl Host for SequentialHost {
    fn random_u128(&mut self) -> u128 {
        self.last = self.last.wrapping_add(1);
        self.last
    }
}

/// The session's [`IdGenerator`], drawing from the host's random source.
#[derive(Debug)]
pub(crate) struct HostIds(pub(crate) Box<dyn Host>);

impl IdGenerator for HostIds {
    fn next_id(&mut self) -> u128 {
        self.0.random_u128()
    }
}
