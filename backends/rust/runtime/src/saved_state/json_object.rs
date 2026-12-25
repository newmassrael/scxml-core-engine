// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A JSON object of a shape no schema declares, as a saved state holds it: the object itself, in
//! its canonical text, as the wire carries it (docs/adr/0163, "Amendment (2026-12-25)", A6). A
//! restore reads it by the one reader of the type, so the value that comes back is the one that
//! was saved, and the bytes of a state saved again are the same.

use sce_portable_bytes::ListStorage;

use super::{not_a, SavedValue, StateRefusal};
use crate::json::{self, Value};
use crate::json_object::JsonObject;

impl<const B: usize, const D: usize, const K: usize, S: ListStorage> SavedValue
    for JsonObject<B, D, K, S>
{
    /// The object, each number in the spelling the canonical text gives it.
    fn to_saved(&self) -> Value {
        // A value nests no deeper than the `D` levels of its type, whatever the depth a text that
        // came from outside is read to.
        match json::parse_around(self.as_str(), D) {
            Ok(object) => object,
            Err(why) => unreachable!("a canonical text is one JSON value: {why}"),
        }
    }

    fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
        if !matches!(value, Value::Object(_)) {
            return Err(not_a(value, what, "a JSON object"));
        }
        crate::json_object::read(&json::write(value))
            .map_err(|refusal| StateRefusal::new(format!("'{what}' {refusal}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::portable::Inline;

    type Held = JsonObject<40, 2, 3, Inline>;

    fn held(text: &str) -> Held {
        crate::json_object::read(text).expect(text)
    }

    /// The object is saved as the object it is, and comes back as the value it was: the same
    /// bytes when it is saved again.
    #[test]
    fn a_json_object_is_saved_as_the_object_it_is() {
        let value = held(r#"{ "n": 9007199254740993, "a": [1.0, 1E400] }"#);
        let saved = value.to_saved();
        assert!(matches!(saved, Value::Object(_)));
        assert_eq!(
            json::write(&saved),
            r#"{"a":[1,1e+400],"n":9007199254740993}"#
        );
        assert_eq!(Held::from_saved(&saved, "extra").as_ref(), Ok(&value));
        assert_eq!(Some(value.clone()).to_saved(), saved);
        assert_eq!(None::<Held>.to_saved(), Value::Null);
        // A larger bound holds what a smaller one saved.
        type Wider = JsonObject<64, 4, 8, Inline>;
        assert_eq!(
            Wider::from_saved(&saved, "extra").map(|wider| wider == value),
            Ok(true)
        );
    }

    /// What is no value of the type is refused by the place it was saved for: a state saved under
    /// larger bounds, and a text that holds an object, which is a text.
    #[test]
    fn a_saved_value_is_held_to_the_bounds_of_its_type() {
        let refused = |text: &str| {
            let saved = json::parse(text).expect(text);
            Held::from_saved(&saved, "extra")
                .expect_err(text)
                .to_string()
        };
        for (text, why) in [
            (
                r#"{"a":1,"b":2,"c":3,"d":4}"#,
                "holds more than the 3 members its type declares",
            ),
            (
                r#"{"a":[[]]}"#,
                "opens a container deeper than the 2 levels its type declares",
            ),
            (
                r#"{"a":"0123456789012345678901234567890123456789"}"#,
                "is longer than the 40 bytes its type declares, as its canonical text",
            ),
            (r#""{}""#, "is not a JSON object"),
            ("[]", "is not a JSON object"),
            ("null", "is absent (null), and its type is not optional"),
        ] {
            assert_eq!(refused(text), format!("'extra' {why}"), "{text}");
        }
    }
}
