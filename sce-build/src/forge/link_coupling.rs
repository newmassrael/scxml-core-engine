// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The receive coupling of a Rust machine to the links it imports
//! (docs/adr/0111, D2, as amended 2026-12-07): what a host hands the machine of
//! each event the pump of an instance of a link raises, processed at once under
//! the drive or posted from another thread.
//!
//! The machine names the link's module and its framer's by the sibling
//! convention every import uses (`super::<document>`). Each row's event is made
//! of what the pump hands on, the value the row carries and the framer's value,
//! with the handle of the instance it came in on, into the record the event
//! carries ([`crate::forge::link_rows::type_rows`]). Under the drive the record
//! is lent to the one call that processes the event, by reference
//! (docs/adr/0124, as amended 2026-12-07); off it, the record is posted into
//! the engine's inbox (docs/adr/0084). The engine holds the handle to the
//! link's table where it takes the event, through the policy's `link_row`.

use crate::forge::composed_lowering::{ComposedSpelling, RustCarrier, RustComposed};
use crate::forge::error::GenerateError;
use crate::forge::link_rows::{row_alias, HEADER_FIELD, LINK_FIELD};
use crate::forge::model::SceType;
use crate::forge::value_type::ValueType;
use crate::model::SCXMLModel;

/// One field of the record a row's event carries, with the expression that
/// makes it of what the pump handed on.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustCouplingField {
    pub id: String,
    pub made: String,
}

/// One event of a link's rows, as the coupling makes it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustCouplingRow {
    /// The variant of the link's `Received` the pump hands the row's value in.
    pub received: String,
    /// The variant of the machine's event, payload and event data.
    pub variant: String,
    /// The struct the machine holds the event's data in.
    pub payload: String,
    /// The name the value is bound by, `_` where no field of the record is
    /// made of it.
    pub value: &'static str,
    pub fields: Vec<RustCouplingField>,
}

/// One link the machine imports whose rows raise events, as the coupling
/// receives them.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustCouplingKind {
    /// Its position among the links the document imports.
    pub index: usize,
    /// The alias the document imports it under.
    pub alias: String,
    /// The suffix of the methods a host receives and posts its events by:
    /// the alias in snake case.
    pub method: String,
    /// The type its pump hands each event's value in, by the sibling path.
    pub received: String,
    /// The type of its framer's value, by the sibling path.
    pub framer: String,
    /// The name the framer's value is bound by, `_header` where no record
    /// holds it.
    pub header: &'static str,
    /// Whether a value can fail to fit the record its event carries: a text,
    /// a byte string or a list of it, held to the bound the codec's decode
    /// holds it to, which the decode therefore refuses first.
    pub fallible: bool,
    pub rows: Vec<RustCouplingRow>,
}

/// The coupling of a Rust machine to the links it imports, as its template
/// writes it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustCoupling {
    pub kinds: Vec<RustCouplingKind>,
    /// The machine's own readers read the `_event.data` wire too (a script
    /// engine, an autoforwarded child), so the data is written there as well,
    /// by the payload's `row_wire`.
    pub wire: bool,
}

/// An expression of the machine's value made of the link's, and whether it
/// fails by `?` where a text, a byte string or a list does not fit the bound of
/// the machine's type.
struct Made {
    text: String,
    fallible: bool,
}

