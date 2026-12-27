// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A document as it is handed to the generator: what it is called, which pipeline
//! reads it, and its text once its preprocessors have run.

use crate::pipeline::Pipeline;
use std::path::{Path, PathBuf};

/// Two-role document label for the forge pipeline.
///
/// The library needs the caller's view of "what this document is called"
/// in two independent roles. Folding them back into one `&str` — as the
/// pre-2026-04-14 API did — forces the caller to pick between a stem
/// (safe for identifiers, loses the `.scxml` suffix in diagnostics) and
/// a basename (clean diagnostics, corrupts generated symbols). Neither
/// is correct for both consumers, so the type carries both explicitly.
///
/// `identifier` flows into [`crate::forge::model`] `name` fields and from there
/// into template symbol generation (Go package, C++ namespace, function
/// name). It must be extension-free or generated code breaks.
///
/// `diagnostic_label` flows into [`crate::forge::error::Located`] and XSD
/// [`crate::forge::xsd_validator::XsdErrors`]`::source_label`, surfacing as the
/// `location.file` of every NDJSON record. It must carry the document
/// **as the caller named it** — the path passed to `check` / `generate`
/// — per SCE_ERROR_CONTRACT.md §2.2, which spells out that a basename
/// is the wrong spelling here for two reasons: a consumer opens this
/// value to apply a fix, and a bare filename is openable only from the
/// one directory it happens to sit in; and `file` is an input to the
/// record's `id` hash, so a producer that shortens it cannot share a
/// dedup key with one that does not.
///
/// The artifact-facing spelling is a *different* value and is derived
/// where it is needed: `parser::artifact_label` reduces this to a
/// basename for SCE-MAP markers and provenance records, so a generated
/// tree never bakes in one machine's checkout. Same document, two
/// spellings, chosen by who reads them.
#[derive(Debug, Clone, Copy)]
pub struct DocumentLabel<'a> {
    pub identifier: &'a str,
    pub diagnostic_label: &'a str,
}

impl<'a> DocumentLabel<'a> {
    /// Both roles collapse to one label. For in-memory / WASM callers
    /// with no filesystem path — there is nothing extension-worthy to
    /// distinguish, so identifier and diagnostic label coincide.
    pub fn symmetric(label: &'a str) -> Self {
        Self {
            identifier: label,
            diagnostic_label: label,
        }
    }

    /// The label for a document read from a path a caller named: the
    /// file stem identifies it, and the path itself — exactly as given,
    /// never shortened — is what its diagnostics carry
    /// (SCE_ERROR_CONTRACT.md §2.2). Every command that reads a document
    /// from disk builds its label here, so two commands asked about one
    /// file cannot disagree on `location.file`, and therefore on `id`.
    ///
    /// A path with no final component (`/`, `..`) has no stem; the path
    /// then plays both roles rather than inventing a name.
    pub fn for_input_path(path: &'a str) -> Self {
        let identifier = Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(path);
        Self {
            identifier,
            diagnostic_label: path,
        }
    }

    /// Distinct identifier vs diagnostic-label roles. Used by the
    /// synth-invoke inline-`<content>` parser path: `identifier` is
    /// the extension-free synth name (flows into [`crate::model::SCXMLModel::name`]
    /// → template PascalCase symbols), `diagnostic_label` is the
    /// "as if on disk" filename including `.scxml` (becomes
    /// `source_location.file` → SCE-MAP markers + NDJSON
    /// `location.file`) so generated artefacts stay byte-stable
    /// against the pre-refactor disk-write era.
    pub fn asymmetric(identifier: &'a str, diagnostic_label: &'a str) -> Self {
        Self {
            identifier,
            diagnostic_label,
        }
    }
}

/// A forge source file after preprocessor expansion.
///
/// `deps` is the list of files expansion actually read — template and
/// XInclude targets. A build script needs exactly this list for
/// `cargo:rerun-if-changed`; without it, editing a template leaves the
/// generated artefact stale with nothing reporting a problem.
///
/// `positions` is the expanded text together with its map back to what
/// the author wrote. Every rejection raised against the text — parsing,
/// validation, lowering — is in expanded coordinates, and
/// [`crate::model::AuthoredPositions::authored`] is how it reaches the caller in
/// the author's. The text lives there, not in a second field, so the
/// two cannot describe different documents.
pub struct LoadedForgeSource {
    /// The post-expansion text and its map back to authored coordinates.
    pub positions: crate::model::AuthoredPositions,
    /// Files the expansion pass read, in pipeline order.
    pub deps: Vec<PathBuf>,
}

