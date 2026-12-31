// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A value of `json_object[B, depth D, members K]` is read by one reader and held as its canonical
//! text (docs/adr/0163, "Amendment (2026-12-25)", A2 to A4). The cases are
//! tests/json_text/json_object.json, written by hand, read here by the reader alone, in a room
//! of the case's own bounds; a delivery and a lift read the same table in the runtime's tests.

use sce_json_text::object::{
    contains, member, member_texts, members, Frame, Refusal, Room, Span, Workspace,
};
use sce_json_text::SliceSink;

const TABLE: &str = include_str!("../../../../tests/json_text/json_object.json");
const MEMBERS: &str = include_str!("../../../../tests/json_text/json_object_members.json");

/// The canonical text of `text` held to `bytes`, `depth` and `members`, each a length of the room
/// it is read in, or why it is refused.
fn read(text: &str, bytes: usize, depth: usize, members: usize) -> Result<String, Refusal> {
    let mut written = vec![0; bytes];
    let mut frames = vec![Frame::EMPTY; depth];
    let mut spans = vec![Span::EMPTY; members];
    let room = Room {
        bytes: &mut written,
        frames: &mut frames,
        spans: &mut spans,
    };
    let value = room.read(text)?;
    let mut held = vec![0; value.len()];
    let mut sink = SliceSink::new(&mut held);
    value
        .write(&mut sink)
        .expect("the canonical text is as long as the value says");
    Ok(String::from_utf8(held).expect("a canonical text is UTF-8"))
}

/// The name `stdlib/lift/refusal_code.scxml` gives the class of `refusal`.
fn code(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::NotJson => "notJson",
        Refusal::Null => "nullNotOptional",
        Refusal::WrongKind => "wrongKind",
        Refusal::TooDeep { .. } => "tooDeep",
        Refusal::TooMany { .. } => "tooMany",
        Refusal::TooLong { .. } => "tooLong",
        Refusal::OutOfRange => "outOfRange",
        Refusal::NulInText => "nulInText",
    }
}

#[test]
fn every_case_of_the_shared_table_is_read_as_it_says() {
    let table: serde_json::Value = serde_json::from_str(TABLE).expect("the shared table is JSON");
    let cases = table["cases"].as_array().expect("the table has cases");
    // A floor, not an equality: a case added must not have to touch it, and a table that
    // stopped being read must not pass.
    assert!(cases.len() >= 65, "the table lost cases: {}", cases.len());
    for case in cases {
        let name = case["name"].as_str().expect("a case has a name");
        let text = case["text"].as_str().expect("a case has a text");
        let bound = |key: &str| {
            let bound = case[key].as_u64().expect("a case has three bounds");
            usize::try_from(bound).expect("a bound is a length")
        };
        let answer = read(text, bound("bytes"), bound("depth"), bound("members"));
        match case["canonical"].as_str() {
            Some(canonical) => {
                assert_eq!(answer.as_deref(), Ok(canonical), "{name}");
                // A canonical text is the text of itself.
                let again = read(canonical, bound("bytes"), bound("depth"), bound("members"));
                assert_eq!(again.as_deref(), Ok(canonical), "{name}: read again");
            }
            None => {
                let refused = &case["refused"];
                let refusal = answer.expect_err(name);
                assert_eq!(Some(code(refusal)), refused["code"].as_str(), "{name}");
                assert_eq!(
                    refusal.bound().map(|bound| bound as u64),
                    refused["bound"].as_u64(),
                    "{name}"
                );
            }
        }
    }
}

