// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The record view of a codec that is a message type, and the values the
//! numerical reference states of the codec, in the canonical form of the test
//! log (docs/adr/0102, C-2; docs/SCE_TEST_PROFILE.md §12.5).
//!
//! `tests/forge/conformance/numerical_reference.json` holds a codec's cases as
//! an independent model decodes them. A codec message type is held to them
//! twice, and both read them here, so that one value is asked of the two:
//! `a_codec_is_a_message_type` reads each as a value of the record view, and
//! `backends/rust/generator-judged/tests/judged/a_codec_message_is_the_value_the_reference_decodes.rs`
//! holds the value the generated codec decodes through its door to it.

#![allow(dead_code)]

use std::path::Path;

use sce_build::forge::error::ForgeError;
use sce_build::forge::model::{ParsedForge, SceType};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::record_view::{message_view, MessageView};
use sce_build::forge::value_type::{ScopedRecord, TypeOf, TypeScope, ValueType};
use sce_build::DocumentLabel;
use serde_json::Value;

/// `text`, labelled `name`, parsed as the forge document it is.
pub fn parsed(text: &str, name: &str) -> ParsedForge {
    parse_forge_with_imports(
        text,
        DocumentLabel {
            identifier: name.strip_suffix(".scxml").unwrap_or(name),
            diagnostic_label: name,
        },
    )
    .unwrap_or_else(|e| panic!("{name} parses: {e:?}"))
    .unwrap_or_else(|| panic!("{name} is a forge document"))
}

/// The record view of the codec `src` of `dir`, as a port type that names it
/// as its message type imports it.
pub fn view_of(dir: &Path, src: &str) -> Result<MessageView, ForgeError> {
    let text = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-port-type" name="probe_port">
  <sce:import kind="codec" src="{src}" as="Message"/>
  <sce:message type="Message" direction="in"/>
</scxml>"#
    );
    let probe = parsed(&text, "probe_port.scxml");
    message_view(dir, &probe.imports[0])
}

/// The type of the record view `view`, and the scope that names it.
pub fn view_type(view: &ScopedRecord) -> (ValueType, TypeScope) {
    let alias = "Message".to_string();
    let mut scope = TypeScope::default();
    scope.records.insert(alias.clone(), view.clone());
    (TypeOf::Record { alias }, scope)
}

/// A value the numerical reference states of a codec.
pub struct ReferenceCase {
    /// The codec and the case's place among its values, for a failure to name.
    pub label: String,
    /// The value in the canonical form of the test log.
    pub value: Value,
    /// The octets the reference decodes to the value.
    pub octets: Vec<u8>,
    /// Whether they are the octets the encoding writes for the value: a case the
    /// reference marks `decode_only` is read and written another way.
    pub written: bool,
}

