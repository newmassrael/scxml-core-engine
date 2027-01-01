// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! `sce:form`: the record whose fields are the parts of the multipart form an
//! invoke of `sce-host-http-exchange` sends as its body (docs/adr/0150, D4).
//!
//! ```xml
//! <invoke type="sce-host-http-exchange" id="post" sce:form="Upload"
//!         sce:request="HttpExchangeRequest" sce:result="HttpExchangeResult">
//!   <param name="form" expr="upload"/>
//!   ...
//! </invoke>
//! ```
//!
//! The document names an imported event schema, and the build does three
//! things with it:
//!
//! - **It holds the request's `form` to a record of that schema**, which
//!   crosses to the host as the record's JSON, its references to blobs in
//!   transit (`crate::forge::static_datamodel`).
//! - **It writes the request's `form_parts`** ([`write_requests`]): the parts
//!   the schema declares, each a field's name and what the part is,
//!   `title=text;photo=blob;pages=blobs`, in declaration order. The document
//!   never writes the field, so what the host sends is what the schema says and
//!   not what the JSON of one value looks like.
//! - **It refuses what is no part** ([`resolve`]): a schema that holds a value
//!   with no one text in a field, one whose JSON may be longer than the
//!   request's `form` holds, and one whose parts do not fit `form_parts`.
//!
//! An exchange that names none sends no form: the build writes both fields
//! empty.

use crate::forge::audit_entry::request_text_bound;
use crate::forge::blob_ref::names_reference;
use crate::forge::error::{ForgeError, Located, SourceLocation, ValidationError};
use crate::forge::standard_host::{host_invokes, HTTP_EXCHANGE};
use crate::forge::value_type::{json_max_len, ScopedRecord, TypeOf, ValueType};
use crate::model::{Invoke, Param, SCXMLModel, UnsupportedInvokeInfo};

/// The field of the operation's request the form crosses in.
pub const FORM_FIELD: &str = "form";

/// The field of the operation's request the build writes from the schema's
/// fields.
pub const PARTS_FIELD: &str = "form_parts";

/// What the part of a field is, as [`PARTS_FIELD`] names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// A text, or the digits of a number.
    Text,
    /// The file a reference names, and no part where it names none.
    Blob,
    /// A file for each reference of a list, all under the field's name (RFC 7578,
    /// section 4.3).
    Blobs,
}

impl Part {
    /// The part of a field of `ty`, a type of `record`; `None` for a type that is
    /// none. A value that may be absent is the part it is where it is present, and
    /// no part where it is not.
    fn of(ty: &ValueType, record: &ScopedRecord) -> Option<Self> {
        // Of the record itself: a list of lists of references is no part.
        let is_reference = |ty: &ValueType| {
            matches!(ty, TypeOf::Record { .. }) && names_reference(&record.scope, ty)
        };
        match ty {
            TypeOf::Text { .. } | TypeOf::Decimal(_) => Some(Part::Text),
            TypeOf::Scalar(scalar) => scalar.int_bit_width().map(|_| Part::Text),
            TypeOf::Record { .. } => is_reference(ty).then_some(Part::Blob),
            TypeOf::Optional { elem } => match **elem {
                // An empty list says the same.
                TypeOf::List { .. } => None,
                _ => Part::of(elem, record),
            },
            TypeOf::List { elem, .. } => is_reference(elem).then_some(Part::Blobs),
            TypeOf::Regexp { .. }
            | TypeOf::Bytes { .. }
            | TypeOf::Union { .. }
            | TypeOf::Map { .. }
            | TypeOf::Set { .. }
            | TypeOf::JsonObject(_)
            | TypeOf::Inductive { .. } => None,
            TypeOf::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        }
    }

    fn name(self) -> &'static str {
        match self {
            Part::Text => "text",
            Part::Blob => "blob",
            Part::Blobs => "blobs",
        }
    }
}

