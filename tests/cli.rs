//! End-to-end tests of the cartonize binary on the synthetic samples.

use std::process::{Command, Output};

fn sample(name: &str) -> String {
    format!("{}/samples/{}", env!("CARGO_MANIFEST_DIR"), name)
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cartonize"))
        .args(args)
        .output()
        .expect("run cartonize")
}

fn pack_samples(format: &str) -> Output {
    let cartons = sample("cartons.csv");
    let items = sample("items.csv");
    let orders = sample("orders.csv");
    let rules = sample("rules.csv");
    run(&[
        "pack", "--cartons", &cartons, "--items", &items, "--orders", &orders, "--rules", &rules,
        "--format", format,
    ])
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n")
}

/// Carton ids in an order line, for example "[CTN-S 3 units ...]" gives "CTN-S".
fn carton_ids(line: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for part in line.split('[').skip(1) {
        let id: String = part.chars().take_while(|c| *c != ' ').collect();
        ids.push(id);
    }
    ids
}

#[test]
fn cli_demo_exits_0() {
    let o = run(&["demo"]);
    assert_eq!(o.status.code(), Some(0));
    let text = stdout(&o);
    assert!(text.contains("orders 10  units "), "{}", text);
    assert!(text.contains("findings: 2 error, 0 warning, 2 info"), "{}", text);
    assert!(!text.contains("CTN099"), "{}", text);
}

#[test]
fn cli_pack_samples_exits_1() {
    let o = pack_samples("text");
    assert_eq!(o.status.code(), Some(1));
    let text = stdout(&o);
    assert!(text.contains("CTN010 error  ORD-1009"), "{}", text);
    assert!(text.contains("CTN012 error  ORD-1010"), "{}", text);
    assert!(text.contains("CTN020 info   ORD-1003"), "{}", text);
    assert!(text.contains("CTN021 info   ORD-1006"), "{}", text);
    assert!(!text.contains("CTN099"), "{}", text);
}

#[test]
fn cli_expected_carton_per_order() {
    // The same table is in README.md.
    let expected: Vec<(&str, Vec<&str>)> = vec![
        ("ORD-1001", vec!["CTN-XS"]),
        ("ORD-1002", vec!["CTN-M"]),
        ("ORD-1003", vec!["CTN-S", "CTN-XS"]),
        ("ORD-1004", vec!["CTN-S"]),
        ("ORD-1005", vec!["CTN-XS"]),
        ("ORD-1006", vec!["CTN-XL", "CTN-L"]),
        ("ORD-1007", vec!["CTN-M"]),
        ("ORD-1008", vec!["CTN-L"]),
        ("ORD-1009", vec!["CTN-XS"]),
        ("ORD-1010", vec!["CTN-XS"]),
    ];
    let text = stdout(&pack_samples("text"));
    for (order, cartons) in expected {
        let prefix = format!("{}  ", order);
        let line = text
            .lines()
            .find(|l| l.starts_with(&prefix))
            .unwrap_or_else(|| panic!("no line for {}\n{}", order, text));
        let want: Vec<String> = cartons.iter().map(|s| s.to_string()).collect();
        assert_eq!(carton_ids(line), want, "{}", line);
    }
    assert!(text.contains("ORD-1003  2 cartons"), "{}", text);
    assert!(text.contains("split: do-not-mix"), "{}", text);
    assert!(text.contains("split: size"), "{}", text);
}

#[test]
fn cli_csv_header_and_row_count() {
    let csv = stdout(&pack_samples("csv"));
    let mut lines = csv.lines();
    assert_eq!(lines.next(), Some("order,carton_no,carton_id,sku,unit_no,x,y,z,dx,dy,dz"));
    let rows: Vec<&str> = lines.collect();
    for r in &rows {
        assert_eq!(r.split(',').count(), 11, "{}", r);
    }
    // The text summary gives the number of units placed.
    let text = stdout(&pack_samples("text"));
    let summary = text.lines().find(|l| l.starts_with("orders ")).expect("summary line");
    let words: Vec<&str> = summary.split_whitespace().collect();
    let units: usize = words[3].parse().expect("units number");
    assert_eq!(rows.len(), units);
    assert!(units > 0);
}

#[test]
fn cli_check_lists_demo_sku_12() {
    let cartons = sample("cartons.csv");
    let items = sample("items.csv");
    let o = run(&["check", "--cartons", &cartons, "--items", &items]);
    assert_eq!(o.status.code(), Some(1));
    let text = stdout(&o);
    assert!(text.contains("CTN010"), "{}", text);
    assert!(text.contains("DEMO-SKU-12"), "{}", text);
    assert!(!text.contains("DEMO-SKU-11"), "{}", text);
}

#[test]
fn cli_bad_file_exits_2() {
    let items = sample("items.csv");
    let orders = sample("orders.csv");
    let missing = sample("no-such-file.csv");
    let o = run(&["pack", "--cartons", &missing, "--items", &items, "--orders", &orders]);
    assert_eq!(o.status.code(), Some(2));

    let bad = std::env::temp_dir().join("cartonize-test-bad-cartons.csv");
    std::fs::write(&bad, "carton_id,inner_l_mm\nCTN-1,abc\n").expect("write temp file");
    let bad_path = bad.to_string_lossy().to_string();
    let o2 = run(&["pack", "--cartons", &bad_path, "--items", &items, "--orders", &orders]);
    let _ = std::fs::remove_file(&bad);
    assert_eq!(o2.status.code(), Some(2));
    let err = String::from_utf8_lossy(&o2.stderr).to_string();
    assert!(err.contains("CTN090"), "{}", err);
}
