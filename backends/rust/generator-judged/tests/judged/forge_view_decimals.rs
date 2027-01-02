// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Decimals in a maintained view (docs/adr/0162, D2, D4 and D11), compiled and run.
//!
//! `build.rs` generates three views of `sce-build/tests/fixtures/view/`:
//! `shop_totals`, a group of two decimal sums, a least and a most; `sale_fees`, a join
//! of two scales, a rounded product and a cut; and `price_counts`, keyed by a decimal.
//! After every change the value each circuit keeps has the bytes of the value the
//! reference evaluator computes from the whole tables. A decimal is written with its
//! scale, so one that is the same number at another scale is another value here, which
//! the comparison of two atoms would not tell apart.

use std::collections::BTreeMap;
use std::path::Path;

use sce_gen_emit::forge::parser::parse_forge_with_imports;
use sce_gen_emit::forge::view;
use sce_gen_emit::DocumentLabel;
use sce_portable_bytes::decimal::{Decimal, Decimal32, Decimal64};
use sce_portable_bytes::Heap;
use sce_view_reference::{evaluate, Input, Plan, Value};

use crate::view_modules::price_counts::PriceCounts;
use crate::view_modules::sale::SalePayload;
use crate::view_modules::sale_fees::SaleFees;
use crate::view_modules::sale_rate::SaleRatePayload;
use crate::view_modules::shop_totals::ShopTotals;

/// The seeds the random changes are drawn from.
const SEEDS: [u64; 3] = [
    0x0162_5EED_0000_0001,
    0x0162_5EED_0000_0002,
    0x0162_5EED_0000_0003,
];

/// A splitmix64 sequence (Steele, Lea and Flood 2014).
struct Draw(u64);

impl Draw {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }
}

/// The fixture view `name`, planned as the build plans it and lowered into the
/// reference evaluator's form.
fn reference_plan(name: &str) -> Plan {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../sce-build/tests/fixtures/view")
        .join(format!("{name}.scxml"));
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    let document = path.to_string_lossy().into_owned();
    let label = DocumentLabel {
        identifier: name,
        diagnostic_label: &document,
    };
    let parsed = parse_forge_with_imports(&text, label)
        .unwrap_or_else(|e| panic!("{name} reads: {e:?}"))
        .expect("a view is a forge document");
    let dir = path.parent().expect("a fixture is in a directory");
    let plan = view::plan(&parsed, dir, &document)
        .unwrap_or_else(|e| panic!("{name} is planned: {e:?}"))
        .expect("a view has a plan");
    view::reference::plan(&plan).unwrap_or_else(|e| panic!("{name} is lowered: {e}"))
}

fn field(name: &str, value: Value) -> (String, Value) {
    (name.to_string(), value)
}

/// A decimal in the value form, its scale its type's.
fn said<D: Decimal>(value: D) -> Value {
    Value::Decimal {
        coefficient: value.coefficient(),
        scale: D::SCALE,
    }
}

fn int(value: impl Into<i128>) -> Value {
    Value::Int(value.into())
}

fn held<D: Decimal>(coefficient: i128) -> D {
    D::from_coefficient(coefficient).expect("a coefficient of its type")
}

/// A sale: its shop, the cents of its price, its pieces and the cents taken off.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sale {
    shop: u64,
    price: i128,
    pieces: u16,
    off: Option<i128>,
}

impl Sale {
    fn payload(&self) -> SalePayload {
        SalePayload {
            shop: self.shop,
            price: held(self.price),
            pieces: self.pieces,
            off: self.off.map(held),
        }
    }

    fn value(&self) -> Value {
        Value::Record(vec![
            field("shop", int(self.shop)),
            field("price", said::<Decimal32<9, 2>>(held(self.price))),
            field("pieces", int(self.pieces)),
            field(
                "off",
                self.off
                    .map_or(Value::Absent, |off| said::<Decimal32<7, 2>>(held(off))),
            ),
        ])
    }
}

/// A rate: the tenths of a cent of its price, and its ten-thousandths.
type Rate = (i128, i128);

fn rate_payload(rate: &Rate) -> SaleRatePayload {
    SaleRatePayload {
        price: held(rate.0),
        rate: held(rate.1),
    }
}

fn rate_value(rate: &Rate) -> Value {
    Value::Record(vec![
        field("price", said::<Decimal64<10, 3>>(held(rate.0))),
        field("rate", said::<Decimal32<5, 4>>(held(rate.1))),
    ])
}

/// The rows of a map table in the value form.
fn table<T>(rows: &BTreeMap<u64, T>, row: impl Fn(&T) -> Value) -> Vec<Value> {
    rows.iter()
        .map(|(key, held)| Value::Record(vec![field("key", int(*key)), field("row", row(held))]))
        .collect()
}

/// The value a view with no viewer has of these tables.
fn reference_value(plan: &Plan, tables: &[(&str, Vec<Value>)]) -> Value {
    let mut input = Input::default();
    for (name, rows) in tables {
        input.tables.insert(name.to_string(), rows.clone());
    }
    evaluate(plan, &input)
        .expect("the reference answers the view")
        .into_iter()
        .next()
        .expect("a view with no viewer has one value")
}

