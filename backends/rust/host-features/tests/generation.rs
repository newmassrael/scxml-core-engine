// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The world of the standard seam `sce:std/model/generation.scxml`
//! (docs/adr/0239) as the reference host answers its calls: what it admits,
//! what it sends and to whom, what it checks, and what it records. Every
//! provider here is scripted, so no test reaches a network.

use std::path::Path;
use std::sync::{Arc, Mutex};

use sce_rust_host_features::generation::{
    CallRecord, FieldMark, GenerationCall, GenerationHost, GenerationOutcome, GenerationProvider,
    InputSchema, ProviderAnswer, ProviderConfig, ProviderRefusal, ProviderRequest, ReceivedRequest,
    ScriptedGenerationProvider,
};

/// A scripted provider the test keeps a handle on, to read what it received.
#[derive(Clone)]
struct Shared(Arc<Mutex<ScriptedGenerationProvider>>);

impl Shared {
    fn answering(answers: impl IntoIterator<Item = ProviderAnswer>) -> Self {
        Self(Arc::new(Mutex::new(ScriptedGenerationProvider::new(
            answers,
        ))))
    }

    fn received(&self) -> Vec<ReceivedRequest> {
        self.0.lock().expect("the provider").received.clone()
    }
}

impl GenerationProvider for Shared {
    fn generate(&mut self, request: &ProviderRequest<'_>) -> ProviderAnswer {
        self.0.lock().expect("the provider").generate(request)
    }
}

/// No answer: a provider that is never reached, or one that is unreachable.
const NONE: [ProviderAnswer; 0] = [];

const DRAFT: &str = r#"{"summary":"Two deliveries late.","lines":2}"#;
const INPUT: &str = r#"{"deliveries":3,"late":2,"site":"North"}"#;

/// A host of one provider, `local`, answering `answers`, an input schema
/// `week_input` of three plain fields and one personal one (`manager`), a
/// schema `staff_input` that holds a secret, and an answer schema
/// `week_draft` whose values are the texts that start with `{"summary"`.
fn host(answers: impl IntoIterator<Item = ProviderAnswer>) -> (GenerationHost, Shared) {
    let provider = Shared::answering(answers);
    let mut host = GenerationHost::new();
    host.configure(
        ProviderConfig {
            id: "local".to_string(),
            model: "draft-7b".to_string(),
            model_version: "2026-11".to_string(),
            credential: "model-local-key".to_string(),
            input_max_bytes: 256,
        },
        Box::new(provider.clone()),
    );
    host.hold_input_schema(InputSchema {
        id: "week_input".to_string(),
        fields: vec![
            ("deliveries".to_string(), FieldMark::Plain),
            ("late".to_string(), FieldMark::Plain),
            ("site".to_string(), FieldMark::Plain),
            ("manager".to_string(), FieldMark::Personal),
        ],
        checker: Box::new(|text: &str| text.starts_with('{')),
    });
    host.hold_input_schema(InputSchema {
        id: "staff_input".to_string(),
        fields: vec![
            ("site".to_string(), FieldMark::Plain),
            ("pin".to_string(), FieldMark::Secret),
        ],
        checker: Box::new(|text: &str| text.starts_with('{')),
    });
    host.hold_answer_schema(
        "week_draft",
        Box::new(|text: &str| text.starts_with(r#"{"summary""#)),
    );
    (host, provider)
}

fn call(input: &str) -> GenerationCall<'_> {
    GenerationCall {
        provider: "local",
        instruction: "Summarise the week for the site manager.",
        input,
        input_schema: "week_input",
        answer_schema: "week_draft",
        max_tokens: 512,
        temperature_milli: 0,
        within_ms: 30_000,
    }
}

/// The seam's body over the host: admit, send, read what answered, and
/// check the answer before it is handed on. The outcome, the answer and
/// whether the input was sent.
fn generate(
    host: &mut GenerationHost,
    call: &GenerationCall<'_>,
) -> (GenerationOutcome, String, bool) {
    let admitted = host.admit(call);
    if admitted != GenerationOutcome::Answered {
        return (admitted, String::new(), false);
    }
    let sent = host.send(call);
    if sent != GenerationOutcome::Answered {
        return (sent, String::new(), true);
    }
    let answer = host.answer().to_string();
    if !host.check(call.answer_schema, &answer) {
        return (GenerationOutcome::SchemaNotMet, String::new(), true);
    }
    (GenerationOutcome::Answered, answer, true)
}

/// The Rust outcome is the document's, variant for variant and value for
/// value. Red if a variant of `generation_outcome.scxml` is renamed, added or
/// moved without the host's enumeration.
#[test]
fn the_outcome_is_the_documents() {
    let document = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../stdlib/model/generation_outcome.scxml"),
    )
    .expect("read the enumeration");
    let declared: Vec<(String, u8)> = document
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("<sce:variant name=\"")?;
            let (name, rest) = rest.split_once('"')?;
            let value = rest.split_once("value=\"")?.1.split_once('"')?.0;
            Some((name.to_string(), value.parse().expect("a value")))
        })
        .collect();
    let held: Vec<(String, u8)> = GenerationOutcome::ALL
        .iter()
        .map(|outcome| (outcome.name().to_string(), *outcome as u8))
        .collect();
    assert_eq!(declared, held);
}

