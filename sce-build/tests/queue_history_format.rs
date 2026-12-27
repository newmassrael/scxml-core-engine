//! The JSON form of a queue history and the command that judges it (SCE
//! Protocol-Synthesis RFC §synth-5-P, verification layer 2).
//!
//! The checker is one search written once; what each backend adds is a stress
//! run that writes its observations in this form. So the form is held from
//! both sides here: the real `sce-codegen check-queue-history` judges every
//! fixture history by the name the fixture carries, the schema that documents
//! the form accepts exactly the histories the reader accepts, and a history
//! written by the reader's own writer reads back the same.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sce_build::queue_history::{
    check, Call, EmptyPops, History, OnFull, Operation, Outcome, Refusal, Verdict,
    HISTORY_FORMAT_VERSION,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

fn histories_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/queue_histories")
}

fn fixtures() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(histories_dir())
        .expect("the history fixtures exist")
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    files
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .expect("a UTF-8 file name")
        .to_string()
}

fn judge(files: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("check-queue-history")
        .args(files)
        .output()
        .expect("run sce-codegen check-queue-history")
}

/// What a fixture's name says the judgement is: the prefix, and a phrase the
/// refusal must contain.
fn expectation(name: &str) -> Option<&'static str> {
    if name.starts_with("linearizable_") {
        None
    } else if name.starts_with("not_linearizable_") {
        Some("is not linearizable")
    } else if name.starts_with("malformed_") {
        Some("cannot have come from a run")
    } else if name == "not_a_history_unknown_field.json" {
        Some("not a queue history")
    } else if name == "not_a_history_push_without_a_value.json" {
        Some("participants[0][0]: a push names the value it pushed")
    } else if name == "not_a_history_a_participant_that_is_null.json" {
        // A participant that made no attempt is an empty list. `null` is what a
        // nil slice becomes in a language that has one, and the format refuses
        // it rather than guessing it meant the empty list.
        Some("not a queue history")
    } else if name.starts_with("not_a_history_") {
        panic!("{name} states no phrase its refusal must carry")
    } else if name == "records_no_operation.json" {
        Some("records no operation")
    } else {
        panic!("{name} carries no prefix that says how it is judged")
    }
}

#[test]
fn every_fixture_is_judged_as_its_name_says() {
    let files = fixtures();
    assert!(
        files.len() >= 9,
        "the fixtures are the checker's own tests; only {} are here",
        files.len()
    );
    for file in &files {
        let name = name_of(file);
        let run = judge(&[file.as_path()]);
        let stdout = String::from_utf8_lossy(&run.stdout);
        match expectation(&name) {
            None => {
                assert!(
                    run.status.success(),
                    "{name} should be linearizable: {stdout}"
                );
                assert!(stdout.starts_with("ok   "), "{name}: {stdout}");
            }
            Some(phrase) => {
                assert!(!run.status.success(), "{name} should be refused: {stdout}");
                assert!(
                    stdout.starts_with("FAIL ") && stdout.contains(phrase),
                    "{name} should say {phrase:?}: {stdout}"
                );
            }
        }
    }
}

/// Every file is judged and a line printed for each, then the command fails:
/// a run that wrote six histories and broke two says which two.
#[test]
fn a_command_over_many_files_says_which_failed() {
    let dir = histories_dir();
    let good = dir.join("linearizable_sequential.json");
    let bad = dir.join("not_linearizable_order.json");
    let run = judge(&[bad.as_path(), good.as_path()]);
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        !run.status.success(),
        "one refused history fails the command"
    );
    assert!(
        stdout.contains("FAIL ") && stdout.contains("not_linearizable_order.json"),
        "{stdout}"
    );
    assert!(
        stdout.contains("ok   ") && stdout.contains("linearizable_sequential.json"),
        "the good history after a bad one is still judged: {stdout}"
    );
}

#[test]
fn a_file_that_cannot_be_read_fails_the_command() {
    let missing = histories_dir().join("there_is_no_such_history.json");
    let run = judge(&[missing.as_path()]);
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(!run.status.success());
    assert!(
        stdout.contains("FAIL ") && stdout.contains("cannot be read"),
        "{stdout}"
    );
}

