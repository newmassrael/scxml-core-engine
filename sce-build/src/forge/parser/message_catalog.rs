// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reader of a `sce:kind="message-catalog"` document (docs/adr/0158, D2):
//! the language it is in, the message set it is of and the text of each case.
//! What the message set decides, whether every case has a message and every
//! variable a message reads is a field of its case, is asked where the message
//! set is read ([`crate::forge::message_catalog::check`]).

use icu_locale_core::LanguageIdentifier;

use crate::document_source::DocumentLabel;
use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::forge::model::{CatalogMessage, ForgeKind, MessageCatalogModel, TextRun};

use super::{
    forge_source_location_of, import_aliases_of, located, require_attr, row_of, sce_children_among,
};

type Refused = Located<ForgeError>;

/// The namespace of `xml:lang`.
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// The element a refusal of the document as a whole names.
const ROOT: &str = "<scxml sce:kind=\"message-catalog\">";

/// Read a `sce:kind="message-catalog"` document into a
/// [`MessageCatalogModel`]: its `xml:lang`, its one `<sce:messages of>` and the
/// `<sce:message case>` elements below it, in document order.
pub(super) fn parse_message_catalog(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<MessageCatalogModel, Refused> {
    let doc = label.diagnostic_label;
    let name = label.identifier.to_string();
    let language = read_language(root, doc, &name)?;
    let elements: Vec<roxmltree::Node> = sce_children_among(root, &["messages"]).collect();
    let set = match elements.as_slice() {
        [] => {
            return Err(located(
                root,
                doc,
                ValidationError::MissingElement {
                    kind: ForgeKind::MessageCatalog,
                    element: "sce:messages".into(),
                },
            ))
        }
        [one] => *one,
        [_, second, ..] => {
            return Err(located(
                second,
                doc,
                ValidationError::DuplicateId {
                    kind: ForgeKind::MessageCatalog,
                    what: "element".into(),
                    id: "sce:messages".into(),
                },
            ))
        }
    };
    let of = read_message_set(&set, doc)?;
    let mut messages: Vec<CatalogMessage> = Vec::new();
    for node in sce_children_among(&set, &["message"]) {
        let message = read_message(&node, doc)?;
        if messages.iter().any(|held| held.case == message.case) {
            return Err(located(
                &node,
                doc,
                ValidationError::MessageCatalog {
                    catalog: name,
                    language,
                    detail: format!(
                        "the case '{}' has two messages; a catalog holds one for each case",
                        message.case
                    ),
                    subject: message.case,
                },
            ));
        }
        messages.push(message);
    }
    Ok(MessageCatalogModel {
        name,
        language,
        of,
        messages,
        source_location: forge_source_location_of(root, doc),
    })
}

/// The language the root declares, `xml:lang`: a Unicode language identifier
/// (UTS #35 Part 1), the language, the script, the region and the variants of a
/// BCP 47 tag, in its canonical form. An extension is refused, since what it
/// states is how a person wants a value written, which the host chooses
/// (docs/adr/0158, D5), and not what language a text is in.
fn read_language(root: &roxmltree::Node, doc: &str, catalog: &str) -> Result<String, Refused> {
    let Some(written) = root.attribute((XML_NAMESPACE, "lang")) else {
        return Err(located(
            root,
            doc,
            ValidationError::MissingAttribute {
                element: ROOT.into(),
                attr: "xml:lang".into(),
            },
        ));
    };
    let detail = match LanguageIdentifier::normalize(written) {
        Ok(canonical) if canonical == written => return Ok(canonical.into_owned()),
        Ok(canonical) => format!(
            "the language is written '{written}', whose canonical form is '{canonical}'; a \
             catalog's language is written in its canonical form"
        ),
        Err(_) => format!(
            "'{written}' is no language; write the language, and where the text is of one the \
             script, the region and the variants, as a BCP 47 tag with no extension (en, en-GB, \
             zh-Hant)"
        ),
    };
    Err(located(
        root,
        doc,
        ValidationError::MessageCatalog {
            catalog: catalog.into(),
            language: written.into(),
            subject: written.into(),
            detail,
        },
    ))
}

/// The message set a `<sce:messages>` is of: the alias of an imported union or
/// enum.
fn read_message_set(set: &roxmltree::Node, doc: &str) -> Result<String, Refused> {
    let of = require_attr(set, "of", "<sce:messages>", doc)?;
    let imported = [ForgeKind::Union, ForgeKind::Enum]
        .into_iter()
        .any(|kind| import_aliases_of(set, kind).contains(&of));
    if imported {
        return Ok(of);
    }
    Err(located(
        set,
        doc,
        ValidationError::AttributeRuleViolated {
            element: "<sce:messages>".into(),
            attr: "of".into(),
            value: of,
            rule: "the alias of the message set, a union or a closed enum the catalog imports \
                   (docs/adr/0158, D1 and D2)"
                .into(),
        },
    ))
}

/// One `<sce:message>`: the case it names and its character data, nothing
/// trimmed. An element in it is refused, since a MessageFormat 2 message is
/// text.
fn read_message(node: &roxmltree::Node, doc: &str) -> Result<CatalogMessage, Refused> {
    let case = require_attr(node, "case", "<sce:message>", doc)?;
    let mut text = String::new();
    let mut runs = Vec::new();
    for child in node.children() {
        if child.is_element() {
            return Err(located(
                &child,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:message case=\"{case}\">"),
                    attr: "child element".into(),
                    value: child.tag_name().name().into(),
                    rule: "none: a message is the text of one MessageFormat 2 message, its '<' \
                           written &lt; (docs/adr/0158, D2)"
                        .into(),
                },
            ));
        }
        if child.is_text() {
            runs.push(TextRun {
                at: text.len(),
                line: row_of(&child),
            });
            text.push_str(child.text().unwrap_or_default());
        }
    }
    Ok(CatalogMessage {
        case,
        text,
        source_line: Some(row_of(node)),
        runs,
    })
}
