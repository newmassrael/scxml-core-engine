// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The links a statechart imports and the dials it asks for (docs/adr/0111,
//! D1, as amended 2026-12-06), as its datamodel and its statements see them.
//!
//! A link the document imports (`<sce:import kind="link">`) is a kind of
//! instance the machine keeps a table of. What follows from it is here:
//!
//! - **Its table** ([`read_kinds`]). The link document declares the table's
//!   bound (`<sce:instances capacity>`), the event the host's own open of an
//!   instance posts (`<sce:opened event>`) and the event its close posts
//!   (`<sce:closed event>`), read where the imports are read; and the names
//!   of the endpoints its host accepts instances on (`<sce:listeners>`), one
//!   of which each open the host makes names.
//! - **The records it is typed by** ([`derive_imports`]). A handle is the
//!   record `sce:std/collection/slot_index.scxml`, an open carries
//!   `sce:std/link/opened.scxml`, a failed dial `sce:std/link/dial_failed.scxml`
//!   and a close `sce:std/link/closed.scxml`, so a document that imports a link
//!   imports all four, under the alias its own import gives where it writes one;
//!   and `sce:std/link/link_refusal.scxml` beside them where a link it imports
//!   posts its refusals (`<sce:refused event>`, D2), and
//!   `sce:std/link/backpressure.scxml` where one signals its backpressure
//!   (`<sce:backpressure event>`, D2).
//! - **A dial** ([`read`], [`resolve`]). `<invoke type="sce:link-dial"
//!   sce:link="<alias>">` asks the host to reach one locator by the link the
//!   alias names; its completion `done.invoke.<id>` carries the record
//!   `opened` and its failure `error.invoke.<id>` the record `dial_failed`,
//!   bound to each event's name as a host-run completion is bound to its
//!   result.
//! - **What a statement may do with a handle** ([`check`]). A handle is
//!   written whole, and only from a handle of its link or from the
//!   `_event.data.link` of an event that carries one of its link; and the
//!   `_event.data.link` of such an event is stored only where a handle of that
//!   link is held.
//! - **An open some transition claims** ([`refuse_untaken_opens`]). The
//!   event a link's host posts for an instance it opens on its own is taken by
//!   a transition of the machine, or every such instance is closed as
//!   unclaimed when it opens.

use std::path::Path;

use crate::event_descriptor::attribute_matches;
use crate::forge::error::{ForgeError, ImportError, Located, SourceLocation, ValidationError};
use crate::forge::model::{BackpressurePolicy, ForgeDocument, ForgeKind, SCE_NAMESPACE};
use crate::model::{
    Action, Datamodel, LinkKind, SCXMLModel, LINK_BACKPRESSURE_SRC, LINK_CLOSED_SRC,
    LINK_DIAL_FAILED_SRC, LINK_OPENED_SRC, LINK_REFUSAL_SRC, SLOT_INDEX_SRC,
};
use crate::scxml_semantic::ScxmlSemanticError;

/// The reserved type of a dial: SCE's, served by the host through a
/// registration of its own per link kind.
pub const LINK_DIAL_TYPE: &str = "sce:link-dial";

/// The `sce:` attribute a dial names the link it dials by.
const LINK_ATTRIBUTE: &str = "link";

/// The `<param>` that hands a dial the one locator it reaches.
pub const LOCATOR_PARAM: &str = "locator";

/// The prefix of a host-run invocation's completion.
pub(crate) const DONE_PREFIX: &str = "done.invoke.";

/// The prefix of a host-run invocation's failure.
pub(crate) const ERROR_PREFIX: &str = "error.invoke.";

/// The handle an event of a link's table carries, as an expression of the
/// event's data reads it.
pub(crate) const OPENED_HANDLE: &str = "_event.data.link";

/// The attributes of the W3C `<invoke>` a dial does not write: the link it
/// dials is `sce:link`'s, the locator its `<param>`'s, and its type fixed.
const UNWRITTEN_ATTRIBUTES: &[&str] = &[
    "src",
    "srcexpr",
    "typeexpr",
    "idlocation",
    "namelist",
    "autoforward",
];

