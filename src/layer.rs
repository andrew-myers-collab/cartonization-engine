//! One-carton packer: a layer (shelf) heuristic. Rows run along x, rows stack along y
//! inside a layer, and layers stack along z. Rows and layers are never revisited.

use crate::model::{find_item, Carton, Item, Placement, Unit};
use crate::orient::orientations;

/// Result of one packer run. `weight` is the contents weight without tare.
pub struct LayerResult {
    pub placed: Vec<Placement>,
    pub not_placed: Vec<Unit>,
    pub weight: u32,
}

/// Among the orientations that fit at (x, y, z), pick the smallest dz,
/// then the smallest dy, then the first in list order.
fn best_fit(orients: &[(u32, u32, u32)], c: &Carton, x: u32, y: u32, z: u32) -> Option<(u32, u32, u32)> {
    let mut best: Option<(u32, u32, u32)> = None;
    for o in orients {
        let (dx, dy, dz) = *o;
        let fits = u64::from(x) + u64::from(dx) <= u64::from(c.l)
            && u64::from(y) + u64::from(dy) <= u64::from(c.w)
            && u64::from(z) + u64::from(dz) <= u64::from(c.h);
        if !fits {
            continue;
        }
        best = match best {
            None => Some(*o),
            Some(b) => {
                if dz < b.2 || (dz == b.2 && dy < b.1) {
                    Some(*o)
                } else {
                    Some(b)
                }
            }
        };
    }
    best
}

