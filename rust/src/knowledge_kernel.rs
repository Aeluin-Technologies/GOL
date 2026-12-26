//! Scalar decisions shared with the knowledge verification harness.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

/// Bound the payload of a populated detached GSCS v1 role before hashing.
/// An empty stream has no header. The caller checks that case separately.
#[cfg(any(feature = "archive", verus_keep_ghost))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (count > 0 && match role {
        1 => count <= 16384 && bytes == 39 * count,
        2 => count <= 16384 && 101 * count <= bytes <= 108 * count,
        3 => count <= 16384 && 7 * count <= bytes <= 14 * count,
        4 => count <= 16384 && 11 * count <= bytes <= 18 * count,
        5 => count <= 65536 && 3 * count <= bytes <= 19 * count,
        _ => false,
    }),
))]
pub(crate) fn segment_extent(role: u8, count: u32, bytes: u32) -> bool {
    if count == 0 || count > 65_536 || (role != 5 && count > 16_384) {
        return false;
    }
    match role {
        1 => bytes == 39 * count,
        2 => 101 * count <= bytes && bytes <= 108 * count,
        3 => 7 * count <= bytes && bytes <= 14 * count,
        4 => 11 * count <= bytes && bytes <= 18 * count,
        5 => 3 * count <= bytes && bytes <= 19 * count,
        _ => false,
    }
}

/// Capabilities required independently of the archive and its transport.
///
/// These profiles are not ordered by version. For example, a knowledge
/// archive cannot substitute for an ordinary definitions archive.
#[cfg(any(feature = "archive", verus_keep_ghost))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MinimumProfile {
    /// Original pin-only contract, restricted to legacy kinds of this reader.
    Legacy,
    /// Ordinary definitions (GOLC 1/0).
    Definitions,
    /// A single instance revision (GOLC 1/1).
    Revision,
    /// A consistent instance snapshot (GOLC 1/2).
    Snapshot,
    /// Legacy knowledge definitions (GOLC 2/3).
    Knowledge,
    /// Requires catalogue replay or a P2-bound instance. Always refused
    /// until the corresponding reader and checks are available.
    P2,
}

/// Match an authenticated header to the independent host requirement.
/// Pin authentication and subsequent directory and authority checks remain
/// obligations of the reader. No numeric ordering expresses compatibility.
#[cfg(any(feature = "archive", verus_keep_ghost))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == match required {
        MinimumProfile::Legacy => (version == 1 && kind <= 2) || (version == 2 && kind == 3),
        MinimumProfile::Definitions => version == 1 && kind == 0,
        MinimumProfile::Revision => version == 1 && kind == 1,
        MinimumProfile::Snapshot => version == 1 && kind == 2,
        MinimumProfile::Knowledge => version == 2 && kind == 3,
        MinimumProfile::P2 => false,
    },
))]
pub(crate) fn legacy_profile(
    version: u32,
    kind: u32,
    required: MinimumProfile,
) -> bool {
    let supported = match kind {
        0..=2 => version == 1,
        3 => version == 2,
        _ => false,
    };
    supported &&
        match required {
            MinimumProfile::Legacy => true,
            MinimumProfile::Definitions => kind == 0,
            MinimumProfile::Revision => kind == 1,
            MinimumProfile::Snapshot => kind == 2,
            MinimumProfile::Knowledge => kind == 3,
            MinimumProfile::P2 => false,
        }
}

/// Positive evidence must stay inside one class. Explicit refutation
/// requires no merge and remains admissible even inside a class.
#[cfg(any(feature = "archive", verus_keep_ghost))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (positive ==> same_class),
))]
pub(crate) fn equality_edge(positive: bool, same_class: bool) -> bool {
    !positive || same_class
}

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

/// A strict rank increase is required on every operational dependency.
#[cfg(any(feature = "archive", verus_keep_ghost))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (source < target),
))]
pub(crate) fn precedes(source: usize, target: usize) -> bool {
    source < target
}

/// Admission to a half-open interval never computes a time difference.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (start <= instant && instant < end),
))]
pub(crate) fn within(start: i64, end: i64, instant: i64) -> bool {
    start <= instant && instant < end
}