/// An answer of the schema is answered, the provider received the
/// document's input and the credential's handle, and the record names the
/// fields that left and no value. Red if `send` hands the provider anything
/// but the call's input, if the record of a call holds the input's values,
/// or if `check` lets a text of the schema be refused.
#[test]
fn an_answer_of_the_schema_is_answered_and_what_left_is_recorded() {
    let (mut host, provider) = host([ProviderAnswer::Answered {
        text: DRAFT.to_string(),
        model_version: Some("2026-12".to_string()),
    }]);
    let (outcome, answer, sent) = generate(&mut host, &call(INPUT));
    assert_eq!(
        (outcome, answer.as_str(), sent),
        (GenerationOutcome::Answered, DRAFT, true)
    );
    assert_eq!(
        (host.model(), host.model_version()),
        ("draft-7b", "2026-12")
    );
    let received = provider.received();
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].input, INPUT);
    assert_eq!(received[0].credential, "model-local-key");
    assert_eq!(received[0].model, "draft-7b");
    assert_eq!(
        host.log(),
        [CallRecord {
            provider: "local".to_string(),
            model: "draft-7b".to_string(),
            model_version: "2026-12".to_string(),
            input_schema: "week_input".to_string(),
            fields: vec![
                "deliveries".to_string(),
                "late".to_string(),
                "site".to_string()
            ],
            sent: true,
            outcome: GenerationOutcome::Answered,
        }]
    );
    let written = format!("{:?}", host.log());
    assert!(
        !written.contains("North") && !written.contains("model-local-key"),
        "the record holds a value of the input or the credential: {written}"
    );
}

/// An answer that is no value of its schema is `schema_not_met`: it was
/// sent, the machine is handed no text, and the record says so. Red if
/// `check` admits a text its schema's checker refuses, or stops marking the
/// call's record.
#[test]
fn an_answer_off_its_schema_is_not_handed_on() {
    let (mut host, _) = host([ProviderAnswer::Answered {
        text: "Here is your summary!".to_string(),
        model_version: None,
    }]);
    let (outcome, answer, sent) = generate(&mut host, &call(INPUT));
    assert_eq!(
        (outcome, answer.as_str(), sent),
        (GenerationOutcome::SchemaNotMet, "", true)
    );
    assert_eq!(
        host.model_version(),
        "2026-11",
        "the configured version answers for a provider that names none"
    );
    assert_eq!(host.log()[0].outcome, GenerationOutcome::SchemaNotMet);
    assert_eq!(host.answer(), "", "no answer waits after its check");
}

