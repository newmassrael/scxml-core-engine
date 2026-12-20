// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0213, step 8d: no two documents of one C11 unit write one
//! file-scope identifier, and two documents whose names begin alike are held
//! apart only where a name of one is a name of the other.
//!
//! Each case is a set compiled together, as `orchestrate` and `check` compile
//! one ([`compile_scxml_with_imports`]), so what is held is the text the C11
//! backend writes:
//!
//! - the machine `sm` spells its state `x_0j.min_bytes`
//!   `SM_STATE_X_0J_MIN_BYTES`, and the enum `sm_state_x_0j` spells its
//!   variant `min_bytes` the same;
//! - the machine's typed `<invoke id="kid">` writes the record
//!   `sm_invoke_kid_result_t`, and an algorithm named
//!   `sm_invoke_kid_result_t` writes its function as the same identifier (a C11
//!   algorithm declares no result type of its own, docs/adr/0175, D11);
//! - the enum `sm_reading` and the algorithm `sm_state_total` begin as the
//!   machine's names do and write none of them, and the set is generated.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};

use sce_build::compile_scxml_with_imports;
use sce_build::filters::to_c11_upper_ident;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::enum_naming::variant_ident;
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::host_invoker_interface::c11_record_stem;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// The type every typed invoke of these documents names, which the host
/// declares it runs.
const HOST_TYPE: &str = "x-app-host";

/// The machine `sm`, whose one state is `x_0j.min_bytes`.
const MACHINE_OF_STATES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="x_0j.min_bytes" datamodel="sce-static" name="sm">
  <state id="x_0j.min_bytes">
    <transition event="go" target="done"/>
  </state>
  <final id="done"/>
</scxml>
"#;

/// The machine `sm`, whose invoke `kid` the host runs and answers with a
/// result of the schema `ask_result`.
const MACHINE_OF_A_TYPED_INVOKE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="asking" datamodel="ecmascript" name="sm">
  <sce:import kind="event-schema" src="ask_result.scxml" as="AskResult"/>
  <state id="asking">
    <invoke type="x-app-host" id="kid" sce:result="AskResult"></invoke>
  </state>
</scxml>
"#;

const RESULT_SCHEMA: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="ask_result" sce:event-name="ask.result">
  <datamodel>
    <data id="granted" sce:type="bool" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An enum named `name` whose variants are `min_bytes` and `low`.
fn enum_named(name: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="enum" name="{name}" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="min_bytes" value="1"/>
      <sce:variant name="low" value="2"/>
    </data>
  </datamodel>
</scxml>
"#
    )
}

/// An algorithm named `name` that adds two numbers. A sum of two `uint32` can
/// leave its type, so the algorithm declares `may-fail`, or the integer
/// contract refuses it before any identifier is judged (SCE_FORGE.md §3.4.1).
fn algorithm_named(name: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="{name}" version="1.0">
  <sce:signature>
    <sce:param name="a" type="uint32"/>
    <sce:param name="b" type="uint32"/>
    <sce:return type="uint32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="a + b"/>
  </sce:body>
</scxml>
"#
    )
}

/// The documents written into one directory: the statechart `sm.scxml` and
/// each forge document of `forge` (a file name and its text), compiled
/// together for C11 with `HOST_TYPE` declared.
fn compile(
    dir: &Path,
    machine: &str,
    forge: &[(&str, String)],
) -> Result<Vec<(String, GeneratedOutput)>, Located<ForgeError>> {
    fs::write(dir.join("ask_result.scxml"), RESULT_SCHEMA).expect("write the result's schema");
    let statechart = dir.join("sm.scxml");
    fs::write(&statechart, machine).expect("write the machine");
    let members: Vec<PathBuf> = forge
        .iter()
        .map(|(file, text)| {
            let path = dir.join(file);
            fs::write(&path, text).expect("write a forge document");
            path
        })
        .collect();
    let members: Vec<&Path> = members.iter().map(PathBuf::as_path).collect();
    compile_scxml_with_imports(
        &[statechart.as_path()],
        &members,
        &sce_build::find_template_dir_for(Language::C11),
        Language::C11,
        &ForgeCompileOptions {
            host_invoker_types: vec![HOST_TYPE.to_string()],
            ..ForgeCompileOptions::default()
        },
        None,
    )
}