/// The Rust coupling of `model`, the machine `machine`, to the links it
/// imports; none for a machine that imports no link whose rows raise events.
/// `wire` says the machine's own readers read the `_event.data` wire too.
///
/// Every row's event rides the typed channel
/// ([`crate::forge::static_lowering`]), so its payload struct and its variant
/// of the machine's event data exist; a record the coupling cannot make is a
/// routing defect, refused by name.
pub fn rust_coupling(
    model: &SCXMLModel,
    machine: &str,
    wire: bool,
) -> Result<Option<RustCoupling>, GenerateError> {
    let spelling = RustComposed {
        machine,
        carrier: RustCarrier::Json,
    };
    let mut kinds = Vec::new();
    for (index, kind) in model.link_kinds.iter().enumerate() {
        if kind.rows.is_empty() {
            continue;
        }
        let unmade = |why: String| {
            GenerateError::unsupported(format!(
                "the coupling of machine '{}' to the link it imports as '{}' cannot be \
                 written: {why} (docs/adr/0111, D2)",
                model.name, kind.alias
            ))
        };
        let sibling = |document: &str| {
            format!(
                "super::{}::{}",
                crate::filters::to_snake_case(document.to_string()),
                crate::filters::to_pascal_case(document.to_string())
            )
        };
        let mut rows = Vec::with_capacity(kind.rows.len());
        let mut header_held = false;
        let mut fallible = false;
        for event in &kind.rows {
            let alias = row_alias(event);
            let record = model
                .imported_type_scope
                .records
                .get(&alias)
                .ok_or_else(|| unmade(format!("the event {event} carries no record {alias}")))?;
            let mut value_read = false;
            let mut fields = Vec::with_capacity(record.fields.len());
            for (id, ty) in &record.fields {
                let place = match id.as_str() {
                    LINK_FIELD => LINK_FIELD.to_string(),
                    HEADER_FIELD => {
                        header_held = true;
                        HEADER_FIELD.to_string()
                    }
                    _ => {
                        value_read = true;
                        format!("value.{id}")
                    }
                };
                let made = made(ty, &place, false, 0, model, &spelling).map_err(|why| {
                    unmade(format!("the field '{id}' of the record {alias}: {why}"))
                })?;
                fallible |= made.fallible;
                fields.push(RustCouplingField {
                    id: id.clone(),
                    made: made.text,
                });
            }
            rows.push(RustCouplingRow {
                received: crate::filters::to_pascal_case(event.clone()),
                variant: crate::filters::to_event_variant(event.clone()),
                payload: crate::forge::generator::rust_payload_struct(machine, event),
                value: if value_read { "value" } else { "_" },
                fields,
            });
        }
        kinds.push(RustCouplingKind {
            index,
            alias: kind.alias.clone(),
            method: crate::filters::to_snake_case(kind.alias.clone()),
            received: format!("{}Received", sibling(&kind.link)),
            framer: sibling(&kind.framer),
            header: if header_held { HEADER_FIELD } else { "_header" },
            fallible,
            rows,
        });
    }
    Ok((!kinds.is_empty()).then_some(RustCoupling { kinds, wire }))
}

