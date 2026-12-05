//! Carton choice per order: unit order, mix groups, single-carton choice,
//! multi-carton split, downsize pass, and the geometry self-check.

use crate::layer::pack_carton;
use crate::mix::mix_groups;
use crate::model::{
    find_carton, find_item, finding, Carton, Finding, Item, OrderLine, OrderPlan, PackedCarton, Unit,
};
use crate::orient::fits_dims;
use crate::verify::verify;

/// Cartons sorted by inner volume ascending, then id.
pub fn sorted_cartons(cartons: &[Carton]) -> Vec<Carton> {
    let mut v = cartons.to_vec();
    v.sort_by(|a, b| a.volume().cmp(&b.volume()).then(a.id.cmp(&b.id)));
    v
}

fn unit_key(u: &Unit, items: &[Item]) -> (u64, u32) {
    match find_item(items, &u.sku) {
        Some(i) => (items[i].volume(), items[i].longest()),
        None => (0, 0),
    }
}

fn class_of(u: &Unit, items: &[Item]) -> String {
    match find_item(items, &u.sku) {
        Some(i) => items[i].class.clone(),
        None => "NONE".to_string(),
    }
}

/// Rule 1: volume descending, longest side descending, sku ascending, unit number ascending.
pub fn sort_units(units: &mut [Unit], items: &[Item]) {
    units.sort_by(|a, b| {
        let (va, la) = unit_key(a, items);
        let (vb, lb) = unit_key(b, items);
        vb.cmp(&va)
            .then(lb.cmp(&la))
            .then(a.sku.cmp(&b.sku))
            .then(a.unit_no.cmp(&b.unit_no))
    });
}

fn units_volume(units: &[Unit], items: &[Item]) -> u64 {
    let mut total: u64 = 0;
    for u in units {
        total = total.saturating_add(unit_key(u, items).0);
    }
    total
}

fn units_weight(units: &[Unit], items: &[Item]) -> u64 {
    let mut total: u64 = 0;
    for u in units {
        if let Some(i) = find_item(items, &u.sku) {
            total = total.saturating_add(u64::from(items[i].weight));
        }
    }
    total
}

/// Pre-check for rule 5: the total volume fits and the total weight plus tare fits.
pub fn passes_precheck(c: &Carton, volume: u64, weight: u64) -> bool {
    volume <= c.volume() && weight.saturating_add(u64::from(c.tare)) <= u64::from(c.max_weight)
}

/// Rule 5: the first carton (smallest volume, then id) that holds every unit.
pub fn choose_single(cartons: &[Carton], units: &[Unit], items: &[Item]) -> Option<PackedCarton> {
    if units.is_empty() {
        return None;
    }
    let volume = units_volume(units, items);
    let weight = units_weight(units, items);
    for c in sorted_cartons(cartons) {
        if !passes_precheck(&c, volume, weight) {
            continue;
        }
        let r = pack_carton(&c, units, items);
        if r.not_placed.is_empty() {
            return Some(PackedCarton {
                carton_id: c.id.clone(),
                placements: r.placed,
                weight: r.weight + c.tare,
            });
        }
    }
    None
}

/// Result of packing one mix group.
pub struct GroupResult {
    pub cartons: Vec<PackedCarton>,
    pub not_packed: Vec<Unit>,
    pub split: bool,
}

fn units_of(pc: &PackedCarton) -> Vec<Unit> {
    let mut v = Vec::new();
    for p in &pc.placements {
        v.push(Unit {
            sku: p.sku.clone(),
            unit_no: p.unit_no,
        });
    }
    v
}

/// Rules 5, 6 and 7 for one group of units.
pub fn pack_group(cartons: &[Carton], units: &[Unit], items: &[Item]) -> GroupResult {
    let mut packed: Vec<PackedCarton> = Vec::new();
    let mut remaining: Vec<Unit> = units.to_vec();
    let mut split = false;
    let sorted = sorted_cartons(cartons);
    if let Some(largest) = sorted.last() {
        while !remaining.is_empty() {
            if let Some(pc) = choose_single(cartons, &remaining, items) {
                packed.push(pc);
                remaining.clear();
                break;
            }
            // Rule 6: fill the largest carton, then repeat on the rest.
            let r = pack_carton(largest, &remaining, items);
            if r.placed.is_empty() {
                // Nothing fits: stop to avoid an endless loop.
                break;
            }
            split = true;
            packed.push(PackedCarton {
                carton_id: largest.id.clone(),
                placements: r.placed,
                weight: r.weight + largest.tare,
            });
            remaining = r.not_placed;
        }
    }
    // Rule 7: downsize. choose_single tries cartons from the smallest up,
    // so the result is never larger than the current carton.
    let mut out: Vec<PackedCarton> = Vec::new();
    for pc in packed {
        match choose_single(cartons, &units_of(&pc), items) {
            Some(smaller) => out.push(smaller),
            None => out.push(pc),
        }
    }
    GroupResult {
        cartons: out,
        not_packed: remaining,
        split,
    }
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("{} {}", n, word)
    } else {
        format!("{} {}s", n, word)
    }
}

