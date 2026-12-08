// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! One document has one judgement, whichever command reads it: `generate` and
//! `check` read a statechart through `SCXMLParser::parse_file`, `model` and
//! every formal judge through `formal::document_model::read_document`, and
//! both are held to the one judge of the static data model
//! (`forge::static_datamodel::check`), so a call's argument is held to the
//! bound its parameter states (docs/adr/0192, D3) by one function.
//!
//! What moves a judgement is then what the build is given, and a bound a name
//! carries is given its number by `--limit` (docs/adr/0050): a document one
//! build takes under `--limit drawn=16` is refused by a build given no limit,
//! by either command alike, and the refusal names the limit. A deployment that
//! generates under a limit gives `model` the same one, and the model is then
//! of the machine as built (docs/adr/0156, D17).
//!
//! The same holds of every input that moves what a statechart is (the flags
//! `sce-build/tests/cli_check_generate_parity.rs` lists as read by the model):
//! the directories a fragment is searched in (`--include-dir`), the variant
//! (`--features`) and the types the host serves (`--host-processor`,
//! `--host-invoker`). Each is given to `check`, to `model` and to a formal
//! judge, and the three refuse and take the same documents under it. The
//! deployment that places a machine (`--deploy`) is such an input too:
//! `generate` and `model` given one read one machine, whose event queue holds
//! what the deployment's scheduler gives it where the document declares none.
//!
//! A build of several commands writes its limits once, in a limits file each
//! command is given (`--limits`; docs/adr/0050, the amendment of 2026-12-08),
//! and the commands then judge as one build: the file's numbers reach each,
//! the command line's are laid over them, and a model names each limit it is
//! built with and its number, so two commands given different numbers do not
//! pass for one build.
//!
//! The documents are written beside each other in a directory of their own,
//! but for the fixtures of the static data model every lane runs, which are
//! read where they are.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::formal::document_model::{read_document, write, Options, Reading};
use sce_build::limits::Limits;
use sce_build::parser::SCXMLParser;
use tempfile::{tempdir, TempDir};

/// A generic algorithm whose parameter takes a byte string of at most `N`
/// bytes, and answers its length.
const FRAMED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="framed">
  <sce:bound-param name="N"/>
  <sce:signature>
    <sce:param name="data" type="bytes[$N]"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="len(data)"/>
  </sce:body>
</scxml>
"#;

/// A statechart that imports `framed` at 32 and hands it `payload`, a
/// variable of `bytes[held]`.
fn statechart(held: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="probe" initial="idle">
  <sce:import kind="algorithm" src="framed.scxml" as="Frame">
    <sce:bound-arg name="N" bound="32"/>
  </sce:import>
  <datamodel>
    <data id="payload" sce:type="bytes[{held}]" expr="''"/>
    <data id="out" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="go"><assign location="out" expr="Frame(payload)"/></transition>
  </state>
</scxml>
"#
    )
}

/// What the refusal of an argument past its parameter's bound says of the
/// parameter, on every command.
const PAST_THE_PARAMETER: &str = "bytes[32], the most the parameter of `Frame` takes";

/// Each document of the bundle: the bound of `payload` as written, the limits
/// the build is given, and what the refusal says of the argument, none where
/// the document is taken. A bound the limit `drawn` gives its number is said
/// with the name and the number this build gives it.
const BUNDLE: [(&str, &[&str], Option<&str>); 5] = [
    ("32", &[], None),
    ("300", &[], Some("`payload`, a bytes[300],")),
    (
        "drawn=256",
        &[],
        Some("`payload`, a bytes[drawn=256] as this build bounds `drawn` (`--limit drawn=N`"),
    ),
    (
        "drawn=256",
        &["drawn=64"],
        Some("`payload`, a bytes[drawn=64] as this build bounds `drawn` (`--limit drawn=N`"),
    ),
    ("drawn=256", &["drawn=16"], None),
];

/// The statechart of `held` and the algorithm it calls, in a directory of
/// their own.
fn documents(held: &str) -> (TempDir, PathBuf) {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("framed.scxml"), FRAMED).expect("write the algorithm");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, statechart(held)).expect("write the statechart");
    (dir, path)
}

/// What the read `generate` starts from says of the document at `path`.
fn read_to_generate(path: &Path) -> Result<(), String> {
    SCXMLParser::new()
        .parse_file(&path.to_string_lossy())
        .map(|_| ())
        .map_err(|refusal| refusal.to_string())
}

