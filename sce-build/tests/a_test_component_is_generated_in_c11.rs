// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A test component generated in C11 (docs/SCE_TEST_PROFILE.md §11.9, §12.3,
//! §12.6 slice 6): the statechart machine of the document, each branch a
//! transition on the round's snapshot event guarded by its `cond` and its
//! match, the statement taking it before its content, the statements of the
//! profile, a `<log>` and a send as calls on the component's runtime context,
//! a PTC through the host invoker door; and beside the machine the component
//! the profile's runtime drives, which constructs the machine with its doors,
//! sets its context on it and only then enters its initial configuration. The
//! twin of `a_test_component_is_generated_in_python.rs`, over the same
//! fixtures.
//!
//! What is C's own: a receive branch with a template matches through a
//! function of the machine's own, which binds the template's arguments to its
//! `matches` (C has no closure); a message's value is known by the name of its
//! record's C type (`<unit>_value_type`); a send lends its value from a local
//! of the block its request stands in; a text the content reads is copied into
//! the buffer the machine keeps for it; nothing is allocated, the component
//! being storage its factory owns. C11 holds a number, a `bool`, a text, a
//! byte string and an enum of a received message as the record's unit does, a
//! byte string's bytes and length copied into the array of the machine's
//! channel; a union, a list of records and a record that may be absent inside
//! a message are made by functions of the machine, since C has no closure to
//! bind a case's record or an element by. A module
//! parameter starts at its type's zero, or its enum's first variant, and is
//! read from the run as a saved value of its type is read back, between the
//! construction of the machine and the entry into its initial configuration.
//! What C11 refuses is held here too: a component that declares
//! `<sce:action>`.
//!
//! What the generated components do when they run is held by
//! `backends/c/tests/integration/test_a_test_component_runs_through_its_doors.c`,
//! which compiles them from the same fixtures and runs them through
//! `sce_test_case_run_t`.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, GenerateError, Located};
use sce_build::generator::Language;

/// The directory of the components the runtime's end-to-end test runs.
fn runtime_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile/runtime")
}

/// The directory of the templates over imported records.
fn imports_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile/imports")
}

/// The directory of the test profile's own fixtures.
fn profile_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile")
}

/// Every component of the runtime's end-to-end test that C11 generates, each
/// with whether it sends on a port and whether it creates a PTC.
const COMPONENTS: [(&str, bool, bool); 5] = [
    ("asker", true, false),
    ("coordinator", true, true),
    ("answerer", true, false),
    ("ptc_keeper", false, true),
    ("idler", false, false),
];

fn generate(path: &Path) -> Result<Vec<(String, String)>, Located<ForgeError>> {
    sce_build::compile_scxml_lang_typed(
        path.to_str().expect("a UTF-8 path"),
        &sce_build::find_template_dir_for(Language::C11),
        Language::C11,
    )
    .map(|output| output.files)
}

/// The C11 files of the document at `path`, which generates.
fn files_at(path: &Path) -> Vec<(String, String)> {
    generate(path).unwrap_or_else(|e| panic!("{} generates on C11: {e:?}", path.display()))
}

/// The file `file` of the component `name`.
fn file(name: &str, file: &str) -> String {
    files_at(&runtime_dir().join(format!("{name}.scxml")))
        .into_iter()
        .find(|(written, _)| written == file)
        .map(|(_, code)| code)
        .unwrap_or_else(|| panic!("{name} writes {file}"))
}

/// The whole C11 text of the document at `path`, which generates.
fn text_at(path: &Path) -> String {
    files_at(path)
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The whole C11 text of the component `name`.
fn text(name: &str) -> String {
    text_at(&runtime_dir().join(format!("{name}.scxml")))
}

/// The rows the engine reads in `code`, a machine's C11 text: what enables
/// each transition is named there by the events' enumerators.
fn tables(code: &str) -> &str {
    let start = at(
        code,
        "docs/adr/0224: the document, as the one engine reads it",
    );
    let end = start
        + at(
            &code[start..],
            "static const sce_document_tables_t k_engine_tables",
        );
    &code[start..end]
}

/// Where `needle` first stands in `haystack`, which holds it.
fn at(haystack: &str, needle: &str) -> usize {
    haystack
        .find(needle)
        .unwrap_or_else(|| panic!("the generated code holds `{needle}`:\n{haystack}"))
}

/// The include of the generated header of the document `snake`.
fn included(snake: &str) -> String {
    format!("\n#include \"{snake}.h\"\n")
}

/// The detail of a `generate/unsupported-feature` refusal.
fn unsupported(name: &str, err: Located<ForgeError>) -> String {
    assert!(
        matches!(
            err.error.to_diagnostics()[0].code,
            DiagnosticCode::GenerateUnsupportedFeature
        ),
        "{name} on C11: {err:?}"
    );
    match err.error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::UnsupportedFeature { detail, .. } => detail,
            other => panic!("{name} on C11: {other:?}"),
        },
        other => panic!("{name} on C11: {other:?}"),
    }
}

/// The detail of the refusal by name of the document at `path`.
fn refused(path: &Path, name: &str) -> String {
    let Err(err) = generate(path) else {
        panic!("{} generated on C11", path.display());
    };
    unsupported(name, err)
}