/// The refusal of `outcome`, held to the record's shape: its code, the
/// identifier and both documents in its message, and the two documents as
/// the record's place and its `related` site.
fn refused_naming_both(
    outcome: Result<Vec<(String, GeneratedOutput)>, Located<ForgeError>>,
    identifier: &str,
    documents: [&str; 2],
) {
    let located = match outcome {
        Ok(outputs) => panic!(
            "the set was generated: {:?}",
            outputs.iter().map(|(label, _)| label).collect::<Vec<_>>()
        ),
        Err(located) => located,
    };
    let codes: Vec<DiagnosticCode> = located
        .error
        .to_diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect();
    assert_eq!(
        codes,
        [DiagnosticCode::ManifestCIdentifierCollision],
        "{}",
        located.error
    );
    let message = located.error.to_string();
    assert!(message.contains(&format!("'{identifier}'")), "{message}");
    let mut placed = vec![located.location.file.clone()];
    placed.extend(
        located
            .related()
            .iter()
            .map(|site| site.location.file.clone()),
    );
    for document in documents {
        assert!(message.contains(document), "`{document}` in: {message}");
        assert_eq!(
            placed
                .iter()
                .filter(|file| file.ends_with(document))
                .count(),
            1,
            "the record and its related site name `{document}` once: {placed:?}"
        );
    }
}

#[test]
fn a_state_and_an_enum_variant_spelled_as_one_constant_are_refused() {
    let identifier = format!(
        "SM_STATE_{}",
        to_c11_upper_ident(Cow::Borrowed("x_0j.min_bytes"))
    );
    assert_eq!(
        identifier,
        variant_ident(Language::C11, "sm_state_x_0j", "min_bytes"),
        "the case is two documents that spell one constant"
    );
    let dir = tempfile::tempdir().expect("temp dir");
    let outcome = compile(
        dir.path(),
        MACHINE_OF_STATES,
        &[("sm_state_x_0j.scxml", enum_named("sm_state_x_0j"))],
    );
    refused_naming_both(outcome, &identifier, ["sm.scxml", "sm_state_x_0j.scxml"]);
}

#[test]
fn a_typed_invokes_record_and_an_algorithm_of_its_name_are_refused() {
    let identifier = format!("{}_t", c11_record_stem("sm", "kid", "Result"));
    assert_eq!(identifier, "sm_invoke_kid_result_t");
    let dir = tempfile::tempdir().expect("temp dir");
    let outcome = compile(
        dir.path(),
        MACHINE_OF_A_TYPED_INVOKE,
        &[(
            "sm_invoke_kid_result_t.scxml",
            algorithm_named("sm_invoke_kid_result_t"),
        )],
    );
    refused_naming_both(
        outcome,
        &identifier,
        ["sm.scxml", "sm_invoke_kid_result_t.scxml"],
    );
}

#[test]
fn documents_whose_names_begin_as_the_machines_and_never_meet_them_are_generated() {
    let dir = tempfile::tempdir().expect("temp dir");
    let outcome = compile(
        dir.path(),
        MACHINE_OF_STATES,
        &[
            ("sm_reading.scxml", enum_named("sm_reading")),
            ("sm_state_total.scxml", algorithm_named("sm_state_total")),
        ],
    );
    let outputs = outcome.unwrap_or_else(|located| {
        panic!(
            "a set whose names begin alike and never meet was refused: {}",
            located.error
        )
    });
    let written: Vec<&str> = outputs
        .iter()
        .flat_map(|(_, output)| output.files.iter().map(|(file, _)| file.as_str()))
        .collect();
    for file in ["sm_reading.h", "sm_state_total.h"] {
        assert!(written.contains(&file), "`{file}` in {written:?}");
    }
    assert!(
        written.iter().any(|file| file.ends_with("_sm.h")),
        "the machine's header in {written:?}"
    );
}