fn too_heavy_for_all(it: &Item, cartons: &[Carton]) -> bool {
    cartons
        .iter()
        .all(|c| u64::from(it.weight) + u64::from(c.tare) > u64::from(c.max_weight))
}

/// Pack one order: all lines whose order id matches.
pub fn pack_order(
    order_id: &str,
    lines: &[OrderLine],
    cartons: &[Carton],
    items: &[Item],
    rules: &[(String, String)],
) -> OrderPlan {
    let mut findings: Vec<Finding> = Vec::new();
    let mut units: Vec<Unit> = Vec::new();
    for line in lines {
        if line.order != order_id {
            continue;
        }
        let it = match find_item(items, &line.sku) {
            Some(i) => &items[i],
            None => {
                findings.push(finding(
                    "CTN012",
                    "error",
                    order_id,
                    format!("line {}: unknown sku {} ({} not packed)", line.line, line.sku, plural(line.qty as usize, "unit")),
                ));
                continue;
            }
        };
        if !cartons.iter().any(|c| fits_dims(it, c)) {
            findings.push(finding(
                "CTN010",
                "error",
                order_id,
                format!(
                    "{} ({} x {} x {} mm) fits no carton in any orientation; {} not packed",
                    it.sku,
                    it.l,
                    it.w,
                    it.h,
                    plural(line.qty as usize, "unit")
                ),
            ));
            continue;
        }
        if too_heavy_for_all(it, cartons) {
            findings.push(finding(
                "CTN011",
                "error",
                order_id,
                format!(
                    "{} ({} g) exceeds the weight limit of every carton; {} not packed",
                    it.sku,
                    it.weight,
                    plural(line.qty as usize, "unit")
                ),
            ));
            continue;
        }
        let start = units.iter().filter(|u| u.sku == line.sku).count() as u32;
        for k in 0..line.qty {
            units.push(Unit {
                sku: line.sku.clone(),
                unit_no: start + k + 1,
            });
        }
    }
    sort_units(&mut units, items);

    // Rule 4: do-not-mix groups.
    let mut classes: Vec<String> = Vec::new();
    for u in &units {
        classes.push(class_of(u, items));
    }
    let groups = mix_groups(&classes, rules);
    let split_mix = groups.len() > 1;
    if split_mix {
        let names: Vec<String> = groups.iter().map(|g| g.join(", ")).collect();
        findings.push(finding(
            "CTN020",
            "info",
            order_id,
            format!("do-not-mix rules split the order into {} groups: {}", groups.len(), names.join(" | ")),
        ));
    }

    let mut packed: Vec<PackedCarton> = Vec::new();
    let mut split_size = false;
    for g in &groups {
        let group_units: Vec<Unit> = units
            .iter()
            .filter(|u| g.contains(&class_of(u, items)))
            .cloned()
            .collect();
        let r = pack_group(cartons, &group_units, items);
        if r.split {
            split_size = true;
        }
        if !r.not_packed.is_empty() {
            let names: Vec<String> = r
                .not_packed
                .iter()
                .map(|u| format!("{}#{}", u.sku, u.unit_no))
                .collect();
            findings.push(finding(
                "CTN013",
                "error",
                order_id,
                format!("{} not packed by the heuristic: {}", plural(names.len(), "unit"), names.join(", ")),
            ));
        }
        packed.extend(r.cartons);
    }
    if split_size {
        findings.push(finding(
            "CTN021",
            "info",
            order_id,
            format!("{} does not fit in one carton; split into {}", order_id, plural(packed.len(), "carton")),
        ));
    }

    // Rule 9: geometry self-check on every carton.
    for (n, pc) in packed.iter().enumerate() {
        let result = match find_carton(cartons, &pc.carton_id) {
            Some(ci) => verify(&cartons[ci], &pc.placements),
            None => Err(format!("unknown carton {}", pc.carton_id)),
        };
        if let Err(e) = result {
            findings.push(finding(
                "CTN099",
                "error",
                order_id,
                format!("carton {} ({}): {}", n + 1, pc.carton_id, e),
            ));
        }
    }

    OrderPlan {
        order: order_id.to_string(),
        cartons: packed,
        findings,
        split_mix,
        split_size,
    }
}

/// Distinct order ids in order of first appearance.
pub fn order_ids(lines: &[OrderLine]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for l in lines {
        if !ids.contains(&l.order) {
            ids.push(l.order.clone());
        }
    }
    ids
}

/// Pack every order in the file.
pub fn pack_all(
    lines: &[OrderLine],
    cartons: &[Carton],
    items: &[Item],
    rules: &[(String, String)],
) -> Vec<OrderPlan> {
    let mut plans = Vec::new();
    for id in order_ids(lines) {
        plans.push(pack_order(&id, lines, cartons, items, rules));
    }
    plans
}

