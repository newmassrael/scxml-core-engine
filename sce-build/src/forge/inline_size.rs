// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a Rust machine holds whole in a frame, and the stack it is held to
//! (docs/adr/0086, section 16.11).
//!
//! A machine that keeps its collections in itself (`Inline`, section 16.3)
//! reserves each bound in the value that holds it, so the machine and the
//! payload of an event it carries are each as large as their bounds, at any
//! depth. Every use of a payload holds it whole in a frame (a raise, an inject
//! and a lift), so a payload past the stack the machine may run on overflows
//! the first time it is made, and the generator refuses it by name
//! (`codegen/inline-value-over-stack-budget`). The machine is held whole only
//! by a constructor that returns it by value; one past the stack is written
//! with none, and is built only where it lives (docs/adr/0175), so the
//! overflow cannot be written.
//!
//! The measure is a lower bound: what a value reserves at least, its bounds
//! times its elements' least sizes, with no padding, no length, no map index
//! and no tag. A refusal is then never a guess; a value the measure passes
//! may still be somewhat larger, which the budget's margin answers. What a
//! machine keeps on the heap (`Heap`), lends (a byte string lent on, a map
//! over the runs its opener lends) or holds as the view a link's row is held
//! in (docs/adr/0111) reserves nothing here.

use std::collections::BTreeSet;

use crate::forge::model::SceType;
use crate::forge::value_type::{enter_record, enter_union, Bound, TypeEnv, ValueType};
use crate::model::SCXMLModel;

/// The stack a value is held to where the deployment states none
/// (`platform.stack_budget`): 2 MiB, the least stack a hosted Rust program
/// gives a thread it starts by default. A machine with no deployment is run
/// on any thread of its host, and routinely on one the program spawns: a
/// `std::thread` with `RUST_MIN_STACK` unset, or a tokio worker, each of
/// which has 2 MiB. The main thread's 8 MiB on Linux and macOS is the most a
/// value could count on, and a value between the two overflows the first
/// spawned thread that makes it. A deployment whose threads have more states
/// it; one whose threads have less (a microcontroller's, a Windows main
/// thread's 1 MiB) states that.
pub const DEFAULT_STACK_BUDGET: u64 = 2 << 20;

/// The part of a value that reserves the most of it: a variable of the
/// machine, or a field of a payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The variable's or the field's id.
    pub name: String,
    /// Its type as the document writes it.
    pub ty: String,
    /// What it reserves in place, at least.
    pub bytes: u64,
}

/// A value a frame holds whole, and what it reserves in place, at least.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldWhole {
    /// The value, as a refusal names it: `the machine` or `the payload of
    /// \`event\``.
    pub what: String,
    pub bytes: u64,
    /// Its largest part; `None` for a value of no part.
    pub part: Option<Part>,
}

/// The stack the machine `model` is generated for is held to: its
/// deployment's `platform.stack_budget`, or [`DEFAULT_STACK_BUDGET`].
pub fn stack_budget(model: &SCXMLModel) -> u64 {
    model.stack_budget.unwrap_or(DEFAULT_STACK_BUDGET)
}

/// The first payload of `payload_events`, in order, that reserves more than
/// the stack budget of the Rust machine `model` in place, with that budget;
/// `None` where every payload fits. `inline` is whether the machine keeps
/// its collections in itself.
pub fn first_payload_over_budget(
    model: &SCXMLModel,
    inline: bool,
    payload_events: &BTreeSet<String>,
) -> Option<(HeldWhole, u64)> {
    let budget = stack_budget(model);
    payloads_held_whole(model, inline, payload_events)
        .into_iter()
        .find(|held| held.bytes > budget)
        .map(|held| (held, budget))
}

/// The payload of each of `payload_events` the Rust machine `model` is
/// handed as a value by a queue or a host, each of which a frame holds whole.
pub fn payloads_held_whole(
    model: &SCXMLModel,
    inline: bool,
    payload_events: &BTreeSet<String>,
) -> Vec<HeldWhole> {
    let scope = crate::forge::value_path::statechart_scope(model);
    payload_events
        .iter()
        .filter_map(|event| payload(model, event, inline, &scope))
        .collect()
}

/// The machine `model` as a value: every variable it declares, and what it
/// reserves in place, at least.
pub fn machine_held_whole(model: &SCXMLModel, inline: bool) -> HeldWhole {
    let scope = crate::forge::value_path::statechart_scope(model);
    machine(model, inline, &scope)
}