/// §12.3: each component is its machine's header and source, and beside the
/// machine the component the runtime drives: a struct whose first member is
/// what the run drives, made from storage the factory owns. Its machine keeps
/// the runtime context by value; the component gives the construction the
/// doors it registered, sets the context on the machine the construction has
/// cleared, and only then enters the initial configuration, so the first
/// `<onentry>` already reaches the run. A component registers only the doors
/// its machine goes through.
#[test]
fn each_component_is_its_machine_and_the_component_the_runtime_drives() {
    for (name, sends, creates) in COMPONENTS {
        let names: Vec<String> = files_at(&runtime_dir().join(format!("{name}.scxml")))
            .into_iter()
            .map(|(written, _)| written)
            .collect();
        let (machine, saved) = names.split_at(2);
        assert_eq!(machine, [format!("{name}_sm.h"), format!("{name}_sm.c")]);
        // docs/adr/0110, D2: what follows the machine is its saved unit, for a
        // component that is saved or reads a module parameter, and nothing else.
        assert!(
            saved
                .iter()
                .all(|written| *written == format!("{name}_saved.h")
                    || *written == format!("{name}_saved.c")),
            "{name} writes its machine and its saved unit alone: {names:?}"
        );
        let header = file(name, &format!("{name}_sm.h"));
        for needle in [
            "\n#include \"sce/test/test_case_run.h\"\n".to_string(),
            "\n    sce_test_component_context_t test_context;\n".to_string(),
            format!("\ntypedef struct {name}_component {{\n"),
            "\n    sce_test_component_machine_t base;\n".to_string(),
            format!("\n    {name}_t machine;\n"),
            "\n    bool held;\n".to_string(),
            format!("\n}} {name}_component_t;\n"),
            format!(
                "\nsce_test_component_machine_t *{name}_component_make({name}_component_t \
                 *component);\n"
            ),
        ] {
            assert!(
                header.contains(&needle),
                "{name}'s header holds `{needle}`:\n{header}"
            );
        }
        let source = file(name, &format!("{name}_sm.c"));
        for needle in [
            format!(
                "SCE_SM_FN static void {name}_component_start(sce_test_component_machine_t *self,"
            ),
            format!("    {name}_t *sm = &(({name}_component_t *)(void *)self)->machine;\n"),
            "    sm->test_context = *context;\n".to_string(),
            format!("    {name}_init_enter(sm);\n"),
            format!(
                "    snapshot.event = {}_EVENT_SCE_TEST_SNAPSHOT;\n",
                name.to_uppercase()
            ),
            format!("    {name}_raise_external(sm, &snapshot);\n    {name}_step(sm);\n"),
            format!(
                "    return {name}_is_in_final_state(&((const {name}_component_t *)(const void \
                 *)self)->machine);\n"
            ),
            format!("    {name}_destroy(&component->machine);\n    component->held = false;\n"),
            format!("    .start = {name}_component_start,\n"),
            format!("    .release = {name}_component_release,\n"),
            format!(
                "SCE_SM_FN sce_test_component_machine_t *{name}_component_make({name}_component_t \
                 *component) {{\n    if (component == NULL || component->held) {{\n        \
                 return NULL;\n    }}\n"
            ),
        ] {
            assert!(
                source.contains(&needle),
                "{name}'s source holds `{needle}`:\n{source}"
            );
        }
        let start = &source[at(&source, &format!("{name}_component_start("))..];
        let constructed = at(
            start,
            &format!("{name}_init_construct(sm, false, sce_test_context_name(context)"),
        );
        let set = at(start, "sm->test_context = *context;");
        let entered = at(start, &format!("{name}_init_enter(sm);"));
        assert!(
            constructed < set && set < entered,
            "{name}: the context is set after the construction clears the machine and before \
             its initial configuration is entered"
        );
        let serves = format!(
            "    (void)sce_host_registry_register(&processors, \"http://sce.dev/ext/test-port\", \
             {name}_component_send, sm);\n"
        );
        let runs = format!(
            "    (void)sce_host_invoker_register(&invokers, \
             \"http://sce.dev/ext/test-component\", {name}_component_invoke, sm);\n"
        );
        assert_eq!(source.contains(&serves), sends, "{name}: {serves}");
        assert_eq!(source.contains(&runs), creates, "{name}: {runs}");
        if sends {
            assert!(
                at(start, &serves) < constructed,
                "{name}: the test-port processor is given to the construction"
            );
            // The request lends one `sce_test_message_value_t`, the value with
            // the record type the test log names and writes it by.
            assert!(source.contains(
                "    sce_test_context_send(&sm->test_context, request->target, \
                 request->event_name,\n                          \
                 sce_test_message_value_carried(request->value));\n"
            ));
        }
        if creates {
            assert!(
                at(start, &runs) < constructed,
                "{name}: the test-component invoker is given to the construction"
            );
            for needle in [
                "        sce_test_context_create(&sm->test_context, event->invoke_id);\n",
                "        sce_test_context_kill(&sm->test_context, event->invoke_id);\n",
            ] {
                assert!(source.contains(needle), "{name} holds `{needle}`");
            }
        }
    }
}

/// The construction of a machine and the entry into its initial configuration
/// are one call for a host (`_init`) and two for the component, which sets the
/// context between them; both halves are the ones `_init` runs, so a machine
/// started by its host enters as it did.
#[test]
fn the_entry_into_the_initial_configuration_is_its_own_half_of_init() {
    let source = file("idler", "idler_sm.c");
    let half = &source[at(
        &source,
        "SCE_SM_FN static void idler_init_enter(idler_t *sm) {\n",
    )..];
    let entered = at(half, "    sce_engine_start(&k_loop, sm);\n");
    let init = at(half, "_init_impl(idler_t *sm");
    assert!(
        entered < init,
        "the entry half is defined before the `_init` that calls it:\n{half}"
    );
    assert!(
        half[init..].contains("    idler_init_enter(sm);\n"),
        "{half}"
    );
}

/// docs/adr/0045: a component's session is named by the component, `mtc` or
/// the PTC's id, as on every other backend: the construction is given the
/// context's name as the id a host gives a root, and a name it refuses ends
/// the run in error, with the reason, before the context is set or the initial
/// configuration entered. The header declares the entry a host gives a root's
/// id through, which the same construction serves. What the names are when the
/// suite runs is held by
/// `backends/c/tests/integration/test_a_test_suite_runs_through_its_runner.c`.
#[test]
fn a_component_names_its_session_after_itself() {
    for (name, _, _) in COMPONENTS {
        let source = file(name, &format!("{name}_sm.c"));
        let start = &source[at(&source, &format!("{name}_component_start("))..];
        let constructed = at(
            start,
            &format!("{name}_init_construct(sm, false, sce_test_context_name(context)"),
        );
        let refused = at(
            start,
            "        sce_test_context_error(context, sce_start_refusal_text(refused));\n        \
             return;\n",
        );
        let set = at(start, "sm->test_context = *context;");
        let entered = at(start, &format!("{name}_init_enter(sm);"));
        assert!(
            constructed < refused && refused < set && set < entered,
            "{name}: a refused name ends the start before the context is set:\n{start}"
        );
        assert!(
            !start[..set].contains(&format!("(void){name}_init_construct(")),
            "{name}: the construction's refusal is read, not dropped"
        );
        let header = file(name, &format!("{name}_sm.h"));
        assert!(
            header.contains(&format!(
                "sce_start_refusal_t {name}_init_with_session_id({name}_t *sm,\n"
            )),
            "{name}'s header declares the start under a given id:\n{header}"
        );
        assert!(
            header.contains("\n#include \"sce/session_id.h\"\n"),
            "{name}'s header includes what the start answers"
        );
    }
}

/// P2, P3, §12.3: every branch is a transition on the snapshot event, tried in
/// its document place, its guard the match of its kind: a receive with a
/// template asks whether the snapshot's head is a value of its template's
/// record under its record's event, by the name every template of the record
/// gives its type, and whether the template's `matches` holds of it, through
/// a function of the machine's own that binds the template's arguments; the
/// machine includes the template unit's header. A receive any, a timeout and a
/// done read the snapshot alone. A done branch is not taken on the event it
/// names.
#[test]
fn each_branch_is_a_transition_on_the_snapshot_event_guarded_by_its_match() {
    let asker = text("asker");
    let receive = at(
        &asker,
        "if (sce_test_receives(&sm->test_context, \"sut\", \"job.reply\", reply_ok_value_type(), \
         sizeof(reply_ok_value_t), asker_test_matches_1, sm)) {",
    );
    let timeout = at(
        &asker,
        "if (sce_test_context_timed_out(&sm->test_context, \"reply\")) {",
    );
    assert!(
        receive < timeout,
        "the branches are tried in document order"
    );
    assert!(
        tables(&asker).contains("ASKER_EVENT_SCE_TEST_SNAPSHOT"),
        "the branches are taken on the snapshot event:\n{asker}"
    );
    let matcher = at(
        &asker,
        "SCE_SM_FN static bool asker_test_matches_1(const void *value, const void *closure) {\n    \
         const asker_t *sm = (const asker_t *)closure;\n    (void)sm;\n    \
         return reply_ok_matches((const reply_ok_value_t *)value);\n}",
    );
    assert!(
        matcher < receive,
        "the function the guard names is defined before the guard"
    );
    for unit in ["reply_ok", "request_of"] {
        assert!(
            asker.contains(&included(unit)),
            "the asker includes the header of {unit}, which its text names"
        );
    }

    let coordinator = text("coordinator");
    assert!(coordinator.contains("sce_test_context_done(&sm->test_context, \"answerer\")"));
    assert!(
        !tables(&coordinator).contains("COORDINATOR_EVENT_DONE_INVOKE_ANSWERER"),
        "a done branch is read from the snapshot, not from a completion"
    );
    assert!(coordinator.contains(
        "sce_test_receives(&sm->test_context, \"peer\", \"job.request\", \
         any_request_value_type(), sizeof(any_request_value_t), coordinator_test_matches_1, sm)"
    ));
    for unit in ["any_request", "reply_of"] {
        assert!(coordinator.contains(&included(unit)), "{unit}");
    }

    let idler = text("idler");
    assert!(idler.contains("if (sce_test_context_snapshot_present(&sm->test_context, \"peer\")) {"));
    assert!(
        !idler.contains("_test_matches_"),
        "a component that matches with no template defines no matcher:\n{idler}"
    );
}