/// What the read `model` starts from says of it.
fn read_to_model(path: &Path) -> Result<(), String> {
    read_document(&path.to_string_lossy(), Reading::default())
        .map(|_| ())
        .map_err(|refusal| refusal.to_string())
}

/// The two reads take the same documents of the bundle and refuse the same,
/// in the same words, under the same limits; a bound a name carries is held
/// at the number the build gives the name, and its refusal names the limit.
/// Turns red if `read_document` judges an argument otherwise than
/// `parse_file`, if either read drops the limits of the build, or if the
/// refusal of an argument whose bound a limit moves stops naming the limit.
#[test]
fn a_statechart_is_read_alike_to_generate_and_to_model() {
    for (held, given, refused_as) in BUNDLE {
        let (_dir, path) = documents(held);
        let limits = Limits::parse(given.iter().copied()).expect("the limits are well formed");
        let _scope = sce_build::limits::scope(&limits);
        let generated = read_to_generate(&path);
        let modelled = read_to_model(&path);
        assert_eq!(generated, modelled, "bytes[{held}] under {given:?}");
        match (&generated, refused_as) {
            (Ok(()), None) => {}
            (Err(why), Some(argument)) => {
                assert!(why.contains(PAST_THE_PARAMETER), "{why}");
                assert!(
                    why.contains(argument),
                    "bytes[{held}] under {given:?}: {why}"
                );
            }
            (found, _) => panic!("bytes[{held}] under {given:?}: {found:?}"),
        }
    }
}

/// Every statechart among the fixtures of the static data model, which every
/// lane runs, is read alike by the two reads: taken by both, or refused by
/// both in the same words. Turns red if the read `model` starts from holds a
/// document to a rule the generator's does not, or lets one through.
#[test]
fn the_fixtures_every_lane_runs_are_read_alike_to_generate_and_to_model() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel");
    let mut fixtures: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("the fixtures of the static data model")
        .map(|entry| entry.expect("a fixture").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "scxml")
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("static_"))
        })
        .collect();
    fixtures.sort();
    assert!(
        fixtures.len() >= 100,
        "{} fixtures under {}",
        fixtures.len(),
        dir.display()
    );
    let mut taken = 0;
    for path in &fixtures {
        let generated = read_to_generate(path);
        let modelled = read_to_model(path);
        assert_eq!(generated, modelled, "{}", path.display());
        taken += usize::from(generated.is_ok());
    }
    assert!(
        taken >= 50,
        "{taken} of {} fixtures are taken, so the two reads are compared on refusals alone",
        fixtures.len()
    );
}

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// What `sce-codegen` says of the document at `path` run as `command` under
/// the limits `given`: whether it succeeded, and all it printed.
fn run(command: &[&str], given: &[&str], path: &Path) -> (bool, String) {
    run_given(command, given, &[], path)
}

