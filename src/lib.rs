//! Fleet math library — small math functions with a C ABI.
//!
//! Eisenstein integers, the Laman edge count, an integer holonomy product,
//! Manhattan distance and a 48-sector direction code. The `fleet_*` functions
//! are `#[no_mangle] extern "C"`.
//!
//! No function panics. An answer that is not known is `-1`, `false` or `None`.
//!
//! The functions that read through a pointer are `unsafe`. They reject a null or
//! misaligned pointer and a length whose byte size passes `isize::MAX`, but they
//! cannot check that the memory is really there: that is the caller's promise.
//!
//! ```compile_fail
//! // Reading through a raw pointer needs `unsafe`.
//! fleet_math_c::fleet_holonomy_check(8 as *const i64, 4);
//! ```

const SQRT_3: f64 = 1.732_050_807_568_877_2;

/// Largest coordinate magnitude [`snap`] accepts.
pub const SNAP_LIMIT: f32 = 1.0e8;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

/// Borrow `len` values, or `None` if the pointer or length cannot be a slice.
///
/// # Safety
/// If `ptr` is non-null and aligned, it must point to `len` initialised values
/// in one allocation that nobody writes to while the slice is in use.
unsafe fn slice<'a, T>(ptr: *const T, len: usize) -> Option<&'a [T]> {
    let fits = len <= isize::MAX as usize / std::mem::size_of::<T>();
    let aligned = ptr as usize & (std::mem::align_of::<T>() - 1) == 0;
    if ptr.is_null() || !aligned || !fits {
        return None;
    }
    // SAFETY: non-null, aligned and at most isize::MAX bytes, checked above;
    // the caller promises the memory itself (see this function's contract).
    Some(unsafe { std::slice::from_raw_parts(ptr, len) })
}

// ---------------------------------------------------------------------------
// Eisenstein lattice snapping
// ---------------------------------------------------------------------------

/// Result of snapping a point to the nearest Eisenstein integer.
#[derive(Debug, Clone)]
#[repr(C)]
pub struct SnapResult {
    pub snap_a: i32,
    pub snap_b: i32,
    pub error: f32,
    pub chamber: i32,
}

/// Snap a single (x, y) point to the nearest Eisenstein integer a + bω.
///
/// Returns `None` if a coordinate is not finite or exceeds [`SNAP_LIMIT`].
/// `error` is the distance to the lattice point; `chamber` (0..=5) is the 60°
/// sector of the offset, counted from the negative x axis, and 0 on the point.
pub fn snap(x: f32, y: f32) -> Option<SnapResult> {
    // `<=` is false for NaN.
    if !(x.abs() <= SNAP_LIMIT && y.abs() <= SNAP_LIMIT) {
        return None;
    }
    let (x, y) = (f64::from(x), f64::from(y));
    let b0 = (2.0 * y / SQRT_3).floor() as i32;
    let a0 = (x + y / SQRT_3).floor() as i32;
    let offset = |a: i32, b: i32| {
        let dx = x - (f64::from(a) - f64::from(b) * 0.5);
        let dy = y - f64::from(b) * SQRT_3 * 0.5;
        (dx, dy)
    };

    let mut best = (a0, b0, f64::MAX);
    for a in a0 - 1..=a0 + 1 {
        for b in b0 - 1..=b0 + 1 {
            let (dx, dy) = offset(a, b);
            let err = dx * dx + dy * dy;
            if err < best.2 {
                best = (a, b, err);
            }
        }
    }

    let (snap_a, snap_b, err) = best;
    let error = err.sqrt();
    let chamber = if error < 1e-6 {
        0
    } else {
        let (dx, dy) = offset(snap_a, snap_b);
        let turn = dy.atan2(dx) + std::f64::consts::PI;
        (turn / (std::f64::consts::PI / 3.0)).floor() as i32 % 6
    };

    Some(SnapResult {
        snap_a,
        snap_b,
        error: error as f32,
        chamber,
    })
}

