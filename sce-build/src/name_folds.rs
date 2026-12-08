// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0213, D9: two names of one kind stay two names in every spelling
//! generated code gives a name (`docs/SCE_ACCEPTED_SUBSET.md` §2.14.2).
//!
//! A document's names are case-sensitive: `countMax` and `count_max` are two
//! variables. Generated code spells a name in the convention of its language,
//! and the seven languages have three conventions between them: snake_case,
//! camelCase and PascalCase. A convention that spells two names alike holds
//! one variable where the document declared two (Python, with no word said)
//! or declares one member twice (the rest), and a convention that spells a
//! name as no identifier (`_` is nothing in camelCase, `_1` is `1`) declares
//! none.
//!
//! **Refused, because no spelling keeps the names a host reads.** A backend's
//! convention is not its choice: Rust warns on a field that is not
//! snake_case, and Go exports only a name that begins with a capital. A
//! mapping from every name to the names of one convention that leaves
//! `count_max` as it is and writes `countMax` in the convention has given the
//! two one spelling already, so a mapping that kept them apart would change
//! what a host reads for one of the two shapes. The measurement, and the
//! mappings weighed, are in docs/adr/0213.
//!
//! **The rule is the document language's, not a backend's.** The folds are
//! the three of [`FOLDS`] whatever any backend generates today, so the answer
//! is the same for `check --lint` and for every `--language`, and a backend
//! that changes a template does not change which documents are accepted. The
//! dependency runs the other way: a backend spells a name of one of these
//! kinds as written or by one of the three folds, with or without something
//! added, and the tests that call
//! `assert_no_spelling_joins_what_the_folds_keep_apart` hold each spelling the
//! generator has to that.
//!
//! **A kind and a scope, not a document.** Two names meet only where the
//! document declares them side by side: the variables of one machine, the
//! acts of one machine, the arguments of one act, the aliases of one
//! document's imports, the variants of one enum, the data, the helpers and
//! the import aliases of one procedure ([`KINDS`]). A declaration two kinds
//! hold is asked of both: the alias of a procedure's import is an alias of the
//! document and a member of the procedure. A variable and an act of one
//! spelling are two kinds, and an input beside an act is held by
//! [`crate::forge::declared_names::reject_input_named_as_an_act`].
//!
//! What the rule does not hold has a rule of its own, and the table of
//! docs/adr/0213 names each: a statechart's states, history states and events
//! ([`crate::member_names`]), an invoke's id
//! ([`crate::model::invoke_identifier`], which escapes instead of refusing)
//! and a forge document's declarations ([`crate::forge::declared_names`]).

use std::collections::{BTreeMap, HashMap};

use crate::forge::declared_names::{Ns, Row};
use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::reader_names::Case;
use crate::scxml_identifier::{is_code_identifier, Dialect};

/// The spellings generated code gives a name, each with the word a message
/// names it by, in the order a refusal asks them.
///
/// camelCase is listed though PascalCase spells alike every pair it does: it
/// is the fold a message names for the pair an author meets it in
/// (`count__max` beside `count_max`), and the one a name of underscores alone
/// is nothing in.
pub const FOLDS: [(Case, &str); 3] = [
    (Case::Snake, "snake_case"),
    (Case::Camel, "camelCase"),
    (Case::Pascal, "PascalCase"),
];

/// What the rule finds against one name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folded {
    /// The fold the name is not apart under, as a message names it.
    pub fold: &'static str,
    /// The name as that fold spells it.
    pub spelled: String,
    /// The name declared before it that the fold spells the same; `None`
    /// where the spelling is no name at all.
    pub other: Option<String>,
}

/// The names of one kind declared in one scope so far, by each fold's
/// spelling of them.
#[derive(Debug, Default)]
pub struct Apart {
    taken: [BTreeMap<String, String>; 3],
}

