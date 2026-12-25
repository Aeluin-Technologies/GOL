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
