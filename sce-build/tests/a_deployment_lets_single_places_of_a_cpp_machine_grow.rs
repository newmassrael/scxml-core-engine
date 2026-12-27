// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A deployment lets single places of a C++ machine grow, a variable
//! (`variables.<id>.storage`) or the payload of an event (`events.<event>.storage`;
//! docs/adr/0086, section 16.12, item 2).
//!
//! What a place named `grown` holds is allocated as it is filled, at every depth of it,
//! and every other place holds what it holds in the machine itself, so a value passes
//! between two types where a document assigns one place to another. Naming one changes no
//! run: each machine here replays its scenario with no place grown, with every second
//! place grown and with the others grown, saved and restored after each event, and the
//! values it holds after each are the same three times.
//!
//! A key that chooses nothing is refused by name: one of no such place, one of a payload
//! the machine does not hold, `grown` on a machine that allocates nothing, and either
//! key for a machine of another language.

use crate::common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sce_build::generator::Language;
use sce_build::toolchain;

/// A machine and its places that hold a text, a byte string or a list: its variables, each
/// in the order the document declares it, and the events whose payload it holds.
struct Machine {
    stem: &'static str,
    variables: &'static [&'static str],
    events: &'static [&'static str],
}

/// Machines of every shape a place holds: a text, a byte string, a list, a record, a
/// union, any of them inside another or absent, handed to an algorithm, lifted from a text,
/// sent, and given to a child.
const MACHINES: [Machine; 10] = [
    Machine {
        stem: "static_union",
        variables: &[
            "built",
            "kept",
            "lifted",
            "lift_why",
            "picked",
            "picked_maybe",
            "held",
            "held_why",
            "board",
            "board_why",
        ],
        events: &[
            "shapes.sent",
            "shape.said",
            "shape.held",
            "shape.boarded",
            "shapes.picked",
            "shapes.grouped",
            "shapes.rowed",
        ],
    },
    Machine {
        stem: "static_optional_record",
        variables: &["pick", "found", "draft", "items", "title"],
        events: &["item.picked"],
    },
    Machine {
        stem: "static_lift_list",
        variables: &["answer", "why"],
        events: &["text.given"],
    },
    Machine {
        stem: "static_composed_payload",
        variables: &["late"],
        events: &["batch.sent"],
    },
    Machine {
        stem: "static_text_record",
        variables: &["slots", "held", "incoming"],
        events: &["text.slot"],
    },
    Machine {
        stem: "static_record_string",
        variables: &["last", "note", "labels"],
        events: &["labelled.taken"],
    },
    Machine {
        stem: "static_record_bytes",
        variables: &["last", "spare", "frames"],
        events: &[],
    },
    Machine {
        stem: "static_optional",
        variables: &["title", "item", "items", "label", "echoTitle"],
        events: &["due.set", "due.sent"],
    },
    Machine {
        stem: "seed_parent",
        variables: &["name", "hint"],
        events: &[],
    },
    Machine {
        stem: "seed_child",
        variables: &["title", "note"],
        events: &[],
    },
];

/// A machine that hands a child a text and a text that may be absent.
const SEED_PARENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="running" datamodel="sce-static" name="seed_parent">
  <datamodel>
    <data id="name" sce:type="string[8]" expr="'atlas'"/>
    <data id="hint" sce:type="optional&lt;string[8]&gt;" expr="'soon'"/>
    <data id="completed" sce:type="uint32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="running">
    <invoke type="scxml" id="desk" src="seed_child.scxml">
      <param name="title" expr="name"/>
      <param name="note" expr="hint"/>
    </invoke>
    <transition event="done.invoke.desk">
      <assign location="completed" expr="completed + 1"/>
    </transition>
  </state>
</scxml>
"#;

/// The child, which ends where it was handed both.
const SEED_CHILD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="waiting" datamodel="sce-static" name="seed_child">
  <datamodel>
    <data id="title" sce:type="string[8]" expr="'ab'"/>
    <data id="note" sce:type="optional&lt;string[8]&gt;" expr="null"/>
  </datamodel>
  <state id="waiting">
    <transition cond="title === 'atlas' &amp;&amp; note !== null &amp;&amp; note.value === 'soon'"
                target="leaf"/>
  </state>
  <final id="leaf"/>
</scxml>
"#;