impl Apart {
    /// Declare `name` beside the names taken so far: `None` where every
    /// fold spells it as a name none of them has, and what was found where
    /// one does not. A name found wanting is not taken. A name taken before
    /// is the same declaration met again (an act is named at each of its
    /// calls), which this rule says nothing about.
    pub fn take(&mut self, name: &str) -> Option<Folded> {
        let spelled = FOLDS.map(|(fold, _)| fold.spell(name));
        for (&(_, label), spelled) in FOLDS.iter().zip(&spelled) {
            if !is_code_identifier(spelled) {
                return Some(Folded {
                    fold: label,
                    spelled: spelled.clone(),
                    other: None,
                });
            }
        }
        for ((&(_, label), spelled), taken) in FOLDS.iter().zip(&spelled).zip(&self.taken) {
            if let Some(first) = taken.get(spelled).filter(|first| first.as_str() != name) {
                return Some(Folded {
                    fold: label,
                    spelled: spelled.clone(),
                    other: Some(first.clone()),
                });
            }
        }
        for (spelled, taken) in spelled.into_iter().zip(&mut self.taken) {
            taken.entry(spelled).or_insert_with(|| name.to_string());
        }
        None
    }
}

/// Where two names of a kind are declared side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The `<scxml>` that owns the declaration: one machine, or one forge
    /// document. A child written in an `<invoke>`'s `<content>` is a machine
    /// of its own.
    Document,
    /// The element that holds the declaration: the act an argument is given
    /// to.
    Holder,
}

impl Scope {
    fn of(self, node: &roxmltree::Node) -> roxmltree::NodeId {
        match self {
            Scope::Document => {
                owning_scxml(node).map_or(node.document().root_element().id(), |scxml| scxml.id())
            }
            Scope::Holder => node
                .parent_element()
                .map_or(node.id(), |holder| holder.id()),
        }
    }
}

/// The `<scxml>` that owns `node`: the nearest, as a data model and a seam
/// import are judged (`crate::scxml_identifier`).
fn owning_scxml<'a, 'input>(
    node: &roxmltree::Node<'a, 'input>,
) -> Option<roxmltree::Node<'a, 'input>> {
    node.ancestors().find(|a| {
        a.tag_name().name() == "scxml"
            && a.tag_name().namespace() == Some(crate::model::SCXML_NAMESPACE)
    })
}

/// Which documents declare a name of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Declared {
    /// A statechart under `datamodel="sce-static"`, whose `<data id>` is a
    /// member of the machine. Under a script data model the id is a name of
    /// the script engine's, which tells every spelling apart.
    UnderTheStaticDataModel,
    /// A statechart that names its host's operations itself. One that
    /// imports a seam calls the operations the seam declares
    /// (docs/adr/0170), and names none.
    WhereActsAreNamed,
    /// A forge document of the enum kind, whose `<sce:variant name>` is an
    /// enumerator. A codec's `<sce:variant>` states its framing and names
    /// none.
    InAnEnum,
    /// A forge document of the procedure kind, whose `<data id>`,
    /// `<sce:helper name>` and `<sce:import as>` are the members of one
    /// generated record.
    InAProcedure,
    /// Every document.
    Anywhere,
}

/// One kind of name the rule holds.
#[derive(Debug)]
pub struct Kind {
    /// What a message calls one.
    pub noun: &'static str,
    /// The attributes that declare one: more than one where the names two
    /// elements declare are held side by side.
    pub rows: &'static [Row],
    pub scope: Scope,
    pub declared: Declared,
}

impl Kind {
    fn declares(&self, node: &roxmltree::Node, attr: &str, dialect: Dialect) -> bool {
        self.rows.iter().any(|row| {
            node.tag_name().namespace() == Some(row.ns.uri())
                && node.tag_name().name() == row.element
                && attr == row.attr
        }) && match self.declared {
            Declared::UnderTheStaticDataModel => {
                dialect == Dialect::Statechart
                    && crate::scxml_identifier::declares_static_datamodel(node)
            }
            Declared::WhereActsAreNamed => {
                dialect == Dialect::Statechart && !crate::scxml_identifier::imports_a_seam(node)
            }
            Declared::InAnEnum => is_of_kind(node, crate::forge::model::ForgeKind::Enum),
            Declared::InAProcedure => is_of_kind(node, crate::forge::model::ForgeKind::Procedure),
            Declared::Anywhere => true,
        }
    }
}

