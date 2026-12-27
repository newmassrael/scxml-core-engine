// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a statechart written in-line in another is called, in the artifacts of the
//! one that holds it and in a diagnostic.

/// What joins the `<invoke>` ids of an in-line child's invoke path
/// ([`crate::model::SCXMLModel::inline_invoke_path`]): `outer/inner` is the child
/// written in-line in the child that the invoke `outer` starts. An invoke id
/// is an XML name, which holds no `/`.
pub const INLINE_INVOKE_PATH_SEPARATOR: &str = "/";

/// The provenance (`// From:`) of a machine whose author wrote its document
/// in-line: the provenance of the document whose text holds it, then `#` and
/// its invoke path, the ids of the `<invoke>`s that lead to it from that
/// document, outermost first (`resources/233/test233.scxml#_invoke_0`). An id
/// is the one the author wrote, or the one the parser generates for an
/// `<invoke>` that names none (`_invoke_<n>`).
///
/// The one spelling of "the child written in-line in document D at invoke I".
/// It names the file the author edits and the place in it, never a file a run
/// writes: the sourcemap names the same child by the same invoke path
/// (`scxml_invoke_path`) beside the rows of that file its symbols were
/// written on. A document with no recorded provenance (one compiled from a
/// string) gives the children it holds none either.
pub fn inline_child_provenance(document: &str, invoke_path: &str) -> String {
    if document.is_empty() {
        return String::new();
    }
    inline_child_label(document, invoke_path)
}

/// The name a machine whose author wrote it in-line is parsed and judged
/// under, which every diagnostic about it carries until it is placed on a row
/// its author wrote (`model::CarriedOrigin::place`): the document whose text
/// holds it, as the caller named that document, then `#` and its invoke path
/// (`/path/to/host.scxml#outer/_invoke_0`).
///
/// [`inline_child_provenance`]'s spelling, with the document as a diagnostic
/// names it rather than as an artifact does (SCE_ERROR_CONTRACT.md §2.2): a
/// record no authored row can be given names the file the author opens and
/// the child inside it, never a file a run writes.
pub fn inline_child_label(document: &str, invoke_path: &str) -> String {
    format!("{document}#{invoke_path}")
}

/// The infix that names a machine synthesized from `<invoke type="scxml">`
/// inline `<content>` (SCE_MESH.md §mesh-14 rule 5 + §mesh-9.6.6). Single source
/// of truth so the parser, the validator, and any future synthesizer
/// agree on the reserved string.
pub const SYNTH_INVOKE_INFIX: &str = "__sce_synth_invoke__";