/// A component whose one branch is guarded by `cond`, of the variables
/// `armed` and `count`.
fn guarded(dir: &Path, cond: &str) -> PathBuf {
    let runtime = runtime_dir();
    let component = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-component" name="guarded"
       datamodel="sce-static" initial="waiting">
  <sce:import kind="test-port-type" src="{runtime}/exchange_port.scxml" as="ExchangePort"/>
  <sce:test-port id="sut" type="ExchangePort"/>
  <datamodel>
    <data id="armed" sce:type="bool" expr="true"/>
    <data id="count" sce:type="uint8" expr="1"/>
  </datamodel>
  <state id="waiting">
    <transition sce:receive="sut" cond="{cond}" target="done"/>
  </state>
  <final id="done"/>
</scxml>
"#,
        runtime = runtime.display()
    );
    let path = dir.join("guarded.scxml");
    std::fs::write(&path, component).expect("the component is written");
    path
}

/// A branch's guard is its `cond` and then its match, so a `cond` that is
/// false never asks the snapshot (P2: the guard is evaluated before the
/// matching), and a branch whose guard is its match alone is still guarded.
/// A `cond` that can fail is the head of its `if` on C, its verdict the `if`
/// the match is the `if` of: the snapshot is asked only of a `cond` that held.
#[test]
fn a_branch_with_a_cond_is_guarded_by_the_cond_and_then_its_match() {
    let dir = tempfile::tempdir().expect("a directory");
    let code = text_at(&guarded(dir.path(), "armed"));
    assert!(
        code.contains(") && (sce_test_context_snapshot_present(&sm->test_context, \"sut\"))) {"),
        "the match follows the cond:\n{code}"
    );
    assert!(
        text("idler")
            .contains("if (sce_test_context_snapshot_present(&sm->test_context, \"peer\")) {"),
        "a branch with no cond is guarded by its match"
    );

    let dir = tempfile::tempdir().expect("a directory");
    let code = text_at(&guarded(dir.path(), "count + 1 &gt; 1"));
    let head = at(&code, "bool sce_cond_1_ = false; ");
    let guard = at(
        &code,
        " if (sce_cond_1_) if (sce_test_context_snapshot_present(&sm->test_context, \"sut\")) {",
    );
    assert!(
        head < guard,
        "a cond that can fail is asked first, and the match only where it held:\n{code}"
    );
    assert!(
        !code.contains(") && (sce_test_context_snapshot_present("),
        "the head of an `if` is no expression to join:\n{code}"
    );
}

/// P4 step 1, §4.4, §12.3: taking a branch is the machine's `take_transition`,
/// which it hands the engine as its take hook, which the engine runs for each
/// selected transition before it exits any state (held by
/// `a_microstep_takes_every_transition_before_its_first_exit`,
/// backends/c/tests/unit/engine_test.c), and never in the content: it removes what the
/// branch matched and tells the runtime it took a branch. A receive branch
/// whose content reads the message removes it into a message of its own, takes
/// it as its template's record by the record's name, and copies each field
/// into the member of the payload channel its record's event is held in, which
/// the content, after the exits, reads as `_event.data` with no check of a
/// delivery's payload. A removal the run refused ends the take. A branch whose
/// document writes no content is taken all the same, and has no content.
#[test]
fn taking_a_branch_runs_before_the_exits_and_its_content_after() {
    let asker = text("asker");
    let take = at(&asker, "static void take_transition(");
    let content_fn = at(&asker, "static void execute_transition_actions(");
    let hook = at(
        &asker,
        "SCE_SM_FN static void engine_take_transition(void *machine, sce_transition_id_t \
         transition) {",
    );
    let handed = at(&asker, "    engine_take_transition,\n");
    assert!(
        take < hook && hook < handed,
        "the machine hands the engine its take as the hook the engine runs before any exit"
    );
    let read = at(
        &asker,
        "sce_test_message_t sce_test_message_; if (!sce_test_context_receive(&sm->test_context, \
         \"sut\", &sce_test_message_)) { return; }",
    );
    let checked = at(
        &asker,
        "const reply_ok_value_t *sce_test_received_ = (const reply_ok_value_t \
         *)sce_test_message_value_as(&sce_test_message_, reply_ok_value_type(), \
         sizeof(reply_ok_value_t)); if (sce_test_received_ == NULL) { return; }",
    );
    let bound = at(
        &asker,
        " sm->pending_payload.as.job_reply.job = sce_test_received_->job; \
         sm->pending_payload.as.job_reply.code = sce_test_received_->code;",
    );
    let timeout = at(
        &asker,
        "sce_test_context_timeout(&sm->test_context, \"reply\");",
    );
    let content = at(
        &asker,
        "sce_test_context_stop_timer(&sm->test_context, \"reply\");",
    );
    assert!(take < read && read < checked && checked < bound && bound < content_fn);
    assert!(take < timeout && timeout < content_fn);
    assert!(content_fn < content);
    assert!(
        !asker.contains("ASKER_PAYLOAD_SCE_TEST_SNAPSHOT"),
        "the content reads the message the take held, not the snapshot's event"
    );
    let failed = at(
        &asker,
        "sce_test_context_setverdict(&sm->test_context, SCE_TEST_VERDICT_FAIL, ",
    );
    assert!(content_fn < failed);

    assert!(text("coordinator")
        .contains("sce_test_context_done_taken(&sm->test_context, \"answerer\");"));
    // A receive any branch with no content still takes its message, and a
    // timeout branch with none still takes its timer.
    assert!(text("idler")
        .contains("if (!sce_test_context_receive(&sm->test_context, \"peer\", NULL)) { return; }"));
    assert!(
        text("ptc_keeper").contains("sce_test_context_timeout(&sm->test_context, \"patience\");")
    );
}

/// §11.5, §12.3: the statements are calls on the runtime context, a duration
/// in whole microseconds and a timer's own where the statement writes none;
/// a send names its record's event and lends its specific template's value to
/// the test-port processor, under the name of its record's type and with the
/// record type the test log names and writes it by (§12.5); a PTC is
/// started through the host invoker.
#[test]
fn the_statements_the_send_and_the_ptc_go_through_the_runtime() {
    let asker = text("asker");
    for needle in [
        "sce_test_context_start_timer(&sm->test_context, \"reply\", INT64_C(1000000));",
        "sce_test_context_stop_timer(&sm->test_context, \"reply\");",
        "sce_test_context_setverdict(&sm->test_context, SCE_TEST_VERDICT_PASS, \"\");",
        "no matching reply in time",
        "_host_req.processor_type = \"http://sce.dev/ext/test-port\";",
        "_host_req.event_name = \"job.request\";",
        "_host_req.target = \"sut\";",
        "const request_of_value_t sce_test_sent_ = request_of_value(sm->policy.v_job); \
         const sce_test_message_value_t sce_test_sent_message_ = sce_test_message_value(\
         sce_host_value_of(request_of_value_type(), &sce_test_sent_, sizeof(sce_test_sent_)), \
         request_of_record_type()); \
         _host_req.value = sce_test_message_value_lent(&sce_test_sent_message_);",
    ] {
        assert!(asker.contains(needle), "asker holds `{needle}`:\n{asker}");
    }
    assert!(
        !asker.contains("_host_req.value = sce_host_value_none();"),
        "a test-port send carries its value:\n{asker}"
    );
    let coordinator = text("coordinator");
    assert!(
        coordinator.contains("reply_of_value(sm->policy.v_requested, sm->policy.v_ok);"),
        "coordinator sends the reply its variables name:\n{coordinator}"
    );
    // A branch that receives and sends holds the send's value in a block
    // nested in the block that holds the message it took: the two locals
    // carry two names, so neither shadows the other (`-Wshadow`).
    let received = at(&coordinator, "if (sce_test_received_ == NULL) { return; }");
    let sent = at(&coordinator, "const reply_of_value_t sce_test_sent_ = ");
    assert!(
        received < sent,
        "coordinator receives, then sends:\n{coordinator}"
    );
    assert!(text("ptc_keeper").contains(
        "sce_test_context_start_timer(&sm->test_context, \"patience\", INT64_C(10000));"
    ));
    assert!(text("idler").contains(
        "sce_test_context_setverdict(&sm->test_context, SCE_TEST_VERDICT_INCONCLUSIVE, \"\");"
    ));
}