/// Whether the `<scxml>` that owns `node` is a forge document of `kind`.
fn is_of_kind(node: &roxmltree::Node, kind: crate::forge::model::ForgeKind) -> bool {
    owning_scxml(node).is_some_and(|scxml| {
        scxml.attribute((crate::forge::model::SCE_NAMESPACE, "kind")) == Some(kind.as_attr())
    })
}

/// Every kind of name the rule holds, with where two of the kind meet.
///
/// Each is a name some backend spells by a fold: a variable is a member
/// (`v_<snake>`, `v<Pascal>`) and a reader of the machine, an act is a method
/// of the host interface and an argument a parameter of it (snake_case in
/// Rust, Python and C11, PascalCase or camelCase in the rest), an import's
/// alias is in the name of the type a machine holds an enum or a record in
/// (`<Machine><Pascal>Enum`), and an enum's variant is an enumerator
/// (PascalCase in Rust, C++ and Go, `UPPER_SNAKE` in Kotlin, Python and C11,
/// camelCase in Swift) and a case of every union over the enum, and a datum
/// or a helper of a procedure is a member of its record (`v_<snake>`,
/// `v<Pascal>`) and names the setter a host calls (`set_<snake>`,
/// `set<Pascal>`), and the unit of an import a procedure or a validator holds
/// is a member under the same spelling.
///
/// A validator holds nothing under that spelling but the units of its
/// imports, which the import alias kind keeps apart in every document, so it
/// has no row of its own: its inputs are parameters, as written, and its
/// previous values are named from them behind a half of their own.
pub const KINDS: &[Kind] = &[
    Kind {
        noun: "variable",
        rows: &[Row {
            ns: Ns::Scxml,
            element: "data",
            attr: "id",
        }],
        scope: Scope::Document,
        declared: Declared::UnderTheStaticDataModel,
    },
    Kind {
        noun: "host action",
        rows: &[Row {
            ns: Ns::Sce,
            element: "action",
            attr: "name",
        }],
        scope: Scope::Document,
        declared: Declared::WhereActsAreNamed,
    },
    Kind {
        noun: "argument",
        rows: &[Row {
            ns: Ns::Sce,
            element: "arg",
            attr: "name",
        }],
        scope: Scope::Holder,
        declared: Declared::WhereActsAreNamed,
    },
    Kind {
        noun: "import alias",
        rows: &[Row {
            ns: Ns::Sce,
            element: "import",
            attr: "as",
        }],
        scope: Scope::Document,
        declared: Declared::Anywhere,
    },
    // One enum whichever `<data>` holds the variant: the wrapper is the
    // author's layout, and the enumerators are one type's.
    Kind {
        noun: "enum variant",
        rows: &[Row {
            ns: Ns::Sce,
            element: "variant",
            attr: "name",
        }],
        scope: Scope::Document,
        declared: Declared::InAnEnum,
    },
    // A datum and a helper are members of one record and parameters of the
    // one function that builds it, and the unit of an import is a member
    // beside them, so the three elements declare one kind. Which imports a
    // procedure holds is known once they are resolved, and this rule reads
    // the document alone: every alias is asked, as the rule that refuses one
    // name declared twice asks every alias (`forge::namespace`).
    Kind {
        noun: "procedure member",
        rows: &[
            Row {
                ns: Ns::Scxml,
                element: "data",
                attr: "id",
            },
            Row {
                ns: Ns::Sce,
                element: "helper",
                attr: "name",
            },
            Row {
                ns: Ns::Sce,
                element: "import",
                attr: "as",
            },
        ],
        scope: Scope::Document,
        declared: Declared::InAProcedure,
    },
];

