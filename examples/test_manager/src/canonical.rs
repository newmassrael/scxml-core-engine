// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The one text of a JSON value, by the JSON Canonicalization Scheme (RFC 8785),
//! which a test log and a trace are written in.

use serde_json::Value;

/// The canonical text of `value`: no space, and the members of an object in the
/// order of the UTF-16 code units of their names, which is not the order of their
/// bytes where a name goes past the basic plane.
///
/// Numbers are left as they are written. No part of a log or of a trace holds one:
/// an integer there is the text of its digits.
pub(crate) fn text(value: &Value) -> String {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.to_string(),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(text).collect();
            format!("[{}]", items.join(","))
        }
        Value::Object(members) => {
            let mut members: Vec<(&String, &Value)> = members.iter().collect();
            members.sort_by(|(left, _), (right, _)| left.encode_utf16().cmp(right.encode_utf16()));
            let members: Vec<String> = members
                .into_iter()
                .map(|(name, member)| format!("{}:{}", string(name), text(member)))
                .collect();
            format!("{{{}}}", members.join(","))
        }
    }
}

/// The canonical text of the string `text`.
pub(crate) fn string(text: &str) -> String {
    Value::from(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The order of the names is of their UTF-16 code units: a name past the basic
    /// plane, written with a surrogate from U+D800 on, stands before one at U+FB33.
    /// A control character has its short escape where JSON has one.
    #[test]
    fn a_value_has_one_text() {
        let value = json!({
            "\u{fb33}": true,
            "\u{1f600}": [null, {}],
            "b": "\u{1}\n\u{7f}\"\\/",
            "a": "7",
        });
        assert_eq!(
            text(&value),
            "{\"a\":\"7\",\"b\":\"\\u0001\\n\u{7f}\\\"\\\\/\",\
             \"\u{1f600}\":[null,{}],\"\u{fb33}\":true}"
        );
    }
}