/// P8, §12.3: a test component's `<log>` is recorded in the test log through
/// its runtime context, its label, a colon and its value as the engine's log
/// writes it, into a buffer one byte longer than a line of the log holds, so
/// a line the log cannot hold is refused by the run rather than cut here; and
/// never in the engine's log. A `<log>` that writes only a label is recorded
/// too.
#[test]
fn a_log_is_recorded_in_the_test_log() {
    let asker = text("asker");
    assert!(
        asker.contains(
            "{ char sce_log_[SCE_TEST_MAX_LOG_DETAIL + 1u]; (void)snprintf(sce_log_, \
             sizeof(sce_log_), \"%s: %llu\", \"answered\", (unsigned long \
             long)((*sm->event_data.as.job_reply).job)); \
             sce_test_context_log(&sm->test_context, sce_log_); }"
        ),
        "the asker logs the job of the message the branch took through the context:\n{asker}"
    );
    assert!(
        !asker.contains("_sce_log_write(SCE_LOG_INFO, \"answered\""),
        "a test component's log is not the engine's"
    );
    assert!(text("answerer").contains("sce_test_context_log(&sm->test_context, \"asked\");"));
}

/// The unit of a template takes every parameter by value, a text as the
/// buffer of its bound: a number is handed over as the machine holds it, and
/// a text as the machine's buffer itself, not the text it holds.
#[test]
fn a_template_argument_is_handed_over_as_the_unit_takes_it() {
    let dir = tempfile::tempdir().expect("a directory");
    let profile = profile_dir();
    let component = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-component" name="reporter"
       datamodel="sce-static" initial="reporting">
  <sce:import kind="test-port-type" src="{profile}/job_port.scxml" as="JobPort"/>
  <sce:import kind="test-template" src="{profile}/job_report_of.scxml" as="JobReportOf"/>
  <sce:test-port id="sut" type="JobPort"/>
  <datamodel>
    <data id="elapsed" sce:type="uint32" expr="3"/>
    <data id="note" sce:type="string[32]" expr="'late'"/>
    <data id="code" sce:type="uint8" expr="9"/>
  </datamodel>
  <state id="reporting">
    <onentry>
      <send type="http://sce.dev/ext/test-port" target="sut"
            sce:test-template="JobReportOf" sce:template-args="elapsed note code"/>
    </onentry>
    <transition target="done"/>
  </state>
  <final id="done"/>
</scxml>
"#,
        profile = profile.display()
    );
    let path = dir.path().join("reporter.scxml");
    std::fs::write(&path, component).expect("the component is written");
    let code = text_at(&path);
    assert!(
        code.contains(
            "job_report_of_value(sm->policy.v_elapsed, sm->policy.v_note, sm->policy.v_code);"
        ),
        "{code}"
    );
    assert!(code.contains(&included("job_report_of")), "{code}");
}

/// Writes each `(file, text)` into `dir`.
fn write_all(dir: &Path, documents: &[(&str, String)]) {
    for (file, text) in documents {
        std::fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{file} is written: {e}"));
    }
}

/// A port type that receives the event schema `schema_file` declares,
/// imported as `alias`.
fn port_of(alias: &str, schema_file: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-port-type" name="watched_port">
  <sce:import kind="event-schema" src="{schema_file}" as="{alias}"/>
  <sce:message type="{alias}" direction="in"/>
</scxml>
"#
    )
}

/// What a component that waits on its port `sut` for a message reads it by:
/// the record's schema as `(alias, file)` among the imported records, the
/// template that matches it, the variables it declares, the variables bound to
/// the template's parameters and the content of its receive branch.
struct Watching<'a> {
    schema: (&'a str, &'a str),
    template: &'a str,
    data: &'a str,
    args: &'a str,
    content: &'a str,
}

/// The component `name` that waits on its port `sut` for the message
/// `watching` says, importing the enum of the imported records' colors when
/// `colors`.
fn watcher(name: &str, watching: &Watching<'_>, colors: bool) -> String {
    let imports = imports_dir();
    let (alias, schema_file) = watching.schema;
    let template = watching.template;
    let data = watching.data;
    let content = watching.content;
    let bound = if watching.args.is_empty() {
        String::new()
    } else {
        format!(" sce:template-args=\"{}\"", watching.args)
    };
    let color = if colors {
        format!(
            "\n  <sce:import kind=\"enum\" src=\"{}/paint_color.scxml\" as=\"Color\"/>",
            imports.display()
        )
    } else {
        String::new()
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-component" name="{name}"
       datamodel="sce-static" initial="watching">
  <sce:import kind="test-port-type" src="watched_port.scxml" as="WatchedPort"/>
  <sce:import kind="test-template" src="{template}" as="Watched"/>
  <sce:import kind="event-schema" src="{imports}/{schema_file}" as="{alias}"/>{color}
  <sce:test-port id="sut" type="WatchedPort"/>
  <datamodel>
{data}
  </datamodel>
  <state id="watching">
    <transition sce:receive="sut" sce:test-template="Watched"{bound} target="done">
      {content}
    </transition>
  </state>
  <final id="done"/>
</scxml>
"#,
        imports = imports.display()
    )
}

/// The record's unit holds a text in the buffer of its bound and the machine's
/// payload channel as a pointer, so a receive branch whose content reads a
/// message of a record with a text field copies the text into the buffer the
/// machine keeps for that field, which the build holds the bound to, and
/// points the channel's field at it; a number is assigned.
#[test]
fn a_message_with_a_text_field_its_content_reads_is_copied_on_c11() {
    let dir = tempfile::tempdir().expect("a directory");
    let imports = imports_dir();
    let schema = format!("{}/card_payment.scxml", imports.display());
    write_all(
        dir.path(),
        &[
            ("watched_port.scxml", port_of("Card", &schema)),
            (
                "card_watcher.scxml",
                watcher(
                    "card_watcher",
                    &Watching {
                        schema: ("Card", "card_payment.scxml"),
                        template: &format!("{}/card_within.scxml", imports.display()),
                        data: "    <data id=\"most\" sce:type=\"uint32\" expr=\"5\"/>\n    \
                               <data id=\"paid\" sce:type=\"uint32\" expr=\"0\"/>",
                        args: "most",
                        content: "<assign location=\"paid\" expr=\"_event.data.amount\"/>",
                    },
                    false,
                ),
            ),
        ],
    );
    let code = text_at(&dir.path().join("card_watcher.scxml"));
    for needle in [
        "sce_test_receives(&sm->test_context, \"sut\", \"payment.card\", \
         card_within_value_type(), sizeof(card_within_value_t), card_watcher_test_matches_1, sm)",
        "return card_within_matches((const card_within_value_t *)value, sm->policy.v_most);",
        "SCE_STATIC_ASSERT(sizeof(sce_test_received_->last4.data) <= \
         sizeof(sm->lifted_payment_card_last4), ",
        "memcpy(sm->lifted_payment_card_last4, sce_test_received_->last4.data, \
         sizeof(sce_test_received_->last4.data)); \
         sm->pending_payload.as.payment_card.last4 = sm->lifted_payment_card_last4;",
        "sm->pending_payload.as.payment_card.amount = sce_test_received_->amount;",
    ] {
        assert!(
            code.contains(needle),
            "card_watcher holds `{needle}`:\n{code}"
        );
    }
}

