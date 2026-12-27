// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A record that holds a map or a set (docs/adr/0108, D13 item 2): the rules
//! of it that need the documents a document imports.
//!
//! An event schema's field may be a map or a set, outermost, and the record of
//! such a schema has no wire form: its event carries no payload. The parser
//! reads the field and refuses a map inside another type of it
//! ([`crate::forge::parser`]). What is left needs the imported documents, and
//! is asked here, where the imports are read:
//!
//! - the key of a field's map or set, judged through every record it names
//!   (`validation/map-key-type`, D13 item 3), and its value, which is one a
//!   map holds at a key (`generate/unsupported-feature`, D12);
//! - a field that names a record that holds a map anywhere but whole or as the
//!   value of the field's own map, and a codec's entry, a rule of a grammar, a
//!   union's case, a test template's type or parameter and a test port's
//!   message that name one at any depth (`validation/map-in-wire-position`);
//! - in a statechart, a transition on such a record's event that reads
//!   `_event.data`, a `<send>` of that event and a `<sce:lift>` into the record
//!   (the same code).
//!
//! Each refusal names the field that holds the map
//! ([`crate::forge::value_type::HeldMap::wire_place`]). A statechart's variable
//! that names such a record is judged where a lowering is asked what it holds
//! ([`crate::forge::event_schema_check::check_composed_uses`]).

use std::collections::BTreeMap;
use std::path::Path;

use crate::forge::error::{ForgeError, GenerateError, Located, ValidationError};
use crate::forge::expr::references_event_data_lexically;
use crate::forge::inductive::{typed_positions, TypedPosition};
use crate::forge::model::{ForgeDocument, ParsedForge};
use crate::forge::value_type::{
    map_key_refusal, map_value_unread, record_held_map, union_held_map, wire_held_map, HeldMap,
    TypeScope, ValueType,
};
use crate::model::{Action, SCXMLModel};

/// A position that names an imported record by its alias alone, with no type
/// around it: what a refusal names it by, the attribute the alias is written
/// in, the alias and the row it is written on.
type NamedRecord<'a> = (String, &'static str, &'a str, Option<u32>);

/// The refusal of a wire position that names a record that holds `held`:
/// `value` is what the position writes, a type, an alias or an event.
fn on_the_wire(
    element: &str,
    attr: &str,
    value: &str,
    held: &HeldMap,
    document: &str,
    at: (Option<u32>, Option<u32>),
) -> Located<ForgeError> {
    Located::new(
        ValidationError::MapInWirePosition {
            element: element.to_string(),
            attr: attr.to_string(),
            value: value.to_string(),
            place: held.wire_place(),
        }
        .into(),
        document,
        at.0,
        at.1,
    )
}

/// The rules of a rule of a grammar codec, each the type it reads a text into
/// (docs/adr/0163, D1): positions a wire form holds, beside those
/// [`typed_positions`] lists.
fn grammar_positions(document: &ForgeDocument) -> Vec<TypedPosition<'_>> {
    let ForgeDocument::Codec(codec) = document else {
        return Vec::new();
    };
    codec
        .grammar
        .iter()
        .flat_map(|grammar| &grammar.rules)
        .map(|rule| (format!("rule '{}'", rule.name), &rule.sce_type, rule.line))
        .collect()
}

