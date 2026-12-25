//! Scalar decisions shared with the knowledge verification harness.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (body && !known),
))]
pub(crate) fn follows(body: bool, known: bool) -> bool {
    body && !known
}

#[cfg(any(feature = "authorization", verus_keep_ghost))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (lo <= first && first <= last && last <= hi),
))]
pub(crate) fn covers(lo: i64, hi: i64, first: i64, last: i64) -> bool {
    lo <= first && first <= last && last <= hi
}
