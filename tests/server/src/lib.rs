// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The suite that holds a server's durability and scale (docs/adr/0107, decision D10), run
//! against the server programs the generator writes for the deployments of
//! tests/server/deployments (docs/adr/0238, step 7), and, where sessions must meet at a point no
//! document has, against the Rust host core's keyed session pool (`sce_rust_mesh::pool`) in the
//! scenario's own process; both on the reference session store
//! (`sce_rust_session_store::SqliteStore`), in a file that is in memory where the machine has a file
//! system there: the suite kills processes, and what one wrote outlives it on either ([`scratch`]).
//!
//! A server program is watched through the points its crate offers a test
//! (`sce_rust_server::failpoints`): it halts where a scenario says, stalls when it is asked, and
//! reports each checkpoint its store took or refused. Its client is the library's own
//! ([`client`]).
//!
//! Each scenario is a test target of its own under `tests/`, so that one can be run alone:
//!
//! * `delayed_sends_survive_a_killed_server`: many keyed sessions, each with delayed sends at
//!   spread due times, served by a process killed with SIGKILL at points of load, checkpoint and
//!   delivery; every send is delivered once, at or after its due.
//! * `an_answered_request_survives_a_killed_server`: every request a client saw answered has its
//!   effect in the restored state, and a request sent again is answered with the first reply.
//! * `concurrent_clients_never_pass_a_limit`: clients that race on one key, and sessions that race
//!   on one value under `sce-host-kv-put-if`, never pass the limit the document states.
//! * `two_servers_never_both_write_a_session`: two server processes on one store, one paused past
//!   its lease, never both write a session.
//! * `a_write_that_waits_holds_up_no_read_and_no_renewal` (docs/adr/0248, D1 and D2): while a write
//!   of a pool waits for another process's to end, a read and the readiness check answer at once, and
//!   a renewal of leases waits no longer than any one call does.
//! * `a_durable_outbox_survives_a_killed_server` (docs/adr/0109, D10): a client whose binding is
//!   durable reads its outbox by polls, goes away for a while and loses responses, while the
//!   server is killed at points of the commit that appends to the outbox, of an acknowledgement
//!   and of an expiry; every reply is delivered at least once and taken in once.
//! * `a_stopped_server_leaves_only_clean_checkpoints` (docs/adr/0109, D10): a server stopped in
//!   order under load saves every session as a clean checkpoint, and a start after it answers.
//! * `group_commit_throughput` (docs/adr/0109, D15): ignored, a measurement: the inputs a pool
//!   takes in a second on the reference store, and the inputs a transaction holds, as the
//!   clients that send at once grow; its numbers are recorded in docs/SCE_SERVER_DEPLOY.md.
//! * `the_measure_of_lease_renewals_runs` (docs/adr/0248, D3): the program
//!   `src/bin/measure_lease_renewals.rs`, which says what a pool gains by renewing many leases in one
//!   transaction and what a checkpoint beside it waits, run small; its procedure is recorded there
//!   too.
//! * `the_measure_of_a_first_write_of_rows_runs` (docs/adr/0249, "Accepted when", 6): the program
//!   `src/bin/measure_first_write_of_rows.rs`, which says what the first write of a session by its
//!   rows takes and what a save beside it waits, run small; its procedure is recorded there too.
//! * `the_https_binding_reaches_a_pool`: a pool reached over the HTTPS binding through an explicit
//!   proxy, through a proxy that inspects TLS under an authority the client trusts, with a
//!   response lost on purpose, and with the store refusing a checkpoint, which no `200`
//!   acknowledges before a later one is durable.
//!
//! * `open_instances_reach_a_pool_over_https` (docs/adr/0113): two hundred instances of an open
//!   machine that no deployment lists join and are answered once each; a request whose response
//!   was lost is answered from its completion record; an instance whose lease ran out is fenced
//!   `412` and joins again.
//!
//! * `a_person_signs_in_to_a_generated_server` (docs/adr/0116, the amendment of 2026-12-27): a
//!   program whose deployment takes an instance only with a proof of a person: what a page reads to
//!   sign one in, the join that announces no proof refused, the code of a provider redeemed, and
//!   the machine told the person.
//!
//! * `a_gate_reads_for_whom_it_quotes` (docs/adr/0194, the amendment of 2026-12-27): a program that
//!   answers a gate, for each principal it quotes, the page of a view that one may read: each row of
//!   the table the amendment works out, and a request that states another, a quote of a machine that
//!   is no gate and one altered on its way refused.
//!
//! * `a_server_upgraded_in_place_under_load_loses_nothing` (docs/adr/0109, D11, and
//!   "Conformance"): a server of the first version of a generated document, stopped in order under
//!   load, and the next build started on its store: every session migrates or is refused as D11
//!   says, nothing accepted or owed is lost, a repeated request is answered with its first answer,
//!   and the notes the client signed and sealed under the first build open under the next; then a
//!   kill in the middle of the upgrade, and a rollback the old build refuses.
//! * `the_session_contract_holds` (docs/adr/0112): the ledger written by hand and the generated
//!   machines, served by the library's adapter, each held to the kit of the session machine's contract
//!   (`sce_rust_mesh::session_conformance`).
//! * `a_request_is_answered_later_by_the_id_it_came_with` (docs/adr/0240): a generated machine
//!   keeps the id of a request, and after its process stopped and another restored it answers that
//!   request, named by `sce:answers`, while it processes another one; a second answer is refused.
//! * `an_input_killed_at_every_write_makes_one_entry_or_none` (docs/adr/0114, D1): a ledger that
//!   says each tag it takes into the event journal, killed at points of load, checkpoint and
//!   delivery; each session's stream holds exactly the tags its saved state took, so a request
//!   made one entry with the state that took it, or none.
//! * `a_follower_of_many_sessions_killed_repeats_and_misses_nothing` (docs/adr/0114, D4): a view
//!   of many ledgers' sessions, killed again and again while it follows their journal; each view
//!   ends holding its key's tags in the journal's order, each once.
//! * `a_request_to_a_follower_is_answered_on_what_it_asks_it_to_have_read` (docs/adr/0116, D5):
//!   a view asked, for each key, how many tags it holds, each request carrying the position of the
//!   key's last tag, before it has read the journal and across kills; each answer counts every tag
//!   its request asked it to have read, and a position above the journal's horizon is refused.
//! * `pools_on_one_store_killed_take_every_envelope_in_once` (docs/adr/0182, D2 and D3): the
//!   orders and the stock they reserve, two pools bound to each other over one store, served by a
//!   process killed at points of load, checkpoint, delivery and a reader's mark; each order is
//!   answered at once and settled by a later send, a refusal is compensated, and every envelope
//!   between the two is taken in once.
//! * `a_send_past_its_queues_window_is_refused_at_admit` (docs/adr/0182, D6): a burst of orders
//!   on a queue one envelope wide; each reserve past the window is refused at admit, and one sent
//!   once the reader passed is admitted.
//! * `two_processes_on_one_store_take_every_envelope_in_once` (docs/adr/0182, D1 and D3): two
//!   processes serve both pools from one store, and one stalls past its lease while envelopes for
//!   an item it holds wait in the queue; the other takes the item over and takes them in once.
//! * `a_pulled_page_is_appended_with_its_cursor_in_one_write` (docs/adr/0243, D2 and D3):
//!   sessions that pull a scripted source into an observed stream, a page a request, killed at
//!   points of load, checkpoint and delivery; at the end each session's cursor is past the whole
//!   log and every change is one entry of the stream.
//! * `a_cursor_the_source_no_longer_serves_reads_the_whole_state_again` (docs/adr/0243, D2): a
//!   source that compacts its log after a session's first pages; the session reads the whole state
//!   again, and the stream holds the pages it read and the last change of each item.
//! * `a_pulled_entry_holds_from_the_sources_time_of_change` (docs/adr/0243, D4): each entry of
//!   the stream holds from the moment the source made its change, though the source showed the
//!   changes out of the order of those moments.
//! * `an_outside_store_is_kept_in_step_both_ways` (docs/adr/0243, step 7): orders carried out to
//!   another system over HTTP, each once, and what changes there pulled back into a stream a read
//!   model follows, by a server killed at every stage of its work while the other one is busy and
//!   loses answers; at the end both hold the same.
//! * `a_pool_serves_every_combination_of_the_parts_its_store_keeps` (docs/adr/0107, D3): the kit of a
//!   pool's parts (`sce_rust_mesh::pool_conformance`) over the reference stores, in memory, in a
//!   file and sealed: a pool made of each combination of what its store keeps, ended after each
//!   step of its work.
//! * `a_machine_of_every_part_is_served_from_one_sealed_store` (docs/adr/0113, 0114 and 0182): one
//!   machine that accepts an open machine, is bound over the store and keeps a journal, in a sealed
//!   store and with no value published, by a server killed at every stage of its work; each order
//!   of an instance is held once, told once and said once.
//! * `an_api_answers_what_one_write_kept` (docs/adr/0238, step 8): a machine that speaks a protocol
//!   of its own to a client that is not SCE's, over HTTP; the change a request makes and the
//!   observation that says it are one write, killed at every stage of the session's work; the
//!   client is answered after that write, and a request that changes nothing with no write.
//! * `a_provisioning_client_writes_accounts_and_groups` (docs/adr/0238, step 8): the endpoint of
//!   the standard library another system writes accounts and groups into by SCIM 2.0; each
//!   operation of the protocol, its refusals and its bounds, and the facts of the difference a
//!   request made, which are one write with the state, killed at every stage of the session's
//!   work.
//! * `a_server_of_every_part_opens_again_on_what_it_sealed` (docs/adr/0238, D1): a program of the
//!   parts the others leave out, a sealed store, an address of each authenticator, a signed
//!   answer, the host operations with what they are held to; it serves, stops in order and opens
//!   what it sealed when it is started again.
//! * `a_servers_host_keeps_what_its_sessions_make` (docs/adr/0150, D2 to D4; docs/adr/0153): a
//!   machine whose host puts a blob, streams it to another system and the answer into another, reads
//!   and releases one and sends one as a part of a form; a kill between, and a session refused past
//!   the bytes its deployment lets it have.
//! * `the_configuration_schema_and_its_reader_agree` (docs/adr/0238, D1): the JSON Schema written
//!   beside a program and the reader the program reads its configuration with judge the same
//!   configurations alike.
//!
//! This library is what they share:
//!
//! * [`servers`]: the server programs, generated (the tree `rust-server-suite`), and [`process`],
//!   the parent's handle on a process of one: configure it, start it, stall it, kill it, stop it.
//! * [`api`]: the client of a server's `http_api` address, which knows nothing of SCE's binding.
//! * [`client`]: the client a server process is asked by, and the road it may be made to fail on;
//!   [`protocol`]: what the process and the client report, and the stages a process is halted at.
//! * [`campaign`]: the driver of a server killed again and again while its client keeps asking.
//! * [`ledger`]: the machine that records tags, as most scenarios ask it: its requests, what reads
//!   it back, and the one written by hand that the in-process scenarios pool, in the shape a
//!   generated machine has to the pool ([`shape`]).
//! * [`saga`]: two machines bound to each other over the store (docs/adr/0182), the orders and
//!   the stock they reserve, and what reads both back; [`desk`] is the client of the servers
//!   that serve them, driven a step at a time.
//! * [`album`]: the machines that hand photos on, and the blobs of their sealed store.
//! * [`joined`]: the machine that is bound every way a sealed store keeps, as an instance asks it,
//!   and what reads it back; [`sealed`]: the key of a sealed store and what opens it.
//! * [`journal`]: the view that follows the ledger's journal, and what reads both back.
//! * [`pulling`]: the machine that pulls a scripted source into an observed stream, the source,
//!   which is the body and the world of its seam, and what reads the stream and the cursors back.
//! * [`incoming`]: a server of another system in the scenario's process, which takes what a server
//!   under test sends out.
//! * [`outside`]: the other system a deployment is kept in step with, the body and the world of the
//!   seam that reaches it, and what reads the server's sealed store back.
//! * [`directory`]: the facts an endpoint for provisioning says of accounts and groups, and a
//!   reader that follows them.
//! * [`upgrade`]: the document a server is upgraded between, and the keys its servers are
//!   configured with; [`machines`]: its two versions as the in-process scenario of the session
//!   contract pools them, with the machine that answers later.
//! * [`signing`]: an instance of an open machine as a scenario plays it under the `key` authenticator.
//! * [`wire`], [`clock`], [`draw`] and [`scratch`]: envelopes, time, seeded randomness and a
//!   directory for a store.