/// Whether the Rust machine `model` fits its stack budget as a value. One
/// that does not is written with no constructor that returns it by value, so
/// no frame holds it whole (docs/adr/0086, section 16.11).
pub fn machine_fits_stack(model: &SCXMLModel, inline: bool) -> bool {
    machine_held_whole(model, inline).bytes <= stack_budget(model)
}

/// The machine: every variable it declares, at the top and in each state,
/// each a field of its policy.
fn machine(model: &SCXMLModel, inline: bool, env: &dyn TypeEnv) -> HeldWhole {
    let parts = model
        .variables
        .iter()
        .chain(
            model
                .states
                .values()
                .flat_map(|state| state.datamodel.iter()),
        )
        .filter_map(|var| {
            let ty = var.value_type.clone()?.bounded().ok()?;
            // A table the deployment keeps by its rows is held on the heap
            // wherever the machine keeps its collections (docs/adr/0249, D2).
            let inline = inline && !(model.tables_by_rows && model.is_row_table(var));
            Some(Part {
                name: var.id.clone(),
                ty: ty.to_string(),
                bytes: in_place(&ty, inline, env),
            })
        });
    whole("the machine".to_string(), parts)
}

/// The payload of `event`: each field of its schema. `None` for an event of
/// no schema, and for one a link's table posts, whose texts and byte strings
/// are held on the heap or as the view of the frame they were read from
/// (docs/adr/0111, D2).
fn payload(model: &SCXMLModel, event: &str, inline: bool, env: &dyn TypeEnv) -> Option<HeldWhole> {
    if model.is_link_table_event(event) {
        return None;
    }
    let schema = model.imported_event_schemas.get(event)?;
    // A schema of entries is held field by field, its text in the runtime's
    // text, which states no bound; one that holds a composition is the record
    // its import names, read in that record's own scope.
    let entries = schema.entry_schema().is_ok();
    let record_env = model
        .imported_records
        .iter()
        .find(|(_, held)| held.name == schema.name)
        .and_then(|(alias, _)| env.record_scope(alias))
        .unwrap_or(env);
    let parts = schema.fields.iter().map(|field| {
        let bytes = if field.lent {
            // docs/adr/0111, D7: the view of the slot a pool lent it in.
            0
        } else if entries {
            entry_in_place(&field.sce_type, inline)
        } else {
            in_place(&field.sce_type, inline, record_env)
        };
        Part {
            name: field.id.clone(),
            ty: field.sce_type.to_string(),
            bytes,
        }
    });
    Some(whole(format!("the payload of `{event}`"), parts))
}

/// A value of `parts`: their sum, and the first of the largest.
fn whole(what: String, parts: impl Iterator<Item = Part>) -> HeldWhole {
    let mut bytes = 0u64;
    let mut largest: Option<Part> = None;
    for part in parts {
        bytes = bytes.saturating_add(part.bytes);
        if largest.as_ref().is_none_or(|held| part.bytes > held.bytes) {
            largest = Some(part);
        }
    }
    HeldWhole {
        what,
        bytes,
        part: largest,
    }
}

/// What a value of `ty` reserves in place, at least, in a Rust machine that
/// keeps its collections in itself where `inline` holds and on the heap
/// otherwise. Records and unions are read in `env`; one it does not resolve,
/// and one that holds itself, count nothing.
pub fn in_place(ty: &ValueType, inline: bool, env: &dyn TypeEnv) -> u64 {
    in_place_at(ty, inline, env, &mut Vec::new())
}

