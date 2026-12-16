// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A machine asks its host to close an instance of a link it imports
//! (docs/adr/0111, D3, as amended 2026-12-14): `<sce:link-close link="H"/>`
//! asks so of the one instance the handle place `H` names, once what it armed
//! is taken, `armed="discard"` at once, and `<sce:link-close every="A"/>` of
//! each instance of the link imported as `A`. It is the model's
//! `MachineClose`; the host completes the ask by its close.
//!
//! The statement's shape and its link are held where the document's imports
//! are resolved, each refusal `scxml/static-datamodel-rule`; Rust and C11
//! lower it, and every other lane refuses the link by name.
//!
//! The committed documents are `link_events_keepalive.scxml` and the link it
//! imports, `link_events_kept.scxml`, of `tests/forge/conformance/link_events`.
//! Each refusal is a document of its own, written beside copies of them.

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, GenerateError};
use sce_build::forge::link_close::{kinds_closed, CloseHow, ACTION_TYPE, ELEMENT};
use sce_build::forge::model::ForgeDocument;
use sce_build::model::{Action, SCXMLModel};
use sce_build::parser::SCXMLParser;
use sce_build::scxml_semantic::ScxmlSemanticError;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repository().join("tests/forge/conformance/link_events")
}

/// The committed machine that closes instances of its link, parsed from its
/// file so its imports resolve.
fn keepalive() -> SCXMLModel {
    let path = fixtures().join("link_events_keepalive.scxml");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// The committed documents a document here imports, and what they read.
const BESIDE: &[&str] = &["link_events_kept.scxml", "link_events_frame.scxml"];

/// `text` parsed from a file of its own beside copies of the committed
/// documents, so its imports resolve.
fn read_beside(text: &str) -> Result<SCXMLModel, ForgeError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in BESIDE {
        let committed = std::fs::read_to_string(fixtures().join(name)).expect("read a document");
        std::fs::write(dir.path().join(name), committed).expect("copy a document");
    }
    let path = dir.path().join("keeper.scxml");
    std::fs::write(&path, text).expect("write the document");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .map_err(|e| e.error)
}

/// A `sce-static` document that imports the committed link as `kept`, with a
/// handle of it and a `uint32`, whose one state `s0` carries `state` and
/// then the transition that claims each instance the host opens.
fn document(state: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="keeper" initial="s0">
  <sce:import kind="link" src="link_events_kept.scxml" as="kept"/>
  <datamodel>
    <data id="peer" sce:type="link:kept"/>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s0">{state}<transition event="kept.opened"/></state>
</scxml>"#
    )
}

