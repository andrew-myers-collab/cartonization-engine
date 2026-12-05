//! Data model and input file loaders. Geometry is integer millimetres, weight is grams.

use crate::csv::{parse, Row, Table};

/// Largest accepted dimension (100 m). This keeps all volume sums inside u64.
pub const MAX_DIM_MM: u32 = 100_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Carton {
    pub id: String,
    pub l: u32,
    pub w: u32,
    pub h: u32,
    pub max_weight: u32,
    pub tare: u32,
}

impl Carton {
    /// Inner volume in cubic millimetres.
    pub fn volume(&self) -> u64 {
        u64::from(self.l) * u64::from(self.w) * u64::from(self.h)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub sku: String,
    pub l: u32,
    pub w: u32,
    pub h: u32,
    pub weight: u32,
    pub class: String,
    pub upright: bool,
}

impl Item {
    /// Item volume in cubic millimetres.
    pub fn volume(&self) -> u64 {
        u64::from(self.l) * u64::from(self.w) * u64::from(self.h)
    }

    /// Longest side in millimetres.
    pub fn longest(&self) -> u32 {
        self.l.max(self.w).max(self.h)
    }
}

/// One physical unit of an order line.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub sku: String,
    pub unit_no: u32,
}

/// One unit placed in a carton: corner (x, y, z) and extents (dx, dy, dz).
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub sku: String,
    pub unit_no: u32,
    pub x: u32,
    pub y: u32,
    pub z: u32,
    pub dx: u32,
    pub dy: u32,
    pub dz: u32,
}

/// A packed carton. `weight` is the gross weight: contents plus tare.
#[derive(Clone, Debug, PartialEq)]
pub struct PackedCarton {
    pub carton_id: String,
    pub placements: Vec<Placement>,
    pub weight: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub id: String,
    pub severity: String,
    pub order: String,
    pub text: String,
}

/// One line of orders.csv.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderLine {
    pub order: String,
    pub sku: String,
    pub qty: u32,
    pub line: usize,
}

/// The result for one order.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderPlan {
    pub order: String,
    pub cartons: Vec<PackedCarton>,
    pub findings: Vec<Finding>,
    pub split_mix: bool,
    pub split_size: bool,
}

/// Make a finding.
pub fn finding(id: &str, severity: &str, order: &str, text: String) -> Finding {
    Finding {
        id: id.to_string(),
        severity: severity.to_string(),
        order: order.to_string(),
        text,
    }
}

/// Return the index of a carton by id.
pub fn find_carton(cartons: &[Carton], id: &str) -> Option<usize> {
    for (i, c) in cartons.iter().enumerate() {
        if c.id.as_str() == id {
            return Some(i);
        }
    }
    None
}

/// Return the index of an item by sku.
pub fn find_item(items: &[Item], sku: &str) -> Option<usize> {
    for (i, it) in items.iter().enumerate() {
        if it.sku.as_str() == sku {
            return Some(i);
        }
    }
    None
}

/// Fill rate in tenths of a percent (500 = 50.0%), rounded half up.
pub fn fill_tenths(pc: &PackedCarton, cartons: &[Carton]) -> u64 {
    let inner = match find_carton(cartons, &pc.carton_id) {
        Some(i) => cartons[i].volume(),
        None => 0,
    };
    if inner == 0 {
        return 0;
    }
    let mut used: u64 = 0;
    for p in &pc.placements {
        used += u64::from(p.dx) * u64::from(p.dy) * u64::from(p.dz);
    }
    (used * 1000 + inner / 2) / inner
}

fn at(t: &Table, row: &Row, text: &str) -> String {
    format!("{}:{}: {}", t.file, row.line, text)
}

fn dimension(t: &Table, row: &Row, idx: usize, name: &str) -> Result<u32, String> {
    let v = &row.fields[idx];
    match v.parse::<u32>() {
        Ok(n) if n > 0 && n <= MAX_DIM_MM => Ok(n),
        _ => Err(at(
            t,
            row,
            &format!(
                "{} must be an integer from 1 to {}, found '{}'",
                name, MAX_DIM_MM, v
            ),
        )),
    }
}

fn whole(t: &Table, row: &Row, idx: usize, name: &str) -> Result<u32, String> {
    let v = &row.fields[idx];
    match v.parse::<u32>() {
        Ok(n) => Ok(n),
        Err(_) => Err(at(
            t,
            row,
            &format!("{} must be a whole number, found '{}'", name, v),
        )),
    }
}

fn not_blank(t: &Table, row: &Row, idx: usize, name: &str) -> Result<String, String> {
    let v = row.fields[idx].clone();
    if v.is_empty() {
        return Err(at(t, row, &format!("{} is blank", name)));
    }
    Ok(v)
}

/// Load cartons.csv.
pub fn load_cartons(text: &str, file: &str) -> Result<Vec<Carton>, String> {
    let t = parse(text, file)?;
    let ci = t.col("carton_id")?;
    let li = t.col("inner_l_mm")?;
    let wi = t.col("inner_w_mm")?;
    let hi = t.col("inner_h_mm")?;
    let mi = t.col("max_weight_g")?;
    let ti = t.col("tare_g")?;
    let mut out: Vec<Carton> = Vec::new();
    for row in &t.rows {
        let id = not_blank(&t, row, ci, "carton_id")?;
        if find_carton(&out, &id).is_some() {
            return Err(at(&t, row, &format!("duplicate carton '{}'", id)));
        }
        let l = dimension(&t, row, li, "inner_l_mm")?;
        let w = dimension(&t, row, wi, "inner_w_mm")?;
        let h = dimension(&t, row, hi, "inner_h_mm")?;
        let max_weight = whole(&t, row, mi, "max_weight_g")?;
        let tare = whole(&t, row, ti, "tare_g")?;
        if tare >= max_weight {
            return Err(at(&t, row, "tare_g must be less than max_weight_g"));
        }
        out.push(Carton {
            id,
            l,
            w,
            h,
            max_weight,
            tare,
        });
    }
    if out.is_empty() {
        return Err(format!("{}:{}: no cartons", t.file, t.header_line));
    }
    Ok(out)
}