/// The parts of a form of `record`, in declaration order, as the request's
/// [`PARTS_FIELD`] holds them; the first field that is no part where one is not.
fn parts_of(record: &ScopedRecord) -> Result<String, &(String, ValueType)> {
    let mut parts = Vec::with_capacity(record.fields.len());
    for field in &record.fields {
        let part = Part::of(&field.1, record).ok_or(field)?;
        parts.push(format!("{}={}", field.0, part.name()));
    }
    Ok(parts.join(";"))
}

/// Judge every `sce:form` of `model` against the schemas its imports resolved
/// to. Run where the imports are resolved, before the typed requests are judged,
/// so an alias read here names an import or is refused here.
pub fn resolve(model: &SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    for info in host_invokes(model).filter(|info| info.form_schema_at.is_some()) {
        let alias = info.form_schema.as_str();
        let refuse = |detail: String| refusal(info, diag_label, detail);
        if info.invoke_type != HTTP_EXCHANGE {
            return Err(refuse(format!(
                "sce:form is written on an <invoke> of type \"{}\", and only {HTTP_EXCHANGE} sends \
                 a form",
                info.invoke_type
            )));
        }
        let Some(record) = model.imported_type_scope.records.get(alias) else {
            return Err(refuse(format!(
                "sce:form=\"{alias}\" names no event schema this document imports"
            )));
        };
        let parts = parts_of(record).map_err(|(field, ty)| {
            refuse(format!(
                "sce:form names {}, whose field `{field}` is `{ty}`, and a part of a form is a \
                 text, an integer or a decimal, or a reference to a blob (`record:BlobRef`), any of \
                 them optional, or a list of references (docs/adr/0150, D4)",
                record.name
            ))
        })?;
        let form = ValueType::Record {
            alias: alias.to_string(),
        };
        let json = json_max_len(&form, &model.imported_type_scope).map_err(|why| {
            refuse(format!(
                "sce:form names {}, whose JSON has no bound: {why}",
                record.name
            ))
        })?;
        for (field, most, limit) in [
            (FORM_FIELD, json, "http_form"),
            (PARTS_FIELD, parts.len() as u64, "http_form_parts"),
        ] {
            let Some(bound) = request_text_bound(model, info, field) else {
                continue;
            };
            if most > u64::from(bound) {
                return Err(refuse(format!(
                    "sce:form names {}, whose `{field}` may be {most} bytes, past the {bound} the \
                     request's {field} holds: bound its fields tighter, or raise the bound \
                     `{limit}` with --limit",
                    record.name
                )));
            }
        }
    }
    Ok(())
}

/// The refusal of the `sce:form` of `info`.
fn refusal(info: &UnsupportedInvokeInfo, diag_label: &str, detail: String) -> Located<ForgeError> {
    let at: Option<&SourceLocation> = info
        .form_schema_at
        .as_ref()
        .or(info.base.source_location.as_ref());
    Located::new(
        ValidationError::TypedInvokeRequest {
            invoke_id: info.base.invoke_id.clone(),
            alias: info.request_schema.clone(),
            detail,
            observed: info.form_schema.clone(),
        }
        .into(),
        diag_label,
        at.and_then(|at| at.line),
        at.and_then(|at| at.col),
    )
}

