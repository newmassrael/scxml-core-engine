// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The catalogs of one build (docs/adr/0158, D2, D3 and D5): of each message set at most one to a
//! language, each inheriting from the nearest of them, and one reached by every language a deployment
//! supports, whose messages are then held to that language. What a message set is written from is the
//! plans that leaves: of each case, one for each of those languages.

use std::collections::BTreeSet;
use std::path::Path;

use sce_rust_text::{Operand, Part, Plan};

use super::{compile, inherited, message_set, Held};
use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::forge::import_source::type_scope;
use crate::forge::language_tag;
use crate::forge::model::{ForgeImport, ForgeKind, MessageCatalogModel};
use crate::forge::schema_unit_type::union_holds_storage;

/// A catalog of a build: what it says, where its imports are written relative to, and the name its
/// refusals are placed in.
pub struct Member<'m> {
    pub catalog: &'m MessageCatalogModel,
    pub imports: &'m [ForgeImport],
    pub base_dir: &'m Path,
    pub document: &'m str,
}

/// What a set of catalogs is refused for.
pub enum SetRefusal {
    /// A statement of one of the catalogs.
    Catalog(Box<Located<ForgeError>>),
    /// A language the deployment supports, which no catalog of a message set is reached from.
    Unwritten { language: String, detail: String },
}

/// A message set of a build, in the languages the build supports: what its unit is written from.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageSet {
    /// The name of the document that declares it.
    pub name: String,
    pub ty: SetType,
    /// Its cases, in their declaration order.
    pub cases: Vec<SetCase>,
    /// Its catalogs, each as its [`Member::document`].
    pub catalogs: Vec<String>,
}

/// The type a message of a set is a value of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetType {
    Enum,
    /// A union, whose type names the storage of what it holds where `holds_storage`.
    Union {
        holds_storage: bool,
    },
}

/// A case of a message set, and its message.
#[derive(Debug, Clone, PartialEq)]
pub struct SetCase {
    pub name: String,
    /// Whether the case holds a record.
    pub record: bool,
    /// The fields of its record some plan reads, each at the place the plans name it by.
    pub arguments: Vec<(String, Held)>,
    /// Its plan in each language, in the order the languages are supported in.
    pub plans: Vec<(String, Plan)>,
}