/// Pack the units into one carton in the given order.
pub fn pack_carton(c: &Carton, units: &[Unit], items: &[Item]) -> LayerResult {
    let mut placed: Vec<Placement> = Vec::new();
    let mut not_placed: Vec<Unit> = Vec::new();
    let mut x: u32 = 0;
    let mut y: u32 = 0;
    let mut z: u32 = 0;
    let mut rd: u32 = 0;
    let mut lh: u32 = 0;
    let mut weight: u32 = 0;

    for u in units {
        let idx = match find_item(items, &u.sku) {
            Some(i) => i,
            None => {
                not_placed.push(u.clone());
                continue;
            }
        };
        let it = &items[idx];
        // Skip the unit when it would push the carton over its weight limit.
        if u64::from(weight) + u64::from(it.weight) + u64::from(c.tare) > u64::from(c.max_weight) {
            not_placed.push(u.clone());
            continue;
        }
        let orients = orientations(it.l, it.w, it.h, it.upright);
        // chosen = (x, y, z, dx, dy, dz)
        let mut chosen: Option<(u32, u32, u32, u32, u32, u32)> = None;
        match best_fit(&orients, c, x, y, z) {
            Some((dx, dy, dz)) => {
                chosen = Some((x, y, z, dx, dy, dz));
            }
            None => {
                // Try a new row in the same layer.
                let ny = y + rd;
                match best_fit(&orients, c, 0, ny, z) {
                    Some((dx, dy, dz)) => {
                        y = ny;
                        rd = 0;
                        chosen = Some((0, ny, z, dx, dy, dz));
                    }
                    None => {
                        // Try a new layer on top.
                        let nz = z + lh;
                        if let Some((dx, dy, dz)) = best_fit(&orients, c, 0, 0, nz) {
                            y = 0;
                            z = nz;
                            rd = 0;
                            lh = 0;
                            chosen = Some((0, 0, nz, dx, dy, dz));
                        }
                    }
                }
            }
        }
        match chosen {
            Some((px, py, pz, dx, dy, dz)) => {
                placed.push(Placement {
                    sku: u.sku.clone(),
                    unit_no: u.unit_no,
                    x: px,
                    y: py,
                    z: pz,
                    dx,
                    dy,
                    dz,
                });
                x = px + dx;
                rd = rd.max(dy);
                lh = lh.max(dz);
                weight += it.weight;
            }
            None => not_placed.push(u.clone()),
        }
    }
    LayerResult {
        placed,
        not_placed,
        weight,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{fill_tenths, PackedCarton};

    fn carton(l: u32, w: u32, h: u32, max_weight: u32, tare: u32) -> Carton {
        Carton {
            id: "C".to_string(),
            l,
            w,
            h,
            max_weight,
            tare,
        }
    }

    fn item(sku: &str, l: u32, w: u32, h: u32, weight: u32, upright: bool) -> Item {
        Item {
            sku: sku.to_string(),
            l,
            w,
            h,
            weight,
            class: "NONE".to_string(),
            upright,
        }
    }

    fn units(sku: &str, n: u32) -> Vec<Unit> {
        let mut v = Vec::new();
        for k in 1..=n {
            v.push(Unit {
                sku: sku.to_string(),
                unit_no: k,
            });
        }
        v
    }

    fn cube_run(n: u32) -> LayerResult {
        let c = carton(100, 100, 100, 100_000, 0);
        let items = vec![item("K", 50, 50, 50, 10, false)];
        pack_carton(&c, &units("K", n), &items)
    }

    fn corner(p: &Placement) -> (u32, u32, u32) {
        (p.x, p.y, p.z)
    }

    #[test]
    fn layer_one_unit() {
        let c = carton(100, 100, 100, 10_000, 0);
        let items = vec![item("A", 50, 40, 30, 10, false)];
        let r = pack_carton(&c, &units("A", 1), &items);
        assert_eq!(r.placed.len(), 1);
        assert!(r.not_placed.is_empty());
        let p = &r.placed[0];
        assert_eq!(corner(p), (0, 0, 0));
        assert_eq!((p.dx, p.dy, p.dz), (50, 40, 30));
        assert_eq!(r.weight, 10);
    }

    #[test]
    fn layer_row_fill_along_x() {
        let r = cube_run(2);
        assert_eq!(corner(&r.placed[0]), (0, 0, 0));
        assert_eq!(corner(&r.placed[1]), (50, 0, 0));
    }

    #[test]
    fn layer_new_row() {
        let r = cube_run(3);
        assert_eq!(corner(&r.placed[2]), (0, 50, 0));
    }

    #[test]
    fn layer_new_layer() {
        let r = cube_run(5);
        assert_eq!(r.placed.len(), 5);
        assert_eq!(corner(&r.placed[3]), (50, 50, 0));
        assert_eq!(corner(&r.placed[4]), (0, 0, 50));
    }

    #[test]
    fn layer_unit_too_tall_not_placed() {
        let c = carton(100, 100, 50, 10_000, 0);
        let items = vec![item("T", 20, 20, 60, 10, true)];
        let r = pack_carton(&c, &units("T", 1), &items);
        assert!(r.placed.is_empty());
        assert_eq!(r.not_placed.len(), 1);
    }

    #[test]
    fn layer_weight_limit_stops() {
        let c = carton(100, 100, 100, 1000, 100);
        let items = vec![item("H", 50, 50, 50, 400, false)];
        let r = pack_carton(&c, &units("H", 3), &items);
        assert_eq!(r.placed.len(), 2);
        assert_eq!(r.not_placed.len(), 1);
        assert_eq!(r.weight, 800);
    }

    #[test]
    fn layer_smallest_dz_orientation_chosen() {
        let c = carton(200, 200, 200, 10_000, 0);
        let items = vec![item("F", 20, 50, 100, 10, false)];
        let r = pack_carton(&c, &units("F", 1), &items);
        let p = &r.placed[0];
        assert_eq!((p.dx, p.dy, p.dz), (100, 50, 20));
    }

    #[test]
    fn layer_eight_cubes_fill_exactly() {
        let r = cube_run(9);
        assert_eq!(r.placed.len(), 8);
        assert_eq!(r.not_placed.len(), 1);
        let pc = PackedCarton {
            carton_id: "C".to_string(),
            placements: r.placed,
            weight: r.weight,
        };
        let cartons = vec![carton(100, 100, 100, 100_000, 0)];
        assert_eq!(fill_tenths(&pc, &cartons), 1000);
    }
}
