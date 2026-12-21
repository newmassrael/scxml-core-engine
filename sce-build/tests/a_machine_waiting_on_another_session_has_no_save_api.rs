// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Saving a `datamodel="sce-static"` machine (docs/SCE_ACCEPTED_SUBSET.md §2.15,
// "Saving and restoring"): a machine that is waiting on ANOTHER SESSION is
// generated WITHOUT the save API, never with one that would write less than
// the machine holds.
//
// A saved state holds what this session's tree holds (docs/adr/0045): its
// configuration, its variables, what each `<history>` recorded, the delayed
// `<send>`s it is waiting to deliver to its own queues, to a host-served
// processor, to its parent or to a child it runs, the child sessions it is
// running, static or named by a value among declared candidates, the
// invocations a declared host invoker is running, a Mesh request in flight (as
// an interrupted call), and its external queue. What it cannot hold is a
// session outside the tree — a delayed send waiting to be delivered to a
// session named by its id — or a child whose own state a saved tree cannot
// hold: one under another data model, or one that waits on such a session
// itself. The rule is the safety of the whole feature: a `save()` that left a
// waiting session out would restore a machine that waits for something nobody
// will do, and nothing would say so.
//
// It is decided by the shape the generator computes (`saved_shape`), from a
// model the ANALYZER has already read, so this runs the generator end to end
// rather than asking the lowering about a model nothing analysed. The unit
// tests beside `saved_shape` run the analyzer themselves, and this is the
// control that they and the templates agree.
//
// A machine that does hold everything gets the API, on both backends that
// have one: the control that keeps the refusals above from being a generator
// that never emits it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

static SCRATCH_ID: AtomicU64 = AtomicU64::new(0);

