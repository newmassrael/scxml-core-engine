// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the text written between the tags of a `<content>` or a `<data>` is:
//! markup, a value of the data model, or the text itself with its white space
//! made one, and the form each has on the wire.

use crate::ecmascript::scope::DocumentScope;
use crate::literal_escape::escape_json_string;
use regex::Regex;
use std::sync::LazyLock;

/// Matches one or more whitespace characters for normalization.
static RE_WHITESPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

/// §scxml-B-2: Normalize whitespace.
pub fn normalize_ws(text: String) -> String {
    RE_WHITESPACE.replace_all(text.trim(), " ").to_string()
}

/// The event data a `<send>`'s inline `<content>` hands its event as the text
/// itself, as the wire text: the XML as written, or otherwise the string the
/// text spells, whitespace-normalised and JSON-quoted.
///
/// That is the last two rungs of `filters::to_lua_data_content`, and the whole of the
/// reading under a data model with no value expressions to evaluate
/// ([`inline_content_reading`]): a `sce-static` document has none, so its
/// `<content>123</content>` is the string `"123"` on every backend.
pub fn static_content_wire(content: &str) -> String {
    if opens_as_xml(content) {
        return content.to_string();
    }
    format!(
        "\"{}\"",
        escape_json_string(normalize_ws(content.to_string()))
    )
}

/// Whether inline text is read as an XML document: its first non-blank
/// character is `<` (§scxml-B-2-8-1). The receiver builds the DOM from the text.
pub fn opens_as_xml(content: &str) -> bool {
    content.trim_start().starts_with('<')
}

/// What a `<send>`'s inline `<content>` text is as the event's data, decided at
/// build time from the text and the document's data model.
///
/// One answer for every backend's send template and for the analysis that says
/// whether the machine carries a script engine
/// ([`crate::script_engine_analyzer`]), so the reading follows from the data
/// model and the text alone. It used to follow from whether something ELSE in
/// the document needed an engine: under `datamodel="ecmascript"`,
/// `<content>21</content>` arrived as the number 21 in a machine that carried
/// one for another reason and as the string "21" in a machine that did not.
///
/// Serialized as `{kind, wire}`, so a template branches on `reading.kind` and
/// writes `reading.wire` into the literal the event's data is.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", content = "wire", rename_all = "snake_case")]
pub enum InlineContentReading {
    /// An XML document, carried as the text written: the receiver builds the
    /// DOM from it.
    Xml(String),
    /// A value the text fixes on its own, as the JSON the event carries: a
    /// literal under the ECMAScript data model, the string the text spells
    /// otherwise.
    Value(String),
    /// An expression the data model evaluates when the send runs, so the
    /// machine carries a script engine to evaluate it with.
    Expression,
}

impl InlineContentReading {
    /// Whether the event's data is computed when the send runs.
    pub fn is_evaluated(&self) -> bool {
        matches!(self, Self::Expression)
    }
}

/// How `content`, the inline text of a `<send>`'s `<content>`, becomes the
/// event's data under `datamodel` (§scxml-B-2-8-1, with `scope` the names the
/// document declares).
///
/// The ECMAScript data model reads the text first as an expression, then as
/// XML, then as the space-normalized string, which is the order
/// `filters::to_lua_data_content` takes. An expression whose value needs nothing
/// bound, a literal ([`crate::ecmascript::constant_value`]), is that value
/// now; any other is evaluated when the send runs. With no value expression
/// language to read the text in (`null`, and `sce-static`, whose expressions
/// are not ECMAScript), the text is the value: the XML as written or the
/// normalized string ([`static_content_wire`]).
pub fn inline_content_reading(
    content: &str,
    datamodel: crate::model::Datamodel,
    scope: &DocumentScope,
) -> InlineContentReading {
    if datamodel == crate::model::Datamodel::EcmaScript
        && crate::ecmascript::to_lua_value(content, scope).is_ok()
    {
        return match crate::ecmascript::constant_value(content) {
            Some(value) => InlineContentReading::Value(json_wire_text(&value)),
            None => InlineContentReading::Expression,
        };
    }
    let wire = static_content_wire(content);
    if opens_as_xml(content) {
        InlineContentReading::Xml(wire)
    } else {
        InlineContentReading::Value(wire)
    }
}

/// A JSON value as the text every engine writes it in: members in ascending
/// key order (`tests/json_text/object_key_order.json`), strings escaped by
/// [`escape_json_string`] and numbers spelled by [`json_number_text`].
pub fn json_wire_text(value: &serde_json::Value) -> String {
    use serde_json::Value as J;
    match value {
        J::Null => "null".to_string(),
        J::Bool(b) => b.to_string(),
        J::Number(n) => n
            .as_f64()
            .map_or_else(|| "null".to_string(), json_number_text),
        J::String(s) => format!("\"{}\"", escape_json_string(s.clone())),
        J::Array(items) => {
            let parts: Vec<String> = items.iter().map(json_wire_text).collect();
            format!("[{}]", parts.join(","))
        }
        J::Object(members) => {
            let mut keys: Vec<&String> = members.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .into_iter()
                .map(|key| {
                    format!(
                        "\"{}\":{}",
                        escape_json_string(key.clone()),
                        json_wire_text(&members[key.as_str()])
                    )
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
    }
}

/// A finite double as ECMAScript's Number::toString spells it in radix 10
/// (ARCHITECTURE.md, "JSON Number Text"; `tests/json_text/real_text.json`
/// holds the cases): the fewest digits that read back as the same double, in
/// decimal notation when `1e-6 <= |x| < 1e21` and as `d[.ddd]e[+-]n`
/// otherwise, and `0` for either zero.
///
/// Rust writes the same fewest digits for both of its notations, `{}` without
/// an exponent and `{:e}` with one; only the sign of a positive exponent is
/// ECMAScript's to add.
pub fn json_number_text(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    if (1e-6..1e21).contains(&value.abs()) {
        return format!("{value}");
    }
    let scientific = format!("{value:e}");
    match scientific.split_once('e') {
        Some((mantissa, exponent)) if !exponent.starts_with('-') => {
            format!("{mantissa}e+{exponent}")
        }
        _ => scientific,
    }
}
