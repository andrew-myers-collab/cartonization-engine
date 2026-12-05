# cartonization-engine

[![ci](https://github.com/andrew-myers-collab/cartonization-engine/actions/workflows/ci.yml/badge.svg)](https://github.com/andrew-myers-collab/cartonization-engine/actions/workflows/ci.yml)

Pickers often choose a carton by eye. This wastes board, filler, and freight space, and some items must never share a carton. `cartonize` reads a carton list, an item master, orders, and do-not-mix rules. It selects cartons for each order with a simple 3D layer heuristic, checks weight limits, and prints the carton plan with fill rates and a summary. It is written in Rust (edition 2021) with zero crates.

## Quick start

Needs Rust stable.

```
cargo run -- demo
```

Other commands:

```
cargo run -- pack --cartons samples/cartons.csv --items samples/items.csv --orders samples/orders.csv --rules samples/rules.csv
cargo run -- pack ... --format csv        # one row per placement
cargo run -- pack ... --format json       # full plan
cargo run -- pack ... --order ORD-1003    # one order only
cargo run -- compare --cartons samples/cartons.csv --cartons-b samples/cartons_b.csv --items samples/items.csv --orders samples/orders.csv --rules samples/rules.csv
cargo run -- check --cartons samples/cartons.csv --items samples/items.csv
```

Exit codes for `pack`: 0 = every unit packed and no error finding; 1 = at least one error finding; 2 = usage or input error. `check` exits 1 when an item fits no carton. `compare` and `demo` exit 0 (or 2 on bad input).

## Input files

All files are CSV: comma separated, a header row, no quoted fields. Fields are trimmed. Lines that start with `#` are skipped. Columns are found by name.

| File | Columns |
|---|---|
| `cartons.csv` | `carton_id,inner_l_mm,inner_w_mm,inner_h_mm,max_weight_g,tare_g` |
| `items.csv` | `sku,l_mm,w_mm,h_mm,weight_g,mix_class,upright` (`upright` is `Y` or `N`; blank `mix_class` = `NONE`) |
| `orders.csv` | `order_id,sku,qty` (qty 1 to 999) |
| `rules.csv` | `class_a,class_b` (pairs that must not share a carton; symmetric) |

Dimensions are integer millimetres from 1 to 100000. Weights are integer grams.

## Algorithm

1. **Unit order.** Each order line becomes `qty` units. Units sort by item volume (largest first), then longest side (longest first), then sku, then unit number. Every later step keeps this order.
2. **Orientations.** A box has up to 6 orientations, listed in a fixed order: (l,w,h), (w,l,h), (l,h,w), (h,l,w), (w,h,l), (h,w,l). Duplicates (equal sides) are removed. An upright ("this side up") item keeps only the first two, so its height stays vertical.
3. **Layer packer (one carton).** Units go along x in a row. When a row is full, a new row starts behind it (y grows by the deepest unit of the row). When the layer is full, a new layer starts on top (z grows by the tallest unit of the layer). For each unit the packer uses the fitting orientation with the smallest height, then the smallest depth. A unit that would push the carton over `max_weight` (with tare) is skipped. Rows and layers are never revisited.

   ```
   top view of one layer                    side view
   y                                        z
   ^                                        ^
   |  +-----+-----+         row 2           |  +-----+-----+-----+   layer 2 starts at z = lh
   |  |  4  |  5  |                         |  |     |     |     |
   |  +-----+-----+---+                     |  +-----+-----+-----+
   |  |  1  |  2  | 3 |     row 1           |  |     |     |     |   layer 1, lh = tallest unit
   |  +-----+-----+---+---> x               |  +-----+-----+-----+---> x
   ```
4. **Mix groups.** The order's distinct classes are sorted by name. Each class goes into the first group that has no rule pair against it, else into a new group. Each group packs on its own. More than one group gives CTN020.
5. **Single carton.** Cartons are tried from the smallest inner volume up (then by id). A carton is skipped when the total unit volume is larger than its inner volume, or the total weight plus tare is over its limit. The first carton where step 3 places every unit wins.
6. **Split.** When no single carton holds the group, the packer fills the largest carton, keeps what it placed as one carton, and repeats steps 5 and 6 on the rest. This gives CTN021. The loop stops when a pass places nothing.
7. **Downsize.** Each packed carton is checked again with step 5 on its own units; a smaller carton that holds every unit replaces it.
8. **Fill rate** = sum of unit volumes / carton inner volume x 100, one decimal. Average fill is the mean of the per-carton fill rates.
9. **Verify.** Every placement must lie inside its carton and no two placements may overlap (touching faces are allowed). A failure is CTN099, a program bug.

## Findings

| ID | Severity | Meaning |
|---|---|---|
| CTN010 | error | The item fits no carton in any orientation. Its units are not packed; other lines still pack. |
| CTN011 | error | The item is heavier than every carton's limit (unit weight + tare > max weight). |
| CTN012 | error | Order line with an unknown sku. |
| CTN013 | error | A unit fits some carton alone but the heuristic could not pack it (safety net; does not fire on the samples). |
| CTN020 | info | Do-not-mix rules split the order into more than one group. |
| CTN021 | info | The order does not fit in one carton and was split. |
| CTN090 | input error | Bad input file or option (exit 2). The message has the form `file:line: text`. |
| CTN099 | error | Geometry self-check failed (program bug). |

Input errors (exit 2): missing column, non-integer or zero dimension, bad `upright`, qty out of range, duplicate carton or sku, rule that names an unknown class.

## Synthetic sample data

`samples/` holds 5 cartons `CTN-XS` to `CTN-XL`, a second set of 4 cartons (`cartons_b.csv`) for `compare`, 12 items `DEMO-SKU-01..12`, 10 orders, and 2 rules (`AEROSOL,FOOD` and `LIQUID,FOOD`). `demo` uses the same files, built into the binary.

Expected carton per order (`tests/cli.rs` checks this table):

| Order | Cartons | Note |
|---|---|---|
| ORD-1001 | CTN-XS | |
| ORD-1002 | CTN-M | |
| ORD-1003 | CTN-S, CTN-XS | do-not-mix split (CTN020): FOOD packs apart from LIQUID and AEROSOL |
| ORD-1004 | CTN-S | FOOD and NONE may mix |
| ORD-1005 | CTN-XS | fits only with DEMO-SKU-10 turned on its side |
| ORD-1006 | CTN-XL, CTN-L | too big for one CTN-XL (CTN021) |
| ORD-1007 | CTN-M | |
| ORD-1008 | CTN-L | |
| ORD-1009 | CTN-XS | DEMO-SKU-12 is longer than every carton (CTN010); DEMO-SKU-02 still packs |
| ORD-1010 | CTN-XS | DEMO-SKU-99 is unknown (CTN012) |

## Sample output

Real `demo` output from the GitHub Actions workflow (`Run demo` step, Linux). The workflow ran 40 tests (34 unit, 6 command line) on Linux and Windows.

```
ORD-1001  1 carton  [CTN-XS 3 units 0.53 kg fill 50.0%]
ORD-1002  1 carton  [CTN-M 3 units 1.25 kg fill 17.8%]
ORD-1003  2 cartons  [CTN-S 3 units 1.40 kg fill 29.5%] [CTN-XS 1 unit 0.43 kg fill 62.5%]  split: do-not-mix
ORD-1004  1 carton  [CTN-S 4 units 1.35 kg fill 56.0%]
ORD-1005  1 carton  [CTN-XS 1 unit 0.28 kg fill 46.7%]
ORD-1006  2 cartons  [CTN-XL 2 units 5.60 kg fill 43.8%] [CTN-L 1 unit 2.90 kg fill 54.7%]  split: size
ORD-1007  1 carton  [CTN-M 2 units 2.05 kg fill 44.4%]
ORD-1008  1 carton  [CTN-L 5 units 2.50 kg fill 25.8%]
ORD-1009  1 carton  [CTN-XS 1 unit 0.38 kg fill 42.7%]
ORD-1010  1 carton  [CTN-XS 1 unit 0.48 kg fill 48.0%]

CTN020 info   ORD-1003  do-not-mix rules split the order into 2 groups: AEROSOL, LIQUID | FOOD
CTN021 info   ORD-1006  ORD-1006 does not fit in one carton; split into 2 cartons
CTN010 error  ORD-1009  DEMO-SKU-12 (600 x 50 x 50 mm) fits no carton in any orientation; 1 unit not packed
CTN012 error  ORD-1010  line 18: unknown sku DEMO-SKU-99 (1 unit not packed)

orders 10  units 27  cartons 12  avg fill 43.5%  by type: CTN-XS 5, CTN-S 2, CTN-M 2, CTN-L 2, CTN-XL 1
findings: 2 error, 0 warning, 2 info
```

Carton weights are gross (contents plus tare). `units` in the summary counts units placed in cartons.

## Design notes

- **Why a layer heuristic.** Three-dimensional bin packing is NP-hard (Martello, Pisinger, Vigo, "The three-dimensional bin packing problem", Operations Research 48(2), 2000). A row-and-layer rule is easy to explain to a packing lead, is fast, and gives the same answer every time. The heuristic here is simpler than the methods in that paper and is not taken from it.
- **Why integers.** All geometry is `u32` millimetres and `u64` cubic millimetres; weight is `u32` grams. Integer sums are exact, so "fits" never depends on rounding. Fill rates are computed in tenths of a percent with integer division.
- **Why the verify pass.** The packer never revisits rows or layers, so overlap should be impossible. `pack` still checks every carton for containment and overlap; CTN099 makes a program bug visible instead of a silent bad plan.
- No crates: the CSV reader, argument parser, and JSON writer are written by hand.

## Limits

- Heuristic, not optimal. Another packing may use fewer or smaller cartons.
- No crush or stacking strength.
- No void fill volume.
- Boxes only: no cylinders, no nesting.
- No pallet building, no dimensional-weight pricing, no carton cost optimization.

## Verification

Verified in GitHub Actions only (Linux and Windows, `RUSTFLAGS=-D warnings`). The build machine has no Rust compiler.

All data is synthetic.