/// The machine holds a value of an enum in the type the enum's unit declares,
/// so a message the content reads that holds an enum field is assigned to the
/// channel's field as it is, as a variable of an enum bound to a parameter is
/// handed to the template as it is.
#[test]
fn a_message_with_an_enum_field_its_content_reads_is_copied_on_c11() {
    let dir = tempfile::tempdir().expect("a directory");
    let imports = imports_dir();
    let schema = format!("{}/order_line.scxml", imports.display());
    write_all(
        dir.path(),
        &[
            ("watched_port.scxml", port_of("OrderLine", &schema)),
            (
                "color_reader.scxml",
                watcher(
                    "color_reader",
                    &Watching {
                        schema: ("OrderLine", "order_line.scxml"),
                        template: &format!("{}/order_line_exact.scxml", imports.display()),
                        data: "    <data id=\"seen\" sce:type=\"enum:Color\" expr=\"Color.red\"/>",
                        args: "",
                        content: "<assign location=\"seen\" expr=\"_event.data.color\"/>",
                    },
                    true,
                ),
            ),
        ],
    );
    let code = text_at(&dir.path().join("color_reader.scxml"));
    for needle in [
        "return order_line_exact_matches((const order_line_exact_value_t *)value);",
        "sm->pending_payload.as.order_line.color = sce_test_received_->color;",
        "sm->pending_payload.as.order_line.quantity = sce_test_received_->quantity;",
        "memcpy(sm->lifted_order_line_sku, sce_test_received_->sku.data, \
         sizeof(sce_test_received_->sku.data));",
    ] {
        assert!(
            code.contains(needle),
            "color_reader holds `{needle}`:\n{code}"
        );
    }
}

/// The unit of an event schema holds a byte string of one entry in the buffer
/// of its bound beside its length, and the machine's channel in an array of
/// the same capacity beside its `_len`, so a receive branch whose content reads
/// a message of a record with one copies its bytes and its length, the build
/// holding the two capacities alike.
#[test]
fn a_message_with_a_byte_string_its_content_reads_is_copied_on_c11() {
    let dir = tempfile::tempdir().expect("a directory");
    let imports = imports_dir();
    let schema = format!("{}/voucher_payment.scxml", imports.display());
    let template = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-template" name="any_voucher"
       sce:type="record:Voucher">
  <sce:import kind="event-schema" src="{schema}" as="Voucher"/>
  <sce:record-match>
    <sce:any-value field="voucher_code"/>
  </sce:record-match>
</scxml>
"#
    );
    write_all(
        dir.path(),
        &[
            ("watched_port.scxml", port_of("Voucher", &schema)),
            ("any_voucher.scxml", template),
            (
                "voucher_reader.scxml",
                watcher(
                    "voucher_reader",
                    &Watching {
                        schema: ("Voucher", "voucher_payment.scxml"),
                        template: "any_voucher.scxml",
                        data: "    <data id=\"code\" sce:type=\"bytes[4]\" expr=\"''\"/>",
                        args: "",
                        content: "<assign location=\"code\" expr=\"_event.data.voucher_code\"/>",
                    },
                    false,
                ),
            ),
        ],
    );
    let code = text_at(&dir.path().join("voucher_reader.scxml"));
    for needle in [
        "SCE_STATIC_ASSERT(sizeof(sce_test_received_->voucher_code.data) <= sizeof(",
        ".voucher_code, sce_test_received_->voucher_code.data, \
         sce_test_received_->voucher_code.len);",
        ".voucher_code_len = sce_test_received_->voucher_code.len;",
    ] {
        assert!(
            code.contains(needle),
            "voucher_reader holds `{needle}`:\n{code}"
        );
    }
}

/// §11.5, §11.8, §12.3: a module parameter is declared with its type and no
/// value of the document's, and the construction starts it at its type's
/// zero, which nothing reads; the component reads the run's value into it, as
/// a saved value of its type is read back, after the construction has cleared
/// the machine and the context is set and before the initial configuration is
/// entered, and does not enter it when the read is refused. Every value is
/// read before any is written. The twin of the Go and Rust tests of the same
/// name.
#[test]
fn a_module_parameter_is_read_from_the_run_before_the_machine_starts() {
    assert!(sce_build::forge::codegen_matrix::TEST_SUITE_BACKENDS.contains(&Language::C11));
    let source = file("param_asker", "param_asker_sm.c");
    for needle in [
        // docs/adr/0110, D2: the readers of a saved value are the saved unit's,
        // whose header the component includes.
        "\n#include \"param_asker_saved.h\"\n",
        "\n    sm->policy.v_job = 0;\n",
        "SCE_SM_FN static bool param_asker_component_accept_module_parameters(void *user_data,",
        "\n    param_asker_t *sm = (param_asker_t *)user_data;\n",
        "\n    sce_jv_t raw1;\n    uint32_t read1;\n",
        "\n    if (!sce_test_module_parameters_of(given, \"job\", &raw1, err) ||\n        \
         !sce_saved_read_uint32(raw1, \"job\", &read1, err)) {\n        return false;\n    }\n",
        "\n    sm->policy.v_job = read1;\n    return true;\n}",
    ] {
        assert!(
            source.contains(needle),
            "param_asker holds `{needle}`:\n{source}"
        );
    }
    let accept = &source[at(
        &source,
        "_component_accept_module_parameters(void *user_data,",
    )..];
    let read_back = at(accept, "sce_saved_read_uint32(raw1, \"job\", &read1, err)");
    let written = at(accept, "sm->policy.v_job = read1;");
    assert!(
        read_back < written,
        "the value is read before it is written"
    );
    let start = &source[at(&source, "param_asker_component_start(")..];
    let constructed = at(
        start,
        "param_asker_init_construct(sm, false, sce_test_context_name(context)",
    );
    let set = at(start, "sm->test_context = *context;");
    let read = at(
        start,
        "if (!sce_test_context_read_module_parameters(&sm->test_context, \
         param_asker_component_accept_module_parameters,",
    );
    let entered = at(start, "param_asker_init_enter(sm);");
    assert!(
        constructed < set && set < read && read < entered,
        "the parameters are read once the context is set and before the entry"
    );
    assert!(
        start[read..entered].contains("return;"),
        "a refused read leaves the initial configuration unentered"
    );
    // The variable that is no module parameter starts at its `expr`.
    assert!(
        source.contains("\n    sm->policy.v_answered = "),
        "{source}"
    );
    let asker = file("asker", "asker_sm.c");
    assert!(
        !asker.contains("_component_accept_module_parameters"),
        "a component with no module parameter reads none"
    );
}

