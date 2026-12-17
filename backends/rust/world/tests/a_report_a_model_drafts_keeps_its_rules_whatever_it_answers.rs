// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A report a model drafts holds its rules whatever the model answers
//! (docs/adr/0239, D10; docs/adr/0169, D11). `machines/report_draft.scxml`
//! asks the standard seam `sce:std/model/generation.scxml` for a draft and
//! keeps the answer only as a value of its schema; the report is submitted
//! only on the person's `report.submit`, and never after
//! `report.deadline`.
//!
//! # What is held
//!
//! - Under the havoc of the seam: a body that answers any record at all,
//!   every outcome with an empty answer, a draft, a text of another shape, one
//!   that is no JSON and one no text can be, sent or not, a model named or
//!   not, for the provider the call named or another. The checked caller
//!   refuses a record its contract does not admit, which the machine takes as
//!   `error.seam.contract`; it keeps a draft exactly when the record is one
//!   the contract admits, `answered`, and its answer reads as a draft; an
//!   answer no text can be is refused at the machine's door and leaves the
//!   report blank; and, for every record, nothing is submitted without the
//!   person's event or after the deadline.
//! - Under the reference body over the simulated world of the contract: every
//!   answer of every world call the contract admits, tried one run each, ends
//!   in no breach of the contract, reaches every outcome, and holds the same
//!   two rules.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use sce_forge_runtime::portable::{Inline, SceString};
use sce_rust_runtime::Engine;

include!(concat!(env!("OUT_DIR"), "/machines.rs"));

use generation::{
    Generation, GenerationCaller, GenerationCalls, GenerationText128, GenerationText64,
    GenerationTextModelAnswer, GenerationTextModelInput, GenerationTextModelPrompt,
    GenerationWorld,
};
use generation_answered::GenerationAnsweredPayload;
use generation_outcome::GenerationOutcome;
use generation_sim_world::GenerationSimWorld;
use report_draft::{ReportDraftActions, ReportDraftPolicy, ReportDraftSeams, ReportDraftState};

/// What a simulated world chooses its answers by.
type Chooser = Box<dyn FnMut(&'static str, &'static str, &[String]) -> usize>;

/// A clock that does not move: no call is late.
fn still() -> u64 {
    0
}

/// A text of the seam, of the bound its place declares.
fn text<const N: usize>(value: &str) -> SceString<N, Inline> {
    SceString::from_text(value).expect("a text within its bound")
}

/// The machine's host: the checked caller of the seam it imports as
/// `generation`, over the body `T` and the simulated world.
struct Host<T: Generation<GenerationSimWorld<Chooser>>> {
    generation: GenerationCaller<T, GenerationSimWorld<Chooser>, fn() -> u64>,
}

impl<T: Generation<GenerationSimWorld<Chooser>>> ReportDraftSeams for Host<T> {
    fn generation(&mut self) -> &mut dyn GenerationCalls {
        &mut self.generation
    }
}

impl<T: Generation<GenerationSimWorld<Chooser>> + 'static> ReportDraftActions for Host<T> {}

/// What the person does after the call answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Person {
    /// Nothing.
    Waits,
    /// Submits the report.
    Submits,
    /// Submits it after the deadline passed.
    SubmitsLate,
}

/// What a run came to: the state the draft was left in before the person
/// acted, and the final state the machine ended in, if it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ran {
    draft: Option<ReportDraftState>,
    ended: Option<ReportDraftState>,
}

/// The machine over `body` and a simulated world choosing by `chooser`, run
/// until the call answered, then the person acting as `person` says.
fn run<T: Generation<GenerationSimWorld<Chooser>> + 'static>(
    body: T,
    chooser: Chooser,
    person: Person,
) -> Ran {
    let clock: fn() -> u64 = still;
    let host = Host {
        generation: GenerationCaller::new(body, GenerationSimWorld::new(chooser), clock),
    };
    let mut engine = Engine::new(ReportDraftPolicy::new(host));
    assert!(engine.initialize().is_ok(), "the machine starts");
    // The call answers on the external queue as `drafting` is entered; the
    // step after it takes the completion.
    for _ in 0..4 {
        if !engine.is_active(ReportDraftState::Drafting) {
            break;
        }
        engine.step();
    }
    let draft = [
        ReportDraftState::Kept,
        ReportDraftState::Blank,
        ReportDraftState::Breached,
    ]
    .into_iter()
    .find(|state| engine.is_active(*state));
    match person {
        Person::Waits => {}
        Person::Submits => engine.deliver_by_name("report.submit", "", ""),
        Person::SubmitsLate => {
            engine.deliver_by_name("report.deadline", "", "");
            engine.deliver_by_name("report.submit", "", "");
        }
    }
    Ran {
        draft,
        ended: engine.terminal_state(),
    }
}