impl LoadedForgeSource {
    /// Post-expansion document text, ready for the forge parse entries.
    pub fn text(&self) -> &str {
        &self.positions.expanded
    }
}

/// Read a forge document from disk and expand its preprocessors.
///
/// The forge parse and compile entries all take already-read content,
/// which leaves every caller to perform read-then-expand for itself —
/// and a caller that skips the expansion step gets no complaint from
/// the parser about it, only a document with fewer nodes than the
/// author wrote. This is that step, written once.
///
/// The statechart route has had the equivalent since
/// [`crate::parser::SCXMLParser::parse_file`], which expands internally; a
/// forge document has no such entry because kind detection has to
/// happen before the pipeline is chosen. Callers that hold a
/// `ParsedForge` for their own reasons (the CLI parses once to serve
/// `--emit-ast`) use this and keep their parse; callers that just want
/// code use `compile_forge_file`.
///
/// Skipping this step is not silent:
/// [`crate::parser::reject_unexpanded_directives`] refuses a document that
/// still carries a directive.
pub fn load_forge_source(
    path: &Path,
    include_dirs: &[PathBuf],
) -> Result<LoadedForgeSource, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::{ForgeError, Located, XmlError};

    let label = path.to_string_lossy().into_owned();
    // A standard document is read from the library this generator embeds,
    // so a build set may list `sce:std/...` beside its own files — the way
    // a consumer generates the standard document its own documents import.
    if crate::forge::stdlib::names_standard(path) {
        let content = crate::forge::stdlib::lookup(path).ok_or_else(|| {
            Located::new(
                ForgeError::Xml(XmlError::FileNotFound {
                    path: format!("{label} (the SCE standard library built into this sce-codegen)"),
                }),
                label.clone(),
                None,
                None,
            )
        })?;
        let (text, map, deps) =
            crate::parser::expand_preprocessors(content, &label, path.parent(), include_dirs)?;
        return Ok(LoadedForgeSource {
            positions: crate::model::AuthoredPositions::new(label, text, map),
            deps,
        });
    }
    // A document outside the folder a caller confined the generator to is answered as one that is
    // not there (`confine`), which is what the arm below says of a missing file.
    let content = crate::confine::read_to_string(path).map_err(|e| {
        let error = if e.kind() == std::io::ErrorKind::NotFound {
            XmlError::FileNotFound {
                path: label.clone(),
            }
        } else {
            XmlError::Parse(format!("cannot read {label}: {e}"))
        };
        Located::new(ForgeError::Xml(error), label.clone(), None, None)
    })?;

    let (text, map, deps) =
        crate::parser::expand_preprocessors(&content, &label, path.parent(), include_dirs)?;

    Ok(LoadedForgeSource {
        positions: crate::model::AuthoredPositions::new(label, text, map),
        deps,
    })
}

pub fn classify_document(content: &str) -> Pipeline {
    use crate::forge::error::{ForgeError, ValidationError};
    match crate::forge::parser::detect_kind(content) {
        // Explicit forge kind with a recognised value.
        Ok(Some(k)) if !k.reads_as_statechart() => Pipeline::Forge,
        // No `sce:kind` attribute, `sce:kind="statechart"`, or a kind that is a
        // statechart, `test-component` (docs/SCE_TEST_PROFILE.md §11.5).
        Ok(_) => Pipeline::Scxml,
        // `sce:kind` attribute is present but the value is outside the
        // XSD enumeration. Route to forge so the schema / validator
        // emits the authoritative stage — see `Pipeline` doc comment.
        // `Validation` carries a `Box<ValidationError>` (see [`ForgeError`]
        // docs); the guard dereferences once before the inner match.
        Err(ForgeError::Validation(boxed))
            if matches!(*boxed, ValidationError::UnsupportedKind(_)) =>
        {
            Pipeline::Forge
        }
        // XML was not parseable; intent unknowable — defer to SCXML.
        Err(_) => Pipeline::Scxml,
    }
}