/// What `<invoke type="sce:link-dial" sce:link="<alias>">` names, read where
/// the invocation is written ([`read`]) and judged where the imports resolve
/// ([`resolve`]). Kept boxed on the invoke
/// (`crate::model::UnsupportedInvokeInfo::link_dial`).
#[derive(Debug, Clone, Default)]
pub struct LinkDialInvoke {
    /// The alias of the imported link the dial reaches an instance of.
    pub link: String,
    /// Where `sce:link` is written, where a refusal of what it names is placed.
    pub link_at: Option<SourceLocation>,
}

/// `<invoke type="t">` as a refusal names it, with its id where it has one.
fn construct(node: &roxmltree::Node, invoke_type: &str) -> String {
    match node.attribute("id") {
        Some(id) => format!("<invoke type=\"{invoke_type}\" id=\"{id}\">"),
        None => format!("<invoke type=\"{invoke_type}\">"),
    }
}

/// Read `sce:link` from the `<invoke>` `node` of type `invoke_type`, and refuse
/// the shapes a dial cannot have where they are written
/// (`validation/link-dial-invoke`): `sce:link` on an invocation of another
/// type; a dial with no `sce:link`, with no `id` (its completion, its failure
/// and the entries the build generates for it are named after it), that
/// writes a `src`, a `srcexpr`, a `typeexpr`, an `idlocation`, a `namelist`,
/// an `autoforward` or a `sce:result`, a `<content>` or a `<finalize>`, or that
/// hands no `locator` or two. `None` for an invocation of another type that
/// names no link. What `sce:link` names is judged where the imports resolve.
pub fn read(
    node: &roxmltree::Node,
    invoke_type: &str,
    diag_label: &str,
) -> Result<Option<LinkDialInvoke>, Located<ForgeError>> {
    let link = crate::sce_attr::attribute(node, LINK_ATTRIBUTE);
    let refuse_on = |at: &roxmltree::Node, observed: &str, detail: String| {
        crate::forge::parser::located(
            at,
            diag_label,
            ValidationError::LinkDialInvoke {
                construct: construct(node, invoke_type),
                observed: observed.to_string(),
                detail,
            },
        )
    };
    if invoke_type != LINK_DIAL_TYPE {
        let Some(attribute) = link else {
            return Ok(None);
        };
        let typed_as = if invoke_type.is_empty() {
            "names no type".to_string()
        } else {
            format!("is of type \"{invoke_type}\"")
        };
        return Err(refuse_on(
            node,
            attribute.value(),
            format!(
                "sce:link names the link a dial of type \"{LINK_DIAL_TYPE}\" reaches an \
                 instance of, and this <invoke> {typed_as}: write type=\"{LINK_DIAL_TYPE}\""
            ),
        ));
    }
    let Some(attribute) = link else {
        return Err(refuse_on(
            node,
            LINK_DIAL_TYPE,
            "a dial names the link it reaches an instance of by sce:link=\"<alias>\", the alias \
             of an <sce:import kind=\"link\">, and this one names none"
                .to_string(),
        ));
    };
    let written = attribute.value().trim();
    if node.attribute("id").is_none() {
        return Err(refuse_on(
            node,
            written,
            "a dial has an id of its own: its completion is done.invoke.<id>, its failure \
             error.invoke.<id>, and the entries the build generates for it are named after it"
                .to_string(),
        ));
    }
    for &name in UNWRITTEN_ATTRIBUTES {
        if node.attribute(name).is_some() {
            return Err(refuse_on(
                node,
                name,
                format!(
                    "`{name}` is written, and a dial is the link sce:link names, reached at the \
                     locator its <param name=\"{LOCATOR_PARAM}\"> hands, and nothing else"
                ),
            ));
        }
    }
    if node.attribute((SCE_NAMESPACE, "result")).is_some() {
        return Err(refuse_on(
            node,
            "sce:result",
            "sce:result is written, and a dial completes with the record \
             sce:std/link/opened.scxml over its link, which holds nothing a host learned while \
             dialing"
                .to_string(),
        ));
    }
    let mut locators = 0usize;
    for child in node.children().filter(|child| {
        child.is_element() && child.tag_name().namespace() == Some(crate::model::SCXML_NAMESPACE)
    }) {
        let tag = child.tag_name().name();
        if matches!(tag, "content" | "finalize") {
            return Err(refuse_on(
                &child,
                tag,
                format!(
                    "a dial has no <{tag}>: what it hands the host is its <param>s, and its \
                     completion is taken by a transition, which keeps the handle or loses it"
                ),
            ));
        }
        if tag == "param" && child.attribute("name") == Some(LOCATOR_PARAM) {
            locators += 1;
            if locators > 1 {
                return Err(refuse_on(
                    &child,
                    LOCATOR_PARAM,
                    "a dial reaches one locator, and this one is handed two: a plan of locators \
                     is the document's, one dial for each"
                        .to_string(),
                ));
            }
        }
    }
    if locators == 0 {
        return Err(refuse_on(
            node,
            written,
            format!(
                "a dial reaches the one locator its <param name=\"{LOCATOR_PARAM}\"> hands, and \
                 this one is handed none"
            ),
        ));
    }
    let pos = node.document().text_pos_at(attribute.range_value().start);
    Ok(Some(LinkDialInvoke {
        link: written.to_string(),
        link_at: Some(SourceLocation {
            file: crate::parser::artifact_label(diag_label),
            line: Some(pos.row),
            col: Some(pos.col),
        }),
    }))
}

