// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The places that hold a link's handle (docs/adr/0111, D1, as amended
//! 2026-12-14), the one rule every statement that reads a handle is held to.
//!
//! A handle is the index of an entry of the table a machine keeps of the
//! instances of a link it imports, minted by the table and told to the machine
//! in an event. So a handle is read only where one is held:
//!
//! - **a variable** of the type `link:<alias>`;
//! - **a field of the event a transition takes**, `_event.data.<f>`, where
//!   every event the transition names carries a handle of one link in `f`:
//!   `link` of each event of the link's table (its open, a dial's completion,
//!   a row, a refusal, a backpressure signal), and each field an imported event
//!   schema types `link:<alias>` ([`bind_schema_links`]).
//!
//! An `<assign>` to a handle variable, `<send type="sce:link" targetexpr>`,
//! `<sce:link-close link>` and a `<param>` that gives a schema's link field
//! each name a place ([`Handles::named`]), so no statement makes a handle of
//! numbers. A schema's link field is a whole field's type
//! ([`WHOLE_FIELD_RULE`]), held as the record the table's handles are, which a
//! schema that imports a link holds whether its text imports it or not
//! ([`derive_schema_slot_import`]).

use std::collections::BTreeMap;
use std::path::Path;

use crate::forge::error::{ForgeError, Located};
use crate::forge::model::{ForgeDocument, ForgeImport, ForgeKind};
use crate::model::{Action, LinkKind, PairOrigin, SCXMLModel, SLOT_INDEX_SRC};
use crate::scxml_semantic::ScxmlSemanticError;

/// What a place that reads a field of the event a transition takes starts
/// with.
pub const EVENT_DATA: &str = "_event.data.";

/// Why a link's handle is a whole field's type and no part of another.
pub const WHOLE_FIELD_RULE: &str = "a link's handle is a whole field's type, \
     link:<alias>: a statement reads a handle only from a field of the event it \
     takes, so a handle inside an optional, a list, a map or a record is one no \
     statement may use (docs/adr/0111, amendment of 2026-12-14)";

/// The alias a schema holds the record of a handle by
/// (`sce:std/collection/slot_index.scxml`), of the imports its text writes,
/// each its kind, its `src` and its alias as written: the alias of the import
/// of that record where it writes one, and otherwise `slot_index`, or that
/// name with the first `_<n>` (from 2) no import of the document is aliased
/// by, as a statechart's derived import is named
/// (`crate::forge::host_handle::derive_import`).
pub fn slot_index_alias<'a>(
    imports: impl Iterator<Item = (&'a str, &'a str, &'a str)> + Clone,
) -> String {
    let schema = ForgeKind::EventSchema.as_attr();
    if let Some((_, _, alias)) = imports
        .clone()
        .find(|(kind, src, _)| *kind == schema && *src == SLOT_INDEX_SRC)
    {
        return alias.to_string();
    }
    let taken = |alias: &str| imports.clone().any(|(_, _, taken)| taken == alias);
    let mut alias = "slot_index".to_string();
    let mut n = 2;
    while taken(&alias) {
        alias = format!("slot_index_{n}");
        n += 1;
    }
    alias
}

/// Import the record of a handle into an event schema whose text imports a
/// link and not that record, under the alias [`slot_index_alias`] names: its
/// link fields are held in it. Nothing for a schema that imports no link, or
/// that imports the record itself.
pub fn derive_schema_slot_import(imports: &mut Vec<ForgeImport>) {
    let imports_a_link = imports.iter().any(|import| import.kind == ForgeKind::Link);
    let holds_the_record = imports
        .iter()
        .any(|import| import.kind == ForgeKind::EventSchema && import.src == SLOT_INDEX_SRC);
    if !imports_a_link || holds_the_record {
        return;
    }
    let alias = slot_index_alias(imports.iter().map(|import| {
        (
            import.kind.as_attr(),
            import.src.as_str(),
            import.alias.as_str(),
        )
    }));
    imports.push(ForgeImport {
        src: SLOT_INDEX_SRC.to_string(),
        kind: ForgeKind::EventSchema,
        alias,
        member: None,
        // Written by no element of the document, so no line places it.
        line: None,
        embed_dispatch: None,
        flag_binds: Vec::new(),
        arguments: Default::default(),
        presence: None,
        requires: None,
    });
}