/// The machine of [`MACHINES`] that starts another, and the one it starts, whose run writes
/// both.
const FAMILY: [&str; 2] = ["seed_parent", "seed_child"];

/// A machine that carries the child it starts in its own document, whose machine is
/// `holder__sce_synth_invoke__desk` and is written by the machine's own run.
const HOLDER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="running" datamodel="sce-static" name="holder">
  <state id="running">
    <invoke type="scxml" id="desk">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
               version="1.0" initial="waiting" datamodel="sce-static">
          <datamodel>
            <data id="title" sce:type="string[8]" expr="'ab'"/>
            <data id="note" sce:type="string[8]" expr="'ab'"/>
          </datamodel>
          <state id="waiting">
            <transition cond="title === note" target="leaf"/>
          </state>
          <final id="leaf"/>
        </scxml>
      </content>
    </invoke>
    <transition event="done.invoke.desk" target="ended"/>
  </state>
  <final id="ended"/>
</scxml>
"#;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/static_datamodel")
}

/// The documents of the machines and everything they import, beside each other in a
/// directory of their own, where a deployment names each by its file.
fn documents() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for entry in std::fs::read_dir(fixtures()).expect("read the fixtures") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|ext| ext == "scxml") {
            let name = path.file_name().expect("a file has a name");
            std::fs::copy(&path, dir.path().join(name)).expect("copy a fixture");
        }
    }
    for (name, text) in [
        ("seed_parent.scxml", SEED_PARENT),
        ("seed_child.scxml", SEED_CHILD),
        ("holder.scxml", HOLDER),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    dir
}

/// Which storage a deployment names for each place: the ordinal of the place among all of
/// [`MACHINES`], each machine's variables before its events, and what is written of it.
type Named = fn(usize) -> Option<&'static str>;

/// The deployment that places each machine of [`MACHINES`] whose stem `placed` takes, and
/// names the storage `named` gives each place of it.
fn deployment(named: Named, placed: impl Fn(&str) -> bool) -> String {
    let mut text = String::from("version: \"1.0\"\ntopology:\n  device:\n    machines:\n");
    let mut place = 0;
    for machine in &MACHINES {
        if !placed(machine.stem) {
            place += machine.variables.len() + machine.events.len();
            continue;
        }
        text.push_str(&format!(
            "      {0}:\n        source: {0}.scxml\n",
            machine.stem
        ));
        for (section, names) in [("variables", machine.variables), ("events", machine.events)] {
            let mut written = String::new();
            for name in names {
                if let Some(storage) = named(place) {
                    written.push_str(&format!("          \"{name}\": {{ storage: {storage} }}\n"));
                }
                place += 1;
            }
            if !written.is_empty() {
                text.push_str(&format!("        {section}:\n{written}"));
            }
        }
    }
    text
}

/// `sce-codegen` over this checkout with `args`, its diagnostics as JSON records.
fn sce_codegen(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["--error-format", "json"])
        .args(args)
        .output()
        .expect("run sce-codegen")
}

fn utf8(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 path")
}

/// Every C++ file the machines and what they import are generated as where a deployment names
/// the storage `named` gives each place, written under `out`: the ones no other starts as
/// one set, and [`FAMILY`] by the parent's run, which generates the child.
fn generate_all(documents: &Path, named: Named, out: &Path) {
    let generated = |deployment: String, args: &[&str]| {
        let deploy = documents.join("deploy.yaml");
        std::fs::write(&deploy, &deployment).expect("write the deployment");
        let mut args = args.to_vec();
        args.extend(["--deploy", utf8(&deploy)]);
        args.extend(["--language", "cpp", "--output-dir", utf8(out)]);
        let run = sce_codegen(&args);
        assert!(
            run.status.success(),
            "the machines generate for:\n{deployment}\n{}",
            String::from_utf8_lossy(&run.stderr)
        );
    };
    let of_family = |stem: &str| FAMILY.contains(&stem);
    let sources: Vec<PathBuf> = MACHINES
        .iter()
        .filter(|machine| !of_family(machine.stem))
        .map(|machine| documents.join(format!("{}.scxml", machine.stem)))
        .collect();
    let mut set = vec!["orchestrate", "--with-imports"];
    for source in &sources {
        set.extend(["--scxml", utf8(source)]);
    }
    generated(deployment(named, |stem| !of_family(stem)), &set);
    let parent = documents.join(format!("{}.scxml", FAMILY[0]));
    generated(
        deployment(named, of_family),
        &["generate", "--children", utf8(&parent)],
    );
}