/// Import each record a link's table is typed by that the document's text does
/// not import (`crate::forge::host_handle::derive_import`), and, where a link
/// the document imports, read from the files beside it in `base_dir`, posts its
/// refusals or signals its backpressure (docs/adr/0111, D2), the record a
/// refusal carries or the one a signal does. Nothing for a document that
/// imports no link; a link that cannot be read adds nothing here and is refused
/// where the kinds are read ([`read_kinds`]).
pub fn derive_imports(model: &mut SCXMLModel, base_dir: Option<&Path>) {
    if !model
        .forge_imports
        .iter()
        .any(|import| import.kind == ForgeKind::Link)
    {
        return;
    }
    for (src, name) in [
        (SLOT_INDEX_SRC, "slot_index"),
        (LINK_OPENED_SRC, "opened"),
        (LINK_DIAL_FAILED_SRC, "dial_failed"),
        (LINK_CLOSED_SRC, "closed"),
    ] {
        crate::forge::host_handle::derive_import(model, src, name);
    }
    let Some(dir) = base_dir else {
        return;
    };
    let (mut posts_refusals, mut signals) = (false, false);
    for import in model
        .forge_imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Link)
    {
        let read = crate::forge::import_source::imported(dir, import)
            .ok()
            .and_then(|imported| imported.parsed);
        if let Some(ForgeDocument::Link(link)) = read.map(|parsed| parsed.document) {
            posts_refusals |= link.instances.refused.is_some();
            signals |= link.instances.backpressure_event.is_some();
        }
    }
    if posts_refusals {
        crate::forge::host_handle::derive_import(model, LINK_REFUSAL_SRC, "link_refusal");
    }
    if signals {
        crate::forge::host_handle::derive_import(model, LINK_BACKPRESSURE_SRC, "backpressure");
    }
}

