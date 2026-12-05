//! Geometry self-check: every placement lies inside the carton and no two overlap.

use crate::model::{Carton, Placement};

/// True when the spans [a, a + ad) and [b, b + bd) share a positive length.
fn spans_overlap(a: u32, ad: u32, b: u32, bd: u32) -> bool {
    let a_end = u64::from(a) + u64::from(ad);
    let b_end = u64::from(b) + u64::from(bd);
    u64::from(a) < b_end && u64::from(b) < a_end
}

/// Two boxes overlap when they overlap on all three axes with positive length.
pub fn overlaps(p: &Placement, q: &Placement) -> bool {
    spans_overlap(p.x, p.dx, q.x, q.dx)
        && spans_overlap(p.y, p.dy, q.y, q.dy)
        && spans_overlap(p.z, p.dz, q.z, q.dz)
}

fn inside(p: &Placement, c: &Carton) -> bool {
    p.dx > 0
        && p.dy > 0
        && p.dz > 0
        && u64::from(p.x) + u64::from(p.dx) <= u64::from(c.l)
        && u64::from(p.y) + u64::from(p.dy) <= u64::from(c.w)
        && u64::from(p.z) + u64::from(p.dz) <= u64::from(c.h)
}

/// Check one packed carton. A failure means a program bug.
pub fn verify(c: &Carton, placements: &[Placement]) -> Result<(), String> {
    for p in placements {
        if !inside(p, c) {
            return Err(format!("{} unit {} lies outside the carton", p.sku, p.unit_no));
        }
    }
    for i in 0..placements.len() {
        for j in (i + 1)..placements.len() {
            let (p, q) = (&placements[i], &placements[j]);
            if overlaps(p, q) {
                return Err(format!(
                    "{} unit {} overlaps {} unit {}",
                    p.sku, p.unit_no, q.sku, q.unit_no
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carton() -> Carton {
        Carton {
            id: "C".to_string(),
            l: 100,
            w: 100,
            h: 100,
            max_weight: 1000,
            tare: 0,
        }
    }

    fn place(n: u32, x: u32, y: u32, z: u32, side: u32) -> Placement {
        Placement {
            sku: "K".to_string(),
            unit_no: n,
            x,
            y,
            z,
            dx: side,
            dy: side,
            dz: side,
        }
    }

    #[test]
    fn verify_inside_check() {
        assert!(verify(&carton(), &[place(1, 50, 50, 50, 50)]).is_ok());
        assert!(verify(&carton(), &[place(1, 60, 0, 0, 50)]).is_err());
    }

    #[test]
    fn verify_overlap_detected() {
        let ps = vec![place(1, 0, 0, 0, 50), place(2, 25, 25, 25, 50)];
        assert!(verify(&carton(), &ps).is_err());
    }

    #[test]
    fn verify_touching_faces_not_overlap() {
        let ps = vec![place(1, 0, 0, 0, 50), place(2, 50, 0, 0, 50), place(3, 0, 0, 50, 50)];
        assert!(!overlaps(&ps[0], &ps[1]));
        assert!(verify(&carton(), &ps).is_ok());
    }
}
