//! Text, CSV, and JSON output. The JSON writer is by hand, with keys in a fixed order.

use crate::model::{fill_tenths, Carton, Finding, OrderPlan, PackedCarton};
use crate::select::sorted_cartons;

/// Totals over all orders.
pub struct Summary {
    pub orders: usize,
    pub units: u64,
    pub cartons: usize,
    pub avg_fill_tenths: u64,
    pub total_weight_g: u64,
    pub by_type: Vec<(String, usize)>,
    pub errors: usize,
    pub warnings: usize,
    pub infos: usize,
}

/// Grams to kilograms with two decimals, rounded half up (1400 -> "1.40").
pub fn fmt_kg(grams: u64) -> String {
    let centi = (grams + 5) / 10;
    format!("{}.{:02}", centi / 100, centi % 100)
}

/// Tenths of a percent to text with one decimal (612 -> "61.2").
pub fn fmt_tenths(t: u64) -> String {
    format!("{}.{}", t / 10, t % 10)
}

/// Signed tenths to text with a sign (-31 -> "-3.1").
pub fn fmt_signed_tenths(t: i64) -> String {
    let sign = if t < 0 { "-" } else { "+" };
    let a = t.unsigned_abs();
    format!("{}{}.{}", sign, a / 10, a % 10)
}

fn count_units(word: &str, n: usize) -> String {
    if n == 1 {
        format!("{} {}", n, word)
    } else {
        format!("{} {}s", n, word)
    }
}

/// All findings of all orders, in order.
pub fn all_findings(plans: &[OrderPlan]) -> Vec<Finding> {
    let mut v = Vec::new();
    for p in plans {
        for f in &p.findings {
            v.push(f.clone());
        }
    }
    v
}

/// Number of error findings.
pub fn error_count(plans: &[OrderPlan]) -> usize {
    all_findings(plans)
        .iter()
        .filter(|f| f.severity == "error")
        .count()
}

/// Compute the summary. Average fill is the mean of the per-carton fill rates.
pub fn summarize(plans: &[OrderPlan], cartons: &[Carton]) -> Summary {
    let mut units: u64 = 0;
    let mut n_cartons: usize = 0;
    let mut fill_sum: u64 = 0;
    let mut weight: u64 = 0;
    let mut by_type: Vec<(String, usize)> = Vec::new();
    for c in sorted_cartons(cartons) {
        by_type.push((c.id.clone(), 0));
    }
    for p in plans {
        for pc in &p.cartons {
            n_cartons += 1;
            units += pc.placements.len() as u64;
            fill_sum += fill_tenths(pc, cartons);
            weight += u64::from(pc.weight);
            for entry in by_type.iter_mut() {
                if entry.0 == pc.carton_id {
                    entry.1 += 1;
                }
            }
        }
    }
    let avg = if n_cartons == 0 {
        0
    } else {
        let n = n_cartons as u64;
        (fill_sum + n / 2) / n
    };
    let findings = all_findings(plans);
    let count = |sev: &str| findings.iter().filter(|f| f.severity == sev).count();
    Summary {
        orders: plans.len(),
        units,
        cartons: n_cartons,
        avg_fill_tenths: avg,
        total_weight_g: weight,
        by_type,
        errors: count("error"),
        warnings: count("warning"),
        infos: count("info"),
    }
}

fn carton_tag(pc: &PackedCarton, cartons: &[Carton]) -> String {
    format!(
        "[{} {} {} kg fill {}%]",
        pc.carton_id,
        count_units("unit", pc.placements.len()),
        fmt_kg(u64::from(pc.weight)),
        fmt_tenths(fill_tenths(pc, cartons))
    )
}