fn in_place_at(ty: &ValueType, inline: bool, env: &dyn TypeEnv, records: &mut Vec<String>) -> u64 {
    match ty {
        ValueType::Scalar(scalar) => scalar_width(scalar),
        ValueType::Text { max } | ValueType::Regexp { max } | ValueType::Bytes { max } => {
            reserved(inline, max, 1)
        }
        ValueType::Optional { elem } => in_place_at(elem, inline, env, records),
        ValueType::List { elem, max } => {
            let each = in_place_at(elem, inline, env, records);
            reserved(inline, max, each)
        }
        ValueType::Record { alias } => {
            let Ok((fields, inner)) = enter_record(alias, env, records) else {
                return 0;
            };
            let sum = fields.iter().fold(0u64, |sum, (_, field)| {
                sum.saturating_add(in_place_at(field, inline, inner, records))
            });
            records.pop();
            sum
        }
        // A value of a union holds one case at a time, so it is as large as its
        // largest case.
        ValueType::Union { alias } => {
            let Ok(union) = enter_union(alias, env, records) else {
                return 0;
            };
            let scope: &dyn TypeEnv = &union.scope;
            let mut largest = 0u64;
            for record in union.cases.iter().filter_map(|case| case.record.as_deref()) {
                let Ok((fields, inner)) = enter_record(record, scope, records) else {
                    continue;
                };
                let sum = fields.iter().fold(0u64, |sum, (_, field)| {
                    sum.saturating_add(in_place_at(field, inline, inner, records))
                });
                records.pop();
                largest = largest.max(sum);
            }
            records.pop();
            largest
        }
        ValueType::Map {
            key, value, max, ..
        } => {
            let each = in_place_at(key, inline, env, records)
                .saturating_add(in_place_at(value, inline, env, records));
            reserved(inline, max, each)
        }
        ValueType::Set { key, max, .. } => {
            let each = in_place_at(key, inline, env, records);
            reserved(inline, max, each)
        }
        // docs/adr/0163, "Amendment (2026-12-25)", A4: the value is held in the
        // bytes of its canonical text, at its bound.
        ValueType::JsonObject(object) => reserved(inline, &object.bytes, 1),
        // The carrier `rust_decimal_type` holds the coefficient in.
        ValueType::Decimal(decimal) => match decimal.precision() {
            0..=9 => 4,
            10..=18 => 8,
            _ => 16,
        },
        // A type parameter is each instance's, and a term of an inductive
        // document is held in nodes of its own.
        ValueType::Param { .. } | ValueType::Inductive { .. } => 0,
    }
}

/// What a field of a schema of entries reserves in place, at least: its byte
/// string at its bound where the machine keeps it in itself, and its number,
/// truth value or enum. Its text is held in the runtime's text, which its
/// type does not bound.
fn entry_in_place(ty: &ValueType, inline: bool) -> u64 {
    match ty.optional_elem().unwrap_or(ty) {
        ValueType::Bytes { max } => reserved(inline, max, 1),
        ValueType::Text { .. } | ValueType::Regexp { .. } => 0,
        ValueType::Scalar(scalar) => scalar_width(scalar),
        // A schema of entries holds no composition.
        _ => 0,
    }
}

/// `max` places of `each` bytes where the machine keeps them in itself, and
/// none where it keeps them on the heap or the bound is an open value, whose
/// place is lent by the machine's opener (docs/adr/0206, D4).
fn reserved(inline: bool, max: &Bound, each: u64) -> u64 {
    if !inline || max.open.is_some() {
        return 0;
    }
    u64::from(max.max).saturating_mul(each)
}

