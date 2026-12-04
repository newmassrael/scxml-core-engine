// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! `<sce:lift codec>` (docs/adr/0163, D12): the text codecs a statechart reads a
//! text by, each read once where the statechart is parsed, with the plan its
//! grammar reads a text by and the scope its own document names its types in.
//! The judge holds a lift to them ([`crate::forge::static_datamodel`]) and the
//! lowering writes its read from them ([`crate::forge::static_lowering`]).
//!
//! A codec is read here only where a lift names it, or where a lift names one
//! that is no text codec: a statechart imports a codec for other ends too (a
//! link's framer), which their own readers read.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::forge::error::{ForgeError, ImportError, Located};
use crate::forge::grammar::TextPlan;
use crate::forge::model::{CodecEncoding, CodecModel, ForgeDocument, ForgeKind};
use crate::forge::value_type::{TypeScope, ValueType};

/// A text codec a statechart imports, as a `<sce:lift codec>` is judged and
/// lowered by it.
#[derive(Debug, Clone)]
pub struct ImportedTextCodec {
    /// The codec document.
    pub model: CodecModel,
    /// The type a text is read into (its root's `sce:type`), named in
    /// [`Self::scope`].
    pub value_type: ValueType,
    /// The plan its grammar reads a text by, held to every check of D2 and D3
    /// that does not depend on the text it is given
    /// ([`crate::forge::grammar::plan`]).
    pub plan: TextPlan,
    /// The scope the codec's own document names its types in.
    pub scope: TypeScope,
}

/// Whether `action` is a `<sce:lift codec>`: a lift that reads its text by a
/// text codec's grammar.
pub fn is_text_lift(action: &crate::model::Action) -> bool {
    action.action_type == "sce_lift" && !action.lift_codec.trim().is_empty()
}

/// How a refusal names a `<sce:lift codec>`: the element and its codec.
pub fn construct(action: &crate::model::Action) -> String {
    format!("<sce:lift codec=\"{}\">", action.lift_codec.trim())
}

/// The alias of every codec a `<sce:lift codec>` of `model` names.
fn lifted_codecs(model: &crate::model::SCXMLModel) -> BTreeSet<String> {
    let mut aliases = BTreeSet::new();
    for block in model.content_blocks() {
        for action in block.actions() {
            action.walk(&mut |a| {
                if is_text_lift(a) {
                    aliases.insert(a.lift_codec.trim().to_string());
                }
            });
        }
    }
    aliases
}

/// Every `<sce:import kind="codec">` of `model` a lift names whose document
/// declares `sce:encoding="grammar"`, read from `base_dir` (the statechart's
/// directory), by alias. A codec a lift names whose document cannot be read,
/// is not a codec, or holds a grammar refused by a check of D2 or D3, is
/// refused where it is imported; one of another encoding is left out, and the
/// lift that names it is refused by the judge. Where a lift names a codec that
/// is no text codec of the statechart, every other codec it imports is read
/// too, each that reads a text by a grammar kept, so that the refusal names
/// the text codecs there are; one that cannot be read is left to its own
/// readers.
pub fn resolve(
    model: &crate::model::SCXMLModel,
    base_dir: &Path,
    diag_label: &str,
) -> Result<BTreeMap<String, ImportedTextCodec>, Located<ForgeError>> {
    let named = lifted_codecs(model);
    let codec_imports = || {
        model
            .forge_imports
            .iter()
            .filter(|i| i.kind == ForgeKind::Codec)
    };
    let mut codecs = BTreeMap::new();
    for import in codec_imports().filter(|i| named.contains(&i.alias)) {
        if let Some(codec) = read_text_codec(import, base_dir, diag_label)? {
            codecs.insert(import.alias.clone(), codec);
        }
    }
    if named.iter().any(|alias| !codecs.contains_key(alias)) {
        for import in codec_imports().filter(|i| !named.contains(&i.alias)) {
            if let Ok(Some(codec)) = read_text_codec(import, base_dir, diag_label) {
                codecs.insert(import.alias.clone(), codec);
            }
        }
    }
    Ok(codecs)
}

/// The codec `import` names, read from `base_dir` with the plan of its
/// grammar, or `None` where it reads no text by a grammar.
fn read_text_codec(
    import: &crate::forge::model::ForgeImport,
    base_dir: &Path,
    diag_label: &str,
) -> Result<Option<ImportedTextCodec>, Located<ForgeError>> {
    use crate::forge::import_source::{imported, Imported};
    let refused = |error: ForgeError| Located::new(error, diag_label, import.line, None);
    let Imported { source, parsed } =
        imported(base_dir, import).map_err(|failure| failure.located(|e| refused(e.into())))?;
    let parsed = parsed.ok_or_else(|| {
        refused(
            ImportError::NotForge {
                src: import.src.clone(),
            }
            .into(),
        )
    })?;
    let actual = parsed.document.kind();
    let ForgeDocument::Codec(codec) = parsed.document else {
        return Err(refused(
            ImportError::KindMismatch {
                src: import.src.clone(),
                declared: ForgeKind::Codec.to_string(),
                actual: actual.to_string(),
            }
            .into(),
        ));
    };
    if codec.encoding != CodecEncoding::Grammar {
        return Ok(None);
    }
    let codec_dir = source.path.parent().unwrap_or(base_dir);
    let scope = crate::forge::import_source::type_scope(&parsed.imports, codec_dir);
    let plan = crate::forge::grammar::plan(&codec, &scope).map_err(refused)?;
    // A grammar codec with no grammar is refused by the plan above.
    let Some(grammar) = &codec.grammar else {
        return Ok(None);
    };
    let value_type = grammar.sce_type.clone();
    Ok(Some(ImportedTextCodec {
        model: codec,
        value_type,
        plan,
        scope,
    }))
}