/// One text line per order: order id, carton count, one bracketed tag per carton
/// (id, units, gross kg, fill %), and the split reason when the order split.
pub fn order_line(plan: &OrderPlan, cartons: &[Carton]) -> String {
    let mut s = format!("{}  {}", plan.order, count_units("carton", plan.cartons.len()));
    let tags: Vec<String> = plan.cartons.iter().map(|pc| carton_tag(pc, cartons)).collect();
    if !tags.is_empty() {
        s.push_str("  ");
        s.push_str(&tags.join(" "));
    }
    let reason = match (plan.split_mix, plan.split_size) {
        (true, true) => "do-not-mix, size",
        (true, false) => "do-not-mix",
        (false, true) => "size",
        (false, false) => "",
    };
    if !reason.is_empty() {
        s.push_str("  split: ");
        s.push_str(reason);
    }
    s
}

/// "CTN020 info   ORD-1003  text"
pub fn finding_line(f: &Finding) -> String {
    if f.order.is_empty() {
        format!("{} {:<5}  {}", f.id, f.severity, f.text)
    } else {
        format!("{} {:<5}  {}  {}", f.id, f.severity, f.order, f.text)
    }
}

/// "by type: CTN-XS 5, CTN-S 2, ..."
fn by_type_text(s: &Summary) -> String {
    let parts: Vec<String> = s.by_type.iter().map(|(id, n)| format!("{} {}", id, n)).collect();
    parts.join(", ")
}

/// The summary line and the findings count line.
pub fn summary_lines(s: &Summary) -> String {
    format!(
        "orders {}  units {}  cartons {}  avg fill {}%  by type: {}\nfindings: {} error, {} warning, {} info\n",
        s.orders,
        s.units,
        s.cartons,
        fmt_tenths(s.avg_fill_tenths),
        by_type_text(s),
        s.errors,
        s.warnings,
        s.infos
    )
}

/// Full text report: order lines, findings, summary.
pub fn text_report(plans: &[OrderPlan], cartons: &[Carton]) -> String {
    let mut out = String::new();
    for p in plans {
        out.push_str(&order_line(p, cartons));
        out.push('\n');
    }
    let findings = all_findings(plans);
    if !findings.is_empty() {
        out.push('\n');
        for f in &findings {
            out.push_str(&finding_line(f));
            out.push('\n');
        }
    }
    out.push('\n');
    out.push_str(&summary_lines(&summarize(plans, cartons)));
    out
}

/// One CSV row per placement.
pub fn csv_report(plans: &[OrderPlan]) -> String {
    let mut out = String::from("order,carton_no,carton_id,sku,unit_no,x,y,z,dx,dy,dz\n");
    for p in plans {
        for (n, pc) in p.cartons.iter().enumerate() {
            for pl in &pc.placements {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{},{},{}\n",
                    p.order,
                    n + 1,
                    pc.carton_id,
                    pl.sku,
                    pl.unit_no,
                    pl.x,
                    pl.y,
                    pl.z,
                    pl.dx,
                    pl.dy,
                    pl.dz
                ));
            }
        }
    }
    out
}

/// Quote and escape a JSON string.
pub fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_finding(f: &Finding) -> String {
    format!(
        "{{\"id\":{},\"severity\":{},\"order\":{},\"text\":{}}}",
        json_str(&f.id),
        json_str(&f.severity),
        json_str(&f.order),
        json_str(&f.text)
    )
}

fn json_carton(pc: &PackedCarton, cartons: &[Carton]) -> String {
    let places: Vec<String> = pc
        .placements
        .iter()
        .map(|p| {
            format!(
                "{{\"sku\":{},\"unit_no\":{},\"x\":{},\"y\":{},\"z\":{},\"dx\":{},\"dy\":{},\"dz\":{}}}",
                json_str(&p.sku),
                p.unit_no,
                p.x,
                p.y,
                p.z,
                p.dx,
                p.dy,
                p.dz
            )
        })
        .collect();
    format!(
        "{{\"carton_id\":{},\"units\":{},\"weight_g\":{},\"fill_pct\":{},\"placements\":[{}]}}",
        json_str(&pc.carton_id),
        pc.placements.len(),
        pc.weight,
        fmt_tenths(fill_tenths(pc, cartons)),
        places.join(",")
    )
}