/// The schema is as strict as the reader. A history the reader takes
/// validates against it, and one the reader refuses for its shape does not;
/// were it laxer, a backend could write what the schema allows and the
/// checker would refuse, and were it stricter, the schema would turn away
/// histories that are judged.
#[test]
fn the_schema_accepts_what_the_reader_accepts() {
    let schema: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            repo_root().join("tests/forge/conformance/queue_history.schema.json"),
        )
        .expect("read the schema"),
    )
    .expect("the schema is JSON");
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema)
        .expect("the schema compiles");

    for file in fixtures() {
        let name = name_of(&file);
        let text = std::fs::read_to_string(&file).expect("read the fixture");
        let document: serde_json::Value = serde_json::from_str(&text).expect("the fixture is JSON");
        let valid = validator.validate(&document).is_ok();
        let reader_takes_it = History::from_json(&text).is_ok();
        assert_eq!(
            valid, reader_takes_it,
            "{name}: the schema says {valid}, the reader says {reader_takes_it}"
        );
    }
}

fn op(call: Call, outcome: Outcome, invoked: u64, returned: u64) -> Operation {
    Operation {
        call,
        outcome,
        invoked,
        returned,
    }
}

/// What the writer writes, the reader reads back, including values beyond
/// 2^53 that a writer in a language with doubles would lose.
#[test]
fn a_written_history_reads_back_the_same() {
    let big = (1u64 << 60) + 7;
    let history = History {
        capacity: 3,
        refusal: Refusal::WhileSlotsAreHeld,
        on_full: OnFull::Refuse,
        closable: false,
        drained: None,
        empty_pops: EmptyPops::WhileAPushIsInFlight,
        participants: vec![
            vec![
                op(Call::Push(big), Outcome::Pushed, 1, 2),
                op(Call::Push(2), Outcome::Full, 3, 4),
            ],
            vec![
                op(Call::Pop, Outcome::Popped(big), 5, 6),
                op(Call::Pop, Outcome::Empty, 7, 8),
            ],
        ],
    };
    let written = history.to_json();
    let read = History::from_json(&written).expect("the writer's output reads");
    assert_eq!(
        read.to_json(),
        written,
        "writing what was read gives the same text"
    );
    assert_eq!(read.capacity, 3);
    assert_eq!(read.refusal, Refusal::WhileSlotsAreHeld);
    assert_eq!(read.empty_pops, EmptyPops::WhileAPushIsInFlight);
    assert_eq!(read.participants[0][0].call, Call::Push(big));
    assert_eq!(read.participants[1][0].outcome, Outcome::Popped(big));
    assert_eq!(check(&read), check(&history));
}

fn refused(text: &str) -> String {
    History::from_json(text)
        .expect_err("the reader refuses this document")
        .to_string()
}

fn document(operation: &str) -> String {
    format!(
        r#"{{"version":1,"capacity":2,"refusal":"at-capacity","participants":[[{operation}]]}}"#
    )
}