/// `text` with a `#` for every digit of the digest a run writes of its inputs, one of which is
/// the deployment: in the payload schema a C++ unit holds as an array of characters
/// (`x-sce-source-hash`), and in the record beside the files (`source_hash`). Each is found by
/// its key with every space left out, since an array breaks its line at every sixteenth
/// character.
fn without_digests(text: &str) -> String {
    const DIGITS: usize = 64;
    let mut bytes = text.as_bytes().to_vec();
    let places: Vec<usize> = (0..bytes.len())
        .filter(|&at| !bytes[at].is_ascii_whitespace())
        .collect();
    let unspaced: Vec<u8> = places.iter().map(|&at| bytes[at]).collect();
    let constants: String = r#""x-sce-source-hash":""#.chars().map(|c| format!("'{c}',")).collect();
    // Each key, how far after it the first digit stands, and how far one is from the next:
    // a character constant is `'d',`.
    for (key, first, step) in [(constants.as_str(), 1, 4), (r#""source_hash":""#, 0, 1)] {
        for (at, found) in unspaced.windows(key.len()).enumerate() {
            if found != key.as_bytes() {
                continue;
            }
            for digit in 0..DIGITS {
                let place = places[at + key.len() + first + digit * step];
                assert!(bytes[place].is_ascii_hexdigit(), "a digest follows {key}");
                bytes[place] = b'#';
            }
        }
    }
    String::from_utf8(bytes).expect("a digit is one byte")
}

/// Every file under `dir` by its path there, without the lines of its head that name the
/// documents it was generated from and their digest, nor the digest where it stands again
/// ([`without_digests`]).
fn files_under(dir: &Path) -> BTreeMap<PathBuf, String> {
    let mut found = BTreeMap::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(current) = open.pop() {
        for entry in std::fs::read_dir(&current).expect("read a directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                open.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("read a generated file");
            let kept: Vec<&str> = text
                .lines()
                .filter(|line| {
                    !line.starts_with("// source: ") && !line.starts_with("// source-hash: ")
                })
                .collect();
            let name = path.strip_prefix(dir).expect("a file under the directory");
            found.insert(name.to_path_buf(), without_digests(&kept.join("\n")));
        }
    }
    found
}

/// The one file of `files` called `name`, whichever directory it is in.
fn named<'f>(files: &'f BTreeMap<PathBuf, String>, name: &str) -> &'f str {
    files
        .iter()
        .find(|(path, _)| path.file_name().is_some_and(|file| file == name))
        .map(|(_, text)| text.as_str())
        .unwrap_or_else(|| panic!("no {name} among {:?}", files.keys()))
}

/// The machine `stem` of [`MACHINES`] alone, generated for `language` under a deployment
/// that places it with `entry`, the lines of its entry below `source:`: the text of its
/// header where it is accepted, and the first record it is refused with where it is not.
fn generated(stem: &str, language: &str, entry: &str) -> Result<String, serde_json::Value> {
    let documents = documents();
    let deploy = documents.path().join("deploy.yaml");
    let text = format!(
        "version: \"1.0\"\ntopology:\n  device:\n    machines:\n      {stem}:\n        \
         source: {stem}.scxml\n{entry}"
    );
    std::fs::write(&deploy, text).expect("write the deployment");
    let out = documents.path().join("out");
    let source = documents.path().join(format!("{stem}.scxml"));
    let run = sce_codegen(&[
        "generate",
        "-l",
        language,
        "--deploy",
        utf8(&deploy),
        "-o",
        utf8(&out),
        utf8(&source),
    ]);
    if run.status.success() {
        return Ok(named(&files_under(&out), &format!("{stem}_sm.h")).to_string());
    }
    let printed = String::from_utf8_lossy(&run.stderr);
    let record = printed
        .lines()
        .find(|line| line.starts_with('{'))
        .unwrap_or_else(|| panic!("no record of the refusal:\n{printed}"));
    Err(serde_json::from_str(record).expect("a record parses"))
}

