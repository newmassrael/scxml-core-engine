// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A server upgraded in place under load loses nothing (docs/adr/0109, D11 and "Conformance";
//! D10's outbox; docs/adr/0112's adapter).
//!
//! The server's sessions run the first version of a generated document
//! (tests/server/documents/server_upgrade_1.scxml), served by the program generated from its
//! deployment; the next build serves the next version (server_upgrade_2.scxml), which renames a
//! state, adds a variable and reads its notes at a later revision of their schema, and declares
//! the migration from the first version's committed shape. The client's binding is durable, so
//! every reply and every reminder it is owed is kept in its outbox in the store.
//!
//! 1. A server of another document under the machine's name (the ledger's, of another shape) leaves
//!    two sessions in the store.
//! 2. The first build, under load: sessions left at every state (fresh, active, holding a note the
//!    client signed and one it sealed by name, closed, ended), reminders pending, the last poll's
//!    answer lost so its envelopes stay unacknowledged, and requests still arriving when it is
//!    told to stop in order. Nothing is left unsaved.
//! 3. The next build, killed with SIGKILL after its sixth checkpoint while the client's reads load
//!    and migrate the sessions: the store then holds states of both versions' shapes.
//! 4. The next build again. The client's binding goes on through the restart with the incarnation
//!    and the acknowledgement it last held, and the last request of each session is sent again. Then:
//!    * every session migrated: it answers from `serving` (`active` renamed), `fresh` or
//!      `closed`, holds the added variable at the constant the step gives, and is kept under the
//!      next version's shape;
//!    * a session of the ledger's shape is refused, answered `InternalError`, and its checkpoint is
//!      left as it was; a session that ended is gone, and its key starts anew;
//!    * every take the client saw answered is in the session's count, and none twice: the request
//!      sent again is answered from the first answer, with no second effect;
//!    * no envelope is lost: every reply and every reminder a take scheduled is taken in, and none
//!      is taken in twice, the incarnation unchanged across every restart;
//!    * the note signed and the note sealed under the first build verify and open under the next,
//!      at the defaults of the fields its revision added, both as the state kept them and verified
//!      again.
//! 5. The first build started again on the store refuses every session the next one saved, by its
//!    shape, and leaves them as they are: a rollback needs a migration back.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use sce_rust_mesh::checkpoint;
use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_mesh::generated::rpc_status::RpcStatus;
use sce_rust_runtime::json::{self, Value};
use sce_rust_session_store::{SessionStore, SqliteStore};
use sce_server_suite::client::Client;
use sce_server_suite::draw::seed_for;
use sce_server_suite::ledger;
use sce_server_suite::process::{Ended, Program, Reported, ServerOptions, ServerProcess};
use sce_server_suite::protocol::{Halt, Report, Stage};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::upgrade::{
    key_data, object_data, take_data, Notes, CLOSE, END, MACHINE_NAME, NOTE, READ, RECHECK,
    REMINDED, SEAL, TAKE,
};
use sce_server_suite::wire::{self, Ids, Request, Seen, Speaker};

/// The server that leaves sessions of another document under the machine's name.
const FOREIGN: Program = sce_server_suite::program!(upgrade_foreign);

/// The first build and the next one (tests/server/deployments/upgrade_1 and upgrade_2): a session
/// stays in memory until the stop saves it, and what the client is owed is kept until it
/// acknowledges it.
const FIRST: Program = sce_server_suite::program!(upgrade_1);
const NEXT: Program = sce_server_suite::program!(upgrade_2);

/// How many sessions the first build serves: four of each kind.
const SESSIONS: usize = 24;

/// How many takes a session that records any is sent before the stop.
const TAKES: usize = 3;

/// How long the server may take to say it serves, to stop, and to answer.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long the documents' reminders wait after a take, and a margin past it.
const REMINDER_DELAY: Duration = Duration::from_secs(3);

/// The checkpoint of the next build after which it is killed, partway through the upgrade.
const KILLED_AFTER: u64 = 6;

