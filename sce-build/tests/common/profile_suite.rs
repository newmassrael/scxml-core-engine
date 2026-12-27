// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A test suite of the test profile a test writes into a directory of its own
//! (docs/SCE_TEST_PROFILE.md §11): one test case whose main test component
//! receives, on a port mapped to the test system, a message of one record,
//! so a test can vary the record and what it reaches and read what the TTCN-3
//! export makes of it.
//!
//! The documents a test writes to be refused are written here, at run time,
//! and never committed: a committed fixture holding what the export refuses
//! would be a document every other sweep of the fixtures reads too.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::generator::Language;

/// The root element's namespaces and version, which every document writes.
const ROOT: &str =
    "xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" version=\"1.0\"";

/// A document: `<scxml>` with `attributes` beside the namespaces, holding
/// `body`.
pub fn document(attributes: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<scxml {ROOT} {attributes}>\n{body}</scxml>\n"
    )
}

/// Write `text` to `<stem>.scxml` in `dir`, and answer its path.
pub fn write(dir: &Path, stem: &str, text: &str) -> PathBuf {
    let path = dir.join(format!("{stem}.scxml"));
    std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    path
}

/// An event schema `<stem>.scxml` of the event `event`, its `imports` and the
/// `<data>` lines of `fields`, written to `dir`.
pub fn write_event_schema(dir: &Path, stem: &str, event: &str, imports: &str, fields: &str) {
    write(
        dir,
        stem,
        &document(
            &format!("sce:kind=\"event-schema\" name=\"{stem}\" sce:event-name=\"{event}\""),
            &format!("{imports}  <datamodel>\n{fields}  </datamodel>\n"),
        ),
    );
}

/// Write a suite whose message holds a value of the enum `outcome.scxml`,
/// whose first variant is named `variant`, and answer the suite's path.
pub fn write_suite_of_enum(dir: &Path, variant: &str) -> PathBuf {
    write(
        dir,
        "outcome",
        &document(
            "sce:kind=\"enum\" name=\"outcome\" sce:underlying-type=\"uint8\"",
            &format!(
                "  <datamodel>\n    <data id=\"variants\">\n      <sce:variant name=\"{variant}\" \
                 value=\"0\"/>\n      <sce:variant name=\"stays\" value=\"1\"/>\n    </data>\n  \
                 </datamodel>\n"
            ),
        ),
    );
    write_event_schema(
        dir,
        "report",
        "probe.report",
        "  <sce:import kind=\"enum\" src=\"outcome.scxml\" as=\"Outcome\"/>\n",
        "    <data id=\"outcome\" sce:type=\"enum:Outcome\" sce:direction=\"in\"/>\n",
    );
    write_suite(dir, "report", false)
}

/// Write the suite `probe_suite.scxml` to `dir` as [`write_suite`] does, its
/// main test component's imports beside the port's `imports` and its
/// declarations and states `body`, its initial state `initial`, and the
/// suite's `<sce:module-parameter>` lines `parameters`; answer the suite's
/// path. The port carries the record of `<message>.scxml` in.
pub fn write_suite_of_component(
    dir: &Path,
    message: &str,
    initial: &str,
    imports: &str,
    body: &str,
    parameters: &str,
) -> PathBuf {
    let suite = write_suite(dir, message, false);
    write(
        dir,
        "probe_tester",
        &document(
            &format!(
                "sce:kind=\"test-component\" name=\"probe_tester\" datamodel=\"sce-static\" \
                 initial=\"{initial}\""
            ),
            &format!(
                "  <sce:import kind=\"test-port-type\" src=\"probe_port.scxml\" as=\"ProbePort\"/>\n\
                 {imports}  <sce:test-port id=\"sut\" type=\"ProbePort\"/>\n{body}"
            ),
        ),
    );
    write(
        dir,
        "probe_suite",
        &document(
            "sce:kind=\"test-suite\" name=\"probe_suite\"",
            &format!(
                "  <sce:import kind=\"test-case\" src=\"probe_case.scxml\" as=\"ProbeCase\"/>\n\
                 {parameters}  <sce:execute test-case=\"ProbeCase\"/>\n"
            ),
        ),
    );
    suite
}