/// Write the [`PARTS_FIELD`] of every host-served exchange, and the
/// [`FORM_FIELD`] of one that sends no form, which its document does not write.
/// Run where the build decides which invokes a host serves
/// (`crate::host_processor_analyzer::declare_host_surfaces`), so each is a
/// lowering of the build and never a `<param>` the document wrote: the document's
/// own was refused where its request was judged.
pub fn write_requests(model: &mut SCXMLModel) {
    let records = &model.imported_type_scope.records;
    for state in model.states.values_mut() {
        for invoke in &mut state.invokes {
            let Invoke::Unsupported(info) = invoke else {
                continue;
            };
            if info.invoke_type != HTTP_EXCHANGE || !info.host_served {
                continue;
            }
            let parts = records
                .get(&info.form_schema)
                .and_then(|record| parts_of(record).ok())
                .unwrap_or_default();
            for (field, written) in [(FORM_FIELD, String::new()), (PARTS_FIELD, parts)] {
                if info.base.params.iter().any(|param| param.name == field) {
                    continue;
                }
                info.base.params.push(Param {
                    name: field.to_string(),
                    expr: format!("'{written}'"),
                    is_static_literal: true,
                    static_value: written,
                    source_location: info
                        .form_schema_at
                        .clone()
                        .or_else(|| info.base.source_location.clone()),
                    ..Param::default()
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::SceType;
    use crate::forge::value_type::{Bound, DecimalType, TypeScope};

    fn record(identity: &str, fields: Vec<(&str, ValueType)>, scope: TypeScope) -> ScopedRecord {
        ScopedRecord {
            identity: identity.into(),
            name: "upload".into(),
            fields: fields
                .into_iter()
                .map(|(id, ty)| (id.to_string(), ty))
                .collect(),
            scope,
            added: Default::default(),
            lineage: Default::default(),
            blobs: Default::default(),
        }
    }

    /// A scope where `BlobRef` is the library's reference and `Line` a record of the
    /// same shape that is not.
    fn scope() -> TypeScope {
        let mut scope = TypeScope::default();
        for (alias, identity) in [
            ("BlobRef", crate::forge::blob_ref::BLOB_REF_DOCUMENT),
            ("Line", "/here/blob_ref.scxml"),
        ] {
            let fields = vec![("handle", TypeOf::Text { max: Bound::of(37) })];
            let named = record(identity, fields, TypeScope::default());
            scope.records.insert(alias.to_string(), named);
        }
        scope
    }

    fn named(alias: &str) -> ValueType {
        TypeOf::Record {
            alias: alias.into(),
        }
    }

    fn list(elem: ValueType) -> ValueType {
        TypeOf::List {
            elem: Box::new(elem),
            max: Bound::of(3),
        }
    }

    fn optional(elem: ValueType) -> ValueType {
        TypeOf::Optional {
            elem: Box::new(elem),
        }
    }

    /// Red if a part were named by the look of its value, or out of its place.
    #[test]
    fn each_field_is_one_part_in_declaration_order() {
        let upload = record(
            "/here/upload.scxml",
            vec![
                ("title", TypeOf::Text { max: Bound::of(64) }),
                ("copies", TypeOf::Scalar(SceType::Uint8)),
                ("photo", named("BlobRef")),
                ("pages", list(named("BlobRef"))),
                ("cover", optional(named("BlobRef"))),
                (
                    "price",
                    optional(TypeOf::Decimal(
                        DecimalType::new(6, 2).expect("a decimal type"),
                    )),
                ),
            ],
            scope(),
        );
        assert_eq!(
            parts_of(&upload).as_deref(),
            Ok("title=text;copies=text;photo=blob;pages=blobs;cover=blob;price=text")
        );
    }

    /// Red if a record of another document passed for a reference, or a value with
    /// no one text for a text.
    #[test]
    fn a_field_of_any_other_type_is_no_part() {
        for ty in [
            TypeOf::Scalar(SceType::Bool),
            TypeOf::Scalar(SceType::Float64),
            TypeOf::Bytes { max: Bound::of(8) },
            named("Line"),
            list(named("Line")),
            list(list(named("BlobRef"))),
            list(TypeOf::Text { max: Bound::of(8) }),
            optional(named("Line")),
            optional(TypeOf::Scalar(SceType::Bool)),
            optional(list(named("BlobRef"))),
        ] {
            let upload = record("/here/upload.scxml", vec![("odd", ty.clone())], scope());
            assert_eq!(
                parts_of(&upload).err().map(|(field, _)| field.as_str()),
                Some("odd"),
                "{ty}"
            );
        }
    }
}
