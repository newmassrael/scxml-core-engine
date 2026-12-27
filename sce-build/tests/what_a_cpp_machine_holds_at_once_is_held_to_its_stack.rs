// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a C++ machine and a C++ algorithm hold on one stack at once is held to the stack
//! they run on (docs/adr/0086, section 16.12, items 4 to 6).
//!
//! A value of C++ is as large as its bound wherever it stands, and a stack budget is the
//! whole stack of a thread, so what is compared with it is a sum: the payload a host
//! hands over, what a step makes and copies, the algorithms it calls, what a child on the
//! same stack holds, and the frames of the engine and of its host. A sum past the budget
//! is refused by name, `codegen/inline-value-over-stack-budget`, with every part of it, and
//! with the key that lets the place that lowers it most grow.
//!
//! Each part of a sum is read here off a document that has it, and one machine runs on a
//! thread whose stack is its sum and not a byte more.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::generator::Language;
use sce_build::{
    compile_forge_file, compile_scxml_lang_with_deploy, find_template_dir_for, toolchain,
    CompileError, ForgeCompileOptions,
};

/// The bytes the frames of the engine and of its host are counted at.
const FRAMES: u64 = 65_536;

/// The part of every sum that is the frames.
const FRAMES_PART: &str = "65536 for the frames of the engine and of its host";

/// The stack a machine is held to where no deployment states one.
const DEFAULT_BUDGET: u64 = 524_288;

/// The document whose root has the attributes `root` beside its name `name`, and holds
/// `within`.
fn document(name: &str, root: &str, within: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" name="{name}" {root}>
{within}
</scxml>
"#
    )
}

/// The schema `name` of the event `event`, whose fields are `fields`, each a name and a type.
fn schema(name: &str, event: &str, fields: &[(&str, &str)]) -> String {
    let declared: String = fields
        .iter()
        .map(|(id, ty)| format!("    <data id=\"{id}\" sce:type=\"{ty}\" sce:direction=\"in\"/>\n"))
        .collect();
    document(
        name,
        &format!("sce:kind=\"event-schema\" sce:event-name=\"{event}\""),
        &format!("  <datamodel>\n{declared}  </datamodel>"),
    )
}

/// The machine `name` that imports `imports`, declares `places` and has one state, which
/// holds `state`.
fn machine(name: &str, imports: &str, places: &str, state: &str) -> String {
    document(
        name,
        "initial=\"on\" datamodel=\"sce-static\"",
        &format!(
            "{imports}\n  <datamodel>\n{places}\n  </datamodel>\n  <state id=\"on\">\n{state}\n  \
             </state>"
        ),
    )
}

/// The algorithm `name` that imports `imports`, takes `params`, returns `returned` and runs
/// `body`.
fn algorithm(name: &str, imports: &str, params: &str, returned: &str, body: &str) -> String {
    document(
        name,
        "sce:kind=\"algorithm\"",
        &format!(
            "{imports}\n  <sce:signature>\n{params}\n    <sce:return type=\"{returned}\"/>\n  \
             </sce:signature>\n  <sce:body>\n{body}\n  </sce:body>"
        ),
    )
}

/// An algorithm that fills a byte string of `bound` bytes with one of them and returns it:
/// its variable and its result, each of the bound.
fn filled(name: &str, bound: u64) -> String {
    algorithm(
        name,
        "",
        "    <sce:param name=\"mark\" type=\"uint8\"/>",
        &format!("bytes[{bound}]"),
        &format!(
            "    <sce:var name=\"out\" type=\"bytes[{bound}]\"/>\n    \
             <sce:append target=\"out\" expr=\"mark\"/>\n    <sce:return expr=\"out\"/>"
        ),
    )
}