/// §11.8: a byte string module parameter is read back held to its bound, as a
/// restored byte string is, and a text by the reader of its bounded buffer;
/// each starts at the empty value of the buffer of its bound, its bytes zeroed
/// where it stands and never assigned a value of the bound built beside it
/// (docs/adr/0175, D11).
#[test]
fn a_bounded_module_parameter_is_read_back_held_to_its_bound() {
    let dir = tempfile::tempdir().expect("a directory");
    let component = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-component" name="keyed"
       datamodel="sce-static" initial="checking">
  <sce:test-timer id="pause" duration="1ms"/>
  <datamodel>
    <data id="key" sce:type="bytes[2]" sce:module-parameter="true"/>
    <data id="label" sce:type="string[8]" sce:module-parameter="true"/>
  </datamodel>
  <state id="checking">
    <onentry>
      <sce:start-timer timer="pause"/>
    </onentry>
    <transition sce:timeout="pause" target="done">
      <sce:setverdict value="pass"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>
"#;
    let path = dir.path().join("keyed.scxml");
    std::fs::write(&path, component).expect("the component is written");
    let code = text_at(&path);
    for needle in [
        "\n    { memset(&(sm->policy.v_key), 0, sizeof(sm->policy.v_key)); }\n",
        "\n    { memset(&(sm->policy.v_label), 0, sizeof(sm->policy.v_label)); }\n",
        "\n    sce_static_bytes_2_t read1;\n",
        "\n    sce_static_string_8_t read2;\n",
        "!sce_saved_read_bytes(raw1, \"key\", (read1).data, 2u, &(read1).len, err)",
        "!sce_saved_read_string_bounded(raw2, \"label\", (read2).data, 8u, err)",
        "\n    sm->policy.v_key = read1;\n    sm->policy.v_label = read2;\n",
    ] {
        assert!(code.contains(needle), "keyed holds `{needle}`:\n{code}");
    }
}

/// §11.8: a module parameter of an enum is read through the enum's saved
/// form, the `_saved_read` its machine type declares beside it whether or not
/// a saved state of the machine can be written. Zero may name no variant of
/// the enum, so the variable starts at the variant its document declares
/// first, which nothing reads before the run's value replaces it.
#[test]
fn an_enum_module_parameter_is_read_through_the_enums_saved_form() {
    let dir = tempfile::tempdir().expect("a directory");
    let component = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-component" name="color_picker"
       datamodel="sce-static" initial="picking">
  <sce:import kind="enum" src="{imports}/paint_color.scxml" as="Color"/>
  <sce:test-timer id="pause" duration="1ms"/>
  <datamodel>
    <data id="tint" sce:type="enum:Color" sce:module-parameter="true"/>
  </datamodel>
  <state id="picking">
    <onentry>
      <sce:start-timer timer="pause"/>
    </onentry>
    <transition sce:timeout="pause" target="done">
      <sce:setverdict value="pass"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>
"#,
        imports = imports_dir().display()
    );
    let path = dir.path().join("color_picker.scxml");
    std::fs::write(&path, component).expect("the component is written");
    let code = text_at(&path);
    for needle in [
        "static inline bool paint_color_enum_t_saved_read(sce_jv_t v, const char *what, \
         paint_color_enum_t *out, sce_saved_error_t *err) {",
        "\n    sm->policy.v_tint = PAINT_COLOR_RED;\n",
        "\n    paint_color_enum_t read1;\n",
        "!paint_color_enum_t_saved_read(raw1, \"tint\", &read1, err)",
        "\n    sm->policy.v_tint = read1;\n",
    ] {
        assert!(
            code.contains(needle),
            "color_picker holds `{needle}`:\n{code}"
        );
    }
}

/// docs/SCE_TEST_PROFILE.md §12.3: the component the runtime drives starts
/// its machine itself, and a C11 machine that declares `<sce:action>` is
/// initialized with the table of acts its host gives, which the component is
/// given by nothing, so C11 refuses such a component by name.
#[test]
fn a_component_that_declares_a_host_action_is_refused_on_c11() {
    let dir = tempfile::tempdir().expect("a directory");
    let component = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-component" name="beeper"
       datamodel="sce-static" initial="beeping">
  <sce:test-timer id="pause" duration="1ms"/>
  <datamodel>
    <data id="beeps" sce:type="uint32" expr="1"/>
  </datamodel>
  <state id="beeping">
    <onentry>
      <sce:action name="showBeeps" effect="notice">
        <sce:arg name="count" expr="beeps"/>
      </sce:action>
      <sce:start-timer timer="pause"/>
    </onentry>
    <transition sce:timeout="pause" target="done">
      <sce:setverdict value="pass"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>
"#;
    let path = dir.path().join("beeper.scxml");
    std::fs::write(&path, component).expect("the component is written");
    let detail = refused(&path, "beeper");
    assert!(
        detail.starts_with("test-component 'beeper' declares <sce:action>"),
        "{detail}"
    );
    assert!(
        detail.contains("the table of acts `<machine>_init_with_actions` takes"),
        "{detail}"
    );
}

/// docs/adr/0092, section 7: a component whose template reaches a union is
/// generated on C11, whose test profile matches a union
/// (`codegen_matrix::TEST_PROFILE_UNION_BACKENDS`): its branch matches through
/// the template's unit, as one over a record of entries does.
#[test]
fn a_component_whose_template_reaches_a_union_is_generated_on_c11() {
    let dir = tempfile::tempdir().expect("a directory");
    let imports = imports_dir();
    let port = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-port-type" name="order_port">
  <sce:import kind="event-schema" src="{imports}/order_placed.scxml" as="OrderPlaced"/>
  <sce:message type="OrderPlaced" direction="in"/>
</scxml>
"#,
        imports = imports.display()
    );
    let component = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-component" name="order_watcher"
       datamodel="sce-static" initial="watching">
  <sce:import kind="test-port-type" src="order_port.scxml" as="OrderPort"/>
  <sce:import kind="test-template" src="{imports}/order_placed_match.scxml" as="OrderPlacedMatch"/>
  <sce:test-port id="sut" type="OrderPort"/>
  <datamodel>
    <data id="limit" sce:type="uint16" expr="3"/>
  </datamodel>
  <state id="watching">
    <transition sce:receive="sut" sce:test-template="OrderPlacedMatch"
                sce:template-args="limit" target="done"/>
  </state>
  <final id="done"/>
</scxml>
"#,
        imports = imports.display()
    );
    std::fs::write(dir.path().join("order_port.scxml"), port).expect("the port type is written");
    let path = dir.path().join("order_watcher.scxml");
    std::fs::write(&path, component).expect("the component is written");
    let code = text_at(&path);
    assert!(
        code.contains(
            "return order_placed_match_matches((const order_placed_match_value_t *)value, \
             sm->policy.v_limit);"
        ),
        "{code}"
    );
}