/// Whether the type `written` names a link's handle inside another type: a
/// `link:` that begins no whole type, after a character that ends no name.
pub fn holds_link_type(written: &str) -> bool {
    let written = written.trim();
    let prefix = crate::model::LINK_TYPE_PREFIX;
    written.match_indices(prefix).any(|(at, _)| {
        at > 0
            && !written[..at]
                .chars()
                .next_back()
                .is_some_and(|before| before.is_ascii_alphanumeric() || before == '_')
    })
}

/// The field `written` reads of the data of the event a transition takes,
/// where it reads one whole: `f` of `_event.data.f`.
pub fn carried_field(written: &str) -> Option<&str> {
    let field = written.trim().strip_prefix(EVENT_DATA)?;
    (!field.is_empty() && field.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .then_some(field)
}

/// The fields of the data of `event` that carry a handle, each with the
/// position of its link in [`SCXMLModel::link_kinds`]: `link` of an event of
/// a link's table, and each link field of the schema that types it.
pub fn carried(model: &SCXMLModel, event: &str) -> Vec<(String, usize)> {
    let mut fields = Vec::new();
    if let Some(kind) = model.link_carried_by(event) {
        fields.push((crate::forge::link_rows::LINK_FIELD.to_string(), kind));
    }
    if let Some(linked) = model.link_fields.get(event) {
        fields.extend(linked.iter().cloned());
    }
    fields
}

/// One event a transition names, with the fields of its data that carry a
/// handle ([`carried`]). Content no transition holds is run for none.
pub type Carried = (String, Vec<(String, usize)>);

/// The kind of link the handle the field `field` of the event of `carried`
/// holds is of, where it holds one.
fn carried_in(carried: &Carried, field: &str) -> Option<usize> {
    carried
        .1
        .iter()
        .find(|(id, _)| id == field)
        .map(|(_, kind)| *kind)
}

/// The places of a document that hold a link's handle: each variable that
/// holds one, and each event a transition names that carries one, with the
/// position of its link in [`SCXMLModel::link_kinds`].
pub struct Handles {
    held: BTreeMap<String, usize>,
    carried: BTreeMap<String, Vec<(String, usize)>>,
}

impl Handles {
    /// Those of `model`.
    pub fn of(model: &SCXMLModel) -> Self {
        let held = model
            .link_variables()
            .filter_map(|(var, alias)| model.link_kind(alias).map(|kind| (var.id.clone(), kind)))
            .collect();
        let mut carried_by = BTreeMap::new();
        for block in model.content_blocks() {
            let Some(transition) = block.transition() else {
                continue;
            };
            for event in transition.event.split_whitespace() {
                let fields = carried(model, event);
                if !fields.is_empty() {
                    carried_by.insert(event.to_string(), fields);
                }
            }
        }
        Self {
            held,
            carried: carried_by,
        }
    }

    /// The link the variable `name` holds a handle of, where it holds one.
    pub fn held(&self, name: &str) -> Option<usize> {
        self.held.get(name.trim()).copied()
    }

    /// The events `events`, the event attribute of a transition, names, each
    /// with what it carries.
    pub fn carried_by(&self, events: Option<&str>) -> Vec<Carried> {
        events
            .map(|events| {
                events
                    .split_whitespace()
                    .map(|event| {
                        (
                            event.to_string(),
                            self.carried.get(event).cloned().unwrap_or_default(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The link the handle place `written` names is a handle of, in content
    /// run for `carried`: a variable of a link's handle type, or a field of the
    /// event of a transition every event of which carries a handle of one link
    /// in that field. Why it names none, otherwise; `attribute` is how the
    /// statement names the handle, which the refusal says.
    pub fn named(
        &self,
        written: &str,
        carried: &[Carried],
        kinds: &[LinkKind],
        attribute: &str,
    ) -> Result<usize, String> {
        let written = written.trim();
        if let Some(kind) = self.held(written) {
            return Ok(kind);
        }
        let Some(field) = carried_field(written) else {
            let held: Vec<&str> = self.held.keys().map(String::as_str).collect();
            return Err(format!(
                "{attribute} names the instance by a handle the machine holds: a variable of a \
                 link's handle type (link:<alias>), or a field of the event of a transition that \
                 carries one (_event.data.link, or a field of the type link:<alias>), and \
                 `{written}` is neither; {}",
                if held.is_empty() {
                    "the document holds no such variable".to_string()
                } else {
                    format!("the document holds {}", held.join(", "))
                }
            ));
        };
        let Some((first, others)) = carried.split_first() else {
            return Err(format!(
                "{written} is a handle the event of a transition carries, and this content is \
                 run for no event: name the instance by a handle variable"
            ));
        };
        let alias = |kind: usize| kinds[kind].alias.as_str();
        let Some(kind) = carried_in(first, field) else {
            return Err(format!(
                "the event {} carries no handle of a link in {field}, so {written} names no \
                 instance in a transition it takes",
                first.0
            ));
        };
        for other in others {
            match carried_in(other, field) {
                Some(carries) if carries == kind => {}
                Some(carries) => {
                    return Err(format!(
                        "the event {} carries a handle of the link {}, and the event {} one of \
                         the link {}: {written} is a handle of one link in a transition every \
                         event of which carries one of it",
                        first.0,
                        alias(kind),
                        other.0,
                        alias(carries)
                    ))
                }
                None => {
                    return Err(format!(
                        "the event {} carries no handle of a link in {field}, so {written} \
                         names no instance in a transition it takes",
                        other.0
                    ))
                }
            }
        }
        Ok(kind)
    }

    /// The refusal of an `<assign>` `action`, in content run for `carried`,
    /// where it breaks a rule of a handle:
    ///
    /// - a handle variable is written whole: an `<assign>` to one of its fields
    ///   would name an instance the machine's table never minted;
    /// - an `<assign>` to a handle variable of a link takes a handle place of
    ///   that link, and nothing else;
    /// - a handle a field of the event carries is stored only in a handle
    ///   variable of its link.
    pub fn assign_refusal(
        &self,
        action: &Action,
        carried: &[Carried],
        kinds: &[LinkKind],
    ) -> Option<(String, String)> {
        let location = action.location.trim();
        let expr = action.expr.trim();
        let alias = |kind: usize| kinds[kind].alias.as_str();
        // A field of a handle variable: the place's head is the variable.
        if let Some((head, _)) = location.split_once('.') {
            if self.held(head).is_some() {
                return Some((
                    location.to_string(),
                    "a link's handle is written whole, by a handle the machine's link table \
                     minted: its fields name an entry of the table, which a statement does not \
                     make (docs/adr/0111, D1)"
                        .to_string(),
                ));
            }
        }
        let field = carried_field(expr);
        if let Some(to) = self.held(location) {
            let to_alias = alias(to);
            if let Some(from) = self.held(expr) {
                if from == to {
                    return None;
                }
                return Some((
                    expr.to_string(),
                    format!(
                        "`{expr}` holds a handle of the link {}, and `{location}` one of the \
                         link {to_alias} (docs/adr/0111, D1)",
                        alias(from)
                    ),
                ));
            }
            if let (Some(field), false) = (field, carried.is_empty()) {
                for event in carried {
                    match carried_in(event, field) {
                        Some(kind) if kind == to => {}
                        Some(kind) => {
                            return Some((
                                expr.to_string(),
                                format!(
                                    "the event {} carries a handle of the link {}, and \
                                     `{location}` holds one of the link {to_alias} \
                                     (docs/adr/0111, D1)",
                                    event.0,
                                    alias(kind)
                                ),
                            ))
                        }
                        None => {
                            return Some((
                                expr.to_string(),
                                format!(
                                    "the event {} carries no handle of a link in {field}, and \
                                     `{location}` holds one of the link {to_alias} \
                                     (docs/adr/0111, D1)",
                                    event.0
                                ),
                            ))
                        }
                    }
                }
                return None;
            }
            return Some((
                expr.to_string(),
                format!(
                    "a handle of the link {to_alias} is copied from a handle variable of that \
                     link, or from a field of an event that carries one, and nothing else: the \
                     machine's link table mints every handle (docs/adr/0111, D1)"
                ),
            ));
        }
        if let Some(field) = field {
            if let Some((event, kind)) = carried
                .iter()
                .find_map(|event| carried_in(event, field).map(|kind| (&event.0, kind)))
            {
                let link = alias(kind);
                return Some((
                    location.to_string(),
                    format!(
                        "the event {event} carries a handle of the link {link}, which is stored \
                         only in a variable of the type link:{link} (docs/adr/0111, D1)"
                    ),
                ));
            }
        }
        None
    }
}

/// Hold each field a schema `model` imports types `link:<alias>` to a link the
/// statechart imports itself, by the identity of the link's document, and keep
/// it on [`SCXMLModel::link_fields`] under the schema's event (docs/adr/0111,
/// amendment of 2026-12-14). Every document is read from `dir`, the
/// directory the statechart's imports are read from, and each schema's own
/// imports from the directory beside it. Run once the links are read
/// ([`crate::forge::link_dial::read_kinds`]).
///
/// A schema whose link the statechart does not import is refused at the
/// statechart's import of it (`scxml/static-datamodel-rule`): no table of the
/// machine is the one its handles name.
pub fn bind_schema_links(
    model: &mut SCXMLModel,
    dir: &Path,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    use crate::forge::import_source::imported;
    let mut ours: Vec<(String, usize)> = Vec::new();
    for (index, kind) in model.link_kinds.iter().enumerate() {
        let Some(import) = model
            .forge_imports
            .iter()
            .find(|import| import.kind == ForgeKind::Link && import.alias == kind.alias)
        else {
            continue;
        };
        if let Ok(read) = imported(dir, import) {
            ours.push((read.source.identity(), index));
        }
    }
    let mut bound: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
    for import in model
        .forge_imports
        .iter()
        .filter(|import| import.kind == ForgeKind::EventSchema)
    {
        let Ok(read) = imported(dir, import) else {
            continue;
        };
        let Some(parsed) = read.parsed else {
            continue;
        };
        let ForgeDocument::EventSchema(schema) = &parsed.document else {
            continue;
        };
        let schema_dir = read.source.path.parent().unwrap_or(dir);
        let mut fields = Vec::new();
        for field in &schema.fields {
            let Some(alias) = field.link.as_deref() else {
                continue;
            };
            let identity = parsed
                .imports
                .iter()
                .find(|link| link.kind == ForgeKind::Link && link.alias == alias)
                .and_then(|link| imported(schema_dir, link).ok())
                .map(|link| link.source.identity());
            let kind = identity.and_then(|identity| {
                ours.iter()
                    .find(|(ours, _)| *ours == identity)
                    .map(|(_, kind)| *kind)
            });
            let Some(kind) = kind else {
                let imported: Vec<&str> = model
                    .link_kinds
                    .iter()
                    .map(|kind| kind.alias.as_str())
                    .collect();
                return Err(Located::new(
                    ScxmlSemanticError::StaticDatamodelRule {
                        construct: format!(
                            "<sce:import kind=\"event-schema\" as=\"{}\">",
                            import.alias
                        ),
                        datamodel: model.datamodel.as_str().to_string(),
                        rule: format!(
                            "the schema {} holds in its field {} a handle of the link it imports \
                             as {alias}, and this document imports that link under no alias, so \
                             no table of the machine is the one the handle names; {} \
                             (docs/adr/0111, amendment of 2026-12-14)",
                            schema.name,
                            field.id,
                            if imported.is_empty() {
                                "it imports no link".to_string()
                            } else {
                                format!("it imports {}", imported.join(", "))
                            }
                        ),
                        state: String::new(),
                        observed: Some(format!("link:{alias}")),
                    }
                    .into(),
                    diag_label,
                    import.line,
                    None,
                ));
            };
            fields.push((field.id.clone(), kind));
        }
        if !fields.is_empty() {
            bound.insert(schema.event_name.clone(), fields);
        }
    }
    model.link_fields = bound;
    Ok(())
}

/// Hold each `<send>` of an event whose schema types a field `link:<alias>` to
/// what a handle admits (docs/adr/0111, amendment of 2026-12-14): it sends to
/// the machine itself, with no `target` but `#_internal` and no
/// `targetexpr`, since a handle indexes this machine's table and names nothing
/// in another session; it gives the event's fields by `<param>`, with no
/// `<content>` and no `namelist`; and the `<param>` of each link field gives
/// a handle place of the field's link ([`Handles::named`]). Each is
/// `scxml/static-datamodel-rule`, where the statement is written.
pub fn check_sends(model: &SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    if model.link_fields.is_empty() {
        return Ok(());
    }
    let handles = Handles::of(model);
    for block in model.content_blocks_in_document_order() {
        let carried = handles.carried_by(block.transition().map(|t| t.event.as_str()));
        let mut refusal = None;
        for action in block.actions() {
            action.walk(&mut |action| {
                if refusal.is_none() && action.action_type == "send" {
                    refusal = send_refusal(model, &handles, &carried, action)
                        .map(|(observed, rule)| (action, observed, rule));
                }
            });
        }
        if let Some((action, observed, rule)) = refusal {
            return Err(Located::new(
                ScxmlSemanticError::StaticDatamodelRule {
                    construct: format!("<send event=\"{}\">", action.event),
                    datamodel: model.datamodel.as_str().to_string(),
                    rule,
                    state: block.state.to_string(),
                    observed: Some(observed),
                }
                .into(),
                diag_label,
                action.source_location.as_ref().and_then(|l| l.line),
                action.source_location.as_ref().and_then(|l| l.col),
            ));
        }
    }
    Ok(())
}

/// What a send `action` that carries a handle is refused for, in content run
/// for `carried`, with what it observed; none where it keeps every rule
/// [`check_sends`] holds it to.
fn send_refusal(
    model: &SCXMLModel,
    handles: &Handles,
    carried: &[Carried],
    action: &Action,
) -> Option<(String, String)> {
    let linked = model.link_fields.get(action.event.trim())?;
    let kinds = &model.link_kinds;
    let (field, kind) = linked.first()?;
    let carries = format!(
        "the event {} carries in {field} a handle of the link {}",
        action.event, kinds[*kind].alias
    );
    let target = action.target.trim();
    if !(target.is_empty() || target == "#_internal") || !action.targetexpr.trim().is_empty() {
        let observed = if action.targetexpr.trim().is_empty() {
            target.to_string()
        } else {
            action.targetexpr.trim().to_string()
        };
        return Some((
            observed,
            format!(
                "{carries}, which indexes this machine's table and names nothing in another \
                 session: a send of it is to the machine itself, with no target but #_internal \
                 and no targetexpr (docs/adr/0111, amendment of 2026-12-14)"
            ),
        ));
    }
    let by_param = format!(
        "{carries}, and a send of it gives each field by a <param>, so that the handle is read \
         from a place that holds one (docs/adr/0111, amendment of 2026-12-14)"
    );
    if !action.content.trim().is_empty() || !action.contentexpr.trim().is_empty() {
        return Some(("content".to_string(), by_param));
    }
    if !action.namelist.trim().is_empty() {
        return Some((action.namelist.trim().to_string(), by_param));
    }
    for (field, kind) in linked {
        let alias = kinds[*kind].alias.as_str();
        let given: Vec<_> = action.params.iter().filter(|p| p.name == *field).collect();
        let Some(param) = given.first() else {
            return Some((
                action.event.clone(),
                format!(
                    "no <param> gives the field {field}, a handle of the link {alias}: a send \
                     of the event says it from a place that holds one (docs/adr/0111, \
                     amendment of 2026-12-14)"
                ),
            ));
        };
        if !matches!(param.origin, PairOrigin::Param) {
            return Some((field.clone(), by_param));
        }
        let written = crate::forge::static_datamodel::WireParam::of_param(param).written;
        let attribute = format!("<param name=\"{field}\">");
        match handles.named(written, carried, kinds, &attribute) {
            Ok(named) if named == *kind => {}
            Ok(named) => {
                return Some((
                    written.trim().to_string(),
                    format!(
                        "`{}` names a handle of the link {}, and the field {field} holds one of \
                         the link {alias} (docs/adr/0111, amendment of 2026-12-14)",
                        written.trim(),
                        kinds[named].alias
                    ),
                ))
            }
            Err(rule) => return Some((written.trim().to_string(), rule)),
        }
    }
    None
}