/// The refusal of the machine `stem` for `language` with `entry` ([`generated`]).
fn refused(stem: &str, language: &str, entry: &str) -> serde_json::Value {
    match generated(stem, language, entry) {
        Err(record) => record,
        Ok(code) => panic!("{stem} is generated for {language} with:\n{entry}\n{code}"),
    }
}

/// The message of the refusal `record`, whose code is `code`.
fn message<'r>(record: &'r serde_json::Value, code: &str) -> &'r str {
    assert_eq!(record["code"], code, "{record}");
    record["message"].as_str().expect("a refusal has a message")
}

const STORAGE_INVALID: &str = "mesh/deploy-storage-invalid";
const UNSUPPORTED: &str = "generate/unsupported-feature";

/// Whether `needle` stands in `code`, the breaks a formatter writes at the width of a line
/// left out of both.
fn holds(code: &str, needle: &str) -> bool {
    let unspaced = |text: &str| text.split_whitespace().collect::<String>();
    unspaced(code).contains(&unspaced(needle))
}

/// A place named `grown` holds each text, byte string and list in the storage that grows,
/// at every depth, and one beside it that holds the same record holds it in the machine.
/// Red where the declaration asks the machine's one storage (`target_of` answering the
/// target it is given), and where the record of the grown place is the other's
/// (`CppPlace::record`).
#[test]
fn a_place_named_grown_holds_what_it_holds_in_the_storage_that_grows() {
    let code = generated(
        "static_record_string",
        "cpp",
        "        variables:\n          labels: { storage: grown }\n",
    )
    .expect("a deployment lets a list grow");
    for needle in [
        "::SCE::Forge::OwnedList<StaticRecordStringLabelledRecordGrown, 3, ::SCE::Forge::Heap> \
         v_labels",
        "StaticRecordStringLabelledRecord v_last",
        "struct StaticRecordStringLabelledRecord {",
        "struct StaticRecordStringLabelledRecordGrown {",
        "template <typename SceFrom> void sceStore(StaticRecordStringLabelledRecord &to, const \
         SceFrom &from) {",
        "template <typename SceFrom> void sceStore(StaticRecordStringLabelledRecordGrown &to, \
         const SceFrom &from) {",
    ] {
        assert!(holds(&code, needle), "no `{needle}`:\n{code}");
    }
    let payload = code
        .split_once("struct StaticRecordStringLabelledTakenPayload {")
        .and_then(|(_, rest)| rest.split_once("};"))
        .map(|(members, _)| members)
        .unwrap_or_else(|| panic!("the machine declares the event's payload:\n{code}"));
    assert!(
        payload.contains("::SCE::Forge::Inline>") && !payload.contains("::SCE::Forge::Heap>"),
        "a payload no key names is held in place:\n{payload}"
    );
}

/// An event named `grown` has its payload held so, and the variables beside it in the
/// machine. Red where the payload builder asks no key (`twins.place(false)`).
#[test]
fn a_payload_named_grown_is_held_in_the_storage_that_grows() {
    let code = generated(
        "static_record_string",
        "cpp",
        "        events:\n          \"labelled.taken\": { storage: grown }\n",
    )
    .expect("a deployment lets a payload grow");
    let payload = code
        .split_once("struct StaticRecordStringLabelledTakenPayload {")
        .and_then(|(_, rest)| rest.split_once("};"))
        .map(|(members, _)| members)
        .unwrap_or_else(|| panic!("the machine declares the event's payload:\n{code}"));
    assert!(
        payload.contains("::SCE::Forge::Heap>") && !payload.contains("::SCE::Forge::Inline>"),
        "the payload grows:\n{payload}"
    );
    for needle in [
        "::SCE::Forge::OwnedText<16, ::SCE::Forge::Inline> v_note",
        "::SCE::Forge::OwnedList<StaticRecordStringLabelledRecord, 3, ::SCE::Forge::Inline> \
         v_labels",
    ] {
        assert!(holds(&code, needle), "no `{needle}`:\n{code}");
    }
}

/// The deployment that places the machine `parent` and, with the storage of its variable
/// `title` or another as `entry` states it, the machine `child` it starts.
fn family_deployment(parent: &str, child: &str, entry: &str) -> String {
    format!(
        "version: \"1.0\"\ntopology:\n  device:\n    machines:\n      {parent}:\n        \
         source: {parent}.scxml\n      {child}:\n        source: {child}.scxml\n{entry}"
    )
}

