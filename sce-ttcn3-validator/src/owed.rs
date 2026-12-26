// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The places a rule of docs/SCE_TEST_PROFILE.md §9.2 owes a construct, read
//! from the documents alone: every definition, member of a component type,
//! label and reference to a PTC it writes, by the name §9.5 gives it, and each
//! `execute` of the control part by its position in the suite's order (E15).
//!
//! The first check of §9.4 holds each entry of the witness to name them. A
//! place the module does not hold is then found though the witness says nothing
//! of it either: what an export leaves out of both would else be said by
//! nothing but the documents.
//!
//! A statement of a function has no name of its own. The third check owes each
//! function and each label its statements ([`crate::order`]), so what is owed
//! here is what that check begins from. The local a receive branch stores its
//! message in is owed by the alternatives that store in it, which the second
//! check holds ([`crate::form`]).

use crate::documents::{Document, Documents, Form};
use crate::form::{
    codec_functions, feature_parameter, function_names, line_record, reference, unit,
};
use crate::place::Segment;
use crate::rules::{Kind, Rule};
use crate::types::{INTEGERS, UNREADABLE_OCTETS};

/// A place of a module, as a path from its top.
type Path = Vec<Segment>;

/// The places `rule`, which translates the construct at `node` of
/// `document`, writes for it: in the types module where it is E1, and in the
/// behaviour module where it is any other.
pub fn places(documents: &Documents, document: &Document, node: usize, rule: Rule) -> Vec<Path> {
    let kind = document.nodes[node].kind;
    let name = || {
        let declared = document.nodes[node].detail.declared();
        declared.unwrap_or_default().to_string()
    };
    let definition = |segment: Segment| vec![vec![segment]];
    let member = |segment: Segment| vec![vec![Segment::ComponentType(unit(document)), segment]];
    let in_each_function = |segment: Segment| -> Vec<Path> {
        function_names(documents, document)
            .into_iter()
            .map(|function| vec![Segment::Function(function), segment.clone()])
            .collect()
    };
    match kind {
        Kind::Suite => suite(documents, document, rule),
        Kind::Types => types(documents, document),
        Kind::Template => definition(Segment::Template(unit(document))),
        Kind::PortType => match rule {
            Rule::E1 => octets(documents, document),
            _ => definition(Segment::PortType(unit(document))),
        },
        Kind::TestCase => definition(Segment::Testcase(unit(document))),
        Kind::Configuration => definition(Segment::ComponentType(unit(document))),
        Kind::Component => match rule {
            Rule::E4 => definition(Segment::ComponentType(unit(document))),
            Rule::E5 => function_names(documents, document)
                .into_iter()
                .map(|function| vec![Segment::Function(function)])
                .collect(),
            // The `goto` that ends the start of its function (E8).
            _ => Vec::new(),
        },
        Kind::ModuleParameter => definition(Segment::Modulepar(name())),
        Kind::Feature => definition(Segment::Modulepar(feature_parameter(&name()))),
        Kind::Execute => {
            let before = document.nodes[..node]
                .iter()
                .filter(|before| before.kind == Kind::Execute)
                .count();
            vec![vec![
                Segment::Control(unit(document)),
                Segment::Statement(before),
            ]]
        }
        Kind::Port | Kind::SystemPort => member(Segment::Port(name())),
        Kind::Timer => member(Segment::Timer(name())),
        Kind::Variable => member(Segment::Var(name())),
        Kind::AtomicState => match (rule, document.state(node)) {
            (Rule::E6, Some(state)) => in_each_function(Segment::Label(state.id.clone())),
            // The `alt` of a state that waits (E7).
            _ => Vec::new(),
        },
        // Its creation and its kill are statements.
        Kind::Invoke => in_each_function(Segment::Local(reference(&name()))),
        // Statements and alternatives, which the third check owes.
        Kind::TopLevelFinal | Kind::Transition | Kind::Action(_) | Kind::Elseif => Vec::new(),
        // The second check's, by the alternatives that store in it.
        Kind::Received => Vec::new(),
        // No rule translates these (`crate::rules::translations`).
        Kind::FeatureModel | Kind::CompoundState => Vec::new(),
    }
}

/// What the suite `document` itself is owed: the integer types of its types
/// module (E1), its control part (E15), and the import of each consumer's
/// module it binds a codec message type to (E16).
fn suite(documents: &Documents, document: &Document, rule: Rule) -> Vec<Path> {
    match rule {
        Rule::E1 => INTEGERS
            .iter()
            .map(|(name, _, _)| vec![Segment::Type((*name).to_string())])
            .collect(),
        Rule::E16 => documents
            .bound_modules()
            .into_iter()
            .map(|module| vec![Segment::Import(module)])
            .collect(),
        _ => vec![vec![Segment::Control(unit(document))]],
    }
}

/// The type of an event schema, an enum, a union or a codec's record view, the
/// record of each line the view holds, and the codec functions of a type a
/// system port carries (E1).
fn types(documents: &Documents, document: &Document) -> Vec<Path> {
    let name = unit(document);
    let mut owed = vec![vec![Segment::Type(name.clone())]];
    if let Form::Codec(view) = &document.form {
        for entry in view
            .entries
            .iter()
            .filter(|entry| view.has_line_record(entry))
        {
            owed.push(vec![Segment::Type(line_record(document, entry))]);
        }
    }
    if documents.carried_by_a_system_port(document) {
        owed.extend(functions(&name));
    }
    owed
}

/// What the types module declares for the port type `document` (E1,
/// docs/adr/0102, amendments of 2026-12-23 and 2026-12-26): the octets message
/// type of its bound, with its codec functions where a system port carries it,
/// and the record of octets no codec reads.
fn octets(documents: &Documents, document: &Document) -> Vec<Path> {
    let mut owed = Vec::new();
    if let Some(name) = documents.declared_octets(document) {
        if documents.octets_carried_by_a_system_port(&name) {
            owed.extend(functions(&name));
        }
        owed.push(vec![Segment::Type(name)]);
    }
    if documents.declares_unreadable(document) {
        owed.push(vec![Segment::Type(UNREADABLE_OCTETS.to_string())]);
    }
    owed
}

/// The codec functions of the message type `name`.
fn functions(name: &str) -> impl Iterator<Item = Path> {
    codec_functions(name)
        .into_iter()
        .map(|function| vec![Segment::ExternalFunction(function)])
}