/// The bounds a document asked for, at their size: a value of exactly 16384 canonical bytes, of
/// 64 members spread over nested objects and of four levels is held, and one more of any is
/// refused by its name and bound.
#[test]
fn a_value_is_held_up_to_each_bound_and_refused_one_past_it() {
    const BYTES: usize = 16384;
    let mut workspace = Box::new(Workspace::<BYTES, 4, 64>::new());
    let mut read = |text: &str| {
        workspace.room().read(text).map(|value| {
            let mut held = vec![0; value.len()];
            value
                .write(&mut SliceSink::new(&mut held))
                .expect("the length is the text's");
            String::from_utf8(held).expect("a canonical text is UTF-8")
        })
    };
    // {"a":"..."} is eight bytes around the text.
    let of_bytes = |bytes: usize| format!(r#"{{ "a" : "{}" }}"#, "x".repeat(bytes - 8));
    assert_eq!(read(&of_bytes(BYTES)).map(|held| held.len()), Ok(BYTES));
    assert_eq!(
        read(&of_bytes(BYTES + 1)),
        Err(Refusal::TooLong { bytes: BYTES })
    );
    // Eight objects of seven members in one of eight: 64 members.
    let of_members = |more: &str| {
        let inner: Vec<String> = (0..7).rev().map(|m| format!(r#""m{m}":{m}"#)).collect();
        let outer: Vec<String> = (0..8)
            .rev()
            .map(|o| format!(r#""o{o}":[{{{}}}]"#, inner.join(",")))
            .collect();
        format!("{{{}{more}}}", outer.join(","))
    };
    assert!(read(&of_members("")).is_ok());
    assert_eq!(
        read(&of_members(r#","p":0"#)),
        Err(Refusal::TooMany { members: 64 })
    );
    assert_eq!(
        read(r#"{"a":[{"b":[]}]}"#).as_deref(),
        Ok(r#"{"a":[{"b":[]}]}"#)
    );
    assert_eq!(
        read(r#"{"a":[{"b":[[]]}]}"#),
        Err(Refusal::TooDeep { depth: 4 })
    );
}

/// A workspace serves one read after another: nothing a read left in it is part of the next.
#[test]
fn a_workspace_serves_one_read_after_another() {
    let mut workspace = Workspace::<32, 3, 4>::default();
    for (text, canonical) in [
        (
            r#"{"b":{"d":1,"c":2},"a":3}"#,
            r#"{"a":3,"b":{"c":2,"d":1}}"#,
        ),
        ("{}", "{}"),
        (
            r#"{"d":0,"c":0,"b":0,"a":0}"#,
            r#"{"a":0,"b":0,"c":0,"d":0}"#,
        ),
    ] {
        assert!(workspace.room().read("{\"a\":[[1,{\"b\":").is_err());
        let mut held = [0; 32];
        let mut sink = SliceSink::new(&mut held);
        let value = workspace.room().read(text).expect(text);
        value.write(&mut sink).expect("the room of the bound");
        assert_eq!(sink.written(), canonical.as_bytes(), "{text}");
    }
}

/// The reader and the writer keep their own stack: a value of a hundred thousand levels is read
/// and written on a thread of 64 KiB, so no level of one takes a frame of the machine's.
#[test]
fn a_value_of_any_depth_takes_no_stack() {
    const DEPTH: usize = 100_000;
    let text = r#"{"b":0,"a":"#.repeat(DEPTH) + "1" + &"}".repeat(DEPTH);
    let held = std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(move || read(&text, text.len(), DEPTH, 2 * DEPTH))
        .expect("a thread of a small stack")
        .join()
        .expect("the read answered");
    let expected = r#"{"a":"#.repeat(DEPTH) + "1" + &r#","b":0}"#.repeat(DEPTH);
    assert!(
        held.as_deref() == Ok(expected.as_str()),
        "each level in its order"
    );
}

/// The canonical text of one member at the first level (A3). A member of an object inside is not
/// found, one whose name was spelled with escapes is, and JSON's `null`, the text "null" and no
/// member at all are three answers.
#[test]
fn a_member_is_read_as_its_canonical_text() {
    for (text, expected) in [
        ("{}", None),
        (r#"{"x":null}"#, Some("null")),
        (r#"{"x":"null"}"#, Some(r#""null""#)),
        (r#"{"x":{"b":1,"a":2}}"#, Some(r#"{"a":2,"b":1}"#)),
        (r#"{"y":{"x":1}}"#, None),
        (r#"{"\u0078":1}"#, Some("1")),
        (
            r#"{"w":"\"x\":1","x":[5.0,{"x":2}],"xx":3}"#,
            Some(r#"[5,{"x":2}]"#),
        ),
        (r#"{"w":{"x":1},"y":2}"#, None),
        (r#"{"a":[{"x":1},"}"],"x":-0.50}"#, Some("-0.5")),
    ] {
        let held = read(text, 128, 4, 8).expect(text);
        assert_eq!(member(&held, "x"), expected, "{text}");
    }
    let held = read(
        "{\"\u{1f600}\":1,\"\u{ff5e}\":2,\"a\\\"b\":3,\"a\\nb\":4,\"\":5}",
        128,
        1,
        8,
    )
    .expect("a value whose names need escapes");
    for (name, expected) in [
        ("\u{1f600}", Some("1")),
        ("\u{ff5e}", Some("2")),
        ("a\"b", Some("3")),
        ("a\nb", Some("4")),
        ("", Some("5")),
        ("a", None),
        ("a\\nb", None),
        ("\u{0}", None),
    ] {
        assert_eq!(member(&held, name), expected, "{name:?}");
    }
}

/// The members of the first level (A3) and whether one value holds the members of another
/// ("Amendment (2026-12-27)", V5), by the table the formal model answers too. Red where a member
/// that is null is read as none, where an object inside is held by a part of it, or where the walk
/// stops at the first name the object holds and the part does not.
#[test]
fn a_value_holds_the_members_the_table_says() {
    let table: serde_json::Value = serde_json::from_str(MEMBERS).expect("the table is JSON");
    let cases = table["cases"].as_array().expect("cases");
    assert!(!cases.is_empty());
    for case in cases {
        let name = case["name"].as_str().expect("a name");
        let held = |side: &str| {
            read(case[side].as_str().expect("a text"), 128, 4, 8)
                .unwrap_or_else(|refused| panic!("{name}: {side}: {refused}"))
        };
        let (object, part) = (held("object"), held("part"));
        for (asked, text) in case["members"].as_object().expect("members") {
            assert_eq!(member(&object, asked), text.as_str(), "{name}: {asked}");
        }
        assert_eq!(
            Some(contains(&object, &part)),
            case["contains"].as_bool(),
            "{name}"
        );
        assert!(contains(&object, &object), "{name}: itself");
        // Each member the walk names is the member a read of its name answers, and the walk names
        // each: put together again they are the value.
        let walked: Vec<String> = members(&object)
            .map(|(name, text)| {
                let said: String = serde_json::from_str(name).expect("a name is a JSON text");
                assert_eq!(member(&object, &said), Some(text), "{object}: {name}");
                format!("{name}:{text}")
            })
            .collect();
        assert_eq!(format!("{{{}}}", walked.join(",")), object, "{name}");
        // The text of each member is its name, the colon and its value, as the value holds it.
        assert_eq!(member_texts(&object).collect::<Vec<_>>(), walked, "{name}");
    }
}
