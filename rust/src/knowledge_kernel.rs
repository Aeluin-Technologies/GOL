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