/// The bytes of a number, a truth value or an enum's value. A text or a byte
/// string spelled as a scalar states no bound, which no storage reserves.
fn scalar_width(scalar: &SceType) -> u64 {
    match scalar {
        SceType::Uint8 | SceType::Int8 | SceType::Bool | SceType::Enum(_) => 1,
        SceType::Uint16 | SceType::Int16 => 2,
        SceType::Uint32 | SceType::Int32 | SceType::Float32 => 4,
        SceType::Uint64 | SceType::Int64 | SceType::Float64 => 8,
        SceType::String | SceType::Bytes => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::{OpenBound, ScopedRecord, TypeScope, WrittenType};

    fn ty(text: &str) -> ValueType {
        WrittenType::read(text)
            .expect("a type")
            .bounded()
            .expect("every bound stated")
    }

    /// A scope that holds the record `Seat`: an id and four KiB of bytes.
    fn seats() -> TypeScope {
        let mut scope = TypeScope::default();
        scope.records.insert(
            "Seat".to_string(),
            ScopedRecord {
                identity: "seat".to_string(),
                name: "seat".to_string(),
                fields: vec![
                    ("id".to_string(), ty("uint32")),
                    ("blob".to_string(), ty("bytes[4096]")),
                ],
                ..ScopedRecord::default()
            },
        );
        scope
    }

    /// Inline, each bound is reserved in the value that holds it, at every
    /// depth: a list of records is its bound times the record, a map its bound
    /// times its key and value, a set its bound times its key. Turns red if
    /// `reserved` stops multiplying, or a record stops summing its fields.
    #[test]
    fn an_inline_value_reserves_each_bound_it_holds() {
        let scope = seats();
        assert_eq!(in_place(&ty("record:Seat"), true, &scope), 4 + 4096);
        assert_eq!(
            in_place(&ty("list<record:Seat>[512]"), true, &scope),
            512 * (4 + 4096)
        );
        assert_eq!(
            in_place(&ty("map<uint32, record:Seat>[512]"), true, &scope),
            512 * (4 + 4 + 4096)
        );
        assert_eq!(in_place(&ty("set<uint64>[1024]"), true, &scope), 1024 * 8);
        assert_eq!(
            in_place(&ty("list<string[4096]>[512]"), true, &scope),
            512 * 4096
        );
        assert_eq!(in_place(&ty("optional<bytes[64]>"), true, &scope), 64);
        assert_eq!(in_place(&ty("decimal(12, 2)"), true, &scope), 8);
    }

    /// On the heap no bound is reserved in the value: what is left is its
    /// numbers. Turns red if `reserved` counts a bound the heap holds.
    #[test]
    fn a_value_on_the_heap_reserves_no_bound() {
        let scope = seats();
        assert_eq!(in_place(&ty("list<record:Seat>[512]"), false, &scope), 0);
        assert_eq!(in_place(&ty("record:Seat"), false, &scope), 4);
        assert_eq!(in_place(&ty("bytes[262140]"), false, &scope), 0);
    }

    /// docs/adr/0249, D2: a table a deployment keeps by its rows is held on the heap, and every
    /// other variable where the machine keeps its collections, a value its deployment supplies
    /// among them, which is no map and no set, since those have no wire form. Turns red if the
    /// machine's size counts such a table's bound, which would refuse a machine for a stack it does
    /// not take, or leaves out a bound that stands in the machine.
    #[test]
    fn a_table_kept_by_its_rows_reserves_nothing_in_the_machine() {
        let mut model = crate::parser::SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
    version="1.0" name="rooms" datamodel="sce-static" initial="open">
  <datamodel>
    <data id="seats" sce:type="map&lt;uint32, uint32&gt;[8]"/>
    <data id="names" sce:type="set&lt;uint64&gt;[4]"/>
    <data id="log" sce:type="list&lt;uint16&gt;[3]"/>
    <data id="prices" sce:type="list&lt;uint32&gt;[2]" sce:from="deployment"/>
  </datamodel>
  <state id="open"/>
</scxml>"#,
                "rooms",
            )
            .expect("a document");
        let (seats, names, log, prices) = (8 * 8, 4 * 8, 3 * 2, 2 * 4);
        assert_eq!(
            machine_held_whole(&model, true).bytes,
            seats + names + log + prices
        );
        model.tables_by_rows = true;
        assert_eq!(machine_held_whole(&model, true).bytes, log + prices);
        assert_eq!(machine_held_whole(&model, false).bytes, 0);
    }

    /// A bound that is an open value is the place the machine's opener lends,
    /// and a record no scope resolves is counted as nothing: neither makes a
    /// refusal up. Turns red if `reserved` reads an open bound's number.
    #[test]
    fn an_open_bound_and_an_unresolved_record_reserve_nothing() {
        let open = ValueType::List {
            elem: Box::new(ty("uint8")),
            max: Bound {
                open: Some(OpenBound {
                    name: "room".to_string(),
                    least: 1,
                }),
                ..Bound::of(u32::MAX)
            },
        };
        assert_eq!(in_place(&open, true, &TypeScope::default()), 0);
        assert_eq!(
            in_place(&ty("record:Elsewhere"), true, &TypeScope::default()),
            0
        );
    }

    /// A field of a schema of entries holds its text in the runtime's text,
    /// which its type does not bound, and its byte string at its bound.
    #[test]
    fn an_entry_field_reserves_its_byte_string_and_not_its_text() {
        assert_eq!(entry_in_place(&ty("string[4096]"), true), 0);
        assert_eq!(entry_in_place(&ty("bytes[4096]"), true), 4096);
        assert_eq!(entry_in_place(&ty("optional<bytes[16]>"), true), 16);
        assert_eq!(entry_in_place(&ty("bytes[4096]"), false), 0);
        assert_eq!(entry_in_place(&ty("int64"), true), 8);
    }

    /// The largest part of a value is the first of the largest, and the sum
    /// saturates rather than wraps.
    #[test]
    fn a_value_names_its_largest_part() {
        let part = |name: &str, bytes: u64| Part {
            name: name.to_string(),
            ty: "bytes[1]".to_string(),
            bytes,
        };
        let held = whole(
            "the machine".to_string(),
            [part("a", 3), part("b", u64::MAX), part("c", u64::MAX)].into_iter(),
        );
        assert_eq!(held.bytes, u64::MAX);
        assert_eq!(held.part.map(|part| part.name), Some("b".to_string()));
    }
}
