//! Item orientations as (dx, dy, dz) extents.

use crate::model::{Carton, Item};

/// List the orientations of a box in a fixed order and remove duplicates.
/// An upright item keeps only the first two, so its height stays vertical.
pub fn orientations(l: u32, w: u32, h: u32, upright: bool) -> Vec<(u32, u32, u32)> {
    let all = [
        (l, w, h),
        (w, l, h),
        (l, h, w),
        (h, l, w),
        (w, h, l),
        (h, w, l),
    ];
    let keep = if upright { 2 } else { 6 };
    let mut out: Vec<(u32, u32, u32)> = Vec::new();
    for o in all.iter().take(keep) {
        if !out.contains(o) {
            out.push(*o);
        }
    }
    out
}

/// True when the item fits the empty carton in at least one orientation.
pub fn fits_dims(it: &Item, c: &Carton) -> bool {
    for (dx, dy, dz) in orientations(it.l, it.w, it.h, it.upright) {
        if dx <= c.l && dy <= c.w && dz <= c.h {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orient_six_for_distinct_sides() {
        assert_eq!(orientations(10, 20, 30, false).len(), 6);
    }

    #[test]
    fn orient_cube_removes_duplicates() {
        assert_eq!(orientations(50, 50, 50, false), vec![(50, 50, 50)]);
        assert_eq!(orientations(50, 50, 20, false).len(), 3);
    }

    #[test]
    fn orient_upright_gives_two() {
        assert_eq!(orientations(10, 20, 30, true), vec![(10, 20, 30), (20, 10, 30)]);
    }

    #[test]
    fn orient_fixed_order() {
        assert_eq!(
            orientations(1, 2, 3, false),
            vec![(1, 2, 3), (2, 1, 3), (1, 3, 2), (3, 1, 2), (2, 3, 1), (3, 2, 1)]
        );
    }
}
