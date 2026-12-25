// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A JSON object of a shape no schema declares (docs/adr/0163, "Amendment (2026-12-25)", A4 and
//! A8) is one value or one refusal whichever way it comes in: read out of a delivery's field, out
//! of the text a lift reads, and by the reader alone in a room on the heap. The cases are
//! tests/json_text/json_object.json, written by hand; the reader's own tests read the same table
//! with no heap.
#![cfg(feature = "std")]

use sce_portable_bytes::Heap;
use sce_rust_runtime::event_payload::{
    held_to_depths, lift_record_holding, lift_value_holding, JsonPlace, PayloadFields,
    PayloadRefusal, RefusalCode, Way,
};
use sce_rust_runtime::json::{self, Value};
use sce_rust_runtime::json_object;

const TABLE: &str = include_str!("../../../../tests/json_text/json_object.json");

/// The room of a refusal record's `path` in the standard library's refusal.
const PATH_BOUND: u32 = 256;

/// What each way in answers of one text: the canonical text, or the class, the place and the
/// bound of the refusal.
type Answer = Result<String, (&'static str, String, Option<u32>)>;

fn answer(read: Result<String, PayloadRefusal>) -> Answer {
    read.map_err(|refused| {
        (
            refused.code().name(),
            refused.pointer().to_string(),
            refused.bound(),
        )
    })
}

/// The four ways in of `text` as the field `v` of a value of `D` levels: a delivery, a lift of a
/// record, a lift of a value read whole, and the reader alone, which names no place.
fn every_way<const B: usize, const D: usize, const K: usize>(
    text: &str,
) -> ([Answer; 3], Result<String, json_object::Refusal>) {
    let places = &[JsonPlace {
        way: &[Way::Member("v")],
        depth: D as u32,
    }];
    let data = format!(r#"{{"v":{text}}}"#);
    let delivered = held_to_depths(&data, places)
        .and_then(|()| PayloadFields::decode(&data))
        .and_then(|fields| fields.field("v")?.json_object::<B, D, K, Heap>())
        .map(|value| value.as_str().to_string());
    let lifted = lift_record_holding(&data, "Extra", 1, places, PATH_BOUND, None, |record| {
        record.field("v")?.json_object::<B, D, K, Heap>()
    })
    .map(|value| value.as_str().to_string());
    let lifted_whole = lift_value_holding(&data, "Extra", 1, places, PATH_BOUND, |value| {
        value.record(None, |record| {
            record.field("v")?.json_object::<B, D, K, Heap>()
        })
    })
    .map(|value| value.as_str().to_string());
    let alone = json_object::read::<B, D, K, Heap>(text).map(|value| value.as_str().to_string());
    (
        [answer(delivered), answer(lifted), answer(lifted_whole)],
        alone,
    )
}

/// The type's bounds are part of it, so each set of them the table has is one instance.
macro_rules! in_the_bounds {
    ($bounds:expr, $text:expr, $(($b:literal, $d:literal, $k:literal)),* $(,)?) => {
        match $bounds {
            $(($b, $d, $k) => every_way::<$b, $d, $k>($text),)*
            other => panic!("the table has the bounds {other:?}, which this test names nowhere"),
        }
    };
}

fn text_of<'t>(case: &'t Value, key: &str) -> Option<&'t str> {
    match case.member(key) {
        Some(Value::Text(text)) => Some(text),
        _ => None,
    }
}

fn number_of(case: &Value, key: &str) -> Option<u32> {
    match case.member(key) {
        Some(Value::Number(number)) => number.parse().ok(),
        _ => None,
    }
}

