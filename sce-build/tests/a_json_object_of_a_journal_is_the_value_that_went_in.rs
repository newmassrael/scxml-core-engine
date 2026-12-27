// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A JSON object of no schema in a fact of the event journal (docs/adr/0163,
//! "Amendment (2026-12-25)", A1 and A6): a machine says a fact that holds one, its
//! entry is one byte string for one value however the value was spelled, and a
//! document that reads a page of the journal takes the object out of the case of the
//! union the page hands it, and compares it with one that arrived spelled another way.
//!
//! A page wraps the object in four containers of its own (the payload, its entries,
//! the entry and the fact), so a fact holds one of sixty levels at most, and the
//! deepest crosses the whole way here.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common;

use sce_build::toolchain;

/// The levels the deepest object a page hands out may have: the depth a runtime
/// reads a JSON text to, less the four containers of the page.
const DEEPEST: u32 = 60;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The type of the object a fact holds, of `depth` levels.
fn object(depth: u32) -> String {
    format!("json_object[128, depth {depth}, members 8]")
}

/// The event schema `name` of `event`, holding `fields`.
fn schema(name: &str, event: &str, fields: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="{event}">
  <datamodel>
    {fields}
  </datamodel>
</scxml>
"#
    )
}

/// A field `extra` of [`object`] of `depth`.
fn extra(depth: u32) -> String {
    format!(
        r#"<data id="extra" sce:type="{}" sce:direction="in"/>"#,
        object(depth)
    )
}

const KIND: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="fact_kind" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="noted" value="0"/>
      <sce:variant name="dropped" value="1"/>
    </data>
  </datamodel>
</scxml>
"#;

const FACTS: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="union" name="item_facts">
  <sce:import kind="enum" src="fact_kind.scxml" as="Kind"/>
  <sce:import kind="event-schema" src="item_noted.scxml" as="Noted"/>
  <sce:import kind="event-schema" src="item_dropped.scxml" as="Dropped"/>
  <datamodel>
    <data id="kind" sce:type="enum:Kind">
      <sce:case variant="noted" record="Noted"/>
      <sce:case variant="dropped" record="Dropped"/>
    </data>
  </datamodel>
</scxml>
"#;

/// The document of `items`: it says `item.noted` with the object an `item.changed`
/// carries, and `item.dropped` on `item.lost`.
const ITEMS: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="items">
  <sce:import kind="event-schema" src="item_changed.scxml" as="Changed"/>
  <sce:import kind="event-schema" src="item_noted.scxml" as="Noted"/>
  <sce:import kind="event-schema" src="item_dropped.scxml" as="Dropped"/>
  <state id="s">
    <transition event="item.changed" type="internal">
      <send type="sce:journal" event="item.noted">
        <param name="extra" expr="_event.data.extra"/>
      </send>
    </transition>
    <transition event="item.lost" type="internal">
      <send type="sce:journal" event="item.dropped">
        <param name="reason" expr="'worn'"/>
      </send>
    </transition>
  </state>
</scxml>
"#;