/// What `sce-codegen generate -l <language>` wrote for `document`, joined, and
/// whether it succeeded. `flags` are handed to the generator as well: the
/// declarations a host makes (`--host-invoker <type>`). `siblings` are
/// `(file name, content)` pairs written next to the document, for one that
/// names others the generator reads from beside it (`sce:candidates`).
fn generate_beside(
    language: &str,
    document: &str,
    flags: &[&str],
    siblings: &[(&str, &str)],
) -> (bool, String) {
    let id = SCRATCH_ID.fetch_add(1, Ordering::SeqCst);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "no-save-api-{language}-{}-{id}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    let path = dir.join("machine.scxml");
    std::fs::write(&path, document).expect("write document");
    for (name, content) in siblings {
        std::fs::write(dir.join(name), content).expect("write sibling document");
    }
    let run = Command::new(sce_codegen_bin())
        .args([
            "generate",
            path.to_str().unwrap(),
            "-l",
            language,
            "-o",
            dir.to_str().unwrap(),
            "--error-format=json",
        ])
        .args(flags)
        .current_dir(repo_root())
        .output()
        .expect("spawn sce-codegen");
    let mut text = String::from_utf8_lossy(&run.stderr).into_owned();
    for entry in std::fs::read_dir(&dir).expect("read scratch dir") {
        let file = entry.expect("dir entry").path();
        if file
            .extension()
            .is_some_and(|e| e == "json" || e == "scxml")
        {
            continue;
        }
        if let Ok(generated) = std::fs::read_to_string(&file) {
            text.push_str(&generated);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    (run.status.success(), text)
}

/// A machine whose whole state is its fields and its configuration, with
/// `extra` written into its first state.
fn machine(extra: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="machine">
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="idle">
    {extra}
    <transition event="go" target="done">
      <assign location="count" expr="count + 1"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>
"#
    )
}

/// The marker of a generated save API, per backend: the trait the Rust machine
/// implements and the method the Kotlin class declares.
const SAVE_API: [(&str, &str); 2] = [
    ("rust", "Persist for Engine<"),
    ("kotlin", "fun save(): SavedState"),
];

fn has_save_api(language: &str, text: &str) -> bool {
    let marker = SAVE_API
        .iter()
        .find(|(l, _)| *l == language)
        .map(|(_, m)| *m)
        .expect("a backend with a save API");
    text.contains(marker)
}

/// Generate `document` for every backend that has a save API and say, for
/// each, whether it came with one. A document that does not generate at all
/// fails the test, so a refusal is never read as "no API".
fn save_api_per_backend(document: &str) -> Vec<(&'static str, bool)> {
    save_api_per_backend_declaring(document, &[])
}

/// [`save_api_per_backend`] for a document its host declared `flags` for.
fn save_api_per_backend_declaring(document: &str, flags: &[&str]) -> Vec<(&'static str, bool)> {
    save_api_per_backend_beside(document, flags, &[])
}

/// [`save_api_per_backend_declaring`] for a document with `siblings` beside it.
fn save_api_per_backend_beside(
    document: &str,
    flags: &[&str],
    siblings: &[(&str, &str)],
) -> Vec<(&'static str, bool)> {
    SAVE_API
        .iter()
        .map(|(language, _)| {
            let (ok, text) = generate_beside(language, document, flags, siblings);
            assert!(
                ok,
                "{language}: the machine does not generate:\n{text}\n--- document:\n{document}"
            );
            (*language, has_save_api(language, &text))
        })
        .collect()
}

#[test]
fn a_machine_that_holds_all_of_its_state_is_generated_with_the_save_api() {
    for (language, has) in save_api_per_backend(&machine("")) {
        assert!(has, "{language}: a machine of fields alone has a save API");
    }
}

#[test]
fn a_delayed_send_to_this_session_is_generated_with_the_save_api() {
    // The saved state holds each of these as the moment it comes due: an event
    // for the external queue, one for the internal queue (`#_internal`), an act
    // a host-served processor performs, and the `<cancel>` that names any of
    // them.
    for extra in [
        r#"<onentry><send event="go" delay="5s"/></onentry>"#,
        r#"<onentry><send id="timer" event="go" delay="5s"/></onentry>"#,
        r##"<onentry><send event="go" target="#_internal" delay="5s"/></onentry>"##,
        r#"<onentry><send event="go" delayexpr="'5s'"/></onentry>"#,
        r##"<onentry><send event="go" target="#_internal" delayexpr="'5s'"/></onentry>"##,
        r#"<onexit><cancel sendid="timer"/></onexit>"#,
        r#"<onentry><send type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor"
                           target="http://localhost:1/notify" event="go" delay="5s"/></onentry>"#,
    ] {
        for (language, has) in save_api_per_backend(&machine(extra)) {
            assert!(
                has,
                "{language}: a send the saved state holds must not take the save API away: {extra}"
            );
        }
    }
}

#[test]
fn a_delayed_send_to_the_parent_or_a_child_is_generated_with_the_save_api() {
    // docs/adr/0045: the parent and a child this session runs are sessions of
    // the saved tree, so a send waiting on either is held, as one to this
    // session is.
    let child = r#"<invoke type="scxml" id="child">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="f" datamodel="sce-static"><final id="f"/></scxml>
      </content>
    </invoke>"#;
    for extra in [
        r##"<onentry><send event="go" target="#_parent" delay="5s"/></onentry>"##.to_string(),
        r##"<onentry><send event="go" target="#_parent" delayexpr="'5s'"/></onentry>"##.to_string(),
        format!(r##"{child}<onexit><send event="go" target="#_child" delay="5s"/></onexit>"##),
    ] {
        for (language, has) in save_api_per_backend(&machine(&extra)) {
            assert!(
                has,
                "{language}: a send waiting on a session of the tree is held: {extra}"
            );
        }
    }
}

#[test]
fn a_delayed_send_to_another_session_is_generated_without_it() {
    // A session named by its id is not one of the saved tree. A `delayexpr` is
    // a delay: the time it computes is known only when the send runs, and may
    // be one that waits.
    let target = "#_scxml_child_session";
    for delay in [r#"delay="5s""#, r#"delayexpr="'5s'""#] {
        let extra = format!(r#"<onentry><send event="go" target="{target}" {delay}/></onentry>"#);
        for (language, has) in save_api_per_backend(&machine(&extra)) {
            assert!(
                !has,
                "{language}: a send waiting on a session the saved state does not carry is \
                 not in it, so the machine must not offer to save one ({target}, {delay})"
            );
        }
    }
}

#[test]
fn a_send_to_another_session_that_is_not_delayed_is_generated_with_it() {
    // Delivered at once, it leaves nothing in the machine to lose.
    let extra = r##"<onentry><send event="go" target="#_parent"/></onentry>"##;
    for (language, has) in save_api_per_backend(&machine(extra)) {
        assert!(
            has,
            "{language}: nothing is waiting, so there is nothing to lose"
        );
    }
}

#[test]
fn a_static_child_session_is_generated_with_the_save_api() {
    // A saved state holds the child that is running (docs/adr/0045), so a
    // machine whose only invoke is a `sce-static` child session saves.
    let extra = r#"<invoke type="scxml" id="child">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="f" datamodel="sce-static"><final id="f"/></scxml>
      </content>
    </invoke>"#;
    for (language, has) in save_api_per_backend(&machine(extra)) {
        assert!(
            has,
            "{language}: a running child session is in a saved state, so the machine saves it"
        );
    }
}

#[test]
fn a_child_a_saved_tree_cannot_hold_is_generated_without_it() {
    // A parent saves only when every child it can start does (docs/adr/0045,
    // "Which documents save"): a child under the null data model has no saved
    // state, and one that waits on a session outside its tree cannot have one.
    let null_child = r#"<invoke type="scxml" id="child">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="f"><final id="f"/></scxml>
      </content>
    </invoke>"#;
    let waiting_child = r##"<invoke type="scxml" id="child">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="sce-static">
          <state id="s"><onentry><send event="later" target="#_scxml_other" delay="5s"/></onentry></state>
        </scxml>
      </content>
    </invoke>"##;
    for extra in [null_child, waiting_child] {
        for (language, has) in save_api_per_backend(&machine(extra)) {
            assert!(
                !has,
                "{language}: the child's state cannot be saved, so the parent's cannot: {extra}"
            );
        }
    }
}

#[test]
fn a_hybrid_invoke_is_generated_with_the_save_api() {
    // A hybrid invoke names its child by a value (`srcexpr`) among the candidates
    // it declares. A saved state names the invocation and holds the fields the
    // value is read from, so a restore starts it again and the restored fields
    // name the candidate: the machine saves.
    let parent = include_str!("fixtures/static_datamodel/static_invoke_hybrid_saved.scxml");
    let watcher = include_str!("fixtures/static_datamodel/static_hybrid_watcher.scxml");
    let holder = include_str!("fixtures/static_datamodel/static_hybrid_holder.scxml");
    for (language, has) in save_api_per_backend_beside(
        parent,
        &[],
        &[
            ("static_hybrid_watcher.scxml", watcher),
            ("static_hybrid_holder.scxml", holder),
        ],
    ) {
        assert!(
            has,
            "{language}: a running hybrid child is in a saved state, so the machine saves it"
        );
    }
}

/// The shape a generated Rust machine binds its saved state to: the `first`
/// of its `SavedShape`, which a later revision of a record schema leaves where
/// it was (docs/adr/0044), the first of the digests the machine declares on one
/// line (docs/adr/0234).
fn rust_shape(text: &str) -> String {
    const FIRST: &str = "_SAVED_PRINTS: [&str; 4] = [\"";
    let start = text.find(FIRST).expect("a saved shape in the machine") + FIRST.len();
    let len = text[start..].find('"').expect("the shape ends");
    text[start..start + len].to_string()
}

#[test]
fn a_hybrid_invoke_is_part_of_the_shape_a_saved_state_is_bound_to() {
    // A saved state names the invocation a restore starts again, by its id: a
    // document that renamed it is one a saved state must refuse, so the hybrid
    // invoke is in the shape.
    let parent = include_str!("fixtures/static_datamodel/static_invoke_hybrid_saved.scxml");
    let watcher = include_str!("fixtures/static_datamodel/static_hybrid_watcher.scxml");
    let holder = include_str!("fixtures/static_datamodel/static_hybrid_holder.scxml");
    let siblings = [
        ("static_hybrid_watcher.scxml", watcher),
        ("static_hybrid_holder.scxml", holder),
    ];
    let shape_of = |document: &str| {
        let (ok, text) = generate_beside("rust", document, &[], &siblings);
        assert!(ok, "the machine does not generate:\n{text}");
        rust_shape(&text)
    };
    let renamed = parent
        .replace(r#"id="watch""#, r#"id="watching""#)
        .replace("done.invoke.watch", "done.invoke.watching");
    assert_ne!(renamed, parent, "the rename found the invocation");
    assert_ne!(
        shape_of(&renamed),
        shape_of(parent),
        "the id is what a saved state names the invocation by"
    );
}

#[test]
fn a_host_run_invocation_a_declared_invoker_serves_is_generated_with_the_save_api() {
    // The saved state holds the request the host was handed and the deadline it
    // had left, and a restore starts the invocation again from them.
    let extra = r#"<invoke type="x-sce-host" id="job"/>"#;
    for (language, has) in
        save_api_per_backend_declaring(&machine(extra), &["--host-invoker", "x-sce-host"])
    {
        assert!(
            has,
            "{language}: a host-run invocation is in a saved state, so the machine saves it"
        );
    }
}

#[test]
fn an_invoke_no_host_serves_is_generated_with_the_save_api() {
    // Its start is refused with `error.execution`, so nothing is ever running:
    // a saved state has nothing to say of it, and there is nothing to lose.
    let extra = r#"<invoke type="x-sce-host" id="job"/>"#;
    for (language, has) in save_api_per_backend(&machine(extra)) {
        assert!(
            has,
            "{language}: a refused invoke runs nothing, so it takes nothing from the saved state"
        );
    }
}

#[test]
fn a_mesh_request_is_generated_with_the_save_api() {
    // A Mesh request may already have reached its peer, and starting it again
    // would have the peer act on it twice, so a restore does not start it: the
    // saved state holds it as a call that was in flight, and the document is told
    // on the first macrostep that it was interrupted. Nothing is lost by saving.
    let mesh = r##"<invoke type="sce:mesh-rpc" id="ask" src="#peer">
      <param name="_mesh_event" expr="'service.request'"/>
    </invoke>"##;
    let child = r#"<invoke type="scxml" id="child">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="f" datamodel="sce-static"><final id="f"/></scxml>
      </content>
    </invoke>"#;
    for extra in [mesh.to_string(), format!("{child}{mesh}")] {
        for (language, has) in save_api_per_backend(&machine(&extra)) {
            assert!(
                has,
                "{language}: a Mesh request is in a saved state as an interrupted call, so the \
                 machine saves it: {extra}"
            );
        }
    }
}

#[test]
fn a_machine_with_a_history_is_generated_with_the_save_api() {
    // What a `<history>` recorded is held by the saved state, so a machine with
    // one saves.
    let with_history = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="outer" datamodel="sce-static" name="machine">
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="outer" initial="a">
    <history id="h"><transition target="a"/></history>
    <state id="a"><transition event="next" target="b"/></state>
    <state id="b"/>
    <transition event="away" target="elsewhere"/>
  </state>
  <state id="elsewhere"><transition event="back" target="h"/></state>
</scxml>
"#;
    for (language, has) in save_api_per_backend(with_history) {
        assert!(has, "{language}: a machine with a history saves it");
    }
}

/// What binds a root's session id where the machine is created, per backend,
/// with the marker of the backend's save API: the Rust constructor a host
/// gives the id to, the Kotlin constructor's call that binds the given id and
/// incarnation or draws them, the Go policy's drawn id and the setters a host
/// gives the id by, alone or with the incarnation (docs/adr/0150, D6), and
/// the Python factory's `session_id` and `incarnation`, handed to the engine,
/// which draws them where they are `None`, the C++ machine's `bindSessionId`,
/// `bindSessionIdentity` and `sessionId`, and the C11 entries a host gives the
/// id through, alone or with the incarnation, with the buffer that holds any id
/// a session may be given and the construction that takes the given id or draws
/// one where it is NULL. Go's, Python's, C++'s and C11's save APIs are held to
/// the other backends' by nothing else in this file, so their markers stand
/// here and not in [`SAVE_API`].
const ROOT_SESSION_ID: [(&str, &str, &[&str]); 6] = [
    ("rust", SAVE_API[0].1, &["pub fn new_with_session_id("]),
    (
        "kotlin",
        SAVE_API[1].1,
        &["bindRootSessionId(sessionId, incarnation)"],
    ),
    (
        "go",
        "SaveAt(engine *sce.Engine[",
        &[
            "SessionID: sce.DrawSessionID(),",
            "Policy) SetSessionID(id string) error {",
            "Policy) SetSessionIdentity(id string, incarnation sce.Incarnation) error {",
        ],
    ),
    (
        "python",
        "def save_at(engine, wall_now_ms: int):",
        &[
            "session_id: Optional[str] = None, incarnation: Optional[bytes] = None) -> Engine[",
            "return Engine(policy, script_engine=script_engine, session_id=session_id, incarnation=incarnation)",
        ],
    ),
    (
        "cpp",
        "::SCE::Saved::SavedState saveAt(std::int64_t wallNowMs);",
        &[
            "    void bindSessionId(std::string id) {\n",
            "    void bindSessionIdentity(std::string id, ::SCE::SessionId::Incarnation incarnation) {\n",
            "    std::string sessionId() const {\n",
            "#include \"common/SessionId.h\"",
        ],
    ),
    (
        "c11",
        "bool machine_save(const machine_t *sm, int64_t wall_now_ms, char *buf,",
        &[
            "sce_start_refusal_t machine_init_with_session_id(machine_t *sm,",
            "sce_start_refusal_t machine_init_with_session_identity(machine_t *sm,",
            "char session_id[SCE_MAX_SESSION_ID_LEN];",
            "machine_issue_session_identity(sm, session_id);",
        ],
    ),
];

#[test]
fn a_machine_without_the_save_api_still_binds_its_root_session_id() {
    // docs/adr/0045, "Questions the owner answered" 2: a root's id is bound
    // when the machine is created and is never empty, as §scxml-5.10 binds
    // `_sessionid` at load. Whether a saved state can hold the machine decides
    // only whether it saves, not whether it has an id.
    let extra =
        r##"<onentry><send event="go" target="#_scxml_child_session" delay="5s"/></onentry>"##;
    let waiting = machine(extra);
    let saving = machine("");
    for (language, save_api, markers) in ROOT_SESSION_ID {
        // The control: a machine whose whole state is its own is written with
        // the save API's marker, so its absence below is no misspelling.
        let (ok, text) = generate_beside(language, &saving, &[], &[]);
        assert!(
            ok,
            "{language}: the saving machine does not generate:\n{text}"
        );
        assert!(
            text.contains(save_api),
            "{language}: the control: a machine whose whole state is its own saves"
        );
        let (ok, text) = generate_beside(language, &waiting, &[], &[]);
        assert!(ok, "{language}: the machine does not generate:\n{text}");
        assert!(
            !text.contains(save_api),
            "{language}: the control: this machine waits on a session outside the tree"
        );
        for &marker in markers {
            assert!(
                text.contains(marker),
                "{language}: a machine that does not save still binds its root's id ({marker})"
            );
        }
    }
}