/// A directory that holds `documents`, each a name and its text, as `<name>.scxml`.
fn written(documents: &[(&str, String)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in documents {
        std::fs::write(dir.path().join(format!("{name}.scxml")), text).expect("write a document");
    }
    dir
}

/// The lines of a machine's entry that place it on a hosted platform whose threads have
/// `budget` bytes of stack.
fn on_a_stack_of(budget: u64) -> String {
    format!(
        "        platform:\n          class: ap\n          os: linux\n          \
         stack_budget: {budget}\n"
    )
}

/// Writes into `dir` the deployment that places each of `machines`, a name and the lines of its
/// entry below `source:`, and answers its path.
fn deployed(dir: &Path, machines: &[(&str, String)]) -> PathBuf {
    let mut text = String::from("version: \"1.0\"\ntopology:\n  device:\n    machines:\n");
    for (name, entry) in machines {
        text.push_str(&format!(
            "      {name}:\n        source: {name}.scxml\n{entry}"
        ));
    }
    let path = dir.join("deploy.yaml");
    std::fs::write(&path, text).expect("write the deployment");
    path
}

/// The header C++ generates for the first of `machines` under the deployment that places them
/// all, or its refusal.
fn header(dir: &Path, machines: &[(&str, String)]) -> Result<String, CompileError> {
    let deploy = deployed(dir, machines);
    let (name, _) = &machines[0];
    let output = compile_scxml_lang_with_deploy(
        dir.join(format!("{name}.scxml"))
            .to_str()
            .expect("a UTF-8 path"),
        &find_template_dir_for(Language::Cpp),
        Language::Cpp,
        &deploy,
        None,
    )?;
    let file = format!("{name}_sm.h");
    Ok(output
        .files
        .into_iter()
        .find_map(|(written, text)| (written == file).then_some(text))
        .unwrap_or_else(|| panic!("the machine generates {file}")))
}

/// The refusal `refused` says, which is of the code of a value past the stack budget.
fn told(refused: &CompileError) -> String {
    let codes: Vec<DiagnosticCode> = refused
        .error
        .to_diagnostics()
        .iter()
        .map(|record| record.code)
        .collect();
    assert_eq!(
        codes,
        [DiagnosticCode::CodegenInlineValueOverStackBudget],
        "{}",
        refused.error
    );
    refused.error.to_string()
}

/// Holds the first of `machines` to a sum of exactly `bytes`: on a stack of as many it is
/// generated, and on one of a byte less it is refused. Answers the refusal, which says the sum.
fn sums_to(dir: &Path, machines: &[(&str, &str)], bytes: u64) -> String {
    let on = |budget: u64| {
        let placed: Vec<(&str, String)> = machines
            .iter()
            .enumerate()
            .map(|(at, (name, entry))| {
                let platform = if at == 0 {
                    on_a_stack_of(budget)
                } else {
                    String::new()
                };
                (*name, format!("{platform}{entry}"))
            })
            .collect();
        header(dir, &placed)
    };
    let refusal = match on(bytes - 1) {
        Err(refused) => told(&refused),
        Ok(_) => panic!("{} fits a stack of {} bytes", machines[0].0, bytes - 1),
    };
    let said = format!(
        "C++ machine '{}' holds up to {bytes} bytes on one stack at once, past the stack budget of \
         {} bytes: ",
        machines[0].0,
        bytes - 1
    );
    assert!(refusal.starts_with(&said), "{refusal}\nis not: {said}");
    if let Err(refused) = on(bytes) {
        panic!(
            "{} fits a stack of its sum: {}",
            machines[0].0, refused.error
        );
    }
    refusal
}

/// Holds `refusal` to each of `parts`.
fn says(refusal: &str, parts: &[&str]) {
    for part in parts {
        assert!(refusal.contains(part), "no `{part}` in:\n{refusal}");
    }
}

/// The documents of a machine that lifts a text of 64 KiB into a record of 64 KiB that may
/// be absent: the statement that makes two values of what it writes, the record it reads
/// and the optional one it assigns.
fn wide_desk() -> tempfile::TempDir {
    written(&[
        (
            "frame_taken",
            schema("frame_taken", "frame.taken", &[("text", "string[65536]")]),
        ),
        (
            "wide_frame",
            schema("wide_frame", "frame.held", &[("frame", "bytes[65536]")]),
        ),
        (
            "wide_desk",
            machine(
                "wide_desk",
                r#"  <sce:import kind="event-schema" src="frame_taken.scxml" as="Taken"/>
  <sce:import kind="event-schema" src="wide_frame.scxml" as="Wide"/>
  <sce:import kind="event-schema" src="sce:std/lift/refusal.scxml" as="LiftRefusal"/>"#,
                r#"    <data id="last" sce:type="optional&lt;record:Wide&gt;" expr="null" sce:direction="out"/>
    <data id="why" sce:type="optional&lt;record:LiftRefusal&gt;" expr="null" sce:direction="out"/>"#,
                r#"    <transition event="frame.taken" type="internal">
      <sce:lift text="_event.data.text" schema="Wide" location="last" refusal="why"/>
    </transition>"#,
            ),
        ),
    ])
}

/// The bytes a record that says why a lift was refused reserves in place: its code, its
/// path of `string[256]` and its two numbers.
const REFUSAL: u64 = 1 + 256 + 4 + 4;

/// The sum of a machine is the payload its host hands over, twice the widest value a
/// handler makes and the frames. The refusal says each with its bytes, the budget, and how to
/// let the value that lowers the sum most grow; with that key written, or the payload's, the
/// sum is what is left. Red where a part of the sum is dropped, counted twice or given to
/// another place, and where a key leaves the value it names on the stack.
#[test]
fn what_stands_at_once_is_summed_and_refused_by_name() {
    let dir = wide_desk();
    let bytes = 3 * 65_536 + FRAMES;
    assert_eq!(
        sums_to(dir.path(), &[("wide_desk", "")], bytes),
        "C++ machine 'wide_desk' holds up to 262144 bytes on one stack at once, past the stack \
         budget of 262143 bytes: 65536 for the payload of `frame.taken` (its largest field \
         `text` is `string[65536]`), which a host hands over; 131072 for twice the variable `last` \
         (`optional<record:Wide>`) of 'wide_desk', which a handler makes and then puts in place; \
         65536 for the frames of the engine and of its host. Let the variable `last` \
         (`optional<record:Wide>`) grow (`variables.last.storage: grown` under the machine \
         'wide_desk' in the deployment), lower a bound, or state the stack its threads are given \
         (`platform.stack_budget`) (ADR 0086 §16.12)"
    );
    let grown = "        variables:\n          last: { storage: grown }\n";
    let refusal = sums_to(
        dir.path(),
        &[("wide_desk", grown)],
        65_536 + 2 * REFUSAL + FRAMES,
    );
    says(
        &refusal,
        &[
            "530 for twice the variable `why` (`optional<record:LiftRefusal>`)",
            "`events.frame.taken.storage: grown`",
        ],
    );
    let grown = "        events:\n          \"frame.taken\": { storage: grown }\n";
    let refusal = sums_to(dir.path(), &[("wide_desk", grown)], 2 * 65_536 + FRAMES);
    assert!(
        !refusal.contains("the payload of"),
        "a payload that grows stands on no stack:\n{refusal}"
    );
}

/// The header says how many bytes an object of the machine holds at least, its variables and
/// its payloads, and the stack it is held to; and no function of it returns a machine by value.
/// Red where a variable or a payload is left out of the figure, and where a template writes a
/// function that hands a machine through a frame.
#[test]
fn a_header_says_what_an_object_of_the_machine_holds() {
    let dir = wide_desk();
    let code = header(dir.path(), &[("wide_desk", on_a_stack_of(300_000))])
        .unwrap_or_else(|refused| panic!("the machine fits: {}", refused.error));
    let object = 65_536 + REFUSAL + 65_536;
    for said in [
        format!(
            "// events in itself, {object} bytes at least, and it is held to a stack of 300000"
        ),
        "// bytes. One past that belongs in static storage, in an object on the heap or in another"
            .to_string(),
    ] {
        assert!(code.contains(&said), "no `{said}`:\n{code}");
    }
    for (at, _) in code.match_indices("wide_desk ") {
        let after = &code[at + "wide_desk ".len()..];
        let name = after
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(after.len());
        assert!(
            name == 0 || !after[name..].starts_with('('),
            "`{}` returns a machine by value",
            &after[..name]
        );
    }
}

/// With no budget stated a machine is held to 512 KiB. A payload and a variable past it are
/// each refused with the key that lets that one grow, and generated with the key written. Red
/// where the budget of a machine no deployment places is another language's, and where the
/// refusal names a place its growth lowers less.
#[test]
fn a_payload_and_a_variable_past_the_default_budget_are_each_refused_with_their_key() {
    let dir = written(&[
        (
            "frame_taken",
            schema("frame_taken", "frame.taken", &[("frame", "bytes[524288]")]),
        ),
        (
            "payload_desk",
            machine(
                "payload_desk",
                r#"  <sce:import kind="event-schema" src="frame_taken.scxml" as="Taken"/>"#,
                r#"    <data id="octets" sce:type="uint32" expr="0" sce:direction="out"/>"#,
                r#"    <transition event="frame.taken" type="internal">
      <assign location="octets" expr="len(_event.data.frame)"/>
    </transition>"#,
            ),
        ),
        (
            "variable_desk",
            machine(
                "variable_desk",
                "",
                r#"    <data id="kept" sce:type="bytes[262144]" expr="''" sce:direction="out"/>"#,
                r#"    <transition event="look" type="internal">
      <assign location="kept" expr="'ab'"/>
    </transition>"#,
            ),
        ),
    ]);
    for (name, sum, parts, key, entry) in [
        (
            "payload_desk",
            524_288 + 2 * 4 + FRAMES,
            "524288 for the payload of `frame.taken` (its largest field `frame` is \
             `bytes[524288]`), which a host hands over; 8 for twice the variable `octets` \
             (`uint32`) of 'payload_desk', which a handler makes and then puts in place; ",
            "Let the payload of `frame.taken` (its largest field `frame` is `bytes[524288]`) grow \
             (`events.frame.taken.storage: grown` under the machine 'payload_desk' in the deployment)",
            "        events:\n          \"frame.taken\": { storage: grown }\n",
        ),
        (
            "variable_desk",
            2 * 262_144 + FRAMES,
            "524288 for twice the variable `kept` (`bytes[262144]`) of 'variable_desk', which a \
             handler makes and then puts in place; ",
            "Let the variable `kept` (`bytes[262144]`) grow (`variables.kept.storage: grown` under the \
             machine 'variable_desk' in the deployment)",
            "        variables:\n          kept: { storage: grown }\n",
        ),
    ] {
        let refusal = match header(dir.path(), &[(name, String::new())]) {
            Err(refused) => told(&refused),
            Ok(_) => panic!("{name} fits the default stack"),
        };
        says(
            &refusal,
            &[
                &format!(
                    "'{name}' holds up to {sum} bytes on one stack at once, past the stack budget of \
                     {DEFAULT_BUDGET} bytes: {parts}{FRAMES_PART}. "
                ),
                key,
            ],
        );
        header(dir.path(), &[(name, entry.to_string())]).unwrap_or_else(|refused| {
            panic!("{name} fits with its place grown: {}", refused.error)
        });
    }
}

/// A platform that allocates nothing lets no place grow, so its refusal offers no key. Red
/// where the refusal reads no class.
#[test]
fn a_machine_that_allocates_nothing_is_offered_no_growth() {
    let dir = wide_desk();
    let entry = "        platform:\n          class: mcu\n          os: bare_metal\n          \
                 stack_budget: 65536\n";
    let refusal = match header(dir.path(), &[("wide_desk", entry.to_string())]) {
        Err(refused) => told(&refused),
        Ok(_) => panic!("the machine fits a stack of 64 KiB"),
    };
    assert!(
        refusal.contains(
            "its host. Lower a bound, or state the stack its threads are given \
             (`platform.stack_budget`)"
        ) && !refusal.contains("grown"),
        "{refusal}"
    );
}

/// A loop whose body writes the list it walks walks a copy of it, so each of a nest of them
/// holds its own while the inner runs, and two beside each other do not stand together. A loop
/// that writes nothing it walks copies nothing. Red where the copies of a nest are not added,
/// where those of loops side by side are, and where a list walked in place is counted.
#[test]
fn each_nested_loop_that_writes_its_list_holds_a_copy_of_it() {
    let dir = written(&[(
        "loop_desk",
        machine(
            "loop_desk",
            "",
            r#"    <data id="first" sce:type="list&lt;uint32&gt;[1000]" sce:direction="out"/>
    <data id="second" sce:type="list&lt;uint32&gt;[500]" sce:direction="out"/>
    <data id="third" sce:type="list&lt;uint32&gt;[1200]" sce:direction="out"/>
    <data id="fourth" sce:type="list&lt;uint32&gt;[9000]" sce:direction="out"/>
    <data id="total" sce:type="uint32" expr="0" sce:direction="out"/>"#,
            r#"    <transition event="nest" type="internal">
      <foreach array="first" item="a">
        <sce:append target="first" expr="a"/>
        <foreach array="second" item="b">
          <sce:append target="second" expr="b"/>
        </foreach>
      </foreach>
      <foreach array="third" item="c">
        <sce:append target="third" expr="c"/>
      </foreach>
    </transition>
    <transition event="read" type="internal">
      <foreach array="fourth" item="d">
        <assign location="total" expr="saturatingAdd(total, d)"/>
      </foreach>
    </transition>"#,
        ),
    )]);
    let refusal = sums_to(
        dir.path(),
        &[("loop_desk", "")],
        2 * 4 + 4 * 1000 + 4 * 500 + FRAMES,
    );
    says(
        &refusal,
        &[
            "4000 for the copy a <foreach> walks of the variable `first` (`list<uint32>[1000]`) of \
             'loop_desk', which its body writes; 2000 for the copy a <foreach> walks of the variable \
             `second` (`list<uint32>[500]`) of 'loop_desk', which its body writes; ",
            "Let the variable `first`",
        ],
    );
    assert!(
        !refusal.contains("`third`") && !refusal.contains("`fourth`"),
        "{refusal}"
    );
}

/// The algorithms a machine calls stand on its stack: the deepest chain of them with their
/// variables and results, the copies of the records it lends them, and what each call of one
/// expression answered. Red where a callee's own callee is dropped, where the calls of an
/// expression are counted as chains at once, and where a record or a list of records is taken
/// for one read where it is held.
#[test]
fn the_algorithms_of_an_expression_stand_on_the_machines_stack() {
    let held = "    <sce:var name=\"held\" type=\"string[1000]\" init=\"'a'\"/>";
    let dir = written(&[
        (
            "inner_of",
            algorithm(
                "inner_of",
                "",
                r#"    <sce:param name="mark" type="uint8"/>"#,
                "uint32",
                &format!("{held}\n    <sce:return expr=\"len(held)\"/>"),
            ),
        ),
        (
            "outer_of",
            algorithm(
                "outer_of",
                r#"  <sce:import kind="algorithm" src="inner_of.scxml" as="Inner"/>"#,
                r#"    <sce:param name="mark" type="uint8"/>"#,
                "uint32",
                &format!(
                    "{held}\n    <sce:return expr=\"saturatingAdd(len(held), Inner(mark))\"/>"
                ),
            ),
        ),
        (
            "chain_desk",
            machine(
                "chain_desk",
                r#"  <sce:import kind="algorithm" src="outer_of.scxml" as="Outer"/>"#,
                r#"    <data id="total" sce:type="uint32" expr="0" sce:direction="out"/>"#,
                r#"    <transition event="look" type="internal">
      <assign location="total" expr="Outer(1) + Outer(2)"/>
    </transition>"#,
            ),
        ),
        (
            "visit_made",
            schema(
                "visit_made",
                "visit.made",
                &[("sensor", "uint8"), ("name", "string[100]")],
            ),
        ),
        (
            "lent_of",
            algorithm(
                "lent_of",
                r#"  <sce:import kind="event-schema" src="visit_made.scxml" as="Visit"/>"#,
                r#"    <sce:param name="visit" type="record:Visit"/>
    <sce:param name="visits" type="list&lt;record:Visit&gt;[4]"/>"#,
                "uint32",
                r#"    <sce:return expr="saturatingAdd(len(visit.name), len(visits))"/>"#,
            ),
        ),
        (
            "lend_desk",
            machine(
                "lend_desk",
                r#"  <sce:import kind="event-schema" src="visit_made.scxml" as="Visit"/>
  <sce:import kind="algorithm" src="lent_of.scxml" as="Lent"/>"#,
                r#"    <data id="last" sce:type="record:Visit" sce:direction="out">
      <sce:set name="sensor" expr="0"/>
      <sce:set name="name" expr="'first'"/>
    </data>
    <data id="visits" sce:type="list&lt;record:Visit&gt;[4]" sce:direction="out"/>
    <data id="count" sce:type="uint32" expr="0" sce:direction="out"/>"#,
                r#"    <transition event="look" type="internal">
      <assign location="count" expr="Lent(last, visits)"/>
    </transition>"#,
            ),
        ),
    ]);
    // Each holds a text of 1000 bytes and answers a number of 4.
    let chain = 2 * (1000 + 4);
    let refusal = sums_to(
        dir.path(),
        &[("chain_desk", "")],
        2 * 4 + chain + 2 * 4 + FRAMES,
    );
    says(
        &refusal,
        &[
            "2008 for the variables and results of the algorithms `outer_of` and `inner_of` that \
           'chain_desk' runs, 8 for what they answer; ",
        ],
    );
    // A visit is 101 bytes, and five of them are lent.
    let refusal = sums_to(
        dir.path(),
        &[("lend_desk", "")],
        2 * 4 + 4 + 5 * 101 + 4 + FRAMES,
    );
    says(
        &refusal,
        &[
            "4 for the variables and results of the algorithms `lent_of` that 'lend_desk' runs, \
             505 for the copies they are lent, 4 for what they answer; ",
        ],
    );
}

/// A child runs on its parent's stack, where its parent is what a host drives: the values it is
/// started with stand there beside a variable's start written again, and what its own step
/// makes stands there after. Its places grow by its own entry of the deployment. Red where a
/// parent counts no child, where a value a child cannot be handed is counted among those it is,
/// and where the deployment's entry of the child is not read for the parent's sum.
#[test]
fn a_child_stands_on_its_parents_stack() {
    let parent = machine(
        "wide_parent",
        "",
        r#"    <data id="name" sce:type="string[30000]" expr="'atlas'"/>"#,
        r#"    <invoke type="scxml" id="desk" src="wide_child.scxml">
      <param name="title" expr="name"/>
    </invoke>"#,
    );
    let child = |state: &str| {
        machine(
            "wide_child",
            "",
            r#"    <data id="title" sce:type="string[30000]" expr="''"/>
    <data id="kept" sce:type="bytes[40000]" expr="''"/>"#,
            state,
        )
    };
    let grown = "        variables:\n          kept: { storage: grown }\n";

    let started = written(&[("wide_parent", parent.clone()), ("wide_child", child(""))]);
    let refusal = sums_to(
        started.path(),
        &[("wide_parent", "")],
        30_000 + 40_000 + FRAMES,
    );
    says(
        &refusal,
        &[
            "30000 for the values the child 'wide_child' is started with (the variable `title` \
             (`string[30000]`)); 40000 for the initial value of the variable `kept` (`bytes[40000]`) \
             of the child 'wide_child'; ",
            "(`variables.kept.storage: grown` under the machine 'wide_child' in the deployment)",
        ],
    );
    let refusal = sums_to(
        started.path(),
        &[("wide_parent", ""), ("wide_child", grown)],
        2 * 30_000 + FRAMES,
    );
    says(
        &refusal,
        &["30000 for the initial value of the variable `title`"],
    );

    let steps = written(&[
        ("wide_parent", parent),
        (
            "wide_child",
            child(
                r#"    <transition event="look" type="internal">
      <assign location="kept" expr="'ab'"/>
    </transition>"#,
            ),
        ),
    ]);
    let refusal = sums_to(steps.path(), &[("wide_parent", "")], 2 * 40_000 + FRAMES);
    says(
        &refusal,
        &["80000 for twice the variable `kept` (`bytes[40000]`) of 'wide_child', which a handler \
           makes and then puts in place; "],
    );
}

/// `generate -l cpp` of the document `name` of `dir` under `deployment`, with `flags`, written
/// under `out`: what it is refused with, where it is.
fn generated(
    dir: &Path,
    name: &str,
    deployment: &str,
    flags: &[&str],
    out: &Path,
) -> Result<(), String> {
    let deploy = dir.join("deploy.yaml");
    std::fs::write(&deploy, deployment).expect("write the deployment");
    let run = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["--error-format", "json", "generate", "-l", "cpp"])
        .args(flags)
        .arg("--deploy")
        .arg(&deploy)
        .arg("-o")
        .arg(out)
        .arg(dir.join(format!("{name}.scxml")))
        .output()
        .expect("run sce-codegen");
    if run.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&run.stderr).into_owned())
    }
}