/// Refuse the first declaration, in document order, that a fold spells as an
/// earlier name of its kind and scope, or as no name. A declaration is asked
/// of every kind that holds it, in the order of [`KINDS`].
///
/// `root` is the post-expansion tree, as for
/// [`crate::scxml_identifier::reject_malformed`], which has held every name
/// asked here to the code identifier grammar. The refusal sits on the later
/// declaration's own attribute value, which is what `SCE_ERROR_CONTRACT.md`
/// §3.1.1 requires of `actual`.
pub fn reject_folded(
    root: &roxmltree::Node,
    doc_name: &str,
    dialect: Dialect,
) -> Result<(), Located<ForgeError>> {
    let mut scopes: HashMap<(usize, roxmltree::NodeId), Apart> = HashMap::new();
    for node in root.descendants() {
        if !node.is_element() {
            continue;
        }
        for attribute in node.attributes() {
            if attribute.namespace().is_some() {
                continue;
            }
            for (index, kind) in KINDS
                .iter()
                .enumerate()
                .filter(|(_, kind)| kind.declares(&node, attribute.name(), dialect))
            {
                let Some(folded) = scopes
                    .entry((index, kind.scope.of(&node)))
                    .or_default()
                    .take(attribute.value())
                else {
                    continue;
                };
                let document = node.document();
                let pos = document.text_pos_at(attribute.range_value().start);
                return Err(Located::new(
                    ValidationError::FoldedCodeIdentifier {
                        element: crate::scxml_identifier::spelled_tag(&node),
                        attr: attribute.name().to_string(),
                        value: document.input_text()[attribute.range_value()].to_string(),
                        noun: kind.noun,
                        other: folded.other,
                        fold: folded.fold,
                        spelled: folded.spelled,
                    }
                    .into(),
                    doc_name,
                    Some(pos.row),
                    Some(pos.col),
                ));
            }
        }
    }
    Ok(())
}

/// [`ValidationError::FoldedCodeIdentifier`]'s message: the two names and the
/// spelling they share, or the name and the spelling that is none, and the
/// rule in the document's terms. No backend is named: the refusal is not one
/// backend's.
pub fn folded_code_identifier_message(
    element: &str,
    attr: &str,
    value: &str,
    noun: &str,
    other: Option<&str>,
    fold: &str,
    spelled: &str,
) -> String {
    match other {
        Some(other) => format!(
            "<{element} {attr}=\"{value}\">: {noun} '{value}' and {noun} '{other}' are two names \
             of this document, and both are '{spelled}' in {fold}: names of one kind are told \
             apart in snake_case, camelCase and PascalCase whichever language is generated, so \
             rename one of them"
        ),
        None => format!(
            "<{element} {attr}=\"{value}\">: {noun} '{value}' is '{spelled}' in {fold}, which is \
             no name: a name begins with a letter once its leading underscores are dropped, so \
             rename it"
        ),
    }
}

/// Every code identifier of up to four characters over a lower-case letter, a
/// capital, an underscore and a digit: each shape a fold tells apart or does
/// not, short enough to ask every pair.
#[cfg(test)]
pub(crate) fn short_names() -> Vec<String> {
    let mut names = vec![String::new()];
    let mut all = Vec::new();
    for _ in 0..4 {
        names = names
            .iter()
            .flat_map(|name| ['a', 'b', 'B', '_', '1'].map(|c| format!("{name}{c}")))
            .collect();
        all.extend(
            names
                .iter()
                .filter(|name| is_code_identifier(name))
                .cloned(),
        );
    }
    all
}

