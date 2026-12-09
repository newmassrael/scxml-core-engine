// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A macrostep of a peer of a shared document has a length, and so a cost the
//! build judges (docs/adr/0169, D2 item 5): the handler of `error.execution`
//! counts a refusal by a sum that cannot fail, so the event it takes never
//! raises itself again, and the bound of the internal queue bounds the
//! macrostep.
//!
//! Each peer declares the budget its macrostep needs (`<sce:budget ticks>`),
//! and its cost is within it at the limits it is written with and at the 65536
//! values and entries of a team: `todo_peer` as a term of `merge_values` and
//! `merge_entries`, which a number would not hold at a team's limits, and
//! `sheet_peer`, whose lists name no limit, as a number.

use std::path::{Path, PathBuf};

use sce_build::limits::Limits;
use sce_build::macrostep_cost::MacrostepCost;

/// The peers whose macrostep is judged.
const PEERS: &[&str] = &["todo_peer", "sheet_peer"];

/// The document `name`, under `sce-build/tests/fixtures/static_datamodel`.
fn document(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/static_datamodel")
        .join(format!("{name}.scxml"))
}

/// What a macrostep of the document `name` costs.
fn cost_of(name: &str) -> MacrostepCost {
    cost_at(&document(name))
}

/// What a macrostep of the document at `path` costs, what it imports read
/// beside it.
fn cost_at(path: &Path) -> MacrostepCost {
    let model = sce_build::parser::SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("{} is read: {e:?}", path.display()));
    MacrostepCost::of(&model, path.parent().expect("the document's directory"))
}

/// Each peer's macrostep has a length: no internal event it takes leads back
/// to itself.
#[test]
fn a_peer_that_counts_its_refusals_without_failing_has_a_macrostep_of_a_length() {
    for name in PEERS {
        let cost = cost_of(name);
        let length = cost
            .length
            .unwrap_or_else(|why| panic!("{name}: a macrostep has a length: {why}"));
        assert!(
            length.microsteps() > 1,
            "{name}: a change queues its operations, so a macrostep takes more than one \
             microstep: {length:?}"
        );
    }
}

/// The limits of a team: 65536 values and 65536 entries.
fn team() -> Limits {
    Limits::parse(["merge_values=65536", "merge_entries=65536"]).expect("the limits of a team")
}

/// A macrostep of a peer judged under some limits: what it costs at most, the
/// term's value there and the budget the peer declares there.
struct Judged {
    term: String,
    value: u128,
    budget: u64,
}

/// A macrostep of the peer `name`, every bound and its budget read under
/// `limits`, held to the budget it declares: within it, or the test fails with
/// the term.
fn judged_under(name: &str, limits: &Limits) -> Judged {
    let _scope = sce_build::limits::scope(limits);
    let path = document(name);
    let model = sce_build::parser::SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("{name} is read: {e:?}"));
    let cost = MacrostepCost::of(&model, path.parent().expect("the fixtures' directory"));
    let term = cost
        .term()
        .unwrap_or_else(|| panic!("{name}: a macrostep has a length: {:?}", cost.length));
    let value = term.at_build().unwrap_or_else(|| {
        panic!(
            "{name} at [{}]: the term {term} has no value at the build",
            limits.canonical()
        )
    });
    let budget = model
        .budget
        .as_ref()
        .map(|budget| budget.ticks)
        .unwrap_or_else(|| panic!("{name} declares the budget of a macrostep"));
    assert!(
        value <= u128::from(budget),
        "{name} at [{}]: a macrostep costs at most {term}, {value} ticks, past its budget \
         {budget}",
        limits.canonical()
    );
    Judged {
        term: term.to_string(),
        value,
        budget,
    }
}

/// `todo_peer` is within its budget at its own limits and at a team's, and at a
/// team's its cost passes the budget at its own: a budget written as a number
/// would refuse the build of a team, where a term of the limits holds at both.
#[test]
fn a_peers_macrostep_grown_by_a_teams_limits_is_within_its_budget() {
    let own = judged_under("todo_peer", &Limits::none());
    let teams = judged_under("todo_peer", &team());
    assert!(
        teams.value > u128::from(own.budget),
        "todo_peer: {} is {} ticks at a team's limits, within {}, the budget at its own, \
         so its budget need not move",
        teams.term,
        teams.value,
        own.budget
    );
    assert!(teams.budget > own.budget, "todo_peer: the budget moves");
}

/// `sheet_peer`'s lists name no limit: its macrostep costs the same at every
/// build, and the number it declares holds it at each.
#[test]
fn a_peers_macrostep_that_reads_no_limit_is_held_to_a_number() {
    let own = judged_under("sheet_peer", &Limits::none());
    let teams = judged_under("sheet_peer", &team());
    assert_eq!(
        own.value, teams.value,
        "sheet_peer: {} moves with a limit",
        own.term
    );
    assert_eq!(own.budget, teams.budget, "sheet_peer: the budget moves");
}

/// The shared list counts a refusal by a sum that cannot fail as the peers do,
/// and its macrostep still has no length: the `record_list.close` its handler
/// of `error.execution` queues stages a change, whose clock and room fail by
/// design and raise `error.execution` again. The handler and the close are
/// both written in `open`, the list's one state, which no microstep leaves, so
/// the chain the bound follows from state to state returns to the handler
/// whatever `spoiled` holds, though a run of it ends after one turn. Turns red
/// when the cycle goes. A length is not what follows: an unwind alone can queue
/// an announce for each of its 1024 entries and 512 undo records, past the
/// 65535 events a queue counts.
#[test]
fn the_shared_lists_close_keeps_the_cycle_its_handler_of_an_error_starts() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../stdlib/shared/record_list.scxml");
    let cost = cost_at(&path);
    let why = match &cost.length {
        Ok(length) => panic!(
            "record_list: a macrostep has a length, {length:?}: hold it to a budget beside \
             the peers"
        ),
        Err(why) => why,
    };
    assert!(
        why.contains("leads back to it"),
        "record_list: a macrostep has no length for another reason than the cycle: {why}"
    );
    assert!(
        why.contains("`error.execution`") || why.contains("`record_list.close`"),
        "record_list: the cycle runs through another event than the handler's and the \
         close's: {why}"
    );
    assert!(
        cost.term().is_none(),
        "record_list: a cost with no length has no term"
    );
}