/// `content` as the content of a transition `s0` takes on `events`.
fn on(events: &str, content: &str) -> String {
    format!(r#"<transition event="{events}">{content}</transition>"#)
}

/// What a refusal of the static data model says: the construct, the data
/// model, the rule and what the document wrote.
struct Rule {
    construct: String,
    datamodel: String,
    rule: String,
    observed: String,
}

/// The `scxml/static-datamodel-rule` the document `text` is refused by.
fn refused_text(text: &str) -> Rule {
    let error = match read_beside(text) {
        Ok(_) => panic!("the document is refused:\n{text}"),
        Err(error) => error,
    };
    match error {
        ForgeError::Scxml(refused) => match *refused {
            ScxmlSemanticError::StaticDatamodelRule {
                construct,
                datamodel,
                rule,
                observed,
                ..
            } => Rule {
                construct,
                datamodel,
                rule,
                observed: observed.unwrap_or_default(),
            },
            other => panic!("refused as something other than a static rule: {other:?}"),
        },
        other => panic!("refused by something other than the static data model: {other:?}"),
    }
}

/// The rule the document whose state carries `state` is refused by.
fn refused(state: &str) -> Rule {
    refused_text(&document(state))
}

/// Every close of a link `m` writes, in the order it is written.
fn closes(m: &SCXMLModel) -> Vec<Action> {
    let mut found = Vec::new();
    for block in m.content_blocks_in_document_order() {
        for action in block.actions() {
            action.walk(&mut |action| {
                if action.action_type == ACTION_TYPE {
                    found.push(action.clone());
                }
            });
        }
    }
    found
}

/// A close of a link is read as a statement of its own: the handle it names
/// as its `location`, the link every instance of which it closes as its
/// `target`, and `armed` as it is written; each is bound to the link it
/// closes, and the link is one the machine tells its dialer of. Red if the
/// parser's arm for the element is taken out, an attribute is read into
/// another field, or `link_close::resolve` is not run where the document is
/// read.
#[test]
fn a_close_of_a_link_is_a_statement_bound_to_its_link() {
    assert_eq!(
        (ACTION_TYPE, ELEMENT),
        ("sce_link_close", "<sce:link-close>")
    );
    assert!(Action::TAGS.contains(&ACTION_TYPE));
    let m = keepalive();
    let written: Vec<(String, String, String, Option<usize>)> = closes(&m)
        .into_iter()
        .map(|action| {
            (
                action.location.clone(),
                action.target.clone(),
                action.armed.clone(),
                action.link_close,
            )
        })
        .collect();
    let kept = m.link_kind("kept").expect("the link is imported");
    assert_eq!(
        written,
        [
            (
                "peer".to_string(),
                String::new(),
                "discard".to_string(),
                Some(kept)
            ),
            (String::new(), "kept".to_string(), String::new(), Some(kept)),
        ]
    );
    let hows: Vec<CloseHow> = closes(&m).iter().map(CloseHow::of).collect();
    assert_eq!(hows, [CloseHow::Discarded, CloseHow::Asked]);
    assert_eq!(kinds_closed(&m).into_iter().collect::<Vec<_>>(), [kept]);
}

/// The handle of the event a transition takes names the instance too, where
/// every event of the transition carries a handle of one link. Red if the
/// judge stops asking the handle places of `crate::forge::link_handle`.
#[test]
fn the_handle_an_event_carries_names_the_instance_it_closes() {
    let m = read_beside(&document(&on(
        "kept.request",
        r#"<sce:link-close link="_event.data.link"/>"#,
    )))
    .unwrap_or_else(|e| panic!("the document parses: {e:?}"));
    let written = closes(&m);
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].link_close, m.link_kind("kept"));
}