#[test]
fn every_case_of_the_shared_table_is_one_answer_on_every_way_in() {
    let table = json::parse(TABLE).expect("the shared table is JSON");
    let Some(Value::Array(cases)) = table.member("cases") else {
        panic!("the table has cases");
    };
    // A floor, not an equality: a case added must not have to touch it, and a table that
    // stopped being read must not pass.
    assert!(cases.len() >= 65, "the table lost cases: {}", cases.len());
    for case in cases {
        let name = text_of(case, "name").expect("a case has a name");
        let text = text_of(case, "text").expect("a case has a text");
        let bound = |key: &str| number_of(case, key).expect("a case has three bounds");
        let (ways, alone) = in_the_bounds!(
            (bound("bytes"), bound("depth"), bound("members")),
            text,
            (2, 1, 1),
            (256, 4, 8),
            (256, 4, 16),
            (256, 4, 1),
            (256, 4, 3),
            (27, 4, 8),
            (26, 4, 8),
            (7, 4, 8),
            (6, 4, 8),
            (10, 4, 8),
            (9, 4, 8),
            (8, 4, 1),
        );
        let expected: Answer = match text_of(case, "canonical") {
            Some(canonical) => Ok(canonical.to_string()),
            None => {
                let refused = case.member("refused").expect("a case has one of the two");
                let code = text_of(refused, "code").expect("a refusal has a code");
                let code = RefusalCode::from_name(code).expect("a code of the standard enum");
                let pointer = text_of(refused, "pointer").expect("a refusal has a place");
                Err((
                    code.name(),
                    pointer.to_string(),
                    number_of(refused, "bound"),
                ))
            }
        };
        for (way, answer) in ["a delivery", "a lift", "a lift of a value"]
            .iter()
            .zip(&ways)
        {
            assert_eq!(answer, &expected, "{name}, by {way}");
        }
        match (&alone, &expected) {
            (Ok(held), Ok(canonical)) => assert_eq!(held, canonical, "{name}, by the reader"),
            (Err(refusal), Err((_, _, bound))) => {
                assert_eq!(refusal.bound().map(|bound| bound as u32), *bound, "{name}");
            }
            _ => panic!("{name}: the reader alone answers {alone:?}"),
        }
    }
}

const FOUR_LEVELS: &[JsonPlace] = &[JsonPlace {
    way: &[Way::Member("v")],
    depth: 4,
}];

/// What a delivery and what a lift of `data` answer, the levels of the schema's own values being
/// `own`.
fn both_ways(data: &str, own: u32, places: &[JsonPlace]) -> [Answer; 2] {
    let read = |fields: &PayloadFields| fields.field("v")?.json_object::<256, 4, 8, Heap>();
    let delivered = held_to_depths(data, places)
        .and_then(|()| PayloadFields::decode(data))
        .and_then(|fields| read(&fields));
    let lifted = lift_record_holding(data, "Extra", own, places, PATH_BOUND, None, |record| {
        record.field("v")?.json_object::<256, 4, 8, Heap>()
    });
    [
        answer(delivered.map(|value| value.as_str().to_string())),
        answer(lifted.map(|value| value.as_str().to_string())),
    ]
}