/// Write to `dir` the suite `no_defaults.scxml`, which runs the test case
/// `answers_the_job.scxml` of `runtime` and declares three module parameters:
/// `job`, an integer the test case reads, and `key`, a secret byte string,
/// neither with a default, and between them `run_label`, a text at
/// `nightly`. Answer its path.
pub fn write_suite_without_defaults(dir: &Path, runtime: &Path) -> PathBuf {
    write(
        dir,
        "no_defaults",
        &document(
            "sce:kind=\"test-suite\" name=\"no_defaults\"",
            &format!(
                "  <sce:import kind=\"test-case\" src=\"{}/answers_the_job.scxml\" \
                 as=\"AnswersTheJob\"/>\n  \
                 <sce:module-parameter id=\"job\" type=\"uint32\" description=\"The job the device \
                 is asked for.\"/>\n  \
                 <sce:module-parameter id=\"run_label\" type=\"string[8]\" value=\"nightly\"/>\n  \
                 <sce:module-parameter id=\"key\" type=\"bytes[2]\" secret=\"true\"/>\n  \
                 <sce:execute test-case=\"AnswersTheJob\"/>\n",
                runtime.display()
            ),
        ),
    )
}

/// Write to `dir` the suite `one_text.scxml`, which runs no test case and
/// declares one module parameter, the text `label`, with no default: a suite
/// whose unit writes no saved value of its own. Answer its path.
pub fn write_suite_of_one_text(dir: &Path) -> PathBuf {
    write(
        dir,
        "one_text",
        &document(
            "sce:kind=\"test-suite\" name=\"one_text\"",
            "  <sce:module-parameter id=\"label\" type=\"string[8]\"/>\n",
        ),
    )
}

/// Write the suite `probe_suite.scxml` to `dir`, with its test case, its
/// configuration, its main test component and its port type, and answer the
/// suite's path. The port type carries the record of `<message>.scxml`, which
/// the caller writes, into the component; the component receives it with the
/// template `probe_match.scxml`, which the caller writes too, when `matched`,
/// and receives any message otherwise.
pub fn write_suite(dir: &Path, message: &str, matched: bool) -> PathBuf {
    write(
        dir,
        "probe_port",
        &document(
            "sce:kind=\"test-port-type\" name=\"probe_port\"",
            &format!(
                "  <sce:import kind=\"event-schema\" src=\"{message}.scxml\" as=\"Message\"/>\n  \
                 <sce:message type=\"Message\" direction=\"in\"/>\n"
            ),
        ),
    );
    let (template_import, template_use) = if matched {
        (
            "  <sce:import kind=\"test-template\" src=\"probe_match.scxml\" as=\"Match\"/>\n",
            " sce:test-template=\"Match\"",
        )
    } else {
        ("", "")
    };
    write(
        dir,
        "probe_tester",
        &document(
            "sce:kind=\"test-component\" name=\"probe_tester\" datamodel=\"sce-static\" \
             initial=\"waiting\"",
            &format!(
                "  <sce:import kind=\"test-port-type\" src=\"probe_port.scxml\" as=\"ProbePort\"/>\n\
                 {template_import}  <sce:test-port id=\"sut\" type=\"ProbePort\"/>\n  \
                 <state id=\"waiting\">\n    <transition sce:receive=\"sut\"{template_use} \
                 target=\"done\">\n      <sce:setverdict value=\"pass\"/>\n    </transition>\n  \
                 </state>\n  <final id=\"done\"/>\n"
            ),
        ),
    );
    write(
        dir,
        "probe_configuration",
        &document(
            "sce:kind=\"test-configuration\" name=\"probe_configuration\"",
            "  <sce:import kind=\"test-component\" src=\"probe_tester.scxml\" as=\"Tester\"/>\n  \
             <sce:import kind=\"test-port-type\" src=\"probe_port.scxml\" as=\"ProbePort\"/>\n  \
             <sce:mtc type=\"Tester\"/>\n  <sce:system-port id=\"sut\" type=\"ProbePort\"/>\n  \
             <sce:map component=\"mtc\" port=\"sut\" system-port=\"sut\"/>\n",
        ),
    );
    write(
        dir,
        "probe_case",
        &document(
            "sce:kind=\"test-case\" name=\"probe_case\" sce:configuration=\"Configuration\"",
            "  <sce:import kind=\"test-configuration\" src=\"probe_configuration.scxml\" \
             as=\"Configuration\"/>\n",
        ),
    );
    write(
        dir,
        "probe_suite",
        &document(
            "sce:kind=\"test-suite\" name=\"probe_suite\"",
            "  <sce:import kind=\"test-case\" src=\"probe_case.scxml\" as=\"ProbeCase\"/>\n  \
             <sce:execute test-case=\"ProbeCase\"/>\n",
        ),
    )
}

