// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which documents are generated from the pinned Unicode and CLDR data (docs/adr/0158, D6): those the
//! pin file is an input of, as the documents they import are.
//!
//! What a document writes answers it, before any document is generated: a message catalog, whose
//! language's rules the data holds; a codec that reads a text by a grammar, whose classes are expanded
//! from it; a value or a type of a regular expression; and a call of a builtin the data answers
//! ([`expr::unicode_vocabulary`]). A name of one written in an attribute or a text that is no
//! expression is taken for a call of it: a pin that moves then moves a digest it need not have, where
//! one left out would keep the digest of a file that changed.

use crate::forge::expr;
use crate::forge::model::ForgeKind;
use crate::forge::stdlib::SCE_NAMESPACE;

/// `unicode/pin.toml`, the versions of the data this build reads.
pub(crate) const PIN: &str = checkout_file!("unicode/pin.toml");

/// How a codec that reads a text by a grammar names its encoding.
const GRAMMAR: &str = "grammar";

/// Whether the document `text` is generated from the data. A document's comments say nothing of it; a
/// file that is no document, which one includes as a text, is read whole.
pub(crate) fn is_read_by(text: &str) -> bool {
    let Ok(document) = crate::nesting::document(text) else {
        return names_it(text);
    };
    document.descendants().any(|node| {
        let stated = |name: &str, value: &str| node.attribute((SCE_NAMESPACE, name)) == Some(value);
        stated("kind", ForgeKind::MessageCatalog.as_attr())
            || stated("encoding", GRAMMAR)
            || node.attributes().any(|held| names_it(held.value()))
            || (node.is_text() && node.text().is_some_and(names_it))
    })
}

/// Whether `text` calls a builtin the data answers, or names the type of a regular expression.
fn names_it(text: &str) -> bool {
    let is_part = |c: char| c == '_' || c.is_ascii_alphanumeric();
    let mut rest = text;
    while let Some(start) = rest.find(is_part) {
        let word = &rest[start..];
        let end = word.find(|c| !is_part(c)).unwrap_or(word.len());
        let (word, after) = word.split_at(end);
        let called = after.trim_start().starts_with('(');
        if word == expr::REGEXP_MADE
            || (called && expr::unicode_vocabulary().any(|name| name == word))
        {
            return true;
        }
        rest = after;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(root: &str, held: &str) -> String {
        format!(
            "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" \
             {root}>{held}</scxml>"
        )
    }

    #[test]
    fn a_document_is_read_for_what_the_data_answers() {
        for (root, held) in [
            ("sce:kind=\"message-catalog\" xml:lang=\"en\"", ""),
            ("sce:kind=\"codec\" sce:encoding=\"grammar\"", ""),
            ("", "<data id=\"of\" sce:type=\"regexp\"/>"),
            ("", "<assign location=\"n\" expr=\"nfkc (typed)\"/>"),
            ("", "<transition cond=\"ok and matches(t, '[a-z]+')\"/>"),
            ("", "<script>n = is_nfc(t)</script>"),
        ] {
            assert!(is_read_by(&document(root, held)), "{root} {held}");
        }
        for (root, held) in [
            ("sce:kind=\"codec\" sce:encoding=\"cbor\"", ""),
            ("sce:kind=\"union\"", "<data id=\"message-catalog\"/>"),
            ("", "<!-- nfc(t) is not called -->"),
            (
                "",
                "<log label=\"no search was made\" expr=\"research(t)\"/>",
            ),
            ("", "<assign location=\"n\" expr=\"len(t)\"/>"),
        ] {
            assert!(!is_read_by(&document(root, held)), "{root} {held}");
        }
        assert!(is_read_by("n = search(t, 'a')"), "a text of no document");
    }
}