/// Load items.csv. A blank mix_class becomes NONE.
pub fn load_items(text: &str, file: &str) -> Result<Vec<Item>, String> {
    let t = parse(text, file)?;
    let si = t.col("sku")?;
    let li = t.col("l_mm")?;
    let wi = t.col("w_mm")?;
    let hi = t.col("h_mm")?;
    let gi = t.col("weight_g")?;
    let ci = t.col("mix_class")?;
    let ui = t.col("upright")?;
    let mut out: Vec<Item> = Vec::new();
    for row in &t.rows {
        let sku = not_blank(&t, row, si, "sku")?;
        if find_item(&out, &sku).is_some() {
            return Err(at(&t, row, &format!("duplicate sku '{}'", sku)));
        }
        let l = dimension(&t, row, li, "l_mm")?;
        let w = dimension(&t, row, wi, "w_mm")?;
        let h = dimension(&t, row, hi, "h_mm")?;
        let weight = whole(&t, row, gi, "weight_g")?;
        let mut class = row.fields[ci].clone();
        if class.is_empty() {
            class = "NONE".to_string();
        }
        let upright = match row.fields[ui].as_str() {
            "Y" => true,
            "N" => false,
            other => {
                return Err(at(
                    &t,
                    row,
                    &format!("upright must be Y or N, found '{}'", other),
                ))
            }
        };
        out.push(Item {
            sku,
            l,
            w,
            h,
            weight,
            class,
            upright,
        });
    }
    Ok(out)
}

/// Load orders.csv. An unknown sku is not an input error; packing reports it as CTN012.
pub fn load_orders(text: &str, file: &str) -> Result<Vec<OrderLine>, String> {
    let t = parse(text, file)?;
    let oi = t.col("order_id")?;
    let si = t.col("sku")?;
    let qi = t.col("qty")?;
    let mut out: Vec<OrderLine> = Vec::new();
    for row in &t.rows {
        let order = not_blank(&t, row, oi, "order_id")?;
        let sku = not_blank(&t, row, si, "sku")?;
        let v = &row.fields[qi];
        let qty = match v.parse::<u32>() {
            Ok(n) if (1..=999).contains(&n) => n,
            _ => {
                return Err(at(
                    &t,
                    row,
                    &format!("qty must be an integer from 1 to 999, found '{}'", v),
                ))
            }
        };
        out.push(OrderLine {
            order,
            sku,
            qty,
            line: row.line,
        });
    }
    Ok(out)
}

/// Load rules.csv. Each class must be the mix_class of at least one item.
pub fn load_rules(text: &str, file: &str, items: &[Item]) -> Result<Vec<(String, String)>, String> {
    let t = parse(text, file)?;
    let ai = t.col("class_a")?;
    let bi = t.col("class_b")?;
    let mut out: Vec<(String, String)> = Vec::new();
    for row in &t.rows {
        let a = not_blank(&t, row, ai, "class_a")?;
        let b = not_blank(&t, row, bi, "class_b")?;
        for c in [&a, &b] {
            if !items.iter().any(|it| it.class == *c) {
                return Err(at(&t, row, &format!("rule names unknown class '{}'", c)));
            }
        }
        if a == b {
            return Err(at(&t, row, "a class cannot exclude itself"));
        }
        out.push((a, b));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEMS_HEAD: &str = "sku,l_mm,w_mm,h_mm,weight_g,mix_class,upright\n";

    #[test]
    fn model_bad_upright_rejected() {
        let text = format!("{}A,10,10,10,5,,X\n", ITEMS_HEAD);
        let e = load_items(&text, "items.csv").unwrap_err();
        assert!(e.starts_with("items.csv:2:"), "{}", e);
    }

    #[test]
    fn model_duplicate_sku_rejected() {
        let text = format!("{}A,10,10,10,5,,N\nA,10,10,10,5,,N\n", ITEMS_HEAD);
        let e = load_items(&text, "items.csv").unwrap_err();
        assert!(e.contains("duplicate sku"), "{}", e);
    }

    #[test]
    fn model_zero_dimension_and_blank_class() {
        let bad = format!("{}A,0,10,10,5,,N\n", ITEMS_HEAD);
        assert!(load_items(&bad, "items.csv").is_err());
        let good = format!("{}A,10,10,10,5,,N\n", ITEMS_HEAD);
        let items = load_items(&good, "items.csv").unwrap();
        assert_eq!(items[0].class, "NONE");
    }

    #[test]
    fn model_rule_unknown_class_rejected() {
        let text = format!("{}A,10,10,10,5,FOOD,N\n", ITEMS_HEAD);
        let items = load_items(&text, "items.csv").unwrap();
        let e = load_rules("class_a,class_b\nFOOD,GAS\n", "rules.csv", &items).unwrap_err();
        assert!(e.starts_with("rules.csv:2:"), "{}", e);
    }

    #[test]
    fn model_qty_out_of_range_and_missing_column() {
        let e = load_orders("order_id,sku,qty\nO1,A,1000\n", "orders.csv").unwrap_err();
        assert!(e.starts_with("orders.csv:2:"), "{}", e);
        let e2 = load_orders("order_id,sku\nO1,A\n", "orders.csv").unwrap_err();
        assert!(e2.contains("missing column 'qty'"), "{}", e2);
    }
}