/// Read each link `model` imports, from the files beside it in `base_dir`, into
/// [`SCXMLModel::link_kinds`], and make the events its table posts events of
/// the machine. Refused at the import: a link under any data model but
/// `sce-static` (`scxml/static-datamodel-rule`), a file that is no link, a link
/// that declares no `<sce:instances>` (`validation/missing-element`), and an
/// event that two kinds post, or a kind and a host handle's end
/// (`validation/duplicate-id`).
pub fn read_kinds(
    model: &mut SCXMLModel,
    base_dir: &Path,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    let mut kinds: Vec<LinkKind> = Vec::new();
    for import in model
        .forge_imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Link)
    {
        let at_the_import = |error: ForgeError| Located::new(error, diag_label, import.line, None);
        if model.datamodel != Datamodel::SceStatic {
            return Err(at_the_import(
                ScxmlSemanticError::StaticDatamodelRule {
                    construct: format!("<sce:import kind=\"link\" as=\"{}\">", import.alias),
                    datamodel: model.datamodel.as_str().to_string(),
                    rule: "a statechart imports a link only under datamodel=\"sce-static\": an \
                           instance's handle is a value of the record \
                           sce:std/collection/slot_index.scxml and the events of its table carry \
                           records, which need every value typed (docs/adr/0111, D1)"
                        .to_string(),
                    state: String::new(),
                    observed: Some(import.alias.clone()),
                }
                .into(),
            ));
        }
        let unread = |error: ImportError| Located::new(error.into(), diag_label, import.line, None);
        let Some(parsed) = crate::forge::import_source::imported(base_dir, import)
            .map_err(|failure| failure.located(unread))?
            .parsed
        else {
            return Err(at_the_import(
                ImportError::NotForge {
                    src: import.src.clone(),
                }
                .into(),
            ));
        };
        let actual = parsed.document.kind();
        let ForgeDocument::Link(link) = parsed.document else {
            return Err(at_the_import(
                ImportError::KindMismatch {
                    src: import.src.clone(),
                    declared: import.kind.to_string(),
                    actual: actual.to_string(),
                }
                .into(),
            ));
        };
        let Some(capacity) = link.instances.capacity else {
            return Err(at_the_import(
                ValidationError::MissingElement {
                    kind: ForgeKind::Link,
                    element: "sce:instances".to_string(),
                }
                .into(),
            ));
        };
        // The link's own imports resolve against the directory its document is
        // read from.
        let link_dir = crate::forge::stdlib::resolve(base_dir, &import.src)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let kind = LinkKind {
            alias: import.alias.clone(),
            link: link.name.clone(),
            capacity,
            opened: link.instances.opened.clone(),
            closed: link.instances.closed.clone(),
            listeners: link.instances.listeners.clone(),
            refused: link.instances.refused.clone(),
            refusal_codecs: Vec::new(),
            backpressure_event: link.instances.backpressure_event.clone(),
            blocks: link.backpressure == BackpressurePolicy::Block,
            refusal_closes: crate::forge::link_rows::refusal_closes(
                &link,
                &link_dir,
                &parsed.imports,
            ),
            rows: Vec::new(),
            lent_rows: Vec::new(),
            frames_pool: None,
            frames_shared: false,
            framer: String::new(),
            transmit: crate::forge::link_rows::send_side(&link, &link_dir, &parsed.imports),
            line: import.line,
        };
        for event in kind.table_events() {
            let posted_twice = kinds
                .iter()
                .any(|other| other.table_events().any(|posted| posted == event))
                || model
                    .host_handles
                    .iter()
                    .any(|handle| handle.end_events().any(|end| end == event));
            if posted_twice {
                return Err(at_the_import(
                    ValidationError::DuplicateId {
                        kind: ForgeKind::Statechart,
                        what: "event a link's table posts (docs/adr/0111, D1)".to_string(),
                        id: event.to_string(),
                    }
                    .into(),
                ));
            }
        }
        kinds.push(kind);
    }
    let posted: Vec<String> = kinds
        .iter()
        .flat_map(|kind| kind.table_events().map(str::to_string))
        .collect();
    model.events.extend(posted);
    model.link_kinds = kinds;
    Ok(())
}