/// A close names one instance by `link` or every instance by `every`, and
/// `armed` says `discard` where it is written. Red if the judge accepts a
/// close of neither, of both, or an `armed` of another value.
#[test]
fn a_close_names_one_instance_or_every_instance_and_no_other_armed() {
    let neither = refused(&on("go", "<sce:link-close/>"));
    assert_eq!(neither.construct, ELEMENT);
    assert_eq!(neither.datamodel, "sce-static");
    assert_eq!(neither.observed, "link-close");
    assert!(
        neither
            .rule
            .contains("names the instance it closes by link"),
        "{}",
        neither.rule
    );

    let both = refused(&on("go", r#"<sce:link-close link="peer" every="kept"/>"#));
    assert_eq!(both.construct, ELEMENT);
    assert_eq!(both.observed, "kept");
    assert!(both.rule.contains("and not both"), "{}", both.rule);

    let armed = refused(&on("go", r#"<sce:link-close link="peer" armed="later"/>"#));
    assert_eq!(armed.construct, ELEMENT);
    assert_eq!(armed.observed, "later");
    assert!(armed.rule.contains("armed says discard"), "{}", armed.rule);
}

/// `link` is a handle place and `every` the alias of a link the document
/// imports. Red if a close of a variable of another type, of the handle of an
/// event that carries none, or of a link the document does not import is
/// bound to anything.
#[test]
fn a_close_names_a_handle_of_a_link_or_a_link_the_document_imports() {
    let variable = refused(&on("go", r#"<sce:link-close link="count"/>"#));
    assert_eq!(variable.construct, ELEMENT);
    assert_eq!(variable.observed, "count");

    let carried = refused(&on("go", r#"<sce:link-close link="_event.data.link"/>"#));
    assert_eq!(carried.construct, ELEMENT);
    assert_eq!(carried.observed, "_event.data.link");

    let alias = refused(&on("go", r#"<sce:link-close every="lost"/>"#));
    assert_eq!(alias.construct, ELEMENT);
    assert_eq!(alias.observed, "lost");
    assert!(alias.rule.contains("it imports kept"), "{}", alias.rule);
}

/// A handle of a link the document does not import names no table: the
/// variable that would hold one is refused where it is declared, naming the
/// links the document imports, so no close of it is ever bound to a link.
/// Red if the parser takes the alias of a handle type on trust.
#[test]
fn a_close_of_a_handle_of_a_link_the_document_does_not_import_is_refused() {
    let text = document(&on("go", r#"<sce:link-close link="gone"/>"#)).replacen(
        r#"<data id="count""#,
        r#"<data id="gone" sce:type="link:lost"/>
    <data id="count""#,
        1,
    );
    assert!(text.contains("link:lost"), "{text}");
    let rule = refused_text(&text);
    assert_eq!(rule.datamodel, "sce-static");
    assert_eq!(rule.observed, "link:lost");
    assert!(
        rule.rule.contains("'lost' names none; it imports kept"),
        "{}",
        rule.rule
    );
}

/// A close of a link exists only under `datamodel="sce-static"`. Red if the
/// parser reads the statement under a data model whose values are not typed.
#[test]
fn a_close_of_a_link_under_another_data_model_is_refused() {
    let text = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="ecmascript" name="keeper" initial="s0">
  <state id="s0"><onentry><sce:link-close every="kept"/></onentry></state>
</scxml>"#;
    let rule = refused_text(text);
    assert_eq!(rule.construct, ELEMENT);
    assert_eq!(rule.datamodel, "ecmascript");
    assert_eq!(rule.observed, "link-close");
    assert!(
        rule.rule.contains("only under datamodel=\"sce-static\""),
        "{}",
        rule.rule
    );
}

/// The page writes each close as the document does and reads it back: the
/// close of one instance that keeps what it armed as one line, any other as a
/// block of its attributes. Red if the renderer or its reader drops an
/// attribute, or reads the one-line form as another statement.
#[test]
fn the_page_writes_each_close_and_reads_it_back() {
    let m = keepalive();
    let page = sce_build::forge::pseudo::render(&ForgeDocument::Statechart(Box::new(m.clone())))
        .expect("the document renders");
    assert!(page.contains("link-close:"), "{page}");
    assert!(page.contains("every kept"), "{page}");
    assert!(page.contains("armed discard"), "{page}");
    let back = match sce_build::forge::unpseudo::parse(&page).expect("the page reads back") {
        ForgeDocument::Statechart(back) => *back,
        other => panic!("the page read back as {:?}", other.kind()),
    };
    let fields = |m: &SCXMLModel| -> Vec<(String, String, String)> {
        closes(m)
            .into_iter()
            .map(|action| (action.location, action.target, action.armed))
            .collect()
    };
    assert_eq!(fields(&back), fields(&m));

    let one = read_beside(&document(&on(
        "kept.request",
        r#"<sce:link-close link="_event.data.link"/>"#,
    )))
    .unwrap_or_else(|e| panic!("the document parses: {e:?}"));
    let page = sce_build::forge::pseudo::render(&ForgeDocument::Statechart(Box::new(one.clone())))
        .expect("the document renders");
    assert!(page.contains("link-close _event.data.link"), "{page}");
    let back = match sce_build::forge::unpseudo::parse(&page).expect("the page reads back") {
        ForgeDocument::Statechart(back) => *back,
        other => panic!("the page read back as {:?}", other.kind()),
    };
    assert_eq!(fields(&back), fields(&one));
}

/// The statechart `m`, as the Rust lane writes it, or its refusal.
fn rust_of(mut m: SCXMLModel) -> Result<String, Box<GenerateError>> {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    sce_build::generator::generate(
        &m,
        &sce_build::find_template_dir_for(sce_build::generator::Language::Rust),
        false,
    )
    .map_err(Box::new)
}

/// The statechart `m`, as the C11 lane writes it from the tree of every
/// lane's templates, its header and its source one after the other, or its
/// refusal.
fn c11_of(mut m: SCXMLModel) -> Result<String, Box<GenerateError>> {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    let stem = m.name.clone();
    let output = sce_build::generator::generate_c11(
        &m,
        &repository().join("tools/codegen/templates"),
        &stem,
        None,
    )?;
    Ok(output
        .files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n"))
}

/// The text with each run of white space as one space, so a statement is
/// found however its lines are broken.
fn flat(text: String) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The Rust machine's type of the link closes through the engine's table,
/// one instance by its handle and every instance by none, and a send over an
/// instance asked closed is refused as stale. Red if the lowering drops the
/// reason, hands a close of every instance a handle, or the template stops
/// writing the type's `close`.
#[test]
fn the_rust_lane_asks_the_engine_s_table_to_close() {
    let rust =
        flat(rust_of(keepalive()).unwrap_or_else(|e| panic!("the Rust lane writes it: {e}")));
    assert!(
        rust.contains("fn close( engine: &mut ::sce_rust_runtime::EngineState<"),
        "the link's type closes"
    );
    assert!(
        rust.contains(
            "::core::option::Option::Some(link) => engine.ask_link_close::<Self>(link, reason),"
        ),
        "one instance by its handle"
    );
    assert!(
        rust.contains(
            "::core::option::Option::None => engine.ask_every_link_close::<Self>(reason),"
        ),
        "every instance by none"
    );
    assert!(
        rust.contains(
            "LinkEventsKeepaliveLinkKept::close(engine, ::core::option::Option::None, \
             ::sce_rust_runtime::contract::CloseAsk::Asked)"
        ),
        "the request closes every instance once what each armed is taken"
    );
    assert!(
        rust.contains("::sce_rust_runtime::contract::CloseAsk::Discarded)"),
        "the failed send closes its instance at once"
    );
}

/// The C11 machine keeps how it asked each instance closed, asks through its
/// function of the link, tells the dialer, refuses a send over an asked
/// instance and completes the ask by the host's close. Red if the table
/// forgets the ask, a send over an asked instance reaches the sender, or the
/// host's close carries the host's cause in place of the machine's reason.
#[test]
fn the_c11_lane_asks_the_machine_s_table_to_close() {
    let c11 = flat(c11_of(keepalive()).unwrap_or_else(|e| panic!("the C11 lane writes it: {e}")));
    assert!(
        c11.contains("sce_link_close_ask_t kept_asked[4];"),
        "how each entry was asked"
    );
    assert!(
        c11.contains("_link_close_kept(sm, NULL, SCE_LINK_ASKED)) { return; }"),
        "the request closes every instance"
    );
    assert!(
        c11.contains("_link_close_kept(sm, &sce_instance, SCE_LINK_DISCARDED)) { return; } }"),
        "the failed send closes its instance at once"
    );
    assert!(
        c11.contains("told.kind = SCE_LINK_DIALER_ASK;"),
        "the dialer is told"
    );
    assert!(
        c11.contains("sm->links.kept_asked[instance.slot] != SCE_LINK_UNASKED"),
        "a send over an asked instance is refused"
    );
    assert!(
        c11.contains("post_link_closed(sm, 0u, sce_link_close_ask_reason(asked));"),
        "the host's close carries the machine's reason"
    );
    assert!(
        c11.contains("_register_link_dialer_kept("),
        "a host registers a dialer for a link the machine closes and does not dial"
    );
}

/// A lane whose machine keeps no table of a link's instances refuses the
/// document that closes one by the link it imports, and only Rust, C++ and
/// C11 keep one (docs/adr/0233, D4). Red if a lane takes the document and
/// drops the close.
#[test]
fn a_lane_with_no_link_table_refuses_the_close_by_its_link() {
    use sce_build::generator::{serves_links, Language};
    let templates = repository().join("tools/codegen/templates");
    let m = keepalive();
    for (lane, refused) in [
        (
            "go",
            sce_build::generator::generate_go(&m, &templates).err(),
        ),
        (
            "swift",
            sce_build::generator::generate_swift(&m, &templates).err(),
        ),
        (
            "python",
            sce_build::generator::generate_python(&m, &templates).err(),
        ),
    ] {
        match refused {
            Some(GenerateError::UnsupportedFeature { detail, .. }) => assert!(
                detail.contains("keeps no such table")
                    && detail.contains("<sce:import kind=\"link\" as=\"kept\">"),
                "{lane}: {detail}"
            ),
            other => panic!("{lane} refuses the link by name, not {other:?}"),
        }
    }
    let serving: Vec<Language> = Language::ALL
        .iter()
        .copied()
        .filter(|&language| serves_links(language))
        .collect();
    assert_eq!(serving, vec![Language::Rust, Language::Cpp, Language::C11]);
}