/// Every position of `document` that names an imported event schema by its
/// alias alone: a union's case and a test port's message, but the octets
/// message type, which names none.
fn named_records(document: &ForgeDocument) -> Vec<NamedRecord<'_>> {
    match document {
        ForgeDocument::Union(union) => union
            .cases
            .iter()
            .filter_map(|case| {
                Some((
                    format!("<sce:case variant=\"{}\">", case.variant),
                    "record",
                    case.record.as_deref()?,
                    case.source_line,
                ))
            })
            .collect(),
        ForgeDocument::TestPortType(port) => port
            .messages
            .iter()
            .filter(|message| message.octets().is_none())
            .map(|message| {
                (
                    format!("<sce:message type=\"{}\">", message.schema),
                    "type",
                    message.schema.as_str(),
                    message.source_line,
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The refusal of the field `element` of an event schema, of `ty`, where it is
/// a map whose value no map holds at a key (docs/adr/0108, D12): the value of
/// a map a record holds is judged by the rule of a statechart's own map
/// (D13 item 2), in its words and under its code
/// (`generate/unsupported-feature`). `None` for a field of any other type.
fn unread_value(
    element: &str,
    ty: &ValueType,
    document: &str,
    line: Option<u32>,
) -> Option<Located<ForgeError>> {
    let ValueType::Map { value, .. } = ty else {
        return None;
    };
    (!value.held_at_a_key()).then(|| {
        Located::new(
            GenerateError::unsupported(format!(
                "{element}: {}",
                map_value_unread(&value.to_string(), &ty.to_string())
            ))
            .into(),
            document,
            line,
            None,
        )
    })
}

/// Refuse the field `element` of an event schema, of `ty`, for a key that is
/// no key (`validation/map-key-type`), for a value no map holds at a key
/// ([`unread_value`]), or for a record that holds a map or a set where the
/// field holds it in a list, in an optional value, in a union or as a key
/// (`validation/map-in-wire-position`): a record holds such a record whole, in
/// a field of its own, and as the value of a map.
fn check_field(
    element: &str,
    ty: &ValueType,
    scope: &TypeScope,
    document: &str,
    line: Option<u32>,
) -> Result<(), Located<ForgeError>> {
    if let Some(refusal) = unread_value(element, ty, document, line) {
        return Err(refusal);
    }
    if let Some(refusal) = map_key_refusal(ty, scope) {
        return Err(Located::new(
            ValidationError::MapKeyType {
                element: element.to_string(),
                attr: "sce:type".to_string(),
                value: ty.to_string(),
                rule: refusal.rule(),
            }
            .into(),
            document,
            line,
            None,
        ));
    }
    let misplaced = ty
        .record_aliases()
        .into_iter()
        .find_map(|alias| {
            let held = record_held_map(alias, scope)?;
            (!held.held || !ty.holds_whole_or_at_a_key(alias)).then_some(held)
        })
        .or_else(|| {
            ty.union_aliases()
                .into_iter()
                .find_map(|alias| union_held_map(alias, scope))
        });
    match misplaced {
        Some(held) => Err(on_the_wire(
            element,
            "sce:type",
            &ty.to_string(),
            &held,
            document,
            (line, None),
        )),
        None => Ok(()),
    }
}

/// Refuse what a forge document asks of a record that holds a map or a set
/// (docs/adr/0108, D13 items 2 and 3), the records its imports name read
/// relative to `base_dir`: an event schema's field ([`check_field`]), and
/// every position a wire form holds that names such a record at any depth, a
/// codec's entry, a rule of a grammar, a test template's type or parameter, a
/// union's case and a test port's message
/// (`validation/map-in-wire-position`). A document none of whose positions
/// names a record, a union or a map asks nothing here, and reads no import.
///
/// An import that cannot be read names no record here: the import pass reports
/// it in its own words.
pub fn check(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
) -> Result<(), Located<ForgeError>> {
    // A member of an inductive document may hold a map, and is judged where it
    // is used (docs/adr/0164, D9).
    if matches!(parsed.document, ForgeDocument::Inductive(_)) {
        return Ok(());
    }
    let is_schema = matches!(parsed.document, ForgeDocument::EventSchema(_));
    let mut typed = typed_positions(&parsed.document);
    typed.extend(grammar_positions(&parsed.document));
    let named = named_records(&parsed.document);
    let asks = |ty: &ValueType| {
        ty.keyed().is_some() || !ty.record_aliases().is_empty() || !ty.union_aliases().is_empty()
    };
    if named.is_empty() && !typed.iter().any(|(_, ty, _)| asks(ty)) {
        return Ok(());
    }
    let scope = crate::forge::import_source::type_scope(&parsed.imports, base_dir);
    for (element, ty, line) in typed {
        if is_schema {
            check_field(&element, ty, &scope, document, line)?;
        } else if let Some(held) = wire_held_map(ty, &scope) {
            return Err(on_the_wire(
                &element,
                "sce:type",
                &ty.to_string(),
                &held,
                document,
                (line, None),
            ));
        }
    }
    for (element, attr, alias, line) in named {
        if let Some(held) = record_held_map(alias, &scope) {
            return Err(on_the_wire(
                &element,
                attr,
                alias,
                &held,
                document,
                (line, None),
            ));
        }
    }
    Ok(())
}

/// Whether `parsed` is an event schema whose record holds a map or a set at
/// any depth (docs/adr/0108, D13 item 2), its own field's or one a record or
/// a union its fields name holds, each read relative to `base_dir`: a record
/// with no wire form, which a statechart that imports the schema holds in a
/// type of its own, so the statechart's generated code names no unit of the
/// schema ([`crate::import_closure::walk`]). `false` for every other
/// document, and for a schema whose imports cannot be read, which the import
/// pass reports in its own words.
pub fn holds_map(parsed: &ParsedForge, base_dir: &Path) -> bool {
    let ForgeDocument::EventSchema(schema) = &parsed.document else {
        return false;
    };
    if schema
        .fields
        .iter()
        .any(|field| field.sce_type.keyed().is_some())
    {
        return true;
    }
    // A schema none of whose fields names a record or a union holds no map
    // through one, and reads no import.
    let names = |ty: &ValueType| !ty.record_aliases().is_empty() || !ty.union_aliases().is_empty();
    if !schema.fields.iter().any(|field| names(&field.sce_type)) {
        return false;
    }
    let scope = crate::forge::import_source::type_scope(&parsed.imports, base_dir);
    schema
        .fields
        .iter()
        .any(|field| wire_held_map(&field.sce_type, &scope).is_some())
}

/// Where the attribute `attr` of `action` is written, or the action itself
/// where the attribute's place was not kept.
fn written_at(action: &Action, attr: &str) -> (Option<u32>, Option<u32>) {
    match action.spellings.get(attr) {
        Some(spelling) => (Some(spelling.row()), Some(spelling.col())),
        None => {
            let at = action.source_location.as_ref();
            (at.and_then(|at| at.line), at.and_then(|at| at.col))
        }
    }
}

/// Refuse each wire use a statechart makes of a record that holds a map or a
/// set (`validation/map-in-wire-position`, docs/adr/0108, D13 item 2), the
/// first in document order: a transition on the record's event that reads
/// `_event.data`, a `<send>` of that event, and a `<sce:lift>` whose schema
/// names the record or whose location is a variable that holds it. The event
/// of such a record carries no payload, so a transition that reads none of it
/// is taken on it as on any event. A `<raise>` of it is the composed rule's
/// to refuse ([`crate::forge::event_schema_check::check_composed_uses`]).
/// A record the statechart reads whose map is of a value no map holds at a
/// key is refused first, as the record's own document refuses it
/// ([`unread_value`]). `document` labels the refusals.
pub fn check_statechart(model: &SCXMLModel, document: &str) -> Result<(), Located<ForgeError>> {
    // Only a schema with a field that is no one entry holds a map at any depth.
    let composed = model
        .imported_records
        .values()
        .any(|schema| schema.fields.iter().any(|f| f.sce_type.entry().is_err()));
    if !composed {
        return Ok(());
    }
    for (alias, schema) in &model.imported_records {
        for field in &schema.fields {
            let element = format!("record:{alias}: field '{}'", field.id);
            if let Some(refusal) = unread_value(&element, &field.sce_type, document, None) {
                return Err(refusal);
            }
        }
    }
    let scope = crate::forge::value_path::statechart_scope(model);
    // Each event that carries no payload, with the map its record holds.
    let events: BTreeMap<&str, HeldMap> = model
        .imported_records
        .iter()
        .filter_map(|(alias, schema)| {
            Some((schema.event_name.as_str(), record_held_map(alias, &scope)?))
        })
        .collect();
    let mut states: Vec<_> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    for state in states {
        for transition in &state.transitions {
            let Some(held) = events.get(transition.event.as_str()) else {
                continue;
            };
            let mut reads = references_event_data_lexically(&transition.cond);
            for action in &transition.actions {
                action.walk(&mut |a| {
                    reads |= crate::forge::event_schema_check::action_reads_event_data(a)
                });
            }
            if reads {
                let at = transition.source_location.as_ref();
                return Err(on_the_wire(
                    &format!("<transition event=\"{}\">", transition.event),
                    "event",
                    &transition.event,
                    held,
                    document,
                    (at.and_then(|at| at.line), at.and_then(|at| at.col)),
                ));
            }
        }
    }
    let variable = |name: &str| {
        model
            .variables
            .iter()
            .chain(
                model
                    .states
                    .values()
                    .flat_map(|state| state.datamodel.iter()),
            )
            .find(|var| var.id == name)
    };
    let mut refused = None;
    let blocks = model.content_blocks_in_document_order();
    for action in blocks.iter().flat_map(|block| block.actions()) {
        action.walk(&mut |a| {
            if refused.is_some() {
                return;
            }
            match a.action_type.as_str() {
                "send" => {
                    if let Some(held) = events.get(a.event.as_str()) {
                        refused = Some(on_the_wire(
                            &format!("<send event=\"{}\">", a.event),
                            "event",
                            &a.event,
                            held,
                            document,
                            written_at(a, "event"),
                        ));
                    }
                }
                "sce_lift" => {
                    let schema = a.lift_schema.trim();
                    let location = a.location.trim();
                    let by_schema = record_held_map(schema, &scope)
                        .or_else(|| union_held_map(schema, &scope))
                        .map(|held| ("schema", schema.to_string(), held));
                    let by_location = || {
                        let ty = variable(location)?.value_type.as_ref()?;
                        Some(("location", location.to_string(), wire_held_map(ty, &scope)?))
                    };
                    if let Some((attr, value, held)) = by_schema.or_else(by_location) {
                        refused = Some(on_the_wire(
                            "<sce:lift>",
                            attr,
                            &value,
                            &held,
                            document,
                            written_at(a, attr),
                        ));
                    }
                }
                _ => {}
            }
        });
        if refused.is_some() {
            break;
        }
    }
    match refused {
        Some(refusal) => Err(refusal),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0""#;

    /// The import of each record of [`records`] that `aliases` names, the file
    /// of `Hat` being `hat.scxml`.
    fn imports(aliases: &[&str]) -> String {
        aliases
            .iter()
            .map(|alias| {
                format!(
                    "\n  <sce:import kind=\"event-schema\" src=\"{}.scxml\" as=\"{alias}\"/>",
                    alias.to_lowercase()
                )
            })
            .collect()
    }

    /// `ty` as an attribute spells it.
    fn escaped(ty: &str) -> String {
        ty.replace('<', "&lt;").replace('>', "&gt;")
    }

    /// An event schema named `name`, its event `<name>.sent`, that names the
    /// imports `imports` and declares each of `fields`, an id and a type.
    fn schema(name: &str, imports: &str, fields: &[(&str, &str)]) -> String {
        let fields: String = fields
            .iter()
            .map(|(id, ty)| {
                format!(
                    "\n    <data id=\"{id}\" sce:type=\"{}\" sce:direction=\"in\"/>",
                    escaped(ty)
                )
            })
            .collect();
        format!(
            "{HEAD} sce:kind=\"event-schema\" name=\"{name}\" \
             sce:event-name=\"{name}.sent\">{imports}\n  <datamodel>{fields}\n  </datamodel>\n\
             </scxml>\n"
        )
    }

    /// A directory that holds a record that holds a map (`Hat`), one whose field
    /// is no key (`Ratio`), one that holds a list (`Plain`) and one whose map is
    /// of a value no map holds at a key (`Odd`).
    fn records() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("a scratch directory");
        let records: [(&str, &[(&str, &str)]); 4] = [
            (
                "hat",
                &[("id", "uint32"), ("subs", "map<uint8, uint16>[2]")],
            ),
            ("ratio", &[("id", "uint8"), ("ratio", "float64")]),
            ("plain", &[("id", "uint8"), ("tags", "list<uint8>[2]")]),
            ("odd", &[("by", "map<uint8, optional<uint8>>[2]")]),
        ];
        for (name, fields) in records {
            std::fs::write(
                dir.path().join(format!("{name}.scxml")),
                schema(name, "", fields),
            )
            .expect("write a record");
        }
        dir
    }

    /// What [`check`] says of `document`, read beside the records of `dir`.
    fn judged(document: &str, dir: &Path) -> Result<(), Located<ForgeError>> {
        let parsed = crate::forge::parser::parse_forge_with_imports(
            document,
            crate::document_source::DocumentLabel::symmetric("probe"),
        )
        .unwrap_or_else(|refused| panic!("the probe parses: {refused}\n{document}"))
        .expect("a forge document");
        check(&parsed, dir, "probe")
    }

    /// The refusal of a map in a wire position, by what it names, the
    /// attribute, what the attribute writes and the map's place.
    fn on_wire(refused: &Located<ForgeError>) -> (&str, &str, &str, &str) {
        let ForgeError::Validation(why) = &refused.error else {
            panic!("a validation error, got {:?}", refused.error);
        };
        let ValidationError::MapInWirePosition {
            element,
            attr,
            value,
            place,
        } = &**why
        else {
            panic!("a map in a wire position, got {why:?}");
        };
        (
            element.as_str(),
            attr.as_str(),
            value.as_str(),
            place.as_str(),
        )
    }

    const HELD: &str = "subs: map<uint8, uint16>[2]";

    /// docs/adr/0108, D13 item 2: an event schema's field is a map or a set, and
    /// holds a record that holds one whole or as the value of its own map; in
    /// a list, in an optional value and as a key it is refused, naming the
    /// field that holds the map.
    #[test]
    fn a_field_holds_a_record_that_holds_a_map_whole_or_at_a_key_alone() {
        let dir = records();
        let all = imports(&["Hat", "Plain"]);
        let field = |ty: &str| {
            judged(
                &schema("probe", &all, &[("n", "uint8"), ("f", ty)]),
                dir.path(),
            )
        };
        for held in [
            "uint8",
            "map<uint8, uint16>[2]",
            "set<string[4]>[2]",
            "record:Hat",
            "map<uint8, record:Hat>[2]",
            "map<uint8, map<uint8, record:Hat>[2]>[2]",
            "list<record:Plain>[2]",
            "map<uint8, record:Plain>[2]",
        ] {
            field(held).unwrap_or_else(|refused| panic!("{held}: {refused}"));
        }
        for misplaced in ["list<record:Hat>[2]", "optional<record:Hat>"] {
            let refused = field(misplaced).expect_err(misplaced);
            assert_eq!(
                on_wire(&refused),
                ("field 'f'", "sce:type", misplaced, HELD),
                "{misplaced}"
            );
        }
    }

    /// ... and its key is judged through every record it names, as a
    /// variable's is (item 3), and its value by the rule of a statechart's own
    /// map (D12), in that rule's words.
    #[test]
    fn a_fields_map_is_judged_by_its_key_and_its_value() {
        let dir = records();
        let all = imports(&["Hat", "Ratio", "Plain"]);
        let field =
            |ty: &str| judged(&schema("probe", &all, &[("f", ty)]), dir.path()).expect_err(ty);
        for (ty, key) in [
            ("map<record:Ratio, uint8>[2]", "record:Ratio"),
            ("set<record:Hat>[2]", "record:Hat"),
            ("map<uint8, set<record:Plain>[2]>[2]", "record:Plain"),
        ] {
            let refused = field(ty);
            let ForgeError::Validation(why) = &refused.error else {
                panic!("{ty}: a validation error, got {:?}", refused.error);
            };
            let ValidationError::MapKeyType {
                element,
                value,
                rule,
                ..
            } = &**why
            else {
                panic!("{ty}: a key that is no key, got {why:?}");
            };
            assert_eq!((element.as_str(), value.as_str()), ("field 'f'", ty));
            assert!(rule.contains(&format!("`{key}` is no key")), "{ty}: {rule}");
        }
        let unread = field("map<uint8, optional<uint8>>[2]").to_string();
        assert!(
            unread.contains(
                "field 'f': `optional<uint8>` as the value of \
                 `map<uint8, optional<uint8>>[2]`: a map's entry is read here"
            ),
            "{unread}"
        );
    }

    /// Each position a wire form holds names no record that holds a map, at
    /// any depth: a codec's entry, a rule of a grammar, a union's case, a test
    /// template's type and a test port's message.
    #[test]
    fn a_wire_position_names_no_record_that_holds_a_map() {
        let dir = records();
        let hat = imports(&["Hat"]);
        let plain = imports(&["Plain"]);
        let both = imports(&["Plain", "Hat"]);
        let cbor = |ty: &str| {
            format!(
                "{HEAD} sce:kind=\"codec\" sce:encoding=\"cbor\" sce:codec-format=\"2\" \
                 name=\"probe\">{both}\n  <datamodel>\n    \
                 <data id=\"raw\" sce:type=\"bytes\" sce:direction=\"in\"/>\n    \
                 <data id=\"v\" sce:type=\"{}\" sce:key=\"0\" sce:direction=\"out\"/>\n  \
                 </datamodel>\n</scxml>\n",
                escaped(ty)
            )
        };
        judged(&cbor("list<record:Plain>[2]"), dir.path()).expect("a record of a list crosses");
        for ty in ["record:Hat", "list<record:Hat>[2]"] {
            let refused = judged(&cbor(ty), dir.path()).expect_err(ty);
            assert_eq!(on_wire(&refused), ("entry 'v'", "sce:type", ty, HELD));
        }

        let grammar = format!(
            "{HEAD} sce:kind=\"codec\" name=\"probe\" sce:encoding=\"grammar\" \
             sce:type=\"record:Hat\">{hat}\n  \
             <sce:token name=\"number\" regexp=\"0|[1-9][0-9]*\" value=\"decimal\"/>\n  \
             <sce:rule name=\"hat\" type=\"record:Hat\">\n    \
             <sce:field name=\"id\" token=\"number\"/>\n  </sce:rule>\n</scxml>\n"
        );
        let refused = judged(&grammar, dir.path()).expect_err("a rule of a grammar");
        assert_eq!(
            on_wire(&refused),
            ("rule 'hat'", "sce:type", "record:Hat", HELD)
        );

        std::fs::write(
            dir.path().join("wear_kind.scxml"),
            format!(
                "{HEAD} sce:kind=\"enum\" name=\"wear_kind\" sce:underlying-type=\"uint8\">\n  \
                 <datamodel>\n    <data id=\"variants\">\n      \
                 <sce:variant name=\"bare\" value=\"0\"/>\n      \
                 <sce:variant name=\"hat\" value=\"1\"/>\n    </data>\n  </datamodel>\n\
                 </scxml>\n"
            ),
        )
        .expect("write the tag's enum");
        let union = |record: &str, import: &str| {
            format!(
                "{HEAD} sce:kind=\"union\" name=\"probe\">\n  \
                 <sce:import kind=\"enum\" src=\"wear_kind.scxml\" as=\"WearKind\"/>{import}\n  \
                 <datamodel>\n    <data id=\"kind\" sce:type=\"enum:WearKind\">\n      \
                 <sce:case variant=\"bare\"/>\n      \
                 <sce:case variant=\"hat\" record=\"{record}\"/>\n    </data>\n  \
                 </datamodel>\n</scxml>\n"
            )
        };
        judged(&union("Plain", &plain), dir.path()).expect("a case of a record of a list");
        let refused = judged(&union("Hat", &hat), dir.path()).expect_err("a union's case");
        assert_eq!(
            on_wire(&refused),
            ("<sce:case variant=\"hat\">", "record", "Hat", HELD)
        );

        let template = format!(
            "{HEAD} sce:kind=\"test-template\" name=\"probe\" sce:type=\"record:Hat\">{hat}\n  \
             <sce:record-match>\n    <sce:any-value field=\"id\"/>\n  </sce:record-match>\n\
             </scxml>\n"
        );
        let refused = judged(&template, dir.path()).expect_err("a test template's type");
        assert_eq!(
            on_wire(&refused),
            ("test-template 'probe'", "sce:type", "record:Hat", HELD)
        );

        let port = format!(
            "{HEAD} sce:kind=\"test-port-type\" name=\"probe\">{both}\n  \
             <sce:message type=\"Plain\" direction=\"in\"/>\n  \
             <sce:message type=\"Hat\" direction=\"out\"/>\n</scxml>\n"
        );
        let refused = judged(&port, dir.path()).expect_err("a test port's message");
        assert_eq!(
            on_wire(&refused),
            ("<sce:message type=\"Hat\">", "type", "Hat", HELD)
        );
    }

    /// A `sce-static` statechart that names `imports`, declares `data` and
    /// runs `body` in its one state, read from a file beside the records: what
    /// the reader of a statechart answers.
    fn statechart(
        dir: &Path,
        imports: &str,
        data: &str,
        body: &str,
    ) -> Result<SCXMLModel, Located<ForgeError>> {
        let path = dir.join("probe.scxml");
        std::fs::write(
            &path,
            format!(
                "{HEAD} initial=\"s\" datamodel=\"sce-static\" name=\"probe\">{imports}\n  \
                 <datamodel>\n    <data id=\"n\" sce:type=\"uint32\" expr=\"0\"/>{data}\n  \
                 </datamodel>\n  <state id=\"s\">{body}\n  </state>\n</scxml>\n"
            ),
        )
        .expect("write the statechart");
        crate::parser::SCXMLParser::new().parse_file(path.to_str().expect("a utf-8 path"))
    }

    /// docs/adr/0108, D13 item 2: the event of a record that holds a map
    /// carries no payload, so a transition on it that reads `_event.data`, a
    /// `<send>` of it and a `<sce:lift>` into the record are each refused where
    /// they are written; a transition that reads none of it is taken on it as
    /// on any event.
    #[test]
    fn a_statechart_makes_no_wire_use_of_a_record_that_holds_a_map() {
        let dir = records();
        let hat = imports(&["Hat"]);
        let on = |body: &str| statechart(dir.path(), &hat, "", body);
        on(r#"
    <transition event="hat.sent" type="internal">
      <assign location="n" expr="n + 1"/>
    </transition>"#)
        .unwrap_or_else(|refused| panic!("a transition that reads no data: {refused}"));
        for reads in [
            r#"
    <transition event="hat.sent" type="internal">
      <assign location="n" expr="_event.data.id"/>
    </transition>"#,
            r#"
    <transition event="hat.sent" cond="_event.data.id == 1" type="internal">
      <assign location="n" expr="n + 1"/>
    </transition>"#,
        ] {
            let refused = on(reads).expect_err(reads);
            assert_eq!(
                on_wire(&refused),
                ("<transition event=\"hat.sent\">", "event", "hat.sent", HELD),
                "{reads}"
            );
        }
        let refused = on(r#"
    <transition event="go" type="internal">
      <send event="hat.sent"/>
    </transition>"#)
        .expect_err("a send of the event");
        assert_eq!(
            on_wire(&refused),
            ("<send event=\"hat.sent\">", "event", "hat.sent", HELD)
        );

        let held = r#"
    <data id="hat" sce:type="record:Hat">
      <sce:set name="id" expr="7"/>
    </data>
    <data id="said" sce:type="string[64]" expr="''"/>
    <data id="why" sce:type="optional&lt;record:LiftRefusal&gt;" expr="null"/>"#;
        let lifted = imports(&["Hat", "Plain"])
            + "\n  <sce:import kind=\"event-schema\" src=\"sce:std/lift/refusal.scxml\" \
               as=\"LiftRefusal\"/>";
        for (schema, attr, value) in [("Hat", "schema", "Hat"), ("Plain", "location", "hat")] {
            let refused = statechart(
                dir.path(),
                &lifted,
                held,
                &format!(
                    "\n    <transition event=\"go\" type=\"internal\">\n      \
                     <sce:lift text=\"said\" schema=\"{schema}\" location=\"hat\" \
                     refusal=\"why\"/>\n    </transition>"
                ),
            )
            .expect_err("a lift into the record");
            assert_eq!(
                on_wire(&refused),
                ("<sce:lift>", attr, value, HELD),
                "a lift by {attr}"
            );
        }
    }

    /// ... and a record whose map is of a value no map holds at a key is
    /// refused where a statechart imports it, as its own document refuses it.
    #[test]
    fn a_statechart_reads_no_record_whose_map_holds_an_unread_value() {
        let dir = records();
        let path = dir.path().join("probe.scxml");
        std::fs::write(
            &path,
            format!(
                "{HEAD} initial=\"s\" datamodel=\"sce-static\" name=\"probe\">\n  \
                 <sce:import kind=\"event-schema\" src=\"odd.scxml\" as=\"Odd\"/>\n  \
                 <state id=\"s\"/>\n</scxml>\n"
            ),
        )
        .expect("write the statechart");
        let refused = crate::parser::SCXMLParser::new()
            .parse_file(path.to_str().expect("a utf-8 path"))
            .expect_err("the record's map is of an optional value")
            .to_string();
        assert!(
            refused.contains(
                "record:Odd: field 'by': `optional<uint8>` as the value of \
                 `map<uint8, optional<uint8>>[2]`"
            ) && refused.contains("(docs/adr/0108, D12)"),
            "{refused}"
        );
    }
}
