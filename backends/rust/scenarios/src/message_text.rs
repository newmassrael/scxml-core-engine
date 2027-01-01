// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0158, D5: the texts of two message sets, `loan_messages` and `loan_state` of
//! `sce-build/tests/fixtures/message_text/`, as the units written for the languages of its
//! `deploy.yaml` show them. No machine is run: a message is what a machine hands its host,
//! and its text is the host's. They are a fixture of the Rust lane alone, the lane that
//! writes a catalog's messages; `tests/message_text.rs` runs each check as a test of its
//! name, and the wasm32 module runs each by its name, over the one file of texts.

use std::collections::BTreeMap;

use sce_forge_runtime::message_text::{Languages, Message, Presentation};
use sce_forge_runtime::portable::decimal::{Decimal, Decimal64};
use sce_forge_runtime::portable::{Inline, SceString};

use crate::checks::Checks;
use crate::integration::message_text::civil_date::CivilDatePayload;
use crate::integration::message_text::civil_date_time::CivilDateTimePayload;
use crate::integration::message_text::due::DuePayload;
use crate::integration::message_text::fee::FeePayload;
use crate::integration::message_text::held::HeldPayload;
use crate::integration::message_text::instant::InstantPayload;
use crate::integration::message_text::languages::Language;
use crate::integration::message_text::lent::LentPayload;
use crate::integration::message_text::loan_messages::LoanMessages;
use crate::integration::message_text::loan_state::LoanState;
use crate::integration::message_text::shelf::Shelf;

/// Each message's text in each language, by the message's name and the language's tag.
const TEXTS: &str = include_str!("../../../../sce-build/tests/fixtures/message_text/texts.json");

type Texts = BTreeMap<String, BTreeMap<String, String>>;

/// The second the zone the messages are shown in goes from one hour ahead of UTC to two:
/// 2027-03-28T01:00:00Z.
const SUMMER: i64 = 1_806_195_600;

fn utc_offset_at(utc_seconds: i64) -> Option<i32> {
    Some(if utc_seconds < SUMMER { 3600 } else { 7200 })
}

/// A screen of an application: the messages of both sets, in one language.
type Screen = Presentation<Language, fn(i64) -> Option<i32>>;

fn lent(title: &str, copies: u16) -> LoanMessages<Inline> {
    LoanMessages::Lent(LentPayload {
        title: SceString::from_text(title).expect("within the bound"),
        copies,
    })
}

fn date(year: i32, month: u8, day: u8) -> CivilDatePayload {
    CivilDatePayload { year, month, day }
}

fn due(
    since_ms: i64,
    on: CivilDatePayload,
    (hour, minute, second): (u8, u8, u8),
    until: CivilDatePayload,
) -> LoanMessages<Inline> {
    LoanMessages::Due(DuePayload {
        since: InstantPayload { utc_ms: since_ms },
        collect: CivilDateTimePayload {
            year: on.year,
            month: on.month,
            day: on.day,
            hour,
            minute,
            second,
        },
        until,
    })
}

fn fee(cents: i128, change: i32, rate: f64, weight: f32) -> LoanMessages<Inline> {
    LoanMessages::Fee(FeePayload {
        amount: Decimal64::from_coefficient(cents).expect("within the digits"),
        change,
        rate,
        weight,
    })
}

fn held(shelf: Shelf, place: u8) -> LoanMessages<Inline> {
    LoanMessages::Held(HeldPayload { shelf, place })
}