/// What a session of the first build is left as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Asked only to read: it stands in `fresh`.
    Fresh,
    /// Took tags: it stands in `active`, renamed `serving` by the migration.
    Active,
    /// Took tags and verified a note the client signed.
    Signed,
    /// Took tags and opened a note the client sealed.
    Sealed,
    /// Took a tag and closed.
    Closed,
    /// Took a tag, closed and ended: a session that finished.
    Ended,
}

const KINDS: [Kind; 6] = [
    Kind::Fresh,
    Kind::Active,
    Kind::Signed,
    Kind::Sealed,
    Kind::Closed,
    Kind::Ended,
];

/// A request the client sent, and what it is for.
#[derive(Debug, Clone)]
struct Asked {
    key: String,
    event: &'static str,
    /// The tag of a take.
    tag: String,
    request: Request,
}

/// The durable client, and the servers it asks, one after another on one store: what it sent, and
/// what it took in from its outbox.
struct Caller {
    store: PathBuf,
    /// What the two builds are configured with of the notes' keys.
    keys: String,
    /// The server that runs, which the client's binding is with.
    server: Option<ServerProcess>,
    /// The client's binding between two servers.
    binding: Option<Client>,
    ids: Ids,
    asked: Vec<Asked>,
    /// Every envelope taken in, in the order taken.
    taken: Vec<Seen>,
    /// Envelopes taken in a second time.
    twice: Vec<String>,
    /// Requests the binding handed back, the exchange that carried them having failed.
    unsent: Vec<Vec<u8>>,
    /// The halt the server that runs reached.
    halted: bool,
    /// What the servers and the binding said went wrong.
    errors: Vec<String>,
}

impl Caller {
    fn new(scratch: &Scratch, notes: &Notes, seed: u64) -> Caller {
        Caller {
            store: scratch.store(),
            keys: notes.configured(scratch.path()),
            server: None,
            binding: Some(Client::new(FOREIGN.declared, Speaker::CLIENT, None)),
            ids: Ids::new(seed),
            asked: Vec::new(),
            taken: Vec::new(),
            twice: Vec::new(),
            unsent: Vec::new(),
            halted: false,
            errors: Vec::new(),
        }
    }

    /// Start `program`, which stops at `halt` when one is given, and have the binding go on with it.
    /// Every server runs under one name, so each takes the leases of the one before over at once.
    fn start(&mut self, program: Program, halt: Option<Halt>) {
        let options = ServerOptions {
            owner: MACHINE_NAME.to_string(),
            halt,
            members: program
                .declared
                .keys
                .then(|| ("keys", self.keys.clone()))
                .into_iter()
                .collect(),
            ..ServerOptions::new(program, self.store.clone())
        };
        let binding = self.binding.take().expect("the server before ended");
        let server = ServerProcess::start_for(binding, &options).expect("a server process");
        let early = server
            .await_ready(PATIENCE)
            .unwrap_or_else(|why| panic!("{} does not serve: {why}", program.declared.name));
        self.server = Some(server);
        self.halted = false;
        for reported in early {
            self.hear(reported);
        }
    }

    fn server(&self) -> &ServerProcess {
        self.server.as_ref().expect("a server runs")
    }

    /// Send `event` with `data` for `key`.
    fn ask(&mut self, key: &str, event: &'static str, data: &str, tag: &str) {
        let request = wire::request(&mut self.ids, event, data);
        self.server().send(&request.bytes);
        self.asked.push(Asked {
            key: key.to_string(),
            event,
            tag: tag.to_string(),
            request,
        });
    }

    /// Send `asked` again, byte for byte: a request the client did not see answered, as a client
    /// whose connection broke sends it.
    fn again(&self, asked: &Asked) {
        self.server().send(&asked.request.bytes);
    }