#[test]
fn the_reader_refuses_what_is_not_the_form() {
    assert!(refused("not json").contains("not a queue history"));
    assert!(
        refused(r#"{"version":2,"capacity":2,"refusal":"at-capacity","participants":[]}"#)
            .contains(&format!(
                "is not the version this reader reads ({HISTORY_FORMAT_VERSION})"
            ))
    );
    assert!(refused(r#"{"version":1,"capacity":2,"participants":[]}"#).contains("refusal"));
    assert!(
        refused(r#"{"version":1,"capacity":2,"refusal":"sometimes","participants":[]}"#)
            .contains("not a queue history")
    );
    // An operation that cannot be one, each with the place it is at.
    assert!(refused(&document(
        r#"{"call":"push","outcome":"pushed","invoked":1,"returned":2}"#
    ))
    .contains("participants[0][0]: a push names the value it pushed"));
    // One that never returned has no form.
    assert!(
        refused(&document(r#"{"call":"pop","outcome":"empty","invoked":1}"#)).contains("returned")
    );
    assert!(refused(&document(
        r#"{"call":"push","value":1,"outcome":"popped","invoked":1,"returned":2}"#
    ))
    .contains("a push is pushed, full, dropped, evicted or closed"));
    assert!(refused(&document(
        r#"{"call":"pop","outcome":"popped","invoked":1,"returned":2}"#
    ))
    .contains("a pop that popped names the value it returned"));
    assert!(refused(&document(
        r#"{"call":"pop","value":1,"outcome":"empty","invoked":1,"returned":2}"#
    ))
    .contains("a pop that found the queue empty names no value"));
    assert!(refused(&document(
        r#"{"call":"pop","value":1,"outcome":"pushed","invoked":1,"returned":2}"#
    ))
    .contains("a pop is popped, empty or closed"));
    assert!(
        refused(&document(
            r#"{"call":"push","value":-1,"outcome":"pushed","invoked":1,"returned":2}"#
        ))
        .contains("not a queue history"),
        "a negative value is not a value"
    );
}

/// The checker still says what it said in the crate it lived in: the
/// histories its own layer-2 tests built by hand are judged the same way.
#[test]
fn the_checker_judges_a_hand_built_history_as_before() {
    let ok = History {
        capacity: 1,
        refusal: Refusal::AtCapacity,
        on_full: OnFull::Refuse,
        closable: false,
        drained: None,
        empty_pops: EmptyPops::Exact,
        participants: vec![vec![
            op(Call::Push(1), Outcome::Pushed, 1, 2),
            op(Call::Pop, Outcome::Popped(1), 3, 4),
        ]],
    };
    assert_eq!(check(&ok), Verdict::Linearizable);
    let lost = History {
        capacity: 1,
        refusal: Refusal::AtCapacity,
        on_full: OnFull::Refuse,
        closable: false,
        drained: None,
        empty_pops: EmptyPops::Exact,
        participants: vec![vec![
            op(Call::Push(1), Outcome::Pushed, 1, 2),
            op(Call::Pop, Outcome::Empty, 3, 4),
        ]],
    };
    assert!(matches!(check(&lost), Verdict::NotLinearizable { .. }));
}

/// A pop that answers empty while a push is in flight is the Vyukov list's
/// blocking window, and only the history that says so excuses it: under the
/// sequential queue's rule the same observations are a violation.
#[test]
fn an_empty_pop_a_push_in_flight_explains_is_excused_only_when_the_history_says_so() {
    let observed = |empty_pops| History {
        capacity: 4,
        refusal: Refusal::AtCapacity,
        on_full: OnFull::Refuse,
        closable: false,
        drained: None,
        empty_pops,
        participants: vec![
            // Stalled between its two steps: still in flight when the others ran.
            vec![op(Call::Push(1), Outcome::Pushed, 1, 10)],
            // Completed, and hidden behind the stalled one.
            vec![op(Call::Push(2), Outcome::Pushed, 2, 3)],
            vec![
                op(Call::Pop, Outcome::Empty, 4, 5),
                op(Call::Pop, Outcome::Popped(1), 11, 12),
                op(Call::Pop, Outcome::Popped(2), 13, 14),
            ],
        ],
    };
    // Push 2 completed before the pop began, so an exact queue held it.
    assert!(matches!(
        check(&observed(EmptyPops::Exact)),
        Verdict::NotLinearizable { .. }
    ));
    assert_eq!(
        check(&observed(EmptyPops::WhileAPushIsInFlight)),
        Verdict::Linearizable
    );
    // The excuse is a push in flight, not any empty answer: with every push done
    // before the pop began there is nothing to blame.
    let nothing_in_flight = History {
        capacity: 4,
        refusal: Refusal::AtCapacity,
        on_full: OnFull::Refuse,
        closable: false,
        drained: None,
        empty_pops: EmptyPops::WhileAPushIsInFlight,
        participants: vec![vec![
            op(Call::Push(1), Outcome::Pushed, 1, 2),
            op(Call::Pop, Outcome::Empty, 3, 4),
        ]],
    };
    assert!(matches!(
        check(&nothing_in_flight),
        Verdict::NotLinearizable { .. }
    ));
}

/// Two producers whose pushes overlap their neighbours' all along, popped after
/// the last push in one order. The queue's capacity bounds nothing here (the
/// intrusive list's histories name the node count), so a search that places
/// overlapping pushes in either order and learns the order only when the pops are
/// reached has about 2^30 queues to try. The pops fix the order of the pushes,
/// because a pop that returned before another began took the earlier value, and
/// a search that uses that finishes at once.
#[test]
fn pops_that_return_in_order_fix_the_order_of_overlapping_pushes() {
    const PER_PRODUCER: u64 = 30;
    let mut a = Vec::new();
    let mut b = Vec::new();
    let mut pops = Vec::new();
    for i in 0..PER_PRODUCER {
        a.push(op(
            Call::Push(2 * i),
            Outcome::Pushed,
            10 * i + 1,
            10 * i + 9,
        ));
        b.push(op(
            Call::Push(2 * i + 1),
            Outcome::Pushed,
            10 * i + 6,
            10 * i + 14,
        ));
    }
    let after = 10 * PER_PRODUCER + 20;
    for value in 0..2 * PER_PRODUCER {
        pops.push(op(
            Call::Pop,
            Outcome::Popped(value),
            after + 4 * value,
            after + 4 * value + 2,
        ));
    }
    let history = History {
        capacity: 2 * PER_PRODUCER as usize,
        refusal: Refusal::AtCapacity,
        on_full: OnFull::Refuse,
        closable: false,
        drained: None,
        empty_pops: EmptyPops::Exact,
        participants: vec![a, b, pops],
    };
    assert_eq!(check(&history), Verdict::Linearizable);

    // Two values swapped across pushes that do not overlap (10 returned before 14
    // was invoked) are still refused.
    let mut swapped = history;
    let pops = &mut swapped.participants[2];
    pops[10].outcome = Outcome::Popped(14);
    pops[14].outcome = Outcome::Popped(10);
    assert!(matches!(check(&swapped), Verdict::NotLinearizable { .. }));
}

/// A history of a queue under `on_full`, closable or not, with no drain.
fn under(
    on_full: OnFull,
    closable: bool,
    capacity: usize,
    participants: Vec<Vec<Operation>>,
) -> History {
    History {
        capacity,
        refusal: Refusal::AtCapacity,
        on_full,
        closable,
        drained: None,
        empty_pops: EmptyPops::Exact,
        participants,
    }
}

fn refused_by_the_search(history: &History) -> bool {
    matches!(check(history), Verdict::NotLinearizable { .. })
}

/// ADR 0157 D1's table, run in one participant: an evicting push hands back the
/// oldest and counts it, a dropping push hands back its own value and counts it,
/// a close is answered by every later push, and a pop tells empty from closed.
#[test]
fn each_policy_and_a_close_are_judged_by_the_table() {
    let evicting = under(
        OnFull::EvictOldest,
        true,
        2,
        vec![vec![
            op(Call::Push(1), Outcome::Pushed, 1, 2),
            op(Call::Push(2), Outcome::Pushed, 3, 4),
            op(Call::Push(3), Outcome::Evicted(1), 5, 6),
            op(Call::Lost, Outcome::Lost(1), 7, 8),
            op(Call::Close, Outcome::Done, 9, 10),
            op(Call::Push(4), Outcome::Closed, 11, 12),
            op(Call::Pop, Outcome::Popped(2), 13, 14),
            op(Call::Pop, Outcome::Popped(3), 15, 16),
            op(Call::Pop, Outcome::Closed, 17, 18),
            op(Call::Close, Outcome::Done, 19, 20),
        ]],
    );
    assert_eq!(check(&evicting), Verdict::Linearizable);

    let dropping = under(
        OnFull::DropNewest,
        false,
        1,
        vec![vec![
            op(Call::Push(1), Outcome::Pushed, 1, 2),
            op(Call::Push(2), Outcome::Dropped, 3, 4),
            op(Call::Push(3), Outcome::Dropped, 5, 6),
            op(Call::Lost, Outcome::Lost(2), 7, 8),
            op(Call::Pop, Outcome::Popped(1), 9, 10),
            op(Call::Pop, Outcome::Empty, 11, 12),
        ]],
    );
    assert_eq!(check(&dropping), Verdict::Linearizable);

    // A drop below the capacity is no drop of an exact queue.
    let early_drop = under(
        OnFull::DropNewest,
        false,
        2,
        vec![vec![
            op(Call::Push(1), Outcome::Pushed, 1, 2),
            op(Call::Push(2), Outcome::Dropped, 3, 4),
        ]],
    );
    assert!(refused_by_the_search(&early_drop));
}

/// An outcome the queue's type has no arm for is not judged at all: the history
/// cannot have come from a run of that queue (ADR 0157 D1, "The outcome type is
/// the policy's").
#[test]
fn an_outcome_the_queues_type_has_no_arm_for_is_malformed() {
    let one = |call, outcome| vec![vec![op(call, outcome, 1, 2)]];
    let cases = [
        under(
            OnFull::Refuse,
            false,
            1,
            one(Call::Push(1), Outcome::Dropped),
        ),
        under(
            OnFull::Refuse,
            false,
            1,
            one(Call::Push(1), Outcome::Evicted(0)),
        ),
        under(
            OnFull::EvictOldest,
            false,
            1,
            one(Call::Push(1), Outcome::Full),
        ),
        under(
            OnFull::DropNewest,
            false,
            1,
            one(Call::Push(1), Outcome::Evicted(0)),
        ),
        under(
            OnFull::Refuse,
            false,
            1,
            one(Call::Push(1), Outcome::Closed),
        ),
        under(OnFull::Refuse, false, 1, one(Call::Pop, Outcome::Closed)),
        under(OnFull::Refuse, false, 1, one(Call::Close, Outcome::Done)),
        under(OnFull::Refuse, true, 1, one(Call::Lost, Outcome::Lost(0))),
        under(
            OnFull::DropNewest,
            true,
            1,
            one(Call::Close, Outcome::Empty),
        ),
    ];
    for history in &cases {
        assert!(
            matches!(check(history), Verdict::Malformed(_)),
            "{:?} under {:?}, closable {}",
            history.participants[0][0],
            history.on_full,
            history.closable
        );
    }
}

/// Conservation: every element pushed ends with exactly one owner. A value that
/// two parties received is a violation, whichever two they are.
#[test]
fn an_element_two_parties_received_is_refused() {
    // Popped twice.
    assert!(refused_by_the_search(&under(
        OnFull::EvictOldest,
        false,
        2,
        vec![
            vec![op(Call::Push(1), Outcome::Pushed, 1, 2)],
            vec![op(Call::Pop, Outcome::Popped(1), 3, 6)],
            vec![op(Call::Pop, Outcome::Popped(1), 4, 7)],
        ],
    )));
    // Popped, and handed back by an eviction.
    assert!(refused_by_the_search(&under(
        OnFull::EvictOldest,
        false,
        1,
        vec![
            vec![
                op(Call::Push(1), Outcome::Pushed, 1, 2),
                op(Call::Push(2), Outcome::Evicted(1), 3, 6),
            ],
            vec![op(Call::Pop, Outcome::Popped(1), 4, 7)],
        ],
    )));
    // Handed back by an eviction that the sequence could not have made: the
    // oldest is 1, not 2.
    assert!(refused_by_the_search(&under(
        OnFull::EvictOldest,
        false,
        2,
        vec![vec![
            op(Call::Push(1), Outcome::Pushed, 1, 2),
            op(Call::Push(2), Outcome::Pushed, 3, 4),
            op(Call::Push(3), Outcome::Evicted(2), 5, 6),
        ]],
    )));
    // Popped, and drained at the end.
    let mut drained_and_popped = under(
        OnFull::Refuse,
        false,
        2,
        vec![vec![
            op(Call::Push(1), Outcome::Pushed, 1, 2),
            op(Call::Push(2), Outcome::Pushed, 3, 4),
            op(Call::Pop, Outcome::Popped(1), 5, 6),
        ]],
    );
    drained_and_popped.drained = Some(vec![1, 2]);
    assert!(refused_by_the_search(&drained_and_popped));
    // The drain that hands back what is left is judged so.
    drained_and_popped.drained = Some(vec![2]);
    assert_eq!(check(&drained_and_popped), Verdict::Linearizable);
}

/// The five histories ADR 0157 D5 item 1 names, each a violation.
#[test]
fn the_histories_a_close_an_eviction_and_the_loss_count_must_not_explain() {
    // A pop that answered closed, followed by a pop that delivered.
    assert!(refused_by_the_search(&under(
        OnFull::Refuse,
        true,
        2,
        vec![
            vec![
                op(Call::Push(1), Outcome::Pushed, 1, 2),
                op(Call::Close, Outcome::Done, 3, 4),
            ],
            vec![
                op(Call::Pop, Outcome::Closed, 5, 6),
                op(Call::Pop, Outcome::Popped(1), 7, 8),
            ],
        ],
    )));
    // A push answered pushed that began after a close returned.
    assert!(refused_by_the_search(&under(
        OnFull::Refuse,
        true,
        2,
        vec![
            vec![op(Call::Close, Outcome::Done, 1, 2)],
            vec![op(Call::Push(1), Outcome::Pushed, 3, 4)],
        ],
    )));
    // The first draft's window: a pop answers empty while an evicting push at
    // a capacity of one is in flight. Neither order of the two explains it.
    assert!(refused_by_the_search(&under(
        OnFull::EvictOldest,
        false,
        1,
        vec![
            vec![
                op(Call::Push(1), Outcome::Pushed, 1, 2),
                op(Call::Push(2), Outcome::Evicted(1), 3, 8),
            ],
            vec![op(Call::Pop, Outcome::Empty, 4, 5)],
        ],
    )));
    // A read of the loss count that misses an eviction returned before it began.
    assert!(refused_by_the_search(&under(
        OnFull::EvictOldest,
        false,
        1,
        vec![
            vec![
                op(Call::Push(1), Outcome::Pushed, 1, 2),
                op(Call::Push(2), Outcome::Evicted(1), 3, 4),
            ],
            vec![op(Call::Lost, Outcome::Lost(0), 5, 6)],
        ],
    )));
    // A read of the loss count that counts a drop whose push began after it
    // returned.
    assert!(refused_by_the_search(&under(
        OnFull::DropNewest,
        false,
        1,
        vec![
            vec![
                op(Call::Push(1), Outcome::Pushed, 1, 2),
                op(Call::Push(2), Outcome::Dropped, 7, 8),
            ],
            vec![op(Call::Lost, Outcome::Lost(1), 3, 4)],
        ],
    )));
}

/// What the writer writes of the new operations and outcomes, the reader reads
/// back, and an eviction carries the element it handed back.
#[test]
fn a_history_of_an_evicting_closable_queue_reads_back_the_same() {
    let mut history = under(
        OnFull::EvictOldest,
        true,
        1,
        vec![
            vec![
                op(Call::Push(5), Outcome::Pushed, 1, 2),
                op(Call::Push(6), Outcome::Evicted(5), 3, 4),
                op(Call::Close, Outcome::Done, 5, 6),
                op(Call::Push(7), Outcome::Closed, 7, 8),
            ],
            vec![
                op(Call::Lost, Outcome::Lost(1), 9, 10),
                op(Call::Pop, Outcome::Popped(6), 11, 12),
                op(Call::Pop, Outcome::Closed, 13, 14),
            ],
        ],
    );
    history.drained = Some(vec![]);
    let written = history.to_json();
    assert!(written.contains("\"evicted\": 5"), "{written}");
    let read = History::from_json(&written).expect("the writer's output reads");
    assert_eq!(read.to_json(), written);
    assert_eq!(read.on_full, OnFull::EvictOldest);
    assert!(read.closable);
    assert_eq!(read.drained, Some(vec![]));
    assert_eq!(read.participants[0][1].outcome, Outcome::Evicted(5));
    assert_eq!(check(&read), Verdict::Linearizable);

    // An eviction without the element it evicted, and an element named by an
    // outcome that is not an eviction, are not operations.
    assert!(refused(&document(
        r#"{"call":"push","value":1,"outcome":"evicted","invoked":1,"returned":2}"#
    ))
    .contains("an eviction names the element it evicted"));
    assert!(refused(&document(
        r#"{"call":"push","value":1,"outcome":"pushed","evicted":0,"invoked":1,"returned":2}"#
    ))
    .contains("only an eviction names the element it evicted"));
    assert!(refused(&document(
        r#"{"call":"lost","outcome":"lost","invoked":1,"returned":2}"#
    ))
    .contains("a read of the loss count names the count it read"));
    assert!(refused(&document(
        r#"{"call":"close","outcome":"empty","invoked":1,"returned":2}"#
    ))
    .contains("a close is done"));
}