/// The namespaces a document that includes a part writes beside the ones
/// [`document`] writes.
const XI: &str = "xmlns:xi=\"http://www.w3.org/2001/XInclude\"";

/// The part two components of [`write_suite_of_shared_states`] include,
/// `shared/settling.xml`: a state, and an include of [`REPORTED`].
pub const SETTLING: &str = r#"<fragment xmlns="http://www.w3.org/2005/07/scxml"
          xmlns:sce="http://sce.dev/ext"
          xmlns:xi="http://www.w3.org/2001/XInclude">
  <state id="settling">
    <onentry>
      <log label="settling"/>
    </onentry>
    <transition sce:receive="sut" target="reported">
      <sce:setverdict value="pass"/>
    </transition>
  </state>
  <xi:include href="parts/reported.xml"/>
</fragment>
"#;

/// The part [`SETTLING`] includes, `shared/parts/reported.xml`: its state
/// stands on the row its root does.
pub const REPORTED: &str = r#"<fragment xmlns="http://www.w3.org/2005/07/scxml"><state id="reported">
    <transition target="done"/>
  </state>
</fragment>
"#;

/// The part the suite of [`write_suite_of_shared_states`] includes,
/// `shared/parameters.xml`: one row, its root and a module parameter.
pub const PARAMETERS: &str = "<fragment xmlns:sce=\"http://sce.dev/ext\">\
<sce:module-parameter id=\"shared\" type=\"uint8\" value=\"1\"/></fragment>\n";

/// Write `text` to the file `name` in `dir`, with the directories it stands
/// in.
pub fn write_file(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    let holds = path.parent().expect("a file stands in a directory");
    std::fs::create_dir_all(holds).unwrap_or_else(|e| panic!("make {}: {e}", holds.display()));
    std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
}

/// Write the component `<stem>.scxml` to `dir`: it waits for a report on its
/// port, then goes to `target`; `declared` stands between its port and its
/// first state, and `included` between that state and its `<final>`.
pub fn write_component_that_includes(
    dir: &Path,
    stem: &str,
    target: &str,
    declared: &str,
    included: &str,
) {
    write(
        dir,
        stem,
        &document(
            &format!(
                "{XI} sce:kind=\"test-component\" name=\"{stem}\" datamodel=\"sce-static\" \
                 initial=\"waiting\""
            ),
            &format!(
                "  <sce:import kind=\"test-port-type\" src=\"probe_port.scxml\" as=\"ProbePort\"/>\n  \
                 <sce:test-port id=\"sut\" type=\"ProbePort\"/>\n{declared}  \
                 <state id=\"waiting\">\n    <transition sce:receive=\"sut\" target=\"{target}\"/>\n  \
                 </state>\n{included}  <final id=\"done\"/>\n"
            ),
        ),
    );
}