/// Judge what each dial of `model` names against the links it imports, and
/// bind the events of each link's table to the records they carry, read with
/// the document's other imports: a dial's `done.invoke.<id>` and a kind's
/// `opened` carry `opened`, a dial's `error.invoke.<id>` carries
/// `dial_failed`, and a kind's `closed` carries `closed`, each under the
/// event's own name. The `opened` of a kind whose link names its listeners is
/// left to [`crate::forge::link_rows::type_rows`], which binds it to the
/// record that carries the listener too. A dial whose `sce:link` names no
/// imported link is refused at it (`validation/link-dial-invoke`); an event an
/// imported schema of another record already types is refused where the event
/// is named: its data would be two records.
pub fn resolve(model: &mut SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    let mut wanted: Vec<(String, &'static str, Option<SourceLocation>)> = Vec::new();
    for (info, dial) in model.link_dials() {
        if model.link_kind(&dial.link).is_none() {
            let imported: Vec<&str> = model
                .link_kinds
                .iter()
                .map(|kind| kind.alias.as_str())
                .collect();
            return Err(located(
                dial.link_at.as_ref(),
                diag_label,
                ValidationError::LinkDialInvoke {
                    construct: format!(
                        "<invoke type=\"{LINK_DIAL_TYPE}\" id=\"{}\">",
                        info.base.invoke_id
                    ),
                    observed: dial.link.clone(),
                    detail: format!(
                        "sce:link names a link this document imports, and '{}' names none; {}",
                        dial.link,
                        if imported.is_empty() {
                            "it imports none".to_string()
                        } else {
                            format!("it imports {}", imported.join(", "))
                        }
                    ),
                },
            ));
        }
        let at = info.base.source_location.clone();
        wanted.push((
            format!("{DONE_PREFIX}{}", info.base.invoke_id),
            LINK_OPENED_SRC,
            at.clone(),
        ));
        wanted.push((
            format!("{ERROR_PREFIX}{}", info.base.invoke_id),
            LINK_DIAL_FAILED_SRC,
            at,
        ));
    }
    for kind in &model.link_kinds {
        let at = kind.line.map(|line| SourceLocation {
            file: crate::parser::artifact_label(diag_label),
            line: Some(line),
            col: None,
        });
        // The open of a link that names its listeners carries the listener
        // beside the standard record's fields: a record of the link's own,
        // bound where its rows are typed
        // ([`crate::forge::link_rows::type_rows`]).
        if let Some(opened) = kind.opened.as_ref().filter(|_| kind.listeners.is_empty()) {
            wanted.push((opened.clone(), LINK_OPENED_SRC, at.clone()));
        }
        if let Some(closed) = &kind.closed {
            wanted.push((closed.clone(), LINK_CLOSED_SRC, at));
        }
    }
    let mut bound = Vec::new();
    for (event, src, at) in wanted {
        let Some(schema) = model
            .host_handle_record(src)
            .and_then(|alias| model.imported_records.get(alias))
        else {
            continue;
        };
        if let Some(other) = model
            .imported_event_schemas
            .get(&event)
            .filter(|other| other.name != schema.name)
        {
            return Err(located(
                at.as_ref(),
                diag_label,
                ValidationError::DuplicateId {
                    kind: ForgeKind::Statechart,
                    what: format!(
                        "typing of an event a link's table posts, already of the imported \
                         schema {}, and carrying the record {src} (docs/adr/0111, D1)",
                        other.name
                    ),
                    id: event.clone(),
                },
            ));
        }
        let mut typed = schema.clone();
        typed.event_name = event.clone();
        bound.push((event, typed));
    }
    model.imported_event_schemas.extend(bound);
    Ok(())
}

/// Whether a transition of `model`, in any state, takes `event` by any of its
/// descriptors, a prefix and `*` included: what [`refuse_untaken_opens`] asks
/// of a link's open, and what the product of a deployment asks of each event
/// a link a member imports posts, which arrives at the member only where it
/// is taken (docs/adr/0214, the amendment of 2026-12-09).
pub fn taken(model: &SCXMLModel, event: &str) -> bool {
    model.states.values().any(|state| {
        state
            .transitions
            .iter()
            .any(|transition| attribute_matches(&transition.event, event))
    })
}

/// Refuse each link `model` imports whose `<sce:opened>` event no transition
/// of the machine takes, by any of its descriptors, a prefix and `*`
/// included, in any state (`validation/link-opened-untaken`, at the link's
/// import). The open is the handle event of an instance the host opens on its
/// own: the table's one copy of the instance's handle comes with it, and a
/// handle event no transition takes closes its instance as unclaimed
/// (`docs/formal/LinkChannel.tla`, `Unclaim`). With no transition that could
/// take it, every instance the host opens is closed the moment it opens.
///
/// Which state is active when an open arrives is not decided here: a
/// transition in a state the machine is not in leaves that open unclaimed,
/// which is a question of the machine's run, not of its text. A dial's
/// completion is not judged so: the machine asks for a dial in a state of its
/// choosing, and one whose completion it lets go untaken is an instance it
/// chose to have closed.
pub fn refuse_untaken_opens(
    model: &SCXMLModel,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    for kind in &model.link_kinds {
        let Some(opened) = kind.opened.as_deref() else {
            continue;
        };
        if !taken(model, opened) {
            return Err(Located::new(
                ValidationError::LinkOpenedUntaken {
                    construct: format!("<sce:import kind=\"link\" as=\"{}\">", kind.alias),
                    event: opened.to_string(),
                    link: kind.link.clone(),
                }
                .into(),
                diag_label,
                kind.line,
                None,
            ));
        }
    }
    Ok(())
}

/// Hold each statement to what a link's handle admits:
///
/// - a handle variable is written whole: an `<assign>` to one of its fields
///   would name an instance the machine's table never minted;
/// - an `<assign>` to a handle variable of a link takes a handle variable of
///   that link, or, in a transition every event of which carries a handle of
///   that link, its `_event.data.link`, and nothing else;
/// - the `_event.data.link` of such a transition is stored only in a handle
///   variable of that link.
///
/// Each is `scxml/static-datamodel-rule`, where the statement is written.
pub fn check(model: &SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    let held: std::collections::BTreeMap<&str, &str> = model
        .link_variables()
        .map(|(var, alias)| (var.id.as_str(), alias))
        .collect();
    let dials = model.link_dials().next().is_some();
    if held.is_empty() && model.link_kinds.is_empty() && !dials {
        return Ok(());
    }
    for block in model.content_blocks_in_document_order() {
        // The link each event of the transition carries a handle of, where
        // the content is a transition's: what its `_event.data.link` is a
        // handle of. `None` for an event that carries none.
        let carried: Vec<(&str, Option<&str>)> = block
            .transition()
            .map(|transition| {
                transition
                    .event
                    .split_whitespace()
                    .map(|event| {
                        (
                            event,
                            model
                                .link_carried_by(event)
                                .map(|kind| model.link_kinds[kind].alias.as_str()),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut refusal = None;
        for action in block.actions() {
            action.walk(&mut |action| {
                if refusal.is_none() {
                    refusal = statement(action, &held, &carried, model.datamodel);
                }
            });
        }
        if let Some((action, error)) = refusal {
            return Err(Located::new(
                error.into(),
                diag_label,
                action.source_location.as_ref().and_then(|l| l.line),
                action.source_location.as_ref().and_then(|l| l.col),
            ));
        }
    }
    Ok(())
}

/// The refusal of `action`, where it breaks a rule [`check`] holds it to.
fn statement<'a>(
    action: &'a Action,
    held: &std::collections::BTreeMap<&str, &str>,
    carried: &[(&str, Option<&str>)],
    datamodel: Datamodel,
) -> Option<(&'a Action, ScxmlSemanticError)> {
    if action.action_type != "assign" {
        return None;
    }
    let location = action.location.trim();
    let expr = action.expr.trim();
    let refused = |observed: &str, rule: String| {
        Some((
            action,
            ScxmlSemanticError::StaticDatamodelRule {
                construct: format!("<assign location=\"{location}\">"),
                datamodel: datamodel.as_str().to_string(),
                rule,
                state: String::new(),
                observed: Some(observed.to_string()),
            },
        ))
    };
    // A field of a handle variable: the place's head is the variable.
    if let Some((head, _)) = location.split_once('.') {
        if held.contains_key(head.trim()) {
            return refused(
                location,
                "a link's handle is written whole, by a handle the machine's link table \
                 minted: its fields name an entry of the table, which a statement does not make \
                 (docs/adr/0111, D1)"
                    .to_string(),
            );
        }
    }
    if let Some(&alias) = held.get(location) {
        if let Some(&from) = held.get(expr) {
            if from == alias {
                return None;
            }
            return refused(
                expr,
                format!(
                    "`{expr}` holds a handle of the link {from}, and `{location}` one of the \
                     link {alias} (docs/adr/0111, D1)"
                ),
            );
        }
        if expr == OPENED_HANDLE && !carried.is_empty() {
            if let Some((event, other)) = carried.iter().find(|(_, link)| *link != Some(alias)) {
                return refused(
                    expr,
                    match other {
                        Some(other) => format!(
                            "the event {event} carries a handle of the link {other}, and \
                             `{location}` holds one of the link {alias} (docs/adr/0111, D1)"
                        ),
                        None => format!(
                            "the event {event} carries no handle of a link, and `{location}` \
                             holds one of the link {alias} (docs/adr/0111, D1)"
                        ),
                    },
                );
            }
            return None;
        }
        return refused(
            expr,
            format!(
                "a handle of the link {alias} is copied from a handle variable of that link, or \
                 from the {OPENED_HANDLE} of an event that carries one, and nothing else: the \
                 machine's link table mints every handle (docs/adr/0111, D1)"
            ),
        );
    }
    if expr == OPENED_HANDLE {
        if let Some((event, Some(link))) = carried.iter().find(|(_, link)| link.is_some()) {
            return refused(
                location,
                format!(
                    "the event {event} carries a handle of the link {link}, which is stored only \
                     in a variable of the type link:{link} (docs/adr/0111, D1)"
                ),
            );
        }
    }
    None
}

/// One link a machine imports, as a lane's template writes the table of its
/// instances (docs/adr/0111, D1).
#[derive(Debug, Clone, serde::Serialize)]
pub struct LinkKindContext {
    /// The alias the document imports it as.
    pub alias: String,
    /// Its position among the links the document imports.
    pub index: usize,
    /// The entries of its table.
    pub capacity: u32,
    /// The event the host's own open of an instance posts, if any.
    pub opened: Option<String>,
    /// The event an instance's close posts, if any.
    pub closed: Option<String>,
    /// The enum of the link's listeners as the lane's machine declares it,
    /// which the host's open of an instance names one by; none for a link
    /// that names none.
    pub listener: Option<LinkListenerContext>,
    /// The name the lane gives what the host names the link by: a Rust type,
    /// or the suffix of a C11 function.
    pub name: String,
    /// What the lane's machine writes to send over the link, where a
    /// statement of the document does (`<send type="sce:link">`,
    /// docs/adr/0111, D3); none for a link the document sends nothing over.
    pub sends: Option<LinkSendContext>,
}

/// The transmit side of a link a document sends over, as a lane's template
/// writes the sender its host registers and what a failed send raises
/// (docs/adr/0111, D3, as amended 2026-12-08).
#[derive(Debug, Clone, serde::Serialize)]
pub struct LinkSendContext {
    /// What the lane names the link's own types by, the prefix each of them
    /// carries: the sibling path of its Rust module with the link's name.
    pub link: String,
    /// The link names a transmit pool, so a send of it can find no free slot.
    pub pooled: bool,
}

/// The listeners of a link, as a lane's template writes the open of an
/// instance that names one (docs/adr/0111, D1, as amended 2026-12-08).
#[derive(Debug, Clone, serde::Serialize)]
pub struct LinkListenerContext {
    /// The machine's own type of the enum of the listeners, the type a
    /// transition reads the listener of an open in.
    pub ty: String,
    /// The lane's expression for the name the link declares for the value
    /// `listener` of [`Self::ty`], which the event of the open carries it as.
    pub name: String,
    /// The bytes of the longest name, which a lane that writes the record of
    /// an open into a buffer of its own sizes it by.
    pub longest: usize,
}

/// A dial a machine asks for, as a lane's template writes it: its
/// `<invoke>`'s id and the position of the link it dials.
#[derive(Debug, Clone, serde::Serialize)]
pub struct LinkDialContext {
    /// The `<invoke>`'s id.
    pub id: String,
    /// The position of its link among the links the document imports.
    pub kind: usize,
}

/// The table of a machine's links, as a lane's template writes it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct LinkTableContext {
    /// Each link the document imports, in the order it imports them.
    pub kinds: Vec<LinkKindContext>,
    /// Each dial the document asks for, in document order.
    pub dials: Vec<LinkDialContext>,
}

/// The type a Rust machine names the link it imports as `alias` by, under
/// which its host registers the link's dialer and its sender and hands the
/// table its instances.
pub fn rust_kind_type(machine: &str, alias: &str) -> String {
    format!(
        "{machine}Link{}",
        crate::filters::to_pascal_case(alias.to_string())
    )
}

/// The table of `model`'s links as `lane` writes it, each link named by
/// `name` from its alias; none for a document that imports no link. Two links
/// whose aliases the lane names alike are refused by those names, since the
/// host could not tell them apart.
///
/// `static_enums` are the enums the machine's static lowering declared. The
/// enum of the listeners of a link that names them is one of those
/// ([`crate::forge::link_rows::listener_alias`]), so the host's open names a
/// listener by the type a transition reads it in; a link whose enum the lane
/// declared none for is refused by its name. `listener_name` is the lane's
/// expression for the name the enum document it is handed the name of
/// declares for the value `listener`. `link_types` is what the lane names the
/// own types of the link document it is handed the name of by
/// ([`LinkSendContext::link`]), asked of each link the document sends over.
pub fn table_context(
    model: &SCXMLModel,
    lane: &str,
    static_enums: &[crate::forge::static_lowering::StaticEnumType],
    name: impl Fn(&str) -> String,
    listener_name: impl Fn(&str) -> String,
    link_types: impl Fn(&str) -> String,
) -> Result<Option<LinkTableContext>, crate::forge::error::GenerateError> {
    if model.link_kinds.is_empty() {
        return Ok(None);
    }
    let sent_over = crate::forge::link_send::kinds_sent_over(model);
    let mut kinds: Vec<LinkKindContext> = Vec::with_capacity(model.link_kinds.len());
    for (index, kind) in model.link_kinds.iter().enumerate() {
        let listener = if kind.listeners.is_empty() {
            None
        } else {
            let held_as = crate::forge::link_rows::listener_alias(&kind.alias);
            let declared = static_enums
                .iter()
                .find(|held| held.alias == held_as)
                .ok_or_else(|| {
                    crate::forge::error::GenerateError::unsupported(format!(
                        "<sce:import kind=\"link\" as=\"{}\">: the link '{}' names its \
                         listeners (<sce:listeners>), and a {lane} machine declares no type \
                         for {held_as}, which its host's open of an instance names one by \
                         (docs/adr/0111, D1)",
                        kind.alias, kind.link
                    ))
                })?;
            let document = crate::forge::link_rows::listener_enum(&kind.link, &kind.listeners);
            Some(LinkListenerContext {
                ty: declared.ty.clone(),
                name: listener_name(&document.name),
                longest: kind.listeners.iter().map(String::len).max().unwrap_or(0),
            })
        };
        kinds.push(LinkKindContext {
            alias: kind.alias.clone(),
            index,
            capacity: kind.capacity,
            opened: kind.opened.clone(),
            closed: kind.closed.clone(),
            listener,
            name: name(&kind.alias),
            sends: sent_over.contains(&index).then(|| LinkSendContext {
                link: link_types(&kind.link),
                pooled: kind.transmit.pooled,
            }),
        });
    }
    for (at, kind) in kinds.iter().enumerate() {
        if let Some(other) = kinds[..at].iter().find(|other| other.name == kind.name) {
            return Err(crate::forge::error::GenerateError::unsupported(format!(
                "<sce:import kind=\"link\" as=\"{}\"> and <sce:import kind=\"link\" as=\"{}\">: \
                 a {lane} machine names both links {}, so its host could not tell them apart; \
                 import one under another alias (docs/adr/0111, D1)",
                other.alias, kind.alias, kind.name
            )));
        }
    }
    let dials = model
        .link_dials()
        .filter_map(|(info, dial)| {
            Some(LinkDialContext {
                id: info.base.invoke_id.clone(),
                kind: model.link_kind(&dial.link)?,
            })
        })
        .collect();
    Ok(Some(LinkTableContext { kinds, dials }))
}

fn located(
    at: Option<&SourceLocation>,
    diag_label: &str,
    error: ValidationError,
) -> Located<ForgeError> {
    Located::new(
        error.into(),
        diag_label,
        at.and_then(|l| l.line),
        at.and_then(|l| l.col),
    )
}