/// docs/SCE_TEST_PROFILE.md §12.3, §12.6: a receive branch whose content reads
/// a message of a record that holds a composition (`job_status`: a list of
/// numbers, a text that may be absent, numbers that may be absent) copies it
/// into the machine's payload channel member by member, read through the
/// pointer the statement binds: a number, an optional one and an optional text
/// assigned, the list written where it stands in the machine's list of its
/// bound, its count read first and each element taken from the unit's `items`
/// up to that bound (docs/adr/0175, D11).
#[test]
fn a_composed_message_its_content_reads_is_bound_in_the_machines_types_on_c11() {
    let code = text_at(&profile_dir().join("job_tester.scxml"));
    let checked = at(
        &code,
        "const every_matcher_value_t *sce_test_received_ = (const every_matcher_value_t \
         *)sce_test_message_value_as(&sce_test_message_, every_matcher_value_type(), \
         sizeof(every_matcher_value_t)); if (sce_test_received_ == NULL) { return; }",
    );
    let first = at(
        &code,
        " sm->pending_payload.as.job_status.elapsed_ms = ((*sce_test_received_).elapsed_ms);",
    );
    for copy in [
        " sm->pending_payload.as.job_status.note = ((*sce_test_received_).note);",
        "{ const size_t sce_len_ = ((*sce_test_received_).codes).len; \
         memset(&(sm->pending_payload.as.job_status.codes), 0, \
         sizeof(sm->pending_payload.as.job_status.codes));",
        "(sm->pending_payload.as.job_status.codes).data[sce_at_] = \
         (((*sce_test_received_).codes).items)[sce_at_];",
        " sm->pending_payload.as.job_status.count = ((*sce_test_received_).count);",
    ] {
        assert!(code.contains(copy), "{copy}:\n{code}");
    }
    assert!(checked < first, "{code}");
}

/// docs/SCE_TEST_PROFILE.md §12.3: the reader of every part a C11 unit holds
/// in a type of its own (`received/parts_reader.scxml`, which
/// `backends/c/tests/integration/test_a_received_message_is_made_in_the_machines_types.c`
/// compiles and runs) takes each member of its message by a function of the
/// machine named by the machine's type and the unit's: a list of byte strings,
/// a list of lists, a list of values that may be absent, a list that may be
/// absent, a union and a list of records; the record within it is a compound
/// literal of the machine's struct.
#[test]
fn a_message_of_every_part_its_content_reads_is_made_by_functions_on_c11() {
    let code = text_at(&profile_dir().join("received/parts_reader.scxml"));
    // docs/adr/0175, D11: each made where the member stands, the unit's value
    // handed by a pointer, none handed back by value.
    let member = |id: &str, made: &str| {
        format!(
            " {made}(&(sm->pending_payload.as.received_parts.{id}), \
             &((*sce_test_received_).{id}));"
        )
    };
    for needle in [
        member("blobs", "sce_static_bytes_4_list_2_from_sce_list_2_bytes_4"),
        member(
            "grid",
            "sce_static_list_uint8_2_list_2_from_sce_list_2_list_2_uint8",
        ),
        member(
            "slots",
            "sce_optional_uint16_list_2_from_sce_list_2_opt_uint16",
        ),
        member(
            "spare",
            "sce_optional_record_sce_static_list_uint8_2_from_sce_opt_list_2_uint8",
        ),
        member(
            "payment",
            "parts_reader_union_order_payment_from_order_payment",
        ),
        member(
            "lines",
            "parts_reader_record_line_list_2_from_sce_list_2_record_OrderLinePayload",
        ),
        " memset(&(sm->pending_payload.as.received_parts.customer), 0, \
         sizeof(sm->pending_payload.as.received_parts.customer)); \
         (sm->pending_payload.as.received_parts.customer).full_name = \
         (((*sce_test_received_).customer).full_name); \
         (sm->pending_payload.as.received_parts.customer).vip = \
         (((*sce_test_received_).customer).vip);"
            .to_string(),
        "        sce_optional_uint16_from_sce_opt_uint16(&(made->data[i]), &(*sce_copied));\n"
            .to_string(),
    ] {
        assert!(code.contains(&needle), "`{needle}` in:\n{code}");
    }
}

/// Pinned by `CTarget::receiving_write` and `C11Composed`'s writers
/// (`sce-build/src/forge/static_lowering.rs`,
/// `sce-build/src/forge/composed_lowering/c11.rs`), which the integration test
/// of `received/parts_reader.scxml` compiles under `-Wsign-conversion` and
/// `-Wshadow`: an enum read through an index that can fail is held in a local
/// of the value's own type, not `int`, and the seam that writes the message
/// numbers the locals of each part by its depth, so the writer of a list
/// within a list, of a value that may be absent within a list and of a list
/// within a value that may be absent declares none of the names of the writer
/// around it.
#[test]
fn the_parts_reader_holds_an_enum_in_its_type_and_shadows_no_local_on_c11() {
    let code = text_at(&profile_dir().join("received/parts_reader.scxml"));
    let color = "sce_forge_checked_held_index_from_i(&sce_failure_, 0, \
                 (*sm->event_data.as.received_parts).lines.len, \
                 sizeof((*sm->event_data.as.received_parts).lines.data) / \
                 sizeof((*sm->event_data.as.received_parts).lines.data[0])) ? \
                 (*sm->event_data.as.received_parts).lines.data[0].color : 0";
    let held = format!("__typeof__({color}) sce_value = {color};");
    assert!(code.contains(&held), "`{held}` in:\n{code}");
    assert!(
        !code.contains(&format!("int sce_value = {color};")),
        "{code}"
    );
    for needle in [
        "for (size_t sce_i_0 = 0u; sce_i_0 < ((*payload).grid).len; ++sce_i_0) {",
        "for (size_t sce_i_1 = 0u; sce_i_1 < (*sce_item_0).len; ++sce_i_1) {",
        "const uint8_t *const sce_item_1 = &(*sce_item_0).data[sce_i_1];",
        "const uint16_t *const sce_item_1 = &(*sce_item_0).value;",
        "const sce_static_list_uint8_2_t *const sce_item_0 = &((*payload).spare).value;",
        "const char *const sce_variant_0 = parts_reader_union_order_payment_variant(sce_union_0);",
    ] {
        assert!(code.contains(needle), "`{needle}` in:\n{code}");
    }
    for gone in [
        // No binding typed by `__typeof__`, a GNU extension under `-std=c11`:
        // each names the type the part is held in.
        ") const *const sce_item_",
        "const *const sce_next = ",
        "for (size_t sce_i = ",
        "const *const sce_item = ",
    ] {
        assert!(!code.contains(gone), "`{gone}` in:\n{code}");
    }
}

/// docs/SCE_TEST_PROFILE.md §12.3, docs/adr/0092 section 7: a receive branch
/// whose content reads a message that holds a union (`order_placed`'s
/// `payment`), a record within the record (`customer`) and a list of records
/// holding an enum (`lines`) takes it into the machine's types. C has no
/// expression that binds the record of a case, so the union is made by a
/// function of the machine named by the machine's union and the unit's, one
/// arm per case binding a pointer to the unit's record of its case and
/// answering the machine's case built from it, defined before the statement
/// that takes the branch calls it; the list is made by a function of the
/// machine over the unit's list type, and the record within it and the one
/// within the message are compound literals of the machine's structs.
#[test]
fn a_message_holding_a_union_its_content_reads_is_made_by_functions_on_c11() {
    let dir = tempfile::tempdir().expect("a directory");
    let imports = imports_dir();
    let port = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-port-type" name="order_port">
  <sce:import kind="event-schema" src="{imports}/order_placed.scxml" as="OrderPlaced"/>
  <sce:message type="OrderPlaced" direction="in"/>
</scxml>
"#,
        imports = imports.display()
    );
    let component = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-component" name="payment_reader"
       datamodel="sce-static" initial="watching">
  <sce:import kind="test-port-type" src="order_port.scxml" as="OrderPort"/>
  <sce:import kind="test-template" src="{imports}/order_placed_match.scxml" as="OrderPlacedMatch"/>
  <sce:import kind="event-schema" src="{imports}/order_placed.scxml" as="OrderPlaced"/>
  <sce:import kind="event-schema" src="{imports}/order_line.scxml" as="Line"/>
  <sce:import kind="event-schema" src="{imports}/order_customer.scxml" as="Customer"/>
  <sce:import kind="event-schema" src="{imports}/card_payment.scxml" as="Card"/>
  <sce:import kind="event-schema" src="{imports}/voucher_payment.scxml" as="Voucher"/>
  <sce:import kind="union" src="{imports}/order_payment.scxml" as="Payment"/>
  <sce:import kind="enum" src="{imports}/payment_kind.scxml" as="PaymentKind"/>
  <sce:import kind="enum" src="{imports}/paint_color.scxml" as="Color"/>
  <sce:test-port id="sut" type="OrderPort"/>
  <datamodel>
    <data id="limit" sce:type="uint16" expr="3"/>
    <data id="paid_by" sce:type="enum:PaymentKind" expr="PaymentKind.cash"/>
  </datamodel>
  <state id="watching">
    <transition sce:receive="sut" sce:test-template="OrderPlacedMatch"
                sce:template-args="limit" target="done">
      <assign location="paid_by" expr="_event.data.payment.kind"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>
