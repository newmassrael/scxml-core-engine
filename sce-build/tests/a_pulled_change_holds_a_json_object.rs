// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A JSON object of no schema in a change a session pulls of an outside source
//! (docs/adr/0163, "Amendment (2026-12-25)", A1 and A6; docs/adr/0243, D2 and D3):
//! the record of a change of a page holds one, present or absent, and no other type
//! of a seam does. The body that hands a change over makes the value by the one
//! reader of the type, which is the type's only way in, so a text the reader refuses
//! makes no entry; and an entry is one byte string for one value, however the source
//! spelled it, so an item pulled again unchanged is the version already held.
//!
//! The object is the one the record confirms: 16384 bytes, four levels, 64 members.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common;

use sce_build::forge::codegen_matrix::language_wire_name;
use sce_build::generator::Language;
use sce_build::toolchain;

/// The object a change holds.
const OBJECT: &str = "json_object[16384, depth 4, members 64]";

/// The place a refusal says a seam holds one in.
const STANDS: &str = "a change of the page of an operation of a seam that pulls";

/// The amendment and the part of it a refusal of a place names.
const PLACES: &str = "Amendment (2026-12-25)\", A1";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The event schema `item`, whose fields beside the time of change are `fields`.
fn item(fields: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="item" sce:event-name="tracker.item">
  <datamodel>
    <data id="title" sce:type="string[32]" sce:direction="in"/>
{fields}
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>
"#
    )
}

/// An object, and one that may be absent.
fn objects() -> String {
    format!(
        r#"    <data id="extra" sce:type="{OBJECT}" sce:direction="in"/>
    <data id="more" sce:type="optional&lt;json_object[32, depth 2, members 4]&gt;" sce:direction="in"/>"#
    )
}

/// The seam `tracker`: `world` and the operation `changes`, which pulls a page of
/// `item`, then `more`.
fn tracker(world: &str, more: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="tracker">
  <sce:import kind="enum" src="sce:std/journal/pull_outcome.scxml" as="pull_outcome"/>
  <sce:import kind="event-schema" src="sce:std/journal/pulled.scxml" as="pulled"/>
  <sce:import kind="event-schema" src="item.scxml" as="item"/>
{world}
  <sce:operation name="changes" result="record:pulled" waits="true" pull="true" page="item">
    <sce:param name="cursor" type="bytes[journal_cursor=1024]"/>
    <sce:returns within="5000000us"/>
  </sce:operation>
{more}
</scxml>
"#
    )
}

/// A statechart that pulls the changes of `tracker` into the stream `tickets`.
const WATCHER: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="watcher">
  <sce:import kind="enum" src="sce:std/journal/pull_outcome.scxml" as="pull_outcome"/>
  <sce:import kind="seam" src="tracker.scxml" as="tracker"/>
  <state id="idle">
    <transition event="pull" target="pulling"/>
  </state>
  <state id="pulling">
    <invoke type="sce:seam" id="pull" sce:operation="tracker.changes" sce:observes="tickets"/>
    <transition event="done.invoke.pull" target="idle"/>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="broken"/>
  </state>
  <final id="broken"/>
</scxml>
"#;

/// The seam, its record and the machine that calls it, written into `work`.
fn write_documents(work: &Path, seam: &str) {
    for (name, text) in [
        ("item.scxml", item(&objects())),
        ("tracker.scxml", seam.to_string()),
        ("watcher.scxml", WATCHER.to_string()),
    ] {
        std::fs::write(work.join(name), text).expect("write a document");
    }
}

