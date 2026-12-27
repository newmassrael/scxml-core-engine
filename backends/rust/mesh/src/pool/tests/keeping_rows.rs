// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A session whose machine keeps its tables by their rows in the store (docs/adr/0249): what each
//! write carries of them (D3), and the form a session is written in by a build that keeps them so,
//! or no longer does (D4, D5).

use super::unwritten::{ask, send, sessions_of};
use super::*;
use sce_rust_runtime::portable::Rows;
use sce_rust_runtime::saved_state::{
    map_read_into, map_rows_read_into, map_rows_to_saved, map_to_saved, SavedValue,
};
use sce_rust_runtime::BoundedMap;
use sce_rust_session_store::{TableChange, TableRow};

/// What `write` does to its table, as a line: the rows of a whole table, or those put (`+`) and
/// removed (`-`), each row as its key, its value and its place.
pub(super) fn told(write: &TableWrite<'_>) -> String {
    let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).expect("a JSON text");
    let row =
        |row: &TableRow| alloc::format!("{}={}@{}", text(&row.key), text(&row.value), row.place);
    let said: Vec<String> = match write.change {
        TableChange::Moved { removed, put } => put
            .iter()
            .map(|put| alloc::format!("+{}", row(put)))
            .chain(removed.iter().map(|key| alloc::format!("-{}", text(key))))
            .collect(),
        TableChange::Whole { rows } => core::iter::once("whole".to_string())
            .chain(rows.iter().map(row))
            .collect(),
        TableChange::Dropped => vec!["dropped".to_string()],
    };
    alloc::format!("{} of {}: {}", write.table, write.rows, said.join(" "))
}

/// A build of the directory's document.
#[derive(Clone, Copy)]
enum Build {
    /// Its first version, whose deployment keeps a session whole.
    Whole,
    /// Its first version, whose deployment keeps the tables by their rows.
    Rows,
    /// Its second version, by its rows: its document has no `teams`, and a migration that leaves
    /// the table out.
    Second,
    /// Its second version with no migration from the first.
    Unmigrated,
    /// Its second version, whose migration gives each person another key, by this rule.
    Rekeyed(fn(u32) -> u32),
}

impl Build {
    /// What names its version in a saved state.
    fn shape(self) -> &'static str {
        match self {
            Build::Whole | Build::Rows => "directory-1",
            Build::Second | Build::Unmigrated | Build::Rekeyed(_) => "directory-2",
        }
    }
}

type Table = BoundedMap<u32, u32, 16, Rows>;

/// A machine with the tables `people` and `teams`, asked over HTTP: `put` and `team` name a key
/// and its value of the one and the other, `remove` a key of `people`, and each request is answered
/// with how many people there are.
struct Directory {
    build: Build,
    people: Table,
    teams: Table,
    endpoint: SessionEndpoint<Wire, Clock>,
}

impl Directory {
    fn state(&self, variables: Vec<(String, Value)>) -> SavedState {
        SavedState {
            shape: self.build.shape().to_string(),
            configuration: vec!["serving".to_string()],
            current: "serving".to_string(),
            variables,
            history: Vec::new(),
            pending: Vec::new(),
            invokes: SavedInvokes::Resumed(Vec::new()),
            session_id: "directory".to_string(),
            incarnation: None,
            invoke_starts: Vec::new(),
            host_invokes: Vec::new(),
            host_invoke_starts: Vec::new(),
            host_invoke_token: 0,
            auto_send_seq: 0,
            external: Vec::new(),
            links: Vec::new(),
            revisions: Vec::new(),
            features: None,
        }
    }
}

/// The two numbers of `pair`.
fn pair_of(pair: &Value) -> (u32, u32) {
    match pair {
        Value::Array(items) => match items.as_slice() {
            [key, value] => (
                u32::from_saved(key, "the key").expect("a key"),
                u32::from_saved(value, "the value").expect("a value"),
            ),
            other => panic!("no pair: {other:?}"),
        },
        other => panic!("no pair: {other:?}"),
    }
}

