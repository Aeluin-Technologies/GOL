//! Numeric IFC oracle, independent of the host's label construction.

use super::kernel::{
    is_poisoned_state, may_write_state, new_state, obligations, observe_state,
    poison_state, read_level,
};

#[test]
fn release_needs_all_three_authorities() {
    for bits in 0_u8..8 {
        assert_eq!(
            obligations(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0),
            bits == 7
        );
    }
}

#[test]
fn reads_preserve_the_least_upper_bound_within_clearance() {
    for current in 0..=u8::MAX {
        for data in 0..=u8::MAX {
            let required = current.max(data);
            assert_eq!(read_level(current, data, required), Some(required));
            if let Some(lower) = required.checked_sub(1) {
                assert_eq!(read_level(current, data, lower), None);
            }
        }
    }
}

#[test]
fn failed_state_never_releases_even_to_the_highest_destination()
-> Result<(), &'static str> {
    let mut state = new_state(1, 3).ok_or("valid initial level")?;
    assert!(may_write_state(&state, 1, true));
    assert!(!may_write_state(&state, 3, false));
    assert!(!may_write_state(&state, 0, true));
    assert!(observe_state(&mut state, 2, true));
    assert!(!may_write_state(&state, 1, true));
    poison_state(&mut state);
    assert!(is_poisoned_state(&state));
    assert!(!may_write_state(&state, u8::MAX, true));
    assert!(!observe_state(&mut state, 0, true));
    assert_eq!((state.current, state.maximum), (2, 3));
    Ok(())
}

#[test]
fn dimensions_and_resource_bindings_are_individually_mandatory() {
    for bits in 0_u8..8 {
        let (x, y, z) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
        assert_eq!(super::kernel::preserves(x, y, z), bits == 7);
        assert_eq!(super::kernel::bound_resource(x, y, z), bits == 7);
    }
    for a in 0..=u8::MAX {
        for b in 0..=u8::MAX {
            assert_eq!(super::kernel::meet_level(a, b), a.min(b));
        }
    }
}
