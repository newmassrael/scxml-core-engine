// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A record of the host interface that holds a value no single entry is: the
//! record the body of a call of an operation that pulls builds of a change of its
//! page (docs/adr/0243, D2), where the change holds a JSON object of no schema,
//! present or one that may be absent (docs/adr/0163, "Amendment (2026-12-25)",
//! A1), and the record a host completes an `<invoke>` with, where it holds a
//! decimal (docs/adr/0162, D9) or a reference to a blob (docs/adr/0153, D3).
//!
//! A record each of whose fields is one entry is written as every host-run
//! record of a machine is ([`super::rust_record`], [`super::record_wire`]). One
//! that holds a composed value keeps that spelling for its entries, and holds
//! and writes the composed value by the walks every composed payload is written
//! by ([`crate::forge::composed_lowering`]), so the canonical text of an object or
//! of a decimal goes into the record as it stands and nothing here writes JSON of
//! its own. A reference to a blob is the runtime's own type on every machine
//! ([`super::RUST_BLOB_REF`]), which writes its own JSON.

use std::collections::BTreeMap;

use crate::forge::composed_lowering::{self as composed, ComposedSpelling, RecordEnv};
use crate::forge::static_lowering::StaticEnumType;
use crate::model::SCXMLModel;

/// What a walk that fails says: the seam's own check and the call's hold every
/// field of a page's record to a type the walks spell, and the judge of a typed
/// `<invoke>` every field of its result, so one that reaches here otherwise is a
/// defect of those checks.
fn unspelled(alias: &str, why: &str) -> String {
    format!(
        "the record `{alias}` reached the Rust host interface with a field no walk spells \
         ({why}): forge::seam::check and forge::seam_call hold each field of a page's, and \
         forge::typed_invoke::validate each of a result's"
    )
}

/// The members of the Rust struct of `record`, a record of the machine
/// `machine_name` of `model` its document names `alias`, each field's id with its
/// type, and the expression that writes the record, held as `self`, as its JSON. An enum
/// field is held in the machine's own type for it (`static_enums`).
pub(super) fn rust(
    model: &SCXMLModel,
    machine_name: &str,
    alias: &str,
    record: &str,
    static_enums: &[StaticEnumType],
) -> (Vec<(String, String)>, String) {
    let spelled = |result: Result<Vec<(String, String)>, String>| {
        result.unwrap_or_else(|why| panic!("{}", unspelled(alias, &why)))
    };
    let records = composed::StatechartRecords::of(model);
    let enums: BTreeMap<String, composed::MachineEnum> = static_enums
        .iter()
        .map(|held| (held.alias.clone(), held.machine_enum()))
        .collect();
    let spelling = composed::RustComposed {
        machine: machine_name,
        carrier: composed::RustCarrier::Json,
    };
    let held = records
        .record(None, record)
        .unwrap_or_else(|why| panic!("{}", unspelled(alias, &why)));
    let references = crate::forge::blob_ref::reference_fields(&model.imported_type_scope, record);
    let is_reference = |id: &str| references.contains(&id);
    let members = spelled(composed::record_members(
        record, &records, &enums, &spelling,
    ))
    .into_iter()
    .zip(&held.schema.fields)
    .map(|((id, composed_type), field)| match field.entry_field() {
        Ok(entry) => (id, super::rust_field_type(&entry, static_enums)),
        Err(_) if is_reference(&id) => (id, super::RUST_BLOB_REF.to_string()),
        Err(_) => (id, composed_type),
    })
    .collect();
    let writers: Vec<(String, String)> = spelled(composed::field_writers(
        held,
        &records,
        &spelling,
        &composed::Held::place("self"),
    ))
    .into_iter()
    .map(|(id, written)| {
        let written = if is_reference(&id) {
            format!("self.{id}.wire()")
        } else {
            written
        };
        (id, written)
    })
    .collect();
    (members, spelling.write_record(&writers))
}
