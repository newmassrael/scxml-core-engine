// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The catalogs a catalog inherits from (docs/adr/0158, D2): the one it imports, and the ones that
//! one does. Each is of the same message set and in a language further along the CLDR parent locales
//! of the language before it, so a chain of them ends.

use std::path::{Path, PathBuf};

use crate::forge::import_source::{imported, type_scope};
use crate::forge::language_tag;
use crate::forge::model::{
    CatalogMessage, ForgeDocument, ForgeImport, ForgeKind, MessageCatalogModel,
};
use crate::forge::value_type::TypeScope;

/// A refusal of what a catalog inherits: what it is about, why, and the row of the import.
pub(super) struct Refused {
    pub subject: String,
    pub detail: String,
    pub line: Option<u32>,
}

/// A catalog a catalog inherits from, and the row of the import the chain begins with.
pub(super) struct Inherited {
    pub catalog: MessageCatalogModel,
    pub line: Option<u32>,
}

impl Inherited {
    pub fn message(&self, case: &str) -> Option<&CatalogMessage> {
        self.catalog.messages.iter().find(|held| held.case == case)
    }
}

/// The document the message set `of` is, by which two catalogs are of one message set whatever alias
/// each names it by; `None` where it cannot be read.
pub(super) fn set_identity<'s>(of: &str, scope: &'s TypeScope) -> Option<&'s str> {
    let union = scope.unions.get(of).map(|held| held.identity.as_str());
    union.or_else(|| scope.enums.get(of).map(|held| held.identity.as_str()))
}

/// The catalogs `catalog` inherits from, nearest first, by the import each makes of the next, resolved
/// against `base_dir`.
pub(super) fn inherited(
    catalog: &MessageCatalogModel,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> Result<Vec<Inherited>, Refused> {
    let mut chain: Vec<Inherited> = Vec::new();
    let mut imports = imports.to_vec();
    let mut dir = base_dir.to_path_buf();
    loop {
        let of = chain.last().map_or(catalog, |held| &held.catalog);
        let parents: Vec<&ForgeImport> = imports
            .iter()
            .filter(|import| import.kind == ForgeKind::MessageCatalog)
            .collect();
        let first = chain.first().and_then(|held| held.line);
        let refused = |import: &ForgeImport, detail: String| Refused {
            subject: import.alias.clone(),
            detail,
            line: first.or(import.line),
        };
        let parent = match parents.as_slice() {
            [] => return Ok(chain),
            [parent] => *parent,
            [_, second, ..] => {
                return Err(refused(
                    second,
                    format!(
                        "'{}' imports two catalogs, and a catalog inherits from one, the next \
                         along the parent locales of its language",
                        of.name
                    ),
                ))
            }
        };
        let (read, next_imports, next_dir) = read(parent, &dir).ok_or_else(|| {
            refused(
                parent,
                format!("the catalog '{}' cannot be read", parent.src),
            )
        })?;
        let locales = language_tag::chain(&of.language);
        let held = language_tag::on_chain(&read.language);
        if !locales.iter().skip(1).any(|locale| *locale == held) {
            return Err(refused(
                parent,
                format!(
                    "'{}' is in '{}', which a text in '{}' is not inherited from: its parent \
                     locales are {}",
                    read.name,
                    read.language,
                    of.language,
                    locales.join(", ")
                ),
            ));
        }
        let scope = type_scope(&imports, &dir);
        let next_scope = type_scope(&next_imports, &next_dir);
        if set_identity(&of.of, &scope) != set_identity(&read.of, &next_scope) {
            return Err(refused(
                parent,
                format!(
                    "'{}' is of the message set '{}', and a catalog inherits from one of its own \
                     message set, '{}'",
                    read.name, read.of, of.of
                ),
            ));
        }
        let line = first.or(parent.line);
        imports = next_imports;
        dir = next_dir;
        chain.push(Inherited {
            catalog: read,
            line,
        });
    }
}

/// The catalog `import` names, with its own imports and the directory they are written relative to.
fn read(
    import: &ForgeImport,
    dir: &Path,
) -> Option<(MessageCatalogModel, Vec<ForgeImport>, PathBuf)> {
    let parsed = imported(dir, import).ok()?.parsed?;
    let ForgeDocument::MessageCatalog(model) = parsed.document else {
        return None;
    };
    let path = crate::forge::stdlib::resolve(dir, &import.src);
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    Some((model, parsed.imports, dir))
}