/// Write the suite `probe_suite.scxml` to `dir` as [`write_suite`] does, its
/// message the record of one number, and its component holding `included`
/// before its `<final>`; answer the suite's path.
pub fn write_suite_that_includes(dir: &Path, included: &str) -> PathBuf {
    write_event_schema(
        dir,
        "report",
        "probe.report",
        "",
        "    <data id=\"level\" sce:type=\"uint8\" sce:direction=\"in\"/>\n",
    );
    let suite = write_suite(dir, "report", false);
    write_component_that_includes(dir, "probe_tester", "done", "", included);
    suite
}

/// Write to `dir` a suite whose two components hold the states of one file:
/// `probe_tester.scxml` and `second_tester.scxml` each include [`SETTLING`],
/// at another row, and hold a `<final>` after it; the suite includes
/// [`PARAMETERS`] and declares a module parameter after it. Answer the
/// suite's path.
pub fn write_suite_of_shared_states(dir: &Path) -> PathBuf {
    let shared = "  <xi:include href=\"shared/settling.xml\"/>\n";
    write_suite_that_includes(dir, "");
    write_file(dir, "shared/settling.xml", SETTLING);
    write_file(dir, "shared/parts/reported.xml", REPORTED);
    write_file(dir, "shared/parameters.xml", PARAMETERS);
    write_component_that_includes(dir, "probe_tester", "settling", "", shared);
    write_component_that_includes(
        dir,
        "second_tester",
        "settling",
        "  <sce:test-timer id=\"late\" duration=\"1s\"/>\n",
        shared,
    );
    for (stem, from, to) in [
        ("configuration", "probe_tester", "second_tester"),
        ("case", "probe_configuration", "second_configuration"),
    ] {
        let path = dir.join(format!("probe_{stem}.scxml"));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let name = format!("name=\"probe_{stem}\"");
        assert!(text.contains(from) && text.contains(&name), "{text}");
        write(
            dir,
            &format!("second_{stem}"),
            &text
                .replace(from, to)
                .replace(&name, &format!("name=\"second_{stem}\"")),
        );
    }
    write(
        dir,
        "probe_suite",
        &document(
            &format!("{XI} sce:kind=\"test-suite\" name=\"probe_suite\""),
            "  <sce:import kind=\"test-case\" src=\"probe_case.scxml\" as=\"ProbeCase\"/>\n  \
             <sce:import kind=\"test-case\" src=\"second_case.scxml\" as=\"SecondCase\"/>\n  \
             <xi:include href=\"shared/parameters.xml\"/>\n  \
             <sce:module-parameter id=\"own\" type=\"uint8\" value=\"2\"/>\n  \
             <sce:execute test-case=\"ProbeCase\"/>\n  \
             <sce:execute test-case=\"SecondCase\"/>\n",
        ),
    )
}

/// The committed test configuration whose map hands the system adapter three
/// values (docs/adr/0247, D12), `opens_the_link` the first its map writes.
pub fn linked_configuration() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/test_profile/assembly/ping_link_configuration.scxml")
}

/// `generated`, what `language` makes of [`linked_configuration`], is the
/// refusal of a backend that generates no value a map hands the system adapter
/// yet (`codegen_matrix::MAP_PARAMETER_BACKENDS`): it names the map, the
/// parameter and the backend.
///
/// The change that gives a runtime those values turns its backend's test over:
/// the test then holds the values of the tables, and calls this no more.
pub fn assert_map_parameters_are_not_generated(
    generated: Result<Vec<(String, String)>, Located<ForgeError>>,
    language: Language,
) {
    let Err(refusal) = generated else {
        panic!("a map that hands the system adapter a value generated on {language:?}");
    };
    let record = &refusal.error.to_diagnostics()[0];
    assert_eq!(
        record.code,
        DiagnosticCode::GenerateUnsupportedFeature,
        "{refusal:?}"
    );
    let named = format!(
        "the <sce:map> of the port 'sut' of the component 'mtc' hands the system adapter the \
         parameter 'opens_the_link', which is not generated on {} yet",
        language.canonical_name()
    );
    assert!(
        record.message.contains(&named),
        "the refusal says `{named}`: {}",
        record.message
    );
}