// No module of this crate writes `unsafe` but [`machines`] and [`servers`], whose
// generated machines build each policy where it lives, a field at a time
// (docs/adr/0175), and which allow it alone; `deny` rather than `forbid`, which
// no module could lift.
#![deny(unsafe_code)]

pub mod album;
pub mod api;
pub mod campaign;
pub mod client;
pub mod clock;
pub mod desk;
pub mod directory;
pub mod draw;
pub mod incoming;
pub mod joined;
pub mod journal;
pub mod ledger;
pub mod machines;
pub mod outside;
pub mod process;
pub mod protocol;
pub mod pulling;
pub mod saga;
pub mod scratch;
pub mod sealed;
pub mod servers;
pub mod shape;
pub mod signing;
pub mod upgrade;
pub mod wire;

/// The environment variable a scenario reads its count of sessions from, when it is set: the
/// ADR's ten thousand is `SCE_SERVER_SUITE_SESSIONS=10000`.
pub const SESSIONS_VARIABLE: &str = "SCE_SERVER_SUITE_SESSIONS";

/// The environment variable a killing scenario reads how many times it kills its server from.
pub const KILLS_VARIABLE: &str = "SCE_SERVER_SUITE_KILLS";

/// The number the environment variable `variable` holds, or `default` when it holds none. A
/// value that is not a number is refused by name rather than read as the default.
pub fn count_from(variable: &str, default: u64) -> u64 {
    match std::env::var(variable) {
        Ok(text) => text
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("{variable}={text} is not a count")),
        Err(_) => default,
    }
}