/// The document of `view`, whose variables hold objects of `depth` levels: it keeps
/// the object an `item.known` carries in `held` and reads a page of the journal of
/// `items`. Of each fact of the page that notes one, `same` counts those whose object
/// is the one `held` holds, and `read` takes the object, so it holds the last.
fn view(depth: u32) -> String {
    let optional = format!("optional&lt;{}&gt;", object(depth));
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="view">
  <sce:import kind="event-schema" src="sce:std/host/journal_read_request.scxml" as="ReadRequest"/>
  <sce:import kind="event-schema" src="sce:std/host/journal_read_result.scxml" as="ReadResult"/>
  <sce:import kind="event-schema" src="item_known.scxml" as="Known"/>
  <sce:import kind="event-schema" src="item_noted.scxml" as="Noted"/>
  <sce:import kind="event-schema" src="item_dropped.scxml" as="Dropped"/>
  <sce:import kind="union" src="item_facts.scxml" as="Facts"/>
  <sce:import kind="enum" src="fact_kind.scxml" as="Kind"/>
  <datamodel>
    <data id="held" sce:type="{optional}" expr="null" sce:direction="out"/>
    <data id="read" sce:type="{optional}" expr="null" sce:direction="out"/>
    <data id="same" sce:type="uint32" expr="0" sce:direction="out"/>
    <data id="key" sce:type="string[256]" expr="''"/>
  </datamodel>
  <state id="idle">
    <transition event="item.known" target="reading">
      <assign location="held" expr="_event.data.extra"/>
    </transition>
  </state>
  <state id="reading">
    <invoke type="sce-host-journal-read" id="page" sce:journal="items" sce:entries="Facts"
            sce:request="ReadRequest" sce:result="ReadResult">
      <param name="key" expr="key"/>
      <param name="as_of_position" expr="0"/>
      <param name="valid_ms" expr="1700000000000"/>
      <param name="after_valid_ms" expr="0"/>
      <param name="after_position" expr="0"/>
      <param name="limit" expr="16"/>
    </invoke>
    <transition event="done.invoke.page" target="idle">
      <foreach array="_event.data.entries" item="entry">
        <if cond="entry.fact.kind === Kind.noted">
          <if cond="entry.fact.extra === held">
            <assign location="same" expr="same + 1"/>
          </if>
          <assign location="read" expr="entry.fact.extra"/>
        </if>
      </foreach>
    </transition>
  </state>
</scxml>
"#
    )
}