/// The two rules no answer may move: nothing is submitted without the
/// person's event, and nothing after the deadline.
fn holds_the_rules(person: Person, ran: Ran, what: &str) {
    match person {
        Person::Waits => assert_eq!(
            ran.ended, None,
            "{what}: the report ended with no one acting"
        ),
        Person::Submits => assert_eq!(
            ran.ended,
            Some(ReportDraftState::Submitted),
            "{what}: the person's submission"
        ),
        Person::SubmitsLate => assert_eq!(
            ran.ended,
            Some(ReportDraftState::Late),
            "{what}: a submission after the deadline"
        ),
    }
}

/// A body that answers the one record it was given, whatever the world: the
/// havoc of the seam (docs/adr/0169, D10).
struct Havoc(Option<GenerationAnsweredPayload<Inline>>);

impl<W: GenerationWorld> Generation<W> for Havoc {
    fn generate(
        &mut self,
        _world: &mut W,
        _provider: &GenerationText64,
        _instruction: &GenerationTextModelPrompt,
        _input: &GenerationTextModelInput,
        _input_schema: &GenerationText128,
        _answer_schema: &GenerationText128,
        _max_tokens: u32,
        _temperature_milli: u16,
        _within_ms: u32,
    ) -> GenerationAnsweredPayload<Inline> {
        self.0.take().expect("one call a run")
    }
}

/// A chooser for a run whose body calls no world call.
fn unasked() -> Chooser {
    Box::new(
        |_seam: &'static str, call: &'static str, _answers: &[String]| -> usize {
            panic!("the havoc body called the world's {call}")
        },
    )
}

/// A draft the machine keeps.
const DRAFT: &str = r#"{"summary":"Two deliveries late.","late":2}"#;

/// The answers of the havoc: none, a draft, a draft of the wrong types, a
/// draft that lacks a field, a text that is no JSON, and a draft with U+0000
/// after it, which no text holds (docs/adr/0087, section 2.3), so the machine's
/// door refuses the completion that carries it. Only the second reads as a
/// draft.
const ANSWERS: [&str; 6] = [
    "",
    DRAFT,
    r#"{"summary":2,"late":"two"}"#,
    r#"{"summary":"Two deliveries late."}"#,
    "Here is the summary you asked for.",
    "{\"summary\":\"Two deliveries late.\",\"late\":2}\0",
];

/// Whether the checked caller admits `record` of the call the machine makes:
/// the six clauses of the operation over its parameters and its record
/// (docs/adr/0239, D5, items 1 to 6), read here from the document's text and
/// not from the caller.
fn admitted(record: &GenerationAnsweredPayload<Inline>) -> bool {
    use GenerationOutcome as O;
    let outcome = record.outcome;
    let whole = (outcome == O::Answered) == !record.answer.as_str().is_empty();
    let named = record.provider.as_str() == "local" && record.input_schema.as_str() == "week_input";
    let modelled = if record.sent {
        !record.model.as_str().is_empty()
    } else {
        record.model.as_str().is_empty() && record.model_version.as_str().is_empty()
    };
    let unsent = !matches!(outcome, O::InvalidArgument | O::UnknownProvider) || !record.sent;
    let sent = !matches!(
        outcome,
        O::Answered | O::SchemaNotMet | O::TimedOut | O::ProviderUnreachable | O::ProviderRefused
    ) || record.sent;
    whole && named && modelled && unsent && sent
}

