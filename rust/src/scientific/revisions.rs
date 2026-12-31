//! Bounded proposal admission. The host persists one window per investigation.

use std::collections::BTreeSet;

use super::{Compilation, scientific_kernel};

/// One bounded sequence of proposals. Seed it with the original specification.
/// A new generation does not reset this window.
pub struct RevisionWindow {
    remaining: usize,
    max_depth: usize,
    max_fanout: usize,
    seen: BTreeSet<String>,
    stopped: bool,
}

impl RevisionWindow {
    /// Set explicit bounds on revisions, prospective depth and propagation.
    pub fn new(
        initial: &Compilation,
        budget: usize,
        max_depth: usize,
        max_fanout: usize,
    ) -> Self {
        Self {
            remaining: budget,
            max_depth,
            max_fanout,
            seen: BTreeSet::from([initial.fingerprint().to_owned()]),
            stopped: false,
        }
    }

    /// Admit once or permanently abstain. Depth and propagation are supplied
    /// by the trusted host from the complete immutable investigation lineage.
    pub fn propose(
        &mut self,
        candidate: &Compilation,
        depth: usize,
        fanout: usize,
        converged: bool,
    ) -> bool {
        if self.stopped ||
            !scientific_kernel::permits_revision(
                self.remaining,
                depth,
                self.max_depth,
                fanout,
                self.max_fanout,
                self.seen.contains(candidate.fingerprint()),
                converged,
            )
        {
            self.stopped = true;
            return false;
        }
        self.remaining -= 1;
        self.seen.insert(candidate.fingerprint().to_owned())
    }
}

/// Host evidence for a specific immutable proposal and base generation.
/// The caller verifies signatures and authority before constructing it.
pub struct Review<'a> {
    /// Generation pinned when the candidate was opened.
    pub base: u64,
    /// Fingerprint covered by the qualification evidence.
    pub qualified: Option<&'a str>,
    /// Fingerprint covered by the explicit release approval.
    pub approved: Option<&'a str>,
}

impl Review<'_> {
    /// Return the next generation only for current, fully reviewed content.
    /// The caller still needs a fenced compare-and-swap and live
    /// authorization.
    pub fn next_generation(
        &self,
        current: u64,
        candidate: &Compilation,
    ) -> Option<u64> {
        let matches = self.qualified == Some(candidate.fingerprint()) &&
            self.approved == self.qualified;
        if scientific_kernel::publishable(
            current,
            self.base,
            self.qualified.is_some(),
            self.approved.is_some(),
            matches,
        ) {
            current.checked_add(1)
        } else {
            None
        }
    }
}