/// As [`run`], the command given `inputs` too, each an argument of its own.
fn run_given(command: &[&str], given: &[&str], inputs: &[String], path: &Path) -> (bool, String) {
    let mut run = Command::new(sce_codegen_bin());
    run.arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json");
    for limit in given {
        run.arg("--limit").arg(limit);
    }
    let out = run
        .args(command)
        .args(inputs)
        .arg(path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// The binary's commands are given the limits of one command line, and judge
/// the bundle alike: `check`, which judges as `generate` does, `model` and
/// `formal obligations`, which reads each document as every formal judge
/// does, refuse the same documents for the argument past its parameter's
/// bound, naming the limit where one moves it, and take the same under the
/// limit that makes the argument fit. Turns red if `--limit` reaches one
/// command and not another, or if one command judges the call and another
/// does not.
#[test]
fn the_commands_judge_a_call_alike_under_the_limits_of_their_command_line() {
    for (held, given, refused_as) in BUNDLE {
        let (_dir, path) = documents(held);
        let (checked, check_said) = run(&["check", "-l", "rust"], given, &path);
        let (modelled, model_said) = run(&["model"], given, &path);
        let (listed, obligations_said) = run(&["formal", "obligations"], given, &path);
        for (command, succeeded, said) in [
            ("check", checked, &check_said),
            ("model", modelled, &model_said),
            ("formal obligations", listed, &obligations_said),
        ] {
            assert_eq!(
                said.contains(PAST_THE_PARAMETER),
                refused_as.is_some(),
                "{command} of bytes[{held}] under {given:?}:\n{said}"
            );
            if let Some(argument) = refused_as {
                assert!(
                    !succeeded && said.contains(argument),
                    "{command} of bytes[{held}] under {given:?}:\n{said}"
                );
            }
        }
    }
}

/// A statechart that splices a fragment into its one state by name.
const SPLICING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:xi="http://www.w3.org/2001/XInclude"
       version="1.0" initial="waiting" name="splicing">
  <state id="waiting">
    <xi:include href="splicing_row.fragment.xml"/>
  </state>
  <final id="done"/>
</scxml>
"#;

/// The fragment `SPLICING` splices: the transition that leaves its state.
const SPLICED_ROW: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<wrap xmlns="http://www.w3.org/2005/07/scxml">
  <transition event="go" target="done"/>
</wrap>
"#;

/// The features `GATED` is written against.
const GATED_FEATURES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="feature-model" name="gated_features">
  <sce:feature name="alarm"/>
</scxml>
"#;

/// A statechart one of whose transitions only the feature `alarm` keeps.
const GATED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" name="gated" initial="closed">
  <sce:import kind="feature-model" src="gated_features.scxml" as="features"/>
  <state id="closed">
    <transition event="open" target="opened"/>
    <transition event="tamper" sce:requires="alarm"/>
  </state>
  <state id="opened">
    <transition event="close" target="closed"/>
  </state>
</scxml>
"#;

/// A statechart that asks nothing of what its build is given.
const PLAIN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="plain" initial="closed">
  <state id="closed">
    <transition event="open" target="opened"/>
  </state>
  <state id="opened">
    <transition event="close" target="closed"/>
  </state>
</scxml>
"#;

/// One input that moves what a statechart is: the flag, the statechart it is
/// shown on with the documents beside it, a fragment kept in a directory of
/// its own (which `{fragments}` names in an argument), the arguments under
/// which the statechart is refused and those under which it is taken, and
/// the code of the refusal where this file can name it.
struct Input {
    flag: &'static str,
    statechart: &'static str,
    beside: &'static [(&'static str, &'static str)],
    fragment: Option<(&'static str, &'static str)>,
    refused_under: &'static [&'static str],
    taken_under: &'static [&'static str],
    refused_as: Option<&'static str>,
}

/// The inputs but the limits, which the bundle above shows.
const INPUTS: [Input; 4] = [
    Input {
        flag: "--include-dir",
        statechart: SPLICING,
        beside: &[],
        fragment: Some(("splicing_row.fragment.xml", SPLICED_ROW)),
        refused_under: &[],
        taken_under: &["--include-dir", "{fragments}"],
        refused_as: Some("xml/xinclude-not-found"),
    },
    Input {
        flag: "--features",
        statechart: GATED,
        beside: &[("gated_features.scxml", GATED_FEATURES)],
        fragment: None,
        refused_under: &["--features=ghost"],
        taken_under: &["--features=alarm"],
        refused_as: None,
    },
    Input {
        flag: "--host-processor",
        statechart: PLAIN,
        beside: &[],
        fragment: None,
        refused_under: &["--host-processor", "sce:bus"],
        taken_under: &["--host-processor", "x-bus"],
        refused_as: Some("cli/reserved-host-type"),
    },
    Input {
        flag: "--host-invoker",
        statechart: PLAIN,
        beside: &[],
        fragment: None,
        refused_under: &["--host-invoker", "sce:run"],
        taken_under: &["--host-invoker", "x-run"],
        refused_as: Some("cli/reserved-host-type"),
    },
];

/// The commands every input is given to: `check`, which judges as `generate`
/// does, `model`, and a formal judge that reads each document it is given.
const COMMANDS: [&[&str]; 3] = [
    &["check", "-l", "rust"],
    &["model"],
    &["formal", "obligations"],
];