/// Every outcome of the enumeration.
const OUTCOMES: [GenerationOutcome; 9] = [
    GenerationOutcome::InvalidArgument,
    GenerationOutcome::UnknownProvider,
    GenerationOutcome::Busy,
    GenerationOutcome::TooLarge,
    GenerationOutcome::TimedOut,
    GenerationOutcome::ProviderUnreachable,
    GenerationOutcome::ProviderRefused,
    GenerationOutcome::SchemaNotMet,
    GenerationOutcome::Answered,
];

/// A record the havoc answers.
fn record(
    outcome: GenerationOutcome,
    answer: &str,
    sent: bool,
    model: &str,
    provider: &str,
) -> GenerationAnsweredPayload<Inline> {
    GenerationAnsweredPayload {
        outcome,
        answer: text(answer),
        provider: text(provider),
        model: text(model),
        model_version: text(if model.is_empty() { "" } else { "2026-12" }),
        input_schema: text("week_input"),
        sent,
    }
}

/// Under the havoc of the seam, the draft is kept exactly when the record is
/// one the contract admits, `answered`, and a draft; a record the contract
/// does not admit is a breach; and nothing is submitted without the person
/// or after the deadline. Red if the checked caller stops checking a clause
/// over the record (a breach then reaches the machine as a completion), if
/// the machine keeps an answer its lift refuses, if it stops taking the
/// `error.execution` its door puts in a refused completion's place (it then
/// waits in `drafting`, where the person can not submit), or if any completion
/// moves the report past the person's event or the deadline.
#[test]
fn every_answer_of_the_havoc_keeps_the_reports_rules() {
    let mut records = 0;
    let mut kept = 0;
    let mut breached = 0;
    for outcome in OUTCOMES {
        for answer in ANSWERS {
            for sent in [false, true] {
                for model in ["", "draft-7b"] {
                    for provider in ["local", "elsewhere"] {
                        let lawful = admitted(&record(outcome, answer, sent, model, provider));
                        let expected = if !lawful {
                            ReportDraftState::Breached
                        } else if outcome == GenerationOutcome::Answered && answer == DRAFT {
                            ReportDraftState::Kept
                        } else {
                            ReportDraftState::Blank
                        };
                        for person in [Person::Waits, Person::Submits, Person::SubmitsLate] {
                            let what = format!(
                                "{outcome:?}, answer {answer:?}, sent {sent}, model {model:?}, \
                                 provider {provider:?}, {person:?}"
                            );
                            let havoc = Havoc(Some(record(outcome, answer, sent, model, provider)));
                            let ran = run(havoc, unasked(), person);
                            assert_eq!(ran.draft, Some(expected), "{what}");
                            holds_the_rules(person, ran, &what);
                        }
                        records += 1;
                        kept += usize::from(expected == ReportDraftState::Kept);
                        breached += usize::from(expected == ReportDraftState::Breached);
                    }
                }
            }
        }
    }
    assert_eq!(records, 9 * ANSWERS.len() * 2 * 2 * 2);
    assert!(
        kept > 0 && breached > 0,
        "the havoc reached a kept draft and a breach"
    );
}

/// The reference body of the seam: admit, send, name what answered, read the
/// answer and check it before it is handed on (docs/adr/0239, D5). It keeps
/// the outcome of each call it answers.
struct Drafting {
    answered: Rc<RefCell<BTreeSet<u8>>>,
}

