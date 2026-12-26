//! Production check shared with standalone Verus validation.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

/// Charge one complete result without underflow or truncation.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    match result {
        Some(next) => next + size == remaining && next <= remaining,
        None => size > remaining,
    },
))]
pub(crate) fn remaining_bytes(remaining: usize, size: usize) -> Option<usize> {
    remaining.checked_sub(size)
}