const TITLE_GROWN: &str = "        variables:\n          title: { storage: grown }\n";

/// A child that has a document of its own is generated by its parent's run with the
/// deployment where that names a place of it, and a plan of that run states the deployment
/// among the child's arguments; where it names none, the child is generated as it was. Red
/// where `child_generations_asked_by` leaves the deployment out, which holds in place what
/// the parent's stack is summed with as grown.
#[test]
fn a_child_its_parents_run_generates_is_held_as_the_deployment_says() {
    let documents = documents();
    let [parent, child] = FAMILY;
    let source = documents.path().join(format!("{parent}.scxml"));
    let deploy = documents.path().join("deploy.yaml");
    for (entry, title, arguments) in [
        ("", "Inline", "--as-child".to_string()),
        (
            TITLE_GROWN,
            "Heap",
            format!("--as-child\t--deploy\t{}", utf8(&deploy)),
        ),
    ] {
        std::fs::write(&deploy, family_deployment(parent, child, entry)).expect("the deployment");
        let out = tempfile::tempdir().expect("a directory to generate into");
        let run = |flags: &[&str]| {
            let mut args = vec!["generate", "-l", "cpp", "--deploy", utf8(&deploy)];
            args.extend(["-o", utf8(out.path()), utf8(&source)]);
            args.extend(flags);
            let run = sce_codegen(&args);
            let told = String::from_utf8_lossy(&run.stderr).into_owned();
            assert!(run.status.success(), "{flags:?} with:\n{entry}\n{told}");
            String::from_utf8_lossy(&run.stdout).into_owned()
        };
        let plan = run(&["--plan", "--plan-children"]);
        let planned = format!("{child}.scxml\t\t{arguments}");
        assert!(
            plan.lines().any(|line| line.ends_with(&planned)),
            "no line ends with `{planned}`:\n{plan}"
        );
        run(&["--children"]);
        let files = files_under(out.path());
        let code = named(&files, &format!("{child}_sm.h"));
        for needle in [
            format!("::SCE::Forge::OwnedText<8, ::SCE::Forge::{title}> v_title"),
            "std::optional<::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>> v_note".to_string(),
        ] {
            assert!(holds(code, &needle), "no `{needle}`:\n{code}");
        }
    }
}

/// A child a document carries is named under its own machine too, which the document's run
/// writes, and a name it has no place for is refused there. Red where the deployment is
/// applied to the document's machine alone.
#[test]
fn a_child_its_document_carries_is_held_as_the_deployment_says() {
    let documents = documents();
    let (parent, child) = ("holder", "holder__sce_synth_invoke__desk");
    let deploy = documents.path().join("deploy.yaml");
    let out = documents.path().join("out");
    let source = documents.path().join(format!("{parent}.scxml"));
    let run = |entry: &str| {
        std::fs::write(&deploy, family_deployment(parent, child, entry)).expect("the deployment");
        let mut args = vec!["generate", "-l", "cpp", "--deploy", utf8(&deploy)];
        args.extend(["-o", utf8(&out), utf8(&source)]);
        sce_codegen(&args)
    };
    let written = run(TITLE_GROWN);
    let told = String::from_utf8_lossy(&written.stderr);
    assert!(written.status.success(), "{told}");
    let files = files_under(&out);
    let code = named(&files, &format!("{child}_sm.h"));
    for needle in [
        "::SCE::Forge::OwnedText<8, ::SCE::Forge::Heap> v_title",
        "::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline> v_note",
    ] {
        assert!(holds(code, needle), "no `{needle}`:\n{code}");
    }

    let refused = run("        variables:\n          nowhere: { storage: grown }\n");
    let told = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success(), "a name with no place is taken");
    assert!(
        told.contains(STORAGE_INVALID)
            && told.contains(&format!("machine '{child}'"))
            && told.contains("(those that do: `title`, `note`)"),
        "{told}"
    );
}