    fn hear(&mut self, reported: Reported) {
        match reported.report {
            Report::Sent(bytes) => {
                let seen = wire::read(bytes).expect("the outbox holds envelopes");
                if self.taken.iter().any(|taken| taken.id == seen.id) {
                    self.twice.push(format!(
                        "{} {} taken in twice",
                        seen.event,
                        wire::hex(&seen.id)
                    ));
                }
                self.taken.push(seen);
            }
            Report::Unsent(bytes) => self.unsent.push(bytes),
            Report::Halted(_) => self.halted = true,
            Report::Error(text) => self.errors.push(text),
            Report::Ready { .. }
            | Report::Wrote { .. }
            | Report::Refused { .. }
            | Report::Waiting { .. }
            | Report::Stopped { .. } => {}
        }
    }

    /// Hear what is reported until `done` holds of the client, sending again what the binding
    /// handed back, for at most [`PATIENCE`].
    fn await_that(&mut self, what: &str, done: impl Fn(&Caller) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "{what} did not hold within {PATIENCE:?}; the first errors {:?}",
                self.errors.iter().take(10).collect::<Vec<_>>()
            );
            match self.server().report_within(Duration::from_millis(20)) {
                Some(reported) => self.hear(reported),
                None => {
                    for bytes in std::mem::take(&mut self.unsent) {
                        self.server().send(&bytes);
                    }
                }
            }
        }
    }

    /// The reply taken in to `asked`, if any.
    fn reply(&self, asked: &Asked) -> Option<&Seen> {
        self.taken.iter().find(|seen| {
            seen.pattern == PatternKind::RpcReply && seen.wire_id == Some(asked.request.wire_id)
        })
    }

    /// Wait until every request `asked[from..]` has its reply.
    fn settle(&mut self, from: usize) {
        self.await_that("every request answered", |caller| {
            caller.asked[from..]
                .iter()
                .all(|asked| caller.reply(asked).is_some())
        });
    }

    /// Read every key of `keys` and answer what each read answered, once all are answered.
    fn read_all(&mut self, keys: &[String]) -> BTreeMap<String, Seen> {
        let from = self.asked.len();
        for key in keys {
            self.ask(key, READ, &key_data(key), "");
        }
        self.settle(from);
        self.asked[from..]
            .iter()
            .map(|asked| {
                (
                    asked.key.clone(),
                    self.reply(asked).expect("answered").clone(),
                )
            })
            .collect()
    }

    /// Stop the server in order and hold it to having saved every session it held. What the binding
    /// hands back from here on was refused by a server that stops, and is not sent again.
    fn stop(&mut self) {
        let ended = self.server.take().expect("a server runs").stop(PATIENCE);
        let not_saved = ended
            .reports
            .iter()
            .find_map(|reported| match reported.report {
                Report::Stopped { not_saved, .. } => Some(not_saved),
                _ => None,
            });
        assert_eq!(
            not_saved,
            Some(0),
            "the stop left sessions unsaved: {:?}",
            ended.reports
        );
        self.end(ended);
    }

    /// Kill the server that runs.
    fn kill(&mut self) {
        let ended = self.server.take().expect("a server runs").kill();
        self.end(ended);
    }

    fn end(&mut self, ended: Ended) {
        self.binding = Some(ended.client);
        for reported in ended.reports {
            self.hear(reported);
        }
        self.unsent.clear();
    }
}

/// The data of `seen`, read as JSON.
fn data(seen: &Seen) -> Value {
    json::parse(&seen.data).unwrap_or_else(|_| panic!("{} is no JSON: {}", seen.event, seen.data))
}

fn text(value: &Value, name: &str) -> String {
    match value.member(name) {
        Some(Value::Text(text)) => text.clone(),
        other => panic!("{name} is {other:?} in {value:?}"),
    }
}

fn number(value: &Value, name: &str) -> i64 {
    match value.member(name) {
        Some(Value::Number(digits)) => digits
            .parse()
            .unwrap_or_else(|_| panic!("{name} is {digits}")),
        other => panic!("{name} is {other:?} in {value:?}"),
    }
}