/// Every document of the two machines, the object of a fact of `depth` levels,
/// written into `work`.
fn write_documents(work: &Path, depth: u32) {
    let extra = extra(depth);
    let reason = r#"<data id="reason" sce:type="string[16]" sce:direction="in"/>"#;
    for (name, text) in [
        (
            "item_changed.scxml",
            schema("item_changed", "item.changed", &extra),
        ),
        (
            "item_known.scxml",
            schema("item_known", "item.known", &extra),
        ),
        (
            "item_noted.scxml",
            schema("item_noted", "item.noted", &extra),
        ),
        (
            "item_dropped.scxml",
            schema("item_dropped", "item.dropped", reason),
        ),
        ("fact_kind.scxml", KIND.to_string()),
        ("item_facts.scxml", FACTS.to_string()),
        ("items.scxml", ITEMS.to_string()),
        ("view.scxml", view(depth)),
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

/// The machine of `doc`, a document of `work`, generated for Rust.
fn generate_machine(work: &Path, doc: &str) -> PathBuf {
    let out = work.join(format!("out_{doc}"));
    std::fs::create_dir_all(&out).expect("create the output directory");
    let (ok, said) = codegen(
        &[
            "generate",
            "-l",
            "rust",
            "-o",
            out.to_str().expect("a UTF-8 path"),
        ],
        &work.join(format!("{doc}.scxml")),
    );
    assert!(ok, "{doc} generates for Rust:\n{said}");
    let machine = out.join(format!("{doc}_sm.rs"));
    assert!(machine.is_file(), "{} is written", machine.display());
    machine
}

/// The program [`a_page_hands_out_the_object_a_fact_was_said_with`] runs: `@ITEMS@`
/// and `@VIEW@` are the paths of the two generated machines, `@DEEPEST@` the levels of
/// the deepest object. It prints `read 5` when every assertion holds.
const PROGRAM: &str = r##"#![deny(warnings)]

#[path = "@ITEMS@"]
mod items;
#[path = "@VIEW@"]
mod view;

use std::sync::{Arc, Mutex};

use sce_rust_runtime::journal::{write_page, PageEntry};
use sce_rust_runtime::Engine;
use view::{ViewHostInvokers, ViewObserve};

/// One value, spelled three ways: members in another order, a letter escaped, and a
/// number no double holds as three texts of it.
const SPELLINGS: [&str; 3] = [
    r#"{"extra":{"b":[1.0,1E400],"a":"\u0041"}}"#,
    r#"{ "extra" : { "a" : "A", "b" : [ 10e-1, 10e399 ] } }"#,
    r#"{"extra":{"b":[1,0.1e401],"a":"A"}}"#,
];
/// The one text of it.
const CANONICAL: &str = r#"{"a":"A","b":[1,1e+400]}"#;

/// The host of the read: it keeps each start's token, and completes the read later.
struct Reads(Arc<Mutex<Vec<u64>>>);

impl view::ViewSceHostJournalReadInvoker for Reads {
    fn start_page(
        &mut self,
        _request: view::ViewPageRequest,
        token: u64,
    ) -> Option<view::ViewPageResult> {
        self.0.lock().expect("the starts").push(token);
        None
    }

    fn cancel_page(&mut self, _token: u64) {}
}

fn main() {
    // The machine that says the facts: one value twice, another value of one digit's
    // difference, a fact of the other case, and the deepest object there is.
    let deepest = format!(
        r#"{{"d":{}{}}}"#,
        "[".repeat(@DEEPEST@ - 1),
        "]".repeat(@DEEPEST@ - 1)
    );
    let mut items = Engine::new_boxed_with(|slot| {
        Ok::<_, std::convert::Infallible>(items::ItemsPolicy::new_in_place(slot))
    })
    .unwrap_or_else(|never| match never {});
    let Ok(()) = items.initialize();
    for (event, data) in [
        ("item.changed", SPELLINGS[0].to_string()),
        ("item.changed", SPELLINGS[1].to_string()),
        ("item.changed", r#"{"extra":{"a":"A","b":[1,1e399]}}"#.to_string()),
        ("item.lost", String::new()),
        ("item.changed", format!(r#"{{"extra":{deepest}}}"#)),
    ] {
        items.raise_external_by_name(event, &data);
        items.step();
    }
    let said = items.take_journal();
    let schemas: Vec<&str> = said.iter().map(|entry| entry.schema).collect();
    assert_eq!(
        schemas,
        ["item.noted", "item.noted", "item.noted", "item.dropped", "item.noted"],
        "the facts, in the order said"
    );
    assert_eq!(said[0].data, said[1].data, "one value is one entry, however it was spelled");
    assert_ne!(said[0].data, said[2].data, "another value is another entry");
    assert!(
        said[0]
            .data
            .windows(CANONICAL.len())
            .any(|bytes| bytes == CANONICAL.as_bytes()),
        "an entry holds the object's canonical text"
    );

    // The page the host answers: every entry, at positions from 1.
    let entries: Vec<PageEntry<'_>> = said
        .iter()
        .zip(1u64..)
        .map(|(entry, position)| PageEntry {
            position,
            recorded_ms: 1_690_000_000_000,
            holds_ms: 1_690_000_000_000,
            origin: "",
            schema: entry.schema,
            revision: entry.revision,
            data: &entry.data,
        })
        .collect();
    let page = write_page(&entries, 64, 65536, 256)
        .unwrap_or_else(|why| panic!("a page of five entries is written: {}", why.reason));
    let result = view::ViewPageResult {
        error: String::new(),
        horizon: 5,
        as_of_position: 5,
        entries: sce_rust_runtime::SceBytes::from_slice(&page)
            .unwrap_or_else(|_| panic!("a page of {} bytes is within its bound", page.len())),
    };

    // The document that reads it, holding the value as a third text spelled it.
    let starts: Arc<Mutex<Vec<u64>>> = Arc::default();
    let mut engine = Engine::new_boxed_with(|slot| {
        Ok::<_, std::convert::Infallible>(view::ViewPolicy::new_in_place(slot))
    })
    .unwrap_or_else(|never| match never {});
    engine.register_invoker_of_sce_host_journal_read(Reads(Arc::clone(&starts)));
    let Ok(()) = engine.initialize();
    engine.raise_external_by_name("item.known", SPELLINGS[2]);
    engine.step();
    let token = *starts
        .lock()
        .expect("the starts")
        .first()
        .expect("the read was started");
    assert!(engine.complete_invoke_page(token, result), "the read's completion is taken");
    engine.step();
    assert!(engine.is_active(view::ViewState::Idle), "the completion was taken");

    let seen = engine.snapshot().data;
    assert_eq!(
        seen.held.as_ref().map(|held| held.as_str()),
        Some(CANONICAL),
        "what was delivered"
    );
    assert_eq!(seen.same, 2, "the two facts of the value delivered, and no other");
    assert_eq!(
        seen.read.as_ref().map(|read| read.as_str()),
        Some(deepest.as_str()),
        "the last object the page noted, byte for byte"
    );
    println!("read {}", said.len());
}
"##;

/// A8, "a fact read back": a machine says facts that hold an object and another reads
/// a page of them, taking the object out of the union's case. Red if an entry's bytes
/// follow the spelling, if the page's object is compared or copied by another text than
/// the canonical one, or if the deepest one a page admits is refused on the way.
#[test]
fn a_page_hands_out_the_object_a_fact_was_said_with() {
    let Some(cargo) = toolchain::locate("cargo") else {
        toolchain::skipped("a_page_hands_out_the_object_a_fact_was_said_with: cargo not on PATH");
        return;
    };
    let work = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("journal_json_object");
    let _ = std::fs::remove_dir_all(&work);
    let project = work.join("project");
    std::fs::create_dir_all(project.join("src")).expect("create the scratch");
    write_documents(&work, DEEPEST);
    let items = generate_machine(&work, "items");
    let view = generate_machine(&work, "view");
    let path = |path: &Path| path.to_str().expect("a UTF-8 path").to_string();
    std::fs::write(
        project.join("Cargo.toml"),
        format!(
            "[package]\nname = \"journal-json-object-check\"\nversion = \"0.0.0\"\nedition = \"2021\"\npublish = false\n\n\
             [dependencies]\nsce-rust-runtime = {{ path = {:?}, features = [\"record-cbor\"] }}\n\
             sce-forge-runtime = {{ path = {:?}, default-features = false, features = [\"alloc\"] }}\n\n[workspace]\n",
            path(&repo_root().join("backends/rust/runtime")),
            path(&repo_root().join("backends/rust/forge-runtime")),
        ),
    )
    .expect("write the manifest");
    std::fs::write(
        project.join("src/main.rs"),
        PROGRAM
            .replace("@ITEMS@", &path(&items))
            .replace("@VIEW@", &path(&view))
            .replace("@DEEPEST@", &DEEPEST.to_string()),
    )
    .expect("write the program");
    let manifest = project.join("Cargo.toml");
    let target_dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("journal_json_object_rust_target");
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
        "the two machines compile and the page is read:\nstdout: {printed}\nstderr: {}",
        String::from_utf8_lossy(&run.output.stderr)
    );
    assert_eq!(printed.trim(), "read 5", "the program ran to its end");
}

/// A4: a fact that holds an object a level deeper is said, and no page of it could be
/// read, so the document that reads the journal is refused where it is read, by the
/// record the build derives for the page. Red if the levels of the page are left out of
/// the count.
#[test]
fn a_page_reads_no_fact_deeper_than_its_own_levels_leave() {
    for (depth, admitted) in [(DEEPEST, true), (DEEPEST + 1, false)] {
        let work = tempfile::tempdir().expect("tempdir");
        write_documents(work.path(), depth);
        let (ok, said) = codegen(&["check", "-l", "rust"], &work.path().join("items.scxml"));
        assert!(ok, "a fact of {depth} levels is said:\n{said}");
        let (ok, said) = codegen(&["check", "-l", "rust"], &work.path().join("view.scxml"));
        assert_eq!(ok, admitted, "a page of facts of {depth} levels:\n{said}");
        if !admitted {
            assert!(
                said.contains("\"code\":\"validation/attribute-rule-violated\"")
                    && said.contains("one of this type nests 65"),
                "refused by the levels of the page:\n{said}"
            );
        }
    }
}