/// A deployment that names every place `fixed` says what a machine does with no key, so it
/// changes nothing of what is generated but the digest of the inputs, one of which it is, and
/// nothing grows there.
#[test]
fn a_deployment_that_lets_no_place_grow_changes_nothing() {
    let documents = documents();
    let generated = |named: Named| {
        let out = tempfile::tempdir().expect("a directory to generate into");
        generate_all(documents.path(), named, out.path());
        files_under(out.path())
    };
    let unnamed = generated(|_| None);
    for machine in &MACHINES {
        let header = named(&unnamed, &format!("{}_sm.h", machine.stem));
        for grown in ["::SCE::Forge::Heap", "Grown ", "sceStore("] {
            assert!(
                !header.contains(grown),
                "{}: `{grown}` stands in a machine no deployment lets grow",
                machine.stem
            );
        }
    }
    let fixed = generated(|_| Some("fixed"));
    assert_eq!(
        unnamed.keys().collect::<Vec<_>>(),
        fixed.keys().collect::<Vec<_>>()
    );
    for (name, text) in &unnamed {
        let other = &fixed[name];
        let changed = text.lines().zip(other.lines()).find(|(a, b)| a != b);
        assert!(
            other == text,
            "`storage: fixed` changes {}, first where one line is the other: {changed:?}",
            name.display()
        );
    }
}

/// The events of the scenario of the machine `stem`, each with its data as JSON text; three
/// of a name the machine does not know for one that has none, so that it is stepped.
fn scenario(stem: &str) -> Vec<(String, String)> {
    let path = fixtures().join("scenarios").join(format!("{stem}.json"));
    let Ok(text) = std::fs::read_to_string(&path) else {
        return vec![("look".to_string(), String::new()); 3];
    };
    let scenario: serde_json::Value = serde_json::from_str(&text).expect("a scenario parses");
    let events: Vec<(String, String)> = scenario["steps"]
        .as_array()
        .expect("a scenario has steps")
        .iter()
        .filter_map(|step| {
            let event = step.get("event")?.as_str()?.to_string();
            let data = step.get("data").map_or_else(String::new, |v| v.to_string());
            Some((event, data))
        })
        .collect();
    assert!(!events.is_empty(), "{stem}: the scenario raises no event");
    events
}

/// The function that replays a scenario: the values the machine holds, in their saved form,
/// after it starts and after each event, the machine that takes the next event restored from
/// what the one before it saved. A machine that ends has no saved form, so its scenario ends
/// where it does.
const REPLAY: &str = r##"
template <typename Machine> int replay(const char *stem, const std::vector<std::pair<std::string, std::string>> &events) {
    const auto made = [] {
        auto machine = std::make_unique<Machine>();
        machine->setClock(std::make_shared<::SCE::ManualClock>(0));
        return machine;
    };
    auto machine = made();
    if (machine->initialize().has_value()) {
        std::printf("%s does not start\n", stem);
        return 1;
    }
    // Whether the machine goes on.
    const auto told = [&](const std::string &after) {
        if (machine->isInFinalState()) {
            std::printf("%s %s ends\n", stem, after.c_str());
            return false;
        }
        const ::SCE::Saved::SavedState saved = machine->saveAt(0);
        const std::string held = ::SCE::Saved::writeJson(::SCE::Saved::JsonValue(saved.variables));
        std::printf("%s %s %s\n", stem, after.c_str(), held.c_str());
        auto next = made();
        next->restoreAt(::SCE::Saved::SavedState::fromJson(saved.toJson()), 0);
        machine = std::move(next);
        return true;
    };
    bool goesOn = told("-");
    for (const auto &[event, data] : events) {
        if (!goesOn) {
            break;
        }
        machine->raiseExternal(event, data);
        machine->step();
        goesOn = told(event);
    }
    return 0;
}
"##;

/// The program that replays the scenario of every machine another machine does not start.
fn program() -> String {
    let mut text = String::from(
        "#include \"common/SceClock.h\"\n#include \"saved/SavedJson.h\"\n\
         #include \"saved/SavedState.h\"\n",
    );
    for machine in &MACHINES {
        text.push_str(&format!(
            "#include \"{0}_sm.h\"\n#include \"{0}_sm_saved.h\"\n",
            machine.stem
        ));
    }
    text.push_str(
        "\n#include <cstdio>\n#include <memory>\n#include <string>\n#include <utility>\n\
         #include <vector>\n",
    );
    text.push_str(REPLAY);
    text.push_str("\nint main() {\n    int failed = 0;\n");
    for machine in MACHINES.iter().filter(|m| m.stem != "seed_child") {
        let events: String = scenario(machine.stem)
            .iter()
            .map(|(event, data)| {
                format!("        {{R\"sce({event})sce\", R\"sce({data})sce\"}},\n")
            })
            .collect();
        text.push_str(&format!(
            "    failed += replay<::SCE::Generated::{0}::{0}>(\"{0}\", {{\n{events}    }});\n",
            machine.stem
        ));
    }
    text.push_str("    return failed;\n}\n");
    text
}