impl SessionMachine for Directory {
    fn run(&mut self, calls: Vec<EngineCall>, _wall_now_ms: u64) -> bool {
        let mut stepped = false;
        for call in calls {
            let EngineCall::Raise(event) = call else {
                continue;
            };
            stepped = true;
            if event.name != "service.request.http" {
                continue;
            }
            let asked = json::parse(&event.metadata.data).expect("what is asked");
            for (member, table) in [("put", &mut self.people), ("team", &mut self.teams)] {
                if let Some(pair) = asked.member(member) {
                    let (key, value) = pair_of(pair);
                    table.put(key, value);
                }
            }
            if let Some(key) = asked.member("remove") {
                let key = u32::from_saved(key, "the key").expect("a key");
                self.people.remove(&key);
            }
            send(
                &self.endpoint,
                "requester",
                "service.response.http",
                &alloc::format!(r#"{{"people":{}}}"#, self.people.len()),
                &event.metadata.invoke_id,
            );
        }
        stepped
    }

    fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
        let whole = |table: &Table| map_to_saved(table, u32::to_saved, u32::to_saved);
        Ok(self.state(vec![
            ("people".to_string(), whole(&self.people)),
            ("teams".to_string(), whole(&self.teams)),
        ]))
    }

    fn save_rows(&self, wall_now_ms: u64) -> Result<(SavedState, Vec<SavedTable>), String> {
        let rows =
            |name, table: &Table| map_rows_to_saved(name, table, u32::to_saved, u32::to_saved);
        Ok(match self.build {
            Build::Whole => (self.save(wall_now_ms)?, Vec::new()),
            Build::Rows => (
                self.state(Vec::new()),
                vec![rows("people", &self.people), rows("teams", &self.teams)],
            ),
            Build::Second | Build::Unmigrated | Build::Rekeyed(_) => {
                (self.state(Vec::new()), vec![rows("people", &self.people)])
            }
        })
    }

    fn settle_tables(&mut self) {
        self.people.settle();
        self.teams.settle();
    }

    fn finished(&self) -> bool {
        false
    }
}

/// The factory of directories of one build, each with no one in it at first.
struct Directories(Build);

impl SessionFactory<Wire, Clock> for Directories {
    type Machine = Directory;

    fn start(
        &self,
        _tenure: &Arc<Tenure>,
        endpoint: &SessionEndpoint<Wire, Clock>,
        _wall_now_ms: u64,
    ) -> Result<Directory, String> {
        let table = || Table::with_seed(sce_rust_runtime::map_seed());
        Ok(Directory {
            build: self.0,
            people: table(),
            teams: table(),
            endpoint: Arc::clone(endpoint),
        })
    }

    fn restore(
        &self,
        tenure: &Arc<Tenure>,
        state: &SavedState,
        endpoint: &SessionEndpoint<Wire, Clock>,
        wall_now_ms: u64,
    ) -> Result<Directory, String> {
        self.restore_rows(tenure, state, &TablePlaces::new(), endpoint, wall_now_ms)
    }

    fn restore_rows(
        &self,
        tenure: &Arc<Tenure>,
        state: &SavedState,
        places: &TablePlaces,
        endpoint: &SessionEndpoint<Wire, Clock>,
        wall_now_ms: u64,
    ) -> Result<Directory, String> {
        let mut machine = self.start(tenure, endpoint, wall_now_ms)?;
        let own = state.shape == self.0.shape();
        if !own && matches!(self.0, Build::Unmigrated) {
            return Err("no migration reads its state".to_string());
        }
        let key = |held: &Value, what: &str| {
            u32::from_saved(held, what).map(|key| match self.0 {
                Build::Rekeyed(to) if !own => to(key),
                _ => key,
            })
        };
        let read = |table: &mut Table, name: &str| {
            let saved = state
                .variable(name)
                .map_err(|refusal| refusal.reason().to_string())?;
            match places.of(name) {
                Some(places) if own => {
                    map_rows_read_into(table, saved, name, Some(places), key, u32::from_saved)
                }
                _ => map_read_into(table, saved, name, key, u32::from_saved),
            }
            .map_err(|refusal| refusal.reason().to_string())
        };
        read(&mut machine.people, "people")?;
        if self.0.shape() == "directory-1" {
            read(&mut machine.teams, "teams")?;
        }
        Ok(machine)
    }
}