/// Full JSON report on one line.
pub fn json_report(plans: &[OrderPlan], cartons: &[Carton]) -> String {
    let orders: Vec<String> = plans
        .iter()
        .map(|p| {
            let cs: Vec<String> = p.cartons.iter().map(|pc| json_carton(pc, cartons)).collect();
            let fs: Vec<String> = p.findings.iter().map(json_finding).collect();
            format!(
                "{{\"order\":{},\"cartons\":[{}],\"findings\":[{}]}}",
                json_str(&p.order),
                cs.join(","),
                fs.join(",")
            )
        })
        .collect();
    let s = summarize(plans, cartons);
    let types: Vec<String> = s
        .by_type
        .iter()
        .map(|(id, n)| format!("{}:{}", json_str(id), n))
        .collect();
    format!(
        "{{\"orders\":[{}],\"summary\":{{\"orders\":{},\"units\":{},\"cartons\":{},\"avg_fill_pct\":{},\"total_weight_g\":{},\"by_type\":{{{}}},\"errors\":{},\"warnings\":{},\"infos\":{}}}}}\n",
        orders.join(","),
        s.orders,
        s.units,
        s.cartons,
        fmt_tenths(s.avg_fill_tenths),
        s.total_weight_g,
        types.join(","),
        s.errors,
        s.warnings,
        s.infos
    )
}

/// The `compare` report for two carton sets on the same orders.
pub fn compare_text(name_a: &str, a: &Summary, name_b: &str, b: &Summary) -> String {
    let mut out = String::new();
    for (label, name, s) in [("A", name_a, a), ("B", name_b, b)] {
        out.push_str(&format!(
            "set {}  {}\n  cartons {}  units {}  avg fill {}%  total {} kg  errors {}\n  by type: {}\n",
            label,
            name,
            s.cartons,
            s.units,
            fmt_tenths(s.avg_fill_tenths),
            fmt_kg(s.total_weight_g),
            s.errors,
            by_type_text(s)
        ));
    }
    let dc = b.cartons as i64 - a.cartons as i64;
    let df = b.avg_fill_tenths as i64 - a.avg_fill_tenths as i64;
    let sign = if dc < 0 { "" } else { "+" };
    out.push_str(&format!(
        "change B - A: cartons {}{}  avg fill {} points\n",
        sign,
        dc,
        fmt_signed_tenths(df)
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_number_formats() {
        assert_eq!(fmt_kg(1400), "1.40");
        assert_eq!(fmt_kg(430), "0.43");
        assert_eq!(fmt_kg(19_150), "19.15");
        assert_eq!(fmt_tenths(612), "61.2");
        assert_eq!(fmt_signed_tenths(-31), "-3.1");
        assert_eq!(json_str("a\"b"), "\"a\\\"b\"");
    }

    #[test]
    fn report_order_line_format() {
        let cartons = vec![Carton {
            id: "CTN-XS".to_string(),
            l: 100,
            w: 100,
            h: 100,
            max_weight: 1000,
            tare: 50,
        }];
        let pc = PackedCarton {
            carton_id: "CTN-XS".to_string(),
            placements: vec![crate::model::Placement {
                sku: "A".to_string(),
                unit_no: 1,
                x: 0,
                y: 0,
                z: 0,
                dx: 50,
                dy: 50,
                dz: 50,
            }],
            weight: 400,
        };
        let plan = OrderPlan {
            order: "ORD-1".to_string(),
            cartons: vec![pc.clone(), pc],
            findings: Vec::new(),
            split_mix: true,
            split_size: false,
        };
        assert_eq!(
            order_line(&plan, &cartons),
            "ORD-1  2 cartons  [CTN-XS 1 unit 0.40 kg fill 12.5%] [CTN-XS 1 unit 0.40 kg fill 12.5%]  split: do-not-mix"
        );
    }
}