fn flag(value: &Value, name: &str) -> bool {
    match value.member(name) {
        Some(Value::Bool(flag)) => *flag,
        other => panic!("{name} is {other:?} in {value:?}"),
    }
}

/// The shape and the bytes of each checkpoint the store holds of the machine's sessions of `keys`.
fn stored(scratch: &Scratch, keys: &[String]) -> BTreeMap<String, (String, Vec<u8>)> {
    let store = SqliteStore::open(scratch.store())
        .expect("the store the servers kept")
        .of_machine(MACHINE_NAME);
    keys.iter()
        .filter_map(|key| {
            let bytes = store.get(key).expect("the store answers")?.state;
            let loaded = checkpoint::load(&store, key)
                .expect("a checkpoint this core reads")
                .expect("the checkpoint just read");
            Some((key.clone(), (loaded.checkpoint.state.shape, bytes)))
        })
        .collect()
}

#[test]
fn a_server_upgraded_in_place_under_load_loses_nothing() {
    let seed = seed_for("a_server_upgraded_in_place_under_load_loses_nothing");
    let scratch = Scratch::new("upgraded-in-place");
    let notes = Notes::read();
    let mut client = Caller::new(&scratch, &notes, seed);

    // 1. Sessions of another document's shape, the ledger's, under the machine's name.
    let foreign: Vec<String> = (0..2).map(|n| format!("z{n}")).collect();
    client.start(FOREIGN, None);
    for key in &foreign {
        client.ask(
            key,
            ledger::TAKE,
            &ledger::take_data(key, &format!("{key}.ledger"), &[]),
            "",
        );
    }
    client.settle(0);
    client.stop();

    // 2. The first build, under load.
    let keys: Vec<String> = (0..SESSIONS).map(|n| format!("k{n}")).collect();
    let kind_of = |key: &str| -> Kind {
        let n: usize = key[1..].parse().expect("a numbered key");
        KINDS[n % KINDS.len()]
    };
    client.start(FIRST, None);
    let before = client.asked.len();
    for key in &keys {
        match kind_of(key) {
            Kind::Fresh => client.ask(key, READ, &key_data(key), ""),
            kind => {
                let takes = if matches!(kind, Kind::Closed | Kind::Ended) {
                    1
                } else {
                    TAKES
                };
                for t in 0..takes {
                    let tag = format!("{key}.t{t}");
                    client.ask(key, TAKE, &take_data(key, &tag), &tag);
                }
                match kind {
                    Kind::Signed => client.ask(key, NOTE, &object_data(key, &notes.signed), ""),
                    Kind::Sealed => client.ask(key, SEAL, &object_data(key, &notes.sealed), ""),
                    Kind::Closed => client.ask(key, CLOSE, &key_data(key), ""),
                    Kind::Ended => {
                        client.ask(key, CLOSE, &key_data(key), "");
                        client.ask(key, END, &key_data(key), "");
                    }
                    _ => {}
                }
            }
        }
    }
    client.settle(before);
    // Writes in flight: a take of every session that records, sent with the stop behind it. Each
    // is taken in and answered before the stop, refused, or carried by the binding to the next
    // build; either way the next build agrees. The first response that carries an answer to one is
    // lost on its way: what it held stays unacknowledged in the outbox.
    let in_flight = client.asked.len();
    client.server().client().lose_next();
    for key in keys
        .iter()
        .filter(|key| matches!(kind_of(key), Kind::Active | Kind::Signed | Kind::Sealed))
    {
        let tag = format!("{key}.late");
        client.ask(key, TAKE, &take_data(key, &tag), &tag);
    }
    client.stop();
    let after_first = stored(&scratch, &keys);
    let first_shape = after_first
        .values()
        .next()
        .expect("the first build kept sessions")
        .0
        .clone();
    assert!(
        after_first.values().all(|(shape, _)| *shape == first_shape),
        "the first build kept sessions of two shapes"
    );
    assert!(
        keys.iter()
            .filter(|key| kind_of(key) == Kind::Ended)
            .all(|key| !after_first.contains_key(key)),
        "a session that ended is still kept"
    );
    let foreign_before = stored(&scratch, &foreign);
    assert_eq!(
        foreign_before.len(),
        foreign.len(),
        "the ledger's sessions are kept"
    );

    // 3. The next build, killed partway through the upgrade.
    client.start(
        NEXT,
        Some(Halt {
            stage: Stage::CheckpointAfter,
            at: KILLED_AFTER,
        }),
    );
    let live: Vec<String> = keys
        .iter()
        .filter(|key| kind_of(key) != Kind::Ended)
        .cloned()
        .collect();
    for key in &live {
        client.ask(key, READ, &key_data(key), "");
    }
    client.await_that("the halt reached", |client| client.halted);
    client.kill();
    let midway = stored(&scratch, &keys);
    let migrated = midway
        .values()
        .filter(|(shape, _)| *shape != first_shape)
        .count();
    assert!(
        migrated > 0 && migrated < midway.len(),
        "the kill did not fall partway through the upgrade: {migrated} of {} sessions migrated",
        midway.len()
    );

    // 4. The next build again, the client's binding going on through the restart and the last
    // request of each session sent again.
    client.start(NEXT, None);
    let resent: Vec<Asked> = keys
        .iter()
        .filter_map(|key| {
            client.asked[before..in_flight]
                .iter()
                .rev()
                .find(|asked| &asked.key == key)
                .cloned()
        })
        .collect();
    for asked in &resent {
        client.again(asked);
    }
    for key in &foreign {
        client.ask(key, READ, &key_data(key), "");
    }
    let refused_from = client.asked.len() - foreign.len();
    client.settle(refused_from);
    for asked in &client.asked[refused_from..] {
        let reply = client.reply(asked).expect("answered");
        assert_eq!(
            reply.status,
            Some(RpcStatus::InternalError),
            "a request for {}, a session of the ledger's shape, was answered {reply:?}",
            asked.key
        );
    }
    // Every reminder a take scheduled comes due under the next build.
    std::thread::sleep(REMINDER_DELAY + Duration::from_secs(1));
    let reads = client.read_all(&keys);
    for key in keys
        .iter()
        .filter(|key| matches!(kind_of(key), Kind::Signed | Kind::Sealed))
    {
        if kind_of(key) == Kind::Signed {
            let from = client.asked.len();
            client.ask(key, RECHECK, &key_data(key), "");
            client.settle(from);
        }
    }
    let rechecked = client.read_all(&keys);
    client.stop();

    let after = stored(&scratch, &keys);
    let next_shape = after
        .values()
        .map(|(shape, _)| shape.clone())
        .find(|shape| *shape != first_shape)
        .expect("the next build kept sessions under its shape");
    for (key, (shape, _)) in &after {
        assert_eq!(
            shape, &next_shape,
            "the session {key} was not saved under the next version's shape"
        );
    }
    assert_eq!(
        stored(&scratch, &foreign),
        foreign_before,
        "a refused checkpoint was not left as it was"
    );
    assert!(
        client.twice.is_empty(),
        "envelopes delivered twice: {:?}",
        client.twice
    );
    let met = client.binding.as_ref().expect("no server runs").met();
    assert_eq!(
        met.incarnations, 1,
        "the outbox's incarnation changed: its numbering did not survive"
    );
    assert_eq!(met.lost, 1, "no response was lost on its way");

    // What each session of the upgraded document was answered for its takes.
    let mut takes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for asked in client
        .asked
        .iter()
        .filter(|asked| asked.event == TAKE && keys.contains(&asked.key))
    {
        let Some(reply) = client.reply(asked) else {
            continue;
        };
        if !reply.is_ok_reply() {
            continue;
        }
        let answer = data(reply);
        if text(&answer, "state") != "closed" {
            takes
                .entry(asked.key.clone())
                .or_default()
                .push(asked.tag.clone());
        }
    }
    for asked in client.asked.iter().filter(|asked| asked.event == TAKE) {
        let replies: BTreeSet<[u8; 16]> = client
            .taken
            .iter()
            .filter(|seen| seen.wire_id == Some(asked.request.wire_id))
            .map(|seen| seen.id)
            .collect();
        assert!(
            replies.len() <= 1,
            "the take {} of {} was answered by {} envelopes: a second effect",
            asked.tag,
            asked.key,
            replies.len()
        );
    }
    // Every reminder a recorded take scheduled, once.
    let reminded: Vec<String> = client
        .taken
        .iter()
        .filter(|seen| seen.event == REMINDED)
        .map(|seen| text(&data(seen), "tag"))
        .collect();
    let distinct: BTreeSet<&String> = reminded.iter().collect();
    assert_eq!(
        distinct.len(),
        reminded.len(),
        "a reminder was taken in twice: {reminded:?}"
    );
    for (key, tags) in &takes {
        if kind_of(key) == Kind::Ended {
            continue;
        }
        for tag in tags {
            assert!(reminded.contains(tag), "the reminder of {tag} was lost");
        }
    }

    for key in &keys {
        let read = data(&reads[key]);
        let again = data(&rechecked[key]);
        let kind = kind_of(key);
        let state = match kind {
            Kind::Fresh | Kind::Ended => "fresh",
            Kind::Closed => "closed",
            _ => "serving",
        };
        assert_eq!(
            text(&read, "state"),
            state,
            "{key} ({kind:?}) stands elsewhere: {read:?}"
        );
        let expected = if kind == Kind::Ended {
            0
        } else {
            takes.get(key).map_or(0, Vec::len)
        };
        assert_eq!(
            number(&read, "taken"),
            expected as i64,
            "{key} ({kind:?}) holds another count than the takes it answered: {read:?}"
        );
        assert_eq!(
            number(&read, "ceiling"),
            16,
            "{key}: the added variable: {read:?}"
        );
        if kind == Kind::Signed {
            for (when, read) in [("as kept", &read), ("verified again", &again)] {
                assert!(
                    flag(read, "verified"),
                    "{key}: the note {when} does not verify: {read:?}"
                );
                assert_eq!(
                    number(read, "serial"),
                    notes.serial as i64,
                    "{key}: the note {when}: {read:?}"
                );
                assert_eq!(
                    text(read, "owner"),
                    notes.owner,
                    "{key}: the note {when}: {read:?}"
                );
                assert_eq!(
                    number(read, "rank"),
                    -2,
                    "{key}: rank's default {when}: {read:?}"
                );
                assert_eq!(
                    text(read, "label"),
                    "none",
                    "{key}: label's default {when}: {read:?}"
                );
            }
        }
        if kind == Kind::Sealed {
            assert!(
                flag(&read, "opened"),
                "{key}: the sealed note does not open: {read:?}"
            );
            assert_eq!(
                number(&read, "sealed_serial"),
                notes.serial as i64,
                "{key}: {read:?}"
            );
            assert_eq!(
                text(&read, "sealed_label"),
                "none",
                "{key}: label's default: {read:?}"
            );
        }
    }

    // 5. A rollback: the first build refuses what the next one saved, and leaves it.
    client.start(FIRST, None);
    let from = client.asked.len();
    for key in &live {
        client.ask(key, READ, &key_data(key), "");
    }
    client.settle(from);
    for asked in &client.asked[from..] {
        let reply = client.reply(asked).expect("answered");
        assert_eq!(
            reply.status,
            Some(RpcStatus::InternalError),
            "the first build served {}, which the next one saved: {reply:?}",
            asked.key
        );
    }
    client.stop();
    let untouched = stored(&scratch, &live);
    for key in &live {
        assert_eq!(
            untouched.get(key),
            after.get(key),
            "the rollback changed {key}"
        );
    }
}