/// Hold one spelling the generator gives a name of a kind this rule holds
/// to the rule: of the names the rule takes on their own, `spell` gives none
/// an empty spelling or one that begins with a digit, and gives two the same
/// spelling only where the rule refuses the second beside the first. `spell`
/// answers `None` for a name it writes nothing for.
#[cfg(test)]
pub(crate) fn assert_no_spelling_joins_what_the_folds_keep_apart(
    what: &str,
    spell: impl Fn(&str) -> Option<String>,
) {
    let mut spelled_as: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in short_names() {
        if Apart::default().take(&name).is_some() {
            continue;
        }
        let Some(spelled) = spell(&name) else {
            continue;
        };
        assert!(
            !spelled.is_empty() && !spelled.starts_with(|c: char| c.is_ascii_digit()),
            "{what} spells `{name}` as `{spelled}`, which is no name"
        );
        spelled_as.entry(spelled).or_default().push(name);
    }
    assert!(
        spelled_as.len() > 1,
        "{what} spells the names it is asked: {spelled_as:?}"
    );
    for (spelled, names) in &spelled_as {
        for (at, later) in names.iter().enumerate() {
            for earlier in &names[..at] {
                let mut apart = Apart::default();
                assert_eq!(apart.take(earlier), None);
                assert!(
                    apart.take(later).is_some(),
                    "{what} spells `{earlier}` and `{later}` alike (`{spelled}`), and \
                     the rule of docs/adr/0213, D9 takes both"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the rule finds against `name` declared after `earlier`.
    fn folded(earlier: &[&str], name: &str) -> Option<Folded> {
        let mut apart = Apart::default();
        for earlier in earlier {
            assert_eq!(
                apart.take(earlier),
                None,
                "`{earlier}` is a name on its own"
            );
        }
        apart.take(name)
    }

    /// Each pair is one name in the first fold named, and in none before it.
    /// Turns red where a fold is dropped from [`FOLDS`] or asked in another
    /// order.
    #[test]
    fn two_names_a_fold_spells_alike_are_refused_by_the_first_fold_that_does() {
        for (earlier, later, fold, spelled) in [
            ("countMax", "count_max", "snake_case", "count_max"),
            ("count", "Count", "snake_case", "count"),
            ("count__max", "count_max", "camelCase", "countMax"),
            ("a1", "a_1", "camelCase", "a1"),
            ("count", "_count", "PascalCase", "Count"),
            ("ABc", "aBc", "PascalCase", "ABc"),
        ] {
            assert_eq!(
                folded(&[earlier], later),
                Some(Folded {
                    fold,
                    spelled: spelled.to_string(),
                    other: Some(earlier.to_string()),
                }),
                "`{later}` after `{earlier}`"
            );
        }
    }

    /// Names every fold tells apart are taken together, and a name met again
    /// is the declaration it was. Turns red where the rule compares names
    /// with their case and underscores dropped, which would refuse
    /// `countmax` beside `countMax`.
    #[test]
    fn names_every_fold_tells_apart_are_taken_together() {
        assert_eq!(folded(&["countmax"], "countMax"), None);
        assert_eq!(folded(&["gauge"], "v_gauge"), None);
        assert_eq!(folded(&["session_id", "opened"], "session"), None);
        assert_eq!(folded(&["reset_slot"], "reset_slot"), None);
    }

    /// A name with no letter, or with a digit before its first, is no name in
    /// camelCase. Turns red where the rule asks only whether two names meet.
    #[test]
    fn a_name_a_fold_leaves_no_name_of_is_refused_alone() {
        for (name, spelled) in [("_", ""), ("__", ""), ("_1x", "1x")] {
            assert_eq!(
                folded(&[], name),
                Some(Folded {
                    fold: "camelCase",
                    spelled: spelled.to_string(),
                    other: None,
                }),
                "`{name}`"
            );
        }
        assert_eq!(folded(&[], "_x"), None);
        assert_eq!(folded(&[], "x_1"), None);
    }

    const ROOT: &str =
        r#"xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0""#;

    /// The refusal of `document`, as a message and the line it sits on.
    fn swept(document: &str, dialect: Dialect) -> Result<(), (String, Option<u32>)> {
        let tree = roxmltree::Document::parse(document).expect("a well-formed document");
        reject_folded(&tree.root_element(), "t", dialect)
            .map_err(|refusal| (refusal.error.to_string(), refusal.location.line))
    }

    fn variables(datamodel: &str, inner: &str) -> String {
        format!(
            "<scxml {ROOT} initial=\"s\" datamodel=\"{datamodel}\">\n<datamodel>\n\
             <data id=\"countMax\" sce:type=\"uint32\" expr=\"0\"/>\n{inner}\n</datamodel>\n\
             <state id=\"s\"/>\n</scxml>"
        )
    }

    /// Two variables of one machine, on the later one's line, naming both and
    /// the spelling. Turns red where the sweep is not asked of a statechart's
    /// `<data id>`.
    #[test]
    fn two_variables_of_a_static_machine_are_refused_on_the_later() {
        let (message, line) = swept(
            &variables(
                "sce-static",
                r#"<data id="count_max" sce:type="uint32" expr="0"/>"#,
            ),
            Dialect::Statechart,
        )
        .expect_err("one member, two variables");
        assert_eq!(
            message,
            "<data id=\"count_max\">: variable 'count_max' and variable 'countMax' are two names \
             of this document, and both are 'count_max' in snake_case: names of one kind are told \
             apart in snake_case, camelCase and PascalCase whichever language is generated, so \
             rename one of them"
        );
        assert_eq!(line, Some(4));
    }

    /// Under a script data model an id is the script engine's name, and a
    /// child written in `<content>` is another machine. Turns red where the
    /// rule is asked of every `<data id>`, or of a document as one scope.
    #[test]
    fn a_variable_meets_only_the_variables_of_its_own_static_machine() {
        assert_eq!(
            swept(
                &variables("ecmascript", r#"<data id="count_max" expr="0"/>"#),
                Dialect::Statechart
            ),
            Ok(())
        );
        let child = format!(
            "<scxml {ROOT} initial=\"s\" datamodel=\"sce-static\">\n<datamodel>\n\
             <data id=\"countMax\" sce:type=\"uint32\" expr=\"0\"/>\n</datamodel>\n\
             <state id=\"s\"><invoke type=\"scxml\" id=\"kid\"><content>\n\
             <scxml {ROOT} initial=\"c\" datamodel=\"sce-static\">\n<datamodel>\n\
             <data id=\"count_max\" sce:type=\"uint32\" expr=\"0\"/>\n</datamodel>\n\
             <state id=\"c\"/>\n</scxml>\n</content></invoke></state>\n</scxml>"
        );
        assert_eq!(swept(&child, Dialect::Statechart), Ok(()));
    }

    /// An act no fold leaves a name of. A variable cannot be one: its id
    /// begins with a letter (`scxml_identifier::is_variable_identifier`), so
    /// each fold of it does. Turns red where the sweep keeps only what
    /// [`Apart::take`] finds between two names.
    #[test]
    fn an_act_of_underscores_alone_is_refused() {
        let (message, line) = swept(
            &acting("", r#"<sce:action name="__" effect="notice"/>"#),
            Dialect::Statechart,
        )
        .expect_err("no method");
        assert_eq!(
            message,
            "<sce:action name=\"__\">: host action '__' is '' in camelCase, which is no name: a \
             name begins with a letter once its leading underscores are dropped, so rename it"
        );
        assert_eq!(line, Some(4));
        for id in crate::name_folds::short_names() {
            if crate::scxml_identifier::is_variable_identifier(&id) {
                assert_eq!(folded(&[], &id), None, "`{id}`");
            }
        }
    }

    fn acting(imports: &str, acts: &str) -> String {
        format!(
            "<scxml {ROOT} initial=\"s\" datamodel=\"sce-static\">\n{imports}\n\
             <state id=\"s\"><onentry>\n{acts}\n</onentry></state>\n</scxml>"
        )
    }

    /// An act is one method of the host interface however often it is called,
    /// and two acts a fold spells alike are one method declared twice. A
    /// statechart that imports a seam names no act of its own. Turns red where
    /// the second call of an act is read as a second act, or where a call
    /// through a seam is.
    #[test]
    fn two_acts_of_one_machine_are_refused_and_one_act_called_twice_is_not() {
        let twice = r#"<sce:action name="resetSlot" effect="notice"/>
<sce:action name="resetSlot" effect="notice"/>"#;
        assert_eq!(swept(&acting("", twice), Dialect::Statechart), Ok(()));
        let pair = r#"<sce:action name="resetSlot" effect="notice"/>
<sce:action name="reset_slot" effect="notice"/>"#;
        let (message, line) =
            swept(&acting("", pair), Dialect::Statechart).expect_err("one method, two acts");
        assert!(
            message.contains("host action 'reset_slot' and host action 'resetSlot'")
                && message.contains("'reset_slot' in snake_case"),
            "{message}"
        );
        assert_eq!(line, Some(5));
        assert_eq!(
            swept(
                &acting(
                    r#"<sce:import kind="seam" src="desk.scxml" as="desk"/>"#,
                    pair
                ),
                Dialect::Statechart
            ),
            Ok(())
        );
    }

    /// The arguments of one act are the parameters of one method; two acts
    /// may each take an argument of a spelling. Turns red where an argument's
    /// scope is the machine.
    #[test]
    fn two_arguments_of_one_act_are_refused_and_of_two_acts_are_not() {
        let one = r#"<sce:action name="store" effect="notice"><sce:arg name="rawValue" expr="1"/><sce:arg name="raw_value" expr="2"/></sce:action>"#;
        let (message, _) =
            swept(&acting("", one), Dialect::Statechart).expect_err("one parameter, twice");
        assert!(
            message.contains("argument 'raw_value' and argument 'rawValue'"),
            "{message}"
        );
        let two = r#"<sce:action name="store" effect="notice"><sce:arg name="rawValue" expr="1"/></sce:action>
<sce:action name="keep" effect="notice"><sce:arg name="raw_value" expr="2"/></sce:action>"#;
        assert_eq!(swept(&acting("", two), Dialect::Statechart), Ok(()));
    }

    /// The aliases of one document's imports, of a statechart and of a forge
    /// document alike. Turns red where the alias is left out of [`KINDS`] or
    /// held for one dialect alone.
    #[test]
    fn two_import_aliases_of_one_document_are_refused_in_either_dialect() {
        let imports = r#"<sce:import kind="enum" src="fuel.scxml" as="fuelKind"/>
<sce:import kind="enum" src="fuel2.scxml" as="fuel_kind"/>"#;
        for dialect in [Dialect::Statechart, Dialect::Forge] {
            let (message, line) =
                swept(&acting(imports, ""), dialect).expect_err("one type, two aliases");
            assert!(
                message.contains("import alias 'fuel_kind' and import alias 'fuelKind'"),
                "{message}"
            );
            assert_eq!(line, Some(3));
        }
    }

    /// The variants of one enum are one type's enumerators whichever `<data>`
    /// holds them, and a `<sce:variant>` of another kind of document names
    /// none. Turns red where a variant's scope is the `<data>` it is written
    /// in, or where the kind of the document is not asked.
    #[test]
    fn two_variants_of_one_enum_are_refused_across_its_data_elements() {
        let data = r#"<data id="low"><sce:variant name="dot" value="0"/></data>
<data id="high"><sce:variant name="Dot" value="1"/></data>"#;
        let document = |kind: &str| {
            format!(
                "<scxml {ROOT} sce:kind=\"{kind}\" name=\"pair_kind\">\n<datamodel>\n{data}\n\
                 </datamodel>\n</scxml>"
            )
        };
        let (message, line) =
            swept(&document("enum"), Dialect::Forge).expect_err("one enumerator, two variants");
        assert!(
            message.contains("enum variant 'Dot' and enum variant 'dot'")
                && message.contains("'dot' in snake_case"),
            "{message}"
        );
        assert_eq!(line, Some(4));
        assert_eq!(swept(&document("codec"), Dialect::Forge), Ok(()));
    }

    fn procedure(kind: &str, members: &str) -> String {
        format!(
            "<scxml {ROOT} sce:kind=\"{kind}\" name=\"pair\" initial=\"s\">\n{members}\n\
             <final id=\"s\"/>\n</scxml>"
        )
    }

    /// A datum and a helper of one procedure are members of one record, and
    /// the same two elements in a document of another kind are not. Turns red
    /// where a procedure's `<data id>` or its `<sce:helper name>` is left out
    /// of the kind, where the two are asked as two kinds, or where the kind of
    /// the document is not asked.
    #[test]
    fn two_members_of_one_procedure_are_refused_whichever_element_declares_them() {
        let data = r#"<datamodel><data id="x1" sce:type="int32" sce:direction="in"/>
<data id="x_1" sce:type="int32" sce:direction="internal"/></datamodel>"#;
        let (message, line) =
            swept(&procedure("procedure", data), Dialect::Forge).expect_err("one member, two data");
        assert_eq!(
            message,
            "<data id=\"x_1\">: procedure member 'x_1' and procedure member 'x1' are two names \
             of this document, and both are 'x1' in camelCase: names of one kind are told apart \
             in snake_case, camelCase and PascalCase whichever language is generated, so rename \
             one of them"
        );
        assert_eq!(line, Some(3));
        let helper = r#"<datamodel><data id="seedKey" sce:type="int32" sce:direction="in"/></datamodel>
<sce:helper name="SeedKey" returns="int32"/>"#;
        let (message, line) = swept(&procedure("procedure", helper), Dialect::Forge)
            .expect_err("one member, a datum and a helper");
        assert!(
            message.starts_with(
                "<sce:helper name=\"SeedKey\">: procedure member 'SeedKey' and procedure member \
                 'seedKey' are two names of this document, and both are 'seed_key' in snake_case"
            ),
            "{message}"
        );
        assert_eq!(line, Some(3));
        let apart = r#"<datamodel><data id="seed" sce:type="int32" sce:direction="in"/></datamodel>
<sce:helper name="seedKey" returns="int32"/>"#;
        assert_eq!(
            swept(&procedure("procedure", apart), Dialect::Forge),
            Ok(())
        );
        for other in ["validator", "condition"] {
            assert_eq!(
                swept(&procedure(other, data), Dialect::Forge),
                Ok(()),
                "{other}"
            );
            assert_eq!(
                swept(&procedure(other, helper), Dialect::Forge),
                Ok(()),
                "{other}"
            );
        }
    }

    /// The alias of an import is a member of a procedure beside its data and
    /// its helpers, and of no other kind of document; two aliases stay the
    /// import alias kind's to refuse, in a procedure and in a validator, whose
    /// imports' units are all it holds under the members' spelling. Turns red
    /// where a procedure's `<sce:import as>` is left out of the kind, where a
    /// declaration is asked of the first kind that holds it alone, or where
    /// the kind is asked of a document that is no procedure.
    #[test]
    fn an_import_alias_is_a_member_of_a_procedure_and_an_alias_of_any_document() {
        let datum = r#"<sce:import kind="codec" src="frame.scxml" as="Frame"/>
<datamodel><data id="frame" sce:type="int32" sce:direction="in"/></datamodel>"#;
        let (message, line) = swept(&procedure("procedure", datum), Dialect::Forge)
            .expect_err("one member, an alias and a datum");
        assert!(
            message.starts_with(
                "<data id=\"frame\">: procedure member 'frame' and procedure member 'Frame' are \
                 two names of this document, and both are 'frame' in snake_case"
            ),
            "{message}"
        );
        assert_eq!(line, Some(3));
        let helper = r#"<sce:import kind="filter" src="low_pass.scxml" as="seed_key"/>
<sce:helper name="seedKey" returns="int32"/>"#;
        let (message, line) = swept(&procedure("procedure", helper), Dialect::Forge)
            .expect_err("one member, an alias and a helper");
        assert!(
            message.starts_with(
                "<sce:helper name=\"seedKey\">: procedure member 'seedKey' and procedure member \
                 'seed_key' are two names of this document, and both are 'seed_key' in snake_case"
            ),
            "{message}"
        );
        assert_eq!(line, Some(3));
        for other in ["validator", "condition"] {
            assert_eq!(
                swept(&procedure(other, datum), Dialect::Forge),
                Ok(()),
                "{other}"
            );
        }
        let aliases = r#"<sce:import kind="codec" src="a.scxml" as="frameA"/>
<sce:import kind="codec" src="b.scxml" as="frame_a"/>"#;
        for kind in ["procedure", "validator"] {
            let (message, line) =
                swept(&procedure(kind, aliases), Dialect::Forge).expect_err("two aliases");
            assert!(
                message.contains("import alias 'frame_a' and import alias 'frameA'"),
                "{kind}: {message}"
            );
            assert_eq!(line, Some(3));
        }
        let apart = r#"<sce:import kind="codec" src="frame.scxml" as="frame"/>
<datamodel><data id="frameId" sce:type="int32" sce:direction="in"/></datamodel>"#;
        assert_eq!(
            swept(&procedure("procedure", apart), Dialect::Forge),
            Ok(())
        );
    }
}