/// `sce-codegen <args> <doc>`: whether it passed, and what it said.
fn codegen(args: &[&str], doc: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(doc)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// The seam `seam`, beside its record, is refused on the lane that serves the type
/// with `generate/unsupported-feature`, naming each of `naming` and where the type
/// stands. A check that names no backend answers with the verdict of each and passes.
fn refused(what: &str, seam: &str, naming: &[&str]) {
    let work = tempfile::tempdir().expect("tempdir");
    write_documents(work.path(), seam);
    let (ok, said) = codegen(&["check", "-l", "rust"], &work.path().join("tracker.scxml"));
    assert!(!ok, "{what} is accepted:\n{said}");
    assert!(
        said.contains("\"code\":\"generate/unsupported-feature\""),
        "{what}: {said}"
    );
    for named in naming.iter().chain(&[STANDS, PLACES]) {
        // A message is JSON text in the record.
        let named = named.replace('"', "\\\"");
        assert!(
            said.contains(&named),
            "{what} does not name {named}: {said}"
        );
    }
}

/// A1: a change of a page holds an object, and one that may be absent. Red if
/// `check_records` holds a page's record to what an operation answers, or if the
/// seam's import of the record is a place that holds none.
#[test]
fn the_record_of_a_change_of_a_page_holds_one() {
    let work = tempfile::tempdir().expect("tempdir");
    write_documents(work.path(), &tracker("", ""));
    for doc in ["tracker.scxml", "watcher.scxml"] {
        let (ok, said) = codegen(&["check", "-l", "rust"], &work.path().join(doc));
        assert!(ok, "{doc}:\n{said}");
    }
}

/// A1: every other type of a seam refuses one by name and says where one stands: a
/// field of the world's state and of the seam's, a parameter and the result of a
/// world call, a parameter and the result of an operation, and the record an
/// operation answers, one a page holds as well among them. Red if one is refused as a
/// type of no bound, or by a sentence that leaves the place that takes one out.
#[test]
fn every_other_type_of_a_seam_refuses_one_by_name() {
    let field = format!(r#"<sce:field name="held" type="{OBJECT}" initial="{{}}"/>"#);
    let param = format!(r#"<sce:param name="extra" type="{OBJECT}"/>"#);
    let cases = [
        (
            "a field of the world's state",
            tracker(
                &format!("  <sce:world><sce:world-state>{field}</sce:world-state></sce:world>"),
                "",
            ),
        ),
        (
            "a parameter of a world call",
            tracker(
                &format!(r#"  <sce:world><sce:call name="put">{param}</sce:call></sce:world>"#),
                "",
            ),
        ),
        (
            "the result of a world call",
            tracker(
                &format!(r#"  <sce:world><sce:call name="get" result="{OBJECT}"/></sce:world>"#),
                "",
            ),
        ),
        (
            "a field of the seam's state",
            tracker(&format!("  <sce:state>{field}</sce:state>"), ""),
        ),
        (
            "a parameter of an operation",
            tracker(
                "",
                &format!(r#"  <sce:operation name="put" result="bool">{param}</sce:operation>"#),
            ),
        ),
        (
            "the result of an operation",
            tracker(
                "",
                &format!(r#"  <sce:operation name="get" result="{OBJECT}"/>"#),
            ),
        ),
    ];
    for (what, seam) in cases {
        refused(what, &seam, &[OBJECT]);
    }
    refused(
        "a record an operation answers, though a page holds it too",
        &tracker("", r#"  <sce:operation name="one" result="record:item"/>"#),
        &["'extra'", OBJECT],
    );
}

/// A5: no lane but Rust makes one of a change. A lane that generates no seam, and
/// one whose machine calls none that waits, refuses the seam and the machine that
/// calls it before it reads a page, and the record itself names the type. Red if a
/// lane other than Rust takes any of the three.
#[test]
fn no_other_lane_takes_a_change_that_holds_one() {
    let work = tempfile::tempdir().expect("tempdir");
    write_documents(work.path(), &tracker("", ""));
    for lang in Language::ALL {
        if *lang == Language::Rust {
            continue;
        }
        let name = language_wire_name(*lang);
        for doc in ["item.scxml", "tracker.scxml", "watcher.scxml"] {
            let (ok, said) = codegen(&["check", "-l", name], &work.path().join(doc));
            assert!(!ok, "{name} takes {doc}:\n{said}");
            assert!(
                said.contains("\"code\":\"generate/unsupported-feature\""),
                "{name} refuses {doc} by name:\n{said}"
            );
            if doc == "item.scxml" {
                assert!(
                    said.contains(&format!("the {name} backend does not serve one")),
                    "{name} names the type:\n{said}"
                );
            }
        }
    }
}

/// The program [`a_change_is_made_by_the_reader_and_is_one_entry_for_one_value`] runs,
/// each `@NAME@` the path of a generated file. It prints `pulled 5` when every
/// assertion holds.
const PROGRAM: &str = r##"#![deny(warnings)]

#[allow(dead_code)]
#[path = "@ITEM@"]
mod item;
#[allow(dead_code)]
#[path = "@PULLED@"]
mod pulled;
#[allow(dead_code)]
#[path = "@PULL_OUTCOME@"]
mod pull_outcome;
#[allow(dead_code)]
#[path = "@TRACKER@"]
mod tracker;
#[path = "@WATCHER@"]
mod watcher;

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};

use item::ItemPayload;
use pull_outcome::PullOutcome;
use pulled::PulledPayload;
use sce_forge_runtime::portable::{Heap, Inline, SceBytes, SceString};
use sce_rust_runtime::json_object::{read, Refusal};
use sce_rust_runtime::{
    Engine, ObservedChange, SceClock, SeamCall, SeamCallCancel, SeamCallRunner,
};
use tracker::{
    Tracker, TrackerBytesJournalCursor, TrackerCaller, TrackerCalls, TrackerChangesChange,
    TrackerChangesEntry, TrackerChangesPage, TrackerWorld,
};
use watcher::{WatcherActions, WatcherPolicy, WatcherSeams, WatcherState};

/// What the source says of an item: its extra fields as it spells them, and more of
/// them where it holds any.
type Said = (String, Option<&'static str>);

/// The other system, which only makes the handle of a call here.
struct Source;

impl TrackerWorld for Source {
    type Call = Vec<u8>;

    fn call(&mut self, identity: &[u8]) -> Self::Call {
        identity.to_vec()
    }
}

/// The change the source's `said` is, read by the one reader of the type.
fn change(said: &Said) -> Result<TrackerChangesEntry, Refusal> {
    let (extra, more) = said;
    Ok(TrackerChangesEntry {
        origin: SceString::from_text("item-7").expect("an origin within its bound"),
        version: SceBytes::new(),
        change: TrackerChangesChange::Item(ItemPayload::<Heap> {
            title: SceString::from_text("Draft").expect("a title within its bound"),
            extra: read(extra)?,
            more: more.map(read).transpose()?,
            at: 1_700_000_000_000,
        }),
    })
}

/// A body that answers each call with what the source says next, and keeps why it
/// could not.
struct Reader {
    says: VecDeque<Vec<Said>>,
    refused: Vec<Refusal>,
}

impl Tracker<Source> for Reader {
    fn changes(
        &mut self,
        _world: &mut Source,
        _call: Vec<u8>,
        page: &mut TrackerChangesPage,
        _cursor: &TrackerBytesJournalCursor,
    ) -> PulledPayload<Inline> {
        let says = self.says.pop_front().expect("the source says a page a call");
        let changes: Result<Vec<_>, _> = says.iter().map(change).collect();
        match changes {
            Ok(changes) => {
                let count = u16::try_from(changes.len()).expect("a page's worth");
                for entry in changes {
                    assert!(page.push(entry).is_ok(), "a page's worth");
                }
                answer(PullOutcome::Pulled, b"c2", count)
            }
            Err(why) => {
                self.refused.push(why);
                answer(PullOutcome::Malformed, b"", 0)
            }
        }
    }
}

/// The record a call answers.
fn answer(outcome: PullOutcome, next: &[u8], changes: u16) -> PulledPayload<Inline> {
    PulledPayload {
        outcome,
        next: SceBytes::from_slice(next).expect("a cursor within its bound"),
        more: false,
        changes,
    }
}

fn still() -> u64 {
    0
}

struct Host {
    tracker: TrackerCaller<Reader, Source, fn() -> u64>,
}

impl WatcherSeams for Host {
    fn tracker(&mut self) -> &mut dyn TrackerCalls {
        &mut self.tracker
    }
}

impl WatcherActions for Host {}

/// A runner that holds each call it is given until it is run.
#[derive(Clone, Default)]
struct Holding(Arc<Mutex<Vec<SeamCall>>>);

impl SeamCallRunner for Holding {
    fn start(&mut self, call: SeamCall) {
        self.0.lock().expect("the calls").push(call);
    }

    fn cancel(&mut self, _cancel: SeamCallCancel) {}
}

type Machine = Engine<WatcherPolicy<Host>>;

/// One pull: the call is run on a thread of its own, as a runner runs it, and its
/// completion taken in; what the session took in of it.
fn pull(engine: &mut Machine, runner: &Holding) -> Vec<ObservedChange> {
    engine.raise_external_by_name("pull", "");
    engine.tick();
    let call = runner.0.lock().expect("the calls").remove(0);
    let taken = std::thread::spawn(move || call.run()).join().expect("the call ends");
    assert!(taken, "the inbox takes the completion");
    engine.tick();
    assert_eq!(
        engine.get_active_states().into_iter().collect::<Vec<_>>(),
        [WatcherState::Idle],
        "the completion was taken"
    );
    engine.take_observed()
}

fn main() {
    // One value, spelled twice: members in another order, a letter escaped, a number
    // written two ways; then the same with one number another.
    let once = r#"{"b":[1.0,{"n":9007199254740993}],"a":"\u0041"}"#;
    let again = r#"{ "a" : "A", "b" : [ 10e-1, { "n" : 9007199254740993.0 } ] }"#;
    let other = r#"{"b":[1.0,{"n":9007199254740992}],"a":"A"}"#;
    let canonical = r#"{"a":"A","b":[1,{"n":9007199254740993}]}"#;
    // The longest value there is, a byte past it, and a text of each other class the
    // reader refuses.
    let of_length = |bytes: usize| format!(r#"{{"a":"{}"}}"#, "x".repeat(bytes - 8));
    let of_members = |count: usize| {
        let members: Vec<String> = (0..count).map(|name| format!("\"{name}\":0")).collect();
        format!("{{{}}}", members.join(","))
    };
    let refusals = [
        (of_length(16385), Refusal::TooLong { bytes: 16384 }),
        (r#"{"a":[[[[]]]]}"#.to_string(), Refusal::TooDeep { depth: 4 }),
        (of_members(65), Refusal::TooMany { members: 64 }),
        (r#"{"a":1,"\u0061":2}"#.to_string(), Refusal::NotJson),
        (r#"{"a":1e1000000000}"#.to_string(), Refusal::OutOfRange),
        (r#"{"a":"\u0000"}"#.to_string(), Refusal::NulInText),
        ("[]".to_string(), Refusal::WrongKind),
    ];

    let mut says: VecDeque<Vec<Said>> = VecDeque::from([
        vec![(once.to_string(), Some(r#"{"z":1E1}"#))],
        vec![(again.to_string(), Some(r#"{"z":10}"#))],
        vec![(other.to_string(), Some(r#"{"z":10}"#))],
        vec![(once.to_string(), None), (of_length(16384), None)],
    ]);
    for (text, _) in &refusals {
        // A change the source says well stands before the one it does not.
        says.push_back(vec![(once.to_string(), None), (text.clone(), None)]);
    }
    let runner = Holding::default();
    let host = Host {
        tracker: TrackerCaller::new(
            Reader { says, refused: Vec::new() },
            Source,
            still as fn() -> u64,
        ),
    };
    let mut engine = Engine::new(
        WatcherPolicy::new_with_identity("watcher-root", [0x5C; 16], host).expect("an Nmtoken"),
    );
    engine.set_clock(SceClock::Manual(0));
    engine.serve_seam_calls(runner.clone());
    let Ok(()) = engine.initialize();

    let mut seen = 0;
    let mut one = |engine: &mut Machine| {
        let mut taken = pull(engine, &runner);
        assert_eq!(taken.len(), 1, "one change a page");
        seen += 1;
        let change = taken.remove(0).change;
        assert_eq!(change.origin, "item-7");
        assert!(change.version.is_empty(), "the source states no version");
        assert_eq!(change.entry.schema, "tracker.item");
        change.entry.data
    };
    let first = one(&mut engine);
    assert_eq!(first, one(&mut engine), "one value is one entry, however it was spelled");
    assert_ne!(first, one(&mut engine), "another value inside the object is another entry");
    let holds = |data: &[u8], text: &str| {
        data.windows(text.len()).any(|bytes| bytes == text.as_bytes())
    };
    assert!(holds(&first, canonical), "an entry holds the object's canonical text");
    assert!(holds(&first, r#"{"z":10}"#), "and that of the one that may be absent");
    assert!(holds(&first, "more"), "under its field");

    let page = pull(&mut engine, &runner);
    let lengths: Vec<usize> = page.iter().map(|seen| seen.change.entry.data.len()).collect();
    assert_eq!(page.len(), 2, "the page of two changes: {lengths:?}");
    seen += page.len();
    assert!(!holds(&page[0].change.entry.data, "more"), "an absent object has no key");
    assert!(
        holds(&page[1].change.entry.data, &of_length(16384)),
        "the longest value is an entry whole"
    );

    // A text the reader refuses makes no change, so the page holds nothing, the change
    // before it included, and the cursor stays.
    let cursor = BTreeMap::from([("tickets".to_string(), b"c2".to_vec())]);
    for (text, _) in &refusals {
        assert!(pull(&mut engine, &runner).is_empty(), "no entry of {text:.32}");
        assert_eq!(*engine.cursors(), cursor, "the cursor stays past {text:.32}");
    }
    assert_eq!(
        engine.policy().actions().tracker.body().refused,
        refusals.map(|(_, why)| why),
        "each text was refused by its class"
    );

    // A page is lent from the frame of the call's body, and holds no object in place.
    let lent = std::mem::size_of::<TrackerChangesPage>();
    assert!(lent < 64 * 1024, "a page of 64 changes takes {lent} bytes");
    println!("pulled {seen}");
}
"##;

/// A6 and docs/adr/0243, D3: a session pulls changes that hold an object. The body
/// makes each object by the reader of the type, so a text past a bound, or no value of
/// the type, ends the call `malformed` with no entry; two spellings of one value are
/// one entry's bytes, which an item with no version is told apart by, and another value
/// is another's; and the longest value there is crosses whole, on a runner's thread,
/// from a page that keeps no object in place. Red if the machine writes a change's
/// object otherwise than as its canonical text, if a page keeps each object inline, or
/// if a change could be made of a text the reader did not take.
#[test]
fn a_change_is_made_by_the_reader_and_is_one_entry_for_one_value() {
    let Some(cargo) = toolchain::locate("cargo") else {
        toolchain::skipped(
            "a_change_is_made_by_the_reader_and_is_one_entry_for_one_value: cargo not on PATH",
        );
        return;
    };
    let work = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("pulled_json_object");
    let _ = std::fs::remove_dir_all(&work);
    let project = work.join("project");
    let out = work.join("out");
    std::fs::create_dir_all(project.join("src")).expect("create the scratch");
    std::fs::create_dir_all(&out).expect("create the output directory");
    write_documents(&work, &tracker("", ""));
    let path = |path: &Path| path.to_str().expect("a UTF-8 path").to_string();
    let library = repo_root().join("stdlib/journal");
    let mut program = PROGRAM.to_string();
    for (name, doc, written) in [
        ("@ITEM@", work.join("item.scxml"), "item.rs"),
        ("@PULLED@", library.join("pulled.scxml"), "pulled.rs"),
        (
            "@PULL_OUTCOME@",
            library.join("pull_outcome.scxml"),
            "pull_outcome.rs",
        ),
        ("@TRACKER@", work.join("tracker.scxml"), "tracker.rs"),
        ("@WATCHER@", work.join("watcher.scxml"), "watcher_sm.rs"),
    ] {
        let (ok, said) = codegen(&["generate", "-l", "rust", "-o", &path(&out)], &doc);
        assert!(ok, "{} generates for Rust:\n{said}", doc.display());
        let unit = out.join(written);
        assert!(unit.is_file(), "{} is written", unit.display());
        program = program.replace(name, &path(&unit));
    }
    std::fs::write(
        project.join("Cargo.toml"),
        format!(
            "[package]\nname = \"pulled-json-object-check\"\nversion = \"0.0.0\"\nedition = \"2021\"\npublish = false\n\n\
             [dependencies]\nsce-rust-runtime = {{ path = {:?}, features = [\"record-cbor\"] }}\n\
             sce-forge-runtime = {{ path = {:?}, default-features = false, features = [\"alloc\"] }}\n\n[workspace]\n",
            path(&repo_root().join("backends/rust/runtime")),
            path(&repo_root().join("backends/rust/forge-runtime")),
        ),
    )
    .expect("write the manifest");
    std::fs::write(project.join("src/main.rs"), program).expect("write the program");
    let manifest = project.join("Cargo.toml");
    let target_dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("pulled_json_object_rust_target");
    let run = common::run_cargo_offline_first(&project, || {
        let mut build = Command::new(&cargo);
        build
            .args(["run", "--quiet", "--manifest-path"])
            .arg(&manifest)
            .env("CARGO_TARGET_DIR", &target_dir);
        build
    });
    let printed = String::from_utf8_lossy(&run.output.stdout).into_owned();
    assert!(
        run.output.status.success(),
        "the machine compiles and pulls:\nstdout: {printed}\nstderr: {}",
        String::from_utf8_lossy(&run.output.stderr)
    );
    assert_eq!(printed.trim(), "pulled 5", "the program ran to its end");
}