/// A value nested one level past its type's depth, and one nested past the depth any JSON text
/// is read to as well, are refused alike on a delivery and on a lift: for the depth of the type,
/// at the container that is past it. Without the scan of the field's part the second names the
/// reader's own bound on a delivery, and with the record's depth alone a lift names that one's.
#[test]
fn a_value_too_deep_has_one_answer_on_a_delivery_and_on_a_lift() {
    for levels in [5, 80] {
        let data = format!(
            r#"{{"v":{{"a":{}{}}}}}"#,
            "[".repeat(levels - 1),
            "]".repeat(levels - 1)
        );
        for answer in both_ways(&data, 1, FOUR_LEVELS) {
            assert_eq!(
                answer,
                Err(("tooDeep", "/v/a/0/0/0".to_string(), Some(4))),
                "{levels} levels"
            );
        }
        // The depth is judged before the text is read, so a text that breaks the grammar too is
        // refused for its depth.
        let broken = format!(r#"{{"v":{{"a":{}"#, "[".repeat(levels - 1));
        for answer in both_ways(&broken, 1, FOUR_LEVELS) {
            assert_eq!(
                answer,
                Err(("tooDeep", "/v/a/0/0/0".to_string(), Some(4))),
                "{levels} levels, never closed"
            );
        }
    }
}

/// Only the field's own part is held to its depth: a member no schema declares nests as deep as a
/// delivery may, and on a lift as deep as the schema's own values do. A name spelled with escapes
/// is the field's all the same.
#[test]
fn the_depth_of_a_value_is_that_of_its_own_part() {
    let beside = format!(
        r#"{{"other":{}{},"v":{{}}}}"#,
        "[".repeat(10),
        "]".repeat(10)
    );
    let [delivered, lifted] = both_ways(&beside, 3, FOUR_LEVELS);
    assert_eq!(delivered, Ok("{}".to_string()));
    assert_eq!(lifted, Err(("tooDeep", "/other/0/0".to_string(), Some(3))));
    for answer in both_ways(r#"{"\u0076":{"a":[[[0]]]},"w":0}"#, 1, FOUR_LEVELS) {
        assert_eq!(answer, Ok(r#"{"a":[[[0]]]}"#.to_string()));
    }
}

/// A field of a record that is an element of a list is held where each element holds it, and a
/// refusal names the element.
#[test]
fn a_value_in_an_element_is_held_where_the_element_holds_it() {
    let places = &[JsonPlace {
        way: &[Way::Member("items"), Way::Each, Way::Member("extra")],
        depth: 2,
    }];
    let two_levels =
        r#"{"items":[{"extra":{"a":[]}},{"extra":{"a":[]},"tags":[[[]]]}],"extra":[[[]]]}"#;
    assert_eq!(held_to_depths(two_levels, places), Ok(()));
    let three = r#"{"items":[{"extra":{"a":[]}},{"extra":{"a":[1,{}]}}]}"#;
    let refused = held_to_depths(three, places).expect_err("three levels");
    assert_eq!(refused.code(), RefusalCode::TooDeep);
    assert_eq!(refused.pointer(), "/items/1/extra/a/1");
    assert_eq!(refused.bound(), Some(2));
    assert_eq!(
        refused.reason(),
        "the event's data opens a container deeper than the 2 levels its type holds there"
    );
}

/// Two cases of a union hold a field of one name at two depths, and a third holds a list there:
/// the tag says which, wherever it is written and however it is spelled, and a member of that name
/// inside the value is no tag of the union.
#[test]
fn a_value_in_a_case_is_held_to_the_depth_of_that_case() {
    let places = &[
        JsonPlace {
            way: &[
                Way::Member("fact"),
                Way::Case {
                    tag: "kind",
                    variant: "narrow",
                },
                Way::Member("extra"),
            ],
            depth: 2,
        },
        JsonPlace {
            way: &[
                Way::Member("fact"),
                Way::Case {
                    tag: "kind",
                    variant: "wide",
                },
                Way::Member("extra"),
            ],
            depth: 4,
        },
    ];
    for (fact, refused) in [
        (r#"{"kind":"narrow","extra":{"a":[]}}"#, None),
        (
            r#"{"extra":{"a":[[]]},"kind":"narrow"}"#,
            Some(("/fact/extra/a/0", 2)),
        ),
        (r#"{"extra":{"a":[[]]},"kind":"wide"}"#, None),
        (
            r#"{"extra":{"a":[[[[]]]]},"\u006bind":"\u0077ide"}"#,
            Some(("/fact/extra/a/0/0/0", 4)),
        ),
        (r#"{"kind":"list","extra":[[[]]]}"#, None),
        (
            r#"{"extra":{"kind":"wide","a":[[]]},"kind":"narrow"}"#,
            Some(("/fact/extra/a/0", 2)),
        ),
    ] {
        let data = format!(r#"{{"fact":{fact}}}"#);
        let delivered = held_to_depths(&data, places);
        let lifted = lift_value_holding(&data, "Entry", 5, places, PATH_BOUND, |_| Ok(()));
        for held in [delivered, lifted] {
            let held = held.map_err(|refused| {
                assert_eq!(refused.code(), RefusalCode::TooDeep, "{fact}");
                (refused.pointer().to_string(), refused.bound())
            });
            assert_eq!(
                held,
                refused.map_or(Ok(()), |(at, bound)| Err((at.to_string(), Some(bound)))),
                "{fact}"
            );
        }
    }
}

/// The sentence of a refusal names the field and its bound.
#[test]
fn a_refusal_says_which_bound_the_value_is_past() {
    let fields = PayloadFields::decode(r#"{"v":{"a":1,"b":2}}"#).expect("one object");
    let v = fields.field("v").expect("the field");
    let refused = v
        .json_object::<8, 4, 2, Heap>()
        .expect_err("thirteen bytes");
    assert_eq!(
        refused.reason(),
        "'v' is longer than the 8 bytes its type declares, as its canonical text"
    );
    let refused = v.json_object::<64, 4, 1, Heap>().expect_err("two members");
    assert_eq!(
        refused.reason(),
        "'v' holds more than the 1 members its type declares"
    );
}
