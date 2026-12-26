// Calls go through `unsafe` so this file also builds against 0.1.0.

use fleet_math_c::*;
use std::ptr::null;

#[test]
fn product_does_not_wrap_to_one() {
    let t = [3, -6148914691236517205i64];
    assert!(!unsafe { fleet_holonomy_check(t.as_ptr(), 2) });
}

#[test]
fn missing_input_never_passes() {
    assert!(!unsafe { fleet_holonomy_check(null(), 0) });
    assert!(!unsafe { fleet_holonomy_check(null(), 3) });
    assert_eq!(unsafe { fleet_manhattan_distance(null(), null(), 1) }, -1);
}

#[test]
fn no_direction_is_minus_one() {
    for (x, y) in [(f64::NAN, 1.0), (f64::INFINITY, 0.0), (0.0, 0.0)] {
        assert_eq!(fleet_pythagorean48_encode(x, y), -1, "{x},{y}");
    }
}

#[test]
fn large_counts_are_minus_one() {
    assert_eq!(fleet_laman_edges(i32::MAX), -1);
    assert_eq!(fleet_eisenstein_norm(i32::MIN, i32::MAX), -1);
}