/// Equal dimensions alone cannot identify a quantity kind.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (same_kind && same_dimension),
))]
pub(crate) fn compatible(same_kind: bool, same_dimension: bool) -> bool {
    same_kind && same_dimension
}

/// Combine a single dimension axis, rejecting any unrepresentable result.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    ({
        let value = if divide { a - b } else { a + b };
        match result {
            Some(n) => n == value,
            None => value < -128 || value > 127,
        }
    }),
))]
pub(crate) fn exponent(a: i8, b: i8, divide: bool) -> Option<i8> {
    if divide {
        a.checked_sub(b)
    } else {
        a.checked_add(b)
    }
}

/// Widen each rational numerator before multiplying.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == a * b,
))]
pub(crate) fn product(a: i64, b: i64) -> i128 {
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(-85070591730234615865843651857942052864 <= a * b <= 85070591730234615865843651857942052864) by (nonlinear_arith)
            requires -9223372036854775808 <= a <= 9223372036854775808, -9223372036854775808 <= b <= 9223372036854775808;
    }
    (a as i128) * (b as i128)
}

/// Exact numerator over the product denominator after shifting an origin.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (if subtract { a * d - b * c } else { a * d + b * c }),
))]
pub(crate) fn shift(a: i64, b: u32, c: i64, d: u32, subtract: bool) -> i128 {
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(-39614081257132168796771975168 <= a * d <= 39614081257132168796771975168) by (nonlinear_arith)
            requires -9223372036854775808 <= a <= 9223372036854775808, 0 <= d <= 4294967296;
        assert(-39614081257132168796771975168 <= b * c <= 39614081257132168796771975168) by (nonlinear_arith)
            requires -9223372036854775808 <= c <= 9223372036854775808, 0 <= b <= 4294967296;
    }
    let x = (a as i128) * (d as i128);
    let y = (b as i128) * (c as i128);
    if subtract { x - y } else { x + y }
}

/// Budget one Cartesian product axis before materializing any tuples.
#[cfg(any(feature = "archive", verus_keep_ghost))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    match result {
        Some(n) => n == count * width && n <= limit,
        None => count * width > limit,
    },
))]
pub(crate) fn bounded_product(
    count: usize,
    width: usize,
    limit: usize,
) -> Option<usize> {
    match count.checked_mul(width) {
        Some(n) if n <= limit => Some(n),
        _ => None,
    }
}

/// Peel the least significant digit of a mixed-radix tuple index.
#[cfg(any(feature = "archive", verus_keep_ghost))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    match result {
        Some((outer, inner)) => width > 0 && outer == rank / width && inner == rank % width,
        None => width == 0,
    },
))]
pub(crate) fn coordinate(rank: usize, width: usize) -> Option<(usize, usize)> {
    let outer = rank.checked_div(width)?;
    Some((outer, rank % width))
}
#[cfg(all(test, feature = "authorization"))]
mod tests {
    use super::{covers, follows};

    #[test]
    fn replay_and_saturation_are_complementary() {
        for body in [true, false] {
            for known in [true, false] {
                assert_eq!(
                    follows(body, known),
                    matches!((body, known), (true, false))
                );
            }
        }
    }

    #[test]
    fn ports_reject_empty_or_outside_producer_ranges() {
        for low in -2..=2 {
            for high in -2..=2 {
                for a in -2..=2 {
                    for b in -2..=2 {
                        let mut producer = a..=b;
                        let consumer = low..=high;
                        assert_eq!(
                            covers(low, high, a, b),
                            !producer.is_empty() &&
                                producer.all(|n| consumer.contains(&n))
                        );
                    }
                }
            }
        }
    }
}

#[cfg(all(test, feature = "archive", feature = "parser"))]
mod transition_tests {
    use super::*;

    #[test]
    fn retained_premise_requires_descent_only_on_the_witness() {
        for depth in [0, 1, usize::MAX] {
            for head in [None, Some(0), Some(1), Some(usize::MAX)] {
                assert!(!retained_premise(false, depth, head));
                assert_eq!(
                    retained_premise(true, depth, head),
                    head.is_none_or(|rank| rank > depth)
                );
            }
        }
    }