/// The text of each message of both sets on `screen`, by the message's name.
fn shown(screen: &Screen) -> Vec<(&'static str, String)> {
    let summer_ms = SUMMER * 1000;
    let last_of_winter = summer_ms - 5_400_000;
    let messages = [
        ("nothing", LoanMessages::Nothing),
        ("lent, 1", lent("1984", 1)),
        ("lent, 2", lent("Station 11", 2)),
        ("lent, 1234", lent("Persuasion", 1234)),
        (
            "due, in standard time",
            due(
                last_of_winter,
                date(2027, 4, 1),
                (9, 5, 0),
                date(2027, 4, 30),
            ),
        ),
        (
            "due, in summer time",
            due(summer_ms, date(2026, 12, 31), (15, 4, 5), date(2028, 2, 29)),
        ),
        ("fee, up", fee(123_450, 3, 0.125, 0.3)),
        ("fee, down", fee(5, -12, 2.0, 1.5)),
        ("held at the front, 1", held(Shelf::Front, 1)),
        ("held at the front, 2", held(Shelf::Front, 2)),
        ("held at the front, 3", held(Shelf::Front, 3)),
        ("held at the front, 11", held(Shelf::Front, 11)),
        ("held in the stacks", held(Shelf::Stacks, 4)),
    ];
    let states = [
        ("waiting", LoanState::Waiting),
        ("on loan", LoanState::Lent),
        ("returned", LoanState::Returned),
    ];
    let messages = messages
        .iter()
        .map(|(name, held)| (*name, text(screen, held)));
    let states = states
        .iter()
        .map(|(name, held)| (*name, text(screen, held)));
    messages.chain(states).collect()
}

fn text(screen: &Screen, message: &impl Message<Language>) -> String {
    screen
        .text(message)
        .unwrap_or_else(|bad| panic!("every value of the message has a text: {bad:?}"))
}

fn held_texts() -> Texts {
    serde_json::from_str(TEXTS).expect("the texts are JSON")
}

/// Every message of the fixture catalogs, in every language its deployment supports, in one
/// zone, is the text one file holds: byte for byte on a native target and on wasm32, which
/// both run this.
pub fn the_same_catalog_gives_the_same_text_on_native_and_wasm32() {
    let mut texts = Texts::new();
    for language in Language::SUPPORTED {
        let screen = Screen::new(*language, utc_offset_at);
        for (name, text) in shown(&screen) {
            let by_language = texts.entry(name.to_string()).or_default();
            by_language.insert(language.tag().to_string(), text);
        }
    }
    let held = held_texts();
    let differing: Vec<String> = texts
        .iter()
        .flat_map(|(name, by_language)| {
            by_language.iter().map(move |(tag, text)| (name, tag, text))
        })
        .filter(|(name, tag, text)| held.get(*name).and_then(|held| held.get(*tag)) != Some(*text))
        .map(|(name, tag, text)| format!("{name} in {tag}: {text:?}"))
        .collect();
    assert!(differing.is_empty(), "{}", differing.join("\n"));
    assert_eq!(texts, held, "the file holds the texts shown and no other");
}

/// A person's preferences choose one language, and the messages of both sets are in it: no
/// set is shown in a language of its own, one that has no catalog in the language chosen
/// among them.
pub fn one_language_is_chosen_for_every_message_set() {
    let held = held_texts();
    for (preferred, tag) in [
        // Of New Zealand's English the nearest supported is English, before any Korean.
        (&["fr", "en-NZ", "ko"][..], "en"),
        // Only one set has a catalog in it; the other's is English's.
        (&["en-AU", "ko"], "en-AU"),
        (&["iw-IL", "en"], "he"),
        (&["ko-KR"], "ko"),
        (&["ja", "de"], "en"),
        (&[], "en"),
    ] {
        let screen = Screen::preferred(preferred, utc_offset_at);
        assert_eq!(screen.language().tag(), tag, "{preferred:?}");
        for (name, text) in shown(&screen) {
            assert_eq!(text, held[name][tag], "{name} for {preferred:?}");
        }
    }
}

/// The checks, each by its name.
pub const CHECKS: Checks = Checks::new(
    "the message sets of a deployment's catalogs",
    &[
        (
            "the_same_catalog_gives_the_same_text_on_native_and_wasm32",
            the_same_catalog_gives_the_same_text_on_native_and_wasm32 as fn(),
        ),
        (
            "one_language_is_chosen_for_every_message_set",
            one_language_is_chosen_for_every_message_set as fn(),
        ),
    ],
);