/// The machine's value of `ty` made of the link's value at `place`: a place of
/// the value itself, or, where `by_ref`, of a reference to it. `depth` names
/// the bindings of each nested closure and loop, so none hides its holder's.
fn made(
    ty: &ValueType,
    place: &str,
    by_ref: bool,
    depth: usize,
    model: &SCXMLModel,
    spelling: &RustComposed<'_>,
) -> Result<Made, String> {
    const PORTABLE: &str = "::sce_rust_runtime::portable";
    Ok(match ty {
        ValueType::Scalar(SceType::Enum(_)) => {
            return Err("it is of an enumeration, which a link's record view does not hold".into())
        }
        ValueType::Scalar(_) => Made {
            text: if by_ref {
                format!("*{place}")
            } else {
                place.to_string()
            },
            fallible: false,
        },
        // A text and a byte string are copied into the record's own, of the
        // bound the codec states: the record a row's event carries is the owned
        // one the typed channel holds.
        ValueType::Text { .. } => Made {
            text: format!("{PORTABLE}::SceString::from_text(&{place}[..]).ok()?"),
            fallible: true,
        },
        ValueType::Bytes { .. } => Made {
            text: format!("{PORTABLE}::BoundedList::from_slice(&{place}[..]).ok()?"),
            fallible: true,
        },
        ValueType::Record { alias } => {
            let record = model
                .imported_type_scope
                .records
                .get(alias)
                .ok_or_else(|| format!("it names the record {alias}, which is not derived"))?;
            let mut fallible = false;
            let mut fields = Vec::with_capacity(record.fields.len());
            for (id, field) in &record.fields {
                let made = made(
                    field,
                    &format!("{place}.{id}"),
                    false,
                    depth,
                    model,
                    spelling,
                )?;
                fallible |= made.fallible;
                fields.push(format!("{id}: {}", made.text));
            }
            Made {
                text: format!(
                    "{} {{ {} }}",
                    spelling.record_type(alias),
                    fields.join(", ")
                ),
                fallible,
            }
        }
        ValueType::Optional { elem } => {
            let present = format!("sce_present{depth}");
            let inner = made(elem, &present, true, depth + 1, model, spelling)?;
            let text = if inner.text == format!("*{present}") {
                format!("{place}.as_option().copied()")
            } else if !inner.fallible {
                format!("{place}.as_option().map(|{present}| {})", inner.text)
            } else {
                format!(
                    "match {place}.as_option() {{ ::core::option::Option::Some({present}) => \
                     ::core::option::Option::Some({}), ::core::option::Option::None => \
                     ::core::option::Option::None }}",
                    inner.text
                )
            };
            Made {
                text,
                fallible: inner.fallible,
            }
        }
        ValueType::List { elem, .. } => {
            let (list, entry) = (format!("sce_list{depth}"), format!("sce_entry{depth}"));
            let inner = made(elem, &entry, true, depth + 1, model, spelling)?;
            Made {
                text: format!(
                    "{{ let mut {list} = {PORTABLE}::BoundedList::new(); for {entry} in \
                     {place}.list_iter() {{ {list}.push({}).ok()?; }} {list} }}",
                    inner.text
                ),
                fallible: true,
            }
        }
        other => {
            return Err(format!(
                "it is of the type {other}, which a link's record view does not hold"
            ))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{made, RustCarrier, RustComposed, SCXMLModel, SceType, ValueType};
    use crate::forge::value_type::Bound;

    /// The expression that makes the machine's value of `ty` of the link's
    /// value at `value.f`, and whether it fails.
    fn spelled(ty: &ValueType) -> (String, bool) {
        let spelling = RustComposed {
            machine: "M",
            carrier: RustCarrier::Json,
        };
        let made = made(ty, "value.f", false, 0, &SCXMLModel::default(), &spelling)
            .unwrap_or_else(|why| panic!("the value is made: {why}"));
        (made.text, made.fallible)
    }

    fn text() -> ValueType {
        ValueType::Text { max: Bound::of(8) }
    }

    #[test]
    fn a_number_is_copied_and_never_fails() {
        assert_eq!(
            spelled(&ValueType::Scalar(SceType::Uint16)),
            ("value.f".to_string(), false)
        );
    }

    #[test]
    fn an_optional_number_is_copied_out_of_its_presence() {
        let optional = ValueType::Optional {
            elem: Box::new(ValueType::Scalar(SceType::Uint16)),
        };
        assert_eq!(
            spelled(&optional),
            ("value.f.as_option().copied()".to_string(), false)
        );
    }

    #[test]
    fn a_text_is_copied_into_the_record_s_own_and_may_fail() {
        assert_eq!(
            spelled(&text()),
            (
                "::sce_rust_runtime::portable::SceString::from_text(&value.f[..]).ok()?"
                    .to_string(),
                true
            )
        );
        let bytes = ValueType::Bytes { max: Bound::of(8) };
        assert_eq!(
            spelled(&bytes),
            (
                "::sce_rust_runtime::portable::BoundedList::from_slice(&value.f[..]).ok()?"
                    .to_string(),
                true
            )
        );
    }

    #[test]
    fn an_optional_text_is_matched_since_a_closure_cannot_fail_by_its_holder() {
        let (made, fallible) = spelled(&ValueType::Optional {
            elem: Box::new(text()),
        });
        assert!(made.starts_with("match value.f.as_option() {"), "{made}");
        assert!(
            made.contains("SceString::from_text(&sce_present0[..]).ok()?"),
            "{made}"
        );
        assert!(fallible, "a text that may not fit fails its holder");
    }

    #[test]
    fn a_list_is_pushed_entry_by_entry_and_may_fail() {
        let list = ValueType::List {
            elem: Box::new(ValueType::Scalar(SceType::Uint8)),
            max: Bound::of(4),
        };
        assert_eq!(
            spelled(&list),
            (
                "{ let mut sce_list0 = ::sce_rust_runtime::portable::BoundedList::new(); for \
                 sce_entry0 in value.f.list_iter() { sce_list0.push(*sce_entry0).ok()?; } \
                 sce_list0 }"
                    .to_string(),
                true
            )
        );
    }

    #[test]
    fn a_type_no_record_view_holds_is_refused() {
        let spelling = RustComposed {
            machine: "M",
            carrier: RustCarrier::Json,
        };
        let union = ValueType::Union {
            alias: "shape".to_string(),
        };
        let refused = match made(
            &union,
            "value.f",
            false,
            0,
            &SCXMLModel::default(),
            &spelling,
        ) {
            Ok(made) => panic!("a union is made: {}", made.text),
            Err(why) => why,
        };
        assert!(
            refused.contains("which a link's record view does not hold"),
            "{refused}"
        );
    }
}