/// The two partitions of a deployment that places `parent` on one and the child `child` its
/// `<invoke id="desk">` carries on the other.
fn on_two_partitions(parent: &str, child: &str) -> String {
    format!(
        r#"version: "1.0"
topology:
  device:
    machines:
      {parent}:
        source: {parent}.scxml
      {child}:
        source: {child}.scxml
partitions:
  parents:
    machines: [{parent}]
    contains:
      invokes:
        - {{ machine: {parent}, invoke: desk }}
  children:
    machines: [{child}]
    contains:
      invokes:
        - {{ machine: {child}, invoke: unused }}
"#
    )
}

/// A child in its parent's process is judged in its parent's sum, by its parent's budget: a
/// document of its own and one its parent carries are each generated by a parent whose stack
/// holds what the default does not, and the first is refused where it is generated as a machine
/// a host drives. On another partition it stands on that partition's stack, so a parent on the
/// default one starts it. Red where a child is held to a budget of its own beside its parent's,
/// and where a parent counts a child that does not run on its stack.
#[test]
fn a_child_is_judged_where_its_parent_is() {
    let kept = r#"    <data id="kept" sce:type="bytes[300000]" expr="''"/>"#;
    let steps = r#"    <transition event="look" type="internal">
      <assign location="kept" expr="'ab'"/>
    </transition>"#;
    let count = r#"    <data id="count" sce:type="uint32" expr="0" sce:direction="out"/>"#;
    let child = machine("roomy_child", "", kept, steps);
    let (_, carried) = child.split_once("?>").expect("a document has a prolog");
    let carrying = format!(
        "    <invoke type=\"scxml\" id=\"desk\">\n      <content>{carried}</content>\n    </invoke>"
    );
    let naming = r#"    <invoke type="scxml" id="desk" src="roomy_child.scxml"/>"#;
    let dir = written(&[
        ("naming_parent", machine("naming_parent", "", count, naming)),
        (
            "carrying_parent",
            machine("carrying_parent", "", count, &carrying),
        ),
        ("roomy_child", child.clone()),
    ]);
    let alone = |name: &str, budget: u64| {
        format!(
            "version: \"1.0\"\ntopology:\n  device:\n    machines:\n      {name}:\n        source: \
             {name}.scxml\n{}",
            on_a_stack_of(budget)
        )
    };
    let refused = |name: &str, answer: Result<(), String>| match answer {
        Ok(()) => panic!("{name} fits the default stack"),
        Err(told) => assert!(
            told.contains("codegen/inline-value-over-stack-budget"),
            "{name}: {told}"
        ),
    };
    let desk = "carrying_parent__sce_synth_invoke__desk";
    for (parent, child) in [("naming_parent", "roomy_child"), ("carrying_parent", desk)] {
        let out = tempfile::tempdir().expect("a directory to generate into");
        let on = |budget: u64| {
            let placed = alone(parent, budget);
            generated(dir.path(), parent, &placed, &["--children"], out.path())
        };
        refused(parent, on(DEFAULT_BUDGET));
        on(2 * DEFAULT_BUDGET).unwrap_or_else(|told| panic!("{parent} on a wider stack:\n{told}"));
        let code = std::fs::read_to_string(out.path().join(format!("{child}_sm.h")))
            .unwrap_or_else(|e| panic!("the run of {parent} writes {child}: {e}"));
        assert!(
            code.contains("It runs on its parent's stack") && !code.contains("held to a stack of"),
            "the header of {child} says whose stack it runs on"
        );
    }
    let out = tempfile::tempdir().expect("a directory to generate into");
    let placed = alone("roomy_child", DEFAULT_BUDGET);
    refused(
        "a machine a host drives",
        generated(dir.path(), "roomy_child", &placed, &[], out.path()),
    );
    let apart = on_two_partitions("carrying_parent", desk);
    generated(dir.path(), "carrying_parent", &apart, &[], out.path())
        .unwrap_or_else(|told| panic!("a child on a stack that is not its parent's:\n{told}"));
}

