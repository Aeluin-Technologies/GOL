//! Scalar admission decisions shared with the scientific verification harness.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

/// Require a grant for this author, the declared target and a single
/// replacement.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (allowed && target_matches && unique),
))]
pub(crate) fn permits_point(
    allowed: bool,
    target_matches: bool,
    unique: bool,
) -> bool {
    allowed && target_matches && unique
}

/// Check the prospective depth and propagation width before spending a
/// revision.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (remaining > 0 && depth <= max_depth && fanout <= max_fanout && !seen && !converged),
))]
pub(crate) fn permits_revision(
    remaining: usize,
    depth: usize,
    max_depth: usize,
    fanout: usize,
    max_fanout: usize,
    seen: bool,
    converged: bool,
) -> bool {
    remaining > 0 &&
        depth <= max_depth &&
        fanout <= max_fanout &&
        !seen &&
        !converged
}

/// Reject stale bases, exhausted generation numbers and unapproved contract
/// changes.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (current == base && current < u64::MAX && qualified && approved && matches),
))]
pub(crate) fn publishable(
    current: u64,
    base: u64,
    qualified: bool,
    approved: bool,
    matches: bool,
) -> bool {
    current == base && current < u64::MAX && qualified && approved && matches
}

/// Propagate withdrawal through the prior dependency graph.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (removed || has_removed_ancestor),
))]
pub(crate) fn invalidated(removed: bool, has_removed_ancestor: bool) -> bool {
    removed || has_removed_ancestor
}
