//! cartonize: command line front end. Arguments are parsed by hand.

use std::fs;
use std::process;

use cartonization::model::{self, Carton, Item, OrderLine};
use cartonization::report;
use cartonization::select;

const DEMO_CARTONS: &str = include_str!("../samples/cartons.csv");
const DEMO_ITEMS: &str = include_str!("../samples/items.csv");
const DEMO_ORDERS: &str = include_str!("../samples/orders.csv");
const DEMO_RULES: &str = include_str!("../samples/rules.csv");

const USAGE: &str = "usage:
  cartonize pack --cartons F --items F --orders F [--rules F] [--format text|csv|json] [--order ID]
  cartonize compare --cartons A --cartons-b B --items F --orders F [--rules F]
  cartonize check --cartons F --items F
  cartonize demo";

/// Command line options. Every value is optional here; each command checks what it needs.
struct Opts {
    cartons: Option<String>,
    cartons_b: Option<String>,
    items: Option<String>,
    orders: Option<String>,
    rules: Option<String>,
    format: String,
    order: Option<String>,
}

/// Loaded input files.
struct Inputs {
    cartons: Vec<Carton>,
    items: Vec<Item>,
    lines: Vec<OrderLine>,
    rules: Vec<(String, String)>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    process::exit(run(&args));
}

fn parse_opts(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        cartons: None,
        cartons_b: None,
        items: None,
        orders: None,
        rules: None,
        format: "text".to_string(),
        order: None,
    };
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        if i + 1 >= args.len() {
            return Err(format!("option {} needs a value", flag));
        }
        let value = args[i + 1].clone();
        match flag {
            "--cartons" => o.cartons = Some(value),
            "--cartons-b" => o.cartons_b = Some(value),
            "--items" => o.items = Some(value),
            "--orders" => o.orders = Some(value),
            "--rules" => o.rules = Some(value),
            "--format" => o.format = value,
            "--order" => o.order = Some(value),
            _ => return Err(format!("unknown option {}", flag)),
        }
        i += 2;
    }
    Ok(o)
}

fn need(value: &Option<String>, flag: &str) -> Result<String, String> {
    match value {
        Some(v) => Ok(v.clone()),
        None => Err(format!("missing required option {}", flag)),
    }
}

fn read_file(path: &str) -> Result<String, String> {
    match fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(e) => Err(format!("{}:0: cannot read file: {}", path, e)),
    }
}

/// Parse the four inputs from text. `rules` is None when no rules file is given.
fn build_inputs(
    cartons: (&str, &str),
    items: (&str, &str),
    orders: (&str, &str),
    rules: Option<(&str, &str)>,
) -> Result<Inputs, String> {
    let c = model::load_cartons(cartons.0, cartons.1)?;
    let it = model::load_items(items.0, items.1)?;
    let lines = model::load_orders(orders.0, orders.1)?;
    let r = match rules {
        Some((text, name)) => model::load_rules(text, name, &it)?,
        None => Vec::new(),
    };
    Ok(Inputs {
        cartons: c,
        items: it,
        lines,
        rules: r,
    })
}

/// Read and parse the input files named on the command line.
fn load_inputs(cartons_path: &str, o: &Opts) -> Result<Inputs, String> {
    let items_path = need(&o.items, "--items")?;
    let orders_path = need(&o.orders, "--orders")?;
    let ct = read_file(cartons_path)?;
    let it = read_file(&items_path)?;
    let ot = read_file(&orders_path)?;
    let rules_text = match &o.rules {
        Some(p) => Some((read_file(p)?, p.clone())),
        None => None,
    };
    let rules_ref = match &rules_text {
        Some((text, name)) => Some((text.as_str(), name.as_str())),
        None => None,
    };
    build_inputs(
        (ct.as_str(), cartons_path),
        (it.as_str(), items_path.as_str()),
        (ot.as_str(), orders_path.as_str()),
        rules_ref,
    )
}

fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("{}", USAGE);
        return 2;
    }
    let cmd = args[0].as_str();
    if cmd == "help" || cmd == "--help" || cmd == "-h" {
        println!("{}", USAGE);
        return 0;
    }
    let opts = match parse_opts(&args[1..]) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {}\n{}", e, USAGE);
            return 2;
        }
    };
    let result = match cmd {
        "pack" => cmd_pack(&opts),
        "compare" => cmd_compare(&opts),
        "check" => cmd_check(&opts),
        "demo" => cmd_demo(),
        _ => Err(format!("unknown command '{}'\n{}", cmd, USAGE)),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("CTN090 {}", e);
            2
        }
    }
}

fn cmd_pack(o: &Opts) -> Result<i32, String> {
    if o.format != "text" && o.format != "csv" && o.format != "json" {
        return Err(format!("--format must be text, csv, or json, found '{}'", o.format));
    }
    let cartons_path = need(&o.cartons, "--cartons")?;
    let inp = load_inputs(&cartons_path, o)?;
    let mut lines = inp.lines.clone();
    if let Some(id) = &o.order {
        lines.retain(|l| &l.order == id);
        if lines.is_empty() {
            return Err(format!("unknown order '{}'", id));
        }
    }
    let plans = select::pack_all(&lines, &inp.cartons, &inp.items, &inp.rules);
    let out = if o.format == "csv" {
        report::csv_report(&plans)
    } else if o.format == "json" {
        report::json_report(&plans, &inp.cartons)
    } else {
        report::text_report(&plans, &inp.cartons)
    };
    print!("{}", out);
    if report::error_count(&plans) > 0 {
        Ok(1)
    } else {
        Ok(0)
    }
}

fn cmd_compare(o: &Opts) -> Result<i32, String> {
    let a_path = need(&o.cartons, "--cartons")?;
    let b_path = need(&o.cartons_b, "--cartons-b")?;
    let a = load_inputs(&a_path, o)?;
    let b = load_inputs(&b_path, o)?;
    let plans_a = select::pack_all(&a.lines, &a.cartons, &a.items, &a.rules);
    let plans_b = select::pack_all(&b.lines, &b.cartons, &b.items, &b.rules);
    let sa = report::summarize(&plans_a, &a.cartons);
    let sb = report::summarize(&plans_b, &b.cartons);
    print!("{}", report::compare_text(&a_path, &sa, &b_path, &sb));
    Ok(0)
}

fn cmd_check(o: &Opts) -> Result<i32, String> {
    let cartons_path = need(&o.cartons, "--cartons")?;
    let items_path = need(&o.items, "--items")?;
    let cartons = model::load_cartons(&read_file(&cartons_path)?, &cartons_path)?;
    let items = model::load_items(&read_file(&items_path)?, &items_path)?;
    let findings = select::check_items(&cartons, &items);
    for f in &findings {
        println!("{}", report::finding_line(f));
    }
    println!("{} of {} items fit no carton", findings.len(), items.len());
    if findings.is_empty() {
        Ok(0)
    } else {
        Ok(1)
    }
}

fn cmd_demo() -> Result<i32, String> {
    let inp = build_inputs(
        (DEMO_CARTONS, "samples/cartons.csv"),
        (DEMO_ITEMS, "samples/items.csv"),
        (DEMO_ORDERS, "samples/orders.csv"),
        Some((DEMO_RULES, "samples/rules.csv")),
    )?;
    let plans = select::pack_all(&inp.lines, &inp.cartons, &inp.items, &inp.rules);
    print!("{}", report::text_report(&plans, &inp.cartons));
    // The demo is a showcase: it exits 0 even with findings.
    Ok(0)
}