/// An algorithm is held to the default stack by its own chain, for no deployment names one:
/// one past it is refused with who may lower it, one at it is generated, and another language
/// holds the same document to no stack. Red where the check of an algorithm is dropped, where
/// it compares the chain without the frames, and where it judges another backend's.
#[test]
fn an_algorithm_past_the_default_stack_is_refused() {
    let half = (DEFAULT_BUDGET - FRAMES) / 2;
    let dir = written(&[
        ("wide_fill", filled("wide_fill", half + 1)),
        ("full_fill", filled("full_fill", half)),
    ]);
    let generated = |name: &str, language: Language| {
        compile_forge_file(
            &dir.path().join(format!("{name}.scxml")),
            language,
            &[],
            &ForgeCompileOptions::default(),
        )
    };
    let refusal = match generated("wide_fill", Language::Cpp) {
        Err(refused) => told(&refused),
        Ok(_) => panic!("the algorithm fits the default stack"),
    };
    assert_eq!(
        refusal,
        format!(
            "C++ algorithm 'wide_fill' holds up to {} bytes on one stack at once, past the stack \
             budget of {DEFAULT_BUDGET} bytes: {} for the variables and results of the algorithms \
             `wide_fill`; {FRAMES_PART}. No deployment lets a value of an algorithm grow, so its \
             owner narrows the bounds of its variables or of its result (ADR 0086 §16.12)",
            DEFAULT_BUDGET + 2,
            2 * (half + 1)
        )
    );
    for (name, language) in [("full_fill", Language::Cpp), ("wide_fill", Language::Rust)] {
        if let Err(refused) = generated(name, language) {
            panic!("{language:?} generates {name}: {}", refused.error);
        }
    }
}