/// Batch snap for interleaved (x, y) pairs: [x0, y0, x1, y1, ...].
///
/// Returns `None` if the length is odd or any point is refused by [`snap`].
pub fn batch_snap(flat: &[f32]) -> Option<Vec<SnapResult>> {
    if flat.len() % 2 != 0 {
        return None;
    }
    flat.chunks(2).map(|p| snap(p[0], p[1])).collect()
}

// ---------------------------------------------------------------------------
// C-compatible API
// ---------------------------------------------------------------------------

/// Eisenstein integer norm: N(a + bω) = a² − ab + b²
///
/// Returns -1 if the norm does not fit in `int64_t`.
#[no_mangle]
pub extern "C" fn fleet_eisenstein_norm(a: i32, b: i32) -> i64 {
    let (a, b) = (i128::from(a), i128::from(b));
    i64::try_from(a * a - a * b + b * b).unwrap_or(-1)
}

/// Edge count of a minimally rigid (Laman) graph in the plane: 2V − 3.
///
/// Returns 0 for 0 or 1 vertices, and -1 for a negative count or if 2V − 3
/// does not fit in `int32_t`.
#[no_mangle]
pub extern "C" fn fleet_laman_edges(vertices: i32) -> i32 {
    match vertices {
        0 | 1 => 0,
        v if v < 0 => -1,
        v => i32::try_from(2 * i64::from(v) - 3).unwrap_or(-1),
    }
}

/// Whether there are enough edges for a rigid graph: E ≥ 2V − 3.
///
/// Enough edges is necessary, not sufficient: this never looks at which
/// vertices the edges join, so `true` does not mean the graph is rigid.
#[no_mangle]
pub extern "C" fn fleet_edge_count_can_be_rigid(vertices: i32, edges: i32) -> bool {
    vertices >= 0 && edges >= 0 && i64::from(edges) >= 2 * i64::from(vertices) - 3
}

/// Whether the product of `transforms[0..len)` equals 1, exactly.
///
/// Returns false for a null or unusable pointer and for `len == 0`.
///
/// # Safety
/// A non-null, aligned `transforms` must point to `len` readable `int64_t`.
#[no_mangle]
pub unsafe extern "C" fn fleet_holonomy_check(transforms: *const i64, len: usize) -> bool {
    // SAFETY: the caller's contract is the one `slice` asks for.
    let Some(t) = (unsafe { slice(transforms, len) }) else {
        return false;
    };
    // Integers multiply to 1 only if each is ±1 and the -1s pair off.
    !t.is_empty()
        && t.iter().all(|&x| x == 1 || x == -1)
        && t.iter().filter(|&&x| x == -1).count() % 2 == 0
}

/// Manhattan (L1) distance Σ|a[i] − b[i]|.
///
/// Returns -1 for a null or unusable pointer, or if the sum does not fit in
/// `int64_t`. Two vectors of length 0 are at distance 0.
///
/// # Safety
/// Non-null, aligned `a` and `b` must each point to `len` readable `int32_t`.
#[no_mangle]
pub unsafe extern "C" fn fleet_manhattan_distance(a: *const i32, b: *const i32, len: usize) -> i64 {
    // SAFETY: the caller's contract is the one `slice` asks for, for both.
    let (Some(a), Some(b)) = (unsafe { slice(a, len) }, unsafe { slice(b, len) }) else {
        return -1;
    };
    a.iter()
        .zip(b)
        .try_fold(0i64, |sum, (&x, &y)| {
            sum.checked_add((i64::from(x) - i64::from(y)).abs())
        })
        .unwrap_or(-1)
}

/// Number of discrete directions in Pythagorean-48 encoding.
pub const PYTHAGOREAN_48_DIRECTIONS: usize = 48;

/// Quantize the direction of (x, y) into one of 48 sectors of 7.5°.
///
/// Returns 0..=47, where sector 0 starts at the positive x-axis. Returns -1 for
/// the zero vector and for NaN or infinite input, which have no direction here.
#[no_mangle]
pub extern "C" fn fleet_pythagorean48_encode(x: f64, y: f64) -> i32 {
    if !x.is_finite() || !y.is_finite() || (x == 0.0 && y == 0.0) {
        return -1;
    }
    let mut angle = y.atan2(x);
    if angle < 0.0 {
        angle += std::f64::consts::TAU;
    }
    let sector = (angle / (std::f64::consts::TAU / 48.0)).floor() as i32;
    sector.clamp(0, 47)
}