fn view_value(rows: Vec<Value>, total: impl Into<i128>) -> Value {
    Value::Record(vec![
        field("rows", Value::List(rows)),
        field("total", int(total)),
    ])
}

fn totals_value(view: &ShopTotals) -> Value {
    let value = view.value::<Heap>();
    let rows = value.rows.as_slice().iter().map(|row| {
        Value::Record(vec![
            field("shop", int(row.shop)),
            field("total", said(row.total)),
            field("off", said(row.off)),
            field("least", said(row.least)),
            field("most", said(row.most)),
        ])
    });
    view_value(rows.collect(), value.total)
}

fn fees_value(view: &SaleFees) -> Value {
    let value = view.value::<Heap>();
    let rows = value.rows.as_slice().iter().map(|row| {
        Value::Record(vec![
            field("sale", int(row.sale)),
            field("by", int(row.by)),
            field("price", said(row.price)),
            field("fee", said(row.fee)),
            field("left", said(row.left)),
        ])
    });
    view_value(rows.collect(), value.total)
}

fn counts_value(view: &PriceCounts) -> Value {
    let value = view.value::<Heap>();
    let rows = value.rows.as_slice().iter().map(|row| {
        Value::Record(vec![
            field("price", said(row.price)),
            field("sales", int(row.sales)),
        ])
    });
    view_value(rows.collect(), value.total)
}

fn assert_same(maintained: &Value, reference: &Value, when: &str) {
    assert_eq!(
        maintained.cbor(),
        reference.cbor(),
        "{when}: the maintained value\n{maintained:?}\nis not the reference's\n{reference:?}"
    );
}

/// A few prices, so that many sales are of one and meet the rate of it, and the largest
/// and the least a sale holds.
fn random_price(draw: &mut Draw) -> i128 {
    const PRICES: [i128; 8] = [0, 12, 13, 125, -125, 1_250, 999_999_999, -999_999_999];
    PRICES[usize::try_from(draw.below(8)).expect("an index")]
}

fn random_sale(draw: &mut Draw) -> Sale {
    Sale {
        shop: draw.below(4),
        price: random_price(draw),
        pieces: [0, 1, 3, u16::MAX][usize::try_from(draw.below(4)).expect("an index")],
        off: (draw.below(3) != 0).then(|| i128::from(draw.below(400)) - 200),
    }
}

/// After every change of a sale or a rate the three views the circuits keep are the ones
/// the reference computes. Red if a sum keeps what a changed row added, if two scales of
/// one number meet no row of each other in the join, or if a value is stored at another
/// scale than its field's.
#[test]
fn a_view_of_decimals_equals_its_reference_after_every_change() {
    const CHANGES: usize = 300;
    let totals_plan = reference_plan("shop_totals");
    let fees_plan = reference_plan("sale_fees");
    let counts_plan = reference_plan("price_counts");
    let mut joined = 0;
    for seed in SEEDS {
        let mut draw = Draw(seed);
        let mut totals = ShopTotals::new();
        let mut fees = SaleFees::new();
        let mut counts = PriceCounts::new();
        let mut sales: BTreeMap<u64, Sale> = BTreeMap::new();
        let mut rates: BTreeMap<u64, Rate> = BTreeMap::new();
        for step in 0..CHANGES {
            let what = if draw.below(4) == 0 {
                let key = draw.below(6);
                let new = (draw.below(4) != 0).then(|| {
                    // At times a tenth of a cent from a price of a sale.
                    let price = random_price(&mut draw) * 10 + i128::from(draw.below(4) == 0);
                    (price, i128::from(draw.below(20_000)) - 10_000)
                });
                let old = rates.get(&key).map(rate_payload);
                fees.rates(&key, old.as_ref(), new.as_ref().map(rate_payload).as_ref());
                match new {
                    Some(rate) => rates.insert(key, rate),
                    None => rates.remove(&key),
                };
                format!("rate {key}")
            } else {
                let key = draw.below(24);
                let new = (draw.below(4) != 0).then(|| random_sale(&mut draw));
                let old = sales.get(&key).map(Sale::payload);
                let put = new.as_ref().map(Sale::payload);
                totals.sales(&key, old.as_ref(), put.as_ref());
                fees.sales(&key, old.as_ref(), put.as_ref());
                counts.sales(&key, old.as_ref(), put.as_ref());
                match new {
                    Some(sale) => sales.insert(key, sale),
                    None => sales.remove(&key),
                };
                format!("sale {key}")
            };
            let when = format!("seed {seed:#x}, change {step}: {what}");
            let rows = table(&sales, Sale::value);
            assert_same(
                &totals_value(&totals),
                &reference_value(&totals_plan, &[("sales", rows.clone())]),
                &format!("{when}, the totals"),
            );
            assert_same(
                &counts_value(&counts),
                &reference_value(&counts_plan, &[("sales", rows.clone())]),
                &format!("{when}, the counts"),
            );
            let held = fees_value(&fees);
            joined += usize::from(held.field("total") != int(0u8));
            assert_same(
                &held,
                &reference_value(
                    &fees_plan,
                    &[("sales", rows), ("rates", table(&rates, rate_value))],
                ),
                &format!("{when}, the fees"),
            );
        }
    }
    // The join met rows in most states, and was not held to an empty value alone.
    assert!(joined > SEEDS.len() * CHANGES / 2, "{joined} states");
}
