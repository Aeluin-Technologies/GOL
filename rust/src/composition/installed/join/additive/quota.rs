//! Scalar preflight for a bounded additive union.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

/// Count every occurrence, rejecting overflow and logical quota exhaustion.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    match result {
        Some(next) => next == prior + added && next <= limit,
        None => prior + added > limit,
    },
))]
pub(crate) fn extend_count(
    prior: usize,
    added: usize,
    limit: usize,
) -> Option<usize> {
    match prior.checked_add(added) {
        Some(next) if next <= limit => Some(next),
        _ => None,
    }
}