/// Naming a place changes no run (docs/adr/0086, section 16.12, item 3): every machine
/// compiles with each of its places grown beside one that is not, with every warning an
/// error, and holds after each event of its scenario what it holds with none grown. Red
/// where a value is stored in a place of the other storage as its own type (it does not
/// compile), and where a store leaves a part of the place as it was.
#[test]
fn what_a_deployment_lets_grow_changes_no_run() {
    let (Some(compiler), Some(ar)) = (toolchain::locate("g++"), toolchain::locate("ar")) else {
        toolchain::skipped("what_a_deployment_lets_grow_changes_no_run: no g++ or no ar on PATH");
        return;
    };
    let documents = documents();
    let built = tempfile::tempdir().expect("a directory to build into");
    let flags = ["-std=c++17".to_string()];
    let base = common::cpp_engine::compiled_base(&compiler, &ar, &flags, built.path());
    let deployments: [(&str, Named); 3] = [
        ("no place", |_| None),
        ("every second place", |at| {
            Some(if at % 2 == 0 { "grown" } else { "fixed" })
        }),
        ("the places between them", |at| {
            Some(if at % 2 == 0 { "fixed" } else { "grown" })
        }),
    ];
    let runs = deployments.map(|(grown, named)| {
        let out = tempfile::tempdir().expect("a directory to generate into");
        generate_all(documents.path(), named, out.path());
        let unit = out.path().join("program.cpp");
        std::fs::write(&unit, program()).expect("write the unit");
        let program = out.path().join("program");
        let mut command = Command::new(&compiler);
        command.args(["-std=c++17", "-Wall", "-Wextra", "-Werror"]);
        for directory in common::cpp_engine::engine_include_dirs() {
            command.arg("-I").arg(directory);
        }
        for directory in directories_under(out.path()) {
            command.arg("-I").arg(directory);
        }
        let linked = command
            .arg(&unit)
            .arg(&base)
            .arg("-pthread")
            .arg("-o")
            .arg(&program)
            .output()
            .expect("run the compiler");
        assert!(
            linked.status.success(),
            "the machines compile and link with {grown} grown:\n{}",
            String::from_utf8_lossy(&linked.stderr)
        );
        let ran = Command::new(&program).output().expect("run the program");
        let told = String::from_utf8_lossy(&ran.stdout).into_owned();
        assert!(
            ran.status.success(),
            "the machines run with {grown} grown, and end {}:\n{told}{}",
            ran.status,
            String::from_utf8_lossy(&ran.stderr)
        );
        (grown, told)
    });
    let (_, held) = &runs[0];
    assert!(
        held.lines()
            .any(|line| line.starts_with("seed_parent ") && line.contains("\"completed\":1")),
        "a child is handed both texts:\n{held}"
    );
    assert!(
        held.contains("static_optional finish ends"),
        "a machine that ends is replayed to its end:\n{held}"
    );
    for (grown, told) in &runs[1..] {
        for (at, (one, other)) in held.lines().zip(told.lines()).enumerate() {
            assert_eq!(one, other, "line {} with {grown} grown", at + 1);
        }
        assert_eq!(held.lines().count(), told.lines().count(), "{grown} grown");
    }
}

/// Every directory under `dir`, itself among them.
fn directories_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = vec![dir.to_path_buf()];
    let mut at = 0;
    while at < found.len() {
        for entry in std::fs::read_dir(&found[at]).expect("read a directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                found.push(path);
            }
        }
        at += 1;
    }
    found
}