/// What a provider says with U+0000 in it is held as no text of a document:
/// an answer with one is `schema_not_met` though its checker admits it, and a
/// version with one ends before it. Red if `check` hands a text with U+0000 on,
/// or if `held` stops cutting a text at its first U+0000.
#[test]
fn a_text_with_u0000_is_not_handed_on() {
    let (mut host, _) = host([ProviderAnswer::Answered {
        text: format!("{DRAFT}\0"),
        model_version: Some("2026-12\0rc".to_string()),
    }]);
    host.hold_answer_schema("week_draft", Box::new(|_| true));
    let (outcome, answer, sent) = generate(&mut host, &call(INPUT));
    assert_eq!(
        (outcome, answer.as_str(), sent),
        (GenerationOutcome::SchemaNotMet, "", true)
    );
    assert_eq!(host.model_version(), "2026-12");
    assert_eq!(host.log()[0].model_version, "2026-12");
    assert_eq!(host.log()[0].outcome, GenerationOutcome::SchemaNotMet);
}

/// Each bound of the parameters is `invalid_argument`, judged before the
/// provider is named, and nothing reaches the provider. Red if a bound of
/// `GenerationCall::within_bounds` is dropped.
#[test]
fn a_call_outside_its_bounds_sends_nothing() {
    let long_provider = "p".repeat(65);
    let long_instruction = "i".repeat(8193);
    let bent: Vec<GenerationCall<'_>> = vec![
        GenerationCall {
            provider: "",
            ..call(INPUT)
        },
        GenerationCall {
            provider: &long_provider,
            ..call(INPUT)
        },
        GenerationCall {
            instruction: "",
            ..call(INPUT)
        },
        GenerationCall {
            instruction: &long_instruction,
            ..call(INPUT)
        },
        GenerationCall {
            input: "",
            ..call(INPUT)
        },
        GenerationCall {
            input_schema: "",
            ..call(INPUT)
        },
        GenerationCall {
            answer_schema: "",
            ..call(INPUT)
        },
        GenerationCall {
            max_tokens: 0,
            ..call(INPUT)
        },
        GenerationCall {
            temperature_milli: 2001,
            ..call(INPUT)
        },
        GenerationCall {
            within_ms: 0,
            ..call(INPUT)
        },
        GenerationCall {
            within_ms: 600_001,
            ..call(INPUT)
        },
    ];
    for one in &bent {
        let (mut host, provider) = host(NONE);
        assert_eq!(
            generate(&mut host, one).0,
            GenerationOutcome::InvalidArgument,
            "{one:?}"
        );
        assert!(
            provider.received().is_empty(),
            "{one:?} reached the provider"
        );
        assert!(!host.log()[0].sent);
    }
    let (mut host, _) = host([ProviderAnswer::Answered {
        text: DRAFT.to_string(),
        model_version: None,
    }]);
    let edge = GenerationCall {
        temperature_milli: 2000,
        within_ms: 600_000,
        ..call(INPUT)
    };
    assert_eq!(
        generate(&mut host, &edge).0,
        GenerationOutcome::Answered,
        "the bounds themselves are kept"
    );
}

