// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The catalogs of one build (docs/adr/0158, D2, D3 and D5): of each message set at most one to a
//! language, each inheriting from the nearest of them, and one reached by every language a deployment
//! supports, whose messages are then held to that language.

use std::path::Path;

use super::{compile, inherited};
use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::forge::import_source::type_scope;
use crate::forge::language_tag;
use crate::forge::model::{ForgeImport, ForgeKind, MessageCatalogModel};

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

/// Holds the catalogs `members` to each other, and to the languages `supported`, each in its canonical
/// form; with none supported, to each other alone.
pub fn check_set(members: &[Member<'_>], supported: &[String]) -> Result<(), SetRefusal> {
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
            if nearest.catalog.language == *language {
                // Its own generation holds it to its language.
                continue;
            }
            compile(
                nearest.catalog,
                nearest.imports,
                nearest.base_dir,
                nearest.document,
                language,
            )
            .map_err(|refusal| SetRefusal::Catalog(Box::new(refusal)))?;
        }
    }
    Ok(())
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