/// A pool of directories of `build` over `store`, in a process that starts under the name every
/// other of these tests' has.
fn directories(
    build: Build,
    store: &Arc<Flaky>,
    clock: &Clock,
) -> (Pool<Directories, Wire, Clock>, Wire) {
    let shared: Arc<dyn SessionStore> = Arc::clone(store) as Arc<dyn SessionStore>;
    sessions_of(Directories(build), "p1", shared, clock)
}

/// The answer of a directory with `n` people.
fn holds(n: u32) -> Vec<String> {
    vec![alloc::format!(r#"{{"people":{n}}}"#)]
}

/// What the saves `store` was asked for since this was last asked did to the tables.
fn moved(store: &Flaky) -> Vec<Vec<String>> {
    core::mem::take(&mut *lock(&store.tables))
}

/// The tables the store holds of the session of `r1`, put together, and whether it holds them by
/// their rows.
fn stored(store: &Flaky) -> (String, bool) {
    let loaded = checkpoint::load(&store.inner, "r1")
        .expect("read")
        .expect("saved");
    let tables = Value::Object(loaded.checkpoint.state.variables);
    (json::write(&tables), !loaded.tables.is_empty())
}

/// The checkpoint the store holds of the session of `r1`, as it was written.
fn text(store: &Flaky) -> String {
    let stored = store.inner.get("r1").expect("read").expect("saved");
    String::from_utf8(stored.state).expect("a JSON text")
}

/// D3: the first write of a session carries each table whole, and every later one what its run
/// moved: a row put, a value replaced at its place, a row removed. A run that replaced the value of
/// a row is written though the checkpoint says what it said, its number apart, and one that moved
/// no row is answered without a write. Red if the pool does not settle the tables at a write that
/// was answered, which then carries the rows again; if it takes an equal checkpoint for an equal
/// session, whose client is then answered what no store holds; or if a run that moved nothing is
/// written.
#[test]
fn a_write_carries_the_rows_its_run_moved() {
    let (store, clock) = (Arc::new(Flaky::default()), Clock::new());
    let (pool, wire) = directories(Build::Rows, &store, &clock);
    let steps: [(&str, u32, &[&str], &str); 6] = [
        (
            r#","put":[7,1]"#,
            1,
            &["people of 1: whole 7=1@0", "teams of 0: whole"],
            r#"{"people":[[7,1]],"teams":[]}"#,
        ),
        (
            r#","put":[3,5]"#,
            2,
            &["people of 2: +3=5@1"],
            r#"{"people":[[7,1],[3,5]],"teams":[]}"#,
        ),
        (
            r#","put":[7,2]"#,
            2,
            &["people of 2: +7=2@0"],
            r#"{"people":[[7,2],[3,5]],"teams":[]}"#,
        ),
        (
            r#","remove":7"#,
            1,
            &["people of 1: -7"],
            r#"{"people":[[3,5]],"teams":[]}"#,
        ),
        (
            r#","put":[7,3],"team":[1,9]"#,
            2,
            &["people of 2: +7=3@2", "teams of 1: +1=9@0"],
            r#"{"people":[[3,5],[7,3]],"teams":[[1,9]]}"#,
        ),
        ("", 2, &[], r#"{"people":[[3,5],[7,3]],"teams":[[1,9]]}"#),
    ];
    for (n, (asked, people, rows, holding)) in (1..).zip(steps) {
        assert_eq!(ask(&pool, &wire, asked, n), holds(people), "request {n}");
        let expected: Vec<Vec<&str>> = match rows {
            [] => Vec::new(),
            rows => vec![rows.to_vec()],
        };
        assert_eq!(moved(&store), expected, "request {n}");
        assert_eq!(stored(&store), (holding.to_string(), true), "request {n}");
    }
    assert!(pool.take_errors().is_empty());
}

/// D3: a write that failed leaves the rows it carried to the next one, which carries them with its
/// own, and both requests are answered by it. Red if the pool settles the tables at a write that
/// was not answered as made: the row of the first is then in no write, and the store refuses the
/// session at its next load, whose count it has not.
#[test]
fn a_write_that_failed_leaves_its_rows_to_the_next() {
    let (store, clock) = (Arc::new(Flaky::default()), Clock::new());
    let (pool, wire) = directories(Build::Rows, &store, &clock);
    ask(&pool, &wire, r#","put":[7,1]"#, 1);
    moved(&store);
    let before = text(&store);

    store.failing.store(true, Ordering::SeqCst);
    let answered = ask(&pool, &wire, r#","put":[3,5]"#, 2);
    assert!(answered.is_empty(), "answered unsaved: {answered:?}");
    assert_eq!(moved(&store), [["people of 2: +3=5@1"]]);
    assert_eq!(text(&store), before, "the store kept nothing of it");

    store.failing.store(false, Ordering::SeqCst);
    let answered = ask(&pool, &wire, r#","put":[4,6]"#, 3);
    assert_eq!(answered, [holds(2), holds(3)].concat());
    assert_eq!(moved(&store), [["people of 3: +3=5@1 +4=6@2"]]);
    assert_eq!(
        stored(&store),
        (
            r#"{"people":[[7,1],[3,5],[4,6]],"teams":[]}"#.to_string(),
            true
        )
    );
}

/// D3: a write that failed may be in the store all the same, its answer lost. The next one names
/// its row again over a version that is gone, and is refused, so the pool lets the session go, and
/// the process that serves it next goes on from the rows the store holds: no row is lost and none
/// is put twice. Red if the version is not asked for, or if a table is settled at places the store
/// did not say.
#[test]
fn a_write_the_store_kept_unanswered_is_gone_on_from() {
    let (store, clock) = (Arc::new(Flaky::default()), Clock::new());
    let (pool, wire) = directories(Build::Rows, &store, &clock);
    ask(&pool, &wire, r#","put":[7,1]"#, 1);
    store.failing.store(true, Ordering::SeqCst);
    store.unanswered.store(true, Ordering::SeqCst);
    assert!(ask(&pool, &wire, r#","put":[3,5]"#, 2).is_empty());
    let kept = r#"{"people":[[7,1],[3,5]],"teams":[]}"#.to_string();
    assert_eq!(
        stored(&store),
        (kept.clone(), true),
        "kept, and not said so"
    );

    store.failing.store(false, Ordering::SeqCst);
    assert!(ask(&pool, &wire, r#","put":[4,6]"#, 3).is_empty());
    assert!(!pool.is_live("r1"));
    assert_eq!(stored(&store), (kept, true));
    moved(&store);

    let (next, wire) = directories(Build::Rows, &store, &clock);
    assert_eq!(ask(&next, &wire, r#","put":[4,6]"#, 4), holds(3));
    assert_eq!(moved(&store), [["people of 3: +4=6@2"]]);
    assert_eq!(
        stored(&store),
        (
            r#"{"people":[[7,1],[3,5],[4,6]],"teams":[]}"#.to_string(),
            true
        )
    );
}

/// D5: a session is written in the form the build that serves it keeps, whichever it was kept in,
/// and what it held goes over: from whole to rows and back, from rows to rows by what moved alone,
/// and to a second version by each table whole, the ones it has no more dropped. A session kept
/// whole is written byte for byte as one that never was kept otherwise. A second version that has
/// no migration refuses, and the store keeps what it held.
///
/// Red if the pool forgets what the store holds by rows: they then stay beside a checkpoint that
/// does not name them, which no build reads again. Red if a table is taken for settled that was
/// read by another version, whose rows were written by the first and are never written again.
#[test]
fn a_session_is_written_in_the_form_its_build_keeps() {
    let kept = |builds: &[Build]| {
        let (store, clock) = (Arc::new(Flaky::default()), Clock::new());
        let mut n = 0;
        let mut said = Vec::new();
        for build in builds {
            let (pool, wire) = directories(*build, &store, &clock);
            // The first process puts two people and a team, and each later one a person more.
            let asked = if n == 0 {
                vec![r#","put":[7,1],"team":[1,9]"#, r#","put":[3,5]"#]
            } else {
                vec![r#","put":[4,6]"#]
            };
            for asked in asked {
                n += 1;
                ask(&pool, &wire, asked, n);
            }
            said = moved(&store);
            // Nobody waits for the process that ended; the next one goes on under its lease.
            drop(pool);
        }
        (store, said)
    };
    let of_first = |table: &str| alloc::format!(r#"{{"people":{table},"teams":[[1,9]]}}"#);
    let three = "[[7,1],[3,5],[4,6]]";
    let whole = "people of 3: whole 7=1@0 3=5@1 4=6@2";

    let (store, said) = kept(&[Build::Whole, Build::Rows]);
    assert_eq!(said, [[whole, "teams of 1: whole 1=9@0"]]);
    assert_eq!(stored(&store), (of_first(three), true));

    let (store, said) = kept(&[Build::Rows, Build::Rows]);
    assert_eq!(said, [["people of 3: +4=6@2"]]);
    assert_eq!(stored(&store), (of_first(three), true));

    let (store, said) = kept(&[Build::Rows, Build::Whole]);
    assert_eq!(said, [["people of 0: dropped", "teams of 0: dropped"]]);
    assert_eq!(stored(&store), (of_first(three), false));
    let (always, said) = kept(&[Build::Whole, Build::Whole]);
    assert_eq!(said, [Vec::<String>::new()], "it has no table to write");
    assert_eq!(text(&store), text(&always));
    assert!(text(&always).starts_with(r#"{"format":1,"#));

    let (store, said) = kept(&[Build::Rows, Build::Second]);
    assert_eq!(said, [[whole, "teams of 0: dropped"]]);
    let of_second = alloc::format!(r#"{{"people":{three}}}"#);
    assert_eq!(stored(&store), (of_second.clone(), true));

    let (store, said) = kept(&[Build::Whole, Build::Second]);
    assert_eq!(said, [[whole]]);
    assert_eq!(stored(&store), (of_second, true));

    let (store, _) = kept(&[Build::Rows]);
    let before = text(&store);
    let (pool, wire) = directories(Build::Unmigrated, &store, &Clock::new());
    ask(&pool, &wire, r#","put":[4,6]"#, 3);
    let errors = pool.take_errors();
    assert!(
        errors.iter().any(|error| matches!(
            error,
            PoolError::NotBuilt { reason, .. } if reason == "no migration reads its state"
        )),
        "{errors:?}"
    );
    assert_eq!(text(&store), before);
    assert_eq!(stored(&store), (of_first("[[7,1],[3,5]]"), true));
}

/// D3 and D5: a later version whose migration gives an entry another key writes the table whole, so
/// the write that puts the row under its new key is the one that takes the old one away. One whose
/// migration makes two keys one is no table: the session is refused, by the table and the entry, and
/// the store keeps what it held.
///
/// Red if the rows of the version before are taken for settled, which leaves an entry under both
/// keys, or if the later of two entries takes the place of the other, which loses one unsaid.
#[test]
fn a_migration_that_moves_a_key_moves_its_row_and_one_that_joins_two_is_refused() {
    let (store, clock) = (Arc::new(Flaky::default()), Clock::new());
    let (pool, wire) = directories(Build::Rows, &store, &clock);
    ask(&pool, &wire, r#","put":[7,1]"#, 1);
    ask(&pool, &wire, r#","put":[3,5]"#, 2);
    drop(pool);
    let before = text(&store);

    let (pool, wire) = directories(Build::Rekeyed(|key| key % 4), &store, &clock);
    ask(&pool, &wire, r#","put":[4,6]"#, 3);
    let errors = pool.take_errors();
    assert!(
        errors.iter().any(|error| matches!(
            error,
            PoolError::NotBuilt { reason, .. }
                if reason == "'people[1]' holds a key an entry before it holds"
        )),
        "{errors:?}"
    );
    assert_eq!(text(&store), before);
    assert_eq!(
        stored(&store),
        (r#"{"people":[[7,1],[3,5]],"teams":[]}"#.to_string(), true)
    );
    drop(pool);

    let (pool, wire) = directories(Build::Rekeyed(|key| key + 100), &store, &clock);
    ask(&pool, &wire, r#","put":[4,6]"#, 4);
    assert_eq!(
        moved(&store).last(),
        Some(&vec![
            "people of 3: whole 107=1@0 103=5@1 4=6@2".to_string(),
            "teams of 0: dropped".to_string()
        ])
    );
    assert_eq!(
        stored(&store),
        (r#"{"people":[[107,1],[103,5],[4,6]]}"#.to_string(), true)
    );
}
