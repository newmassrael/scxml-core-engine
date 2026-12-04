// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0185, D2 and D4: a print of a value whose schema holds a float names a
// refusal, and a float that is not finite has no JSON text, so the print refuses it
// as not in the language, at the member that holds it, and leaves its place as it
// was. No scenario reaches it: a JSON delivery carries no such float. The data is
// lent to the machine of `scenarios/static_print.json` instead
// (`sce-build/tests/fixtures/static_datamodel/static_print.scxml`), as a host that
// computed the reading would hand it over (docs/adr/0124).

use sce_rust_runtime::json::Value;
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_runtime::Engine;
use sce_rust_scenarios::integration::static_datamodel::static_print_sm::{
    StaticPrintInject, StaticPrintPersist, StaticPrintPolicy, StaticPrintPrintReadingRef,
};

fn machine() -> Engine<StaticPrintPolicy> {
    let mut engine = Engine::new(StaticPrintPolicy::new());
    assert!(engine.initialize().is_ok(), "the machine starts");
    engine
}

fn saved(engine: &Engine<StaticPrintPolicy>) -> SavedState {
    engine.save().expect("saves")
}

/// The text `id` holds, as the machine saves it.
fn text(saved: &SavedState, id: &str) -> String {
    match saved.variable(id) {
        Ok(Value::Text(text)) => text.clone(),
        other => panic!("`{id}` is saved as a text: {other:?}"),
    }
}

/// The member `name` of the refusal `why` holds; `why` absent is a failure.
fn why<'s>(saved: &'s SavedState, name: &str) -> &'s Value {
    let why = saved.variable("why").expect("`why` is saved");
    assert!(
        !matches!(why, Value::Null),
        "`why` holds no refusal, so the print wrote its place"
    );
    why.member(name)
        .unwrap_or_else(|| panic!("the refusal has no member `{name}`: {why:?}"))
}

fn print_reading(engine: &mut Engine<StaticPrintPolicy>, celsius: f64, place: &str) {
    engine.process_print_reading_with(StaticPrintPrintReadingRef { celsius, place });
}

/// D4: NaN and each infinity are refused as `notInLanguage`, the pointer at the
/// member that holds the float, no bound and no offset (a print reads no text,
/// docs/adr/0185, D12), and the place keeps the text the last print that fitted
/// wrote. Turns red if the printer writes a float that is not finite (`Float64`
/// in the runtime's printer), if a refused print writes its place, or if a print
/// names an offset.
#[test]
fn a_float_that_is_not_finite_is_refused_where_it_stands_and_the_place_is_kept() {
    let mut engine = machine();
    print_reading(&mut engine, 21.5, "lab");
    let before = saved(&engine);
    assert_eq!(
        text(&before, "reading"),
        r#"{"celsius":21.5,"place":"lab"}"#,
        "a finite reading is printed"
    );
    assert!(matches!(before.variable("why"), Ok(Value::Null)));

    for celsius in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        print_reading(&mut engine, celsius, "attic");
        let after = saved(&engine);
        assert_eq!(
            text(&after, "reading"),
            r#"{"celsius":21.5,"place":"lab"}"#,
            "{celsius}: the refused print left the place as it was"
        );
        assert_eq!(
            why(&after, "code"),
            &Value::Text("notInLanguage".to_string()),
            "{celsius}: a float with no JSON text is not in the language"
        );
        assert_eq!(
            why(&after, "path"),
            &Value::Text("/celsius".to_string()),
            "{celsius}: the pointer names the member that holds the float"
        );
        assert_eq!(
            why(&after, "bound"),
            &Value::Null,
            "{celsius}: a value not in the language passes no bound"
        );
        assert_eq!(
            why(&after, "offset"),
            &Value::Null,
            "{celsius}: a print reads no text, so it names no offset"
        );
        assert_eq!(
            after.variable("errors").expect("`errors` is saved"),
            &Value::Number("0".to_string()),
            "{celsius}: a print raises nothing"
        );
    }
}

/// D4: a refusal is kept until the next print that names it writes its place,
/// which empties `why` again. Turns red if a print that fits leaves the refusal
/// of the one before it.
#[test]
fn a_print_that_fits_after_a_refusal_empties_the_refusal() {
    let mut engine = machine();
    print_reading(&mut engine, f64::NAN, "lab");
    let refused = saved(&engine);
    assert_eq!(
        text(&refused, "reading"),
        "unread",
        "the place it started with"
    );
    assert_eq!(
        why(&refused, "code"),
        &Value::Text("notInLanguage".to_string())
    );

    print_reading(&mut engine, -0.5, "lab");
    let printed = saved(&engine);
    assert_eq!(
        text(&printed, "reading"),
        r#"{"celsius":-0.5,"place":"lab"}"#
    );
    assert!(
        matches!(printed.variable("why"), Ok(Value::Null)),
        "the print that fitted emptied the refusal: {:?}",
        printed.variable("why")
    );
}