#[cfg(test)]
mod tests {
    use super::*;

    // -- Existing snap tests --

    #[test]
    fn test_snap_origin() {
        let r = snap(0.0, 0.0).unwrap();
        assert_eq!(r.snap_a, 0);
        assert_eq!(r.snap_b, 0);
        assert!(r.error < 0.001);
    }

    #[test]
    fn test_batch_snap() {
        let flat = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0];
        let results = batch_snap(&flat).unwrap();
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].snap_a, 0);
        assert_eq!(results[0].snap_b, 0);
    }

    // -- Eisenstein norm tests --

    #[test]
    fn test_eisenstein_norm_zero() {
        assert_eq!(fleet_eisenstein_norm(0, 0), 0);
    }

    #[test]
    fn test_eisenstein_norm_unit() {
        // N(1, 0) = 1
        assert_eq!(fleet_eisenstein_norm(1, 0), 1);
        // N(0, 1) = 1
        assert_eq!(fleet_eisenstein_norm(0, 1), 1);
        // N(1, 1) = 1 - 1 + 1 = 1
        assert_eq!(fleet_eisenstein_norm(1, 1), 1);
    }

    #[test]
    fn test_eisenstein_norm_larger() {
        // N(2, 3) = 4 - 6 + 9 = 7
        assert_eq!(fleet_eisenstein_norm(2, 3), 7);
        // N(-2, 3) = 4 + 6 + 9 = 19
        assert_eq!(fleet_eisenstein_norm(-2, 3), 19);
    }

    #[test]
    fn test_eisenstein_norm_symmetry() {
        // N(a,b) = N(b,a) = N(-a,-b)
        assert_eq!(fleet_eisenstein_norm(3, 5), fleet_eisenstein_norm(5, 3));
        assert_eq!(fleet_eisenstein_norm(3, 5), fleet_eisenstein_norm(-3, -5));
    }

    // -- Laman edges tests --

    #[test]
    fn test_laman_edges_basic() {
        assert_eq!(fleet_laman_edges(2), 1); // 2*2-3 = 1
        assert_eq!(fleet_laman_edges(3), 3); // 2*3-3 = 3
        assert_eq!(fleet_laman_edges(4), 5); // 2*4-3 = 5
        assert_eq!(fleet_laman_edges(10), 17); // 2*10-3 = 17
    }

    #[test]
    fn test_laman_edges_degenerate() {
        assert_eq!(fleet_laman_edges(0), 0);
        assert_eq!(fleet_laman_edges(1), 0);
        assert_eq!(fleet_laman_edges(-5), -1);
    }

    // -- Rigidity tests --

    #[test]
    fn test_is_rigid_true() {
        assert!(fleet_edge_count_can_be_rigid(3, 3)); // exactly Laman
        assert!(fleet_edge_count_can_be_rigid(4, 6)); // over-constrained
        assert!(fleet_edge_count_can_be_rigid(2, 1)); // minimal
    }

    #[test]
    fn test_is_rigid_false() {
        assert!(!fleet_edge_count_can_be_rigid(3, 2)); // one short
        assert!(!fleet_edge_count_can_be_rigid(4, 4)); // need 5
        assert!(!fleet_edge_count_can_be_rigid(10, 10)); // need 17
    }

    #[test]
    fn test_is_rigid_degenerate() {
        // V < 2: any non-negative edge count is "rigid" (vacuous)
        assert!(fleet_edge_count_can_be_rigid(0, 0));
        assert!(fleet_edge_count_can_be_rigid(1, 0));
        assert!(!fleet_edge_count_can_be_rigid(0, -1)); // negative edges, not rigid
    }

    // -- Holonomy check tests --

    #[test]
    fn test_holonomy_identity() {
        let t: [i64; 1] = [1];
        assert!(unsafe { fleet_holonomy_check(t.as_ptr(), 1) });
    }

    #[test]
    fn test_holonomy_pair() {
        let t: [i64; 2] = [2, -2];
        // 2 * (-2) = -4, not identity
        assert!(!unsafe { fleet_holonomy_check(t.as_ptr(), 2) });
    }

    #[test]
    fn test_holonomy_product_one() {
        let _t: [i64; 3] = [2, 3, -6]; // not identity (product = -36)
                                       // For multiplicative holonomy with integers, only ±1 factors give product 1.
        let t2: [i64; 4] = [1, 1, 1, 1];
        assert!(unsafe { fleet_holonomy_check(t2.as_ptr(), 4) });
    }

    #[test]
    fn test_holonomy_null() {
        assert!(!unsafe { fleet_holonomy_check(std::ptr::null(), 0) });
        assert!(!unsafe { fleet_holonomy_check(std::ptr::null(), 5) });
    }

    #[test]
    fn test_holonomy_non_identity() {
        let t: [i64; 2] = [1, 2];
        assert!(!unsafe { fleet_holonomy_check(t.as_ptr(), 2) });
    }

    // -- Manhattan distance tests --

    #[test]
    fn test_manhattan_same() {
        let a: [i32; 3] = [1, 2, 3];
        let b: [i32; 3] = [1, 2, 3];
        assert_eq!(
            unsafe { fleet_manhattan_distance(a.as_ptr(), b.as_ptr(), 3) },
            0
        );
    }

    #[test]
    fn test_manhattan_simple() {
        let a: [i32; 3] = [0, 0, 0];
        let b: [i32; 3] = [1, 2, 3];
        assert_eq!(
            unsafe { fleet_manhattan_distance(a.as_ptr(), b.as_ptr(), 3) },
            6
        );
    }

    #[test]
    fn test_manhattan_negative() {
        let a: [i32; 2] = [-1, -2];
        let b: [i32; 2] = [1, 2];
        assert_eq!(
            unsafe { fleet_manhattan_distance(a.as_ptr(), b.as_ptr(), 2) },
            6
        );
    }

    // -- Pythagorean-48 tests --

    #[test]
    fn test_pythag48_zero() {
        assert_eq!(fleet_pythagorean48_encode(0.0, 0.0), -1);
    }

    #[test]
    fn test_pythag48_positive_x() {
        // 0° → sector 0
        assert_eq!(fleet_pythagorean48_encode(1.0, 0.0), 0);
    }

    #[test]
    fn test_pythag48_positive_y() {
        // 90° → sector 12 (90 / 7.5 = 12)
        assert_eq!(fleet_pythagorean48_encode(0.0, 1.0), 12);
    }

    #[test]
    fn test_pythag48_negative_x() {
        // 180° → sector 24 (180 / 7.5 = 24)
        assert_eq!(fleet_pythagorean48_encode(-1.0, 0.0), 24);
    }

    #[test]
    fn test_pythag48_negative_y() {
        // 270° → sector 36 (270 / 7.5 = 36)
        assert_eq!(fleet_pythagorean48_encode(0.0, -1.0), 36);
    }

    #[test]
    fn test_pythag48_45deg() {
        // 45° → sector 6 (45 / 7.5 = 6)
        assert_eq!(fleet_pythagorean48_encode(1.0, 1.0), 6);
    }

    #[test]
    fn snap_is_nearest_by_brute_force() {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s % 20_001) as f32 / 1000.0 - 10.0
        };
        for _ in 0..2000 {
            let (x, y) = (next(), next());
            let mut best = f64::MAX;
            for a in -40..=40 {
                for b in -40..=40 {
                    let px = f64::from(a) - f64::from(b) / 2.0;
                    let py = f64::from(b) * 3.0f64.sqrt() / 2.0;
                    best = best.min((f64::from(x) - px).hypot(f64::from(y) - py));
                }
            }
            let got = snap(x, y).unwrap();
            assert!((f64::from(got.error) - best).abs() < 1e-6, "{x} {y}");
        }
    }

    #[test]
    fn snap_refuses_bad_input() {
        assert!(snap(f32::NAN, 0.0).is_none());
        assert!(snap(0.0, 1.0e30).is_none());
        assert!(batch_snap(&[1.0]).is_none());
    }
}
