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

/// Check one dimension against both the verified manifest and the profile.
/// Used for record count, origin count and every occurrence vector width.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (actual == expected && actual <= bound),
))]
pub(crate) fn exact_count(
    expected: usize,
    actual: usize,
    bound: usize,
) -> bool {
    expected <= bound && actual == expected
}