/// The program that asks the machine on a thread of its sum, once for a payload it raises and
/// once for one delivered as JSON. The host holds the text it hands over in its own frame.
const PROGRAM: &str = r##"#include "wide_desk_sm.h"

#include <pthread.h>

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <string>
#include <string_view>

namespace {

using Machine = ::SCE::Generated::wide_desk::wide_desk;

constexpr std::size_t STACK = 262144U;
constexpr std::size_t TEXT = 65536U;
constexpr std::string_view HEAD = "{\"frame\":\"";
constexpr std::string_view TAIL = "\"}";

struct Asked {
    Machine *machine;
    bool delivered;
    bool answered;
};

void *ask(void *given) {
    Asked &asked = *static_cast<Asked *>(given);
    Machine &machine = *asked.machine;
    std::array<char, TEXT> text{};
    text.fill('A');
    std::copy(HEAD.begin(), HEAD.end(), text.begin());
    std::copy(TAIL.begin(), TAIL.end(), text.end() - TAIL.size());
    if (machine.initialize().has_value()) {
        return nullptr;
    }
    if (asked.delivered) {
        std::string data = "{\"text\":\"";
        for (const char c : text) {
            if (c == '"') {
                data.push_back('\\');
            }
            data.push_back(c);
        }
        data += "\"}";
        machine.raiseExternal("frame.taken", data);
    } else if (!machine.raiseFrameTaken(std::string_view(text.data(), text.size())).empty()) {
        return nullptr;
    }
    machine.step();
    const auto &last = machine.last();
    asked.answered = !machine.why().has_value() && last.has_value() &&
                     last->frame.size() == TEXT - HEAD.size() - TAIL.size() &&
                     std::equal(last->frame.begin(), last->frame.end(), text.begin() + HEAD.size());
    return nullptr;
}

// Whether the machine answers on a thread of exactly its sum.
bool answers(bool delivered) {
    const auto machine = std::make_unique<Machine>();
    Asked asked{machine.get(), delivered, false};
    pthread_attr_t attributes;
    pthread_t thread;
    if (pthread_attr_init(&attributes) != 0 || pthread_attr_setstacksize(&attributes, STACK) != 0 ||
        pthread_create(&thread, &attributes, ask, &asked) != 0 || pthread_join(thread, nullptr) != 0) {
        std::printf("no thread of %zu bytes\n", STACK);
        return false;
    }
    (void)pthread_attr_destroy(&attributes);
    return asked.answered;
}

}  // namespace