"#,
        imports = imports.display()
    );
    std::fs::write(dir.path().join("order_port.scxml"), port).expect("the port type is written");
    let path = dir.path().join("payment_reader.scxml");
    std::fs::write(&path, component).expect("the component is written");
    let code = text_at(&path);
    let crossing = "payment_reader_union_order_payment_from_order_payment";
    let defined = at(
        &code,
        &format!(
            "static inline void {crossing}(payment_reader_union_order_payment_t *made, \
             const order_payment_t *value) {{\n    \
             const char *const variant = order_payment_variant(value);\n"
        ),
    );
    let called = at(
        &code,
        &format!(
            " {crossing}(&(sm->pending_payload.as.order_placed.payment), \
             &((*sce_test_received_).payment));"
        ),
    );
    assert!(defined < called, "{code}");
    assert!(
        code.contains(&format!("#ifndef {}\n", crossing.to_uppercase())),
        "the crossing stands under the guard of its name:\n{code}"
    );
    for arm in [
        "    if (sce_text_compare(variant, \"card\") == 0) {\n        \
         const CardPaymentPayload_t *const sce_copied = &value->as.card;\n        \
         payment_reader_union_order_payment_case_card(&((*made))); \
         memset(&(((*made)).as.card), 0, sizeof(((*made)).as.card)); \
         (((*made)).as.card).last4 = ((*sce_copied).last4); \
         (((*made)).as.card).amount = ((*sce_copied).amount);\n        return;\n    }\n",
        "    if (sce_text_compare(variant, \"cash\") == 0) {\n        \
         payment_reader_union_order_payment_case_cash(&((*made)));\n        return;\n    }\n",
        "    if (sce_text_compare(variant, \"voucher\") == 0) {\n        \
         const VoucherPaymentPayload_t *const sce_copied = &value->as.voucher;\n        \
         payment_reader_union_order_payment_case_voucher(&((*made))); \
         memset(&(((*made)).as.voucher), 0, sizeof(((*made)).as.voucher)); \
         { const sce_forge_bytes_view_t sce_bytes_ = (sce_forge_bytes_view_t){ \
         ((*sce_copied).voucher_code).data, ((*sce_copied).voucher_code).len }; ",
    ] {
        assert!(code.contains(arm), "`{arm}` in:\n{code}");
    }
    for made in [
        " payment_reader_record_line_list_4_from_sce_list_4_record_OrderLinePayload(\
         &(sm->pending_payload.as.order_placed.lines), &((*sce_test_received_).lines));",
        "const OrderLinePayload_t *const sce_copied = &value->items[i];",
        "memset(&(made->data[i]), 0, sizeof(made->data[i])); \
         (made->data[i]).sku = ((*sce_copied).sku); \
         (made->data[i]).quantity = ((*sce_copied).quantity); \
         (made->data[i]).color = ((*sce_copied).color);",
        " memset(&(sm->pending_payload.as.order_placed.customer), 0, \
         sizeof(sm->pending_payload.as.order_placed.customer)); \
         (sm->pending_payload.as.order_placed.customer).full_name = \
         (((*sce_test_received_).customer).full_name); \
         (sm->pending_payload.as.order_placed.customer).vip = \
         (((*sce_test_received_).customer).vip);",
    ] {
        assert!(code.contains(made), "`{made}` in:\n{code}");
    }
    // docs/adr/0175, D11: no union, list or record of the message is handed
    // back by value, and no binding is typed by `__typeof__`.
    assert!(
        !code.contains("return made;") && !code.contains("const __typeof__(value."),
        "{code}"
    );
}

/// §4.7, §12.3: a start whose duration is an expression of the module
/// parameters hands the runtime the one fraction the expression is, its
/// numerator and its denominator, each module parameter's read crossed into a
/// signed 64-bit integer; the runtime divides, truncating once.
#[test]
fn a_duration_of_module_parameters_is_handed_over_as_its_fraction() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/ttcn3_export/keepalive_tester.scxml");
    let code = text_at(&path);
    // The start for `lease / per`, then the one for `lease * 3 / 2`.
    for needle in [
        "sce_test_context_start_timer_seconds(&sm->test_context, \"keepalive\", ((int64_t)(",
        ")) * INT64_C(3), INT64_C(2));",
    ] {
        assert!(code.contains(needle), "{needle:?} is not in {code}");
    }
}

/// docs/SCE_TEST_PROFILE.md §11.5, §12.3: a value redirect reads each part it
/// stores, a text, a number and a value of an enum, from the value the port
/// held, and the machine holds the message nowhere, since the branch's content
/// reads nothing of it. Holding the message for the redirect's sake, or
/// refusing to, turns it red; so does storing the text from the buffer the
/// unit holds it in rather than from the buffer's text.
#[test]
fn a_redirected_part_is_stored_and_the_message_held_nowhere() {
    let code = text_at(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/test_profile/received/line_storer.scxml"),
    );
    let read = at(
        &code,
        "const order_line_exact_value_t *sce_test_received_ = ",
    );
    for needle in [
        "sce_text_move(sm->policy.v_item.data, (((*sce_test_received_).sku)).data);",
        "sm->policy.v_count = ((*sce_test_received_).quantity);",
        "sm->policy.v_paint = ((*sce_test_received_).color);",
    ] {
        assert!(code.contains(needle), "{needle:?} is not in {code}");
    }
    assert!(
        read < at(
            &code,
            "sce_text_move(sm->policy.v_item.data, (((*sce_test_received_).sku)).data);"
        ),
        "{code}"
    );
    assert!(!code.contains("pending_payload.as.order_line"), "{code}");
}

/// docs/SCE_TEST_PROFILE.md §11.4, §11.5: a part inside a case of a union is
/// stored though the component imports neither the union nor the enum its tag
/// is of, since only the part crosses into the machine; and a send whose
/// template replaces octets its argument may not hold runs the dynamic error
/// in the send's place. Asking the machine for a type of the whole message, or
/// having no spelling of the statement of a dynamic error, turns it red.
#[test]
fn a_part_in_a_union_is_stored_and_a_replacement_past_the_end_is_an_error() {
    let code = text_at(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/ttcn3_export/cookie_tester.scxml"),
    );
    for needle in [
        "memmove((sm->policy.v_cookie).data, (sce_static_bytes_4_of((sce_forge_bytes_view_t){ (((((*sce_test_received_).messages).items[1]).as.initiation).cookie).data, ",
        "sce_test_context_dynamic_error(&sm->test_context, \"the template 'EchoChanged' replaces octets past the end of its value",
    ] {
        assert!(code.contains(needle), "{needle:?} is not in {code}");
    }
    assert!(!code.contains("pending_payload.as.chunk_batch"), "{code}");
}