/// The values the numerical reference of the checkout `repo` states of the codec
/// `codec`, whose record view is `view`: each decoded case of the codec's own
/// entry, and each case of a record signed by name whose codec it is
/// (`codec_cbor_payload_record`, docs/adr/0109, D9). The reference states such a
/// record alone, by its payload, and the codec holds it as its one entry, under
/// key 0, so the codec's octets are a map of one entry, the key and the record's
/// own map.
pub fn reference_cases(repo: &Path, codec: &str, view: &ScopedRecord) -> Vec<ReferenceCase> {
    let path = repo.join("tests/forge/conformance/numerical_reference.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let reference: Value = serde_json::from_str(&text).expect("the numerical reference is JSON");
    let (ty, scope) = view_type(view);
    let mut cases = Vec::new();
    let mut hold = |decoded: &Value, octets: Vec<u8>, written: bool| {
        cases.push(ReferenceCase {
            label: format!("{codec} value {}", cases.len()),
            value: canonical(&ty, decoded, &scope),
            octets,
            written,
        });
    };
    let codecs = &reference["codecs"];
    for case in codecs[codec]["cases"].as_array().into_iter().flatten() {
        if let Some(decoded) = case.get("decoded") {
            let written = case["decode_only"].as_bool() != Some(true);
            hold(decoded, octets_of(&case["encoded"]), written);
        }
    }
    let signed = &codecs["codec_cbor_payload_record"];
    for case in signed["cases"].as_array().expect("the signed records") {
        let record = case["record"].as_str().expect("a case names its record");
        if signed["records"][record]["codec"] == codec {
            let (entry, _) = &view.fields[0];
            let decoded = [(entry.clone(), case["payload"].clone())]
                .into_iter()
                .collect();
            let map = octets_of(&case["encoded"]);
            hold(
                &Value::Object(decoded),
                [[0xA1, 0x00].as_slice(), &map].concat(),
                true,
            );
        }
    }
    assert!(
        !cases.is_empty(),
        "the numerical reference states no value of {codec}"
    );
    cases
}

/// The octets `value` holds as an array of numbers.
fn octets_of(value: &Value) -> Vec<u8> {
    value
        .as_array()
        .expect("octets are an array")
        .iter()
        .map(|octet| {
            octet
                .as_u64()
                .and_then(|octet| u8::try_from(octet).ok())
                .expect("an octet")
        })
        .collect()
}

/// `value`, a decoded value of the numerical reference, as the canonical form of
/// a value of `ty`, read in `scope` (docs/SCE_TEST_PROFILE.md §12.5): an
/// integer as its digits, an enum's number as its variant's name, a byte
/// string as upper-case hex, an absent field left out, and the `value` or
/// `values` of a line record under the id of the property it is the value of. The
/// payload of a signed record spells two of them its own way
/// (`codec_cbor_payload_record`): a byte string as its Latin-1 text, and a union as
/// its tag beside the fields of its case. A key of a decoded record the view does
/// not hold fails the test.
pub fn canonical(ty: &ValueType, value: &Value, scope: &TypeScope) -> Value {
    match ty {
        TypeOf::Scalar(SceType::Bool) => value.clone(),
        TypeOf::Scalar(SceType::Enum(reference)) => {
            let declared = &scope.enums[&reference.alias];
            match value {
                Value::Number(number) => {
                    let number = i128::from(number.as_i64().expect("an enum's number"));
                    let variant = declared
                        .variants
                        .iter()
                        .find(|variant| variant.value == number)
                        .unwrap_or_else(|| panic!("{number} names no variant of {declared:?}"));
                    Value::String(variant.name.clone())
                }
                other => other.clone(),
            }
        }
        TypeOf::Scalar(_) => match value {
            Value::Number(number) => Value::String(number.to_string()),
            other => other.clone(),
        },
        TypeOf::Text { .. } => value.clone(),
        TypeOf::Bytes { .. } => {
            let octets = match value {
                Value::String(latin_1) => latin_1
                    .chars()
                    .map(|c| u8::try_from(u32::from(c)).expect("a Latin-1 character"))
                    .collect(),
                decoded => octets_of(decoded),
            };
            Value::String(octets.iter().map(|octet| format!("{octet:02X}")).collect())
        }
        TypeOf::Optional { elem } => match value {
            Value::Null => Value::Null,
            held => canonical(elem, held, scope),
        },
        TypeOf::List { elem, .. } => Value::Array(
            value
                .as_array()
                .unwrap_or_else(|| panic!("a list ({ty}) is decoded as an array: {value}"))
                .iter()
                .map(|element| canonical(elem, element, scope))
                .collect(),
        ),
        TypeOf::Record { alias } => {
            let record = &scope.records[alias];
            let decoded = value.as_object().expect("a record is decoded as an object");
            let last = record.fields.last().map(|(id, _)| id.as_str());
            let line = alias.ends_with("_line");
            let mut object = serde_json::Map::new();
            let mut read: Vec<&str> = Vec::new();
            for (id, field) in &record.fields {
                let key = match ["value", "values"]
                    .iter()
                    .find(|key| decoded.contains_key(**key))
                {
                    Some(key) if line && Some(id.as_str()) == last && !decoded.contains_key(id) => {
                        *key
                    }
                    _ => id.as_str(),
                };
                read.push(key);
                let held = decoded.get(key).unwrap_or(&Value::Null);
                match field {
                    TypeOf::Optional { elem } if !held.is_null() => {
                        object.insert(id.clone(), canonical(elem, held, &record.scope));
                    }
                    TypeOf::Optional { .. } => {}
                    other => {
                        object.insert(id.clone(), canonical(other, held, &record.scope));
                    }
                }
            }
            for key in decoded.keys() {
                assert!(
                    read.contains(&key.as_str()),
                    "the view '{alias}' holds no field for the decoded '{key}'"
                );
            }
            Value::Object(object)
        }
        TypeOf::Union { alias } => {
            let union = &scope.unions[alias];
            let decoded = value.as_object().expect("a union is decoded as an object");
            let (variant, case) = match decoded.get(&union.tag) {
                Some(Value::String(variant)) => {
                    let mut fields = decoded.clone();
                    fields.remove(&union.tag);
                    (variant, Value::Object(fields))
                }
                _ => {
                    let (variant, case) = decoded.iter().next().expect("a union is of one case");
                    (variant, case.clone())
                }
            };
            let record = union
                .cases
                .iter()
                .find(|c| c.variant.name == *variant)
                .and_then(|c| c.record.clone());
            let held = match record {
                Some(record) => canonical(&TypeOf::Record { alias: record }, &case, &union.scope),
                None => Value::Object(serde_json::Map::new()),
            };
            let mut object = serde_json::Map::new();
            object.insert(variant.clone(), held);
            Value::Object(object)
        }
        other => panic!("the view holds no {other} in the fixtures"),
    }
}