/// A name the document has no such place for is refused with the ones it has, and offers
/// those the deployment does not name yet: another name, a variable that holds no text, byte
/// string or list, and an event of no such name. Red where `grown_places` takes a key it finds
/// no place for, and where [`MACHINES`] misses a place.
#[test]
fn a_name_that_is_no_such_place_is_refused_with_the_ones_there_are() {
    for machine in &MACHINES {
        let record = refused(
            machine.stem,
            "cpp",
            "        variables:\n          nowhere: { storage: grown }\n",
        );
        let listed: Vec<String> = machine
            .variables
            .iter()
            .map(|name| format!("`{name}`"))
            .collect();
        let expected = format!(
            "machine '{}': `variables.nowhere.storage` names no variable of the machine's \
             document that holds a text, a byte string or a list (those that do: {})",
            machine.stem,
            listed.join(", ")
        );
        let told = message(&record, STORAGE_INVALID);
        assert!(told.contains(&expected), "{told}\nis not: {expected}");
        assert_eq!(record["actual"], "nowhere", "{record}");
    }

    let record = refused(
        "static_record_string",
        "cpp",
        "        variables:\n          errors: { storage: fixed }\n          \
         last: { storage: grown }\n",
    );
    assert!(
        message(&record, STORAGE_INVALID).contains("`variables.errors.storage`"),
        "a number has no storage: {record}"
    );
    assert_eq!(
        record["fix"]["candidates"],
        serde_json::json!(["note", "labels"]),
        "a place that is named is not offered: {record}"
    );

    let record = refused(
        "static_record_string",
        "cpp",
        "        events:\n          look: { storage: grown }\n",
    );
    let told = message(&record, STORAGE_INVALID);
    assert!(
        told.contains(
            "`events.look.storage` names no event of the machine's document whose payload holds"
        ) && told.contains("(those that do: `labelled.taken`)"),
        "{told}"
    );
}

/// The payload of an event nothing in the document reads is held nowhere, so no storage of
/// it can be chosen, whichever is named. Red where the C++ backend compares no key with the
/// payloads it holds.
#[test]
fn a_payload_the_machine_does_not_hold_has_no_storage_to_choose() {
    for storage in ["fixed", "grown"] {
        let record = refused(
            "static_record_bytes",
            "cpp",
            &format!("        events:\n          \"framed.taken\": {{ storage: {storage} }}\n"),
        );
        let told = message(&record, UNSUPPORTED);
        assert!(
            told.contains("`events.framed.taken.storage` chooses nothing"),
            "{told}"
        );
    }
}

/// A machine on a platform that allocates nothing lets no place grow, and may name one
/// `fixed`, which is what it does. Red where `grown_places` reads no class.
#[test]
fn a_machine_that_allocates_nothing_lets_no_place_grow() {
    let entry = |storage: &str| {
        format!(
            "        platform:\n          class: mcu\n          os: bare_metal\n        \
             variables:\n          labels: {{ storage: {storage} }}\n"
        )
    };
    let record = refused("static_record_string", "cpp", &entry("grown"));
    let told = message(&record, STORAGE_INVALID);
    assert!(
        told.contains("`variables.labels.storage` is `grown`") && told.contains("class: mcu"),
        "{told}"
    );
    assert_eq!(record["actual"], "grown", "{record}");
    assert_eq!(
        record["fix"]["candidates"],
        serde_json::json!(["fixed"]),
        "{record}"
    );
    generated("static_record_string", "cpp", &entry("fixed"))
        .expect("a place held in the machine is what such a platform has");
}

/// No other backend reads either key, so each refuses it by the key and its own name rather
/// than generate a machine that does not do what its deployment says. Red where a backend
/// calls no `reject_grown_places_in_unsupported_lang`.
#[test]
fn a_backend_that_reads_no_storage_of_a_place_refuses_the_key() {
    // C++ is the one backend that reads the keys.
    let others = Language::ALL
        .iter()
        .copied()
        .filter(|language| *language != Language::Cpp);
    for language in others.map(Language::canonical_name) {
        for (key, entry) in [
            (
                "variables.note.storage",
                "        variables:\n          note: { storage: grown }\n",
            ),
            (
                "events.labelled.taken.storage",
                "        events:\n          \"labelled.taken\": { storage: fixed }\n",
            ),
        ] {
            let record = refused("static_record_string", language, entry);
            let told = message(&record, UNSUPPORTED);
            assert!(
                told.contains(&format!("the deployment's `{key}`"))
                    && told.contains(&format!("has no {language} lowering")),
                "{language}: {told}"
            );
        }
    }
}