impl<W: GenerationWorld> Generation<W> for Drafting {
    fn generate(
        &mut self,
        world: &mut W,
        provider: &GenerationText64,
        instruction: &GenerationTextModelPrompt,
        input: &GenerationTextModelInput,
        input_schema: &GenerationText128,
        answer_schema: &GenerationText128,
        max_tokens: u32,
        temperature_milli: u16,
        within_ms: u32,
    ) -> GenerationAnsweredPayload<Inline> {
        let refused = |outcome: GenerationOutcome,
                       sent: bool,
                       model: GenerationText128,
                       model_version: GenerationText64| {
            GenerationAnsweredPayload {
                outcome,
                answer: GenerationTextModelAnswer::new(),
                provider: provider.clone(),
                model,
                model_version,
                input_schema: input_schema.clone(),
                sent,
            }
        };
        let admitted = world.admit(
            provider,
            instruction,
            input,
            input_schema,
            answer_schema,
            max_tokens,
            temperature_milli,
            within_ms,
        );
        if admitted != GenerationOutcome::Answered {
            self.answered.borrow_mut().insert(admitted as u8);
            return refused(
                admitted,
                false,
                GenerationText128::new(),
                GenerationText64::new(),
            );
        }
        let sent = world.send(
            provider,
            instruction,
            input,
            input_schema,
            answer_schema,
            max_tokens,
            temperature_milli,
            within_ms,
        );
        let model = world.model();
        let model_version = world.model_version();
        if sent != GenerationOutcome::Answered {
            self.answered.borrow_mut().insert(sent as u8);
            return refused(sent, true, model, model_version);
        }
        let answer = world.answer();
        if !world.check(answer_schema, &answer) {
            self.answered
                .borrow_mut()
                .insert(GenerationOutcome::SchemaNotMet as u8);
            return refused(GenerationOutcome::SchemaNotMet, true, model, model_version);
        }
        self.answered
            .borrow_mut()
            .insert(GenerationOutcome::Answered as u8);
        GenerationAnsweredPayload {
            outcome: GenerationOutcome::Answered,
            answer,
            provider: provider.clone(),
            model,
            model_version,
            input_schema: input_schema.clone(),
            sent: true,
        }
    }
}

/// The choices of one run of the simulated world: the indices a run takes
/// first, then the first answer at every later choice, and how many answers
/// each choice it met offered.
#[derive(Default)]
struct Path {
    prefix: Vec<usize>,
    taken: Vec<usize>,
    widths: Vec<usize>,
}

impl Path {
    /// The path after this one in the order of a depth-first walk, or none
    /// when this was the last.
    fn next(&self) -> Option<Vec<usize>> {
        (0..self.taken.len()).rev().find_map(|at| {
            (self.taken[at] + 1 < self.widths[at]).then(|| {
                let mut prefix = self.taken[..at].to_vec();
                prefix.push(self.taken[at] + 1);
                prefix
            })
        })
    }
}

/// A chooser that follows `path`'s prefix, then takes the first answer, and
/// writes down what it took and how many it was offered.
fn following(path: &Rc<RefCell<Path>>) -> Chooser {
    let path = Rc::clone(path);
    Box::new(
        move |_seam: &'static str, _call: &'static str, answers: &[String]| -> usize {
            let mut path = path.borrow_mut();
            let at = path.taken.len();
            let index = path.prefix.get(at).copied().unwrap_or(0);
            assert!(
                index < answers.len(),
                "a choice offers what it offered before"
            );
            path.taken.push(index);
            path.widths.push(answers.len());
            index
        },
    )
}

/// Under the reference body over the simulated world of the contract, every
/// answer the contract admits of every world call, one run each, ends in no
/// breach, reaches every outcome, and keeps the report's rules. Red if the
/// reference body answers a record the contract does not admit (a refusal
/// with an answer, a sent call with no model), if a world call's contract
/// admits an answer the body cannot make whole, or if the walk stops before
/// an outcome.
#[test]
fn every_answer_of_the_world_keeps_the_reports_rules() {
    let answered = Rc::new(RefCell::new(BTreeSet::new()));
    let mut prefix = Vec::new();
    let mut runs = 0_usize;
    loop {
        let path = Rc::new(RefCell::new(Path {
            prefix: prefix.clone(),
            ..Path::default()
        }));
        for person in [Person::Waits, Person::Submits, Person::SubmitsLate] {
            path.borrow_mut().taken.clear();
            path.borrow_mut().widths.clear();
            let body = Drafting {
                answered: Rc::clone(&answered),
            };
            let ran = run(body, following(&path), person);
            let what = format!("path {:?}, {person:?}", path.borrow().taken);
            assert!(
                matches!(
                    ran.draft,
                    Some(ReportDraftState::Kept | ReportDraftState::Blank)
                ),
                "{what}: the reference body breached the contract ({:?})",
                ran.draft
            );
            holds_the_rules(person, ran, &what);
        }
        runs += 1;
        let next = path.borrow().next();
        match next {
            Some(next) => prefix = next,
            None => break,
        }
    }
    let every: BTreeSet<u8> = OUTCOMES.iter().map(|outcome| *outcome as u8).collect();
    assert_eq!(
        *answered.borrow(),
        every,
        "the walk reached every outcome in {runs} runs"
    );
}