/// The code of the first refusal `said` holds, none where it holds none.
fn first_code(said: &str) -> Option<String> {
    let code = regex::Regex::new(r#""code":\s*"([^"]+)""#).expect("the pattern of a code");
    code.captures(said).map(|found| found[1].to_string())
}

/// Each input that moves what a statechart is reaches `check`, `model` and a
/// formal judge alike: under the arguments that refuse the statechart every
/// command fails with one and the same code, and under the arguments that
/// take it none prints that code. Turns red if a command does not take the
/// flag (clap refuses it with a code of its own), reads the document without
/// it (`read_document` building a parser that searches no directory, or
/// declaring nothing to the model), or holds the argument to another rule.
#[test]
fn the_commands_judge_a_document_alike_under_each_input_of_their_command_line() {
    for input in &INPUTS {
        let dir = tempdir().expect("a directory of the documents");
        let fragments = tempdir().expect("a directory of the fragment");
        let path = dir.path().join("probe.scxml");
        std::fs::write(&path, input.statechart).expect("write the statechart");
        for (name, text) in input.beside {
            std::fs::write(dir.path().join(name), text).expect("write a document beside it");
        }
        if let Some((name, text)) = input.fragment {
            std::fs::write(fragments.path().join(name), text).expect("write the fragment");
        }
        let given = |arguments: &[&str]| -> Vec<String> {
            arguments
                .iter()
                .map(|argument| {
                    argument.replace("{fragments}", &fragments.path().to_string_lossy())
                })
                .collect()
        };
        let mut refusals = Vec::new();
        for command in COMMANDS {
            let (succeeded, said) = run_given(command, &[], &given(input.refused_under), &path);
            let code = first_code(&said);
            assert!(
                !succeeded && code.is_some(),
                "{command:?} under {:?} of {}:\n{said}",
                input.refused_under,
                input.flag
            );
            refusals.push((command, code.expect("a code")));
        }
        let refused_as = refusals[0].1.clone();
        for (command, code) in &refusals {
            assert_eq!(
                code, &refused_as,
                "{command:?} refuses under {:?} of {} with another code than check",
                input.refused_under, input.flag
            );
        }
        if let Some(expected) = input.refused_as {
            assert_eq!(refused_as, expected, "{}", input.flag);
        }
        for command in COMMANDS {
            let (_, said) = run_given(command, &[], &given(input.taken_under), &path);
            assert!(
                !said.contains(&refused_as) && !said.contains("cli/usage"),
                "{command:?} under {:?} of {}:\n{said}",
                input.taken_under,
                input.flag
            );
        }
    }
}

/// A statechart that declares no capacity of its event queue: the machine
/// `placed` of [`PLACED_BY`].
const PLACED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="placed" datamodel="ecmascript" initial="idle">
  <state id="idle">
    <transition event="go" target="busy"/>
  </state>
  <state id="busy">
    <transition event="rest" target="idle"/>
  </state>
</scxml>
"#;

/// A deployment of one machine, `placed`, whose scheduler gives its event
/// queue a capacity of 5.
const PLACED_BY: &str = r#"version: "1.0"
topology:
  dev1:
    machines:
      placed:
        source: placed.scxml
        platform:
          class: ap
          os: linux
        scheduler:
          kind: cooperative
          worker_stack_budget: 1024
          tick_period_us: 1000
          worker_slot_budget_us: 100
          keepalive_jitter_budget_us: 50
          default_event_queue_capacity: 5
"#;

/// The line the Rust machine carries for an event queue of 5.
const QUEUE_OF_5: &str = "pub const EVENT_QUEUE_CAPACITY: usize = 5;";

/// `generate --deploy` and `model --deploy` read one machine: the capacity
/// the deployment's scheduler gives the event queue of a document that
/// declares none is the generated machine's and the model's, named the
/// deployment's there, and with no deployment both are of the document as
/// written. Turns red if `model` does not take the flag, or reads the
/// document without the deployment's mutations (the call of
/// `apply_deploy_model_mutations` in `read_document`), so the code holds the
/// deployment's queue and the model the runtime's.
#[test]
fn a_deployed_machine_is_modelled_at_the_capacity_it_is_generated_with() {
    let dir = tempdir().expect("a directory of the documents");
    let path = dir.path().join("placed.scxml");
    std::fs::write(&path, PLACED).expect("write the statechart");
    let deployment = dir.path().join("deploy.yaml");
    std::fs::write(&deployment, PLACED_BY).expect("write the deployment");
    let deployed = [
        "--deploy".to_string(),
        deployment.to_string_lossy().into_owned(),
    ];

    let generated_into = |name: &str, given: &[String]| -> String {
        let out = dir.path().join(name);
        let mut inputs = given.to_vec();
        inputs.extend([
            "--language".to_string(),
            "rust".to_string(),
            "--output-dir".to_string(),
            out.to_string_lossy().into_owned(),
        ]);
        let (succeeded, said) = run_given(&["generate"], &[], &inputs, &path);
        assert!(succeeded, "generate under {given:?}:\n{said}");
        std::fs::read_to_string(out.join("placed_sm.rs")).expect("the machine")
    };
    let assumed = |given: &[String]| -> String {
        let mut inputs = vec!["--assumptions".to_string()];
        inputs.extend(given.iter().cloned());
        let (succeeded, said) = run_given(&["model"], &[], &inputs, &path);
        assert!(succeeded, "model under {given:?}:\n{said}");
        said
    };

    let machine = generated_into("deployed", &deployed);
    assert!(machine.contains(QUEUE_OF_5), "{machine}");
    let module = assumed(&deployed);
    assert!(
        module.contains(
            "5, the deployment's scheduler.default_event_queue_capacity: the document declares \
             no sce:capacity; held in the slots s1..s5."
        ),
        "{module}"
    );

    let machine = generated_into("written", &[]);
    assert!(!machine.contains("EVENT_QUEUE_CAPACITY"), "{machine}");
    let module = assumed(&[]);
    assert!(
        module
            .contains("the runtime's MAX_EVENT_QUEUE_DEPTH: the document declares no sce:capacity"),
        "{module}"
    );
}

/// A document the deployment places no machine on has no build under it:
/// `generate --deploy` refuses it where it makes the machine's transport, and
/// `model` and a formal judge, which make none, refuse it with the same code
/// and do not model it as written. Turns red if a judge given a deployment
/// passes over a document the deployment does not place (the call of
/// `find_machine_bindings` in `document_model::placed`), or does not take the
/// flag (clap refuses it with a code of its own).
#[test]
fn a_document_the_deployment_does_not_place_is_refused_by_every_command() {
    let dir = tempdir().expect("a directory of the documents");
    let path = dir.path().join("stray.scxml");
    std::fs::write(&path, PLACED.replace(r#"name="placed""#, r#"name="stray""#))
        .expect("write the statechart");
    // The machine the deployment does place, beside it: the deployment is one
    // a build takes, and only the document given is not of it.
    std::fs::write(dir.path().join("placed.scxml"), PLACED).expect("write the placed machine");
    let deployment = dir.path().join("deploy.yaml");
    std::fs::write(&deployment, PLACED_BY).expect("write the deployment");
    let deployed = [
        "--deploy".to_string(),
        deployment.to_string_lossy().into_owned(),
    ];
    let mut generating = deployed.to_vec();
    generating.extend([
        "--language".to_string(),
        "rust".to_string(),
        "--output-dir".to_string(),
        dir.path().join("out").to_string_lossy().into_owned(),
    ]);

    let mut refusals = Vec::new();
    for (command, inputs) in [
        (&["generate"][..], &generating[..]),
        (&["model"][..], &deployed[..]),
        (&["formal", "obligations"][..], &deployed[..]),
    ] {
        let (succeeded, said) = run_given(command, &[], inputs, &path);
        let code = first_code(&said);
        assert!(!succeeded && code.is_some(), "{command:?}:\n{said}");
        refusals.push((command, code.expect("a code")));
    }
    let refused_as = refusals[0].1.clone();
    assert!(!refused_as.starts_with("cli/"), "{refused_as}");
    for (command, code) in &refusals {
        assert_eq!(
            code, &refused_as,
            "{command:?} refuses the document with another code than generate"
        );
    }
}

/// The limits file of a build in `dir`, whose `limits` are written as the
/// members of a JSON object.
fn limits_file(dir: &Path, limits: &str) -> String {
    let path = dir.join("limits.json");
    std::fs::write(&path, format!("{{\"v\": 1, \"limits\": {{{limits}}}}}\n"))
        .expect("write the limits file");
    path.to_string_lossy().into_owned()
}

/// What the build's file gives `drawn` and the names beside it, the limits
/// of the command line laid over it, and what the refusal says of the
/// argument, none where the document is taken: the file alone, the command
/// line over the file in each direction, and a name of the file that no
/// document of the run carries.
const ONE_FILE: [(&str, &[&str], Option<&str>); 4] = [
    (r#""drawn": 16"#, &[], None),
    (
        r#""drawn": 64"#,
        &[],
        Some("`payload`, a bytes[drawn=64] as this build bounds `drawn` (`--limit drawn=N`"),
    ),
    (r#""drawn": 64, "unread": 9"#, &["drawn=16"], None),
    (
        r#""drawn": 16"#,
        &["drawn=64"],
        Some("`payload`, a bytes[drawn=64] as this build bounds `drawn` (`--limit drawn=N`"),
    ),
];

/// A build writes its limits once (docs/adr/0050, the amendment of
/// 2026-12-08): `check`, `model` and `formal obligations` given one limits
/// file judge the call as one build, taking the document where the file's
/// number makes the argument fit and refusing it by the limit's name and the
/// file's number where it does not, and a `--limit` of the command line is
/// laid over the file's number for its name. Turns red if a command does not
/// take `--limits`, reads the document without the file's numbers, or lets
/// the file's number stand under the command line's.
#[test]
fn every_command_reads_the_limits_one_file_holds() {
    for (written, given, refused_as) in ONE_FILE {
        let (dir, path) = documents("drawn=256");
        let inputs = ["--limits".to_string(), limits_file(dir.path(), written)];
        for command in COMMANDS {
            let (succeeded, said) = run_given(command, given, &inputs, &path);
            assert!(
                !said.contains("cli/usage"),
                "{command:?} under {written} and {given:?}:\n{said}"
            );
            assert_eq!(
                said.contains(PAST_THE_PARAMETER),
                refused_as.is_some(),
                "{command:?} under {written} and {given:?}:\n{said}"
            );
            if let Some(argument) = refused_as {
                assert!(
                    !succeeded && said.contains(argument),
                    "{command:?} under {written} and {given:?}:\n{said}"
                );
            }
        }
    }
}

/// What is no limits file ends each command before it reads a document, with
/// every reason at once: a file that is not there as a file that cannot be
/// read, and one of another version that holds what is no limit name as a
/// refusal of the command line. Turns red if a command reads its document
/// under a file it could not read, or stops at the first reason.
#[test]
fn a_file_that_holds_no_limits_ends_every_command_with_its_reasons() {
    let (dir, path) = documents("32");
    let absent = dir
        .path()
        .join("absent.json")
        .to_string_lossy()
        .into_owned();
    let other = dir.path().join("other.json");
    std::fs::write(&other, r#"{"v": 2, "limits": {"Drawn": 16}}"#).expect("write the file");
    let other = other.to_string_lossy().into_owned();
    for command in COMMANDS {
        let (succeeded, said) = run_given(
            command,
            &[],
            &["--limits".to_string(), absent.clone()],
            &path,
        );
        assert!(
            !succeeded && first_code(&said).as_deref() == Some("cli/read-input"),
            "{command:?} given a limits file that is not there:\n{said}"
        );
        let (succeeded, said) = run_given(
            command,
            &[],
            &["--limits".to_string(), other.clone()],
            &path,
        );
        assert!(
            !succeeded && first_code(&said).as_deref() == Some("cli/usage"),
            "{command:?} given a file of another version:\n{said}"
        );
        assert!(
            said.contains("v is 2, and the version read is 1")
                && said.contains("`Drawn` is not a limit name"),
            "{command:?} does not give every reason:\n{said}"
        );
    }
}

/// A statechart that holds a map bounded by the limit `max_seats`.
const SEATS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" initial="a" name="seats">
  <datamodel>
    <data id="seats" sce:type="map&lt;uint32, bool&gt;[max_seats=64]"/>
  </datamodel>
  <state id="a"/>
</scxml>
"#;

/// Two commands that read one document under two sets of limits do not pass
/// for one build: the model of each names, among the bounds a verdict that
/// holds is said within, each limit it was built with and its number, the
/// file's or the one the command line laid over it, and a model built as
/// written names none. Turns red if the model stops naming a limit it took,
/// names the file's number under a command line that moved it, or names one
/// where no number was given.
#[test]
fn a_model_names_each_limit_it_is_built_with_and_its_number() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("seats.scxml");
    std::fs::write(&path, SEATS).expect("write the statechart");
    let shown = path.to_string_lossy().into_owned();
    let bounds_under = |limits: &Limits| -> Vec<String> {
        let _scope = sce_build::limits::scope(limits);
        let model = read_document(&shown, Reading::default()).expect("the statechart is read");
        write(&model, &shown, Options::default())
            .expect("a model")
            .tables
            .bounds
            .into_iter()
            .filter(|bound| bound.starts_with("the limit "))
            .collect()
    };
    let file = Limits::from_file_text(r#"{"v": 1, "limits": {"max_seats": 2, "unread": 9}}"#)
        .expect("a limits file");
    assert_eq!(
        bounds_under(&file),
        ["the limit `max_seats` the model is built with (2)"]
    );
    let laid_over = file.overlaid(Limits::parse(["max_seats=3"]).expect("a limit"));
    assert_eq!(
        bounds_under(&laid_over),
        ["the limit `max_seats` the model is built with (3)"]
    );
    assert!(bounds_under(&Limits::none()).is_empty());
}