/// The `check` command: items that fit no carton by size (CTN010) or by weight (CTN011).
pub fn check_items(cartons: &[Carton], items: &[Item]) -> Vec<Finding> {
    let mut out = Vec::new();
    for it in items {
        if !cartons.iter().any(|c| fits_dims(it, c)) {
            out.push(finding(
                "CTN010",
                "error",
                "",
                format!("{} ({} x {} x {} mm) fits no carton in any orientation", it.sku, it.l, it.w, it.h),
            ));
        } else if too_heavy_for_all(it, cartons) {
            out.push(finding(
                "CTN011",
                "error",
                "",
                format!("{} ({} g) exceeds the weight limit of every carton", it.sku, it.weight),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carton(id: &str, l: u32, w: u32, h: u32, max_weight: u32) -> Carton {
        Carton {
            id: id.to_string(),
            l,
            w,
            h,
            max_weight,
            tare: 0,
        }
    }

    fn cube(sku: &str, side: u32, weight: u32, class: &str) -> Item {
        Item {
            sku: sku.to_string(),
            l: side,
            w: side,
            h: side,
            weight,
            class: class.to_string(),
            upright: false,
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

    #[test]
    fn select_smallest_carton_chosen() {
        let cartons = vec![carton("BIG", 300, 300, 300, 10_000), carton("SMALL", 100, 100, 100, 10_000)];
        let items = vec![cube("K", 50, 10, "NONE")];
        let pc = choose_single(&cartons, &units("K", 1), &items).unwrap();
        assert_eq!(pc.carton_id, "SMALL");
    }

    #[test]
    fn select_volume_precheck_skips() {
        let small = carton("SMALL", 100, 100, 100, 10_000);
        // 9 cubes of 50 mm hold 1,125,000 mm3, more than 1,000,000 mm3.
        assert!(!passes_precheck(&small, 9 * 125_000, 0));
        assert!(passes_precheck(&small, 8 * 125_000, 0));
        let cartons = vec![small, carton("BIG", 300, 300, 300, 10_000)];
        let items = vec![cube("K", 50, 10, "NONE")];
        let pc = choose_single(&cartons, &units("K", 9), &items).unwrap();
        assert_eq!(pc.carton_id, "BIG");
    }

    #[test]
    fn select_split_into_two() {
        let cartons = vec![carton("ONLY", 100, 100, 100, 10_000)];
        let items = vec![cube("K", 50, 10, "NONE")];
        let r = pack_group(&cartons, &units("K", 9), &items);
        assert!(r.split);
        assert_eq!(r.cartons.len(), 2);
        assert_eq!(r.cartons[0].placements.len(), 8);
        assert_eq!(r.cartons[1].placements.len(), 1);
        assert!(r.not_packed.is_empty());
    }

    #[test]
    fn select_downsize_to_smaller_carton() {
        // Weight forces a split. The largest carton gets one unit, then downsize moves it to M.
        let cartons = vec![carton("L", 300, 300, 300, 1000), carton("M", 100, 100, 100, 1000)];
        let items = vec![cube("H", 50, 600, "NONE")];
        let r = pack_group(&cartons, &units("H", 2), &items);
        assert!(r.split);
        assert_eq!(r.cartons.len(), 2);
        assert_eq!(r.cartons[0].carton_id, "M");
        assert_eq!(r.cartons[1].carton_id, "M");
    }

    #[test]
    fn select_split_loop_stops() {
        let cartons = vec![carton("ONLY", 100, 100, 100, 10_000)];
        let items = vec![Item {
            sku: "LONG".to_string(),
            l: 200,
            w: 10,
            h: 10,
            weight: 10,
            class: "NONE".to_string(),
            upright: false,
        }];
        let r = pack_group(&cartons, &units("LONG", 1), &items);
        assert!(r.cartons.is_empty());
        assert_eq!(r.not_packed.len(), 1);
        assert!(!r.split);
    }

    #[test]
    fn select_pack_order_findings() {
        let cartons = vec![carton("ONLY", 100, 100, 100, 10_000)];
        let items = vec![cube("A", 50, 10, "FOOD"), cube("B", 50, 10, "AEROSOL")];
        let rules = vec![("AEROSOL".to_string(), "FOOD".to_string())];
        let lines = vec![
            OrderLine { order: "O1".to_string(), sku: "A".to_string(), qty: 1, line: 2 },
            OrderLine { order: "O1".to_string(), sku: "B".to_string(), qty: 1, line: 3 },
            OrderLine { order: "O1".to_string(), sku: "ZZ".to_string(), qty: 1, line: 4 },
        ];
        let plan = pack_order("O1", &lines, &cartons, &items, &rules);
        assert_eq!(plan.cartons.len(), 2);
        assert!(plan.split_mix);
        let ids: Vec<&str> = plan.findings.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["CTN012", "CTN020"]);
    }
}