/// What the host refuses of its own sends nothing: a provider no
/// configuration names, a schema it does not hold, an input schema with a
/// secret field, an input that is no value of its schema or holds a member
/// the schema does not declare, and an input larger than the provider takes.
/// Red if `judge` lets any of them through, or answers `unknown_provider`
/// for a schema it does not hold.
#[test]
fn what_the_host_refuses_of_its_own_sends_nothing() {
    let large = format!(r#"{{"site":"{}"}}"#, "N".repeat(300));
    let cases: Vec<(GenerationCall<'_>, GenerationOutcome)> = vec![
        (
            GenerationCall {
                provider: "remote",
                ..call(INPUT)
            },
            GenerationOutcome::UnknownProvider,
        ),
        (
            GenerationCall {
                input_schema: "month_input",
                ..call(INPUT)
            },
            GenerationOutcome::InvalidArgument,
        ),
        (
            GenerationCall {
                answer_schema: "month_draft",
                ..call(INPUT)
            },
            GenerationOutcome::InvalidArgument,
        ),
        (
            GenerationCall {
                input_schema: "staff_input",
                ..call(r#"{"site":"North"}"#)
            },
            GenerationOutcome::InvalidArgument,
        ),
        (call("deliveries=3"), GenerationOutcome::InvalidArgument),
        (
            call(r#"{"site":"North","salary":1}"#),
            GenerationOutcome::InvalidArgument,
        ),
        (call(r#"["site"]"#), GenerationOutcome::InvalidArgument),
        (call(&large), GenerationOutcome::TooLarge),
    ];
    for (refused, outcome) in &cases {
        let (mut host, provider) = host(NONE);
        assert_eq!(
            generate(&mut host, refused),
            (*outcome, String::new(), false),
            "{refused:?}"
        );
        assert!(
            provider.received().is_empty(),
            "{refused:?} reached the provider"
        );
        assert_eq!(
            host.log(),
            [CallRecord {
                provider: refused.provider.to_string(),
                model: String::new(),
                model_version: String::new(),
                input_schema: refused.input_schema.to_string(),
                fields: Vec::new(),
                sent: false,
                outcome: *outcome,
            }]
        );
    }
}

/// A personal field leaves where the input schema holds it, and the record
/// names it. Red if `fields_of` drops a member of the input from the record.
#[test]
fn a_personal_field_that_left_is_named() {
    let (mut host, _) = host([ProviderAnswer::Answered {
        text: DRAFT.to_string(),
        model_version: None,
    }]);
    let input = r#"{"site":"North","manager":"A. Person"}"#;
    assert_eq!(
        generate(&mut host, &call(input)).0,
        GenerationOutcome::Answered
    );
    assert_eq!(host.log()[0].fields, ["manager", "site"]);
}

/// Each refusal of a provider is its outcome, sent, with no answer. Red if
/// `ProviderRefusal::outcome` maps one onto another.
#[test]
fn a_refusal_of_the_provider_is_its_outcome() {
    let refusals = [
        (ProviderRefusal::Busy, GenerationOutcome::Busy),
        (ProviderRefusal::TooLarge, GenerationOutcome::TooLarge),
        (ProviderRefusal::TimedOut, GenerationOutcome::TimedOut),
        (
            ProviderRefusal::Unreachable,
            GenerationOutcome::ProviderUnreachable,
        ),
        (ProviderRefusal::Refused, GenerationOutcome::ProviderRefused),
    ];
    for (refusal, outcome) in refusals {
        let (mut host, provider) = host([ProviderAnswer::Refused(refusal)]);
        assert_eq!(
            generate(&mut host, &call(INPUT)),
            (outcome, String::new(), true)
        );
        assert_eq!(provider.received().len(), 1);
        let record = &host.log()[0];
        assert!(record.sent && record.outcome == outcome, "{record:?}");
        assert_eq!(host.answer(), "");
    }
}

/// An answer past the record's bound is `too_large` and never cut. Red if
/// `send` hands on a text of more than 4096 bytes.
#[test]
fn an_answer_past_its_bound_is_too_large() {
    let (mut host, _) = host([ProviderAnswer::Answered {
        text: format!(r#"{{"summary":"{}"}}"#, "x".repeat(4096)),
        model_version: None,
    }]);
    assert_eq!(
        generate(&mut host, &call(INPUT)),
        (GenerationOutcome::TooLarge, String::new(), true)
    );
}

/// A send that no admission came before sends nothing, and an admission
/// is spent by the one send after it. Red if `send` stops taking the
/// admission it sends under.
#[test]
fn a_send_needs_its_own_admission() {
    let (mut host, provider) = host([
        ProviderAnswer::Answered {
            text: DRAFT.to_string(),
            model_version: None,
        },
        ProviderAnswer::Answered {
            text: DRAFT.to_string(),
            model_version: None,
        },
    ]);
    assert_eq!(host.send(&call(INPUT)), GenerationOutcome::InvalidArgument);
    assert!(provider.received().is_empty());
    assert_eq!(host.admit(&call(INPUT)), GenerationOutcome::Answered);
    assert_eq!(host.send(&call(INPUT)), GenerationOutcome::Answered);
    assert_eq!(host.send(&call(INPUT)), GenerationOutcome::InvalidArgument);
    assert_eq!(provider.received().len(), 1);
}

/// A provider with nothing left to answer is unreachable. Red if the
/// scripted provider answers past its script.
#[test]
fn a_script_that_ran_out_is_unreachable() {
    let (mut host, _) = host(NONE);
    assert_eq!(
        generate(&mut host, &call(INPUT)),
        (GenerationOutcome::ProviderUnreachable, String::new(), true)
    );
}