int main() {
    const bool raised = answers(false);
    const bool delivered = answers(true);
    std::printf("raised %d, delivered %d\n", raised ? 1 : 0, delivered ? 1 : 0);
    return raised && delivered ? 0 : 1;
}
"##;

/// A machine whose sum is its budget is raised, read and answered on a thread of exactly that
/// stack, with the two values of 64 KiB its lift makes and the one its host holds. Built with
/// no optimization, which keeps every temporary the language makes, and with the one a release
/// has. Red where a copy more of a value of 64 KiB stands than the sum counts, or where the
/// frames of the engine pass the bytes they are counted at: the thread runs off its stack.
#[test]
fn a_machine_runs_on_a_stack_of_exactly_its_sum() {
    let (Some(compiler), Some(ar)) = (toolchain::locate("g++"), toolchain::locate("ar")) else {
        toolchain::skipped("a_machine_runs_on_a_stack_of_exactly_its_sum: no g++ or no ar");
        return;
    };
    let dir = wide_desk();
    let deploy = deployed(dir.path(), &[("wide_desk", on_a_stack_of(262_144))]);
    let out = dir.path().join("out");
    let run = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["orchestrate", "--language", "cpp", "--with-imports"])
        .arg("--scxml")
        .arg(dir.path().join("wide_desk.scxml"))
        .arg("--deploy")
        .arg(&deploy)
        .arg("--output-dir")
        .arg(&out)
        .output()
        .expect("run sce-codegen");
    assert!(
        run.status.success(),
        "the machine generates on a stack of its sum:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    // A delivery arrives as JSON, whose text a member of the engine's compiled base reads.
    let flags = ["-std=c++17".to_string()];
    let base = common::cpp_engine::compiled_base(&compiler, &ar, &flags, dir.path());
    let unit = dir.path().join("program.cpp");
    std::fs::write(&unit, PROGRAM).expect("write the unit");
    for optimization in ["-O0", "-O2"] {
        let program = dir.path().join(format!("program{optimization}"));
        let mut command = Command::new(&compiler);
        command.args(["-std=c++17", "-Wall", "-Wextra", "-Werror", optimization]);
        for directory in common::cpp_engine::engine_include_dirs()
            .into_iter()
            .chain(directories_under(&out))
        {
            command.arg("-I").arg(directory);
        }
        let built = command
            .arg(&unit)
            .arg(&base)
            .arg("-pthread")
            .arg("-o")
            .arg(&program)
            .output()
            .expect("run the compiler");
        assert!(
            built.status.success(),
            "the unit compiles and links with {optimization}:\n{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let ran = Command::new(&program).output().expect("run the program");
        assert!(
            ran.status.success(),
            "built with {optimization}, the machine ends {} on a stack of its sum:\n{}",
            ran.status,
            String::from_utf8_lossy(&ran.stdout)
        );
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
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