    #[test]
    fn delta_owner_requires_the_first_arrival_at_this_round() {
        for position in 0..4 {
            for pivot in 0..4 {
                for round in [0, 1, 2, usize::MAX] {
                    for depth in [0, 1, 2, 3, usize::MAX] {
                        let eligible = depth <= round &&
                            (position >= pivot || depth != round) &&
                            (position != pivot || depth == round);
                        assert_eq!(
                            delta_member(position, pivot, depth, round),
                            eligible
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn only_strict_topological_progress_is_admitted() {
        for source in [0, 1, 2, usize::MAX] {
            for target in [0, 1, 2, usize::MAX] {
                assert_eq!(
                    precedes(source, target),
                    target
                        .checked_sub(source)
                        .is_some_and(|distance| distance != 0)
                );
            }
        }
    }

    #[test]
    fn time_is_half_open_and_dimensions_are_nominal() {
        for lo in [-3, 0, 2] {
            for hi in [-2, 0, 3] {
                for point in -4..=4 {
                    assert_eq!(
                        within(lo, hi, point),
                        (lo..hi).contains(&point)
                    );
                }
            }
        }
        for kind in [true, false] {
            for dims in [true, false] {
                assert_eq!(
                    compatible(kind, dims),
                    matches!((kind, dims), (true, true))
                );
            }
        }
    }

    #[test]
    fn exponent_arithmetic_is_exact_or_rejected() {
        for a in i8::MIN..=i8::MAX {
            for b in i8::MIN..=i8::MAX {
                let left = i16::from(a);
                let right = i16::from(b);
                assert_eq!(
                    exponent(a, b, true),
                    i8::try_from(left - right).ok()
                );
                assert_eq!(
                    exponent(a, b, false),
                    i8::try_from(left + right).ok()
                );
            }
        }
    }

    #[test]
    fn rational_intermediates_do_not_narrow() {
        for a in [i64::MIN, -17, 0, 7, i64::MAX] {
            for c in [i64::MIN, -13, 0, 2, i64::MAX] {
                let left = i128::from(a);
                let right = i128::from(c);
                assert_eq!(Some(product(a, c)), left.checked_mul(right));
                for (b, d) in [(1, 1), (2, 3), (u32::MAX, u32::MAX)] {
                    let x = left * i128::from(d);
                    let y = right * i128::from(b);
                    assert_eq!(
                        Some(shift(a, b, c, d, true)),
                        x.checked_sub(y)
                    );
                    assert_eq!(
                        Some(shift(a, b, c, d, false)),
                        x.checked_add(y)
                    );
                }
            }
        }
    }

    #[test]
    fn expansion_has_an_exact_boundary_and_a_unique_coordinate() {
        for count in [0, 1, 2, 15, 16, usize::MAX] {
            for width in [0, 1, 2, 3, 16, usize::MAX] {
                for limit in [0, 1, 15, 16, 32, usize::MAX] {
                    let expected = count
                        .checked_mul(width)
                        .filter(|total| total <= &limit);
                    assert_eq!(bounded_product(count, width, limit), expected);
                }
                match coordinate(count, width) {
                    None => assert_eq!(width, 0),
                    Some((outer, inner)) => {
                        assert!(inner < width);
                        assert_eq!(outer * width + inner, count);
                    },
                }
            }
        }
    }
}

/// Only the leftmost premise in the current delta may own a match.
#[cfg(any(feature = "archive", verus_keep_ghost))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (depth <= round && (position < pivot ==> depth < round)
             && (position == pivot ==> depth == round)),
))]
pub(crate) fn delta_member(
    position: usize,
    pivot: usize,
    depth: usize,
    round: usize,
) -> bool {
    if position < pivot {
        depth < round
    } else if position == pivot {
        depth == round
    } else {
        depth <= round
    }
}

/// Only the chosen witness requires a strictly lower predecessor.
/// Alternative origins may be cyclic but require every premise to survive.
#[cfg(any(feature = "archive", verus_keep_ghost))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (retained && match witness_depth {
        Some(head) => depth < head,
        None => true,
    }),
))]
pub(crate) fn retained_premise(
    retained: bool,
    depth: usize,
    witness_depth: Option<usize>,
) -> bool {
    retained &&
        match witness_depth {
            Some(head) => depth < head,
            None => true,
        }
}