/// The message sets of the catalogs `members` in each of the languages `supported`, each language in its
/// canonical form, the catalogs held to each other and to those languages; with none supported, held to
/// each other alone, and no message set.
pub fn message_sets(
    members: &[Member<'_>],
    supported: &[String],
) -> Result<Vec<MessageSet>, SetRefusal> {
    let mut sets = Vec::new();
    for (_, catalogs) in by_message_set(members) {
        for (place, member) in catalogs.iter().enumerate() {
            let name = language_tag::on_chain(&member.catalog.language);
            let twin = catalogs[..place]
                .iter()
                .find(|other| language_tag::on_chain(&other.catalog.language) == name);
            if let Some(twin) = twin {
                return Err(refused(
                    member,
                    &member.catalog.name,
                    format!(
                        "'{}' is a catalog of the message set '{}' in the same language, and a \
                         message set has one to a language",
                        twin.catalog.name, member.catalog.of
                    ),
                    None,
                ));
            }
            inherits_from_the_nearest(member, &catalogs)?;
        }
        let mut plans: Vec<Vec<(String, Plan)>> = Vec::new();
        for language in supported {
            let chain = language_tag::chain(language);
            let Some(nearest) = nearest(&chain, &catalogs) else {
                let held: Vec<String> = catalogs
                    .iter()
                    .map(|member| format!("'{}'", member.catalog.language))
                    .collect();
                return Err(SetRefusal::Unwritten {
                    language: language.clone(),
                    detail: format!(
                        "'{language}' is supported, and no catalog of the message set '{}' is in \
                         it or in a language its texts are inherited from, {}; its catalogs are in \
                         {}",
                        catalogs[0].catalog.of,
                        chain.join(", "),
                        held.join(", ")
                    ),
                });
            };
            let compiled = compile(
                nearest.catalog,
                nearest.imports,
                nearest.base_dir,
                nearest.document,
                language,
            )
            .map_err(|refusal| SetRefusal::Catalog(Box::new(refusal)))?;
            plans.resize_with(compiled.len(), Vec::new);
            for (case, held) in plans.iter_mut().zip(compiled) {
                case.push((language.clone(), held.plan));
            }
        }
        if !supported.is_empty() {
            sets.push(written(&catalogs, plans));
        }
    }
    Ok(sets)
}

/// The message set of `catalogs`, whose cases have `plans`, each in its order.
fn written(catalogs: &[&Member<'_>], plans: Vec<Vec<(String, Plan)>>) -> MessageSet {
    let first = catalogs[0];
    let scope = type_scope(first.imports, first.base_dir);
    let of = &first.catalog.of;
    let Ok(cases) = message_set(of, &scope) else {
        unreachable!("the message set of a catalog that was compiled is read");
    };
    let (name, ty) = match (scope.unions.get(of), scope.enums.get(of)) {
        (Some(union), _) => {
            let holds_storage = union_holds_storage(union);
            (union.name.clone(), SetType::Union { holds_storage })
        }
        (None, Some(ids)) => (ids.name.clone(), SetType::Enum),
        (None, None) => unreachable!("a message set is a union or an enum"),
    };
    let cases = cases.iter().zip(plans).map(|(case, mut plans)| {
        let read: BTreeSet<usize> = plans
            .iter_mut()
            .flat_map(|(_, plan)| places(plan))
            .map(|place| *place)
            .collect();
        for place in plans.iter_mut().flat_map(|(_, plan)| places(plan)) {
            *place = read.range(..*place).count();
        }
        let argument = |place: &usize| {
            let (id, held) = case
                .arguments
                .iter()
                .find(|(_, held)| matches!(held.read, Operand::Argument(at) if at == *place))?;
            Some((id.to_string(), held.operand.held()?))
        };
        SetCase {
            name: case.name.into(),
            record: case.record,
            arguments: read
                .iter()
                .map(|place| argument(place).expect("a plan reads a value a function takes"))
                .collect(),
            plans,
        }
    });
    MessageSet {
        name,
        ty,
        cases: cases.collect(),
        catalogs: catalogs
            .iter()
            .map(|member| member.document.into())
            .collect(),
    }
}

/// The places of the arguments a plan reads.
fn places(plan: &mut Plan) -> impl Iterator<Item = &mut usize> {
    let selectors = plan.selectors.to_mut().iter_mut();
    let patterns = plan.variants.to_mut().iter_mut();
    let placed = patterns
        .flat_map(|variant| variant.pattern.to_mut().iter_mut())
        .filter_map(|part| match part {
            Part::Placed(placed) => Some(placed),
            Part::Text(_) => None,
        });
    selectors
        .chain(placed)
        .filter_map(|placed| match &mut placed.operand {
            Operand::Argument(place) => Some(place),
            Operand::Literal(_) => None,
        })
}

/// The catalogs of each message set, in the order of the build. One whose message set cannot be read
/// is in none: its own check refuses it.
fn by_message_set<'s, 'm>(members: &'s [Member<'m>]) -> Vec<(String, Vec<&'s Member<'m>>)> {
    let mut sets: Vec<(String, Vec<&Member<'_>>)> = Vec::new();
    for member in members {
        let scope = type_scope(member.imports, member.base_dir);
        let Some(identity) = inherited::set_identity(&member.catalog.of, &scope) else {
            continue;
        };
        match sets.iter_mut().find(|(held, _)| held == identity) {
            Some((_, catalogs)) => catalogs.push(member),
            None => sets.push((identity.to_string(), vec![member])),
        }
    }
    sets
}

/// The catalog of `catalogs` in the first language of `chain` one of them is in.
fn nearest<'s, 'm>(chain: &[String], catalogs: &[&'s Member<'m>]) -> Option<&'s Member<'m>> {
    chain.iter().find_map(|language| {
        catalogs
            .iter()
            .copied()
            .find(|member| language_tag::on_chain(&member.catalog.language) == *language)
    })
}

/// A catalog inherits from the nearest of its message set, so a language's texts are the ones its
/// chain reaches whichever catalog of it a build starts from.
fn inherits_from_the_nearest(
    member: &Member<'_>,
    catalogs: &[&Member<'_>],
) -> Result<(), SetRefusal> {
    let Some(import) = member
        .imports
        .iter()
        .find(|import| import.kind == ForgeKind::MessageCatalog)
    else {
        return Ok(());
    };
    let inherited = inherited::inherited(member.catalog, member.imports, member.base_dir)
        .map_err(|held| refused(member, &held.subject, held.detail, held.line))?;
    let chain = language_tag::chain(&member.catalog.language);
    let (Some(parent), Some(nearest)) = (inherited.first(), nearest(&chain[1..], catalogs)) else {
        return Ok(());
    };
    if language_tag::on_chain(&parent.catalog.language)
        == language_tag::on_chain(&nearest.catalog.language)
    {
        return Ok(());
    }
    Err(refused(
        member,
        &import.alias,
        format!(
            "it inherits from '{}' in '{}', and '{}' in '{}' is nearer on the parent locales of its \
             language",
            parent.catalog.name,
            parent.catalog.language,
            nearest.catalog.name,
            nearest.catalog.language
        ),
        import.line,
    ))
}

fn refused(member: &Member<'_>, subject: &str, detail: String, line: Option<u32>) -> SetRefusal {
    let catalog = member.catalog;
    let root = || catalog.source_location.as_ref().and_then(|at| at.line);
    SetRefusal::Catalog(Box::new(Located::new(
        ValidationError::MessageCatalog {
            catalog: catalog.name.clone(),
            language: catalog.language.clone(),
            subject: subject.into(),
            detail,
        }
        .into(),
        member.document,
        line.or_else(root),
        None,
    )))
}
