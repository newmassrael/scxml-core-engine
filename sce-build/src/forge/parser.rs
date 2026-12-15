// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Forge parser — extracts kind-specific models from Extended SCXML.
//
// Reads `sce:kind` on <scxml> root and dispatches to kind-specific parsing.
// Also handles inline kinds on <data> elements within statechart documents.

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::error::{
    ForgeError, Located, SourceLocation, TestProfileRule, ValidationError, WorkerSharedStateReason,
    XmlError,
};
use crate::forge::expression_site::{ExpressionSite, WrittenAt};
use crate::forge::model::*;
use crate::forge::value_type::{
    Bound, Composition, CountPlace, TypeRefusal, ValueType, WrittenType,
};
use crate::read_ledger;
use crate::DocumentLabel;

mod seam;
mod tensor_graph;

/// Construct a [`Located<ForgeError>`] from a node + the enclosing
/// document's diagnostic label.
///
/// The `name` parameter here plays the `diagnostic_label` role of
/// [`DocumentLabel`] — it ends up verbatim in `location.file` on the
/// wire. Callers must never pass a pure identifier (model name / stem),
/// or downstream tooling loses the `.scxml` suffix it needs to open
/// the source.
///
/// Uses `roxmltree::Document::text_pos_at` on the node's byte range
/// start to recover the (line, col) from libxml2's point of view.
/// Every raise-site in this module that has a node in scope runs
/// through here so location data on diagnostics is uniform: a consumer
/// reading `xml/schema-validation` and `validation/missing-attribute`
/// records gets the same shape of location hint for both.
///
/// ⚠ The position is the ATTRIBUTE's when the error is about one: the
/// record's `actual` must occur on the line it names
/// (`SCE_ERROR_CONTRACT.md` §3.1.1), and an element's attributes span
/// lines. Located at the element's first line, `sce:underlying-type=
/// "float32"` three lines down sent a consumer to a line without the
/// token (measured 2026-09-21). The attribute is found by what the record
/// says it observed, so every variant is placed by the one rule the wire
/// is held to, with no table of which variant names which attribute.
///
/// ⚠ And the record's `actual` is that attribute's value AS WRITTEN when
/// the record names its decoded value and the document escapes it
/// (`list&lt;int64&gt;` for `list<int64>`): the decoded token occurs on
/// no line (§3.1.1). The id keeps the decoded value
/// (`restate_actual`). This is the rule a handful of sites applied one by
/// one through `value_as_written`, applied where every node-placed refusal
/// passes.
pub(crate) fn located<E: Into<ForgeError>>(
    node: &roxmltree::Node,
    name: &str,
    err: E,
) -> Located<ForgeError> {
    use crate::forge::diagnostic::SingleDiagnostic;
    let err = err.into();
    let actual = err.diagnostic_payload().actual;
    let (pos, as_written) = token_place(node, actual.as_deref());
    Located::new(err, name, Some(pos.row), Some(pos.col)).with_as_written(as_written)
}

/// A `related` site on `node` (SCE_ERROR_CONTRACT.md §2.4), placed by the rule
/// [`located`] places a record by: where `actual` begins on the element, or
/// where the element begins when the site names no token. The site's `actual`
/// is the token as written, as a record's is.
pub(crate) fn related_at(
    node: &roxmltree::Node,
    name: &str,
    role: crate::forge::error::RelatedRole,
    actual: Option<String>,
) -> crate::forge::error::RelatedSite {
    let (pos, as_written) = token_place(node, actual.as_deref());
    let actual = match as_written {
        Some(crate::forge::error::AsWritten::Text(text)) => Some(text),
        _ => actual,
    };
    crate::forge::error::RelatedSite {
        role,
        location: SourceLocation {
            file: name.to_string(),
            line: Some(pos.row),
            col: Some(pos.col),
        },
        actual,
    }
}

/// Where on `node` the token `actual` begins, by the rule [`located`] places a
/// record by: for a producer that keeps a row and a column of its own rather
/// than a [`Located`], as the XInclude and `<sce:use>` expanders do. The
/// element's start when `actual` is `None`.
pub(crate) fn token_position(node: &roxmltree::Node, actual: Option<&str>) -> roxmltree::TextPos {
    token_place(node, actual).0
}

/// Where on `node` the token `actual` begins, and the token as written when
/// the document escapes the value it decodes to: the one rule a record and
/// each of its `related` sites are placed by (SCE_ERROR_CONTRACT.md §2.2).
fn token_place(
    node: &roxmltree::Node,
    actual: Option<&str>,
) -> (roxmltree::TextPos, Option<crate::forge::error::AsWritten>) {
    let input = node.document().input_text();
    let actual = actual.filter(|a| !a.is_empty());
    let observed = actual.and_then(|actual| observed_attribute(node, actual));
    let as_written = observed.as_ref().and_then(|attribute| {
        let actual = actual?;
        let written = input.get(attribute.range_value())?;
        (attribute.value() == actual && written != actual)
            .then(|| crate::forge::error::AsWritten::Text(written.to_string()))
    });
    // `col` is where `actual` begins (SCE_ERROR_CONTRACT.md §2.2): the token
    // as the record reports it, found in the observed attribute, or in the
    // element's start tag when no attribute holds it (a tag name); the
    // element's start when the record reports none.
    let token = match &as_written {
        Some(crate::forge::error::AsWritten::Text(text)) => Some(text.as_str()),
        _ => actual,
    };
    let find_in = |range: std::ops::Range<usize>, token: &str| {
        input
            .get(range.clone())
            .and_then(|text| text.find(token))
            .map(|offset| range.start + offset)
    };
    // In the attribute's value first, so `n` in `count="n"` is the value
    // and not the `n` of `count`; then in the whole attribute, for a record
    // that reports the attribute's name.
    let start = match (&observed, token) {
        (Some(attribute), Some(token)) => find_in(attribute.range_value(), token)
            .or_else(|| find_in(attribute.range(), token))
            .unwrap_or(attribute.range().start),
        (None, Some(token)) => find_in(start_tag(node), token).unwrap_or(node.range().start),
        (Some(attribute), None) => attribute.range().start,
        (None, None) => node.range().start,
    };
    (node.document().text_pos_at(start), as_written)
}

/// The byte range of `node`'s start tag: from its `<` to the first `>`
/// after it, or the whole node when the text holds no `>`.
fn start_tag(node: &roxmltree::Node) -> std::ops::Range<usize> {
    let range = node.range();
    let input = node.document().input_text();
    input
        .get(range.clone())
        .and_then(|text| text.find('>'))
        .map_or(range.clone(), |end| range.start..range.start + end + 1)
}

/// The 1-based row `node` starts on — what a model element records as its
/// `line`.
fn row_of(node: &roxmltree::Node) -> u32 {
    node.document().text_pos_at(node.range().start).row
}

/// The attribute of `node` that holds the value `actual` a record reports as
/// observed — its value, else its qualified name, else the first value
/// containing it — or `None` when no attribute does. `actual` is not empty:
/// an empty value is contained in every attribute and names none.
fn observed_attribute<'a, 'input>(
    node: &roxmltree::Node<'a, 'input>,
    actual: &str,
) -> Option<roxmltree::Attribute<'a, 'input>> {
    let qualified = |a: &roxmltree::Attribute| match a.namespace() {
        Some(ns) => node
            .lookup_prefix(ns)
            .map_or_else(|| a.name().to_string(), |p| format!("{p}:{}", a.name())),
        None => a.name().to_string(),
    };
    // `actual` is the value as written (SCE_ERROR_CONTRACT.md §2.1), which is
    // the decoded value unless it holds an entity reference (`list&lt;int64&gt;`).
    let input = node.document().input_text();
    node.attributes()
        .find(|a| a.value() == actual)
        .or_else(|| {
            node.attributes()
                .find(|a| input.get(a.range_value()) == Some(actual))
        })
        .or_else(|| node.attributes().find(|a| qualified(a) == actual))
        .or_else(|| node.attributes().find(|a| a.value().contains(actual)))
}

/// The refusal of a child element its parent does not take, located at
/// the child. `allowed` names the children the parent does take, by local
/// name.
///
/// Both sides are spelled as the document spells them: the offending tag
/// with the prefix it was written with, and each candidate with the
/// prefix this document binds to the SCE namespace — so a candidate is
/// text that can stand where the offending tag stands.
///
/// ⚠ Where the XSD is available it refuses a stray child first, so these
/// sites are what a build WITHOUT the schema (a vendored crate, `wasm32`)
/// has in its place — which is why they must speak the same closed set
/// the schema does rather than a sentence about it.
pub(crate) fn unexpected_child(
    child: &roxmltree::Node,
    doc_name: &str,
    parent: String,
    allowed: &[&str],
) -> Located<ForgeError> {
    let written = written_tag(child);
    let sce_prefix = sce_prefix_of(child);
    located(
        child,
        doc_name,
        ValidationError::UnexpectedChildElement {
            parent,
            child: written,
            allowed: allowed
                .iter()
                .map(|local| format!("{sce_prefix}:{local}"))
                .collect(),
        },
    )
}

/// `node`'s tag with the prefix this document binds to its namespace.
fn written_tag(node: &roxmltree::Node) -> String {
    let name = node.tag_name().name();
    match node
        .tag_name()
        .namespace()
        .and_then(|ns| node.lookup_prefix(ns))
    {
        Some(prefix) if !prefix.is_empty() => format!("{prefix}:{name}"),
        _ => name.to_string(),
    }
}

/// Refuse the first SCE element under `root` the parse just recorded in
/// `recording` did not read — one written where no reader looks for it —
/// and hand back the ledger for the attribute check its caller owns.
///
/// ⚠ Such an element was dropped without a word until 2026-09-24: a
/// `<sce:helper>` written under a procedure's `<scxml>` root rather than its
/// `<datamodel>` was never parsed, and the refusal that followed named the
/// call that used it.
///
/// Where another element of the document was asked for the name, the
/// element is misplaced rather than unknown, and the refusal says where it
/// is read: offering the names its parent takes as renames would send the
/// author to change a name that was right (`validation/misplaced-element`).
fn refuse_unread(
    recording: read_ledger::Recording,
    root: &roxmltree::Node,
    doc_name: &str,
) -> Result<read_ledger::Ledger, Located<ForgeError>> {
    let ledger = recording.finish();
    read_ledger::refuse_unread(&ledger, root, |unread| {
        let parent = format!("<{}>", written_tag(&unread.parent));
        match &unread.belongs_under {
            Some(home) => misplaced_child(&unread.element, doc_name, parent, home),
            None => unexpected_child(&unread.element, doc_name, parent, &unread.asked),
        }
    })?;
    Ok(ledger)
}

/// The refusal of an SCE element written under a parent that does not take
/// it while `home` does, located at the element, with `home` as the
/// `destination` site the move goes to (SCE_ERROR_CONTRACT.md §2.4). Both
/// tags are spelled as the document spells them.
fn misplaced_child(
    child: &roxmltree::Node,
    doc_name: &str,
    parent: String,
    home: &roxmltree::Node,
) -> Located<ForgeError> {
    let under = written_tag(home);
    located(
        child,
        doc_name,
        ValidationError::MisplacedElement {
            parent,
            child: written_tag(child),
            belongs_under: under.clone(),
        },
    )
    // The destination's tag, where its name begins after the `<`.
    .related_to(related_at(
        home,
        doc_name,
        crate::forge::error::RelatedRole::Destination,
        Some(under),
    ))
}

/// The refusal of an element that takes exactly one of several FORMS —
/// `<sce:capacity source="deploy" key="…"/>` or `<sce:capacity const="…"/>`
/// — and writes none of them or more than one; `None` when it writes
/// exactly one. Each form is a set of unqualified attributes and is named
/// by its first. `asserts` says whether a written attribute asserts its
/// form: `until-eof="false"` is written and asserts nothing.
///
/// The form that starts second, in document order, is the one too many:
/// its first attribute as written is the record's `actual`, and the record
/// stands there. With none asserted there is nothing on the row to report,
/// and it stands at the element.
fn exactly_one_form(
    node: &roxmltree::Node,
    doc_name: &str,
    element: String,
    forms: &[&[&str]],
    asserts: impl Fn(&roxmltree::Attribute) -> bool,
) -> Option<Located<ForgeError>> {
    let mut asserted: Vec<usize> = Vec::new();
    let mut first_attribute: Vec<String> = Vec::new();
    for attribute in node
        .attributes()
        .filter(|a| a.namespace().is_none() && asserts(a))
    {
        if let Some(form) = forms.iter().position(|f| f.contains(&attribute.name())) {
            if !asserted.contains(&form) {
                asserted.push(form);
                first_attribute.push(attribute.name().to_string());
            }
        }
    }
    if asserted.len() == 1 {
        return None;
    }
    Some(located(
        node,
        doc_name,
        ValidationError::ExactlyOneAttribute {
            element,
            alternatives: forms.iter().map(|form| form[0].to_string()).collect(),
            extra: first_attribute.get(1).cloned(),
        },
    ))
}

/// The element under `datamodel` that declares the codec field `id` —
/// where a refusal of that field stands, so [`located`] reaches the
/// attribute it names on the row that holds it. `datamodel` itself when no
/// element carries that `id`.
///
/// ⚠ The codec's post-parse validators judge a field from its model and
/// raised every refusal at `datamodel`, whose attributes hold none of the
/// values reported: `count="len"` naming a later field was reported on
/// the `<datamodel>` row, rows above the `<sce:repeat>` that wrote it.
fn field_element<'a, 'input>(
    datamodel: &roxmltree::Node<'a, 'input>,
    id: &str,
) -> roxmltree::Node<'a, 'input> {
    datamodel
        .descendants()
        .find(|node| {
            node.is_element()
                && node.tag_name().namespace() == Some(SCE_NAMESPACE)
                && node.attribute("id") == Some(id)
        })
        .unwrap_or(*datamodel)
}

/// Build a `Located<ForgeError>` from a stored line number rather than
/// a live `roxmltree::Node`. Used by post-loop validators whose anchor
/// element is no longer in scope but whose line was captured during
/// parsing (e.g. `ProcedureTransition.line`, `ProcedureState.line`).
fn located_at_line<E: Into<ForgeError>>(
    name: &str,
    line: Option<u32>,
    err: E,
) -> Located<ForgeError> {
    Located::new(err.into(), name, line, None)
}

/// SCE Protocol-Synthesis RFC §synth-5-O — build the per-IR-node
/// `SourceLocation` for a forge model root.
///
/// Mirrors [`crate::parser::source_location_of`] so the SCXML and Forge
/// halves of the parser populate the same provenance shape and the
/// `forge::provenance` walker can keep one invariant. Computes (line,
/// col) from `roxmltree::Document::text_pos_at` on the node's byte-range
/// start so XInclude / sce:template composition flow through unchanged
/// — the outer `expand_preprocessors` already remaps `node.range()` to
/// the authored source file before the parse_* helpers see the node.
///
/// `source_name` is the same `diagnostic_label` threaded through
/// [`DocumentLabel`] and [`located`], reduced HERE to the document's file
/// name.
///
/// ⚠ THE TWO READERS OF THIS FIELD WANT DIFFERENT THINGS, and one value
/// cannot be both. A diagnostic is consumed where it was produced, so
/// `location.file` has to say where to look — a path
/// (SCE_ERROR_CONTRACT.md §2.2, "A consumer opens it to apply a fix").
/// This location is COMMITTED: it becomes the `SCE-MAP:` marker in
/// generated source and the sourcemap sidecar beside it, and those
/// reproduce byte for byte from any checkout. A path would record where
/// the build ran — `regen-reproduces` regenerates in a temp worktree and
/// caught exactly that, the marker turning into
/// `/tmp/tmp.XXXX/tests/forge/resources/….scxml`.
///
/// So the marker carries the document's identity, which this tree already
/// takes to be its file stem (a dotted stem is refused for the same
/// reason). An earlier note here said the alignment let "an author-side
/// tool open the same file for both"; it cannot, and the half that has to
/// give is the one whose output is committed.
#[inline]
fn forge_source_location_of(node: &roxmltree::Node, source_name: &str) -> Option<SourceLocation> {
    let pos = node.document().text_pos_at(node.range().start);
    Some(SourceLocation {
        file: crate::parser::artifact_label(source_name),
        line: Some(pos.row),
        col: Some(pos.col),
    })
}

/// Detect the `sce:kind` attribute on the `<scxml>` root element.
/// Returns `None` if no `sce:kind` is present (defaults to statechart).
///
/// Errors carry a file name but not always a line — an XML parse
/// failure is raised before the DOM exists, so no node anchors the
/// location. Callers that need a file label should pass one via
/// the higher-level `parse_forge_with_imports` entry point; this
/// lower-level helper reports the file-less version.
pub fn detect_kind(content: &str) -> Result<Option<ForgeKind>, ForgeError> {
    let doc = roxmltree::Document::parse(content).map_err(|e| XmlError::from_roxmltree(&e))?;
    let root = doc.root_element();
    Ok(detect_kind_from_node(&root)?)
}

/// Single-parse entry point: detect kind and parse forge document in one pass.
/// Returns `None` if the document is a statechart (no `sce:kind` or `sce:kind="statechart"`).
pub fn parse_forge(
    content: &str,
    label: DocumentLabel<'_>,
) -> Result<Option<ForgeDocument>, Located<ForgeError>> {
    parse_forge_with_imports(content, label).map(|opt| opt.map(|pf| pf.document))
}

/// Single-parse entry point that also extracts `<sce:import>` declarations.
/// Returns `None` if the document is a statechart (no `sce:kind` or `sce:kind="statechart"`).
///
/// XSD validation runs as the first step: the document is checked against
/// `schemas/sce-forge.xsd` (W3C wrapper importing the `sce:` namespace
/// extension schema). Any violation — bad enum value, malformed
/// `sce:bit-size`, missing required attribute on `<sce:field>` /
/// `<sce:entry>` / `<sce:import>` — is rejected here with line/column
/// info before any kind-specific parsing runs. If the schema cannot be
/// located (e.g. `sce-build` vendored without the `schemas/` directory),
/// validation is silently skipped — see
/// `xsd_validator::validate_or_skip` for the rationale.
pub fn parse_forge_with_imports(
    content: &str,
    label: DocumentLabel<'_>,
) -> Result<Option<ParsedForge>, Located<ForgeError>> {
    // The fact `parse` of docs/adr/0189 (D3): keyed by the text and its label,
    // verified by the inputs the parse read. A parse resolves each named bound
    // its document writes (`crate::limits`) and reads any file through
    // `crate::confine`, which record those reads; the schema it is validated
    // against and the registry it reads are fixed for the process. So a parse
    // is made once per thread for as long as what it read holds, given again
    // with its reads replayed, and made again when one of them changed. Each
    // walk of a statechart's imports parses every document it reaches, and
    // one generation runs many of them.
    // A form of a generic (docs/adr/0209, D5) is read as a part of a
    // document, so its parse is another fact than the parse of a document of
    // the same text.
    let key = (
        label.identifier.to_string(),
        label.diagnostic_label.to_string(),
        content.to_string(),
        crate::forge::field_walk::in_form(),
    );
    crate::query::get("parse", key, || {
        let started = crate::timings::is_recording().then(std::time::Instant::now);
        let parsed = parse_forge_with_imports_and_plugin(content, label, &[]);
        if let Some(started) = started {
            crate::timings::parsed(label.diagnostic_label, started.elapsed());
        }
        parsed
    })
}

/// A document parsed again is the parse made under the limits it read, and
/// the run reports those limits as read either way.
#[cfg(test)]
mod parse_query_tests {
    use super::*;
    use crate::limits::{self, Limits};

    const SEALED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="sealed" sce:event-name="service.request.seal">
  <datamodel>
    <data id="cose" sce:type="bytes[cose_sealed=4480]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

    fn parsed() -> String {
        let parsed = parse_forge_with_imports(SEALED, DocumentLabel::symmetric("sealed.scxml"))
            .expect("the schema parses")
            .expect("a forge document");
        format!("{parsed:?}")
    }

    /// Turns red if a parse is given again under limits that resolve its
    /// bound to another number (mass-licensing claim 20: a build script that
    /// builds one document as written and the next larger was given the
    /// first parse and refused the second document).
    #[test]
    fn a_parse_under_other_limits_is_made_again() {
        let as_written = {
            let _scope = limits::scope(&Limits::none());
            parsed()
        };
        let larger = {
            let _scope = limits::scope(&Limits::parse(["cose_sealed=9000"]).unwrap());
            parsed()
        };
        assert!(as_written.contains("4480"), "{as_written}");
        assert!(larger.contains("9000"), "{larger}");
    }

    /// Turns red if a parse given again stops reporting the limits it read:
    /// a deployment's name would then read as one no element takes.
    #[test]
    fn a_parse_given_again_reports_the_limits_it_read() {
        let limits = Limits::parse(["cose_sealed=9000"]).unwrap();
        let first = {
            let _scope = limits::scope(&limits);
            parsed()
        };
        let _scope = limits::scope(&limits);
        assert_eq!(limits::unused(), ["cose_sealed"]);
        let again = parsed();
        assert_eq!(again, first);
        assert!(limits::unused().is_empty());
        assert_eq!(limits::declared(), ["cose_sealed"]);
    }
}

/// Plugin-aware variant of [`parse_forge_with_imports`] (deploy-yaml
/// plugin consumer). Validates `<sce:extern>` declarations against the
/// composed registry view (baseline + caller-supplied plugin
/// extensions). Additive-composition lock: plugin entries extend the baseline;
/// any baseline-shadowing was already rejected at plugin LOAD time
/// per [`crate::forge::target_plugin::parse_target_plugin_yaml`]'s
/// `BaselineConflict` arm, so the plugin slice arriving here is
/// guaranteed conflict-free.
///
/// The baseline-only [`parse_forge_with_imports`] delegates here with an
/// empty plugin slice — deploy-unaware callers (`parse_forge`,
/// `compile_forge_with_imports`) preserve baseline-only validation.
pub fn parse_forge_with_imports_and_plugin(
    content: &str,
    label: DocumentLabel<'_>,
    plugin: &[crate::forge::target_plugin::PluginSymbol],
) -> Result<Option<ParsedForge>, Located<ForgeError>> {
    // Diagnostic label surfaces in `XsdErrors.source_label` and every
    // `Located<ForgeError>::file`. The identifier only kicks in when
    // a kind-specific parser writes it into a model `name` field
    // (e.g. `TransformModel.name`). Keeping the two roles separated
    // from the top of the pipeline means downstream callers cannot
    // accidentally fold a `.scxml` suffix into generated symbols or
    // drop one from wire diagnostics.
    let diag = label.diagnostic_label;
    let xsd_outcome = crate::forge::xsd_validator::validate_or_skip(content, diag)
        .map_err(|e| Located::new(XmlError::SchemaValidation(e).into(), diag, None, None))?;
    // A build that cannot validate must not report the same success as one that
    // did; `warn_if_not_validated` is shared with the statechart parser entry
    // point so both say it the same way, once.
    crate::forge::xsd_validator::warn_if_not_validated(xsd_outcome);

    let doc = roxmltree::Document::parse(content)
        .map_err(|e| Located::new(XmlError::from_roxmltree(&e).into(), diag, None, None))?;
    let root = doc.root_element();

    // Open before the first read: `sce:kind` below is an `sce:` attribute
    // the parse asks for, and a read made before the recording opened
    // would be refused as unread when it closes.
    let recording = read_ledger::Recording::open(&root);

    let kind = match detect_kind_from_node(&root) {
        Ok(None) => return Ok(None),
        // A statechart, and a `test-component`, which is one
        // (docs/SCE_TEST_PROFILE.md §11.5): the statechart parser's.
        Ok(Some(k)) if k.reads_as_statechart() => return Ok(None),
        Ok(Some(k)) => k,
        Err(e) => return Err(located(&root, diag, e)),
    };

    if !kind.is_supported() {
        return Err(located(
            &root,
            diag,
            ValidationError::UnsupportedKind(kind.to_string()),
        ));
    }

    // Every forge parse entry funnels through here, so this is the one
    // place that can hold the "document has been expanded" precondition
    // for all of them. Placed after kind detection on purpose: a
    // statechart returns `Ok(None)` above and keeps routing to the SCXML
    // pipeline, whose `parse_file` runs the expander itself.
    crate::parser::reject_unexpanded_directives(&root, diag)?;

    // The SCXML elements a forge document writes (its `<datamodel>`, the
    // `<data>` in it) are held to the content model the statechart parser
    // holds them to, before any kind reader asks for a child by name:
    // `crate::scxml_content_model` says what a child written elsewhere cost.
    // The root is a declaration's, which holds no state.
    crate::scxml_content_model::refuse_outside_content_model(
        &root,
        diag,
        crate::scxml_content_model::Role::Declaration,
    )?;

    // Placed here for the same reason as the line above: every forge
    // parse funnels through this function, so one call covers every
    // caller — the CLI's generate and check routes, the document-set
    // route, and whatever calls it next. A check wired at the call sites
    // instead is one a new call site can be written without.
    //
    // ⚠ AFTER the statechart early-return, because statecharts carry a
    // different `sce:` vocabulary (`sce:req` on states and transitions,
    // the datamodel families) that this list does not describe. Running
    // it on them would refuse valid documents; the two vocabularies want
    // two lists, and only one of them has been measured.
    reject_unknown_sce_attrs(content, diag)?;

    // The names this document declares and refers to, against the grammar
    // the generated code needs of them — the sweep the statechart parser
    // runs, under the forge dialect. Before any kind-specific parse, for
    // the reason the statechart parser gives: the tree is still in hand,
    // so the refusal names the attribute's own row.
    crate::scxml_identifier::reject_malformed(
        &root,
        diag,
        crate::scxml_identifier::Dialect::Forge,
    )?;

    let imports = parse_imports(&root, diag)?;
    // docs/adr/0166, D1: the parameters a generic declares, read for every
    // kind so a kind that takes none refuses a declaration by name, and every
    // use held to them before a kind's reader meets a `$`.
    let mut parameters = crate::forge::type_param::read_parameters(&root, kind, diag)?;
    crate::forge::type_param::hold_uses(
        &root,
        &parameters,
        diag,
        crate::forge::type_param::Uses::Every,
    )?;
    // ADR 0057 §3: a feature condition is read in a statechart only. One on an
    // import of another kind's document would be read by nothing.
    if let Some(gated) = sce_children(&root, "import").find(|import| {
        import
            .attribute(crate::product_line::CONDITION_ATTRIBUTE)
            .is_some()
    }) {
        return Err(located(
            &gated,
            diag,
            ValidationError::FeatureGateUnsupported {
                element: "sce:import".into(),
                reason: format!(
                    "a feature condition is read in a statechart only, and this is a {} document",
                    kind.as_attr()
                ),
            },
        ));
    }
    let mut externs = parse_externs(&root, diag, plugin)?;
    // Read for every kind here rather than by each kind's parser: the
    // basis is about the document's kind, not about its content.
    let kind_basis = crate::forge::kind_basis::read(&root, kind, diag)?;
    // The document's own claims, for every kind: a forge document is one
    // artifact and its root is the one node every kind has, so the root is
    // where the document as a whole claims a requirement (docs/adr/0106,
    // item G3). Read by the reader both families share, so the duplicate
    // rule and the token split are the statechart's.
    let requirements = crate::parser::collect_sce_req(&root, || "<scxml>".to_string(), diag)?;
    let document = parse_forge_from_node(&root, label, kind)?;

    // C5 auto-inject (spec §synth-5-E):
    // a buffer-pool with `cache-policy: maintain` triggers FSM-driven
    // cache call sites in the buffer-pool template (link_arm_tx +
    // link_arm_rx). To keep `<sce:extern>` author-required for
    // discoverability and to preserve atomic C's sidecar emit invariant
    // ("every extern that reached the build pipeline is visible in
    // `<snake>_externs.{rs,h}`"), the parser appends 3 synthetic
    // ExternDeclaration entries here. Author authoring of the cache
    // trio is forbidden per `pool/cache-maintenance-misplaced`
    // (rejected in `parse_externs` above), so no
    // duplicates are possible at this point.
    if let crate::forge::model::ForgeDocument::BufferPool(ref bp) = document {
        if bp.cache_policy == crate::forge::model::CachePolicy::Maintain {
            externs.extend(synthesize_cache_externs());
        }
    }

    let cycles = parse_cycles(&root, diag)?;
    // A forge document's markers are read on EVERY element, by the
    // channel `sce-codegen unresolved` and `--strict-unresolved` read them
    // through. Walked here, through that channel's own function, so the
    // reads land on this parse's ledger before it refuses what nothing
    // read — otherwise a `<data sce:unresolved>` the report lists would be
    // refused as unread by the parse that precedes it.
    crate::unresolved_check::markers_in(&root, diag);
    let ledger = refuse_unread(recording, &root, diag)?;
    // ⚠ The schema admits any `sce:` attribute on a W3C element laxly, so
    // one nothing reads was dropped without a word until 2026-09-28
    // (`crate::read_ledger` says why the grammar cannot say it).
    read_ledger::refuse_unread_attributes(&ledger, &root, diag)?;
    // The same wrapper takes an unqualified attribute the Recommendation does
    // not define for its element, and these parsers read only what they know
    // (`crate::scxml_attributes` says what that let through).
    crate::scxml_attributes::refuse_unknown_scxml_attributes(&root, diag)?;
    // docs/adr/0166, D4: a generic is checked once, here where it is read,
    // with its parameters abstract and at each member of a numeric class.
    // After the read ledger has closed, since the judgement at a member reads
    // the document again, with a ledger of its own. What it reached through a
    // place an import types is kept with the parameters, judged where the
    // imports are read.
    //
    // docs/adr/0209, D5: a generic that holds a static statement is checked
    // form by form, each form read and checked as a generic is, and what the
    // forms read is kept for the same judgement of their imports.
    // A document with no form to read is checked as it is written, so none
    // goes unchecked.
    if crate::forge::field_walk::holds(&root) {
        parameters.forms = crate::forge::field_walk::check(&root, content, label)?;
    }
    if parameters.forms.is_empty() {
        parameters.residual =
            crate::forge::check_once::check(&root, content, label, kind, &parameters)?;
    }
    // docs/adr/0169, D2 item 5: the cost of a call of a generic compared with
    // its budget once, where it is read, so a refusal needs no instance. A
    // generic that imports, or takes a type or an algorithm parameter, is
    // judged on each instance alone (`cost_term::check_generic` says why).
    if parameters.forms.is_empty()
        && !parameters.bounds.is_empty()
        && parameters.types.is_empty()
        && parameters.algorithms.is_empty()
        && imports.is_empty()
    {
        if let crate::forge::model::ForgeDocument::Algorithm(algorithm) = &document {
            let at = sce_children(&root, "signature").next().unwrap_or(root);
            crate::forge::cost_term::check_generic(algorithm)
                .map_err(|refused| located(&at, diag, refused))?;
        }
    }

    Ok(Some(ParsedForge {
        document,
        imports,
        externs,
        cycles,
        kind_basis,
        requirements,
        parameters,
        instance: None,
    }))
}

/// Parse an INLINE kind: a `<data>` element inside a statechart that
/// takes the role a `<scxml>` root takes in a standalone forge document.
///
/// The owner's decision, 2026-09-22: an inline kind is a standalone kind
/// declared in place. So it reaches the same per-kind parsers through
/// [`parse_forge_from_node`] rather than a parallel reader — the one this
/// replaced was 200 lines that understood four kinds, and understood
/// three of them differently from the document form.
///
/// `imports` comes from the statechart root, because the statechart is
/// where an author declares them and an inline kind is part of that
/// document. `compile_forge_from_parsed` narrows the list to the aliases
/// the kind actually names (`forge::import_use`), so an inline kind does
/// not drag its host's other imports into its emitted code.
pub fn parse_inline_forge(
    element: &roxmltree::Node,
    label: DocumentLabel<'_>,
    kind: ForgeKind,
    imports: Vec<crate::forge::model::ForgeImport>,
) -> Result<ParsedForge, Located<ForgeError>> {
    let diag = label.diagnostic_label;
    crate::parser::reject_unexpanded_directives(element, diag)?;
    reject_unknown_sce_attrs_below(element, diag)?;
    crate::scxml_identifier::reject_malformed(
        element,
        diag,
        crate::scxml_identifier::Dialect::Forge,
    )?;

    let recording = read_ledger::Recording::open(element);
    let externs = parse_externs(element, diag, &[])?;
    let document = parse_forge_from_node(element, label, kind)?;
    let cycles = parse_cycles(element, diag)?;
    // The `sce:` attributes are the statechart's to check: its parse read
    // this element's `sce:kind` before this recording opened, and this
    // recording hands what it read outward when it closes
    // (`crate::read_ledger`).
    refuse_unread(recording, element, diag)?;

    Ok(ParsedForge {
        document,
        imports,
        externs,
        cycles,
        // An inline kind is part of its statechart, whose root carries the
        // basis; a `<sce:kind-basis>` inside the `<data>` is refused as
        // misplaced by the statechart's read.
        kind_basis: None,
        // An inline kind is a node of its statechart: a claim on it is the
        // statechart's, read by the statechart's walk, not the kind's own.
        requirements: Vec::new(),
        parameters: Default::default(),
        instance: None,
    })
}

/// Parse `<sce:cycle>` declarations from the document root.
///
/// ⚠ The ORDER is what this element exists to carry, and it is the
/// document's to state rather than the value space's to imply — see
/// [`crate::forge::model::Cycle`] for the measurement that settled it.
/// Everything checked here is SHAPE; whether each step names a real
/// variant needs the imported enum, so that lives in
/// [`crate::forge::cycle_check::check`].
fn parse_cycles(
    root: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<crate::forge::model::Cycle>, Located<ForgeError>> {
    use crate::forge::model::{Cycle, CycleStep};

    let mut cycles: Vec<Cycle> = Vec::new();
    for child in sce_children(root, "cycle") {
        let need = |attr: &str| -> Result<String, Located<ForgeError>> {
            match child.attribute(attr) {
                Some(s) if !s.trim().is_empty() => Ok(s.trim().to_string()),
                _ => Err(located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: "<sce:cycle>".into(),
                        attr: attr.into(),
                    },
                )),
            }
        };
        let id = need("id")?;
        let of = need("of")?;

        if cycles.iter().any(|c| c.id == id) {
            return Err(located(
                &child,
                doc_name,
                ValidationError::DuplicateId {
                    kind: ForgeKind::Transform,
                    what: "cycle id".into(),
                    id,
                },
            ));
        }

        let mut steps: Vec<CycleStep> = Vec::new();
        for step in sce_children(&child, "step") {
            let name = match step.attribute("name") {
                Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                _ => {
                    return Err(located(
                        &step,
                        doc_name,
                        ValidationError::MissingAttribute {
                            element: "<sce:step>".into(),
                            attr: "name".into(),
                        },
                    ))
                }
            };
            // ⚠ A repeated stop is refused rather than deduplicated. The
            // cursor's position is an index into this sequence, so one
            // name in two places is two different positions with the
            // same value — `next` from either would be ambiguous, and
            // silently picking the first is a guess about which the
            // author meant.
            if steps.iter().any(|s: &CycleStep| s.name == name) {
                return Err(located(
                    &step,
                    doc_name,
                    ValidationError::DuplicateId {
                        kind: ForgeKind::Transform,
                        what: format!("step in cycle '{id}'"),
                        id: name,
                    },
                ));
            }
            let when = step
                .attribute("when")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            steps.push(CycleStep {
                name,
                when_spelling: when
                    .as_ref()
                    .and_then(|_| AttributeSpelling::of(&step, None, "when")),
                when,
            });
        }

        // ⚠⚠ A cycle with fewer than two stops is refused. `next` and
        // `prev` on a one-element cycle both return that element, so
        // every navigation is a no-op — the document would describe a
        // choice the user cannot make, and nothing downstream would say
        // so. An empty one is the same failure with nothing at all in
        // it.
        if steps.len() < 2 {
            return Err(located(
                &child,
                doc_name,
                ValidationError::EmptyCollection {
                    kind: ForgeKind::Transform,
                    what: format!(
                        "second <sce:step> in cycle '{id}' (a cycle of {} cannot be navigated)",
                        steps.len()
                    ),
                },
            ));
        }

        // ⚠ Captured HERE because this is the last place the element is in
        // scope. `cycle_check` runs long after the document is closed, and
        // without the line its rejection can only name the file.
        let line = row_of(&child);
        cycles.push(Cycle {
            id,
            of,
            steps,
            line: Some(line),
        });
    }
    Ok(cycles)
}

/// C5 helper: build the 3 cache-maintenance ExternDeclaration entries
/// from `BASELINE_SYMBOLS`. Called when a buffer-pool with
/// `cache-policy: maintain` is parsed, before `ParsedForge` is
/// returned. Sourcing the sig/abi from the registry avoids drift
/// against `BASELINE_SYMBOLS` — a future spec edit that reshapes
/// the cache trio's signature flows through automatically.
///
/// The synthesized entries carry `line: None` because they are not
/// authored at any source line — the build pipeline is the author.
/// Downstream sidecar emit (atomic C) treats `line: None` no
/// differently from author-supplied entries.
fn synthesize_cache_externs() -> Vec<crate::forge::model::ExternDeclaration> {
    use crate::forge::intrinsic_registry::{lookup_symbol, CACHE_MAINTENANCE_TRIO};
    use crate::forge::model::ExternDeclaration;

    CACHE_MAINTENANCE_TRIO
        .iter()
        .map(|&name| {
            let s = lookup_symbol(name).expect(
                "CACHE_MAINTENANCE_TRIO must reference BASELINE_SYMBOLS entries — \
                 a future spec edit that drops one of the cache trio symbols from \
                 BASELINE_SYMBOLS must also drop it here, or this expect() fires.",
            );
            ExternDeclaration {
                name: s.name.to_string(),
                sig: s.sig.to_string(),
                abi: s.abi.as_attr().to_string(),
                crate_name: s.crate_name.to_string(),
                line: None,
            }
        })
        .collect()
}

/// Scan `<sce:extern>` children of the document root and validate
/// each against the §synth-5-I baseline registry (SCE Protocol-Synthesis RFC
/// §synth-5-I). Mirrors `parse_imports` shape — parse-time
/// rejection — but raises one of four distinct `ValidationError`
/// variants per failure axis (`ExternSymbolNotInWhitelist` /
/// `ExternAbiMismatch` / `ExternSignatureMismatch` /
/// `ExternOrderingUnspecified`).
///
/// The author signals an extern declaration with:
/// ```xml
/// <sce:extern name="sce_atomic_load_acquire_u32"
///             sig="(*const u32) -> u32"
///             abi="c"
///             crate="sce_intrinsics_runtime"/>
/// ```
/// The `crate` attribute is optional — when absent the registry
/// entry's canonical `crate_name` (today, `sce_intrinsics_runtime`)
/// is used. `name`, `sig`, `abi` are required; an absent attribute
/// raises through the shared `MissingAttribute` validator (mirrors
/// `<sce:import>` precedent).
///
/// Returns the parsed declarations in document order so downstream
/// codegen consumers can emit `extern "..." {}` blocks deterministically.
fn parse_externs(
    root: &roxmltree::Node,
    doc_name: &str,
    plugin: &[crate::forge::target_plugin::PluginSymbol],
) -> Result<Vec<crate::forge::model::ExternDeclaration>, Located<ForgeError>> {
    use crate::forge::extern_validator::{validate_extern_with_plugin, ExternFailure};
    use crate::forge::intrinsic_registry::lookup_symbol;
    use crate::forge::model::ExternDeclaration;

    let mut declarations = Vec::new();

    for child in sce_children(root, "extern") {
        let name = child
            .attribute("name")
            .ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: "<sce:extern>".into(),
                        attr: "name".into(),
                    },
                )
            })?
            .to_string();

        let sig = child
            .attribute("sig")
            .ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: "<sce:extern>".into(),
                        attr: "sig".into(),
                    },
                )
            })?
            .to_string();

        let abi = child
            .attribute("abi")
            .ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: "<sce:extern>".into(),
                        attr: "abi".into(),
                    },
                )
            })?
            .to_string();

        // C5 (spec §synth-5-E): author authoring
        // of the cache-maintenance trio is forbidden. The cache calls
        // are FSM-driven and emitted by the buffer-pool kind on
        // lifecycle edges; a duplicate author declaration would
        // silently invite the class of bugs ("the maintenance call
        // sits in the wrong place") that the FSM-driven design
        // prevents. Fires BEFORE atomic A's whitelist validator so
        // that even though the cache trio IS in the whitelist (so a
        // naive author would think the declaration is legal), the
        // author-guard rejects it with a more specific repair message.
        if crate::forge::intrinsic_registry::is_cache_maintenance_trio(&name) {
            return Err(located(
                &child,
                doc_name,
                ValidationError::PoolCacheMaintenanceMisplaced {
                    attempted_symbol: name,
                },
            ));
        }

        // Closed-set lookup + abi/sig match per §synth-5-I.
        // Map each ExternFailure variant 1:1 onto its spec-verbatim
        // ValidationError variant (per `feedback_spec_mirror_parity.md`).
        // Plugin slice extends the lookup (additive composition);
        // empty for deploy-unaware entry points so baseline-only
        // semantics are preserved unchanged.
        match validate_extern_with_plugin(&name, &sig, &abi, plugin) {
            Ok(()) => {}
            Err(ExternFailure::NotInWhitelist { candidates }) => {
                return Err(located(
                    &child,
                    doc_name,
                    ValidationError::ExternSymbolNotInWhitelist { name, candidates },
                ));
            }
            Err(ExternFailure::AbiMismatch { expected, actual }) => {
                return Err(located(
                    &child,
                    doc_name,
                    ValidationError::ExternAbiMismatch {
                        name,
                        expected: expected.as_attr().to_string(),
                        actual,
                    },
                ));
            }
            Err(ExternFailure::SignatureMismatch { expected, actual }) => {
                return Err(located(
                    &child,
                    doc_name,
                    ValidationError::ExternSignatureMismatch {
                        name,
                        expected,
                        actual,
                    },
                ));
            }
            Err(ExternFailure::OrderingUnspecified { base, candidates }) => {
                return Err(located(
                    &child,
                    doc_name,
                    ValidationError::ExternOrderingUnspecified {
                        base,
                        candidates: candidates.iter().map(|s| s.to_string()).collect(),
                    },
                ));
            }
        }

        // `crate` attribute is optional — fall back to the registry
        // entry's canonical `crate_name`. Baseline-source resolves to
        // the §synth-5-I baseline's canonical crate (`sce_intrinsics_runtime`
        // today). Plugin-source resolves to the plugin entry's optional
        // `crate` field, falling through to an empty string when the
        // plugin author left it unset (vendor crate already in the
        // deploy's downstream `Cargo.toml`; §synth-5-I example
        // plugin file omits `crate` on every entry). Empty string here
        // surfaces to downstream codegen consumers as "use the deploy's
        // ambient resolution".
        let crate_name = match child.attribute("crate") {
            Some(c) => c.to_string(),
            None => match lookup_symbol(&name) {
                Some(s) => s.crate_name.to_string(),
                None => plugin
                    .iter()
                    .find(|p| p.name == name)
                    .and_then(|p| p.crate_name.clone())
                    .unwrap_or_default(),
            },
        };

        let line = Some(row_of(&child));
        declarations.push(ExternDeclaration {
            name,
            sig,
            abi,
            crate_name,
            line,
        });
    }

    Ok(declarations)
}

// ── Kind detection from parsed node ────────────────────────────

/// Visible to the statechart parser, which holds the same already-parsed
/// root and must not re-parse the document to ask the routing question
/// SCE_ERROR_CONTRACT.md §4.1 makes it answer.
pub(crate) fn detect_kind_from_node(
    root: &roxmltree::Node,
) -> Result<Option<ForgeKind>, Box<ValidationError>> {
    let kind_val = match sce_attr(root, "kind") {
        Some(v) => v,
        None => return Ok(None),
    };
    match ForgeKind::from_attr(&kind_val) {
        Some(kind) => Ok(Some(kind)),
        None => Err(Box::new(ValidationError::UnsupportedKind(kind_val))),
    }
}

fn parse_forge_from_node(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
    kind: ForgeKind,
) -> Result<ForgeDocument, Located<ForgeError>> {
    // RFC §synth-5-B "Test vector": v1 supports algorithm kind (B2) and
    // codec kind (codec test vectors). Reject `<sce:test-vector>` elements
    // declared under any other kind here so the rejection anchors at
    // the offending element rather than at codegen time.
    if !matches!(kind, ForgeKind::Algorithm | ForgeKind::Codec) {
        // Looked up without the read ledger: this asks in order to refuse,
        // and an ask on the ledger names what the root accepts.
        let test_vector = root.children().find(|n| {
            n.is_element()
                && n.tag_name().namespace() == Some(SCE_NAMESPACE)
                && n.tag_name().name() == "test-vector"
        });
        if let Some(tv_node) = test_vector {
            return Err(located(
                &tv_node,
                label.diagnostic_label,
                ValidationError::TestVectorUnsupportedKind {
                    name: label.identifier.to_string(),
                    kind,
                },
            ));
        }
    }
    match kind {
        ForgeKind::Transform => parse_transform(root, label).map(ForgeDocument::Transform),
        ForgeKind::Lookup => parse_lookup(root, label).map(ForgeDocument::Lookup),
        ForgeKind::Condition => parse_condition(root, label).map(ForgeDocument::Condition),
        ForgeKind::Codec => parse_codec(root, label).map(ForgeDocument::Codec),
        ForgeKind::Validator => parse_validator(root, label).map(ForgeDocument::Validator),
        ForgeKind::Procedure => parse_procedure(root, label).map(ForgeDocument::Procedure),
        ForgeKind::Filter => parse_filter(root, label).map(ForgeDocument::Filter),
        ForgeKind::Interpolation => {
            parse_interpolation(root, label).map(ForgeDocument::Interpolation)
        }
        ForgeKind::Timer => parse_timer(root, label).map(ForgeDocument::Timer),
        ForgeKind::Observer => parse_observer(root, label).map(ForgeDocument::Observer),
        ForgeKind::Algorithm => parse_algorithm(root, label).map(ForgeDocument::Algorithm),
        ForgeKind::Link => parse_link(root, label).map(ForgeDocument::Link),
        ForgeKind::BufferPool => parse_buffer_pool(root, label).map(ForgeDocument::BufferPool),
        ForgeKind::Worker => parse_worker(root, label).map(ForgeDocument::Worker),
        ForgeKind::BoundedCollection => {
            parse_bounded_collection(root, label).map(ForgeDocument::BoundedCollection)
        }
        ForgeKind::Enum => parse_enum(root, label).map(ForgeDocument::Enum),
        ForgeKind::EventSchema => parse_event_schema(root, label).map(ForgeDocument::EventSchema),
        ForgeKind::Queue => parse_queue(root, label).map(ForgeDocument::Queue),
        ForgeKind::FeatureModel => {
            parse_feature_model(root, label).map(ForgeDocument::FeatureModel)
        }
        ForgeKind::BroadcastLog => {
            parse_broadcast_log(root, label).map(ForgeDocument::BroadcastLog)
        }
        ForgeKind::TextTemplate => {
            parse_text_template(root, label).map(ForgeDocument::TextTemplate)
        }
        ForgeKind::Union => parse_union(root, label).map(ForgeDocument::Union),
        ForgeKind::TestTemplate => {
            parse_test_template(root, label).map(ForgeDocument::TestTemplate)
        }
        ForgeKind::TestPortType => {
            parse_test_port_type(root, label).map(ForgeDocument::TestPortType)
        }
        ForgeKind::TestConfiguration => {
            parse_test_configuration(root, label).map(ForgeDocument::TestConfiguration)
        }
        ForgeKind::TestCase => parse_test_case(root, label).map(ForgeDocument::TestCase),
        ForgeKind::TestSuite => parse_test_suite(root, label).map(ForgeDocument::TestSuite),
        ForgeKind::Properties => parse_properties(root, label).map(ForgeDocument::Properties),
        ForgeKind::Exploration => parse_exploration(root, label).map(ForgeDocument::Exploration),
        ForgeKind::View => parse_view(root, label).map(ForgeDocument::View),
        ForgeKind::Inductive => parse_inductive(root, label).map(ForgeDocument::Inductive),
        ForgeKind::Seam => seam::parse_seam(root, label).map(ForgeDocument::Seam),
        ForgeKind::TensorGraph => {
            tensor_graph::parse_tensor_graph(root, label).map(ForgeDocument::TensorGraph)
        }
        // A `test-component` is a statechart (docs/SCE_TEST_PROFILE.md
        // §11.5), read by the statechart parser.
        kind @ (ForgeKind::Statechart | ForgeKind::TestComponent) => Err(located(
            root,
            label.diagnostic_label,
            ValidationError::WrongPipeline {
                kind,
                pipeline: crate::Pipeline::Forge,
            },
        )),
    }
}

// ── Kind-parser surface ────────────────────────────────────────
//
// Every `parse_X` below returns `Result<_, Located<ForgeError>>` and
// raises through the shared `located()` helper at each failure site,
// anchoring the diagnostic at the most specific DOM node the error
// refers to (a particular `<data>`, a `<state>`, the `<datamodel>`
// container, or the `<scxml>` root when nothing more precise is in
// scope). Upstream consumers branch on `stage + location` — so keeping
// the line data tight to the offending element is the contract this
// layer exists to serve.
//
// **Label contract** — each top-level kind parser takes `label:
// DocumentLabel<'_>` and threads the two roles explicitly at every
// use site:
//
//     fn parse_X(root, label: DocumentLabel<'_>) -> ... {
//         let datamodel = find_child(root, "datamodel").ok_or_else(||
//             located(root, label.diagnostic_label, …))?;
//         // …
//         Ok(XModel { name: label.identifier.to_string(), … })
//     }
//
// No local alias. `label.diagnostic_label` goes into every `located()`
// and helper that writes `location.file`; `label.identifier` is used
// once at the model construction site. Mixing the two — threading
// `label.diagnostic_label` into model `name` — would fold `.scxml`
// into generated Go/C++/Kotlin symbols.

// ── Transform parsing ──────────────────────────────────────────

fn parse_transform(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<TransformModel, Located<ForgeError>> {
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Transform,
                element: "datamodel".into(),
            },
        )
    })?;

    let mut inputs = Vec::new();
    let mut outputs = Vec::new();

    for data in data_children(&datamodel) {
        let field = parse_forge_field(&data, label.diagnostic_label)?;
        match field.direction {
            Direction::In => inputs.push(field),
            Direction::Out => outputs.push(field),
            Direction::Internal => {
                return Err(located(
                    &data,
                    label.diagnostic_label,
                    ValidationError::InvalidDirection {
                        kind: ForgeKind::Transform,
                        direction: "internal".into(),
                        field: field.id,
                    },
                ));
            }
        }
    }

    if inputs.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Transform,
                what: "input field".into(),
            },
        ));
    }
    if outputs.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Transform,
                what: "output field".into(),
            },
        ));
    }

    for out in &outputs {
        if out.expr.is_none() {
            // ⚠ WHICH question this raises depends on whether the author
            // already said they do not know the answer.
            //
            // `sce:unresolved` MEANS "this value is not decided yet". A
            // field carrying it and no `expr` is not an author who forgot
            // an attribute — it is an author who declared the very thing
            // `expr` would have to state. Answering them with
            // `validation/missing-attribute` sends them to write the
            // expression they just said they cannot write, and the
            // placeholder id they DID supply — the one naming what has to
            // be settled, and by whom — never appears in the refusal.
            //
            // Both refusals are fatal, and deliberately so: there is
            // nothing to generate either way. What changes is the question
            // the author is handed. `--strict-unresolved` is not the fix
            // for this, because it is opt-in and this document cannot be
            // built with or without it.
            //
            // The marker is read through `collect_sce_unresolved`, the
            // same reader `unresolved_check` uses, so a marker spelling
            // added to `MarkerKind` is understood here on the day it is
            // added rather than on the day someone remembers this site.
            let node =
                data_children(&datamodel).find(|d| d.attribute("id") == Some(out.id.as_str()));
            let unresolved = node.as_ref().and_then(|d| {
                crate::parser::collect_sce_unresolved(d, label.diagnostic_label)
                    .into_iter()
                    .find(|m| m.kind == crate::provenance::MarkerKind::Unresolved)
            });
            if let Some(marker) = unresolved {
                return Err(located(
                    node.as_ref().unwrap_or(&datamodel),
                    label.diagnostic_label,
                    ValidationError::UnresolvedPlaceholder {
                        // The spelling `forge_markers` uses, so the two
                        // paths that can raise this code do not describe
                        // the same element two ways.
                        element: format!("<data id=\"{}\">", out.id),
                        id: marker.id,
                        reason: marker.reason,
                    },
                ));
            }
            return Err(located(
                &datamodel,
                label.diagnostic_label,
                ValidationError::MissingAttribute {
                    element: format!("Transform output field '{}'", out.id),
                    attr: "expr".into(),
                },
            ));
        }
    }

    Ok(TransformModel {
        name: label.identifier.to_string(),
        inputs,
        outputs,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

// ── Lookup parsing ─────────────────────────────────────────────

fn parse_lookup(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<LookupModel, Located<ForgeError>> {
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Lookup,
                element: "datamodel".into(),
            },
        )
    })?;

    // Carry the source `<data>` node alongside the value so the
    // post-loop policy validators can anchor diagnostics at the
    // element that declared `sce:default` / `sce:on-miss` instead of
    // collapsing to the surrounding `<datamodel>`. Node is `Copy`,
    // so the struct is cheap to pass around.
    struct DataAttr<'a, 'input: 'a> {
        value: String,
        node: roxmltree::Node<'a, 'input>,
    }

    let mut input: Option<ForgeField> = None;
    let mut output: Option<ForgeField> = None;
    let mut entries = Vec::new();
    let mut explicit_default: Option<DataAttr> = None;
    let mut on_miss_attr: Option<DataAttr> = None;

    for data in data_children(&datamodel) {
        let dir = sce_attr(&data, "direction");

        if dir.as_deref() == Some("in") {
            input = Some(parse_forge_field(&data, label.diagnostic_label)?);
        } else if dir.as_deref() == Some("out") {
            output = Some(parse_forge_field(&data, label.diagnostic_label)?);
        } else {
            if let Some(def) = sce_attr(&data, "default") {
                explicit_default = Some(DataAttr {
                    value: def,
                    node: data,
                });
            }
            if let Some(oms) = sce_attr(&data, "on-miss") {
                on_miss_attr = Some(DataAttr {
                    value: oms,
                    node: data,
                });
            }
            entries.extend(parse_sce_entries(&data, label.diagnostic_label)?);
        }
    }

    let input = input.ok_or_else(|| {
        located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Lookup,
                element: "input field (sce:direction=\"in\")".into(),
            },
        )
    })?;
    let output = output.ok_or_else(|| {
        located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Lookup,
                element: "output field (sce:direction=\"out\")".into(),
            },
        )
    })?;

    if entries.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Lookup,
                what: "<sce:entry>".into(),
            },
        ));
    }

    // Key uniqueness is enforced inside parse_sce_entries while the
    // offending `<sce:entry>` node is still in scope — the raise
    // anchors at the duplicate row rather than at the surrounding
    // `<datamodel>`.

    // Bind directly on the `Option<DataAttr>` so each arm has the
    // declaring `<data>` node in scope without an unwrap downstream.
    let miss_policy = match on_miss_attr {
        Some(oms) if oms.value == "error" => {
            if let Some(def) = explicit_default {
                // Anchor at the `<data>` that declared `sce:default` —
                // it's the element the consumer must edit to resolve the
                // conflict (deleting the default, or relaxing the
                // policy on the on-miss element).
                return Err(located(
                    &def.node,
                    label.diagnostic_label,
                    ValidationError::IncompatibleAttributes {
                        element: "Lookup".into(),
                        detail: "sce:on-miss=\"error\" is incompatible with sce:default; \
                                 an error policy has no fallback value"
                            .into(),
                    },
                ));
            }
            MissPolicy::Error
        }
        Some(oms) if oms.value == "default" => {
            let value = explicit_default.map_or_else(|| entries[0].value.clone(), |da| da.value);
            MissPolicy::Default(value)
        }
        None => {
            // Absent attribute matches "default": fall back to the
            // explicit sce:default value, or the first entry if none.
            let value = explicit_default.map_or_else(|| entries[0].value.clone(), |da| da.value);
            MissPolicy::Default(value)
        }
        Some(oms) => {
            // Unknown value — anchor at the declaring `<data>`.
            return Err(located(
                &oms.node,
                label.diagnostic_label,
                ValidationError::InvalidAttribute {
                    element: "Lookup".into(),
                    attr: "sce:on-miss".into(),
                    value: oms.value,
                    allowed: vec!["default".into(), "error".into()],
                },
            ));
        }
    };

    Ok(LookupModel {
        name: label.identifier.to_string(),
        input,
        output,
        entries,
        miss_policy,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

// ── Enum kind parsing ────────────────────────────────────────

/// Parse a `<sce:variant value="...">` literal into a mathematical
/// integer — [`crate::forge::model::parse_int_literal`], the one grammar
/// every integer-valued attribute shares.
///
/// The enum's range check stays with its caller rather than going through
/// [`SceType::numeric_literal`], because it reports the out-of-range case
/// as its own code (`validation/enum-variant-value-overflows-underlying`)
/// and a malformed literal as `NumericParse`.
pub(crate) fn parse_variant_value(text: &str) -> Option<i128> {
    crate::forge::model::parse_int_literal(text)
}

// ── Feature-model parsing ──────────────────────────────────────

// ── Text-template kind parser ─────────────────────────────────

/// Parse `<scxml sce:kind="text-template">…</scxml>` into a
/// [`TextTemplateModel`] (docs/adr/0087, section 3.1).
///
/// The holes are the `<data>` of the `<datamodel>`, each typed by the type
/// grammar an event schema's field is typed by, and held to the hole rules
/// ([`crate::forge::text_template::hole_kind`]); the text is the one
/// `<sce:text>`'s character data, as XML hands it (line ends normalized,
/// entities expanded, nothing trimmed), with a `<sce:put hole>` standing where
/// a hole's text goes. Every hole is put at least once, and the fence is
/// present exactly when a hole is untrusted and is held to the fence rules
/// ([`crate::forge::text_template::fence_refusal`]). Whether an enum hole's
/// enum is a closed set needs the enum document, and is asked where the
/// imports are read.
fn parse_text_template(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<TextTemplateModel, Located<ForgeError>> {
    use crate::forge::text_template::{fence_refusal, hole_kind};
    let template = label.identifier.to_string();
    let hole_error = |node: &roxmltree::Node, hole: &str, detail: String| {
        located(
            node,
            label.diagnostic_label,
            ValidationError::TextTemplateHole {
                template: template.clone(),
                hole: hole.to_string(),
                detail,
            },
        )
    };
    let fence_error = |node: &roxmltree::Node, marker: &str, detail: String| {
        located(
            node,
            label.diagnostic_label,
            ValidationError::TextTemplateFence {
                template: template.clone(),
                marker: marker.to_string(),
                detail,
            },
        )
    };
    let revision = read_revision(
        root,
        "text-template <scxml>",
        "template",
        label.diagnostic_label,
    )?;

    // The holes: read as an event schema's fields are, with `sce:trust` more.
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::TextTemplate,
                element: "datamodel".into(),
            },
        )
    })?;
    let mut holes: Vec<TemplateHole> = Vec::new();
    for data in data_children(&datamodel) {
        let (id, type_str) = field_id_and_type(&data, label.diagnostic_label)?;
        let (ty, _, _) = read_schema_value_type(
            &data,
            label.diagnostic_label,
            &format!("hole '{id}'"),
            &type_str,
            FieldPlace::Wire,
        )?;
        let trust = match sce_attr(&data, "trust").as_deref() {
            None => None,
            Some("trusted") => Some(HoleTrust::Trusted),
            Some("untrusted") => Some(HoleTrust::Untrusted),
            Some(other) => {
                return Err(located(
                    &data,
                    label.diagnostic_label,
                    ValidationError::InvalidAttribute {
                        element: format!("text-template hole '{id}'"),
                        attr: "sce:trust".into(),
                        value: other.to_string(),
                        allowed: vec!["trusted".into(), "untrusted".into()],
                    },
                ));
            }
        };
        let kind = hole_kind(&ty, trust).map_err(|detail| hole_error(&data, &id, detail))?;
        // Every backend's `render` takes the hole by a parameter named for it
        // (`forge::generator::template_hole_param`): its id is a name each of
        // them can spell, and no two holes are one name in snake case.
        let spellable = id.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !spellable {
            return Err(hole_error(
                &data,
                &id,
                "is not a name every backend's render can take it by: a hole's id is a letter \
                 and then letters, digits or `_`"
                    .to_string(),
            ));
        }
        let snake = crate::filters::to_snake_case(id.clone());
        if let Some(other) = holes
            .iter()
            .find(|h| crate::filters::to_snake_case(h.id.clone()) == snake)
        {
            let detail = if other.id == id {
                "is declared twice: each hole is one <data> of the <datamodel>".to_string()
            } else {
                format!(
                    "is the hole '{}' again in snake case ({snake}), which a backend's render \
                     takes both by: give the two holes names apart",
                    other.id
                )
            };
            return Err(hole_error(&data, &id, detail));
        }
        holes.push(TemplateHole { id, kind });
    }

    // The fence: at most one.
    let fences: Vec<roxmltree::Node> = sce_children(root, "fence").collect();
    if let Some(second) = fences.get(1) {
        return Err(fence_error(
            second,
            "",
            "declares a second <sce:fence>: a template's untrusted holes share one fence"
                .to_string(),
        ));
    }
    let fence = match fences.first() {
        None => None,
        Some(node) => {
            let marker = |attr: &str| {
                node.attribute(attr).map(str::to_string).ok_or_else(|| {
                    located(
                        node,
                        label.diagnostic_label,
                        ValidationError::MissingAttribute {
                            element: "<sce:fence>".into(),
                            attr: attr.into(),
                        },
                    )
                })
            };
            Some((
                node,
                TemplateFence {
                    open: marker("open")?,
                    close: marker("close")?,
                },
            ))
        }
    };

    // The text: one `<sce:text>`, its character data and its puts.
    let texts: Vec<roxmltree::Node> = sce_children(root, "text").collect();
    let text = match texts.as_slice() {
        [] => {
            return Err(located(
                root,
                label.diagnostic_label,
                ValidationError::MissingElement {
                    kind: ForgeKind::TextTemplate,
                    element: "sce:text".into(),
                },
            ))
        }
        [one] => *one,
        [_, second, ..] => {
            return Err(located(
                second,
                label.diagnostic_label,
                ValidationError::DuplicateId {
                    kind: ForgeKind::TextTemplate,
                    what: "element".into(),
                    id: "sce:text".into(),
                },
            ))
        }
    };
    let mut parts: Vec<TemplatePart> = Vec::new();
    read_ledger::asked(&text, "put");
    for child in text.children() {
        if child.is_text() {
            let data = child.text().unwrap_or_default();
            match parts.last_mut() {
                Some(TemplatePart::Literal(literal)) => literal.push_str(data),
                _ if data.is_empty() => {}
                _ => parts.push(TemplatePart::Literal(data.to_string())),
            }
            continue;
        }
        if !child.is_element() {
            // A comment or a processing instruction is not character data.
            continue;
        }
        let is_put =
            child.tag_name().namespace() == Some(SCE_NAMESPACE) && child.tag_name().name() == "put";
        if !is_put {
            return Err(located(
                &child,
                label.diagnostic_label,
                ValidationError::InvalidAttribute {
                    element: "<sce:text>".into(),
                    attr: "child element".into(),
                    value: child.tag_name().name().to_string(),
                    allowed: vec!["sce:put".into()],
                },
            ));
        }
        read_ledger::taken(&child);
        let hole = child
            .attribute("hole")
            .ok_or_else(|| {
                located(
                    &child,
                    label.diagnostic_label,
                    ValidationError::MissingAttribute {
                        element: "<sce:put>".into(),
                        attr: "hole".into(),
                    },
                )
            })?
            .to_string();
        if !holes.iter().any(|h| h.id == hole) {
            let declared: Vec<&str> = holes.iter().map(|h| h.id.as_str()).collect();
            return Err(hole_error(
                &child,
                &hole,
                format!(
                    "is put by a <sce:put> and declared by no <data>: the holes are {}",
                    if declared.is_empty() {
                        "none".to_string()
                    } else {
                        declared.join(", ")
                    }
                ),
            ));
        }
        parts.push(TemplatePart::Put(hole));
    }
    // Every declared hole is put at least once.
    for hole in &holes {
        let put = parts
            .iter()
            .any(|p| matches!(p, TemplatePart::Put(id) if *id == hole.id));
        if !put {
            return Err(hole_error(
                &text,
                &hole.id,
                "is declared and never put: a template puts each of its holes at least once"
                    .to_string(),
            ));
        }
    }

    // The fence, against the holes and the text.
    let untrusted = holes.iter().find(|h| {
        matches!(
            h.kind,
            HoleKind::Text {
                trust: HoleTrust::Untrusted,
                ..
            }
        )
    });
    let literals: Vec<&str> = parts
        .iter()
        .filter_map(|p| match p {
            TemplatePart::Literal(text) => Some(text.as_str()),
            TemplatePart::Put(_) => None,
        })
        .collect();
    let fence = match (fence, untrusted) {
        (None, None) => None,
        (None, Some(hole)) => {
            return Err(fence_error(
                root,
                "",
                format!(
                    "the hole '{}' is untrusted, and the template declares no <sce:fence open \
                     close> to put its text between",
                    hole.id
                ),
            ));
        }
        (Some((node, _)), None) => {
            return Err(fence_error(
                node,
                "",
                "declares a <sce:fence> and no untrusted hole: a fence marks where an untrusted \
                 text begins and ends, so a template whose holes are all trusted declares none"
                    .to_string(),
            ));
        }
        (Some((node, fence)), Some(_)) => {
            if let Some((marker, detail)) = fence_refusal(&fence, &literals) {
                return Err(fence_error(node, &marker, detail));
            }
            Some(fence)
        }
    };

    Ok(TextTemplateModel {
        name: template.clone(),
        revision,
        holes,
        fence,
        parts,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

/// Read a `sce:kind="union"` document into a [`UnionModel`] (docs/adr/0092,
/// section 1.1).
///
/// The tag is the one `<data>` of the `<datamodel>`: its `id` is the key the
/// tag is written under, and its `sce:type` an `enum:<alias>` of an enum the
/// document imports. A datamodel of no `<data>` or of two, and a tag of any
/// other type, are refused (`validation/attribute-rule-violated`). The cases
/// are the `<sce:case variant [record]>` children of the tag, each `record`
/// the alias of an imported event schema. A variant given two cases, a union
/// of no case and one whose every case is empty are refused here
/// (`validation/union-cases`); whether the cases and the enum's variants are
/// one to one, whether the enum is closed, and whether a case's record
/// declares the tag's key need the imported documents, and are asked where the
/// imports are read ([`crate::forge::union_check`]).
fn parse_union(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<UnionModel, Located<ForgeError>> {
    read_union_body(
        root,
        label,
        ForgeKind::Union,
        label.identifier,
        &import_aliases_of(root, ForgeKind::EventSchema),
    )
}

/// The tag and the cases a `<datamodel>` of `holder` declares, read as
/// [`parse_union`] reads a union document's: the document's root, or a
/// `<sce:union>` member of an inductive document (docs/adr/0164, D1), whose
/// `name` is the member's and whose case may hold one of its document's record
/// members. `records` are the names a case's `record` may give: the imported
/// event schemas, and a member's document's record members. `kind` is the
/// document's, which a missing `<datamodel>` names.
fn read_union_body(
    holder: &roxmltree::Node,
    label: DocumentLabel<'_>,
    kind: ForgeKind,
    name: &str,
    records: &[String],
) -> Result<UnionModel, Located<ForgeError>> {
    let document = name.to_string();
    let cases_error = |node: &roxmltree::Node, variant: &str, detail: &str| {
        located(
            node,
            label.diagnostic_label,
            ValidationError::UnionCases {
                document: document.clone(),
                variant: variant.to_string(),
                detail: detail.to_string(),
            },
        )
    };
    let datamodel = find_child(holder, "datamodel").ok_or_else(|| {
        located(
            holder,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind,
                element: "datamodel".into(),
            },
        )
    })?;

    // The tag: exactly one `<data>`, a value of an imported enum.
    let one_tag = "exactly one <data>, the tag: a union is told apart by one tag, whose key \
                   stands beside the fields of its case";
    let tags: Vec<roxmltree::Node> = data_children(&datamodel).collect();
    let Some(tag_node) = tags.first() else {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: "<datamodel> of a union".into(),
                attr: "<data>".into(),
                value: String::new(),
                rule: one_tag.into(),
            },
        ));
    };
    if let Some(second) = tags.get(1) {
        return Err(located(
            second,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: "<datamodel> of a union".into(),
                attr: "<data>".into(),
                value: second.attribute("id").unwrap_or_default().to_string(),
                rule: one_tag.into(),
            },
        ));
    }
    let (tag, type_str) = field_id_and_type(tag_node, label.diagnostic_label)?;
    let element = format!("the tag <data id=\"{tag}\">");
    let (tag_type, _, _) = read_schema_value_type(
        tag_node,
        label.diagnostic_label,
        &element,
        &type_str,
        FieldPlace::Wire,
    )?;
    let ValueType::Scalar(SceType::Enum(reference)) = tag_type else {
        return Err(located(
            tag_node,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element,
                attr: "sce:type".into(),
                value: type_str,
                rule: "a value of a closed enum the document imports (`enum:<alias>`): a \
                       union's cases are the variants of its tag's enum, one case each"
                    .into(),
            },
        ));
    };

    // The cases: one `<sce:case>` per variant, each naming an imported event
    // schema's record, a record member of its document, or none.
    let mut cases: Vec<UnionCase> = Vec::new();
    for node in sce_children(tag_node, "case") {
        let variant = node
            .attribute("variant")
            .ok_or_else(|| {
                located(
                    &node,
                    label.diagnostic_label,
                    ValidationError::MissingAttribute {
                        element: "<sce:case>".into(),
                        attr: "variant".into(),
                    },
                )
            })?
            .trim()
            .to_string();
        if variant.is_empty() {
            return Err(located(
                &node,
                label.diagnostic_label,
                ValidationError::EmptyValue {
                    element: "<sce:case>".into(),
                    attr: "variant".into(),
                },
            ));
        }
        let record = match node.attribute("record").map(str::trim) {
            None => None,
            Some(alias) if records.iter().any(|r| r == alias) => Some(alias.to_string()),
            // docs/adr/0166, D2: a case that is a type parameter, which the
            // reader has held to name one the document declares, and the
            // check once to hold the class `record`.
            Some(written)
                if written
                    .strip_prefix('$')
                    .is_some_and(crate::forge::value_type::is_parameter_name) =>
            {
                Some(written.to_string())
            }
            Some(alias) => {
                return Err(located(
                    &node,
                    label.diagnostic_label,
                    ValidationError::InvalidAttribute {
                        element: "<sce:case>".into(),
                        attr: "record".into(),
                        value: alias.to_string(),
                        allowed: records.to_vec(),
                    },
                ));
            }
        };
        if cases.iter().any(|case| case.variant == variant) {
            return Err(cases_error(
                &node,
                &variant,
                &format!(
                    "the variant '{variant}' is given two cases: each variant of the tag's enum \
                     has exactly one"
                ),
            ));
        }
        cases.push(UnionCase {
            variant,
            record,
            source_line: Some(row_of(&node)),
        });
    }
    if cases.is_empty() {
        return Err(cases_error(
            tag_node,
            "",
            "declares no <sce:case>: a union has one case for each variant of its tag's enum",
        ));
    }
    if cases.iter().all(|case| case.record.is_none()) {
        return Err(cases_error(
            tag_node,
            "",
            "every case is empty, which makes the union its tag's enum: a fact has one \
             spelling, and that type is the enum (`enum:<alias>`)",
        ));
    }

    Ok(UnionModel {
        name: name.to_string(),
        tag,
        tag_enum: reference.alias,
        cases,
        tag_line: Some(row_of(tag_node)),
        source_location: forge_source_location_of(holder, label.diagnostic_label),
    })
}

// ── Inductive kind (docs/adr/0164) ──────────────────────────────

/// The names the `<sce:record>` (`local` `record`) or `<sce:union>` (`union`)
/// members of an inductive document declare, where the document `node` belongs
/// to is one (docs/adr/0164, D1), in document order; none in a document of any
/// other kind. Inside its document a member is named with no import, so a type
/// there may name it as a record or a union. Read off the root without the
/// read ledger, as an import's alias is ([`import_aliases_of`]).
fn member_names(node: &roxmltree::Node, local: &str) -> Vec<String> {
    let root = node.document().root_element();
    if root.attribute((SCE_NAMESPACE, "kind")) != Some(ForgeKind::Inductive.as_attr()) {
        return Vec::new();
    }
    root.children()
        .filter(|c| {
            c.is_element()
                && c.tag_name().namespace() == Some(SCE_NAMESPACE)
                && c.tag_name().name() == local
        })
        .filter_map(|c| c.attribute("name").map(|name| name.trim().to_string()))
        .collect()
}

/// Read a `sce:kind="inductive"` document into an [`InductiveModel`]
/// (docs/adr/0164, D1): one `<sce:record name>` per record member, its
/// `<datamodel>` of fields read as an event schema's are, and one
/// `<sce:union name>` per union member, its `<datamodel>` read as a union
/// document's is, a case's `record` an imported event schema or a record
/// member of the document; the members in document order. A type inside the
/// document names a member with no import and no bracket
/// ([`read_written_type`]). A later revision adds no field that holds a member
/// of its own document, since an older reader skips a key it does not declare
/// by a skip bounded in depth, which a sub-tree passes (D1). What the document
/// alone decides of its members as a whole, their names, their cycles and
/// their finite values, is asked last ([`crate::forge::inductive::check_document`]).
fn parse_inductive(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<InductiveModel, Located<ForgeError>> {
    let doc_name = label.diagnostic_label;
    let revision = read_revision(root, "Inductive <scxml>", "document", doc_name)?;
    let record_members = member_names(root, "record");
    let union_members = member_names(root, "union");
    let mut case_records = import_aliases_of(root, ForgeKind::EventSchema);
    case_records.extend(record_members.iter().cloned());
    let mut members: Vec<InductiveMember> = Vec::new();
    for node in sce_children_among(root, &["record", "union"]) {
        let local = node.tag_name().name();
        let element = format!("<sce:{local}>");
        let name = node
            .attribute("name")
            .ok_or_else(|| {
                located(
                    &node,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: element.clone(),
                        attr: "name".into(),
                    },
                )
            })?
            .trim()
            .to_string();
        if name.is_empty() {
            return Err(located(
                &node,
                doc_name,
                ValidationError::EmptyValue {
                    element,
                    attr: "name".into(),
                },
            ));
        }
        let body = if local == "record" {
            let datamodel = find_child(&node, "datamodel").ok_or_else(|| {
                located(
                    &node,
                    doc_name,
                    ValidationError::MissingElement {
                        kind: ForgeKind::Inductive,
                        element: "datamodel".into(),
                    },
                )
            })?;
            let owner = format!("record member '{name}'");
            let fields = read_schema_fields(
                &datamodel,
                doc_name,
                ForgeKind::Inductive,
                &owner,
                revision,
                FieldPlace::Member,
            )?;
            for (data, field) in data_children(&datamodel).zip(&fields) {
                let Some(since) = field.since else {
                    continue;
                };
                let holds_member = field
                    .sce_type
                    .record_aliases()
                    .into_iter()
                    .chain(field.sce_type.union_aliases())
                    .any(|alias| {
                        record_members
                            .iter()
                            .chain(&union_members)
                            .any(|m| m == alias)
                    });
                if holds_member {
                    return Err(located(
                        &data,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: format!("{owner} field '{}'", field.id),
                            attr: "sce:since".into(),
                            value: since.to_string(),
                            rule: "omitted: a later revision adds no field that holds a member \
                                   of its own document, since an older reader steps over a key \
                                   it does not declare by a skip bounded in depth and a sub-tree \
                                   passes it; a recursion that grows is a new document \
                                   (docs/adr/0164, D1)"
                                .into(),
                        },
                    ));
                }
            }
            MemberBody::Record { fields }
        } else {
            MemberBody::Union(read_union_body(
                &node,
                label,
                ForgeKind::Inductive,
                &name,
                &case_records,
            )?)
        };
        members.push(InductiveMember {
            name,
            body,
            source_line: Some(row_of(&node)),
        });
    }
    if members.is_empty() {
        return Err(located(
            root,
            doc_name,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Inductive,
                what: "<sce:record name> or <sce:union name> member (an inductive document \
                       declares the types it recurses through)"
                    .into(),
            },
        ));
    }
    let model = InductiveModel {
        name: label.identifier.to_string(),
        revision,
        members,
        source_location: forge_source_location_of(root, doc_name),
    };
    let aliases: Vec<String> = root
        .children()
        .filter(|c| {
            c.is_element()
                && c.tag_name().namespace() == Some(SCE_NAMESPACE)
                && c.tag_name().name() == "import"
        })
        .filter_map(|c| c.attribute("as").map(str::to_string))
        .collect();
    crate::forge::inductive::check_document(&model, &aliases, doc_name)?;
    Ok(model)
}

// ── Test profile kinds (docs/adr/0091, docs/SCE_TEST_PROFILE.md §11) ──
//
// Each reader holds its document to every rule the document states alone. A
// rule that needs an imported document is asked where the imports are read;
// the names each import gives are kept on the model as written for it.

/// The local names of the matchers of docs/SCE_TEST_PROFILE.md §11.4, in the
/// order its table lists them.
const MATCHER_ELEMENTS: &[&str] = &[
    "specific",
    "record-match",
    "list-match",
    "union-match",
    "value-list",
    "complement",
    "any-value",
    "any-value-or-none",
    "value-range",
    "omit",
    "template-ref",
];

/// The refusal of a rule of the test profile at `node`.
fn test_profile_refusal(
    node: &roxmltree::Node,
    label: DocumentLabel<'_>,
    kind: ForgeKind,
    rule: TestProfileRule,
    actual: &str,
    detail: String,
) -> Located<ForgeError> {
    located(
        node,
        label.diagnostic_label,
        ValidationError::TestProfile {
            rule,
            kind,
            document: label.identifier.to_string(),
            actual: actual.to_string(),
            detail,
        },
    )
}

/// docs/SCE_TEST_PROFILE.md §11.2: a document of the test profile names
/// `sce-static` when it names a data model.
fn refuse_profile_datamodel(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
    kind: ForgeKind,
) -> Result<(), Located<ForgeError>> {
    match root.attribute("datamodel").map(str::trim) {
        None | Some("sce-static") => Ok(()),
        Some(other) => Err(test_profile_refusal(
            root,
            label,
            kind,
            TestProfileRule::Datamodel,
            other,
            format!(
                "names the data model '{other}': a document of the test profile names \
                 sce-static, or no data model (docs/SCE_TEST_PROFILE.md §11.2)"
            ),
        )),
    }
}

/// The value of `node`'s required attribute `attr` that names an import of
/// `kind`, refused with the aliases the document imports of that kind as the
/// candidates when it names none.
fn imported_alias(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    kind: ForgeKind,
) -> Result<String, Located<ForgeError>> {
    let alias = require_attr(node, attr, element, doc_name)?
        .trim()
        .to_string();
    let aliases = import_aliases_of(node, kind);
    if aliases.contains(&alias) {
        return Ok(alias);
    }
    Err(located(
        node,
        doc_name,
        ValidationError::InvalidAttribute {
            element: element.to_string(),
            attr: attr.to_string(),
            value: alias,
            allowed: aliases,
        },
    ))
}

/// The value of `node`'s required attribute `attr`, which may not be empty.
fn required_name(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
) -> Result<String, Located<ForgeError>> {
    let value = require_attr(node, attr, element, doc_name)?
        .trim()
        .to_string();
    if value.is_empty() {
        return Err(located(
            node,
            doc_name,
            ValidationError::EmptyValue {
                element: element.to_string(),
                attr: attr.to_string(),
            },
        ));
    }
    Ok(value)
}

/// A type the test profile reads in the type grammar of an event schema's
/// fields (docs/SCE_TEST_PROFILE.md §11.4), every bound in it stated. A map
/// or a set is refused at any depth, as a wire position refuses one: a test's
/// values cross the wire, where none has a form yet (docs/adr/0108, D7).
fn read_profile_type(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    text: &str,
) -> Result<ValueType, Located<ForgeError>> {
    let written = read_written_type(node, doc_name, element, attr, text, OptionalElems::Scalar)?;
    refuse_map_on_the_wire(node, doc_name, element, attr, text, &written)?;
    written
        .bounded()
        .map_err(|refusal| type_rule_refusal(node, doc_name, element, attr, text, &refusal))
}

/// Read a `sce:kind="test-port-type"` document (docs/SCE_TEST_PROFILE.md
/// §11.3): one `<sce:message type direction>` per message, `type` an
/// imported event schema and `direction` one of `in`, `out`, `inout`. A port
/// type of no message, and one type listed twice, are refused here; two
/// types with one event name need the schemas, and are asked where the
/// imports are read.
fn parse_test_port_type(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<TestPortTypeModel, Located<ForgeError>> {
    let kind = ForgeKind::TestPortType;
    let doc = label.diagnostic_label;
    refuse_profile_datamodel(root, label, kind)?;
    let mut messages: Vec<TestPortMessage> = Vec::new();
    for node in sce_children(root, "message") {
        let schema = imported_alias(&node, doc, "<sce:message>", "type", ForgeKind::EventSchema)?;
        let written = require_attr(&node, "direction", "<sce:message>", doc)?;
        let direction = TestMessageDirection::from_attr(written.trim()).ok_or_else(|| {
            located(
                &node,
                doc,
                ValidationError::InvalidAttribute {
                    element: "<sce:message>".into(),
                    attr: "direction".into(),
                    value: written.clone(),
                    allowed: TestMessageDirection::ALL
                        .iter()
                        .map(|d| d.as_attr().to_string())
                        .collect(),
                },
            )
        })?;
        if messages.iter().any(|m| m.schema == schema) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "message type".into(),
                    id: schema,
                },
            ));
        }
        messages.push(TestPortMessage {
            schema,
            direction,
            source_line: Some(row_of(&node)),
        });
    }
    if messages.is_empty() {
        return Err(located(
            root,
            doc,
            ValidationError::MissingElement {
                kind,
                element: "sce:message".into(),
            },
        ));
    }
    Ok(TestPortTypeModel {
        name: label.identifier.to_string(),
        messages,
        source_location: forge_source_location_of(root, doc),
    })
}

/// Read a `sce:kind="test-template"` document (docs/SCE_TEST_PROFILE.md
/// §11.4): the root's `sce:type`, its formal parameters (`<data
/// sce:direction="in">` with no `expr`) and its one matcher.
///
/// Every rule a matcher states alone is held here, and every rule of a
/// position whose type the document itself spells: the root, the elements of
/// a list it reaches, the items of a value list or a complement. A field of an
/// imported record and the case of an imported union are typed by their
/// documents, and are asked where the imports are read.
fn parse_test_template(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<TestTemplateModel, Located<ForgeError>> {
    let kind = ForgeKind::TestTemplate;
    let doc = label.diagnostic_label;
    refuse_profile_datamodel(root, label, kind)?;
    let root_element = "<scxml sce:kind=\"test-template\">";
    let type_text = sce_attr(root, "type").ok_or_else(|| {
        located(
            root,
            doc,
            ValidationError::MissingAttribute {
                element: root_element.into(),
                attr: "sce:type".into(),
            },
        )
    })?;
    let template_type = read_profile_type(root, doc, root_element, "sce:type", &type_text)?;
    // `actual` is the `sce:type` as the document spells it
    // (`list&lt;float32&gt;[2]`), the token its line holds; a value written
    // over several lines is no such token, and the record reports none.
    let float_refusal = |node: &roxmltree::Node, ty: &ValueType, of: &str| {
        let written = AttributeSpelling::of(node, Some(SCE_NAMESPACE), "type")
            .and_then(|spelling| {
                spelling
                    .value()
                    .and_then(|value| value.on_one_row())
                    .map(str::to_string)
            })
            .unwrap_or_default();
        test_profile_refusal(
            node,
            label,
            kind,
            TestProfileRule::TemplateFloat,
            &written,
            format!(
                "{of} {ty} holds a float, which the test profile leaves out \
                 (docs/SCE_TEST_PROFILE.md §8.1)"
            ),
        )
    };
    if crate::forge::test_profile::holds_float(&template_type) {
        return Err(float_refusal(root, &template_type, "the template's type"));
    }

    let mut parameters: Vec<TestTemplateParameter> = Vec::new();
    if let Some(datamodel) = find_child(root, "datamodel") {
        for data in data_children(&datamodel) {
            let (id, type_str) = field_id_and_type(&data, doc)?;
            let element = format!("<data id=\"{id}\">");
            let direction = sce_attr(&data, "direction").unwrap_or_default();
            if direction.trim() != "in" {
                return Err(located(
                    &data,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element,
                        attr: "sce:direction".into(),
                        value: direction,
                        rule: "in: a template's <data> is a formal parameter, a value its \
                               reference binds (docs/SCE_TEST_PROFILE.md §11.4)"
                            .into(),
                    },
                ));
            }
            if let Some(expr) = data.attribute("expr") {
                return Err(located(
                    &data,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element,
                        attr: "expr".into(),
                        value: expr.to_string(),
                        rule: "no expr: a formal parameter's value is the argument its \
                               reference binds to it"
                            .into(),
                    },
                ));
            }
            if parameters.iter().any(|p| p.id == id) {
                return Err(located(
                    &data,
                    doc,
                    ValidationError::DuplicateId {
                        kind,
                        what: "formal parameter".into(),
                        id,
                    },
                ));
            }
            let parameter_type = read_profile_type(&data, doc, &element, "sce:type", &type_str)?;
            if crate::forge::test_profile::holds_float(&parameter_type) {
                return Err(float_refusal(
                    &data,
                    &parameter_type,
                    &format!("the formal parameter '{id}' of type"),
                ));
            }
            parameters.push(TestTemplateParameter {
                id,
                parameter_type,
                source_line: Some(row_of(&data)),
            });
        }
    }

    let matchers: Vec<roxmltree::Node> = sce_children_among(root, MATCHER_ELEMENTS).collect();
    let one_matcher = "exactly one matcher of docs/SCE_TEST_PROFILE.md §11.4: a template \
                       matches one value of its type";
    // A count is no text of the document: the refusal names it in `attr`
    // and reports no `actual` (`ValidationError::AttributeRuleViolated`).
    let Some(first) = matchers.first() else {
        return Err(located(
            root,
            doc,
            ValidationError::AttributeRuleViolated {
                element: root_element.into(),
                attr: "matcher count 0".into(),
                value: String::new(),
                rule: one_matcher.into(),
            },
        ));
    };
    if let Some(second) = matchers.get(1) {
        return Err(located(
            second,
            doc,
            ValidationError::AttributeRuleViolated {
                element: root_element.into(),
                attr: format!("matcher count {}", matchers.len()),
                value: String::new(),
                rule: one_matcher.into(),
            },
        ));
    }
    let templates = import_aliases_of(root, ForgeKind::TestTemplate);
    let reader = MatcherReader {
        label,
        parameters: &parameters,
        templates: &templates,
    };
    let matcher = reader.read(first, MatcherPlace::Root, Some(&template_type))?;

    Ok(TestTemplateModel {
        name: label.identifier.to_string(),
        template_type,
        parameters,
        matcher,
        source_location: forge_source_location_of(root, doc),
    })
}

/// Where a matcher stands, for the rules that depend on it
/// (docs/SCE_TEST_PROFILE.md §11.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatcherPlace {
    /// The template's one matcher.
    Root,
    /// A field of a `record-match`: it carries `field`.
    RecordField,
    /// An element of a `list-match`.
    ListElement,
    /// The case of a `union-match`.
    UnionCase,
    /// An item of a `value-list` or a `complement`.
    Item,
}

/// Reads the matchers of one template, against its formal parameters and the
/// templates it imports.
struct MatcherReader<'r> {
    label: DocumentLabel<'r>,
    parameters: &'r [TestTemplateParameter],
    templates: &'r [String],
}

impl MatcherReader<'_> {
    fn refusal(
        &self,
        node: &roxmltree::Node,
        rule: TestProfileRule,
        actual: &str,
        detail: String,
    ) -> Located<ForgeError> {
        test_profile_refusal(
            node,
            self.label,
            ForgeKind::TestTemplate,
            rule,
            actual,
            detail,
        )
    }

    /// A rule a matcher breaks at its position, placed on `node`.
    fn refused(
        &self,
        node: &roxmltree::Node,
        refusal: crate::forge::test_profile::MatcherRefusal,
    ) -> Located<ForgeError> {
        self.refusal(node, refusal.rule, &refusal.actual, refusal.detail)
    }

    /// The formal parameter `name`, refused where `node` names it when the
    /// template declares none.
    fn parameter(
        &self,
        node: &roxmltree::Node,
        element: &str,
        name: &str,
    ) -> Result<&TestTemplateParameter, Located<ForgeError>> {
        crate::forge::test_profile::formal_parameter(self.parameters, element, name)
            .map_err(|refusal| self.refused(node, refusal))
    }

    /// The matcher `node` is, standing at `place`, where a value of `ty`
    /// is matched when the document spells that type (`None` where an
    /// imported document does).
    fn read(
        &self,
        node: &roxmltree::Node,
        place: MatcherPlace,
        ty: Option<&ValueType>,
    ) -> Result<TestMatcher, Located<ForgeError>> {
        let doc = self.label.diagnostic_label;
        let local = node.tag_name().name();
        let element = format!("<sce:{local}>");

        // `field` names the record's field exactly where the matcher is one.
        let field = match (place, node.attribute("field")) {
            (MatcherPlace::RecordField, _) => Some(required_name(
                node,
                doc,
                &format!("{element} of a <sce:record-match>"),
                "field",
            )?),
            (_, None) => None,
            (_, Some(written)) => {
                return Err(located(
                    node,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element,
                        attr: "field".into(),
                        value: written.to_string(),
                        rule: "no field: `field` names a field of the <sce:record-match> a \
                               matcher stands in, and this one stands in none"
                            .into(),
                    },
                ));
            }
        };

        // B.1.4.1: a length restriction, each bound a whole number.
        let length_min = read_unsigned_written(
            node,
            doc,
            &element,
            ("length-min", false),
            UnsignedInt::NonNegative,
        )?;
        let length_max = read_unsigned_written(
            node,
            doc,
            &element,
            ("length-max", false),
            UnsignedInt::NonNegative,
        )?;
        if let (Some(min), Some(max)) = (length_min, length_max) {
            if min > max {
                return Err(located(
                    node,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element,
                        attr: "length-min".into(),
                        value: min.to_string(),
                        rule: format!(
                            "at most length-max ({max}): a length restriction admits the \
                             lengths from its least to its most"
                        ),
                    },
                ));
            }
        }
        // B.1.4.2, spelled as `xs:boolean` spells a truth value.
        let ifpresent = match node.attribute("ifpresent").map(str::trim) {
            None | Some("false") | Some("0") => false,
            Some("true") | Some("1") => true,
            Some(other) => {
                return Err(located(
                    node,
                    doc,
                    ValidationError::InvalidAttribute {
                        element,
                        attr: "ifpresent".into(),
                        value: other.to_string(),
                        allowed: vec!["true".into(), "false".into()],
                    },
                ));
            }
        };

        let form = self.read_form(node, &element, ty)?;
        let matcher = TestMatcher {
            form,
            field,
            length_min,
            length_max,
            ifpresent,
            source_line: Some(row_of(node)),
        };

        // B.1.3.2: `*` inside a list matches any number of elements, which
        // the profile leaves out (docs/SCE_TEST_PROFILE.md §8.1).
        if place == MatcherPlace::ListElement
            && matches!(matcher.form, TestMatcherForm::AnyValueOrNone)
        {
            return Err(self.refusal(
                node,
                TestProfileRule::MatcherType,
                local,
                "<sce:any-value-or-none> stands as an element of a <sce:list-match>, where it \
                 would match any number of elements: the test profile leaves that out \
                 (B.1.3.2, docs/SCE_TEST_PROFILE.md §8.1)"
                    .into(),
            ));
        }

        if let Some(ty) = ty {
            self.check_position(node, &matcher, ty)?;
        }
        Ok(matcher)
    }

    /// What `node` matches with, its children read at their places.
    fn read_form(
        &self,
        node: &roxmltree::Node,
        element: &str,
        ty: Option<&ValueType>,
    ) -> Result<TestMatcherForm, Located<ForgeError>> {
        let doc = self.label.diagnostic_label;
        let children = |place: MatcherPlace, child_ty: Option<&ValueType>| {
            sce_children_among(node, MATCHER_ELEMENTS)
                .map(|child| self.read(&child, place, child_ty))
                .collect::<Result<Vec<TestMatcher>, Located<ForgeError>>>()
        };
        let count_rule =
            |least: usize, rule: &str| -> Result<Vec<TestMatcher>, Located<ForgeError>> {
                let items = children(MatcherPlace::Item, ty)?;
                if items.len() < least {
                    return Err(located(
                        node,
                        doc,
                        ValidationError::AttributeRuleViolated {
                            element: element.to_string(),
                            attr: format!("matcher count {}", items.len()),
                            value: String::new(),
                            rule: rule.to_string(),
                        },
                    ));
                }
                Ok(items)
            };
        Ok(match node.tag_name().name() {
            "specific" => TestMatcherForm::Specific {
                value: self.read_value(node, element)?,
            },
            "record-match" => {
                let fields = children(MatcherPlace::RecordField, None)?;
                // A field named twice is refused on the matcher that names
                // it the second time, whose `field` holds the name.
                let field_nodes: Vec<roxmltree::Node> =
                    sce_children_among(node, MATCHER_ELEMENTS).collect();
                let mut seen: Vec<&str> = Vec::new();
                for (field, field_node) in fields.iter().zip(&field_nodes) {
                    let name = field.field.as_deref().unwrap_or_default();
                    if seen.contains(&name) {
                        return Err(located(
                            field_node,
                            doc,
                            ValidationError::DuplicateId {
                                kind: ForgeKind::TestTemplate,
                                what: "field of a <sce:record-match>".into(),
                                id: name.to_string(),
                            },
                        ));
                    }
                    seen.push(name);
                }
                TestMatcherForm::RecordMatch { fields }
            }
            "list-match" => TestMatcherForm::ListMatch {
                elements: children(
                    MatcherPlace::ListElement,
                    ty.and_then(crate::forge::test_profile::list_element),
                )?,
            },
            "union-match" => {
                let variant = required_name(node, doc, element, "variant")?;
                let mut case = children(MatcherPlace::UnionCase, None)?;
                if case.len() > 1 {
                    return Err(located(
                        node,
                        doc,
                        ValidationError::AttributeRuleViolated {
                            element: element.to_string(),
                            attr: format!("matcher count {}", case.len()),
                            value: String::new(),
                            rule: "at most one matcher: the matcher of the case's record, or \
                                   none when the case holds none"
                                .into(),
                        },
                    ));
                }
                TestMatcherForm::UnionMatch {
                    variant,
                    case: case.pop().map(Box::new),
                }
            }
            "value-list" => TestMatcherForm::ValueList {
                items: count_rule(
                    2,
                    "two or more matchers: a value list matches a value that matches one of \
                     them (B.1.2.1)",
                )?,
            },
            "complement" => TestMatcherForm::Complement {
                items: count_rule(
                    1,
                    "one or more matchers: a complement matches a value that matches none of \
                     them (B.1.2.2)",
                )?,
            },
            "any-value" => TestMatcherForm::AnyValue,
            "any-value-or-none" => TestMatcherForm::AnyValueOrNone,
            "omit" => TestMatcherForm::Omit,
            "value-range" => {
                // A bound is read against the position's type where a range
                // stands there; at a position that admits none, the range
                // itself is refused by `check_position`, and its bounds are
                // held to the integer syntax alone.
                let bound_ty = ty.filter(|ty| {
                    crate::forge::test_profile::matcher_admitted(
                        &TestMatcherForm::ValueRange {
                            lower: None,
                            upper: None,
                            lower_line: None,
                            upper_line: None,
                        },
                        ty,
                    )
                    .is_ok()
                });
                // Each bound with the line of its element, where a refusal
                // of the bound that the imports decide stands
                // (`crate::forge::test_template_check`).
                let mut lower: (Option<TestValue>, Option<u32>) = (None, None);
                let mut upper: (Option<TestValue>, Option<u32>) = (None, None);
                for bound in sce_children_among(node, &["lower", "upper"]) {
                    let local = bound.tag_name().name();
                    let bound_element = format!("<sce:{local}>");
                    let slot = if local == "lower" {
                        &mut lower
                    } else {
                        &mut upper
                    };
                    if slot.0.is_some() {
                        return Err(located(
                            &bound,
                            doc,
                            ValidationError::DuplicateId {
                                kind: ForgeKind::TestTemplate,
                                what: format!("bound of a {element}"),
                                id: local.to_string(),
                            },
                        ));
                    }
                    let value = self.read_value(&bound, &bound_element)?;
                    crate::forge::test_profile::check_range_bound(
                        &bound_element,
                        &value,
                        bound_ty,
                        self.parameters,
                        &same_spelling,
                    )
                    .map_err(|refusal| self.refused(&bound, refusal))?;
                    *slot = (Some(value), Some(row_of(&bound)));
                }
                TestMatcherForm::ValueRange {
                    lower: lower.0,
                    upper: upper.0,
                    lower_line: lower.1,
                    upper_line: upper.1,
                }
            }
            "template-ref" => {
                let template = required_name(node, doc, element, "template")?;
                if !self.templates.contains(&template) {
                    return Err(located(
                        node,
                        doc,
                        ValidationError::InvalidAttribute {
                            element: element.to_string(),
                            attr: "template".into(),
                            value: template,
                            allowed: self.templates.to_vec(),
                        },
                    ));
                }
                let args: Vec<String> = node
                    .attribute("args")
                    .unwrap_or_default()
                    .split_whitespace()
                    .map(str::to_string)
                    .collect();
                for arg in &args {
                    self.parameter(node, element, arg)?;
                }
                TestMatcherForm::TemplateRef { template, args }
            }
            other => unreachable!(
                "{other}: sce_children_among hands out only the names of MATCHER_ELEMENTS"
            ),
        })
    }

    /// The value `node` names, by exactly one of `value` and `param`; a
    /// `param` is a formal parameter of the template.
    fn read_value(
        &self,
        node: &roxmltree::Node,
        element: &str,
    ) -> Result<TestValue, Located<ForgeError>> {
        let doc = self.label.diagnostic_label;
        if let Some(refusal) = exactly_one_form(
            node,
            doc,
            element.to_string(),
            &[&["value"], &["param"]],
            |_| true,
        ) {
            return Err(refusal);
        }
        Ok(match (node.attribute("value"), node.attribute("param")) {
            (Some(value), _) => TestValue::Value(value.to_string()),
            (None, Some(param)) => {
                let name = param.trim();
                self.parameter(node, element, name)?;
                TestValue::Param(name.to_string())
            }
            (None, None) => unreachable!("exactly_one_form refused an element with neither"),
        })
    }

    /// The rules of a position whose type the document spells
    /// (docs/SCE_TEST_PROFILE.md §11.4), as
    /// [`crate::forge::test_profile::check_position`] states them, placed on
    /// `node`.
    fn check_position(
        &self,
        node: &roxmltree::Node,
        matcher: &TestMatcher,
        ty: &ValueType,
    ) -> Result<(), Located<ForgeError>> {
        crate::forge::test_profile::check_position(matcher, ty, self.parameters, &same_spelling)
            .map_err(|refusal| self.refused(node, refusal))
    }
}

/// Whether two types written in one template are one type: within one
/// document an alias names one document, so two types are one when they are
/// spelled alike. A type read through an imported document is told by the
/// document its alias names ([`crate::forge::test_template_check`]).
fn same_spelling(a: &ValueType, b: &ValueType) -> bool {
    a == b
}

/// Read a `sce:kind="test-configuration"` document (docs/SCE_TEST_PROFILE.md
/// §11.6): the MTC, the PTCs, the ports of the test system interface, and
/// the `map` and `connect` that join ports.
///
/// Held here: exactly one MTC; each PTC and each system port declared once, a
/// PTC never named `mtc`; each name an import of its kind; a `map` and an
/// `endpoint` naming a declared component and a `map` a declared system port;
/// a `connect` of two endpoints; every system port joined by exactly one
/// `map`; no component port joined twice. Whether each component port is
/// joined at all, whether the lists of joined ports agree, and the tree of
/// PTCs the components' invocations make need the components and the port
/// types, and are asked where the imports are read.
fn parse_test_configuration(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<TestConfigurationModel, Located<ForgeError>> {
    let kind = ForgeKind::TestConfiguration;
    let doc = label.diagnostic_label;
    refuse_profile_datamodel(root, label, kind)?;

    let mtcs: Vec<roxmltree::Node> = sce_children(root, "mtc").collect();
    let Some(mtc_node) = mtcs.first() else {
        return Err(located(
            root,
            doc,
            ValidationError::MissingElement {
                kind,
                element: "sce:mtc".into(),
            },
        ));
    };
    if let Some(second) = mtcs.get(1) {
        return Err(located(
            second,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "<sce:mtc>".into(),
                attr: format!("element count {}", mtcs.len()),
                value: String::new(),
                rule: "exactly one <sce:mtc>: a test case has one main test component".into(),
            },
        ));
    }
    let mtc = imported_alias(mtc_node, doc, "<sce:mtc>", "type", ForgeKind::TestComponent)?;

    let mut ptcs: Vec<TestPtc> = Vec::new();
    for node in sce_children(root, "ptc") {
        let id = required_name(&node, doc, "<sce:ptc>", "id")?;
        if id == TestConfigurationModel::MTC {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:ptc>".into(),
                    attr: "id".into(),
                    value: id,
                    rule: "a name other than `mtc`, which is the MTC's".into(),
                },
            ));
        }
        if ptcs.iter().any(|p| p.id == id) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "PTC".into(),
                    id,
                },
            ));
        }
        let component = imported_alias(&node, doc, "<sce:ptc>", "type", ForgeKind::TestComponent)?;
        ptcs.push(TestPtc {
            id,
            component,
            source_line: Some(row_of(&node)),
        });
    }

    let mut system_ports: Vec<TestSystemPort> = Vec::new();
    let mut system_port_nodes: Vec<roxmltree::Node> = Vec::new();
    for node in sce_children(root, "system-port") {
        let id = required_name(&node, doc, "<sce:system-port>", "id")?;
        if system_ports.iter().any(|p| p.id == id) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "system port".into(),
                    id,
                },
            ));
        }
        let port_type = imported_alias(
            &node,
            doc,
            "<sce:system-port>",
            "type",
            ForgeKind::TestPortType,
        )?;
        system_ports.push(TestSystemPort {
            id,
            port_type,
            source_line: Some(row_of(&node)),
        });
        system_port_nodes.push(node);
    }

    let components: Vec<String> = std::iter::once(TestConfigurationModel::MTC.to_string())
        .chain(ptcs.iter().map(|p| p.id.clone()))
        .collect();
    let component_of =
        |node: &roxmltree::Node, element: &str| -> Result<String, Located<ForgeError>> {
            let component = required_name(node, doc, element, "component")?;
            if components.contains(&component) {
                return Ok(component);
            }
            Err(located(
                node,
                doc,
                ValidationError::InvalidAttribute {
                    element: element.to_string(),
                    attr: "component".into(),
                    value: component,
                    allowed: components.clone(),
                },
            ))
        };
    // Each component port joins at most one `connect` or `map` (§11.6, ports
    // are one-to-one).
    let mut joined: Vec<(String, String)> = Vec::new();
    let port_joined_twice = |node: &roxmltree::Node, component: &str, port: &str| {
        test_profile_refusal(
            node,
            label,
            kind,
            TestProfileRule::PortConnection,
            port,
            format!(
                "the port '{port}' of the component '{component}' is joined by a second \
                 connect or map: every port of the configuration takes part in exactly one"
            ),
        )
    };

    let mut maps: Vec<TestMap> = Vec::new();
    for node in sce_children(root, "map") {
        let component = component_of(&node, "<sce:map>")?;
        let port = required_name(&node, doc, "<sce:map>", "port")?;
        let system_port = required_name(&node, doc, "<sce:map>", "system-port")?;
        if !system_ports.iter().any(|p| p.id == system_port) {
            return Err(located(
                &node,
                doc,
                ValidationError::InvalidAttribute {
                    element: "<sce:map>".into(),
                    attr: "system-port".into(),
                    value: system_port,
                    allowed: system_ports.iter().map(|p| p.id.clone()).collect(),
                },
            ));
        }
        let key = (component.clone(), port.clone());
        if joined.contains(&key) {
            return Err(port_joined_twice(&node, &component, &port));
        }
        joined.push(key);
        maps.push(TestMap {
            component,
            port,
            system_port,
            source_line: Some(row_of(&node)),
        });
    }

    let mut connects: Vec<TestConnect> = Vec::new();
    for node in sce_children(root, "connect") {
        let mut endpoints: Vec<TestEndpoint> = Vec::new();
        for endpoint in sce_children(&node, "endpoint") {
            let component = component_of(&endpoint, "<sce:endpoint>")?;
            let port = required_name(&endpoint, doc, "<sce:endpoint>", "port")?;
            let key = (component.clone(), port.clone());
            if joined.contains(&key) {
                return Err(port_joined_twice(&endpoint, &component, &port));
            }
            joined.push(key);
            endpoints.push(TestEndpoint {
                component,
                port,
                source_line: Some(row_of(&endpoint)),
            });
        }
        if endpoints.len() != 2 {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:connect>".into(),
                    attr: format!("endpoint count {}", endpoints.len()),
                    value: String::new(),
                    rule: "exactly two <sce:endpoint>: a connect joins one component port to \
                           another"
                        .into(),
                },
            ));
        }
        connects.push(TestConnect {
            endpoints,
            source_line: Some(row_of(&node)),
        });
    }

    // Every port of the test system interface is joined by exactly one map.
    for (port, node) in system_ports.iter().zip(&system_port_nodes) {
        let count = maps.iter().filter(|m| m.system_port == port.id).count();
        if count != 1 {
            return Err(test_profile_refusal(
                node,
                label,
                kind,
                TestProfileRule::PortConnection,
                &port.id,
                format!(
                    "the port '{}' of the test system interface is joined by {count} \
                     <sce:map>: every port of the configuration takes part in exactly one \
                     connect or map",
                    port.id
                ),
            ));
        }
    }

    Ok(TestConfigurationModel {
        name: label.identifier.to_string(),
        mtc,
        mtc_source_line: Some(row_of(mtc_node)),
        ptcs,
        system_ports,
        maps,
        connects,
        source_location: forge_source_location_of(root, doc),
    })
}

/// Read a `sce:kind="test-case"` document (docs/SCE_TEST_PROFILE.md §11.7):
/// the root's `sce:configuration`, an imported test configuration.
fn parse_test_case(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<TestCaseModel, Located<ForgeError>> {
    let kind = ForgeKind::TestCase;
    let doc = label.diagnostic_label;
    refuse_profile_datamodel(root, label, kind)?;
    let root_element = "<scxml sce:kind=\"test-case\">";
    let configuration = sce_attr(root, "configuration")
        .ok_or_else(|| {
            located(
                root,
                doc,
                ValidationError::MissingAttribute {
                    element: root_element.into(),
                    attr: "sce:configuration".into(),
                },
            )
        })?
        .trim()
        .to_string();
    let configurations = import_aliases_of(root, ForgeKind::TestConfiguration);
    if !configurations.contains(&configuration) {
        return Err(located(
            root,
            doc,
            ValidationError::InvalidAttribute {
                element: root_element.into(),
                attr: "sce:configuration".into(),
                value: configuration,
                allowed: configurations,
            },
        ));
    }
    Ok(TestCaseModel {
        name: label.identifier.to_string(),
        configuration,
        source_location: forge_source_location_of(root, doc),
    })
}

/// Read a `sce:kind="test-suite"` document (docs/SCE_TEST_PROFILE.md §11.8):
/// its module parameters and its `<sce:execute>` children in run order.
///
/// Held here: at most one imported feature model; each module parameter
/// declared once, of a scalar, `string[N]` or `bytes[N]` type, its default a
/// literal of that type; each test case an import, listed once; each guard a
/// delay in whole microseconds; each selection a condition of ADR 0057's
/// grammar, which needs a feature model to name. Whether a selection names
/// only the model's features, and whether every module parameter a component
/// reads is declared here with its type, need the imported documents, and are
/// asked where the imports are read.
fn parse_test_suite(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<TestSuiteModel, Located<ForgeError>> {
    let kind = ForgeKind::TestSuite;
    let doc = label.diagnostic_label;
    refuse_profile_datamodel(root, label, kind)?;

    // At most one feature model (§11.8). Read without the ledger: the
    // imports were taken by `parse_imports`.
    let feature_models: Vec<roxmltree::Node> = root
        .children()
        .filter(|c| {
            c.is_element()
                && c.tag_name().name() == "import"
                && c.tag_name().namespace() == Some(SCE_NAMESPACE)
                && c.attribute("kind") == Some(ForgeKind::FeatureModel.as_attr())
        })
        .collect();
    if let Some(second) = feature_models.get(1) {
        return Err(located(
            second,
            doc,
            ValidationError::FeatureModelImportedTwice {
                src: second.attribute("src").unwrap_or_default().to_string(),
            },
        ));
    }
    let features = feature_models
        .first()
        .and_then(|import| import.attribute("as"))
        .map(str::to_string);

    let mut module_parameters: Vec<TestModuleParameter> = Vec::new();
    for node in sce_children(root, "module-parameter") {
        let element = "<sce:module-parameter>";
        let id = required_name(&node, doc, element, "id")?;
        if module_parameters.iter().any(|p| p.id == id) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "module parameter".into(),
                    id,
                },
            ));
        }
        let element = format!("<sce:module-parameter id=\"{id}\">");
        let type_text = require_attr(&node, "type", &element, doc)?;
        let parameter_type = read_profile_type(&node, doc, &element, "type", &type_text)?;
        let literal_type = match &parameter_type {
            crate::forge::value_type::TypeOf::Scalar(scalar) => !scalar.is_float(),
            crate::forge::value_type::TypeOf::Text { .. }
            | crate::forge::value_type::TypeOf::Bytes { .. } => true,
            crate::forge::value_type::TypeOf::Optional { .. }
            | crate::forge::value_type::TypeOf::Record { .. }
            | crate::forge::value_type::TypeOf::Union { .. }
            | crate::forge::value_type::TypeOf::List { .. }
            | crate::forge::value_type::TypeOf::Map { .. }
            | crate::forge::value_type::TypeOf::Set { .. }
            | crate::forge::value_type::TypeOf::Decimal(_)
            | crate::forge::value_type::TypeOf::Param { .. }
            | crate::forge::value_type::TypeOf::Inductive { .. } => false,
        };
        if !literal_type {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element,
                    attr: "type".into(),
                    value: type_text,
                    rule: "an integer, `bool`, `enum:`, `string[N]` or `bytes[N]` type: a \
                           module parameter's default is a literal (docs/SCE_TEST_PROFILE.md \
                           §11.8)"
                        .into(),
                },
            ));
        }
        let value = require_attr(&node, "value", &element, doc)?;
        if let Err(rule) = crate::forge::test_profile::literal_of(&parameter_type, &value) {
            return Err(test_profile_refusal(
                &node,
                label,
                kind,
                TestProfileRule::Literal,
                &value,
                format!(
                    "{element} value '{value}' is not a value of {parameter_type}: expected \
                     {rule}"
                ),
            ));
        }
        module_parameters.push(TestModuleParameter {
            id,
            parameter_type,
            value,
            source_line: Some(row_of(&node)),
        });
    }

    let mut executes: Vec<TestExecute> = Vec::new();
    for node in sce_children(root, "execute") {
        let element = "<sce:execute>";
        let test_case = imported_alias(&node, doc, element, "test-case", ForgeKind::TestCase)?;
        if executes.iter().any(|e| e.test_case == test_case) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "test case of an <sce:execute>".into(),
                    id: test_case,
                },
            ));
        }
        let guard_us = match node.attribute("guard") {
            None => None,
            Some(guard) => Some(crate::forge::test_profile::duration_us(guard).map_err(
                |refusal| {
                    test_profile_refusal(
                        &node,
                        label,
                        kind,
                        TestProfileRule::Duration,
                        guard,
                        format!("{element} guard '{guard}': expected {}", refusal.rule()),
                    )
                },
            )?),
        };
        let requires = match node.attribute(crate::product_line::CONDITION_ATTRIBUTE) {
            None => None,
            Some(condition) => {
                let expr = crate::presence_condition::parse(condition).map_err(|error| {
                    located(
                        &node,
                        doc,
                        ValidationError::FeatureConditionMalformed {
                            condition: condition.to_string(),
                            reason: error.message,
                        },
                    )
                })?;
                if features.is_none() {
                    let (feature, _) = crate::product_line::first_feature(&expr);
                    return Err(located(
                        &node,
                        doc,
                        ValidationError::FeatureUndeclared {
                            feature: feature.to_string(),
                            model: None,
                        },
                    ));
                }
                Some(condition.trim().to_string())
            }
        };
        executes.push(TestExecute {
            test_case,
            guard_us,
            requires,
            source_line: Some(row_of(&node)),
        });
    }

    Ok(TestSuiteModel {
        name: label.identifier.to_string(),
        features,
        module_parameters,
        executes,
        source_location: forge_source_location_of(root, doc),
    })
}

/// Read a `sce:kind="feature-model"` document (ADR 0057 §2): its
/// `<sce:feature>` children, held to every rule of
/// [`crate::feature_model::FeatureModel::new`]. A refusal is placed on the
/// `<sce:feature>` that shows it.
fn parse_feature_model(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<FeaturesModel, Located<ForgeError>> {
    use crate::feature_model::{FeatureModel, FeatureModelError};

    let elements: Vec<roxmltree::Node> = sce_children(root, "feature").collect();
    let mut features = Vec::with_capacity(elements.len());
    for element in &elements {
        let name = element
            .attribute("name")
            .ok_or_else(|| {
                located(
                    element,
                    label.diagnostic_label,
                    ValidationError::MissingAttribute {
                        element: "<sce:feature>".into(),
                        attr: "name".into(),
                    },
                )
            })?
            .trim()
            .to_string();
        let requires = element
            .attribute("requires")
            .map(|list| list.split_ascii_whitespace().map(str::to_string).collect())
            .unwrap_or_default();
        features.push(FeatureEntry { name, requires });
    }
    let document = FeaturesModel {
        name: label.identifier.to_string(),
        features,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    };
    let Err(error) = FeatureModel::new(&document.declarations()) else {
        return Ok(document);
    };
    let model = document.name.clone();
    let named = |name: &str| document.features.iter().position(|f| f.name == name);
    let (at, refusal) = match error {
        FeatureModelError::InvalidName { name } => (
            named(&name),
            ValidationError::FeatureNameInvalid { model, name },
        ),
        // The second declaration is the one that repeats the name.
        FeatureModelError::DuplicateName { name } => (
            document
                .features
                .iter()
                .enumerate()
                .filter(|(_, f)| f.name == name)
                .nth(1)
                .map(|(index, _)| index),
            ValidationError::FeatureDeclaredTwice { model, name },
        ),
        FeatureModelError::UndeclaredRequirement { feature, missing } => (
            named(&feature),
            ValidationError::FeatureRequirementUndeclared {
                model,
                feature,
                missing,
            },
        ),
        FeatureModelError::Cycle { cycle } => (
            named(&cycle[0]),
            ValidationError::FeatureModelCycle { model, cycle },
        ),
    };
    let at = at.expect("each refusal names a feature the document declares");
    Err(located(&elements[at], label.diagnostic_label, refusal))
}

/// What a properties or an exploration document is of, as its one
/// `<sce:machine src>` or its one `<sce:deployment src>` writes it.
enum SubjectReference {
    /// The document of one machine (docs/adr/0115, D15).
    Machine(String),
    /// The YAML of a deployment of machines (docs/adr/0214, D7 and D8).
    Deployment(String),
}

/// The one `<sce:machine src>` of a properties or an exploration document
/// (docs/adr/0115, D15), the document it is of, or the one `<sce:deployment
/// src>` that stands in its place (docs/adr/0214, D7 and D8), the deployment
/// it is of, each as written. A second one of either, both together, or a
/// missing or empty `src`, is refused at the element that shows it; a
/// document that writes neither is refused for the `<sce:machine>` it lacks.
fn read_subject_reference(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
    kind: ForgeKind,
) -> Result<SubjectReference, Located<ForgeError>> {
    let doc = label.diagnostic_label;
    let machines: Vec<roxmltree::Node> = sce_children(root, "machine").collect();
    let deployments: Vec<roxmltree::Node> = sce_children(root, "deployment").collect();
    for (element, written) in [("machine", &machines), ("deployment", &deployments)] {
        if let Some(second) = written.get(1) {
            return Err(located(
                second,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:{element}>"),
                    attr: "(element)".into(),
                    value: String::new(),
                    rule: format!(
                        "exactly one <sce:{element}> per {kind} document: it is of one {element}"
                    ),
                },
            ));
        }
    }
    match (machines.first(), deployments.first()) {
        (Some(machine), None) => {
            required_text(machine, "<sce:machine>", "src", doc).map(SubjectReference::Machine)
        }
        (None, Some(deployment)) => required_text(deployment, "<sce:deployment>", "src", doc)
            .map(SubjectReference::Deployment),
        (Some(_), Some(deployment)) => Err(located(
            deployment,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "<sce:deployment>".into(),
                attr: "(element)".into(),
                value: String::new(),
                rule: format!(
                    "a {kind} document is of one machine (<sce:machine>) or of one deployment \
                     (<sce:deployment>), never of both"
                ),
            },
        )),
        (None, None) => Err(located(
            root,
            doc,
            ValidationError::MissingElement {
                kind,
                element: "sce:machine".into(),
            },
        )),
    }
}

/// The value of `attr` on `node`, trimmed: refused when it is missing or
/// empty.
fn required_text(
    node: &roxmltree::Node,
    element: &str,
    attr: &str,
    doc: &str,
) -> Result<String, Located<ForgeError>> {
    let value = node
        .attribute(attr)
        .ok_or_else(|| {
            located(
                node,
                doc,
                ValidationError::MissingAttribute {
                    element: element.into(),
                    attr: attr.into(),
                },
            )
        })?
        .trim()
        .to_string();
    if value.is_empty() {
        return Err(located(
            node,
            doc,
            ValidationError::EmptyValue {
                element: element.into(),
                attr: attr.into(),
            },
        ));
    }
    Ok(value)
}

/// The forms a property is written in (docs/adr/0115, D15), as the children of
/// `<sce:assume>` and `<sce:guarantee>` name them.
const PROPERTY_FORMS: &[&str] = &["always", "step", "recurs", "leads-to", "possible"];

/// Whether `name` is an identifier an expression can read an observer by: an
/// ASCII letter or an underscore, then letters, digits and underscores.
fn is_observer_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Read the properties of one `<sce:assume>` or `<sce:guarantee>`, each named
/// by its `req`, which no other property of the document shares (`seen`).
fn read_properties_of(
    block: &roxmltree::Node,
    label: DocumentLabel<'_>,
    seen: &mut std::collections::BTreeSet<String>,
) -> Result<Vec<Property>, Located<ForgeError>> {
    let doc = label.diagnostic_label;
    let mut properties = Vec::new();
    for node in sce_children_among(block, PROPERTY_FORMS) {
        let local = node.tag_name().name();
        let element = format!("<sce:{local}>");
        let req = required_text(&node, &element, "req", doc)?;
        if req.chars().any(char::is_whitespace) {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element,
                    attr: "req".into(),
                    value: req,
                    rule: "one sce:req token, which names the property: no whitespace".into(),
                },
            ));
        }
        if !seen.insert(req.clone()) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind: ForgeKind::Properties,
                    what: "property".into(),
                    id: req,
                },
            ));
        }
        let text = |attr: &str| required_text(&node, &element, attr, doc);
        let form = match local {
            "always" => PropertyForm::Always {
                cond: text("cond")?,
            },
            "step" => PropertyForm::Step {
                cond: text("cond")?,
            },
            "recurs" => {
                let unless = match node.attribute("unless") {
                    Some(_) => Some(text("unless")?),
                    None => None,
                };
                PropertyForm::Recurs {
                    cond: text("cond")?,
                    unless,
                }
            }
            "leads-to" => PropertyForm::LeadsTo {
                from: text("from")?,
                to: text("to")?,
            },
            _ => {
                let from = match node.attribute("from") {
                    Some(_) => Some(text("from")?),
                    None => None,
                };
                PropertyForm::Possible {
                    cond: text("cond")?,
                    from,
                }
            }
        };
        properties.push(Property {
            req,
            form,
            line: Some(row_of(&node)),
        });
    }
    Ok(properties)
}

/// Read the `<sce:arrival>` of one `<sce:assume>` (docs/adr/0115, D15):
/// whether the environment gives the machine its next event from outside only
/// when it is settled. At most one, and `when` names the one moment there is.
/// Read in no other place, so an `<sce:arrival>` anywhere else is an element
/// the parse leaves unread and refuses.
fn read_arrival(block: &roxmltree::Node, doc: &str) -> Result<bool, Located<ForgeError>> {
    let arrivals: Vec<roxmltree::Node> = sce_children(block, "arrival").collect();
    if let Some(second) = arrivals.get(1) {
        return Err(located(
            second,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "<sce:arrival>".into(),
                attr: "(element)".into(),
                value: String::new(),
                rule: "at most one <sce:arrival> per assumption: the environment waits for the \
                       machine or it does not"
                    .into(),
            },
        ));
    }
    let Some(arrival) = arrivals.first() else {
        return Ok(false);
    };
    let when = required_text(arrival, "<sce:arrival>", "when", doc)?;
    if when != "settled" {
        return Err(located(
            arrival,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "<sce:arrival>".into(),
                attr: "when".into(),
                value: when,
                rule: "settled: the host gives the next event from outside only when the \
                       machine is running, its macrostep ended and its external queue empty"
                    .into(),
            },
        ));
    }
    Ok(true)
}

/// Read the one value of an element of a refinement (docs/adr/0156, D6):
/// `expr`, an expression, or `value`, a text taken as written; `None` where
/// it writes neither, and refused where it writes both.
fn refinement_value(
    node: &roxmltree::Node,
    element: &str,
    doc: &str,
) -> Result<Option<RefinementValue>, Located<ForgeError>> {
    match (node.attribute("expr"), node.attribute("value")) {
        (Some(_), Some(value)) => Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.into(),
                attr: "value".into(),
                value: value.to_string(),
                rule: "a value is an expression (expr) or a text (value), never both".into(),
            },
        )),
        (Some(_), None) => Ok(Some(RefinementValue::Expr(required_text(
            node, element, "expr", doc,
        )?))),
        (None, Some(value)) => Ok(Some(RefinementValue::Text(value.to_string()))),
        (None, None) => Ok(None),
    }
}

/// The value of `attr` on `node`, required, as a name a TLA+ module or a
/// map reads: an identifier ([`is_observer_name`]).
fn refinement_name(
    node: &roxmltree::Node,
    element: &str,
    attr: &str,
    doc: &str,
) -> Result<String, Located<ForgeError>> {
    let name = required_text(node, element, attr, doc)?;
    if !is_observer_name(&name) {
        return Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.into(),
                attr: attr.into(),
                value: name,
                rule: "an identifier: an ASCII letter or an underscore, then letters, digits and \
                       underscores"
                    .into(),
            },
        ));
    }
    Ok(name)
}

/// The refusal of an element of a refinement written in the wrong place or
/// number, by the rule it breaks.
fn refinement_shape(
    node: &roxmltree::Node,
    element: &str,
    rule: &str,
    doc: &str,
) -> Located<ForgeError> {
    located(
        node,
        doc,
        ValidationError::AttributeRuleViolated {
            element: element.into(),
            attr: "(element)".into(),
            value: String::new(),
            rule: rule.into(),
        },
    )
}

/// Read the one `<sce:map name>` `node` of a refinement: its own `expr` or
/// `value`, or its cases and the `<sce:otherwise>` after them.
fn read_refinement_map(
    node: &roxmltree::Node,
    doc: &str,
) -> Result<RefinementMap, Located<ForgeError>> {
    let name = refinement_name(node, "<sce:map>", "name", doc)?;
    let case_nodes: Vec<roxmltree::Node> = sce_children(node, "case").collect();
    let otherwise_nodes: Vec<roxmltree::Node> = sce_children(node, "otherwise").collect();
    let own = refinement_value(node, "<sce:map>", doc)?;
    let otherwise = match (own, otherwise_nodes.as_slice()) {
        (Some(value), []) if case_nodes.is_empty() => value,
        (Some(_), _) => {
            return Err(refinement_shape(
                node,
                "<sce:map>",
                "a map gives its value by expr or value, or by its cases and an otherwise, \
                 never both",
                doc,
            ))
        }
        (None, [last]) => {
            if case_nodes.is_empty() {
                return Err(refinement_shape(
                    last,
                    "<sce:otherwise>",
                    "an otherwise follows at least one case: a map with one value writes it as \
                     its expr or value",
                    doc,
                ));
            }
            if case_nodes
                .iter()
                .any(|case| case.range().start > last.range().start)
            {
                return Err(refinement_shape(
                    last,
                    "<sce:otherwise>",
                    "the otherwise comes after every case: the cases are taken in order",
                    doc,
                ));
            }
            refinement_value(last, "<sce:otherwise>", doc)?.ok_or_else(|| {
                located(
                    last,
                    doc,
                    ValidationError::MissingAttribute {
                        element: "<sce:otherwise>".into(),
                        attr: "expr".into(),
                    },
                )
            })?
        }
        (None, []) if case_nodes.is_empty() => {
            return Err(located(
                node,
                doc,
                ValidationError::MissingAttribute {
                    element: "<sce:map>".into(),
                    attr: "expr".into(),
                },
            ))
        }
        (None, []) => {
            return Err(refinement_shape(
                node,
                "<sce:map>",
                "a map with cases ends with one <sce:otherwise>, its value where no case holds",
                doc,
            ))
        }
        (None, [_, second, ..]) => {
            return Err(refinement_shape(
                second,
                "<sce:otherwise>",
                "exactly one otherwise per map with cases",
                doc,
            ))
        }
    };
    let mut cases = Vec::with_capacity(case_nodes.len());
    for case in &case_nodes {
        let when = required_text(case, "<sce:case>", "when", doc)?;
        let then = refinement_value(case, "<sce:case>", doc)?.ok_or_else(|| {
            located(
                case,
                doc,
                ValidationError::MissingAttribute {
                    element: "<sce:case>".into(),
                    attr: "expr".into(),
                },
            )
        })?;
        cases.push(RefinementCase { when, then });
    }
    Ok(RefinementMap {
        name,
        cases,
        otherwise,
        line: Some(row_of(node)),
    })
}

/// Read the `<sce:refines>` of a properties document (docs/adr/0156, D6), at
/// most one: the promise module, its specification, the map of each of its
/// names, the prophecies the maps read and the clauses exported. Its `req` is
/// one no property of the document states (`seen`).
fn read_refinement(
    root: &roxmltree::Node,
    doc: &str,
    seen: &mut std::collections::BTreeSet<String>,
) -> Result<Option<PropertyRefinement>, Located<ForgeError>> {
    let kind = ForgeKind::Properties;
    let blocks: Vec<roxmltree::Node> = sce_children(root, "refines").collect();
    if let Some(second) = blocks.get(1) {
        return Err(refinement_shape(
            second,
            "<sce:refines>",
            "at most one <sce:refines> per properties document: a machine is judged against one \
             promise at a time",
            doc,
        ));
    }
    let Some(block) = blocks.first() else {
        return Ok(None);
    };
    let element = "<sce:refines>";
    let req = required_text(block, element, "req", doc)?;
    if req.chars().any(char::is_whitespace) {
        return Err(located(
            block,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.into(),
                attr: "req".into(),
                value: req,
                rule: "one sce:req token, which names the refinement: no whitespace".into(),
            },
        ));
    }
    if !seen.insert(req.clone()) {
        return Err(located(
            block,
            doc,
            ValidationError::DuplicateId {
                kind,
                what: "property".into(),
                id: req,
            },
        ));
    }
    let src = required_text(block, element, "src", doc)?;
    let spec = refinement_name(block, element, "spec", doc)?;

    let mut maps: Vec<RefinementMap> = Vec::new();
    for node in sce_children(block, "map") {
        let map = read_refinement_map(&node, doc)?;
        if maps.iter().any(|known| known.name == map.name) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "map".into(),
                    id: map.name,
                },
            ));
        }
        maps.push(map);
    }
    if maps.is_empty() {
        return Err(refinement_shape(
            block,
            element,
            "at least one <sce:map>: a promise with nothing mapped says nothing of the machine",
            doc,
        ));
    }

    let mut prophecies: Vec<RefinementProphecy> = Vec::new();
    for node in sce_children(block, "prophecy") {
        let id = refinement_name(&node, "<sce:prophecy>", "id", doc)?;
        if prophecies.iter().any(|known| known.id == id) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "prophecy".into(),
                    id,
                },
            ));
        }
        let predicts = required_text(&node, "<sce:prophecy>", "predicts", doc)?;
        let when = match node.attribute("when") {
            Some(_) => Some(required_text(&node, "<sce:prophecy>", "when", doc)?),
            None => None,
        };
        prophecies.push(RefinementProphecy {
            id,
            predicts,
            when,
            line: Some(row_of(&node)),
        });
    }

    let mut clauses: Vec<RefinementClause> = Vec::new();
    for node in sce_children(block, "clause") {
        let action = refinement_name(&node, "<sce:clause>", "action", doc)?;
        if clauses.iter().any(|known| known.action == action) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "clause".into(),
                    id: action,
                },
            ));
        }
        clauses.push(RefinementClause {
            action,
            line: Some(row_of(&node)),
        });
    }

    Ok(Some(PropertyRefinement {
        req,
        src,
        spec,
        maps,
        prophecies,
        clauses,
        line: Some(row_of(block)),
    }))
}

/// Read a `sce:kind="properties"` document (docs/adr/0115, D15): the machine
/// it is of, its observers, its assumptions, its guarantees and the
/// refinement it declares (docs/adr/0156, D6). A refusal is placed on the
/// element that shows it.
fn parse_properties(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<PropertiesModel, Located<ForgeError>> {
    let kind = ForgeKind::Properties;
    let doc = label.diagnostic_label;
    let (machine, deployment) = match read_subject_reference(root, label, kind)? {
        SubjectReference::Machine(src) => (Some(src), None),
        SubjectReference::Deployment(src) => (None, Some(src)),
    };
    // The properties hold of the machine in whichever variant is judged; the
    // exploration names that variant (docs/adr/0115, D15), and the
    // processors the build's host is declared to serve (docs/adr/0214, D2).
    if let Some(node) = sce_children(root, "machine").next() {
        let of_the_build = [
            (
                "features",
                "the features a machine is built with are named by its exploration, and the \
                 properties are of the machine in every variant judged",
            ),
            (
                "host-processors",
                "the processors a machine's host is declared to serve are named by its \
                 exploration, and the properties are of the machine in every build judged",
            ),
        ];
        for (attr, rule) in of_the_build {
            if let Some(written) = node.attribute(attr) {
                return Err(located(
                    &node,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:machine>".into(),
                        attr: attr.into(),
                        value: written.to_string(),
                        rule: rule.into(),
                    },
                ));
            }
        }
    }

    let mut observers: Vec<PropertyObserver> = Vec::new();
    for node in sce_children(root, "observer") {
        let id = required_text(&node, "<sce:observer>", "id", doc)?;
        if !is_observer_name(&id) {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:observer>".into(),
                    attr: "id".into(),
                    value: id,
                    rule: "an identifier a condition reads the observer by: an ASCII letter or \
                           an underscore, then letters, digits and underscores"
                        .into(),
                },
            ));
        }
        if observers.iter().any(|known| known.id == id) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "observer".into(),
                    id,
                },
            ));
        }
        let src = required_text(&node, "<sce:observer>", "src", doc)?;
        observers.push(PropertyObserver {
            id,
            src,
            line: Some(row_of(&node)),
        });
    }

    let (contracts, discharges) = read_composition(root, doc, kind, deployment.is_some())?;

    let mut seen = std::collections::BTreeSet::new();
    let assumes: Vec<roxmltree::Node> = sce_children(root, "assume").collect();
    if let Some(second) = assumes.get(1) {
        return Err(located(
            second,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "<sce:assume>".into(),
                attr: "(element)".into(),
                value: String::new(),
                rule: "at most one <sce:assume> per properties document: the assumption is one \
                       conjunction"
                    .into(),
            },
        ));
    }
    let (assumptions, arrives_settled) = match assumes.first() {
        Some(block) => (
            read_properties_of(block, label, &mut seen)?,
            read_arrival(block, doc)?,
        ),
        None => (Vec::new(), false),
    };

    let guarantee_blocks: Vec<roxmltree::Node> = sce_children(root, "guarantee").collect();
    let declares_refinement = sce_children(root, "refines").next().is_some();
    if let Some(second) = guarantee_blocks.get(1) {
        return Err(located(
            second,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "<sce:guarantee>".into(),
                attr: "(element)".into(),
                value: String::new(),
                rule: "exactly one <sce:guarantee> per properties document: the guarantee is \
                       one conjunction"
                    .into(),
            },
        ));
    }
    let invariants = read_invariants(root, doc, &mut seen)?;
    // docs/adr/0156, D6: a document that declares a refinement guarantees
    // that, and may guarantee nothing more; docs/adr/0115, D16: one that
    // states an invariant may guarantee nothing.
    let (guarantees, noninterference) = match guarantee_blocks.first() {
        Some(block) => {
            let guarantees = read_properties_of(block, label, &mut seen)?;
            let noninterference =
                read_noninterference(block, doc, &mut seen, deployment.is_some())?;
            if guarantees.is_empty() && noninterference.is_empty() {
                return Err(located(
                    block,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:guarantee>".into(),
                        attr: "(element)".into(),
                        value: String::new(),
                        rule: "at least one property: a document that guarantees nothing claims \
                               nothing"
                            .into(),
                    },
                ));
            }
            (guarantees, noninterference)
        }
        None if declares_refinement || !invariants.is_empty() => (Vec::new(), Vec::new()),
        None => {
            return Err(located(
                root,
                doc,
                ValidationError::MissingElement {
                    kind,
                    element: "sce:guarantee".into(),
                },
            ))
        }
    };
    let refinement = read_refinement(root, doc, &mut seen)?;

    Ok(PropertiesModel {
        name: label.identifier.to_string(),
        machine,
        deployment,
        contracts,
        discharges,
        observers,
        assumptions,
        arrives_settled,
        guarantees,
        invariants,
        noninterference,
        refinement,
        source_location: forge_source_location_of(root, doc),
    })
}

/// The `<sce:invariant id cond>` elements of a properties document
/// (docs/adr/0115, D16), in document order: each `id` an identifier, taken
/// by no other invariant and no `sce:req` of the document (`seen`), since a
/// verdict names each by it.
fn read_invariants(
    root: &roxmltree::Node,
    doc: &str,
    seen: &mut std::collections::BTreeSet<String>,
) -> Result<Vec<PropertyInvariant>, Located<ForgeError>> {
    let mut invariants = Vec::new();
    for node in sce_children(root, "invariant") {
        let element = "<sce:invariant>";
        let id = required_text(&node, element, "id", doc)?;
        if !is_observer_name(&id) {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: element.into(),
                    attr: "id".into(),
                    value: id,
                    rule: "an identifier a verdict names the invariant by: an ASCII letter or an \
                           underscore, then letters, digits and underscores"
                        .into(),
                },
            ));
        }
        if !seen.insert(id.clone()) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind: ForgeKind::Properties,
                    what: "property".into(),
                    id,
                },
            ));
        }
        let cond = required_text(&node, element, "cond", doc)?;
        invariants.push(PropertyInvariant {
            id,
            cond,
            line: Some(row_of(&node)),
        });
    }
    Ok(invariants)
}

/// Read the `<sce:noninterference req view>` statements of one
/// `<sce:guarantee>` (docs/adr/0151, D7 and D10), each named by its `req`,
/// which no other property of the document shares (`seen`): at most one of
/// each view, by the alias the machine imports it under, and at most one of
/// the machine, which names no view. Each is a property of two runs of one
/// machine, judged on the self-composition of its model, so the properties
/// of a deployment (`of_deployment`) state none. Whether the machine holds
/// the view named is the properties judge's to hold, which reads the machine.
fn read_noninterference(
    block: &roxmltree::Node,
    doc: &str,
    seen: &mut std::collections::BTreeSet<String>,
    of_deployment: bool,
) -> Result<Vec<PropertyNoninterference>, Located<ForgeError>> {
    let element = "<sce:noninterference>";
    let mut statements: Vec<PropertyNoninterference> = Vec::new();
    for node in sce_children(block, "noninterference") {
        if of_deployment {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: element.into(),
                    attr: "(element)".into(),
                    value: String::new(),
                    rule: "written in the properties of one machine (<sce:machine>) alone: a \
                           statement of two runs is judged on the self-composition of one \
                           machine's model"
                        .into(),
                },
            ));
        }
        let req = required_text(&node, element, "req", doc)?;
        if req.chars().any(char::is_whitespace) {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: element.into(),
                    attr: "req".into(),
                    value: req,
                    rule: "one sce:req token, which names the statement: no whitespace".into(),
                },
            ));
        }
        if !seen.insert(req.clone()) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind: ForgeKind::Properties,
                    what: "property".into(),
                    id: req,
                },
            ));
        }
        let view = match node.attribute("view") {
            Some(_) => Some(required_text(&node, element, "view", doc)?),
            None => None,
        };
        if statements.iter().any(|known| known.view == view) {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: element.into(),
                    attr: "view".into(),
                    value: view.unwrap_or_default(),
                    rule: "one statement of each view and one of the machine: a second states \
                           the first again"
                        .into(),
                },
            ));
        }
        statements.push(PropertyNoninterference {
            req,
            view,
            line: Some(row_of(&node)),
        });
    }
    Ok(statements)
}

/// The contracts and the discharges of the properties of a deployment
/// (docs/adr/0214, D9). Of a deployment (`of_deployment`): any number of
/// `<sce:contract machine properties>`, each machine named once, and any
/// number of `<sce:discharge assume of by from>`, each of two machines a
/// contract names, the one that assumes and another that guarantees, and
/// each assumption discharged once by one machine. Of one machine: neither.
/// Whether the deployment declares each machine, whether each properties
/// document is of that machine and states the property named, and whether a
/// guarantee implies the assumption it discharges, are the properties
/// judge's to hold, which reads them.
fn read_composition(
    root: &roxmltree::Node,
    doc: &str,
    kind: ForgeKind,
    of_deployment: bool,
) -> Result<(Vec<PropertyContract>, Vec<PropertyDischarge>), Located<ForgeError>> {
    let refused = |node: &roxmltree::Node, element: &str, attr: &str, value: &str, rule: &str| {
        located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: format!("<sce:{element}>"),
                attr: attr.to_string(),
                value: value.to_string(),
                rule: rule.to_string(),
            },
        )
    };
    if !of_deployment {
        for element in ["contract", "discharge"] {
            if let Some(node) = sce_children(root, element).next() {
                return Err(refused(
                    &node,
                    element,
                    "(element)",
                    "",
                    "written in the properties of a deployment (<sce:deployment>) alone: the \
                     properties of one machine are its own contract, and those of a deployment \
                     name which guarantee of one machine discharges an assumption of another",
                ));
            }
        }
        return Ok((Vec::new(), Vec::new()));
    }
    let mut contracts: Vec<PropertyContract> = Vec::new();
    for node in sce_children(root, "contract") {
        let machine = required_text(&node, "<sce:contract>", "machine", doc)?;
        if contracts.iter().any(|known| known.machine == machine) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "contract".into(),
                    id: machine,
                },
            ));
        }
        let properties = required_text(&node, "<sce:contract>", "properties", doc)?;
        contracts.push(PropertyContract {
            machine,
            properties,
            line: Some(row_of(&node)),
        });
    }
    let mut discharges: Vec<PropertyDischarge> = Vec::new();
    for node in sce_children(root, "discharge") {
        let assume = required_text(&node, "<sce:discharge>", "assume", doc)?;
        let of = required_text(&node, "<sce:discharge>", "of", doc)?;
        let by = required_text(&node, "<sce:discharge>", "by", doc)?;
        let from = required_text(&node, "<sce:discharge>", "from", doc)?;
        for (attr, machine) in [("of", &of), ("from", &from)] {
            if !contracts.iter().any(|known| known.machine == *machine) {
                return Err(refused(
                    &node,
                    "discharge",
                    attr,
                    machine,
                    "a machine a <sce:contract> of the document names: a discharge reads the \
                     properties of the machine that assumes and of the machine that guarantees",
                ));
            }
        }
        if of == from {
            return Err(refused(
                &node,
                "discharge",
                "from",
                &from,
                "another machine than the one that assumes: an assumption is of what a \
                 machine's peers send it, and no machine discharges its own",
            ));
        }
        if discharges
            .iter()
            .any(|known| known.assume == assume && known.of == of && known.from == from)
        {
            return Err(refused(
                &node,
                "discharge",
                "assume",
                &assume,
                "one discharge of an assumption by one machine: what that machine sends is \
                 discharged by one guarantee of it",
            ));
        }
        discharges.push(PropertyDischarge {
            assume,
            of,
            by,
            from,
            line: Some(row_of(&node)),
        });
    }
    Ok((contracts, discharges))
}

/// Read a `sce:kind="exploration"` document (docs/adr/0115, D15): the machine
/// it explores, the events that may come from outside and the most that come.
/// A refusal is placed on the element that shows it.
fn parse_exploration(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<ExplorationModel, Located<ForgeError>> {
    let kind = ForgeKind::Exploration;
    let doc = label.diagnostic_label;
    let (machine, deployment) = match read_subject_reference(root, label, kind)? {
        SubjectReference::Machine(src) => (Some(src), None),
        SubjectReference::Deployment(src) => (None, Some(src)),
    };
    let ExploredProduct {
        members,
        wire,
        journal,
        group,
        composed,
    } = read_explored_product(root, doc, kind, deployment.is_some())?;
    let features = read_explored_features(root, doc, kind)?;
    let host_processors = read_explored_processors(root, doc, kind)?;

    let blocks: Vec<roxmltree::Node> = sce_children(root, "outside").collect();
    if let Some(second) = blocks.get(1) {
        return Err(located(
            second,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "<sce:outside>".into(),
                attr: "(element)".into(),
                value: String::new(),
                rule: "at most one <sce:outside> per exploration document".into(),
            },
        ));
    }
    let mut outside: Vec<String> = Vec::new();
    let mut payloads: Vec<ExploredValues> = Vec::new();
    let mut origins: Vec<ExploredOrigins> = Vec::new();
    // `most` is written where the properties count the events that come;
    // where they assume that the environment waits for the machine to settle
    // it is not, which the judge holds, since it has both documents in hand.
    let mut most: Option<(u32, String)> = None;
    if let Some(block) = blocks.first() {
        if block.attribute("most").is_some() {
            let written = required_text(block, "<sce:outside>", "most", doc)?;
            let count = parse_int(&written).ok_or_else(|| {
                located(
                    block,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:outside>".into(),
                        attr: "most".into(),
                        value: written.clone(),
                        rule: "a count of events, an integer from 0 to 4294967295".into(),
                    },
                )
            })?;
            most = Some((count, written));
        }
        for node in sce_children(block, "event") {
            let name = required_text(&node, "<sce:event>", "name", doc)?;
            if name.split('.').any(str::is_empty) || name.chars().any(char::is_whitespace) {
                return Err(located(
                    &node,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:event>".into(),
                        attr: "name".into(),
                        value: name,
                        rule: "an event name: tokens separated by single dots, none empty, and no \
                               whitespace"
                            .into(),
                    },
                ));
            }
            if outside.contains(&name) {
                return Err(located(
                    &node,
                    doc,
                    ValidationError::DuplicateId {
                        kind,
                        what: "event".into(),
                        id: name,
                    },
                ));
            }
            let values = read_explored_values(&node, doc)?;
            if !values.is_empty() {
                payloads.push(ExploredValues {
                    name: name.clone(),
                    values,
                    line: Some(row_of(&node)),
                });
            }
            let named = read_explored_origins(&node, doc, kind)?;
            if !named.is_empty() {
                origins.push(ExploredOrigins {
                    name: name.clone(),
                    origins: named,
                    line: Some(row_of(&node)),
                });
            }
            outside.push(name);
        }
        if let Some((count, written)) = &most {
            if (*count == 0) != outside.is_empty() {
                return Err(located(
                    block,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:outside>".into(),
                        attr: "most".into(),
                        value: written.clone(),
                        rule: "events that may come and a most above 0, or neither: a most \
                               above 0 with no <sce:event> lets nothing come, and an event \
                               with a most of 0 never comes"
                            .into(),
                    },
                ));
            }
        }
    }

    let deployed = read_explored_data(root, "deployed", "data", EXPLORED_DATA_RULE, doc, kind)?;
    let sampled = read_explored_data(root, "sampled", "data", EXPLORED_DATA_RULE, doc, kind)?;
    let decoded = read_explored_data(
        root,
        "decoded",
        "schema",
        "at least one <sce:value>: the records a payload of the schema may read as, beside \
         no record",
        doc,
        kind,
    )?;

    Ok(ExplorationModel {
        name: label.identifier.to_string(),
        machine,
        deployment,
        members,
        wire,
        journal,
        group,
        composed,
        features,
        host_processors,
        outside,
        payloads,
        origins,
        deployed,
        sampled,
        decoded,
        most: most.map(|(count, _)| count),
        source_location: forge_source_location_of(root, doc),
    })
}

/// What an exploration of a deployment names of its search
/// ([`read_explored_product`]).
struct ExploredProduct {
    members: Vec<ExploredMember>,
    wire: Option<u32>,
    journal: Option<u32>,
    group: Option<u32>,
    composed: bool,
}

/// The count `attr` of `node`, the `<sce:{element}>` of an exploration of
/// a deployment: a count above 0, of what `rule` says.
fn read_product_count(
    node: &roxmltree::Node,
    (element, attr): (&str, &str),
    rule: &str,
    doc: &str,
) -> Result<u32, Located<ForgeError>> {
    let named = format!("<sce:{element}>");
    let written = required_text(node, &named, attr, doc)?;
    match parse_int(&written) {
        Some(count) if count > 0 => Ok(count),
        _ => Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: named,
                attr: attr.into(),
                value: written,
                rule: rule.into(),
            },
        )),
    }
}

/// The `most` of the one `<sce:{element}>` of an exploration of a
/// deployment, read as [`read_product_count`] reads it under `rule`, or none
/// where the exploration writes none. A second is refused: `one` says why
/// the product has one such bound.
fn read_one_product_most(
    root: &roxmltree::Node,
    element: &'static str,
    one: &str,
    rule: &str,
    doc: &str,
) -> Result<Option<u32>, Located<ForgeError>> {
    let written: Vec<roxmltree::Node> = sce_children(root, element).collect();
    if let Some(second) = written.get(1) {
        return Err(located(
            second,
            doc,
            ValidationError::AttributeRuleViolated {
                element: format!("<sce:{element}>"),
                attr: "(element)".into(),
                value: String::new(),
                rule: format!("at most one <sce:{element}> per exploration document: {one}"),
            },
        ));
    }
    written
        .first()
        .map(|node| read_product_count(node, (element, "most"), rule, doc))
        .transpose()
}

/// The members and the bounds of an exploration (docs/adr/0214, D7). Of a
/// deployment (`of_deployment`): one `<sce:member machine exploration>` for
/// each machine of the product, at least one, each machine named once, with
/// the count of its `sessions` where the product holds a family of them
/// (the amendment of 2026-12-09, S1); the `most` of at most one
/// `<sce:wire>`, of at most one `<sce:journal>` (D5) and of at most one
/// `<sce:group>` (D6), each a count above 0, or in their place one
/// `<sce:composed/>`, which searches no product (D9); and no
/// `<sce:outside>`, `<sce:deployed>`, `<sce:sampled>` or `<sce:decoded>`,
/// since each member's own exploration names what the environment gives
/// that member. Of
/// one machine: no member, no wire, no journal, no causal group and no
/// composition. Whether the deployment declares each machine named, and
/// whether each exploration is of that machine's document, are the
/// properties judge's to hold, which reads them.
fn read_explored_product(
    root: &roxmltree::Node,
    doc: &str,
    kind: ForgeKind,
    of_deployment: bool,
) -> Result<ExploredProduct, Located<ForgeError>> {
    let refused = |node: &roxmltree::Node, element: &str, rule: &str| {
        located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: format!("<sce:{element}>"),
                attr: "(element)".into(),
                value: String::new(),
                rule: rule.to_string(),
            },
        )
    };
    if !of_deployment {
        for element in ["member", "wire", "journal", "group", "composed"] {
            if let Some(node) = sce_children(root, element).next() {
                return Err(refused(
                    &node,
                    element,
                    "written in an exploration of a deployment (<sce:deployment>) alone: an \
                     exploration of one machine has no member, no wire, no journal and no causal \
                     group",
                ));
            }
        }
        return Ok(ExploredProduct {
            members: Vec::new(),
            wire: None,
            journal: None,
            group: None,
            composed: false,
        });
    }
    for element in ["outside", "deployed", "sampled", "decoded"] {
        if let Some(node) = sce_children(root, element).next() {
            return Err(refused(
                &node,
                element,
                "written in an exploration of one machine alone: an exploration of a \
                 deployment names its members, and each member's own exploration names what \
                 the environment gives that member",
            ));
        }
    }
    let mut members: Vec<ExploredMember> = Vec::new();
    for node in sce_children(root, "member") {
        let machine = required_text(&node, "<sce:member>", "machine", doc)?;
        if members.iter().any(|known| known.machine == machine) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "member".into(),
                    id: machine,
                },
            ));
        }
        let exploration = required_text(&node, "<sce:member>", "exploration", doc)?;
        // docs/adr/0214, the amendment of 2026-12-09, S1: how many sessions of
        // the machine the product holds, a count above 0.
        let sessions = match node.attribute("sessions") {
            Some(_) => Some(read_product_count(
                &node,
                ("member", "sessions"),
                "the most sessions of the machine the product holds, an integer from 1 to \
                 4294967295",
                doc,
            )?),
            None => None,
        };
        members.push(ExploredMember {
            machine,
            exploration,
            sessions,
            line: Some(row_of(&node)),
        });
    }
    if members.is_empty() {
        return Err(located(
            root,
            doc,
            ValidationError::MissingElement {
                kind,
                element: "sce:member".into(),
            },
        ));
    }
    // docs/adr/0214, D5 to D7: each bound of the product the exploration
    // names, at most one of each: the most events a wire holds, the most
    // entries a journal a member follows holds, and the most changes a causal
    // group of the product holds, each the model of that channel's bound.
    let wire = read_one_product_most(
        root,
        "wire",
        "every wire of the product holds at most as many events",
        "the most events a wire holds at once, an integer from 1 to 4294967295",
        doc,
    )?;
    let journal = read_one_product_most(
        root,
        "journal",
        "every journal of the product holds at most as many entries",
        "the most entries a journal holds, an integer from 1 to 4294967295",
        doc,
    )?;
    let group = read_one_product_most(
        root,
        "group",
        "every causal group of the product holds at most as many changes",
        "the most changes a causal group holds, an integer from 1 to 4294967295",
        doc,
    )?;
    // docs/adr/0214, D9: composed, the deployment is searched as no product,
    // so the exploration names no bound of one.
    let composing: Vec<roxmltree::Node> = sce_children(root, "composed").collect();
    if let Some(second) = composing.get(1) {
        return Err(refused(
            second,
            "composed",
            "at most one <sce:composed> per exploration document",
        ));
    }
    if let Some(node) = composing.first() {
        for (element, what, most) in [
            ("wire", "wire", wire),
            ("journal", "journal", journal),
            ("group", "causal group", group),
        ] {
            if most.is_some() {
                return Err(refused(
                    node,
                    "composed",
                    &format!(
                        "written with no <sce:{element}>: composed, each machine is judged alone \
                         and no product is searched, so no {what} holds a most; the product at a \
                         cutoff is another exploration's"
                    ),
                ));
            }
        }
    }
    Ok(ExploredProduct {
        members,
        wire,
        journal,
        group,
        composed: !composing.is_empty(),
    })
}

/// What a `<sce:deployed data>` and a `<sce:sampled data>` hold: the values
/// the `<data>` may hold, one of which is chosen.
const EXPLORED_DATA_RULE: &str =
    "at least one <sce:value>: the values the <data> may hold, one of which is chosen";

/// The values of one `<sce:deployed data>` or `<sce:sampled data>` each
/// (docs/adr/0115, D15), or of one `<sce:decoded schema>` each (docs/adr/0170,
/// the amendment of 2026-12-09, item 9), `element` naming which and
/// `attribute` what it names: the id of the `<data>` and the values that
/// `<data>` may hold, or the alias of the schema and the records a payload
/// may read as, at least one, each named once among the elements of its name
/// (`rule` saying what the values are). Whether the machine declares the
/// `<data>` or reads a payload as the schema, and whether each value is one
/// of its type, are the properties judge's to hold, which reads the machine.
fn read_explored_data(
    root: &roxmltree::Node,
    element: &'static str,
    attribute: &'static str,
    rule: &'static str,
    doc: &str,
    kind: ForgeKind,
) -> Result<Vec<ExploredValues>, Located<ForgeError>> {
    let written = format!("<sce:{element}>");
    let mut read: Vec<ExploredValues> = Vec::new();
    for node in sce_children(root, element) {
        let name = required_text(&node, &written, attribute, doc)?;
        if read.iter().any(|held| held.name == name) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: attribute.into(),
                    id: name,
                },
            ));
        }
        let values = read_explored_values(&node, doc)?;
        if values.is_empty() {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: written.clone(),
                    attr: attribute.into(),
                    value: name,
                    rule: rule.into(),
                },
            ));
        }
        read.push(ExploredValues {
            name,
            values,
            line: Some(row_of(&node)),
        });
    }
    Ok(read)
}

/// The text of each `<sce:value>` child of `node`, in document order, each a
/// JSON value (RFC 8259) trimmed of the space around it. A text that is no
/// JSON value is refused on its element.
fn read_explored_values(
    node: &roxmltree::Node,
    doc: &str,
) -> Result<Vec<String>, Located<ForgeError>> {
    sce_children(node, "value")
        .map(|value| {
            let text: String = value
                .descendants()
                .filter(roxmltree::Node::is_text)
                .filter_map(|text| text.text())
                .collect();
            let text = text.trim().to_string();
            match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(_) => Ok(text),
                Err(why) => Err(located(
                    &value,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:value>".into(),
                        attr: "(text)".into(),
                        value: text,
                        rule: format!(
                            "a JSON value, a byte string written {{\"hex\": \"...\"}}: \
                             {why}"
                        ),
                    },
                )),
            }
        })
        .collect()
}

/// Each `<sce:origin>` of the `<sce:event>` `node` of an exploration
/// (docs/adr/0214, the amendment of 2026-12-09, S14): the text an event from
/// outside may come with as its `_event.origin`, as written but for the
/// whitespace around it, the empty text for `<sce:origin/>`, each once.
fn read_explored_origins(
    node: &roxmltree::Node,
    doc: &str,
    kind: ForgeKind,
) -> Result<Vec<String>, Located<ForgeError>> {
    let mut read: Vec<String> = Vec::new();
    for origin in sce_children(node, "origin") {
        let text: String = origin
            .descendants()
            .filter(roxmltree::Node::is_text)
            .filter_map(|text| text.text())
            .collect();
        let text = text.trim().to_string();
        if read.contains(&text) {
            return Err(located(
                &origin,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "origin".into(),
                    id: text,
                },
            ));
        }
        read.push(text);
    }
    Ok(read)
}

/// The `features` of an exploration's `<sce:machine>` (docs/adr/0115, D15):
/// the features the machine is built with, a space-separated list of feature
/// names (ADR 0057 §2), each once. Written empty, it names the variant with no
/// feature on; not written, no variant. Whether the machine's feature model
/// declares each, and holds what each requires, is the projection's to judge,
/// as it is for `generate --features`.
fn read_explored_features(
    root: &roxmltree::Node,
    doc: &str,
    kind: ForgeKind,
) -> Result<Option<Vec<String>>, Located<ForgeError>> {
    let Some(node) = sce_children(root, "machine").next() else {
        return Ok(None);
    };
    let Some(written) = node.attribute("features") else {
        return Ok(None);
    };
    let mut features: Vec<String> = Vec::new();
    for name in written.split_whitespace() {
        if !crate::feature_model::is_feature_name(name) {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:machine>".into(),
                    attr: "features".into(),
                    value: written.to_string(),
                    rule: "feature names separated by spaces, each of lowercase ASCII letters \
                           and digits in words joined by single hyphens, starting with a letter"
                        .into(),
                },
            ));
        }
        if features.iter().any(|known| known == name) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "feature".into(),
                    id: name.to_string(),
                },
            ));
        }
        features.push(name.to_string());
    }
    Ok(Some(features))
}

/// The `host-processors` of an exploration's `<sce:machine>`
/// (docs/adr/0214, D2): the `type` of each Event I/O Processor the host of
/// the machine's build is declared to serve, a space-separated list, each
/// once, as `generate --host-processor` is given each. None is of the prefix
/// SCE keeps for the processors it defines itself
/// ([`crate::host_processor_analyzer::is_reserved_type`]), which no host
/// serves in its place. Not written, the host serves none.
fn read_explored_processors(
    root: &roxmltree::Node,
    doc: &str,
    kind: ForgeKind,
) -> Result<Vec<String>, Located<ForgeError>> {
    let Some(node) = sce_children(root, "machine").next() else {
        return Ok(Vec::new());
    };
    let Some(written) = node.attribute("host-processors") else {
        return Ok(Vec::new());
    };
    let mut types: Vec<String> = Vec::new();
    for name in written.split_whitespace() {
        if crate::host_processor_analyzer::is_reserved_type(name) {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:machine>".into(),
                    attr: "host-processors".into(),
                    value: written.to_string(),
                    rule: format!(
                        "types of Event I/O Processors a host serves, separated by spaces, \
                         none under the prefix `{}`, which is reserved for the processors \
                         SCE defines itself",
                        crate::host_processor_analyzer::RESERVED_TYPE_PREFIX
                    ),
                },
            ));
        }
        if types.iter().any(|known| known == name) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "host processor".into(),
                    id: name.to_string(),
                },
            ));
        }
        types.push(name.to_string());
    }
    Ok(types)
}

/// Read a `sce:kind="view"` document (docs/adr/0151, D1 and D5): its viewer,
/// its tables and who may read their rows, and its query and result or its
/// relations. The parser holds the document to its shape; the keys, the order,
/// the filter of each table and the refusals that read the documents it imports
/// are the plan's ([`crate::forge::view`]). A refusal is placed on the element
/// that shows it.
fn parse_view(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<ViewModel, Located<ForgeError>> {
    let kind = ForgeKind::View;
    let doc = label.diagnostic_label;

    let viewers: Vec<roxmltree::Node> = sce_children(root, "viewer").collect();
    if let Some(second) = viewers.get(1) {
        return Err(located(
            second,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "<sce:viewer>".into(),
                attr: "(element)".into(),
                value: String::new(),
                rule: "at most one <sce:viewer> per view document: a value is one viewer's".into(),
            },
        ));
    }
    let viewer = match viewers.first() {
        Some(node) => {
            let of = required_text(node, "<sce:viewer>", "of", doc)?;
            let Some(of) = ViewerOf::from_attr(&of) else {
                return Err(located(
                    node,
                    doc,
                    ValidationError::InvalidAttribute {
                        element: "<sce:viewer>".into(),
                        attr: "of".into(),
                        value: of,
                        allowed: ViewerOf::ALL_NAMES.iter().map(|s| s.to_string()).collect(),
                    },
                ));
            };
            Some(ViewViewer {
                of,
                line: Some(row_of(node)),
            })
        }
        None => None,
    };

    let table_nodes: Vec<roxmltree::Node> = sce_children(root, "table").collect();
    let params = read_view_params(root, table_nodes.first(), doc)?;
    let mut tables: Vec<ViewTable> = Vec::new();
    for node in &table_nodes {
        let table = read_view_table(node, doc)?;
        if tables.iter().any(|t| t.name == table.name) {
            return Err(located(
                node,
                doc,
                ValidationError::DuplicateId {
                    kind,
                    what: "table".into(),
                    id: table.name,
                },
            ));
        }
        tables.push(table);
    }
    if tables.is_empty() {
        return Err(located(
            root,
            doc,
            ValidationError::MissingElement {
                kind,
                element: "sce:table".into(),
            },
        ));
    }

    let queries: Vec<roxmltree::Node> = sce_children(root, "query").collect();
    let results: Vec<roxmltree::Node> = sce_children(root, "result").collect();
    let pages: Vec<roxmltree::Node> = sce_children(root, "page").collect();
    let relations: Vec<roxmltree::Node> = sce_children(root, "relation").collect();
    let body = match (queries.first(), relations.first()) {
        (Some(_), Some(relation)) => {
            return Err(located(
                relation,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:relation>".into(),
                    attr: "(element)".into(),
                    value: String::new(),
                    rule: "a view document is a query or a document of relations, never both: \
                           a query reads the relations of another document through \
                           <sce:visible relations>"
                        .into(),
                },
            ))
        }
        (Some(query), None) => {
            if let Some(second) = queries.get(1) {
                return Err(one_per_view(second, "<sce:query>", doc));
            }
            let Some(result) = results.first() else {
                return Err(located(
                    root,
                    doc,
                    ValidationError::MissingElement {
                        kind,
                        element: "sce:result".into(),
                    },
                ));
            };
            if let Some(second) = results.get(1) {
                return Err(one_per_view(second, "<sce:result>", doc));
            }
            if let Some(second) = pages.get(1) {
                return Err(one_per_view(second, "<sce:page>", doc));
            }
            let page = match pages.first() {
                Some(page) => Some(read_view_page(page, result, doc)?),
                None => None,
            };
            let read = read_view_query(query, result, page, doc)?;
            // docs/adr/0194, D11: every read of a binding of the parameters is a
            // page, so a view with parameters declares how it is paged.
            if read.page.is_none() && !params.is_empty() {
                return Err(located(
                    root,
                    doc,
                    ValidationError::ViewPageMismatch {
                        view: label.identifier.to_string(),
                        subject: "<sce:page>".into(),
                        reason: format!(
                            "the view declares the parameters {} and no <sce:page>, and every \
                             read of a binding of its parameters is a page",
                            params
                                .iter()
                                .map(|p| format!("'{}'", p.name))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    },
                ));
            }
            ViewBody::Query(Box::new(read))
        }
        (None, Some(_)) => {
            if let Some(result) = results.first() {
                return Err(located(
                    result,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:result>".into(),
                        attr: "(element)".into(),
                        value: String::new(),
                        rule: "a document of relations has no result: its relations are read \
                               through the <sce:visible> of the views that import it"
                            .into(),
                    },
                ));
            }
            if let Some(node) = viewers.first() {
                return Err(located(
                    node,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:viewer>".into(),
                        attr: "(element)".into(),
                        value: String::new(),
                        rule: "a document of relations has no viewer: a relation is read for \
                               the viewer of the view whose filter joins it"
                            .into(),
                    },
                ));
            }
            // docs/adr/0194, D1: the one input of a document of relations is its
            // table of tuples, and a viewer's filter reads its relations whole.
            if let Some(param) = params.first() {
                return Err(located_at_line(
                    doc,
                    param.line,
                    ValidationError::ViewParameterNotKeyed {
                        view: label.identifier.to_string(),
                        parameter: param.name.clone(),
                        reason: "is declared by a document of relations, whose relations a \
                                 viewer's filter reads whole"
                            .into(),
                    },
                ));
            }
            if let Some(page) = pages.first() {
                return Err(located(
                    page,
                    doc,
                    ValidationError::ViewPageMismatch {
                        view: label.identifier.to_string(),
                        subject: "<sce:page>".into(),
                        reason: "a document of relations has no result, and so no page: its \
                                 relations are read through the <sce:visible> of the views that \
                                 import it"
                            .into(),
                    },
                ));
            }
            let tuples = match tables.as_slice() {
                [one] => one,
                [_, second, ..] => {
                    return Err(located(
                        &table_nodes[1],
                        doc,
                        ValidationError::AttributeRuleViolated {
                            element: "<sce:table>".into(),
                            attr: "name".into(),
                            value: second.name.clone(),
                            rule: "a document of relations reads one table, the tuples its \
                                   relations are derived from"
                                .into(),
                        },
                    ))
                }
                [] => unreachable!("a view without a table was refused above"),
            };
            if !matches!(
                &tuples.source,
                ViewTableSource::Type(ValueType::Set { key, .. })
                    if matches!(**key, ValueType::Record { .. })
            ) || tuples.visibility.is_some()
            {
                return Err(located(
                    &table_nodes[0],
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:table>".into(),
                        attr: "type".into(),
                        value: tuples.name.clone(),
                        rule: "the table of a document of relations is a set<record:Tuple>[B] of \
                               relation tuples, with no <sce:visible> and no public: its rows are \
                               read only for the viewer a filter joins them with"
                            .into(),
                    },
                ));
            }
            let mut read: Vec<ViewRelation> = Vec::new();
            for node in &relations {
                let relation = read_view_relation(node, doc)?;
                if read
                    .iter()
                    .any(|r| r.name == relation.name && r.object == relation.object)
                {
                    return Err(located(
                        node,
                        doc,
                        ValidationError::DuplicateId {
                            kind,
                            what: "relation".into(),
                            id: format!("{}#{}", relation.object, relation.name),
                        },
                    ));
                }
                read.push(relation);
            }
            ViewBody::Relations { relations: read }
        }
        (None, None) => {
            return Err(located(
                root,
                doc,
                ValidationError::MissingElement {
                    kind,
                    element: "sce:query".into(),
                },
            ))
        }
    };

    Ok(ViewModel {
        name: label.identifier.to_string(),
        viewer,
        params,
        tables,
        body,
        source_location: forge_source_location_of(root, doc),
    })
}

/// The `<sce:param name type>` elements of a view (docs/adr/0194, D1), each
/// written before the first table, `first_table`, with a name an expression
/// reads as `$name`, unique among them, and a type of the one grammar, every
/// bound stated.
fn read_view_params(
    root: &roxmltree::Node,
    first_table: Option<&roxmltree::Node>,
    doc: &str,
) -> Result<Vec<ViewParam>, Located<ForgeError>> {
    const ELEMENT: &str = "<sce:param>";
    let mut params: Vec<ViewParam> = Vec::new();
    for node in sce_children(root, "param") {
        if first_table.is_some_and(|table| table.range().start < node.range().start) {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: ELEMENT.into(),
                    attr: "(element)".into(),
                    value: String::new(),
                    rule: "a view declares its parameters before its tables (docs/adr/0194, D1)"
                        .into(),
                },
            ));
        }
        let name = required_text(&node, ELEMENT, "name", doc)?;
        let identifier = name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !identifier {
            return Err(located(
                &node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: ELEMENT.into(),
                    attr: "name".into(),
                    value: name,
                    rule: "a parameter of a view is read as $name in an expression, so its name \
                           is an identifier: a letter or '_', then letters, digits or '_'"
                        .into(),
                },
            ));
        }
        if params.iter().any(|p| p.name == name) {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind: ForgeKind::View,
                    what: "parameter".into(),
                    id: name,
                },
            ));
        }
        let text = required_text(&node, ELEMENT, "type", doc)?;
        let ty = read_resolved_type(&node, doc, ELEMENT, "type", &text, OptionalElems::OrRecord)?
            .bounded()
            .map_err(|refusal| type_rule_refusal(&node, doc, ELEMENT, "type", &text, &refusal))?;
        params.push(ViewParam {
            name,
            ty,
            line: Some(row_of(&node)),
        });
    }
    Ok(params)
}

/// The `<sce:page type after>` of a view (docs/adr/0194, D4), written after its
/// result `result`: the record a page is and the record of a seek key, each a
/// record of an imported event schema. What each record declares is held to
/// the result where the plan is made.
fn read_view_page(
    node: &roxmltree::Node,
    result: &roxmltree::Node,
    doc: &str,
) -> Result<ViewPage, Located<ForgeError>> {
    const ELEMENT: &str = "<sce:page>";
    if node.range().start < result.range().start {
        return Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: ELEMENT.into(),
                attr: "(element)".into(),
                value: String::new(),
                rule: "a view declares its page after its result (docs/adr/0194, D4)".into(),
            },
        ));
    }
    let record = |attr: &str| -> Result<String, Located<ForgeError>> {
        let text = required_text(node, ELEMENT, attr, doc)?;
        match read_written_type(node, doc, ELEMENT, attr, &text, OptionalElems::OrRecord)? {
            WrittenType::Record { alias } => Ok(alias),
            _ => Err(located(
                node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: ELEMENT.into(),
                    attr: attr.into(),
                    value: text,
                    rule: "a page and the key it is read after are each a record of an imported \
                           event schema, record:<alias>"
                        .into(),
                },
            )),
        }
    };
    Ok(ViewPage {
        record: record("type")?,
        after: record("after")?,
        line: Some(row_of(node)),
    })
}

/// The refusal of a second `element` in a view document.
fn one_per_view(node: &roxmltree::Node, element: &str, doc: &str) -> Located<ForgeError> {
    located(
        node,
        doc,
        ValidationError::AttributeRuleViolated {
            element: element.into(),
            attr: "(element)".into(),
            value: String::new(),
            rule: format!("exactly one {element} per view document: a view has one value"),
        },
    )
}

/// One `<sce:table>` of a view: its name, its `type` or `view`, and who may read
/// a row.
fn read_view_table(node: &roxmltree::Node, doc: &str) -> Result<ViewTable, Located<ForgeError>> {
    const ELEMENT: &str = "<sce:table>";
    let name = required_text(node, ELEMENT, "name", doc)?;
    let source = match (node.attribute("type"), node.attribute("view")) {
        (Some(text), None) => {
            let written =
                read_resolved_type(node, doc, ELEMENT, "type", text, OptionalElems::OrRecord)?;
            let ty = written
                .bounded()
                .map_err(|refusal| type_rule_refusal(node, doc, ELEMENT, "type", text, &refusal))?;
            if !matches!(ty, ValueType::Map { .. } | ValueType::Set { .. }) {
                return Err(located(
                    node,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element: ELEMENT.into(),
                        attr: "type".into(),
                        value: text.to_string(),
                        rule: "a table is a map<K, V>[B] or a set<K>[B] of the machine \
                               (docs/adr/0108): a view reads rows by key"
                            .into(),
                    },
                ));
            }
            ViewTableSource::Type(ty)
        }
        (None, Some(view)) => {
            let view = view.trim();
            if view.is_empty() {
                return Err(located(
                    node,
                    doc,
                    ValidationError::EmptyValue {
                        element: ELEMENT.into(),
                        attr: "view".into(),
                    },
                ));
            }
            ViewTableSource::View(view.to_string())
        }
        (Some(_), Some(_)) => {
            return Err(located(
                node,
                doc,
                ValidationError::IncompatibleAttributes {
                    element: ELEMENT.into(),
                    detail: "a table is of a type or of another view, not both".into(),
                },
            ))
        }
        (None, None) => {
            return Err(located(
                node,
                doc,
                ValidationError::RequireEither {
                    element: ELEMENT.into(),
                    alternatives: vec!["type".into(), "view".into()],
                },
            ))
        }
    };
    let public = match node.attribute("public").map(str::trim) {
        None => false,
        Some("true") => true,
        Some(other) => {
            return Err(located(
                node,
                doc,
                ValidationError::InvalidAttribute {
                    element: ELEMENT.into(),
                    attr: "public".into(),
                    value: other.to_string(),
                    allowed: vec!["true".into()],
                },
            ))
        }
    };
    let visibles: Vec<roxmltree::Node> = sce_children(node, "visible").collect();
    if let Some(second) = visibles.get(1) {
        return Err(located(
            second,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "<sce:visible>".into(),
                attr: "(element)".into(),
                value: String::new(),
                rule: "at most one <sce:visible> per table: a row is read by the viewers of one \
                       relation"
                    .into(),
            },
        ));
    }
    let visibility = match (public, visibles.first()) {
        (true, Some(_)) => {
            return Err(located(
                node,
                doc,
                ValidationError::IncompatibleAttributes {
                    element: ELEMENT.into(),
                    detail: "a table every viewer may read (public=\"true\") names no relation a \
                             viewer must stand in (<sce:visible>)"
                        .into(),
                },
            ))
        }
        (true, None) => Some(ViewVisibility::Public),
        (false, Some(visible)) => Some(ViewVisibility::Relation {
            relations: required_text(visible, "<sce:visible>", "relations", doc)?,
            relation: required_text(visible, "<sce:visible>", "relation", doc)?,
            object: required_text(visible, "<sce:visible>", "object", doc)?,
            at: match visible.attribute("at").map(str::trim) {
                Some("") => {
                    return Err(located(
                        visible,
                        doc,
                        ValidationError::EmptyValue {
                            element: "<sce:visible>".into(),
                            attr: "at".into(),
                        },
                    ))
                }
                other => other.map(str::to_string),
            },
        }),
        (false, None) => None,
    };
    Ok(ViewTable {
        name,
        source,
        visibility,
        line: Some(row_of(node)),
    })
}

/// The operators a `<sce:query>` holds, in the order they are written.
const VIEW_QUERY_STEPS: &[&str] = &["from", "join", "where", "group", "select", "order"];

/// The columns a `<sce:group>` gives.
const VIEW_GROUP_OUTPUTS: &[&str] = &["field", "count", "sum", "min", "max", "nest"];

/// A `<sce:query>` and its `<sce:result>`: one `<sce:from>` first, then any
/// number of `<sce:join>` and `<sce:where>` in the order they apply, then one
/// `<sce:group>` or `<sce:select>`, then at most one `<sce:order>`; `page` is
/// the view's `<sce:page>`, read before it (docs/adr/0194, D4).
fn read_view_query(
    query: &roxmltree::Node,
    result: &roxmltree::Node,
    page: Option<ViewPage>,
    doc: &str,
) -> Result<ViewQuery, Located<ForgeError>> {
    let misplaced = |node: &roxmltree::Node, rule: &str| {
        located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: format!("<sce:{}>", node.tag_name().name()),
                attr: "(element)".into(),
                value: String::new(),
                rule: rule.to_string(),
            },
        )
    };
    let mut from: Option<ViewSource> = None;
    let mut steps: Vec<ViewStep> = Vec::new();
    let mut shape: Option<ViewShape> = None;
    let mut order: Option<(Vec<ViewOrderKey>, u32)> = None;
    let mut aliases: Vec<String> = Vec::new();
    for node in sce_children_among(query, VIEW_QUERY_STEPS) {
        let element = node.tag_name().name();
        if element != "from" && from.is_none() {
            return Err(misplaced(
                &node,
                "a query begins with one <sce:from>, the table its rows are first read from",
            ));
        }
        if order.is_some() {
            return Err(misplaced(
                &node,
                "<sce:order> is the last operator of a query",
            ));
        }
        if shape.is_some() && element != "order" {
            return Err(misplaced(
                &node,
                "a query projects its rows once, by one <sce:group> or one <sce:select>, and \
                 only an <sce:order> follows it",
            ));
        }
        match element {
            "from" => {
                if from.is_some() {
                    return Err(misplaced(&node, "a query has one <sce:from>"));
                }
                let source = ViewSource {
                    table: required_text(&node, "<sce:from>", "table", doc)?,
                    alias: required_text(&node, "<sce:from>", "as", doc)?,
                    line: Some(row_of(&node)),
                };
                aliases.push(source.alias.clone());
                from = Some(source);
            }
            "join" => {
                let alias = required_text(&node, "<sce:join>", "as", doc)?;
                if aliases.contains(&alias) {
                    return Err(located(
                        &node,
                        doc,
                        ValidationError::DuplicateId {
                            kind: ForgeKind::View,
                            what: "alias".into(),
                            id: alias,
                        },
                    ));
                }
                let kind = match node.attribute("kind").map(str::trim) {
                    None | Some("inner") => ViewJoinKind::Inner,
                    Some("left") => ViewJoinKind::Left,
                    Some(other) => {
                        return Err(located(
                            &node,
                            doc,
                            ValidationError::InvalidAttribute {
                                element: "<sce:join>".into(),
                                attr: "kind".into(),
                                value: other.to_string(),
                                allowed: vec!["inner".into(), "left".into()],
                            },
                        ))
                    }
                };
                aliases.push(alias.clone());
                steps.push(ViewStep::Join(ViewJoin {
                    table: required_text(&node, "<sce:join>", "table", doc)?,
                    alias,
                    on: required_text(&node, "<sce:join>", "on", doc)?,
                    kind,
                    line: Some(row_of(&node)),
                }));
            }
            "where" => steps.push(ViewStep::Where(ViewWhere {
                cond: required_text(&node, "<sce:where>", "cond", doc)?,
                line: Some(row_of(&node)),
            })),
            "group" => shape = Some(ViewShape::Group(read_view_group(&node, doc)?)),
            "select" => {
                let fields = read_view_fields(&node, "<sce:select>", doc)?;
                shape = Some(ViewShape::Select(ViewSelect {
                    fields,
                    line: Some(row_of(&node)),
                }));
            }
            "order" => {
                let by = required_text(&node, "<sce:order>", "by", doc)?;
                order = Some((
                    read_view_order(&node, "<sce:order>", "by", &by, doc)?,
                    row_of(&node),
                ));
            }
            other => {
                unreachable!("sce_children_among hands out only {VIEW_QUERY_STEPS:?}, not {other}")
            }
        }
    }
    let Some(from) = from else {
        return Err(located(
            query,
            doc,
            ValidationError::MissingElement {
                kind: ForgeKind::View,
                element: "sce:from".into(),
            },
        ));
    };
    let Some(shape) = shape else {
        return Err(located(
            query,
            doc,
            ValidationError::RequireEither {
                element: "<sce:query>".into(),
                alternatives: vec!["<sce:group>".into(), "<sce:select>".into()],
            },
        ));
    };
    let (order, order_line) = match order {
        Some((keys, line)) => (keys, Some(line)),
        None => (Vec::new(), None),
    };
    Ok(ViewQuery {
        from,
        steps,
        shape,
        order,
        order_line,
        result: read_view_result(result, doc)?,
        page,
        line: Some(row_of(query)),
    })
}

/// `<sce:group by>` and its columns, each name once.
fn read_view_group(node: &roxmltree::Node, doc: &str) -> Result<ViewGroup, Located<ForgeError>> {
    let by_text = required_text(node, "<sce:group>", "by", doc)?;
    let by = split_view_list(&by_text);
    if by.is_empty() {
        return Err(located(
            node,
            doc,
            ValidationError::EmptyValue {
                element: "<sce:group>".into(),
                attr: "by".into(),
            },
        ));
    }
    let mut outputs: Vec<ViewGroupOutput> = Vec::new();
    for child in sce_children_among(node, VIEW_GROUP_OUTPUTS) {
        let element = child.tag_name().name();
        let tag = format!("<sce:{element}>");
        let name = required_text(&child, &tag, "name", doc)?;
        let line = Some(row_of(&child));
        let field = |expr: String| ViewOutputField {
            name: name.clone(),
            expr,
            line,
        };
        let output = match element {
            "field" => ViewGroupOutput::Field(field(required_text(&child, &tag, "expr", doc)?)),
            "count" => ViewGroupOutput::Count {
                name: name.clone(),
                line,
            },
            "sum" => ViewGroupOutput::Sum(field(required_text(&child, &tag, "expr", doc)?)),
            "min" => ViewGroupOutput::Min(field(required_text(&child, &tag, "expr", doc)?)),
            "max" => ViewGroupOutput::Max(field(required_text(&child, &tag, "expr", doc)?)),
            "nest" => ViewGroupOutput::Nest(read_view_nest(&child, name.clone(), doc)?),
            other => unreachable!(
                "sce_children_among hands out only {VIEW_GROUP_OUTPUTS:?}, not {other}"
            ),
        };
        if outputs.iter().any(|o| o.name() == name) {
            return Err(located(
                &child,
                doc,
                ValidationError::DuplicateId {
                    kind: ForgeKind::View,
                    what: "column".into(),
                    id: name,
                },
            ));
        }
        outputs.push(output);
    }
    if outputs.is_empty() {
        return Err(located(
            node,
            doc,
            ValidationError::MissingElement {
                kind: ForgeKind::View,
                element: "sce:field".into(),
            },
        ));
    }
    Ok(ViewGroup {
        by,
        outputs,
        line: Some(row_of(node)),
    })
}

/// The `<sce:field name expr>` children of `node`, at least one, each name once.
fn read_view_fields(
    node: &roxmltree::Node,
    element: &str,
    doc: &str,
) -> Result<Vec<ViewOutputField>, Located<ForgeError>> {
    let mut fields: Vec<ViewOutputField> = Vec::new();
    for child in sce_children(node, "field") {
        let field = ViewOutputField {
            name: required_text(&child, "<sce:field>", "name", doc)?,
            expr: required_text(&child, "<sce:field>", "expr", doc)?,
            line: Some(row_of(&child)),
        };
        if fields.iter().any(|f| f.name == field.name) {
            return Err(located(
                &child,
                doc,
                ValidationError::DuplicateId {
                    kind: ForgeKind::View,
                    what: "field".into(),
                    id: field.name,
                },
            ));
        }
        fields.push(field);
    }
    if fields.is_empty() {
        return Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.into(),
                attr: "(element)".into(),
                value: String::new(),
                rule: "at least one <sce:field name expr>: a row of no column is no row".into(),
            },
        ));
    }
    Ok(fields)
}

/// `<sce:nest name row order bound>`: the group's rows, each a record of `row`
/// of its fields, in its order, cut at its bound (docs/adr/0151, D1 and D2).
fn read_view_nest(
    node: &roxmltree::Node,
    name: String,
    doc: &str,
) -> Result<ViewNest, Located<ForgeError>> {
    const ELEMENT: &str = "<sce:nest>";
    let text = required_text(node, ELEMENT, "row", doc)?;
    let WrittenType::Record { alias: row } =
        read_written_type(node, doc, ELEMENT, "row", &text, OptionalElems::OrRecord)?
    else {
        return Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: ELEMENT.into(),
                attr: "row".into(),
                value: text,
                rule: "a row of a nest is a record of an imported event schema, record:<alias>"
                    .into(),
            },
        ));
    };
    let bound_text = required_text(node, ELEMENT, "bound", doc)?;
    let Some(bound) = read_view_bound(&bound_text) else {
        return Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: ELEMENT.into(),
                attr: "bound".into(),
                value: bound_text,
                rule: "a bound is a count from 1 to 4294967295, or name=count, a count a build \
                       may move by its name (docs/adr/0050)"
                    .into(),
            },
        ));
    };
    let order = match node.attribute("order") {
        Some(written) => read_view_order(node, ELEMENT, "order", written, doc)?,
        None => Vec::new(),
    };
    Ok(ViewNest {
        name,
        row,
        bound,
        order,
        fields: read_view_fields(node, ELEMENT, doc)?,
        line: Some(row_of(node)),
    })
}

/// The keys an order attribute lists, separated by commas: each an expression,
/// then `asc` or `desc` or neither, which is ascending, then `absent first` or
/// `absent last` or neither, which leaves an absent value before every present
/// one (docs/adr/0151, D2).
fn read_view_order(
    node: &roxmltree::Node,
    element: &str,
    attr: &str,
    written: &str,
    doc: &str,
) -> Result<Vec<ViewOrderKey>, Located<ForgeError>> {
    let mut keys: Vec<ViewOrderKey> = Vec::new();
    for item in split_view_list(written) {
        let ends_term = |rest: &&str| rest.ends_with(char::is_whitespace);
        let (rest, absent) = if let Some(rest) = item.strip_suffix("absent first").filter(ends_term)
        {
            (rest.trim_end(), Some(AbsentPlace::First))
        } else if let Some(rest) = item.strip_suffix("absent last").filter(ends_term) {
            (rest.trim_end(), Some(AbsentPlace::Last))
        } else {
            (item.as_str(), None)
        };
        let (expr, descending) = match rest.rsplit_once(char::is_whitespace) {
            Some((expr, "desc")) => (expr.trim(), true),
            Some((expr, "asc")) => (expr.trim(), false),
            _ => (rest, false),
        };
        if expr.is_empty() {
            return Err(located(
                node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: element.into(),
                    attr: attr.into(),
                    value: written.to_string(),
                    rule: "each key of an order is an expression, then asc or desc or neither, \
                           then absent first or absent last or neither"
                        .into(),
                },
            ));
        }
        keys.push(ViewOrderKey {
            expr: expr.to_string(),
            descending,
            absent,
        });
    }
    if keys.is_empty() {
        return Err(located(
            node,
            doc,
            ValidationError::EmptyValue {
                element: element.into(),
                attr: attr.into(),
            },
        ));
    }
    Ok(keys)
}

/// `<sce:result type key bound>`: a record of an imported event schema, the
/// fields of it the result is keyed by, and its bound, a number or `name=N`.
fn read_view_result(node: &roxmltree::Node, doc: &str) -> Result<ViewResult, Located<ForgeError>> {
    const ELEMENT: &str = "<sce:result>";
    let text = required_text(node, ELEMENT, "type", doc)?;
    let ty = read_written_type(node, doc, ELEMENT, "type", &text, OptionalElems::OrRecord)?;
    let WrittenType::Record { alias: record } = ty else {
        return Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: ELEMENT.into(),
                attr: "type".into(),
                value: text,
                rule: "a row of a result is a record of an imported event schema, record:<alias>"
                    .into(),
            },
        ));
    };
    let key_text = required_text(node, ELEMENT, "key", doc)?;
    let key: Vec<String> = key_text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect();
    let bound_text = required_text(node, ELEMENT, "bound", doc)?;
    let Some(bound) = read_view_bound(&bound_text) else {
        return Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: ELEMENT.into(),
                attr: "bound".into(),
                value: bound_text,
                rule: "a bound is a count from 1 to 4294967295, or name=count, a count a build \
                       may move by its name (docs/adr/0050)"
                    .into(),
            },
        ));
    };
    Ok(ViewResult {
        record,
        key,
        bound,
        line: Some(row_of(node)),
    })
}

/// A bound as a type's bracket spells it, without the bracket: `N` or
/// `name=N`, `N` above 0, the number a build gives the name in its place.
fn read_view_bound(text: &str) -> Option<Bound> {
    let text = text.trim();
    let (name, count) = match text.split_once('=') {
        Some((name, count)) => (Some(name.trim()), count.trim()),
        None => (None, text),
    };
    let max = parse_int(count).filter(|n| *n > 0)?;
    match name {
        None => Some(Bound::of(max)),
        Some(name) => {
            let well_formed = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
            well_formed.then(|| Bound::named(name, crate::limits::resolve(name, max)))
        }
    }
}

/// The items of a list attribute, split at its commas that stand outside every
/// parenthesis, bracket and string literal, each trimmed; empty items dropped.
fn split_view_list(text: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut current = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if let Some(open) = quote {
            current.push(c);
            if c == '\\' {
                if let Some(escaped) = chars.next() {
                    current.push(escaped);
                }
            } else if c == open {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                current.push(c);
            }
            '(' | '[' => {
                depth += 1;
                current.push(c);
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            ',' if depth == 0 => items.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    items.push(current);
    items
        .into_iter()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

/// The rewrites `<sce:relation>`, `<sce:all>` and `<sce:but-not>` hold.
const VIEW_REWRITE_TERMS: &[&str] = &["direct", "computed", "through", "all", "but-not"];

/// One `<sce:relation name object>` of a document of relations (docs/adr/0151,
/// D5).
fn read_view_relation(
    node: &roxmltree::Node,
    doc: &str,
) -> Result<ViewRelation, Located<ForgeError>> {
    Ok(ViewRelation {
        name: required_text(node, "<sce:relation>", "name", doc)?,
        object: required_text(node, "<sce:relation>", "object", doc)?,
        rewrite: read_view_rewrite(node, RewriteCombine::Union, doc)?,
        line: Some(row_of(node)),
    })
}

/// The rewrite `node`'s children write, its terms combined by `combine`: at
/// least one term, and at most one `<sce:but-not>`, whose own children are united.
fn read_view_rewrite(
    node: &roxmltree::Node,
    combine: RewriteCombine,
    doc: &str,
) -> Result<RelationRewrite, Located<ForgeError>> {
    let element = format!("<sce:{}>", node.tag_name().name());
    let mut terms: Vec<RewriteTerm> = Vec::new();
    let mut excluded: Option<Box<RelationRewrite>> = None;
    for child in sce_children_among(node, VIEW_REWRITE_TERMS) {
        let term = match child.tag_name().name() {
            "direct" => {
                let mut subjects: Vec<SubjectSet> = Vec::new();
                for token in child.attribute("subjects").unwrap_or("").split_whitespace() {
                    let Some((object, relation)) = token
                        .split_once('#')
                        .filter(|(o, r)| !o.is_empty() && !r.is_empty())
                    else {
                        return Err(located(
                            &child,
                            doc,
                            ValidationError::AttributeRuleViolated {
                                element: "<sce:direct>".into(),
                                attr: "subjects".into(),
                                value: token.to_string(),
                                rule: "a set of principals is object#relation: the subjects of \
                                       a relation of an object of that type"
                                    .into(),
                            },
                        ));
                    };
                    subjects.push(SubjectSet {
                        object: object.to_string(),
                        relation: relation.to_string(),
                    });
                }
                RewriteTerm::Direct { subjects }
            }
            "computed" => RewriteTerm::Computed {
                relation: required_text(&child, "<sce:computed>", "relation", doc)?,
            },
            "through" => RewriteTerm::Through {
                relation: required_text(&child, "<sce:through>", "relation", doc)?,
                then: required_text(&child, "<sce:through>", "then", doc)?,
            },
            "all" => RewriteTerm::All(read_view_rewrite(
                &child,
                RewriteCombine::Intersection,
                doc,
            )?),
            "but-not" => {
                if excluded.is_some() {
                    return Err(located(
                        &child,
                        doc,
                        ValidationError::AttributeRuleViolated {
                            element: "<sce:but-not>".into(),
                            attr: "(element)".into(),
                            value: String::new(),
                            rule: format!(
                                "at most one <sce:but-not> under {element}: write every \
                                 exclusion as a child of it"
                            ),
                        },
                    ));
                }
                excluded = Some(Box::new(read_view_rewrite(
                    &child,
                    RewriteCombine::Union,
                    doc,
                )?));
                continue;
            }
            other => unreachable!(
                "sce_children_among hands out only {VIEW_REWRITE_TERMS:?}, not {other}"
            ),
        };
        terms.push(term);
    }
    if terms.is_empty() {
        return Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element,
                attr: "(element)".into(),
                value: String::new(),
                rule: "a rewrite derives its subjects from at least one <sce:direct>, \
                       <sce:computed>, <sce:through> or <sce:all>; an exclusion alone derives \
                       none"
                    .into(),
            },
        ));
    }
    Ok(RelationRewrite {
        combine,
        terms,
        excluded,
    })
}

/// Parse an `sce:kind="enum"` document into an [`EnumModel`].
///
/// Shape (design RFC §2.1):
/// ```xml
/// <scxml sce:kind="enum" name="result" sce:underlying-type="uint8">
///   <datamodel>
///     <data id="variants">
///       <sce:variant name="ok"      value="0"/>
///       <sce:variant name="error"   value="1"/>
///       <sce:variant name="timeout" value="2"/>
///     </data>
///   </datamodel>
/// </scxml>
/// ```
///
/// Parse-time invariants (each maps to a `DiagnosticCode`):
///   * `sce:underlying-type` present and one of the fixed-width integer
///     carriers `uint8`/`uint16`/`uint32`/`uint64`/`int8`/`int16`/
///     `int32`/`int64` — `validation/enum-unsupported-underlying-type`
///     otherwise. Signed carriers exist because C and C++ enumerations
///     have always allowed them and because a negative sentinel beside
///     a measurement range is the ordinary spelling for "no reading" in
///     a signal catalogue.
///   * At least one `<sce:variant>` declared — `validation/enum-no-variants`
///     when empty
///   * Variant `name`s unique within the document —
///     `validation/enum-variant-duplicate-name`
///   * Variant `value`s unique within the document (the bijectivity
///     invariant that distinguishes Enum from Lookup) —
///     `validation/enum-variant-duplicate-value`
///   * Each variant value fits in the declared underlying type —
///     `validation/enum-variant-value-overflows-underlying`
fn parse_enum(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<EnumModel, Located<ForgeError>> {
    // 1. sce:underlying-type attribute — required, must be one of the
    //    four supported unsigned-integer carriers.
    let declared = crate::sce_attr::read(root, "underlying-type")
        .ok_or_else(|| {
            located(
                root,
                label.diagnostic_label,
                ValidationError::MissingAttribute {
                    element: "<scxml sce:kind=\"enum\">".into(),
                    attr: "sce:underlying-type".into(),
                },
            )
        })?
        .trim()
        .to_string();
    let underlying_type = match SceType::from_attr(&declared) {
        Some(t) if t.int_bit_width().is_some() => t,
        _ => {
            return Err(located(
                root,
                label.diagnostic_label,
                ValidationError::EnumUnsupportedUnderlyingType {
                    name: label.identifier.to_string(),
                    declared,
                },
            ));
        }
    };

    // Inclusive range of the declared carrier. `SceType::int_value_range`
    // is the SSOT the narrowing layer in `event_schema_check` also reads,
    // so a variant this parser admits can never be one that layer then
    // calls out of range.
    let (min_value, max_value) = underlying_type
        .int_value_range()
        .expect("gate above admitted only integer carriers");

    // 2. <datamodel> is the host for the <data id="variants"> wrapper
    //    that holds the <sce:variant> elements. Mirrors the same
    //    structural shape Lookup uses for <sce:entry>.
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Enum,
                element: "datamodel".into(),
            },
        )
    })?;

    // 3. Walk every <data> child and collect any <sce:variant> children
    //    underneath. Authors may organise variants under any <data>
    //    wrapper (the conventional `id="variants"` is documentation,
    //    not load-bearing on the IR).
    let mut variants: Vec<EnumVariant> = Vec::new();
    let mut seen_names: std::collections::BTreeMap<String, ()> = std::collections::BTreeMap::new();
    // first_value_seen carries (value -> first variant name) so the
    // duplicate-value diagnostic names both colliding variants.
    let mut first_value_seen: std::collections::BTreeMap<i128, String> =
        std::collections::BTreeMap::new();
    // The explicit `sce:text` of each variant read so far, folded, and the names
    // of every variant, for the uniqueness rule of `sce:text` (docs/adr/0015).
    let mut texts_seen: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    // Which revision of the enum this document is (docs/adr/0044): read
    // before the variants, whose `sce:since` is held to it.
    let revision = read_revision(
        root,
        "<scxml sce:kind=\"enum\">",
        "enum",
        label.diagnostic_label,
    )?;
    let declared_names: Vec<String> = data_children(&datamodel)
        .flat_map(|data| sce_children(&data, "variant").collect::<Vec<_>>())
        .filter_map(|child| child.attribute("name").map(|n| n.trim().to_string()))
        .collect();

    for data in data_children(&datamodel) {
        for child in sce_children(&data, "variant") {
            let name = child
                .attribute("name")
                .ok_or_else(|| {
                    located(
                        &child,
                        label.diagnostic_label,
                        ValidationError::MissingAttribute {
                            element: "<sce:variant>".into(),
                            attr: "name".into(),
                        },
                    )
                })?
                .trim()
                .to_string();
            if name.is_empty() {
                return Err(located(
                    &child,
                    label.diagnostic_label,
                    ValidationError::EmptyValue {
                        element: "<sce:variant>".into(),
                        attr: "name".into(),
                    },
                ));
            }
            let value_str = child
                .attribute("value")
                .ok_or_else(|| {
                    located(
                        &child,
                        label.diagnostic_label,
                        ValidationError::MissingAttribute {
                            element: "<sce:variant>".into(),
                            attr: "value".into(),
                        },
                    )
                })?
                .trim()
                .to_string();
            // Accept decimal + hex (`0x` prefix) per the same loose
            // grammar Lookup keys allow, with an optional leading `-`
            // so a signed carrier can name its negative variants. The
            // sign is parsed independently of the declared carrier and
            // then range-checked against it below — that ordering is
            // what lets `-1` on a `uint8` report as an out-of-range
            // value rather than as a malformed literal.
            let value: i128 = parse_variant_value(&value_str).ok_or_else(|| {
                located(
                    &child,
                    label.diagnostic_label,
                    ValidationError::NumericParse {
                        element: "<sce:variant>".into(),
                        attr: "value".into(),
                        value: value_str.clone(),
                        detail: "expected an integer (decimal or 0x-prefixed hex, \
                                 optionally signed)"
                            .into(),
                    },
                )
            })?;

            if seen_names.insert(name.clone(), ()).is_some() {
                return Err(located(
                    &child,
                    label.diagnostic_label,
                    ValidationError::EnumVariantDuplicateName {
                        enum_name: label.identifier.to_string(),
                        name,
                    },
                ));
            }

            if value < min_value || value > max_value {
                return Err(located(
                    &child,
                    label.diagnostic_label,
                    ValidationError::EnumVariantValueOverflowsUnderlying {
                        enum_name: label.identifier.to_string(),
                        variant_name: name,
                        value,
                        underlying: declared.clone(),
                    },
                ));
            }

            if let Some(first_name) = first_value_seen.get(&value) {
                return Err(located(
                    &child,
                    label.diagnostic_label,
                    ValidationError::EnumVariantDuplicateValue {
                        enum_name: label.identifier.to_string(),
                        value,
                        first_name: first_name.clone(),
                        second_name: name,
                    },
                ));
            }

            // `sce:text` is the text a codec of text lines writes and reads for the
            // variant (docs/adr/0015): an `iana-token`, and no other variant's
            // text or name under ASCII case folding, so a text read off the wire
            // names at most one variant. A name that is nobody's explicit text is
            // not held to either rule here; the codec that reads it by name is.
            let text = match crate::sce_attr::read(&child, "text").map(str::trim) {
                None => None,
                Some(t) => {
                    if !crate::forge::content_line_enum::is_token(t) {
                        return Err(located(
                            &child,
                            label.diagnostic_label,
                            ValidationError::AttributeRuleViolated {
                                element: "<sce:variant>".into(),
                                attr: "sce:text".into(),
                                value: t.to_string(),
                                rule: "the ASCII letters, digits and `-` of an iana-token, \
                                       and not empty"
                                    .into(),
                            },
                        ));
                    }
                    let folded = t.to_ascii_lowercase();
                    let clash = texts_seen.get(&folded).cloned().or_else(|| {
                        declared_names
                            .iter()
                            .find(|n| **n != name && n.to_ascii_lowercase() == folded)
                            .cloned()
                    });
                    if let Some(other) = clash {
                        return Err(located(
                            &child,
                            label.diagnostic_label,
                            ValidationError::AttributeRuleViolated {
                                element: "<sce:variant>".into(),
                                attr: "sce:text".into(),
                                value: t.to_string(),
                                rule: format!(
                                    "unique in its enum under ASCII case folding; `{t}` is \
                                     already the text of variant `{other}`"
                                ),
                            },
                        ));
                    }
                    texts_seen.insert(folded, name.clone());
                    Some(t.to_string())
                }
            };

            // `sce:since`: the revision of the enum that added the variant
            // (docs/adr/0044), from 2 up to the root's `sce:revision`. A
            // variant of the first revision declares none.
            let since = read_variant_since(&child, &name, revision, label.diagnostic_label)?;

            let source_line = Some(row_of(&child));
            first_value_seen.insert(value, name.clone());
            variants.push(EnumVariant {
                name,
                value,
                value_text: value_str,
                text,
                since,
                source_line,
            });
        }
    }

    if variants.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EnumNoVariants {
                name: label.identifier.to_string(),
            },
        ));
    }

    // Strict variant membership — `sce:strict-variants`
    // opt-out attribute on the enum's `<scxml>` root. Defaults to
    // `true` (strict) when absent. Reject any string other than the
    // canonical `"true"` / `"false"` so authors get a typed
    // diagnostic rather than a silent accept on typos like
    // `sce:strict-variants="no"`.
    let strict_variants = match crate::sce_attr::read(root, "strict-variants").map(str::trim) {
        None | Some("true") => true,
        Some("false") => false,
        Some(other) => {
            return Err(located(
                root,
                label.diagnostic_label,
                ValidationError::InvalidAttribute {
                    element: "<scxml sce:kind=\"enum\">".into(),
                    attr: "sce:strict-variants".into(),
                    value: other.to_string(),
                    allowed: vec!["true".into(), "false".into()],
                },
            ));
        }
    };

    Ok(EnumModel {
        name: label.identifier.to_string(),
        underlying_type,
        variants,
        strict_variants,
        revision,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

/// `sce:since` on one `<sce:variant>` of an enum whose root declares
/// `revision`: the revision that added the variant, `2..=` the enum's own, or
/// `None` for a variant of the first revision (docs/adr/0044). Anything else
/// is refused, in the words the same rule on an event schema's field uses.
fn read_variant_since(
    variant: &roxmltree::Node,
    name: &str,
    revision: Option<u32>,
    doc_name: &str,
) -> Result<Option<u32>, Located<ForgeError>> {
    let latest = revision.unwrap_or(1);
    let Some(text) = crate::sce_attr::read(variant, "since") else {
        return Ok(None);
    };
    match text.trim().parse::<u32>() {
        Ok(n) if (2..=latest).contains(&n) => Ok(Some(n)),
        _ => {
            let rule = if latest < 2 {
                "the revision that added the variant, from 2 up to the enum's sce:revision — \
                 this enum declares no revision past the first, so none of its variants was \
                 added later"
                    .to_string()
            } else {
                format!(
                    "the revision that added the variant, an integer from 2 up to the enum's \
                     sce:revision ({latest}); a variant of the first revision declares none"
                )
            };
            Err(located(
                variant,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:variant name=\"{name}\">"),
                    attr: "sce:since".into(),
                    value: text.to_string(),
                    rule,
                },
            ))
        }
    }
}

// ── Condition parsing ──────────────────────────────────────────

fn parse_condition(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<ConditionModel, Located<ForgeError>> {
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Condition,
                element: "datamodel".into(),
            },
        )
    })?;

    let mut inputs = Vec::new();
    let mut expr = String::new();
    let mut expr_spelling = None;
    let mut out_field: Option<String> = None;

    for data in data_children(&datamodel) {
        let field = parse_forge_field(&data, label.diagnostic_label)?;
        match field.direction {
            Direction::In => inputs.push(field),
            Direction::Out => {
                // A condition answers ONE question. `ConditionModel` holds a
                // single `expr` and the emitted function returns a single
                // bool, so a second output used to overwrite the first and
                // leave no trace: the document declared `supported` and
                // `decided`, the generator exited 0, and the emitted function
                // was named for the document while computing the LAST
                // expression. Nothing was wrong with the C++ — it answered a
                // different question than the document asked, which no
                // compiler can notice.
                if let Some(first) = &out_field {
                    return Err(located(
                        &data,
                        label.diagnostic_label,
                        ValidationError::IncompatibleAttributes {
                            element: format!("condition '{}'", label.identifier),
                            detail: format!(
                                "a condition yields exactly one value, and '{first}' already \
                                 declares it — so '{}' cannot also be an output. Until this \
                                 check existed the second output silently replaced the first \
                                 and the document generated cleanly, naming the function for \
                                 the first while computing the second. Give each output its \
                                 own condition document, or use sce:kind=\"transform\", which \
                                 emits one function per output",
                                field.id
                            ),
                        },
                    ));
                }
                out_field = Some(field.id.clone());
                if let Some(e) = &field.expr {
                    expr = e.clone();
                    expr_spelling = field.expr_spelling.clone();
                } else {
                    return Err(located(
                        &data,
                        label.diagnostic_label,
                        ValidationError::MissingAttribute {
                            element: "Condition output field".into(),
                            attr: "expr".into(),
                        },
                    ));
                }
            }
            Direction::Internal => {
                return Err(located(
                    &data,
                    label.diagnostic_label,
                    ValidationError::InvalidDirection {
                        kind: ForgeKind::Condition,
                        direction: "internal".into(),
                        field: field.id,
                    },
                ));
            }
        }
    }

    if inputs.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Condition,
                what: "input field".into(),
            },
        ));
    }
    if expr.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Condition,
                element: "output field with an 'expr' attribute".into(),
            },
        ));
    }

    Ok(ConditionModel {
        name: label.identifier.to_string(),
        inputs,
        expr,
        expr_spelling,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

// ── Codec parsing ──────────────────────────────────────────────

/// The attributes that place a positional field, none of which means
/// anything in a CBOR map (SCE_FORGE.md §4.6).
const CODEC_POSITIONAL_ATTRS: &[&str] = &[
    "byte",
    "bit-offset",
    "bit-size",
    "endian",
    "length-field",
    "length-arith",
    "present-if",
    "dma-burst-align",
];

/// A `sce:encoding="cbor"` codec: one CBOR map whose entries are the
/// `<data sce:key>` elements of its `<datamodel>` (SCE_FORGE.md §4.6).
///
/// Every positional construct is refused rather than ignored — a
/// `sce:byte` on an entry, a `<sce:field>`, `<sce:flags>`, `<sce:repeat>`,
/// `<sce:tlv-chain>`, `<sce:embed>`, a variant, flag inputs, test vectors —
/// because an author who wrote one expected it to shape the wire, and a
/// map has no position for it to shape.
fn parse_cbor_codec(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<CodecModel, Located<ForgeError>> {
    let doc = label.diagnostic_label;
    // A document says which spelling of absence it is written in before any of
    // its entries is read (docs/adr/0055, section 8): format 1 is refused, never
    // read.
    crate::forge::codec_format::judge(root, doc)?;
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            doc,
            ValidationError::MissingElement {
                kind: ForgeKind::Codec,
                element: "datamodel".into(),
            },
        )
    })?;
    if let Some(attr) = ["default-endian"]
        .into_iter()
        .find(|a| sce_attr(root, a).is_some())
    {
        return Err(located(
            root,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "Codec".into(),
                attr: format!("sce:{attr}"),
                value: sce_attr(root, attr).unwrap_or_default(),
                rule: "no byte-order attribute on a sce:encoding=\"cbor\" codec: CBOR fixes its \
                       own byte order"
                    .into(),
            },
        ));
    }
    // What this encoding takes inside `<datamodel>`: `<data>` entries only.
    for child in datamodel.children().filter(|c| c.is_element()) {
        let name = child.tag_name().name();
        if name != "data" {
            return Err(located(
                &child,
                doc,
                ValidationError::UnexpectedChildElement {
                    parent: "Codec datamodel (sce:encoding=\"cbor\")".into(),
                    child: name.to_string(),
                    allowed: vec!["data".into()],
                },
            ));
        }
    }
    for element in ["variant", "flag-inputs", "test-vector"] {
        if let Some(child) = find_child(root, element) {
            return Err(located(
                &child,
                doc,
                ValidationError::UnexpectedChildElement {
                    parent: "Codec (sce:encoding=\"cbor\")".into(),
                    child: format!("sce:{element}"),
                    allowed: vec!["datamodel".into()],
                },
            ));
        }
    }

    let mut entries: Vec<CborEntry> = Vec::new();
    for data in data_children(&datamodel) {
        // The input frame names no field; its length means nothing in a map.
        if sce_attr(&data, "direction").as_deref() == Some("in") {
            judge_input_frame_type(&data, doc)?;
            continue;
        }
        entries.push(parse_cbor_entry(&data, doc, &entries)?);
    }
    if entries.is_empty() {
        return Err(located(
            &datamodel,
            doc,
            ValidationError::MissingElement {
                kind: ForgeKind::Codec,
                element: "data sce:key".into(),
            },
        ));
    }

    Ok(CodecModel {
        name: label.identifier.to_string(),
        default_endian: Endian::Big,
        input_length: None,
        fields: Vec::new(),
        variant: None,
        flag_inputs: Vec::new(),
        test_vectors: Vec::new(),
        source_location: forge_source_location_of(root, doc),
        encoding: CodecEncoding::Cbor,
        cbor_entries: entries,
        content_line: None,
        encode_may_fail: parse_encode_may_fail(root, doc)?,
        frequency: parse_frequency(root, doc)?,
        admission_sets: Vec::new(),
        build_limits: Vec::new(),
        grammar: None,
        unbuilt: Vec::new(),
    })
}

/// One `<data sce:key>` entry of a CBOR codec, judged against the entries
/// declared before it.
fn parse_cbor_entry(
    node: &roxmltree::Node,
    doc: &str,
    before: &[CborEntry],
) -> Result<CborEntry, Located<ForgeError>> {
    let refuse = |error: ValidationError| located(node, doc, error);
    let id = node
        .attribute("id")
        .ok_or_else(|| {
            refuse(ValidationError::MissingAttribute {
                element: "Codec entry".into(),
                attr: "id".into(),
            })
        })?
        .to_string();
    let element = format!("Codec entry '{id}'");
    if let Some(attr) = CODEC_POSITIONAL_ATTRS
        .iter()
        .find(|a| sce_attr(node, a).is_some())
    {
        return Err(refuse(ValidationError::AttributeRuleViolated {
            element,
            attr: format!("sce:{attr}"),
            value: sce_attr(node, attr).unwrap_or_default(),
            rule: "no position on an entry of a sce:encoding=\"cbor\" codec: it is placed by \
                   its sce:key"
                .into(),
        }));
    }
    let key_text = sce_attr(node, "key").ok_or_else(|| {
        refuse(ValidationError::MissingAttribute {
            element: element.clone(),
            attr: "sce:key".into(),
        })
    })?;
    let key = parse_int(&key_text).filter(|k| *k <= 23).ok_or_else(|| {
        refuse(ValidationError::AttributeRuleViolated {
            element: element.clone(),
            attr: "sce:key".into(),
            value: key_text.clone(),
            rule: "an integer from 0 to 23, a key whose CBOR head is one byte".into(),
        })
    })? as u8;
    if before.iter().any(|e| e.id == id) {
        return Err(refuse(ValidationError::DuplicateId {
            kind: ForgeKind::Codec,
            what: "entry id".into(),
            id,
        }));
    }
    if before.iter().any(|e| e.key == key) {
        return Err(refuse(ValidationError::DuplicateId {
            kind: ForgeKind::Codec,
            what: "sce:key".into(),
            id: key.to_string(),
        }));
    }

    let type_text = sce_attr(node, "type").ok_or_else(|| {
        refuse(ValidationError::MissingAttribute {
            element: element.clone(),
            attr: "sce:type".into(),
        })
    })?;
    let (sce_type, length) = read_cbor_entry_type(node, doc, &id, &element, &type_text)?;
    Ok(CborEntry {
        id,
        line: Some(row_of(node)),
        key,
        sce_type,
        length,
        capacity: None,
    })
}

/// The type of the CBOR codec entry `id`, declared by `element`, and its exact
/// length where `sce:length` states one (docs/adr/0101, section 1).
///
/// `text` is read by the one type grammar (docs/adr/0086, section 1, with
/// docs/adr/0092's `union:<alias>`): any type of the language at any depth,
/// every alias judged against the document's enum, event-schema and union
/// imports, every named bound at the number the build gives its name. A bare
/// type is an entry a decode of a map without its key refuses, and
/// `optional<T>` one that may be absent (docs/adr/0055, section 8).
///
/// Every bound is in the type. On a top-level text or byte string,
/// `sce:max-size` (with the `sce:limit` beside it) is the legacy spelling of
/// the bracket on its outermost type (docs/adr/0101, section 1.3), read as it
/// is on an event schema's field; on any other type it is refused. A
/// `sce:length` on a `bytes` or `optional<bytes>` entry that writes no bracket
/// is its exact length and its bound (`bytes[L]`, section 1.2): beside a
/// bracket it is refused as `validation/incompatible-attributes`, and on any
/// other type as no byte string. A text, byte string or list that states no
/// bound, at any depth, is refused naming it (`validation/attribute-rule-violated`).
fn read_cbor_entry_type(
    node: &roxmltree::Node,
    doc: &str,
    id: &str,
    element: &str,
    text: &str,
) -> Result<(ValueType, Option<u32>), Located<ForgeError>> {
    let refuse = |error: ValidationError| located(node, doc, error);
    let type_element = format!("entry '{id}'");
    let written = read_written_type(
        node,
        doc,
        &type_element,
        "sce:type",
        text,
        OptionalElems::OrRecord,
    )?;
    refuse_map_on_the_wire(node, doc, &type_element, "sce:type", text, &written)?;
    refuse_required_attribute(node, doc, element, text)?;
    let length = match sce_attr(node, "length") {
        None => None,
        Some(value) => Some(parse_int(&value).filter(|n| *n > 0).ok_or_else(|| {
            refuse(ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: "sce:length".into(),
                value,
                rule: "a positive integer".into(),
            })
        })?),
    };
    let legacy = match sce_attr(node, "max-size") {
        None => None,
        Some(value) => {
            if length.is_some() {
                return Err(refuse(ValidationError::AttributeRuleViolated {
                    element: element.to_string(),
                    attr: "sce:max-size".into(),
                    value,
                    rule: "sce:length or sce:max-size, not both: an exact length is its own bound"
                        .into(),
                }));
            }
            let rule = match written.outermost_bounded() {
                Some(WrittenType::Text { .. } | WrittenType::Bytes { .. }) => None,
                Some(_) => Some(
                    "no size attribute on a list: its bound is written in its type, as \
                     `list<T>[N]`",
                ),
                None => Some("a size bound on a string or bytes entry only"),
            };
            if let Some(rule) = rule {
                return Err(refuse(ValidationError::AttributeRuleViolated {
                    element: element.to_string(),
                    attr: "sce:max-size".into(),
                    value,
                    rule: rule.into(),
                }));
            }
            let (max, limit) = legacy_bound(node, doc, element, "sce:max-size", &value)?;
            Some(LegacyBound {
                max,
                attr: "sce:max-size".into(),
                limit,
            })
        }
    };
    // A legacy bound beside a text or byte string always has a place, so
    // nothing is handed back unplaced.
    let (mut written, _) =
        fold_legacy_bound(node, doc, element, ("sce:type", text), written, legacy)?;
    if let Some(length) = length {
        let present = written.optional_elem().unwrap_or(&written);
        match present {
            WrittenType::Bytes { max: None } => {}
            WrittenType::Bytes { max: Some(_) } => {
                return Err(refuse(ValidationError::IncompatibleAttributes {
                    element: element.to_string(),
                    detail: format!(
                        "sce:length and the bracket of `{present}` in sce:type=\"{text}\" each \
                         state the bound of one byte string: one bound, one spelling; keep \
                         sce:length and write `bytes`, or keep the bracket and remove \
                         sce:length"
                    ),
                }));
            }
            WrittenType::Scalar(_)
            | WrittenType::Text { .. }
            | WrittenType::Optional { .. }
            | WrittenType::Record { .. }
            | WrittenType::Union { .. }
            | WrittenType::List { .. }
            | WrittenType::Map { .. }
            | WrittenType::Set { .. }
            | WrittenType::Decimal(_)
            | WrittenType::Param { .. }
            | WrittenType::Inductive { .. } => {
                return Err(refuse(ValidationError::AttributeRuleViolated {
                    element: element.to_string(),
                    attr: "sce:length".into(),
                    value: length.to_string(),
                    rule: "an exact length on a bytes entry only".into(),
                }));
            }
        }
        written = written
            .with_outer_bound(Bound::of(length))
            .expect("a byte string that writes no bracket takes its exact length as its bound");
    }
    let sce_type = written.bounded().map_err(|refusal| {
        type_rule_refusal(node, doc, &type_element, "sce:type", text, &refusal)
    })?;
    Ok((sce_type, length))
}

/// The refusal of `sce:required` on an entry of a codec in format 2
/// (docs/adr/0055, section 8): the language has one way to say a value may be
/// absent, its type. The rule names the two spellings of what the attribute
/// meant, over the entry's own type: the bare type is required and `optional<T>`
/// is optional.
///
/// `type_text` is the entry's `sce:type` as written; an optional one is
/// unwrapped, so the two spellings are over its element.
fn refuse_required_attribute(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    type_text: &str,
) -> Result<(), Located<ForgeError>> {
    let Some(written) = sce_attr(node, "required") else {
        return Ok(());
    };
    let bare = AlgorithmValueType::optional_inner(type_text)
        .unwrap_or(type_text)
        .trim();
    Err(located(
        node,
        doc,
        ValidationError::AttributeRuleViolated {
            element: element.to_string(),
            attr: "sce:required".into(),
            value: written,
            rule: format!(
                "no sce:required in a codec of sce:codec-format=\"2\": the type says it. \
                 `{bare}` is an entry that must be present (what sce:required=\"true\" \
                 meant) and `optional<{bare}>` one that may be absent (what \
                 sce:required=\"false\", or none, meant)"
            ),
        },
    ))
}

/// An RFC 5545 name: `iana-token` and `x-name` are letters, digits and hyphens.
fn is_content_line_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A `sce:encoding="content-line"` codec: one RFC 5545 component whose
/// entries are the `<data sce:property>` elements of its `<datamodel>`
/// (SCE_FORGE.md §4.6.4, docs/adr/0010).
///
/// Refused rather than ignored, as on a CBOR codec: every position and the
/// CBOR key and exact length, because a component of content lines has no
/// place for any of them to shape.
fn parse_content_line_codec(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<CodecModel, Located<ForgeError>> {
    let doc = label.diagnostic_label;
    // The format first, for the reason a CBOR codec's is (docs/adr/0055,
    // section 8).
    crate::forge::codec_format::judge(root, doc)?;
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            doc,
            ValidationError::MissingElement {
                kind: ForgeKind::Codec,
                element: "datamodel".into(),
            },
        )
    })?;
    let component = sce_attr(root, "component").ok_or_else(|| {
        located(
            root,
            doc,
            ValidationError::MissingAttribute {
                element: "Codec (sce:encoding=\"content-line\")".into(),
                attr: "sce:component".into(),
            },
        )
    })?;
    if !is_content_line_name(&component) {
        return Err(located(
            root,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "Codec".into(),
                attr: "sce:component".into(),
                value: component,
                rule: "a content-line name: letters, digits and hyphens".into(),
            },
        ));
    }
    if let Some(attr) = ["default-endian"]
        .into_iter()
        .find(|a| sce_attr(root, a).is_some())
    {
        return Err(located(
            root,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "Codec".into(),
                attr: format!("sce:{attr}"),
                value: sce_attr(root, attr).unwrap_or_default(),
                rule: "no byte-order attribute on a sce:encoding=\"content-line\" codec: it \
                       writes text"
                    .into(),
            },
        ));
    }
    for child in datamodel.children().filter(|c| c.is_element()) {
        let name = child.tag_name().name();
        if name != "data" {
            return Err(located(
                &child,
                doc,
                ValidationError::UnexpectedChildElement {
                    parent: "Codec datamodel (sce:encoding=\"content-line\")".into(),
                    child: name.to_string(),
                    allowed: vec!["data".into()],
                },
            ));
        }
    }
    for element in ["variant", "flag-inputs", "test-vector"] {
        if let Some(child) = find_child(root, element) {
            return Err(located(
                &child,
                doc,
                ValidationError::UnexpectedChildElement {
                    parent: "Codec (sce:encoding=\"content-line\")".into(),
                    child: format!("sce:{element}"),
                    allowed: vec!["datamodel".into()],
                },
            ));
        }
    }

    let mut entries: Vec<ContentLineEntry> = Vec::new();
    for data in data_children(&datamodel) {
        // The input frame names no field; it is the text the codec decodes.
        if sce_attr(&data, "direction").as_deref() == Some("in") {
            judge_input_frame_type(&data, doc)?;
            continue;
        }
        entries.push(parse_content_line_entry(&data, doc, &entries)?);
    }
    if !entries.iter().any(|e| e.param.is_none()) {
        return Err(located(
            &datamodel,
            doc,
            ValidationError::MissingElement {
                kind: ForgeKind::Codec,
                element: "data sce:property".into(),
            },
        ));
    }

    Ok(CodecModel {
        name: label.identifier.to_string(),
        default_endian: Endian::Big,
        input_length: None,
        fields: Vec::new(),
        variant: None,
        flag_inputs: Vec::new(),
        test_vectors: Vec::new(),
        source_location: forge_source_location_of(root, doc),
        encoding: CodecEncoding::ContentLine,
        cbor_entries: Vec::new(),
        content_line: Some(ContentLineModel { component, entries }),
        encode_may_fail: parse_encode_may_fail(root, doc)?,
        frequency: parse_frequency(root, doc)?,
        admission_sets: Vec::new(),
        build_limits: Vec::new(),
        grammar: None,
        unbuilt: Vec::new(),
    })
}

/// One `<data sce:property>` entry of a content-line codec, judged against
/// the entries declared before it: a parameter follows the entry of the
/// property it belongs to.
fn parse_content_line_entry(
    node: &roxmltree::Node,
    doc: &str,
    before: &[ContentLineEntry],
) -> Result<ContentLineEntry, Located<ForgeError>> {
    let refuse = |error: ValidationError| located(node, doc, error);
    let id = node
        .attribute("id")
        .ok_or_else(|| {
            refuse(ValidationError::MissingAttribute {
                element: "Codec entry".into(),
                attr: "id".into(),
            })
        })?
        .to_string();
    let element = format!("Codec entry '{id}'");
    if let Some(attr) = CODEC_POSITIONAL_ATTRS
        .iter()
        .chain(["key", "length"].iter())
        .find(|a| sce_attr(node, a).is_some())
    {
        return Err(refuse(ValidationError::AttributeRuleViolated {
            element,
            attr: format!("sce:{attr}"),
            value: sce_attr(node, attr).unwrap_or_default(),
            rule: "no position, key or exact length on an entry of a \
                   sce:encoding=\"content-line\" codec: it is placed by its sce:property"
                .into(),
        }));
    }
    if before.iter().any(|e| e.id == id) {
        return Err(refuse(ValidationError::DuplicateId {
            kind: ForgeKind::Codec,
            what: "entry id".into(),
            id,
        }));
    }
    let property = sce_attr(node, "property").ok_or_else(|| {
        refuse(ValidationError::MissingAttribute {
            element: element.clone(),
            attr: "sce:property".into(),
        })
    })?;
    if !is_content_line_name(&property) {
        return Err(refuse(ValidationError::AttributeRuleViolated {
            element,
            attr: "sce:property".into(),
            value: property,
            rule: "a content-line name: letters, digits and hyphens".into(),
        }));
    }
    let param = sce_attr(node, "param");
    if let Some(name) = &param {
        if !is_content_line_name(name) {
            return Err(refuse(ValidationError::AttributeRuleViolated {
                element,
                attr: "sce:param".into(),
                value: name.clone(),
                rule: "a content-line name: letters, digits and hyphens".into(),
            }));
        }
    }

    let type_text = sce_attr(node, "type").ok_or_else(|| {
        refuse(ValidationError::MissingAttribute {
            element: element.clone(),
            attr: "sce:type".into(),
        })
    })?;
    // A bare type is an entry that must be present and `optional<T>` one that may
    // be absent (docs/adr/0055, section 8); `sce_type` is the type a present value
    // is, which every rule below is held to.
    let field_type = read_entry_type(node, doc, format!("entry '{id}'"), "sce:type", &type_text)?;
    let sce_type = field_type.present_type().clone();
    // An `enum:<alias>` entry is read by the grammar above, so an alias that names
    // no enum import is reported as that. It is written and read by the text its
    // variant declares (docs/adr/0015), as a property's value or as a parameter.
    let is_enum = matches!(sce_type, SceType::Enum(_));
    let admitted = is_enum
        || if param.is_some() {
            sce_type == SceType::String
        } else {
            sce_type.is_unsigned()
                || sce_type.is_signed()
                || matches!(sce_type, SceType::Bool | SceType::String)
        };
    if !admitted {
        return Err(refuse(ValidationError::AttributeRuleViolated {
            element,
            attr: "sce:type".into(),
            value: value_as_written(node, "sce:type", &type_text),
            rule: if param.is_some() {
                "string or enum:<alias>, or optional<T> of one — what a parameter of a \
                 content line holds"
            } else {
                "string, an integer, bool or enum:<alias>, or optional<T> of one — the \
                 kinds a sce:encoding=\"content-line\" codec writes"
            }
            .into(),
        }));
    }
    refuse_required_attribute(node, doc, &element, &type_text)?;

    let text = match sce_attr(node, "value").as_deref() {
        None => false,
        Some("text") => true,
        Some(other) => {
            return Err(refuse(ValidationError::InvalidAttribute {
                element,
                attr: "sce:value".into(),
                value: other.to_string(),
                allowed: vec!["text".into()],
            }))
        }
    };
    if text && (param.is_some() || sce_type != SceType::String) {
        return Err(refuse(ValidationError::AttributeRuleViolated {
            element,
            attr: "sce:value".into(),
            value: "text".into(),
            rule: "a TEXT value (backslash escapes) on a string property entry only".into(),
        }));
    }
    // Each bound may name the limit a deployment moves it by, in its own
    // attribute (`sce:max-size="summary_max=512"`, docs/adr/0077, section 8),
    // so an entry that writes three bounds names each one apart.
    let positive = |attr: &str| -> Result<(Option<u32>, Option<String>), Located<ForgeError>> {
        let Some(text) = sce_attr(node, attr) else {
            return Ok((None, None));
        };
        if let Some(named) = named_bound(
            node,
            doc,
            &element,
            &format!("sce:{attr}"),
            Some(text.as_str()),
        )? {
            return Ok(held_bound(named));
        }
        parse_int(&text)
            .filter(|n| *n > 0)
            .map(|n| (Some(n), None))
            .ok_or_else(|| {
                refuse(ValidationError::AttributeRuleViolated {
                    element: element.clone(),
                    attr: format!("sce:{attr}"),
                    value: text,
                    rule: "a positive integer".into(),
                })
            })
    };
    let (max_size, max_size_limit) = positive("max-size")?;
    let (max_count, max_count_limit) = positive("max-count")?;
    let (max_values, max_values_limit) = positive("max-values")?;
    // `sce:separator` makes the value of one line a list (docs/adr/0014), and
    // `sce:max-values` bounds it where the protocol does (docs/adr/0077 §7): a
    // bound with no separator has nothing to bound.
    let separator = match sce_attr(node, "separator").as_deref() {
        None => None,
        Some(one @ ("," | ";")) => Some(one.to_string()),
        Some(other) => {
            return Err(refuse(ValidationError::InvalidAttribute {
                element,
                attr: "sce:separator".into(),
                value: other.to_string(),
                allowed: vec![",".into(), ";".into()],
            }))
        }
    };
    if separator.is_some() && (param.is_some() || sce_type != SceType::String) {
        return Err(refuse(ValidationError::AttributeRuleViolated {
            element,
            attr: "sce:separator".into(),
            value: separator.clone().unwrap_or_default(),
            rule: "a list of values on a string property entry only: a parameter holds one \
                   value, an integer or bool is not a list, and a list of enums on one \
                   line is a later addition (docs/adr/0015)"
                .into(),
        }));
    }
    match (&separator, max_values) {
        (None, Some(count)) => {
            return Err(refuse(ValidationError::AttributeRuleViolated {
                element,
                attr: "sce:max-values".into(),
                value: count.to_string(),
                rule: "a bound on the values of a line, which needs the sce:separator that \
                       cuts the line into them"
                    .into(),
            }))
        }
        (Some(_), Some(count)) if count < 2 => {
            return Err(refuse(ValidationError::AttributeRuleViolated {
                element,
                attr: "sce:max-values".into(),
                value: count.to_string(),
                rule: "at least 2: a line of one value is not a list".into(),
            }))
        }
        _ => {}
    }
    if max_size.is_some() && sce_type != SceType::String {
        return Err(refuse(ValidationError::AttributeRuleViolated {
            element,
            attr: "sce:max-size".into(),
            value: max_size.unwrap_or_default().to_string(),
            rule: "a size bound on a string entry only: an enum entry is bounded by the \
                   texts of its variants"
                .into(),
        }));
    }
    // A text with no `sce:max-size` is one the protocol bounds by nothing
    // (docs/adr/0077 §7): a backend whose text grows holds it, and one that holds
    // texts in arrays of their bound refuses the codec by name.
    // `sce:repeated="true"` says the property may occur on several lines, and
    // `sce:max-count` bounds how many where the protocol bounds it: the mark of
    // a list and its bound are two things, as `sce:separator` and
    // `sce:max-values` are (docs/adr/0077 §7).
    let repeated = match sce_attr(node, "repeated").as_deref() {
        None | Some("false") => false,
        Some("true") => true,
        Some(other) => {
            return Err(refuse(ValidationError::InvalidAttribute {
                element,
                attr: "sce:repeated".into(),
                value: other.to_string(),
                allowed: vec!["true".into(), "false".into()],
            }))
        }
    };
    if repeated && (param.is_some() || !(sce_type == SceType::String || is_enum)) {
        return Err(refuse(ValidationError::AttributeRuleViolated {
            element,
            attr: "sce:repeated".into(),
            value: "true".into(),
            rule: "on a string or enum property entry only: a parameter holds one value, and \
                   a repeated integer or bool property is a later addition"
                .into(),
        }));
    }
    match (repeated, max_count) {
        (false, Some(count)) => {
            return Err(refuse(ValidationError::AttributeRuleViolated {
                element,
                attr: "sce:max-count".into(),
                value: count.to_string(),
                rule: "a bound on the lines of a repeated property, which needs \
                       sce:repeated=\"true\" to say the property repeats"
                    .into(),
            }));
        }
        (true, Some(count)) if count < 2 => {
            return Err(refuse(ValidationError::AttributeRuleViolated {
                element,
                attr: "sce:max-count".into(),
                value: count.to_string(),
                rule: "at least 2: a property of one line is not repeated".into(),
            }));
        }
        _ => {}
    }

    // The property's value entry is one entry; a parameter names one declared
    // before it; neither repeats. A repeated property takes parameters: each of
    // its lines is then a record that holds them (docs/adr/0014).
    let owner = before
        .iter()
        .find(|e| e.param.is_none() && e.property.eq_ignore_ascii_case(&property));
    match (&param, owner) {
        (None, Some(_)) => {
            return Err(refuse(ValidationError::DuplicateId {
                kind: ForgeKind::Codec,
                what: "sce:property".into(),
                id: property,
            }));
        }
        (Some(name), None) => {
            return Err(refuse(ValidationError::AttributeRuleViolated {
                element,
                attr: "sce:param".into(),
                value: name.clone(),
                rule: format!(
                    "a parameter follows the entry of its property: no entry of `{property}` is \
                     declared before it"
                ),
            }));
        }
        (Some(name), Some(owner)) => {
            // A required parameter of a repeated property is required of each line
            // that exists, whether or not the property is (docs/adr/0014), so it needs
            // no required property to be missing from.
            if field_type.optional_elem().is_none() && !owner.is_required() && !owner.repeated {
                return Err(refuse(ValidationError::AttributeRuleViolated {
                    element,
                    attr: "sce:type".into(),
                    value: value_as_written(node, "sce:type", &type_text),
                    rule: format!(
                        "a required parameter needs a required property: `{property}` is \
                         optional, so a component without it has no parameter to be missing; \
                         write the parameter as an optional<T> too"
                    ),
                }));
            }
            if before.iter().any(|e| {
                e.property.eq_ignore_ascii_case(&property)
                    && e.param
                        .as_deref()
                        .is_some_and(|p| p.eq_ignore_ascii_case(name))
            }) {
                return Err(refuse(ValidationError::DuplicateId {
                    kind: ForgeKind::Codec,
                    what: "sce:param".into(),
                    id: format!("{property};{name}"),
                }));
            }
        }
        (None, None) => {}
    }

    Ok(ContentLineEntry {
        capacity: Default::default(),
        id,
        line: Some(row_of(node)),
        property,
        param,
        sce_type: field_type,
        text,
        max_size,
        max_size_limit,
        repeated,
        max_count,
        max_count_limit,
        separator,
        max_values,
        max_values_limit,
    })
}

/// A codec's input frame — its `<data sce:direction="in">` — is the bytes
/// the codec decodes, whichever encoding it has, so the one `sce:type` it
/// may declare is `bytes`. Read rather than skipped: until 2026-09-28 both
/// codec readers passed over the frame without looking, so `sce:type`
/// there was never checked, and a frame declared `uint32` built as though
/// it were bytes.
fn judge_input_frame_type(data: &roxmltree::Node, doc: &str) -> Result<(), Located<ForgeError>> {
    match sce_attr(data, "type") {
        None => Ok(()),
        Some(ty) if ty.trim() == "bytes" => Ok(()),
        Some(ty) => Err(located(
            data,
            doc,
            ValidationError::InvalidAttribute {
                element: "Codec input".into(),
                attr: "sce:type".into(),
                value: ty,
                allowed: vec!["bytes".into()],
            },
        )),
    }
}

/// A `sce:encoding="grammar"` codec: a text read into a value of its `sce:type`,
/// and printed back, by the grammar its `<sce:token>` and `<sce:rule>` children
/// declare (docs/adr/0163, D1 to D3). It has no frame, so a `<datamodel>` and
/// every positional attribute are refused, as on a CBOR codec; a positional
/// element is an SCE child nothing takes, which the read ledger refuses. The
/// checks of D2 and D3 need the types its imports name, so they are the build's
/// (`forge::grammar::plan`), not the parse's: this reads the grammar's shape.
fn parse_grammar_codec(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<CodecModel, Located<ForgeError>> {
    const CODEC: &str = "Codec (sce:encoding=\"grammar\")";
    let doc = label.diagnostic_label;
    if let Some(datamodel) = find_child(root, "datamodel") {
        return Err(located(
            &datamodel,
            doc,
            ValidationError::UnexpectedChildElement {
                parent: CODEC.into(),
                child: "datamodel".into(),
                allowed: vec!["sce:token".into(), "sce:rule".into()],
            },
        ));
    }
    if let Some(attr) = ["default-endian"]
        .into_iter()
        .find(|a| sce_attr(root, a).is_some())
    {
        return Err(located(
            root,
            doc,
            ValidationError::AttributeRuleViolated {
                element: "Codec".into(),
                attr: format!("sce:{attr}"),
                value: sce_attr(root, attr).unwrap_or_default(),
                rule: "no byte-order attribute on a sce:encoding=\"grammar\" codec: it reads \
                       and writes text"
                    .into(),
            },
        ));
    }
    let type_text = sce_attr(root, "type").ok_or_else(|| {
        located(
            root,
            doc,
            ValidationError::MissingAttribute {
                element: CODEC.into(),
                attr: "sce:type".into(),
            },
        )
    })?;
    let sce_type = read_grammar_type(root, doc, CODEC, "sce:type", &type_text)?;
    let tokens = sce_children(root, "token")
        .map(|node| parse_grammar_token(&node, doc))
        .collect::<Result<Vec<_>, _>>()?;
    let rules = sce_children(root, "rule")
        .map(|node| -> Result<GrammarRule, Located<ForgeError>> {
            Ok(GrammarRule {
                name: required_text(&node, "sce:rule", "name", doc)?,
                line: Some(node_row(&node)),
                sce_type: {
                    let text = required_text(&node, "sce:rule", "type", doc)?;
                    read_grammar_type(&node, doc, "sce:rule", "type", &text)?
                },
                body: parse_grammar_parts(&node, doc)?,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CodecModel {
        name: label.identifier.to_string(),
        default_endian: Endian::Big,
        input_length: None,
        fields: Vec::new(),
        variant: None,
        flag_inputs: Vec::new(),
        test_vectors: Vec::new(),
        source_location: forge_source_location_of(root, doc),
        encoding: CodecEncoding::Grammar,
        cbor_entries: Vec::new(),
        content_line: None,
        encode_may_fail: parse_encode_may_fail(root, doc)?,
        frequency: parse_frequency(root, doc)?,
        admission_sets: Vec::new(),
        build_limits: Vec::new(),
        grammar: Some(GrammarModel {
            sce_type,
            tokens,
            rules,
        }),
        unbuilt: Vec::new(),
    })
}

/// The 1-based row `node` starts on, as a grammar's elements carry it.
fn node_row(node: &roxmltree::Node) -> u32 {
    node.document().text_pos_at(node.range().start).row
}

/// The type a grammar codec or one of its rules names: a value of the language,
/// a record, a union or an enum of its imports among them.
fn read_grammar_type(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    attr: &str,
    text: &str,
) -> Result<ValueType, Located<ForgeError>> {
    read_written_type(node, doc, element, attr, text, OptionalElems::OrRecord)?
        .bounded()
        .map_err(|refusal| type_rule_refusal(node, doc, element, attr, text, &refusal))
}

/// The names of `over` on a token or a literal: the tokens it wins over.
fn grammar_over(node: &roxmltree::Node) -> Vec<String> {
    node.attribute("over")
        .map(|names| names.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default()
}

/// `<sce:token name regexp value [case] [over]>` (docs/adr/0163, D2 and D3).
fn parse_grammar_token(
    node: &roxmltree::Node,
    doc: &str,
) -> Result<GrammarToken, Located<ForgeError>> {
    const ELEMENT: &str = "sce:token";
    let name = required_text(node, ELEMENT, "name", doc)?;
    let regexp = node
        .attribute("regexp")
        .ok_or_else(|| {
            located(
                node,
                doc,
                ValidationError::MissingAttribute {
                    element: ELEMENT.into(),
                    attr: "regexp".into(),
                },
            )
        })?
        .to_string();
    let value = match required_text(node, ELEMENT, "value", doc)?.as_str() {
        "text" => GrammarTokenValue::Text,
        "decimal" => GrammarTokenValue::Decimal,
        "hex" => GrammarTokenValue::Hex,
        other => {
            return Err(located(
                node,
                doc,
                ValidationError::InvalidAttribute {
                    element: ELEMENT.into(),
                    attr: "value".into(),
                    value: other.to_string(),
                    allowed: vec!["text".into(), "decimal".into(), "hex".into()],
                },
            ))
        }
    };
    let lower = match node.attribute("case") {
        None => false,
        Some("ascii-lower") => true,
        Some(other) => {
            return Err(located(
                node,
                doc,
                ValidationError::InvalidAttribute {
                    element: ELEMENT.into(),
                    attr: "case".into(),
                    value: other.to_string(),
                    allowed: vec!["ascii-lower".into()],
                },
            ))
        }
    };
    Ok(GrammarToken {
        name,
        line: Some(node_row(node)),
        regexp,
        value,
        lower,
        over: grammar_over(node),
    })
}

/// A fixed text of a grammar: `<sce:literal>`, or an option's or a list's
/// `<sce:prefix>` or `<sce:separator>`, its text the element's content as
/// written, `case="ascii-insensitive"` matching it in either case of its ASCII
/// letters.
fn parse_grammar_literal(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
) -> Result<GrammarLiteral, Located<ForgeError>> {
    let insensitive = match node.attribute("case") {
        None => false,
        Some("ascii-insensitive") => true,
        Some(other) => {
            return Err(located(
                node,
                doc,
                ValidationError::InvalidAttribute {
                    element: element.into(),
                    attr: "case".into(),
                    value: other.to_string(),
                    allowed: vec!["ascii-insensitive".into()],
                },
            ))
        }
    };
    // An empty text is the grammar's to refuse (`grammar/empty-token`), with
    // every other check of its terminals.
    let text: String = node
        .children()
        .filter(|child| child.is_text())
        .filter_map(|child| child.text())
        .collect();
    Ok(GrammarLiteral {
        text,
        insensitive,
        over: grammar_over(node),
        line: Some(node_row(node)),
    })
}

/// `token="t"` or `rule="r"` on `node`, exactly one: what reads the value of a
/// part.
fn parse_grammar_read(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
) -> Result<GrammarRead, Located<ForgeError>> {
    match (node.attribute("token"), node.attribute("rule")) {
        (Some(token), None) => Ok(GrammarRead::Token(token.trim().to_string())),
        (None, Some(rule)) => Ok(GrammarRead::Rule(rule.trim().to_string())),
        (None, None) => Err(located(
            node,
            doc,
            ValidationError::MissingAttribute {
                element: element.into(),
                attr: "token or rule".into(),
            },
        )),
        (Some(token), Some(_)) => Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.into(),
                attr: "token".into(),
                value: token.to_string(),
                rule: "a part is read by a token or by a rule, not both".into(),
            },
        )),
    }
}

/// The one child `<sce:{local}>` of `node`, or `None`; a second is refused.
fn one_grammar_child<'a, 'input>(
    node: &roxmltree::Node<'a, 'input>,
    local: &'static str,
    doc: &str,
    parent: &str,
) -> Result<Option<roxmltree::Node<'a, 'input>>, Located<ForgeError>> {
    let mut found = sce_children(node, local);
    let first = found.next();
    if let Some(second) = found.next() {
        return Err(located(
            &second,
            doc,
            ValidationError::UnexpectedChildElement {
                parent: parent.into(),
                child: format!("a second sce:{local}"),
                allowed: vec![format!("one sce:{local}")],
            },
        ));
    }
    Ok(first)
}

/// The parts of a rule or a case, in document order (docs/adr/0163, D3).
fn parse_grammar_parts(
    node: &roxmltree::Node,
    doc: &str,
) -> Result<Vec<GrammarPart>, Located<ForgeError>> {
    sce_children_among(node, &["literal", "field", "option", "list", "cases"])
        .map(|part| -> Result<GrammarPart, Located<ForgeError>> {
            let local = part.tag_name().name();
            Ok(match local {
                "literal" => GrammarPart::Literal {
                    literal: parse_grammar_literal(&part, doc, "sce:literal")?,
                },
                "field" => GrammarPart::Field {
                    name: required_text(&part, "sce:field", "name", doc)?,
                    read: parse_grammar_read(&part, doc, "sce:field")?,
                },
                "option" => {
                    let value =
                        one_grammar_child(&part, "value", doc, "sce:option")?.ok_or_else(|| {
                            located(
                                &part,
                                doc,
                                ValidationError::MissingElement {
                                    kind: ForgeKind::Codec,
                                    element: "sce:value".into(),
                                },
                            )
                        })?;
                    GrammarPart::Optional {
                        field: required_text(&part, "sce:option", "field", doc)?,
                        prefix: one_grammar_child(&part, "prefix", doc, "sce:option")?
                            .map(|prefix| parse_grammar_literal(&prefix, doc, "sce:prefix"))
                            .transpose()?,
                        value: parse_grammar_read(&value, doc, "sce:value")?,
                    }
                }
                "list" => {
                    let element = one_grammar_child(&part, "element", doc, "sce:list")?
                        .ok_or_else(|| {
                            located(
                                &part,
                                doc,
                                ValidationError::MissingElement {
                                    kind: ForgeKind::Codec,
                                    element: "sce:element".into(),
                                },
                            )
                        })?;
                    GrammarPart::List {
                        field: required_text(&part, "sce:list", "field", doc)?,
                        prefix: one_grammar_child(&part, "prefix", doc, "sce:list")?
                            .map(|prefix| parse_grammar_literal(&prefix, doc, "sce:prefix"))
                            .transpose()?,
                        separator: one_grammar_child(&part, "separator", doc, "sce:list")?
                            .map(|separator| {
                                parse_grammar_literal(&separator, doc, "sce:separator")
                            })
                            .transpose()?,
                        element: parse_grammar_read(&element, doc, "sce:element")?,
                    }
                }
                _ => GrammarPart::Cases {
                    cases: sce_children(&part, "case")
                        .map(|case| -> Result<GrammarCase, Located<ForgeError>> {
                            Ok(GrammarCase {
                                name: required_text(&case, "sce:case", "name", doc)?,
                                line: Some(node_row(&case)),
                                body: parse_grammar_parts(&case, doc)?,
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()?,
                },
            })
        })
        .collect()
}

/// `sce:encode-may-fail` on a codec's root (SCE_FORGE.md §4.6, docs/adr/0065
/// §1): whether the codec states that its encode can refuse a value. The
/// schema types it `xs:boolean`, whose two spellings of each value are all
/// admitted; anything else is refused rather than read as `false`, so a build
/// without the schema cannot drop the statement.
fn parse_encode_may_fail(root: &roxmltree::Node, doc: &str) -> Result<bool, Located<ForgeError>> {
    match sce_attr(root, "encode-may-fail").as_deref().map(str::trim) {
        None | Some("false" | "0") => Ok(false),
        Some("true" | "1") => Ok(true),
        Some(other) => Err(located(
            root,
            doc,
            ValidationError::InvalidAttribute {
                element: "Codec".into(),
                attr: "sce:encode-may-fail".into(),
                value: other.to_string(),
                allowed: vec!["true".into(), "false".into()],
            },
        )),
    }
}

/// `sce:frequency` on a codec's root (docs/adr/0137, amendment of 2026-12-13):
/// how often a frame of the codec is exchanged. Absent, the codec is exchanged
/// with each message; anything but the two values the schema enumerates is
/// refused rather than read as the default, so a build without the schema
/// cannot drop the statement.
fn parse_frequency(
    root: &roxmltree::Node,
    doc: &str,
) -> Result<CodecFrequency, Located<ForgeError>> {
    match sce_attr(root, "frequency").as_deref().map(str::trim) {
        None | Some("per-message") => Ok(CodecFrequency::PerMessage),
        Some("per-link") => Ok(CodecFrequency::PerLink),
        Some(other) => Err(located(
            root,
            doc,
            ValidationError::InvalidAttribute {
                element: "Codec".into(),
                attr: "sce:frequency".into(),
                value: other.to_string(),
                allowed: vec!["per-message".into(), "per-link".into()],
            },
        )),
    }
}

fn parse_codec(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<CodecModel, Located<ForgeError>> {
    match sce_attr(root, "encoding").as_deref() {
        None | Some("positional") => {}
        Some("cbor") => return parse_cbor_codec(root, label),
        Some("content-line") => return parse_content_line_codec(root, label),
        Some("grammar") => return parse_grammar_codec(root, label),
        Some(other) => {
            return Err(located(
                root,
                label.diagnostic_label,
                ValidationError::InvalidAttribute {
                    element: "Codec".into(),
                    attr: "sce:encoding".into(),
                    value: other.to_string(),
                    allowed: vec![
                        "positional".into(),
                        "cbor".into(),
                        "content-line".into(),
                        "grammar".into(),
                    ],
                },
            ))
        }
    }
    let default_endian = sce_attr(root, "default-endian")
        .and_then(|s| Endian::from_attr(&s))
        .unwrap_or(Endian::Big);

    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Codec,
                element: "datamodel".into(),
            },
        )
    })?;

    let mut fields = Vec::new();
    let mut input_length: Option<u32> = None;

    // <sce:field> elements (used in both standalone and inline codec) and
    // <sce:flags> containers (RFC §synth-5-B flags primitive — same wire shape as a
    // plain unsigned-int field plus named-bit accessors emitted by codegen) sit
    // among the <data> elements. <sce:repeat> containers (RFC §synth-5-B B2) sit
    // alongside; their bit_size = Repeat carries the count_ref + body alias for the
    // streaming codec to iterate the imported codec's encode/decode.
    //
    // A field's place in this list is its place on the wire, so they are read in
    // document order, whichever element each one is.
    let codec_fields: &'static [&'static str] = &["field", "flags", "repeat", "tlv-chain", "embed"];
    let mut children: Vec<_> = data_children(&datamodel)
        .chain(sce_children_among(&datamodel, codec_fields))
        .collect();
    children.sort_by_key(|child| child.range().start);
    for child in children {
        let element = child.tag_name().name();
        if element == "data" {
            let data = child;
            let dir = sce_attr(&data, "direction");

            if dir.as_deref() == Some("in") {
                judge_input_frame_type(&data, label.diagnostic_label)?;
                if let Some(len_str) = sce_attr(&data, "length") {
                    input_length = Some(parse_int(&len_str).ok_or_else(|| {
                        located(
                            &data,
                            label.diagnostic_label,
                            ValidationError::NumericParse {
                                element: "Codec input".into(),
                                attr: "sce:length".into(),
                                value: len_str,
                                detail: "expected integer".into(),
                            },
                        )
                    })?);
                }
                continue;
            }

            // Output fields with byte layout (on <data> elements).
            if sce_attr(&data, "byte").is_some() {
                fields.push(parse_codec_field_from_node(&data, label.diagnostic_label)?);
            }
            continue;
        }
        match element {
            "field" => {
                fields.push(parse_codec_field_from_node(&child, label.diagnostic_label)?);
            }
            "flags" => {
                fields.push(parse_codec_flags_from_node(&child, label.diagnostic_label)?);
            }
            "repeat" => {
                fields.push(parse_codec_repeat_from_node(
                    &child,
                    label.diagnostic_label,
                )?);
            }
            "tlv-chain" => {
                fields.push(parse_codec_tlv_chain_from_node(&child, label)?);
            }
            "embed" => {
                fields.push(parse_codec_embed_from_node(&child, label.diagnostic_label)?);
            }
            other => unreachable!("sce_children_among yields only {codec_fields:?}, not {other}"),
        }
    }

    // RFC §synth-5-B: zero-field codecs are accepted (empty-body messages
    // like Zenoh's KeepAlive sit at the wire-protocol level as a
    // declared-but-empty body keyed by the surrounding header byte).
    // Downstream validators walk the field list and tolerate
    // emptiness. A codec with `<sce:variant>` cannot be empty
    // because the variant's `tag` must resolve to a field; that
    // diagnostic surfaces from `parse_codec_variant` instead, with
    // a precise repair hint.

    // RFC flag inversion — codec-level `<sce:flag-inputs>` block
    // declaring named flag-shaped inputs the codec receives from its
    // caller (Zenoh upstream pattern: `_z_init_decode(.., uint8_t s,
    // uint8_t a)` typed per-input). Cross-codec layout match against
    // the actual parent codec's import-site `<sce:flag-bind>` is
    // deferred to the codegen-time validator per
    // `codec/flag-input-unbound`.
    let flag_inputs = parse_flag_inputs(root, label.diagnostic_label)?;

    // RFC §synth-5-B present-if validation (field + flag-input forms) —
    // every gated field's predicate must reference either a flags-
    // bearing carrier declared earlier (Local scope) or a declared
    // `<sce:flag-input>` on the codec itself (Input scope). Forward
    // references and unknown Local carriers split into distinct
    // diagnostics (`codec/present-if-refs-later-field` for the
    // ordering case so the author gets a precise repair hint;
    // `validation/invalid-attribute` with the declared names as
    // candidates for a missing input or flag, and
    // `validation/attribute-rule-violated` for a carrier of the wrong
    // shape, since no candidate repairs that).
    validate_codec_present_if_predicates(&fields, &flag_inputs, label, &datamodel)?;

    // RFC §synth-5-B B2 repeat validation — every <sce:repeat count="X"/>
    // must reference a sibling integer field declared earlier (so the
    // streaming decoder has already decoded N before reading N
    // elements). Forward / unknown count target → typed
    // `codec/repeat-count-refs-later-field`; non-integer count target
    // reuses the generic `validation/attribute-rule-violated`.
    validate_codec_repeat_count_refs(&fields, label, &datamodel)?;

    // RFC §synth-5-B — co-gating constraint for
    // repeat-with-present-if. When a `<sce:repeat count="X"
    // sce:present-if="P"/>` field is gated, the count source field
    // `X` MUST carry the IDENTICAL `sce:present-if="P"` predicate
    // (same scope, same field_id, same flag_name, same negate). The
    // semantic invariant: when the gate fires off, the count byte(s)
    // are absent from the wire too — co-gating is the only authoring
    // shape where the streaming decoder can safely read the count
    // before emitting the repeat block. Folded into
    // `validation/attribute-rule-violated` so the repair (align both
    // attribute texts) reads off the diagnostic.
    validate_codec_repeat_present_if_co_gating(&fields, label, &datamodel)?;

    // RFC §synth-5-B B3 DMA alignment validation — `sce:dma-burst-align="N"`
    // requires (a) the field's authored `sce:byte` be divisible by N,
    // and (b) every preceding field is Fixed bit-size (so post-padding
    // layout is statically computable). Both gates fold into
    // `codec/dma-alignment-unsatisfiable` so the author sees one
    // diagnostic naming the offending field.
    validate_codec_dma_alignment(&fields, label, &datamodel)?;

    // RFC §synth-5-B — `sce:length-field="<carrier>.<flag>"`
    // dotted-path form (length value sourced from a multi-bit flag
    // subfield inside a flags-bearing carrier, mirroring the present-if
    // present-if dotted-path grammar). Validation: carrier must be
    // declared earlier in the same codec, must be flags-bearing, must
    // contain a flag of that name, AND the flag must be multi-bit
    // (width > 1) since a single-bit flag would only ever carry
    // value 0 or 1 — that's the present-if grammar's purpose.
    // Plain (non-dotted) length-field is left untouched here (existing
    // codegen-time lookup).
    validate_codec_length_field_refs(&fields, label, &datamodel)?;

    // The co-gating constraint of a repeat's count, for a length-ref
    // field's length: a gated length source must gate the field
    // it measures with the IDENTICAL predicate, so the decode reads the
    // length as the value its absent-or-present local holds exactly where it
    // reads the field.
    validate_codec_length_present_if_co_gating(&fields, label, &datamodel)?;

    // A `tail` field consumes the rest of the frame by definition, so no
    // field may follow it. Reject the contradictory layout at parse time
    // rather than emitting a codec that silently fails to decode.
    validate_codec_tail_is_last(&fields, label, &datamodel)?;
    validate_codec_chain_keeps(&fields, label, &datamodel)?;
    validate_codec_bytes_is_variable(&fields, label, &datamodel)?;
    validate_codec_bit_layout(&fields, default_endian, label, &datamodel)?;

    // RFC §synth-5-B bounded embed — `<sce:embed sce:length-from="<id>"/>` must
    // reference a sibling field declared earlier in the same codec
    // whose decoded value is an integer (so the inner cursor scope
    // can be sized before invoking the embedded codec). Forward /
    // unknown / non-integer references fold into
    // `validation/attribute-rule-violated`.
    validate_codec_embed_length_from(&fields, label, &datamodel)?;

    // RFC §synth-5-B variant primitive (item B1): optional <sce:variant> suffix
    // under <datamodel>. Resolves the tag field reference against the
    // codec's own field list; arm body aliases (resolved against
    // <sce:import> aliases) are validated downstream by the codegen
    // step which has the import set.
    let variant = parse_codec_variant(&datamodel, &fields, label)?;

    // docs/adr/0201: the fields that name a build feature are the one arm
    // a gate holds set, beside an arm every build keeps.
    validate_codec_group_feature(&fields, variant.as_ref(), label, &datamodel)?;

    // RFC §synth-5-B inline test vectors. Parsed against the field list
    // so each `<sce:decoded field="..." value|hex|string="..."/>` row
    // resolves to a typed value matching the field's `SceType`. Trunk
    // accepts plain (non-variant, non-TLV-chain, non-flag-input)
    // codecs only — the per-language sidecar emitter rejects the
    // out-of-trunk shapes through `render_codec_test_vector_sidecar`'s
    // gate so the parser surface stays uniform across closures.
    let test_vectors = parse_codec_test_vectors(root, &fields, label)?;

    // docs/adr/0222: the limits the build that compiles the tree fixes, each
    // the bound of the byte strings and texts that name it.
    let build_limits = parse_build_limits(root, label.diagnostic_label, &fields)?;

    let mut model = CodecModel {
        name: label.identifier.to_string(),
        default_endian,
        input_length,
        fields,
        variant,
        flag_inputs,
        test_vectors,
        source_location: forge_source_location_of(root, label.diagnostic_label),
        encoding: CodecEncoding::Positional,
        cbor_entries: Vec::new(),
        content_line: None,
        encode_may_fail: parse_encode_may_fail(root, label.diagnostic_label)?,
        frequency: parse_frequency(root, label.diagnostic_label)?,
        grammar: None,
        admission_sets: parse_admission_sets(root, label.diagnostic_label)?,
        build_limits,
        unbuilt: Vec::new(),
    };
    model.mark_bounds_at_build();
    Ok(model)
}
/// RFC flag inversion — parse the optional codec-level
/// `<sce:flag-inputs>` block containing `<sce:flag-input name="X"
/// width="N"/>` children. Returns an empty `Vec` when the element is
/// absent (the common case for codecs that need no caller-supplied
/// flags). Per Q-1=(b), this replaces `<sce:requires-parent-flags>`
/// for the inverted ownership shape; both coexist while fixtures
/// migrate, and the legacy form is deleted once the last fixture
/// moves off it.
///
/// Validation: each `<sce:flag-input>` must carry a non-empty
/// `name`; names are unique within the block; `width` (v1 lock-in)
/// must equal 1 (multi-bit input widening defers to a reachable
/// consumer per Q-6). An empty `<sce:flag-inputs>` element is
/// rejected — same rationale as the RPF empty-block check (no
/// purpose).
fn parse_flag_inputs(
    codec_root: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<crate::forge::model::FlagInput>, Located<ForgeError>> {
    use crate::forge::model::FlagInput;
    let block = match find_sce_child(codec_root, "flag-inputs") {
        Some(b) => b,
        None => return Ok(Vec::new()),
    };
    // Every SCE child is judged below: a `<sce:flag-input>` or a refusal.
    read_ledger::closed(&block);
    let mut inputs: Vec<FlagInput> = Vec::new();
    for child in block.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        if child.tag_name().name() != "flag-input" {
            return Err(unexpected_child(
                &child,
                doc_name,
                "<sce:flag-inputs>".into(),
                &["flag-input"],
            ));
        }
        let name = child
            .attribute("name")
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if name.is_empty() {
            return Err(located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:flag-input>".into(),
                    attr: "name".into(),
                    value: String::new(),
                    rule: "non-empty logical input name (referenced by \
                               <sce:flag-bind input=\"<name>\"/> at parent's \
                               import site and by sce:present-if=\"<name>\" \
                               in this codec's body)"
                        .into(),
                },
            ));
        }
        let width_str = child
            .attribute("width")
            .map_or_else(|| "1".to_string(), |s| s.trim().to_string());
        let width: u32 = parse_int(&width_str).ok_or_else(|| {
            located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag-input name=\"{}\">", name),
                    attr: "width".into(),
                    value: width_str.clone(),
                    rule: "positive integer bit-width (v1 lock-in: width=1; \
                               wider inputs defer to a reachable consumer)"
                        .into(),
                },
            )
        })?;
        if width != 1 {
            return Err(located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag-input name=\"{}\">", name),
                    attr: "width".into(),
                    value: width_str,
                    rule: "v1 fixes flag-input width at 1 (single-bit). \
                               Multi-bit dispatch inputs defer to a reachable \
                               consumer"
                        .into(),
                },
            ));
        }
        if inputs.iter().any(|f| f.name == name) {
            return Err(located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:flag-inputs>".into(),
                    attr: "name".into(),
                    value: name.clone(),
                    rule: "unique flag-input name within the <sce:flag-inputs> \
                               block"
                        .into(),
                },
            ));
        }
        inputs.push(FlagInput { name, width });
    }
    if inputs.is_empty() {
        return Err(located(
            &block,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: "<sce:flag-inputs>".into(),
                attr: "child elements".into(),
                value: String::new(),
                rule: "at least one <sce:flag-input name=\"X\" width=\"N\"/> \
                           child (an empty flag-inputs block has no purpose)"
                    .into(),
            },
        ));
    }
    Ok(inputs)
}

/// RFC flag inversion — parse `<sce:flag-bind input="X" source="Y.Z"/>`
/// children inside an `<sce:import>` element. Returns the resolved
/// bindings list (empty when the import has no `<sce:flag-bind>`
/// children). Each binding's `source` parses via the dotted-form rule:
/// `<carrier>.<flag>` ⇒ `FlagBindSource::Carrier`; bare `<name>` ⇒
/// `FlagBindSource::Input` (chain-forwarder pattern).
///
/// Intra-element validation: `input` and `source` are both required
/// and non-empty; `source` parses as either dotted or bare identifier
/// (no embedded whitespace, no leading digits). Cross-doc validation
/// (binding resolves against parent's local carriers / inputs; every
/// imported leaf's input is bound exactly once; widths agree) defers
/// to `validate_cross_codec_flag_bind` at the variant arm wire-up
/// stage.
fn parse_flag_binds(
    import_node: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<crate::forge::model::FlagBind>, Located<ForgeError>> {
    use crate::forge::model::{FlagBind, FlagBindSource};
    let mut binds: Vec<FlagBind> = Vec::new();
    // Other child elements (e.g. <sce:variant-dispatch>) are handled by
    // their own parsers.
    for child in sce_children(import_node, "flag-bind") {
        let input = child
            .attribute("input")
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if input.is_empty() {
            return Err(located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:flag-bind>".into(),
                    attr: "input".into(),
                    value: String::new(),
                    rule: "non-empty leaf-side flag-input name (must match a \
                               <sce:flag-input name=\"X\"/> declared on the \
                               imported codec)"
                        .into(),
                },
            ));
        }
        let source = child
            .attribute("source")
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if source.is_empty() {
            return Err(located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag-bind input=\"{}\">", input),
                    attr: "source".into(),
                    value: String::new(),
                    rule: "non-empty source — either <carrier>.<flag> (local \
                               flags-carrier flag) or bare <input> (this codec's \
                               own flag-input, for chain-forwarder pattern)"
                        .into(),
                },
            ));
        }
        // ⚠ A second bind of the same input is NOT refused here. It is
        // `codec/flag-bind-duplicate-input`, whose record names the parent
        // codec — a name this parse does not have — so
        // `validate_cross_codec_flag_bind` raises it beside its sibling
        // flag-bind codes. This site used to refuse it with the generic
        // attribute code while the typed variant was raised nowhere.
        // Resolve source shape via the dotted-form rule. Both forms' grammar
        // — a code identifier, or two joined by `.` — was enforced on this
        // attribute by `scxml_identifier::reject_malformed` before any
        // kind was parsed, so neither side can be empty or malformed here.
        let source_kind = match source.split_once('.') {
            Some((carrier, flag)) => FlagBindSource::Carrier {
                carrier: carrier.to_string(),
                flag: flag.to_string(),
            },
            // Bare identifier — references this codec's own flag-input
            // (chain-forwarder pattern). Existence is verified at
            // cross-doc validator stage when the codec's own flag-inputs
            // list is available.
            None => FlagBindSource::Input { name: source },
        };
        binds.push(FlagBind {
            input,
            source: source_kind,
            line: Some(row_of(&child)),
        });
    }
    Ok(binds)
}

/// RFC §synth-5-B variant primitive — parse `<sce:variant>` element under
/// `<datamodel>`. Returns `None` when the codec has no variant suffix.
///
/// Validates intra-codec references (`tag=` resolves to a field, and
/// the field type is unsigned-int). Arm body alias resolution against
/// `<sce:import>` aliases happens downstream at codegen time when the
/// import set is in scope.
///
/// Fires `codec/variant-arm-unreachable` when no `<sce:default>` arm
/// is declared and the enumerated arms don't cover the tag field's
/// value domain. v1 considers uint8 (256 values) and uint16 (65536
/// values) practically enumerable; uint32 / uint64 always require a
/// default arm.
/// RFC §synth-5-B present-if cross-field validation. Walks the
/// declared field list in source order; each field's `present_if`
/// predicate must reference a *previously-declared* sibling field
/// that carries the `<sce:flags>` shape (so the streaming decoder
/// can read the flag bit before reaching the gated field). Forward
/// references — predicate target declared after the consumer, or
/// not declared at all — emit
/// `codec/present-if-refs-later-field`. A name nothing declares is
/// `validation/invalid-attribute` with the declared names as candidates;
/// a carrier of the wrong shape is `validation/attribute-rule-violated`,
/// because no name repairs it.
fn validate_codec_present_if_predicates(
    fields: &[CodecField],
    flag_inputs: &[crate::forge::model::FlagInput],
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    use std::collections::BTreeMap;
    let mut by_id_so_far: BTreeMap<&str, &CodecField> = BTreeMap::new();
    for field in fields {
        let written = field_element(datamodel, &field.id);
        // RFC §synth-5-B disjunction chains: validate every clause of the
        // disjunction chain (`a.X || b.Y || ...`) — each clause
        // independently must satisfy the same Local/Input scope rules
        // as the v1 single-clause grammar. Walk the chain via the
        // `or_with` recursive tail; the head is `field.present_if`.
        let mut clause_opt = field.present_if.as_ref();
        while let Some(predicate) = clause_opt {
            if predicate.scope == PresentIfScope::Input {
                // Flag inversion: bare-name predicate resolves to a
                // codec-declared `<sce:flag-input>`. The leaf-side
                // contract owns nothing about the parent's carrier;
                // the cross-doc validator (`validate_cross_codec_flag_bind`)
                // confirms the parent's `<sce:flag-bind>` supplies a
                // value at import-site. Here we only confirm the
                // codec actually declared an input with the given
                // name.
                if !flag_inputs.iter().any(|fi| fi.name == predicate.flag_name) {
                    // A bare name reads one of this codec's declared
                    // `<sce:flag-input>`s, so those names are the set.
                    return Err(located(
                        &written,
                        label.diagnostic_label,
                        ValidationError::InvalidAttribute {
                            element: format!(
                                "field '{}' in codec '{}'",
                                field.id, label.identifier
                            ),
                            attr: "sce:present-if".into(),
                            value: predicate.flag_name.clone(),
                            allowed: flag_inputs.iter().map(|fi| fi.name.clone()).collect(),
                        },
                    ));
                }
            } else if predicate.scope == PresentIfScope::Chain {
                // Chain membership: `<chain>.has(<value>)` reads the
                // entries an earlier `<sce:tlv-chain>` decoded, so the
                // referenced field must be one, and the chain must have said
                // which part of an entry is its identifier — otherwise there
                // is nothing for `<value>` to be compared with.
                let written_predicate = format_present_if_predicate_for_diag(predicate);
                let rule_violated = |rule: String| {
                    located(
                        &written,
                        label.diagnostic_label,
                        ValidationError::AttributeRuleViolated {
                            element: format!(
                                "field '{}' in codec '{}'",
                                field.id, label.identifier
                            ),
                            attr: "sce:present-if".into(),
                            value: written_predicate.clone(),
                            rule,
                        },
                    )
                };
                match by_id_so_far.get(predicate.field_id.as_str()) {
                    None => {
                        return Err(located(
                            &written,
                            label.diagnostic_label,
                            ValidationError::CodecPresentIfRefsLaterField {
                                codec: label.identifier.to_string(),
                                field: field.id.clone(),
                                refers_to: predicate.field_id.clone(),
                            },
                        ));
                    }
                    Some(chain) => match &chain.bit_size {
                        BitSize::TlvChain { entry_id, .. } => {
                            if entry_id.is_none() {
                                return Err(rule_violated(format!(
                                    "'{}.has(…)' tests which kinds of entry the chain \
                                     '{}' decoded, so the chain must say which part of \
                                     an entry is its identifier — add entry-id=\"…\" to \
                                     <sce:tlv-chain id='{}'> (a flag of the entry's \
                                     flags carrier as '<carrier>.<flag>', or one of its \
                                     integer fields by name)",
                                    predicate.field_id, predicate.field_id, predicate.field_id
                                )));
                            }
                        }
                        _ => {
                            return Err(rule_violated(format!(
                                "'.has(…)' tests the entries of a <sce:tlv-chain>; \
                                 '{}' is not one",
                                predicate.field_id
                            )));
                        }
                    },
                }
            } else {
                match by_id_so_far.get(predicate.field_id.as_str()) {
                    None => {
                        return Err(located(
                            &written,
                            label.diagnostic_label,
                            ValidationError::CodecPresentIfRefsLaterField {
                                codec: label.identifier.to_string(),
                                field: field.id.clone(),
                                refers_to: predicate.field_id.clone(),
                            },
                        ));
                    }
                    Some(carrier) => {
                        if !carrier.is_flags_carrier() {
                            // A chain is not a flags carrier, and the author
                            // who wrote `chain.flag` most likely meant to ask
                            // which entries it carried — which has a spelling.
                            let what = if carrier.is_tlv_chain() {
                                format!(
                                    "'{}' is a <sce:tlv-chain>, which has no flags; to \
                                     gate on the kinds of entry it decoded write \
                                     '{}.has(<value>)' and declare entry-id on the chain",
                                    predicate.field_id, predicate.field_id
                                )
                            } else {
                                format!(
                                    "predicate LHS must reference a flags-bearing \
                                     carrier (declared via <sce:flags>); '{}' is \
                                     a plain field",
                                    predicate.field_id
                                )
                            };
                            return Err(located(
                                &written,
                                label.diagnostic_label,
                                ValidationError::AttributeRuleViolated {
                                    element: format!(
                                        "field '{}' in codec '{}'",
                                        field.id, label.identifier
                                    ),
                                    attr: "sce:present-if".into(),
                                    value: format!(
                                        "{}.{}",
                                        predicate.field_id, predicate.flag_name
                                    ),
                                    rule: what,
                                },
                            ));
                        }
                        if !carrier.flags.iter().any(|f| f.name == predicate.flag_name) {
                            // The carrier's declared flags are the set,
                            // spelled as the whole reference so a
                            // candidate replaces the value as written.
                            return Err(located(
                                &written,
                                label.diagnostic_label,
                                ValidationError::InvalidAttribute {
                                    element: format!(
                                        "field '{}' in codec '{}'",
                                        field.id, label.identifier
                                    ),
                                    attr: "sce:present-if".into(),
                                    value: format!(
                                        "{}.{}",
                                        predicate.field_id, predicate.flag_name
                                    ),
                                    allowed: carrier
                                        .flags
                                        .iter()
                                        .map(|f| format!("{}.{}", predicate.field_id, f.name))
                                        .collect(),
                                },
                            ));
                        }
                        // docs/adr/0100 §3: a fixed flag holds one value in
                        // every frame, so a gate that reads it is a constant
                        // of the document, and a gate of that one flag would
                        // derive it a second time.
                        let fixed_flag = carrier
                            .flags
                            .iter()
                            .find(|f| f.name == predicate.flag_name && f.fixed.is_some());
                        if let (Some(flag), Some(whole)) = (fixed_flag, &field.present_if) {
                            return Err(located(
                                &written,
                                label.diagnostic_label,
                                ValidationError::CodecConstraintOnDerivedElement {
                                    codec: label.identifier.to_string(),
                                    element: format!(
                                        "the flag '{}.{}'",
                                        predicate.field_id, predicate.flag_name
                                    ),
                                    declaration: format!(
                                        "sce:present-if=\"{}\" on field '{}'",
                                        format_present_if_predicate_for_diag(whole),
                                        field.id
                                    ),
                                    derived_by: format!(
                                        "fixed=\"{}\" on <sce:flag name='{}'>",
                                        flag.fixed_text, flag.name
                                    ),
                                },
                            ));
                        }
                    }
                }
            }
            // Advance to the next clause in the disjunction chain (or
            // exit the loop when the tail is None).
            clause_opt = predicate.or_with.as_deref();
        }
        by_id_so_far.insert(field.id.as_str(), field);
    }
    Ok(())
}

/// RFC §synth-5-B peek-byte — parse `<sce:peek-byte
/// id="..." sce:type="uint8"><sce:flag .../></sce:peek-byte>`
/// child of `<sce:variant>`. Returns `None` when absent.
///
/// Mirrors `<sce:flags>`-style child iteration but with the v1
/// constraint that the peeked width is fixed at uint8 (Zenoh
/// single-byte network dispatch). Future widening to peek-multi-byte
/// is a separate primitive (`<sce:peek-bytes>`) when a reachable
/// consumer surfaces — the v1 element name itself communicates the
/// single-byte semantics.
fn parse_peek_byte_from_variant_node(
    variant_node: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<Option<PeekByteSpec>, Located<ForgeError>> {
    // At-most-one `<sce:peek-byte>` per `<sce:variant>` — singleton check
    // first, then parse the single instance if present.
    let mut found: Option<roxmltree::Node> = None;
    for child in sce_children(variant_node, "peek-byte") {
        if found.is_some() {
            return Err(located(
                &child,
                label.diagnostic_label,
                ValidationError::SingletonViolation {
                    kind: ForgeKind::Codec,
                    attr: "<sce:peek-byte>".into(),
                },
            ));
        }
        found = Some(child);
    }
    let node = match found {
        Some(n) => n,
        None => return Ok(None),
    };

    let id = node
        .attribute("id")
        .ok_or_else(|| {
            located(
                &node,
                label.diagnostic_label,
                ValidationError::MissingAttribute {
                    element: "<sce:peek-byte>".into(),
                    attr: "id".into(),
                },
            )
        })?
        .trim()
        .to_string();
    if id.is_empty() {
        return Err(located(
            &node,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: "<sce:peek-byte>".into(),
                attr: "id".into(),
                value: String::new(),
                rule: "non-empty identifier".into(),
            },
        ));
    }
    // v1 fixes the peeked width at uint8 — `<sce:peek-bytes>` is a
    // separate element when multi-byte peek consumers surface. The
    // `sce:type` attribute is required for SCE consistency with
    // `<sce:flags sce:type="...">` (both carry width semantics on a
    // flags-bearing carrier), but its enumeration is currently
    // restricted to `uint8`.
    let ty = crate::sce_attr::read(&node, "type").ok_or_else(|| {
        located(
            &node,
            label.diagnostic_label,
            ValidationError::MissingAttribute {
                element: format!("<sce:peek-byte id='{id}'>"),
                attr: "sce:type".into(),
            },
        )
    })?;
    if ty != "uint8" {
        return Err(located(
            &node,
            label.diagnostic_label,
            // A peek reads one byte; a wider peek is a separate
            // `<sce:peek-bytes>` primitive, not a wider type here.
            ValidationError::InvalidAttribute {
                element: format!("<sce:peek-byte id='{id}'>"),
                attr: "sce:type".into(),
                value: ty.to_string(),
                allowed: vec!["uint8".into()],
            },
        ));
    }

    // `<sce:flag>` child iteration mirrors `parse_codec_flags_from_node`
    // (uniqueness + disjoint bit-ranges within `[0, 8)`).
    let bit_width: u32 = 8;
    let mut seen_names: std::collections::BTreeSet<String> = Default::default();
    let mut occupied: u64 = 0;
    let mut flag_defs: Vec<FlagDef> = Vec::new();
    // Every child is judged below: a `<sce:flag>` or a refusal.
    read_ledger::closed(&node);
    for child in node.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(SCE_NAMESPACE) || child.tag_name().name() != "flag"
        {
            return Err(unexpected_child(
                &child,
                label.diagnostic_label,
                format!("<sce:peek-byte id='{id}'>"),
                &["flag"],
            ));
        }
        let name = child
            .attribute("name")
            .ok_or_else(|| {
                located(
                    &child,
                    label.diagnostic_label,
                    ValidationError::MissingAttribute {
                        element: "<sce:flag>".into(),
                        attr: "name".into(),
                    },
                )
            })?
            .to_string();
        if !seen_names.insert(name.clone()) {
            return Err(located(
                &child,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag> in <sce:peek-byte id='{id}'>"),
                    attr: "name".into(),
                    value: name.clone(),
                    rule: "unique within parent <sce:peek-byte>".into(),
                },
            ));
        }
        let bit_str = child.attribute("bit").ok_or_else(|| {
            located(
                &child,
                label.diagnostic_label,
                ValidationError::MissingAttribute {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "bit".into(),
                },
            )
        })?;
        let bit = parse_int(bit_str).ok_or_else(|| {
            located(
                &child,
                label.diagnostic_label,
                ValidationError::NumericParse {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "bit".into(),
                    value: bit_str.to_string(),
                    detail: "expected non-negative integer".into(),
                },
            )
        })?;
        let width = match child.attribute("width") {
            None => 1u32,
            Some(s) => parse_int(s).ok_or_else(|| {
                located(
                    &child,
                    label.diagnostic_label,
                    ValidationError::NumericParse {
                        element: format!("<sce:flag name='{name}'>"),
                        attr: "width".into(),
                        value: s.to_string(),
                        detail: "expected positive integer".into(),
                    },
                )
            })?,
        };
        if width == 0 {
            return Err(located(
                &child,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "width".into(),
                    value: width.to_string(),
                    rule: "1..=8".into(),
                },
            ));
        }
        if bit >= bit_width {
            return Err(located(
                &child,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "bit".into(),
                    value: bit.to_string(),
                    rule: "0..8 (peek-byte is uint8)".into(),
                },
            ));
        }
        if bit + width > bit_width {
            return Err(located(
                &child,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "width".into(),
                    value: width.to_string(),
                    rule: format!("bit({bit}) + width <= 8 (peek-byte is uint8)"),
                },
            ));
        }
        let range_mask: u64 = ((1u64 << width) - 1) << bit;
        if occupied & range_mask != 0 {
            return Err(located(
                &child,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "bit".into(),
                    value: format!("{bit}..{}", bit + width),
                    rule: "bit-range disjoint from siblings in same <sce:peek-byte>".into(),
                },
            ));
        }
        occupied |= range_mask;
        // peek-byte flags declare layout only — the actual dispatch
        // value comes from the inner codec's MID flag, so peek-byte
        // flags never carry the `value=` wire-constant (RFC
        // variant-default-uniformity). A value fixed here would be a tag
        // every arm but one contradicts, so `fixed` is refused
        // (docs/adr/0100 §3): the body an arm names fixes its own flag.
        if let Some(fixed) = child.attribute("fixed") {
            return Err(located(
                &child,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag name='{name}'> in <sce:peek-byte id='{id}'>"),
                    attr: "fixed".into(),
                    value: fixed.to_string(),
                    rule: "a peeked flag is read to choose an arm, and the byte is the arm's \
                           body's; fix the flag in the body each arm names"
                        .into(),
                },
            ));
        }
        flag_defs.push(FlagDef {
            name,
            bit,
            width,
            value: None,
            // A peek-byte flag declares layout and carries no value,
            // so there is no spelling to keep.
            value_text: String::new(),
            fixed: None,
            fixed_text: String::new(),
            line: Some(row_of(&child)),
        });
    }

    if flag_defs.is_empty() {
        return Err(located(
            &node,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Codec,
                what: format!("<sce:flag> child of <sce:peek-byte id='{id}'>"),
            },
        ));
    }

    Ok(Some(PeekByteSpec {
        id,
        flags: flag_defs,
    }))
}

fn parse_codec_variant(
    datamodel: &roxmltree::Node,
    fields: &[CodecField],
    label: DocumentLabel<'_>,
) -> Result<Option<CodecVariant>, Located<ForgeError>> {
    let variant_node = match find_sce_child(datamodel, "variant") {
        Some(n) => n,
        None => return Ok(None),
    };

    // Peek-byte mode parses ahead of tag
    // validation since carrier resolution branches on its presence.
    let peek_byte = parse_peek_byte_from_variant_node(&variant_node, label)?;

    // RFC §synth-5-B uses unqualified attributes on <sce:variant>/<sce:arm>/
    // <sce:default> child elements (matches the <sce:entry key="..."/>
    // convention for SCE-element-internal attributes; SCE-namespaced
    // attributes are reserved for attributes declared on non-SCE host
    // elements like <data sce:byte=...>).
    // Caller-tag variant shape: `<sce:variant>` without a
    // `tag=` attribute is the caller-tag form — the leaf has no own
    // carrier field; the dispatch value is supplied by the caller via
    // the `tag: u8` decode parameter. Codegen emits leaf decode as
    // `decode(cursor, tag: u8)` and the parent's encode/decode paths
    // own the carrier byte directly.
    //
    // Tagged form: `tag` attribute carries either a bare field id
    // (whole-field) or a `<carrier>.<flag>` dotted path
    // (multi-bit-flag).
    let raw_tag: Option<String> = variant_node.attribute("tag").map(|s| s.to_string());

    // RFC §synth-5-B multi-bit-flag dispatch: `tag="<carrier>.<flag>"`
    // names a bit-range within a flags-bearing carrier; bare
    // `tag="<field>"` (whole-field form) keeps the original
    // semantics. Grammar mirrors the present-if predicate exactly so
    // authors learn one dotted-path convention.
    //
    // Caller-tag shape (`raw_tag.is_none()`): tag_field stays `None` all the
    // way through. Both `tag_flag` and `tag_scope` default to their
    // None/Local sentinels so downstream codegen takes the caller-tag
    // path purely off `tag_field.is_none()`.
    let (tag_field, tag_flag): (Option<String>, Option<String>) = match raw_tag.as_deref() {
        None => (None, None),
        Some(raw) => match raw.split_once('.') {
            Some((carrier, flag)) => {
                let carrier = carrier.trim();
                let flag = flag.trim();
                if carrier.is_empty() || flag.is_empty() {
                    return Err(located(
                        &variant_node,
                        label.diagnostic_label,
                        ValidationError::AttributeRuleViolated {
                            element: "<sce:variant>".into(),
                            attr: "tag".into(),
                            value: raw.to_string(),
                            rule: "either a bare field id (e.g. 'msg_id') for whole-field \
                                       dispatch, or a '<carrier>.<flag>' dotted path (e.g. \
                                       'header.mid') for multi-bit-flag dispatch — both halves \
                                       must be non-empty"
                                .into(),
                        },
                    ));
                }
                (Some(carrier.to_string()), Some(flag.to_string()))
            }
            None => (Some(raw.to_string()), None),
        },
    };

    // Peek-byte mode dispatches the tag from
    // the cursor's NEXT byte (peek-without-advance) rather than from
    // a real codec field. Tag validation branches accordingly:
    //
    //   - Peek mode: tag MUST be dotted (`<peek_id>.<flag>`); the
    //     carrier half MUST equal `peek_byte.id` (self-consistency);
    //     the flag MUST exist in `peek_byte.flags`. Carrier type is
    //     fixed at uint8 (peek width is single-byte v1).
    //
    //   - Own-field mode (whole-field / multi-bit-flag): existing logic — resolve
    //     tag_field against codec's own fields, validate unsigned-int,
    //     validate flag against carrier's <sce:flags> children.
    // RFC caller-tag variant shape: caller-tag — no own field, no peek,
    // no parent-flag declaration. Dispatch width is unknown at the
    // leaf (the parent's import-site `<sce:variant-dispatch>` will
    // pin it). Tag type fixes to Uint8 for caller-tag v1 (parent flag
    // carrier is already uint8 per `<sce:requires-parent-flags>` v1
    // lock); arm-domain exhaustiveness shifts to the parent-local
    // validator (`validate_cross_codec_variant_dispatch`) which sees
    // both the leaf arms and the parent's flag width.
    if tag_field.is_none() && peek_byte.is_some() {
        return Err(located(
            &variant_node,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: "<sce:variant>".into(),
                attr: "tag".into(),
                value: "<absent>".into(),
                rule: "β caller-tag form (no `tag=` attribute) is mutually \
                               exclusive with <sce:peek-byte> mode — either drop the \
                               peek-byte child or add a `tag=\"<peek_id>.<flag>\"` \
                               attribute"
                    .into(),
            },
        ));
    }
    // Continue past tag_type/tag_flag_width — values are unused
    // for the caller-tag shape (its variant_obj branch reads neither).
    let (tag_type, tag_flag_width): (SceType, Option<u32>) = match tag_field.as_ref() {
        None => (SceType::Uint8, None),
        Some(tag_field_name) => {
            if let Some(peek) = &peek_byte {
                if tag_flag.is_none() {
                    return Err(located(
                        &variant_node,
                        label.diagnostic_label,
                        ValidationError::AttributeRuleViolated {
                            element: "<sce:variant>".into(),
                            attr: "tag".into(),
                            value: raw_tag.clone().unwrap_or_default(),
                            rule: "peek-byte mode requires a dotted-path tag '<peek_id>.<flag>' — \
                         the carrier half names the <sce:peek-byte id='...'> slot, the \
                         flag half names one of its <sce:flag> children. Bare tag is \
                         reserved for own-field whole-field dispatch (when no \
                         <sce:peek-byte> child is declared on this <sce:variant>)."
                                .to_string(),
                        },
                    ));
                }
                if tag_field_name != &peek.id {
                    return Err(located(
                        &variant_node,
                        label.diagnostic_label,
                        ValidationError::AttributeRuleViolated {
                            element: "<sce:variant>".into(),
                            attr: "tag".into(),
                            value: raw_tag.clone().unwrap_or_default(),
                            rule: format!(
                        "peek-byte mode tag carrier must equal the <sce:peek-byte id='{}'> \
                         slot's id; got '{}'",
                        peek.id, tag_field_name
                    ),
                        },
                    ));
                }
                let flag_name = tag_flag.as_ref().expect("peek mode requires dotted tag");
                match peek.flags.iter().find(|f| f.name == *flag_name) {
                    Some(flag_def) => (SceType::Uint8, Some(flag_def.width.max(1))),
                    None => {
                        // The peek slot's declared flags, spelled as the
                        // whole tag so a candidate replaces it as written.
                        return Err(located(
                            &variant_node,
                            label.diagnostic_label,
                            ValidationError::InvalidAttribute {
                                element: "<sce:variant>".into(),
                                attr: "tag".into(),
                                value: raw_tag.clone().unwrap_or_default(),
                                allowed: peek
                                    .flags
                                    .iter()
                                    .map(|f| format!("{}.{}", peek.id, f.name))
                                    .collect(),
                            },
                        ));
                    }
                }
            } else {
                // Resolve tag against the codec's own fields and capture its type
                // for arm-domain reasoning. The tag field MUST be unsigned-int
                // (uint8/uint16/uint32/uint64) because the arm `value=` matches a
                // wire-decoded unsigned scalar; signed / bytes / float tags have
                // no valid discriminator semantics.
                //
                // For the dotted `<carrier>.<flag>` form, the carrier additionally
                // MUST be a `<sce:flags>`-bearing field (parser invariant: flags
                // carriers are always unsigned-int, so the unsigned check still
                // holds), and `flag` MUST name one of its `<sce:flag>` children.
                let tag_field_ref = match fields.iter().find(|f| f.id == *tag_field_name) {
                    Some(f) if f.sce_type.is_unsigned() => f,
                    Some(f) => {
                        return Err(located(
                    &variant_node,
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:variant>".into(),
                        attr: "sce:tag".into(),
                        value: tag_field_name.clone(),
                        rule: format!(
                            "tag field must be unsigned-int (uint8/uint16/uint32/uint64); '{tag_field_name}' is {:?}",
                            f.sce_type
                        ),
                    },
                ));
                    }
                    None => {
                        let available: Vec<String> = fields.iter().map(|f| f.id.clone()).collect();
                        return Err(located(
                            &variant_node,
                            label.diagnostic_label,
                            ValidationError::InvalidReference {
                                kind: ForgeKind::Codec,
                                name: tag_field_name.clone(),
                                what: "field".into(),
                                available,
                            },
                        ));
                    }
                };
                let tag_type = tag_field_ref.sce_type.clone();

                // If the tag uses dotted form, the carrier must carry flags
                // and the named flag must exist. Width of the named flag determines
                // both the dispatch domain (1<<width) and the result-type used by
                // arm value literals downstream. A flag the carrier does not
                // declare is `validation/invalid-attribute` with the declared
                // flags as candidates; a carrier with no flags at all breaks
                // a rule no candidate repairs (mirrors present-if's split).
                let tag_flag_width: Option<u32> = match &tag_flag {
                    Some(flag_name) => {
                        if tag_field_ref.flags.is_empty() {
                            return Err(located(
                                &variant_node,
                                label.diagnostic_label,
                                ValidationError::AttributeRuleViolated {
                                    element: "<sce:variant>".into(),
                                    attr: "tag".into(),
                                    value: format!("{tag_field_name}.{flag_name}"),
                                    rule: format!(
                                "carrier '{tag_field_name}' must be authored as <sce:flags> with \
                                 <sce:flag> children for the dotted-path form; '{tag_field_name}' \
                                 is a plain field — either author it as <sce:flags> or use \
                                 bare tag=\"{tag_field_name}\" for whole-field dispatch"
                            ),
                                },
                            ));
                        }
                        match tag_field_ref.flags.iter().find(|f| f.name == *flag_name) {
                            Some(flag_def) => Some(flag_def.width.max(1)),
                            None => {
                                // The carrier's declared flags, spelled as
                                // the whole tag the candidate replaces.
                                return Err(located(
                                    &variant_node,
                                    label.diagnostic_label,
                                    ValidationError::InvalidAttribute {
                                        element: "<sce:variant>".into(),
                                        attr: "tag".into(),
                                        value: format!("{tag_field_name}.{flag_name}"),
                                        allowed: tag_field_ref
                                            .flags
                                            .iter()
                                            .map(|f| format!("{tag_field_name}.{}", f.name))
                                            .collect(),
                                    },
                                ));
                            }
                        }
                    }
                    None => None,
                };
                (tag_type, tag_flag_width)
            }
        }
    };

    // docs/adr/0100 §1.1: `tag-except` names flags of the tag's own field
    // that the tag leaves out, in the grammar of a chain's `entry-id-except`
    // and read by the same function. Its bits are resolved once the arms are
    // read (`TagPartition::resolve`), which refuses a flag the field lacks.
    let raw_tag_except: Option<String> = variant_node.attribute("tag-except").map(str::to_string);
    let tag_except: Vec<String> = match raw_tag_except.as_deref() {
        None => Vec::new(),
        Some(raw) => {
            let refuse = |rule: String| {
                located(
                    &variant_node,
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:variant>".into(),
                        attr: "tag-except".into(),
                        value: raw.to_string(),
                        rule,
                    },
                )
            };
            let whole_field = match (&tag_field, &tag_flag, &peek_byte) {
                (Some(field), None, None) => fields.iter().find(|f| &f.id == field),
                _ => None,
            };
            let Some(carrier) = whole_field else {
                return Err(refuse(
                    "tag-except leaves flags out of a tag that is a whole field of this \
                     codec, a <sce:flags> carrier; this variant's tag is a flag, a peek \
                     byte or its caller's"
                        .into(),
                ));
            };
            if !carrier.is_flags_carrier() {
                return Err(refuse(format!(
                    "the tag field '{}' is not a <sce:flags> carrier, so it has no flags to \
                     leave out",
                    carrier.id
                )));
            }
            use crate::forge::codec_constraints::{read_except_list, ExceptListRefusal};
            read_except_list(raw, &carrier.id).map_err(|refused| {
                refuse(match refused {
                    ExceptListRefusal::Malformed => format!(
                        "a whitespace-separated list of '<field>.<flag>', each part an \
                         identifier, naming flags of '{}', the field tag names",
                        carrier.id
                    ),
                    ExceptListRefusal::OtherField { token } => format!(
                        "'{token}' is not a flag of '{}', the field tag names; the tag can \
                         only leave out flags of its own field",
                        carrier.id
                    ),
                    ExceptListRefusal::Repeated { token } => {
                        format!("'{token}' is listed more than once")
                    }
                    ExceptListRefusal::Empty => {
                        "at least one '<field>.<flag>'; drop the attribute to leave nothing out"
                            .into()
                    }
                })
            })?
        }
    };

    let mut arms: Vec<VariantArm> = Vec::new();
    let mut default_arm: Option<VariantArm> = None;
    // RFC variant-default-uniformity: at most one
    // `<sce:arm default="true"/>` per variant. Tracked across the
    // arm-iteration loop so the second occurrence raises
    // `codec/variant-duplicate-default-arm` with the offending
    // arm's value preserved for the repair hint.
    let mut default_arm_marker_seen: Option<u64> = None;

    // Every SCE child is judged below: an arm, the default, the peek-byte
    // read above, or a refusal.
    read_ledger::closed(&variant_node);
    for child in variant_node.children().filter(|n| n.is_element()) {
        let local = child.tag_name().name();
        let ns = child.tag_name().namespace();
        if ns != Some(SCE_NAMESPACE) {
            continue;
        }
        match local {
            "arm" => {
                let value_str = child.attribute("value").ok_or_else(|| {
                    located(
                        &child,
                        label.diagnostic_label,
                        ValidationError::MissingAttribute {
                            element: "<sce:arm>".into(),
                            attr: "value".into(),
                        },
                    )
                })?;
                let value = parse_int_u64(value_str).ok_or_else(|| {
                    located(
                        &child,
                        label.diagnostic_label,
                        ValidationError::NumericParse {
                            element: "<sce:arm>".into(),
                            attr: "value".into(),
                            value: value_str.to_string(),
                            detail: "expected unsigned integer (decimal or 0x-hex)".into(),
                        },
                    )
                })?;
                let body_alias = child
                    .attribute("type")
                    .ok_or_else(|| {
                        located(
                            &child,
                            label.diagnostic_label,
                            ValidationError::MissingAttribute {
                                element: format!("<sce:arm value=\"{value_str}\">"),
                                attr: "type".into(),
                            },
                        )
                    })?
                    .to_string();
                // RFC variant-default-uniformity: optional
                // `default="true"` marks this arm as the one chosen
                // by the outer codec's `Default::default()`. Distinct
                // from the catch-all `<sce:default>` element (whose
                // body fires on decode for unknown tag values) —
                // this attribute only steers the Default-trait
                // starting value. Any value other than the literal
                // "true" / "false" / omitted is rejected so authors
                // don't quietly mis-spell into the falsy branch.
                let is_default = match child.attribute("default") {
                    None | Some("false") => false,
                    Some("true") => {
                        if let Some(prev_value) = default_arm_marker_seen {
                            return Err(located(
                                &child,
                                label.diagnostic_label,
                                ValidationError::CodecVariantDuplicateDefaultArm {
                                    codec: label.identifier.to_string(),
                                    first_arm_value: prev_value,
                                    second_arm_value: value,
                                },
                            ));
                        }
                        default_arm_marker_seen = Some(value);
                        true
                    }
                    Some(other) => {
                        return Err(located(
                            &child,
                            label.diagnostic_label,
                            ValidationError::InvalidAttribute {
                                element: format!("<sce:arm value=\"{value_str}\">"),
                                attr: "default".into(),
                                value: other.to_string(),
                                allowed: vec!["true".into(), "false".into()],
                            },
                        ));
                    }
                };
                let feature = read_build_feature(
                    &child,
                    label.diagnostic_label,
                    format!("<sce:arm value=\"{value_str}\">"),
                )?;
                let crosses = read_unbuilt(
                    &child,
                    label.diagnostic_label,
                    format!("<sce:arm value=\"{value_str}\">"),
                    feature.as_deref(),
                )?;
                // The arm `Default` builds the codec's value from is held by
                // every build, as the arm or as its crossing (docs/adr/0072,
                // amendment of 2026-12-15), so it cannot be one a build
                // refuses. The grammar cannot say so: `default`, `feature`
                // and `unbuilt` are each optional on `<sce:arm>`.
                if let (true, Some(feature), false) = (is_default, &feature, crosses) {
                    return Err(located(
                        &child,
                        label.diagnostic_label,
                        ValidationError::CodecVariantFeatureOnRequiredArm {
                            codec: label.identifier.to_string(),
                            arm_value: Some(value),
                            feature: feature.clone(),
                        },
                    ));
                }
                arms.push(VariantArm {
                    value,
                    value_text: value_str.to_string(),
                    body_alias,
                    is_default,
                    feature,
                    crosses,
                    line: Some(row_of(&child)),
                });
            }
            "default" => {
                // RFC parent-tag dispatch: `<sce:default>` catch-all on the
                // leaf's variant is now allowed unconditionally — under
                // the caller-tag shape, parents without `<sce:variant-dispatch>` use
                // the default arm at construction time.
                // Legacy parent-scope rejection removed with the rest
                // of the `tag="parent.X"` path.
                if default_arm.is_some() {
                    return Err(located(
                        &child,
                        label.diagnostic_label,
                        ValidationError::SingletonViolation {
                            kind: ForgeKind::Codec,
                            attr: "<sce:default>".into(),
                        },
                    ));
                }
                let body_alias = child
                    .attribute("type")
                    .ok_or_else(|| {
                        located(
                            &child,
                            label.diagnostic_label,
                            ValidationError::MissingAttribute {
                                element: "<sce:default>".into(),
                                attr: "type".into(),
                            },
                        )
                    })?
                    .to_string();
                // The catch-all stands for every tag the document does not
                // name; it has no tag of its own a build without it could
                // refuse in its place (docs/adr/0072), so a build that leaves
                // it out crosses it (the amendment of 2026-12-15) and no build
                // refuses it.
                let feature =
                    read_build_feature(&child, label.diagnostic_label, "<sce:default>".into())?;
                let crosses = read_unbuilt(
                    &child,
                    label.diagnostic_label,
                    "<sce:default>".into(),
                    feature.as_deref(),
                )?;
                if let (Some(feature), false) = (&feature, crosses) {
                    return Err(located(
                        &child,
                        label.diagnostic_label,
                        ValidationError::CodecVariantFeatureOnRequiredArm {
                            codec: label.identifier.to_string(),
                            arm_value: None,
                            feature: feature.clone(),
                        },
                    ));
                }
                // The default arm carries no compile-time discriminator;
                // its runtime tag value is preserved on the decoded
                // sum-type variant by the codegen. v1 stores `value: 0`
                // as a sentinel — codegen never reads this field for
                // default arms (it dispatches via the catch-all branch).
                // The catch-all is never the Default-trait starting
                // arm (RFC variant-default-uniformity §3 —
                // catch-all and default arm are distinct concepts).
                default_arm = Some(VariantArm {
                    value: 0,
                    // No authored spelling: the catch-all has no
                    // discriminator, and `0` above is a sentinel rather
                    // than something a reviewer should see quoted back.
                    value_text: String::new(),
                    body_alias,
                    is_default: false,
                    feature,
                    crosses,
                    line: Some(row_of(&child)),
                });
            }
            // Peek-byte was already parsed
            // pre-pass — skip it here so the unknown-child fallback
            // below doesn't reject it.
            "peek-byte" => {}
            _ => {
                return Err(unexpected_child(
                    &child,
                    label.diagnostic_label,
                    "<sce:variant>".into(),
                    &["arm", "default", "peek-byte"],
                ));
            }
        }
    }

    if arms.is_empty() && default_arm.is_none() {
        return Err(located(
            &variant_node,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Codec,
                what: "<sce:arm> child of <sce:variant>".into(),
            },
        ));
    }

    // docs/adr/0198: a tag a 64-bit `quic-varint` field carries whole holds
    // at most 62 bits, so an arm of a tag past them names a frame no encode
    // writes and no decode reads.
    if let (Some(tag_field_name), None) = (&tag_field, &tag_flag) {
        let narrow = fields
            .iter()
            .any(|f| &f.id == tag_field_name && f.varint_narrower_than_type());
        if let Some(arm) = arms
            .iter()
            .find(|a| narrow && a.value > crate::forge::model::QUIC_VARINT_MAX)
        {
            return Err(located(
                &variant_node,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:arm value=\"{}\">", arm.value_text),
                    attr: "value".into(),
                    value: arm.value_text.clone(),
                    rule: format!(
                        "the tag field '{tag_field_name}' is a 64-bit quic-varint, which \
                         carries at most 2^62 - 1"
                    ),
                },
            ));
        }
    }

    // docs/adr/0100 §1.1: the partition of a tag that leaves flags out. The
    // excepted bits are resolved by the function that resolves a chain's
    // `entry-id-except`, and refused as it refuses them; an arm's tag, the
    // `default="true"` arm's included, has none of them set; and a covered
    // flag, whose bits the arm states, declares no `value=` of its own.
    let partition = match (&raw_tag_except, &tag_field) {
        (Some(raw), Some(field_name)) => {
            let refuse = |attr: &str, value: String, rule: String| {
                located(
                    &variant_node,
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:variant>".into(),
                        attr: attr.into(),
                        value,
                        rule,
                    },
                )
            };
            let carrier = fields
                .iter()
                .find(|f| &f.id == field_name)
                .expect("tag-except was read against the variant's own tag field");
            use crate::forge::codec_constraints::{ExceptRefusal, TagPartition};
            let resolved =
                TagPartition::resolve(carrier, &tag_except, &arms, default_arm.is_some());
            let partition = match resolved {
                Ok(partition) => partition,
                Err(ExceptRefusal::UnknownFlag { flag, declared }) => {
                    return Err(refuse(
                        "tag-except",
                        raw.clone(),
                        format!(
                            "the field '{field_name}' declares no flag '{flag}' (flags: {})",
                            declared.join(", ")
                        ),
                    ));
                }
                Err(ExceptRefusal::NothingLeft { width }) => {
                    return Err(refuse(
                        "tag-except",
                        raw.clone(),
                        format!(
                            "the flags it lists cover every bit of '{field_name}' ({width} \
                             bits), which leaves nothing to tell one arm from another"
                        ),
                    ));
                }
            };
            for arm in &arms {
                let set = partition.excepted_in(arm.value);
                if !set.is_empty() {
                    return Err(located(
                        &variant_node,
                        label.diagnostic_label,
                        ValidationError::AttributeRuleViolated {
                            element: format!("<sce:arm value=\"{}\">", arm.value_text),
                            attr: "value".into(),
                            value: arm.value_text.clone(),
                            rule: format!(
                                "the tag leaves out {} (tag-except), and the value sets it; \
                                 the tag without those bits is {:#x}",
                                set.join(", "),
                                arm.value & partition.mask
                            ),
                        },
                    ));
                }
            }
            for flag in partition.covered(carrier) {
                if flag.value.is_some() {
                    return Err(located(
                        &variant_node,
                        label.diagnostic_label,
                        ValidationError::AttributeRuleViolated {
                            element: format!("<sce:flag name='{}'>", flag.name),
                            attr: "value".into(),
                            value: flag.value_text.clone(),
                            rule: format!(
                                "'{field_name}.{}' lies inside the tag of <sce:variant \
                                 tag=\"{field_name}\" tag-except=\"{raw}\">, whose arm states \
                                 its bits; the default=\"true\" arm's value is their default",
                                flag.name
                            ),
                        },
                    ));
                }
            }
            Some(partition)
        }
        _ => None,
    };

    // RFC §synth-5-B `codec/variant-arm-unreachable`: when no <sce:default>
    // arm is declared, the enumerated arms must cover the tag field's
    // entire value domain — otherwise some incoming tag value would
    // reach the runtime decoder with no matching branch. v1 considers
    // uint8 (256) and uint16 (65536) practically enumerable; uint32 /
    // uint64 always require a default. For the multi-bit-flag
    // dispatch form the domain shrinks to `1 << width` of the named
    // bit-range (e.g. width=5 ⇒ 32 values), which is always
    // practically enumerable since `<sce:flag>` width itself is bounded
    // by carrier_int_bit_width ≤ 64.
    //
    // RFC caller-tag variant shape: the leaf doesn't know the parent's
    // flag width — domain is unknown at parse time. Exhaustiveness
    // check moves to the parent-local validator
    // (`validate_cross_codec_variant_dispatch`) which sees both arm
    // count and the parent's `<sce:variant-dispatch>` flag width.
    // Skip the local check for the caller-tag shape.
    if let (None, Some(tag_field_name)) = (&default_arm, tag_field.as_ref()) {
        // A tag that leaves flags out has the domain of the bits that remain,
        // `2^(w - |E|)` values (docs/adr/0100 §1.1), enumerable where the
        // carrier is.
        let domain_size: Option<u64> = match (tag_flag_width, &partition) {
            (Some(width), _) => Some(1u64 << width),
            (None, Some(partition)) if partition.is_masked() => match tag_type {
                SceType::Uint8 | SceType::Uint16 => partition.domain_size(),
                _ => None,
            },
            (None, _) => match tag_type {
                SceType::Uint8 => Some(256),
                SceType::Uint16 => Some(65_536),
                _ => None,
            },
        };
        let arm_count = arms.len();
        let exhaustive = match domain_size {
            Some(n) => (arm_count as u64) >= n,
            None => false,
        };
        if !exhaustive {
            // Surface the named bit-range in the diagnostic label so
            // authors immediately see they're authoring a sub-domain
            // (otherwise "tag 'header'" would mislead toward a 256-arm
            // exhaustiveness expectation when the actual domain is
            // 1<<width). The diagnostic's `tag_type` field stays the
            // carrier type for back-compat with the unreachable test.
            let display_tag = match &tag_flag {
                Some(flag_name) => format!("{tag_field_name}.{flag_name}"),
                None => tag_field_name.clone(),
            };
            return Err(located(
                &variant_node,
                label.diagnostic_label,
                ValidationError::CodecVariantArmUnreachable {
                    codec: label.identifier.to_string(),
                    tag_field: display_tag,
                    tag_type: format!("{tag_type:?}").to_lowercase(),
                    arm_count,
                    domain_size,
                },
            ));
        }
    }

    Ok(Some(CodecVariant {
        tag_field,
        tag_flag,
        tag_except,
        arms,
        default_arm,
        peek_byte,
    }))
}

/// The build feature an `<sce:arm>` or an `<sce:known>` names (`feature="<name>"`,
/// docs/adr/0072 and docs/adr/0199, D3), or `None` when it names none; `element`
/// is how a refusal names the element.
///
/// The name is the one a Cargo feature takes in kebab case, `[a-z][a-z0-9-]*`,
/// because the Rust codec gates the arm on `#[cfg(feature = "<name>")]` and the
/// C codec on the macro spelled from it (`SCE_FEATURE_<NAME>`, `-` read as
/// `_`): a name outside that grammar is either no Cargo feature or two names
/// that spell one macro. The XSD states the same pattern and refuses such a
/// name first where it runs; this is the rule a build without the `xsd`
/// feature (the browser build) holds a document to.
fn read_build_feature(
    node: &roxmltree::Node,
    doc_name: &str,
    element: String,
) -> Result<Option<String>, Located<ForgeError>> {
    let Some(feature) = node.attribute("feature") else {
        return Ok(None);
    };
    if !is_feature_name(feature) {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element,
                attr: "feature".into(),
                value: feature.to_string(),
                rule: "a build feature name in Cargo's kebab case: a lowercase ASCII letter, \
                       then lowercase ASCII letters, digits and `-`"
                    .into(),
            },
        ));
    }
    Ok(Some(feature.to_string()))
}

/// What a build without the feature an `<sce:arm>` or the `<sce:default>`
/// names does with its tag (`unbuilt="refuse|cross"`, docs/adr/0072,
/// amendment of 2026-12-15): `true` where it crosses the arm, `false` where it
/// refuses the tag, the default. `feature` is the feature the element names;
/// `unbuilt` says what a build without it does, so it is refused on an element
/// that names none. `element` is how a refusal names the element.
fn read_unbuilt(
    node: &roxmltree::Node,
    doc_name: &str,
    element: String,
    feature: Option<&str>,
) -> Result<bool, Located<ForgeError>> {
    let Some(unbuilt) = node.attribute("unbuilt") else {
        return Ok(false);
    };
    let crosses = match unbuilt {
        "refuse" => false,
        "cross" => true,
        other => {
            return Err(located(
                node,
                doc_name,
                ValidationError::InvalidAttribute {
                    element,
                    attr: "unbuilt".into(),
                    value: other.to_string(),
                    allowed: vec!["refuse".into(), "cross".into()],
                },
            ));
        }
    };
    if feature.is_none() {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element,
                attr: "unbuilt".into(),
                value: unbuilt.to_string(),
                rule: "says what a build without the element's feature does with its tag, and the \
                       element names no feature"
                    .into(),
            },
        ));
    }
    Ok(crosses)
}

/// The build feature a field of a gated arm names (`feature="<name>"`,
/// docs/adr/0201), or `None` when it names none: the attribute and the grammar
/// of [`read_build_feature`], read on an SCE element (`<sce:field>`,
/// `<sce:embed>`, `<sce:repeat>`, `<sce:tlv-chain>`, `<sce:flags>`), whose
/// attributes are unqualified. On a `<data>` field, a W3C element, an
/// unqualified attribute is no SCE attribute, so none is read there. Which
/// fields may name one is the codec's rule, judged once the field list is
/// whole ([`validate_codec_group_feature`]).
fn read_field_feature(
    node: &roxmltree::Node,
    doc_name: &str,
    id: &str,
) -> Result<Option<String>, Located<ForgeError>> {
    if node.tag_name().namespace() != Some(SCE_NAMESPACE) {
        return Ok(None);
    }
    read_build_feature(node, doc_name, format!("codec field '{id}'"))
}

/// docs/adr/0201: the one shape a codec's build feature takes on its fields.
/// The fields one gate holds set are an arm a build may leave out, so every
/// field `feature="<name>"` names:
///
/// - is gated by one positive test of a flag the codec reads or is given (a
///   local carrier's flag or a flag input), the same test for every field
///   that names the feature, and the codec names one feature;
/// - stands beside an arm the gate's negation holds, which every build keeps;
/// - is measured by a field of its own arm, and nothing outside the arm reads
///   it (as a length, a count, a flags carrier, a chain or a variant's tag).
///
/// Every field that test gates names the feature, and the codec's variant
/// arms name none (docs/adr/0072 is the other place a feature is written).
/// Each other shape is refused as `codec/group-feature-shape`, naming the
/// field and the rule it breaks.
fn validate_codec_group_feature(
    fields: &[CodecField],
    variant: Option<&CodecVariant>,
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    let Some(named) = fields.iter().find(|f| f.feature.is_some()) else {
        return Ok(());
    };
    let feature = named.feature.clone().unwrap_or_default();
    let refuse = |field: &CodecField, reason: String| {
        located(
            &field_element(datamodel, &field.id),
            label.diagnostic_label,
            ValidationError::CodecGroupFeatureShape {
                codec: label.identifier.to_string(),
                field: field.id.clone(),
                feature: feature.clone(),
                reason,
            },
        )
    };
    let Some(gate) = named.present_if.as_ref() else {
        return Err(refuse(
            named,
            "the field is not gated by sce:present-if, so it is in every frame and \
             no build can leave it out"
                .into(),
        ));
    };
    if gate.negate || gate.or_with.is_some() || matches!(gate.scope, PresentIfScope::Chain) {
        return Err(refuse(
            named,
            "its gate is not one positive test of a flag the codec reads or is \
             given (a carrier's flag or a flag input): a negated, or-ed or \
             chain-entry gate names no single arm a build can leave out"
                .into(),
        ));
    }
    for field in fields {
        match field.feature.as_deref() {
            Some(other) if other != feature => {
                return Err(refuse(
                    field,
                    format!(
                        "the field names the build feature '{other}' too; a codec \
                         names one build feature, on the one arm its gate holds set"
                    ),
                ));
            }
            Some(_) if field.present_if.as_ref() != Some(gate) => {
                return Err(refuse(
                    field,
                    format!(
                        "the field is not gated by the same test as '{}', which names \
                         the feature too; every field that names it is a field of the \
                         one arm that test holds set",
                        named.id
                    ),
                ));
            }
            None if field.present_if.as_ref() == Some(gate) => {
                return Err(refuse(
                    field,
                    format!(
                        "the field is gated by the same test as '{}', which names the \
                         feature, and names none itself; every field of the arm a build \
                         leaves out names the feature",
                        named.id
                    ),
                ));
            }
            _ => {}
        }
    }
    let negation = PresentIfPredicate {
        negate: true,
        ..gate.clone()
    };
    if !fields
        .iter()
        .any(|f| f.present_if.as_ref() == Some(&negation))
    {
        return Err(refuse(
            named,
            "no field is gated by the negation of its gate, so the gate has no other \
             arm: a build without the feature keeps the arm the gate holds clear, and \
             the codec declares none"
                .into(),
        ));
    }
    if variant.is_some_and(|v| {
        v.arms.iter().any(|a| a.feature.is_some())
            || v.default_arm.as_ref().is_some_and(|a| a.feature.is_some())
    }) {
        return Err(refuse(
            named,
            "the codec's variant arms name build features too; a codec leaves out \
             a gated arm or variant arms, not both"
                .into(),
        ));
    }
    let in_arm = |id: &str| {
        fields
            .iter()
            .any(|f| f.id == id && f.feature.as_deref() == Some(feature.as_str()))
    };
    // The variant every build holds is chosen by its tag.
    if let Some(tag) = variant
        .and_then(|v| v.tag_field.as_deref())
        .filter(|tag| in_arm(tag))
    {
        let field = fields.iter().find(|f| f.id == tag).unwrap_or(named);
        return Err(refuse(
            field,
            "the codec's <sce:variant> is chosen by it, and every build holds the \
             variant"
                .into(),
        ));
    }
    for field in fields {
        let arm_field = field.feature.is_some();
        // What the field reads of its siblings: the length or count it is
        // measured by, the carrier of its gate, and the chain a gate looks in.
        let mut reads: Vec<&str> = Vec::new();
        if let Some(length) = field.length_field() {
            reads.push(length.split('.').next().unwrap_or(length));
        }
        if let BitSize::Repeat {
            count_ref: CountRef::LengthField(count),
        } = &field.bit_size
        {
            reads.push(count.as_str());
        }
        if let Some(length) = field.embed_length_from.as_deref() {
            reads.push(length);
        }
        let mut test = field.present_if.as_ref();
        while let Some(p) = test {
            if !matches!(p.scope, PresentIfScope::Input) {
                reads.push(p.field_id.as_str());
            }
            test = p.or_with.as_deref();
        }
        for read in reads {
            if !arm_field && in_arm(read) {
                return Err(refuse(
                    field,
                    format!(
                        "the field reads '{read}', a field of the arm a build without \
                         the feature leaves out, and every build holds the field"
                    ),
                ));
            }
        }
        if arm_field {
            continue;
        }
        // A field every build holds that measures a field of the arm would
        // measure nothing in a build without it.
        let measures_arm = fields.iter().any(|f| {
            f.feature.is_some()
                && (f.length_field().map(|l| l.split('.').next().unwrap_or(l))
                    == Some(field.id.as_str())
                    || matches!(&f.bit_size, BitSize::Repeat { count_ref: CountRef::LengthField(c) } if *c == field.id)
                    || f.embed_length_from.as_deref() == Some(field.id.as_str()))
        });
        if measures_arm {
            return Err(refuse(
                field,
                "the field measures a field of the arm a build without the feature \
                 leaves out, and every build holds it; gate it into that arm and name \
                 the feature on it"
                    .into(),
            ));
        }
    }
    Ok(())
}

/// Whether `name` is in the grammar of [`read_build_feature`]:
/// `[a-z][a-z0-9-]*`.
fn is_feature_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Unified codec field parser — works for both `<data>` and `<sce:field>` elements.
///
/// Public so the statechart parser can reuse it for inline codec
/// extraction; takes `doc_name` so every raise anchors at the field's
/// own node line. Callers that don't have a meaningful document name
/// (e.g. inline-codec extraction inside the statechart parser) may
/// pass a label like `"<inline codec>"`.
pub fn parse_codec_field_from_node(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<CodecField, Located<ForgeError>> {
    let id = node
        .attribute("id")
        .ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::MissingAttribute {
                    element: "Codec field".into(),
                    attr: "id".into(),
                },
            )
        })?
        .to_string();

    let sce_type_str = sce_attr(node, "type").unwrap_or_else(|| "uint8".to_string());
    let sce_type = read_type_attr(
        node,
        doc_name,
        TypeGrammar::ScalarOrEnumRef,
        format!("field '{id}'"),
        "sce:type",
        &sce_type_str,
    )?;

    let byte_offset_str = sce_attr(node, "byte").ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::MissingAttribute {
                element: format!("Codec field '{id}'"),
                attr: "sce:byte".into(),
            },
        )
    })?;
    let byte_offset = parse_int(&byte_offset_str).ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::NumericParse {
                element: format!("field '{id}'"),
                attr: "sce:byte".into(),
                value: byte_offset_str.clone(),
                detail: "expected integer".into(),
            },
        )
    })?;

    let bit_offset = sce_attr(node, "bit-offset").and_then(|s| parse_int(&s));

    let bs = sce_attr(node, "bit-size").ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::MissingAttribute {
                element: format!("Codec field '{id}'"),
                attr: "sce:bit-size".into(),
            },
        )
    })?;
    // The size itself is read once the attributes that adjust a length are
    // judged, since a `length-ref` size holds the field its length is read
    // from.
    let length_ref = bs == "length-ref";

    let endian = sce_attr(node, "endian").and_then(|s| Endian::from_attr(&s));
    // A variable-length field's bound is the protocol's, stated where the
    // protocol states one: it is part of the field's type, every backend's
    // decode refuses a length past it, and storage is sized from it unless a
    // deployment gives a capacity (docs/adr/0077 §1, §7). A field with no
    // `sce:max-size` is bounded by the width of the field that carries its
    // length, or, for a `tail`, by nothing; what cannot hold such a field
    // refuses it by name.
    //
    // `sce:max-size="name=N"` names the bound for the deployment (docs/adr/0077,
    // section 8): the number a build gives the name is the bound every analysis
    // and every generator reads.
    let written_size = sce_attr(node, "max-size");
    let (max_size, max_size_limit) = match named_bound(
        node,
        doc_name,
        &format!("Codec field '{id}'"),
        "sce:max-size",
        written_size.as_deref(),
    )? {
        Some(named) => held_bound(named),
        None => (written_size.as_deref().and_then(parse_int), None),
    };
    let length_field = sce_attr(node, "length-field");

    // RFC §synth-5-B — `sce:length-arith="+1"|"-1"` arithmetic
    // offset on the length sibling's value. v1 grammar restricts to
    // `±1` (parser rejects 0 and `|x| > 1`); widening defers to a
    // reachable consumer. Standalone `length-arith` without
    // `length-field` is rejected (the offset has no source to apply to).
    let length_arith = match sce_attr(node, "length-arith") {
        None => None,
        Some(raw) => {
            let trimmed = raw.trim();
            // Accept `+1`, `-1`, `1`. Reject everything else.
            let n: i32 = match trimmed {
                "+1" | "1" => 1,
                "-1" => -1,
                _ => {
                    return Err(located(
                        node,
                        doc_name,
                        // The offset is limited to ±1; a wider one waits
                        // for a consumer that needs it.
                        ValidationError::InvalidAttribute {
                            element: format!("Codec field '{id}'"),
                            attr: "sce:length-arith".into(),
                            value: raw.clone(),
                            allowed: vec!["+1".into(), "-1".into()],
                        },
                    ));
                }
            };
            if length_field.is_none() {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: format!("Codec field '{id}'"),
                        attr: "sce:length-arith".into(),
                        value: raw.clone(),
                        rule: "sce:length-arith requires sce:length-field \
                                   (the offset has no source to apply to)"
                            .into(),
                    },
                ));
            }
            if !length_ref {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: format!("Codec field '{id}'"),
                        attr: "sce:length-arith".into(),
                        value: raw.clone(),
                        rule: "sce:length-arith requires sce:bit-size=\"length-ref\" \
                                   (the offset adjusts the byte count read from the \
                                   referenced sibling)"
                            .into(),
                    },
                ));
            }
            Some(n)
        }
    };

    // A `length-ref` field's size is the field `sce:length-field` names, and
    // no other size names one: the model holds the name inside the size, so a
    // length-ref field that names none is refused here, by `validate`,
    // `check` and `generate` alike, and a name beside any other size, which
    // would be read by nothing, is refused too.
    if let (Some(raw), false) = (&length_field, length_ref) {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("Codec field '{id}'"),
                attr: "sce:length-field".into(),
                value: raw.clone(),
                rule: format!(
                    "sce:length-field names the field a sce:bit-size=\"length-ref\" field \
                     reads its length from; a field of sce:bit-size=\"{bs}\" reads its size \
                     from no other field"
                ),
            },
        ));
    }
    let bit_size = match bs.as_str() {
        "tail" => BitSize::Tail,
        "length-ref" => BitSize::LengthRef {
            length_field: length_field.ok_or_else(|| {
                located(
                    node,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: format!("Codec field '{id}'"),
                        attr: "sce:length-field".into(),
                    },
                )
            })?,
        },
        "vle" => {
            // VLE bit-size pairs with the value type to derive the
            // continuation-chain cap (RFC §synth-5-B Appendix B). Only
            // unsigned ints are valid carriers; item B1 ships u16/u32/u64.
            let width_bits = match sce_type {
                SceType::Uint16 => 16,
                SceType::Uint32 => 32,
                SceType::Uint64 => 64,
                _ => {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: format!("field '{id}'"),
                            attr: "sce:bit-size".into(),
                            value: "vle".into(),
                            rule: "vle requires sce:type ∈ {uint16, uint32, uint64}".into(),
                        },
                    ));
                }
            };
            BitSize::Vle { width_bits }
        }
        "quic-varint" => {
            // A QUIC variable-length integer (RFC 9000 §16) is held in an
            // unsigned type, whose width bounds the value a decode accepts
            // (docs/adr/0198); a type of another kind is refused as `vle`
            // refuses one.
            let width_bits = match sce_type {
                SceType::Uint8 => 8,
                SceType::Uint16 => 16,
                SceType::Uint32 => 32,
                SceType::Uint64 => 64,
                _ => {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: format!("field '{id}'"),
                            attr: "sce:bit-size".into(),
                            value: "quic-varint".into(),
                            rule: "quic-varint requires sce:type ∈ {uint8, uint16, uint32, uint64}"
                                .into(),
                        },
                    ));
                }
            };
            BitSize::QuicVarint { width_bits }
        }
        _ => {
            let n = parse_int(&bs).ok_or_else(|| {
                located(
                    node,
                    doc_name,
                    ValidationError::NumericParse {
                        element: format!("field '{id}'"),
                        attr: "sce:bit-size".into(),
                        value: bs.clone(),
                        detail: "expected integer, 'tail', 'length-ref', 'vle', or 'quic-varint'"
                            .into(),
                    },
                )
            })?;
            BitSize::Fixed { bits: n }
        }
    };

    // RFC §synth-5-B present-if primitive — accept the attribute and
    // parse the v1 grammar `<field_id>.<flag_name>` here, but defer
    // the cross-field forward-reference and flags-carrier-existence
    // checks to the codec-level pass where the full field set is
    // known. This keeps `parse_codec_field_from_node` reusable for
    // both `<sce:field>` and `<sce:flags>` (where the carrier itself
    // can never carry a present-if attribute, and the v1 grammar
    // would error on an empty / malformed predicate at attribute
    // read time).
    let present_if = match sce_attr(node, "present-if") {
        None => None,
        Some(raw) => Some(parse_present_if_predicate(&raw, node, doc_name, &id)?),
    };
    let feature = read_field_feature(node, doc_name, &id)?;

    // RFC §synth-5-B B3 DMA alignment primitive — `sce:dma-burst-align="N"`
    // declares this field's encoded-buffer offset is constrained to an
    // N-byte boundary. v1 attribute-text-level validation: must parse
    // as positive integer and N must be a power of 2 (typical: 16 / 32
    // / 64; reject 0 / 3 / 5). Cross-field validation
    // (`codec/dma-alignment-unsatisfiable` — preceding field non-fixed)
    // runs in `validate_codec_dma_alignment` after the field list is
    // assembled.
    let dma_burst_align = match sce_attr(node, "dma-burst-align") {
        None => None,
        Some(raw) => {
            let n = parse_int(&raw).ok_or_else(|| {
                located(
                    node,
                    doc_name,
                    ValidationError::NumericParse {
                        element: format!("Codec field '{id}'"),
                        attr: "sce:dma-burst-align".into(),
                        value: raw.clone(),
                        detail: "expected positive integer".into(),
                    },
                )
            })?;
            if n == 0 || (n & (n - 1)) != 0 {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: format!("Codec field '{id}'"),
                        attr: "sce:dma-burst-align".into(),
                        value: raw.clone(),
                        rule: "positive power-of-2 integer (e.g. 16, 32, 64)".into(),
                    },
                ));
            }
            Some(n)
        }
    };

    // RFC §synth-5-B — `sce:type="string"` v1 surface:
    // requires `sce:bit-size="length-ref"` (UTF-8 text is length-
    // prefixed; tail / fixed-bit / vle defer until a consumer
    // surfaces). The present-if ban on string fields is lifted —
    // zenoh-pico `_z_wireexpr_encode` (message.c:115-125) gates the
    // suffix UTF-8 string on the caller's per-MID header N flag
    // (`has_suffix` external bool), and `codec_zenoh_wireexpr`
    // (parent-scope body) + `codec_present_if_string` (local-scope
    // primitive demo) author this surface. The codegen helpers
    // `present_if_decode_string_length_ref` /
    // `present_if_encode_string_length_ref` (generator.rs:4488 +
    // 5243) already cover the gated-String emit path and dispatch
    // automatically via `field.is_string()`. Mirror zenoh-pico
    // `_z_string_encode/decode` (codec.c:324-343).
    if matches!(sce_type, SceType::String) && !matches!(bit_size, BitSize::LengthRef { .. }) {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("Codec field '{id}'"),
                attr: "sce:bit-size".into(),
                value: bit_size.as_attr(),
                rule: "sce:type=\"string\" requires sce:bit-size=\"length-ref\" \
                           (UTF-8 text is length-prefixed; tail / fixed-bit / vle \
                           shapes defer until a consumer surfaces)"
                    .into(),
            },
        ));
    }

    // Physical-quantity surface — quantity annotation on the plain
    // codec field. The dedicated `<sce:repeat>` / `<sce:tlv-chain>` /
    // `<sce:embed>` shapes don't carry quantity (their wire-level
    // representation is byte-stream or list, not a scalar physical
    // value), so only this primary `<sce:field>` parser wires it.
    let quantity = parse_quantity_attrs(node, doc_name, &format!("codec field '{id}'"), &sce_type)?;

    // docs/adr/0100 §3: `sce:fixed` states the one value the frame holds in
    // the field. Whether an enum declares the value is judged where the
    // codec's imports are known (`refuse_fixed_value_no_variant_declares`).
    let fixed_attr = sce_attr(node, "fixed");
    // What says a gated field is in a frame is the member the value holds it
    // in (docs/adr/0058 §1), and a fixed field has none: nothing would say
    // whether the frame holds it.
    if let (Some(raw), Some(_)) = (&fixed_attr, &present_if) {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("Codec field '{id}'"),
                attr: "sce:fixed".into(),
                value: raw.clone(),
                rule: "a fixed field is in every frame of its codec: the member a value holds \
                       a gated field in says whether the frame holds it, and a fixed field \
                       has no member; state sce:present-if or sce:fixed, not both"
                    .into(),
            },
        ));
    }
    let fixed = match &fixed_attr {
        None => None,
        Some(raw) => Some(read_field_fixed(
            node,
            doc_name,
            &id,
            raw,
            &sce_type,
            &bit_size,
            quantity.is_some(),
        )?),
    };
    let fixed_text = fixed_attr
        .map(|raw| raw.trim().to_string())
        .unwrap_or_default();

    Ok(CodecField {
        id,
        line: Some(row_of(node)),
        sce_type,
        byte_offset,
        bit_offset,
        bit_size,
        endian,
        max_size,
        max_size_limit,
        max_size_at_build: false,
        max_count_limit: None,
        max_depth_limit: None,
        flags: Vec::new(),
        present_if,
        feature,
        // RFC §synth-5-B B2/B3: `<sce:field>` carriers never hold a body
        // alias — only the dedicated `<sce:repeat>` /
        // `<sce:tlv-chain>` elements set these. Plain fields keep
        // them None.
        repeat_body_alias: None,
        max_count: None,
        tlv_chain_body_alias: None,
        dma_burst_align,
        length_arith,
        embed_body_alias: None,
        embed_length_from: None,
        quantity,
        fixed,
        fixed_text,
        capacity: None,
    })
}

/// The value `sce:fixed="<raw>"` fixes the field `id` to (docs/adr/0100 §3):
/// a number the field's bits hold, stated of a field whose type is an unsigned
/// integer or an enum and whose size is a number of bits or `vle`. Such a
/// field has no member on any backend, so it takes no physical quantity, which
/// is an accessor of a member (`has_quantity`).
fn read_field_fixed(
    node: &roxmltree::Node,
    doc_name: &str,
    id: &str,
    raw: &str,
    sce_type: &SceType,
    bit_size: &BitSize,
    has_quantity: bool,
) -> Result<u64, Located<ForgeError>> {
    let refuse = |rule: String| {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("Codec field '{id}'"),
                attr: "sce:fixed".into(),
                value: raw.to_string(),
                rule,
            },
        )
    };
    let value = parse_int_u64(raw).ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::NumericParse {
                element: format!("Codec field '{id}'"),
                attr: "sce:fixed".into(),
                value: raw.to_string(),
                detail: "expected non-negative integer (decimal or 0x-hex)".into(),
            },
        )
    })?;
    if !(sce_type.is_unsigned() || matches!(sce_type, SceType::Enum(_))) {
        return Err(refuse(format!(
            "a fixed value is a number the frame holds, so the field's type is an unsigned \
             integer or an enum, not `{}`",
            sce_type.as_attr()
        )));
    }
    let bits = match bit_size {
        BitSize::Fixed { bits } => *bits,
        BitSize::Vle { width_bits } => *width_bits,
        other => {
            return Err(refuse(format!(
                "a fixed value is stated of a field of a number of bits or of \
                 sce:bit-size=\"vle\", not of sce:bit-size=\"{}\"",
                other.as_attr()
            )));
        }
    };
    if bits < 64 && value >> bits != 0 {
        return Err(refuse(format!(
            "the value must fit the field's {bits} bits (max={:#x})",
            (1u64 << bits) - 1
        )));
    }
    if has_quantity {
        return Err(refuse(
            "a fixed field has no member on any backend, so no physical accessor reads it; \
             state sce:quantity or sce:fixed, not both"
                .into(),
        ));
    }
    Ok(value)
}

/// RFC §synth-5-B present-if predicate grammar (Local / Parent / negated /
/// flag-input forms).
///
/// Six forms in v1:
///   - `<field_id>.<flag_name>` (Local positive) — `field_id`
///     names a flags-bearing sibling field declared earlier in the
///     same codec; predicate fires when the bit is set.
///   - `!<field_id>.<flag_name>` (Local negative) — same
///     carrier, predicate fires when the bit is *clear*.
///   - `parent.<flag_name>` (Parent positive) — the literal
///     `parent` keyword references the codec's declared
///     `<sce:requires-parent-flags>` block; predicate fires when the
///     bit is set.
///   - `!parent.<flag_name>` (Parent negative) — fires when
///     the parent flag bit is clear. Required for Zenoh OpenSyn body
///     where cookie is present iff parent.A is NOT set.
///   - `<name>` (Input positive) — bare name (no dot)
///     resolves to a declared `<sce:flag-input name="<name>">` on the
///     codec itself; predicate fires when the input value is non-zero
///     (single-bit envelope for v1 width=1).
///   - `!<name>` (Input negative) — same input,
///     predicate fires when the input is zero. Mirrors the
///     Local/Parent negative shape.
///   - `<chain_id>.has(<value>)` and its `!` negation (Chain) — `chain_id`
///     names a `<sce:tlv-chain>` declared earlier in the same codec;
///     the predicate fires when one of the entries it decoded has the
///     identifier `value` (decimal, `0x` or `0b`). Which part of an entry
///     is its identifier is the chain's `entry-id`, checked in
///     [`validate_codec_present_if_predicates`].
///
/// `field_id` is empty when scope = Parent or Input (carrier is
/// implicit — the codec's RPF block for Parent; the codec's flag-input
/// declaration for Input).
///
/// Both halves match the SCE attribute name shape (alphanumeric +
/// `_`, non-empty). Conjunction (`flag1 && flag2`) and equality
/// (`field == value`) defer to a later B-stage. Disjunction
/// (`a.X || b.Y || ...`) lifted by the disjunction-chain extension — each `||`-
/// separated clause is itself one of the four single-clause forms
/// (each can independently carry a leading `!`). Outer negation
/// `!(a || b)` defers to a future RFC stage.
fn parse_present_if_predicate(
    raw: &str,
    node: &roxmltree::Node,
    doc_name: &str,
    field_id: &str,
) -> Result<PresentIfPredicate, Located<ForgeError>> {
    let trimmed = raw.trim();
    // A parenthesised group, negated or not, is a refusal in its own right.
    // It is judged on the whole attribute before anything is split on `||`:
    // split first, and the refusal is about a fragment of what the author
    // wrote (`' ext.has(2))'`) and not about the group they wrote. Looking at
    // every `||`-separated clause once, here, also means the recursion below
    // only ever sees text this check has passed.
    let opens_group = trimmed.split("||").any(|clause| {
        let clause = clause.trim();
        clause
            .strip_prefix('!')
            .unwrap_or(clause)
            .trim_start()
            .starts_with('(')
    });
    if opens_group {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("field '{field_id}'"),
                attr: "sce:present-if".into(),
                value: raw.to_string(),
                rule: "a parenthesised group is not part of this grammar: '!' \
                       negates one clause, and there is no '&&' to spell \
                       '!(<clause> || <clause>)' as '!<clause> && !<clause>'. \
                       When the group lists several spellings of one chain \
                       identifier, declare the chain's entry-id-except instead \
                       and test the one identifier"
                    .into(),
            },
        ));
    }
    let invalid = || {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("field '{field_id}'"),
                attr: "sce:present-if".into(),
                value: raw.to_string(),
                rule: "one of '<field_id>.<flag_name>' / \
                           '!<field_id>.<flag_name>' / 'parent.<flag_name>' / \
                           '!parent.<flag_name>' / '<chain_id>.has(<value>)' / \
                           '!<chain_id>.has(<value>)' / disjunction \
                           '<clause> || <clause> [|| ...]' where each \
                           clause is one of the single forms (Y3 \
                           atomic 2b-ii); both halves are non-empty \
                           identifiers and <value> is an unsigned integer \
                           (decimal, 0x or 0b); conjunction and equality \
                           defer to a later RFC §5.B stage; outer negation \
                           '!(<chain>)' defers to a future stage"
                    .into(),
            },
        )
    };
    // RFC §synth-5-B disjunction chains: split on `||` first so the leading-`!`
    // negation applies to each clause independently. v1 disjunction
    // grammar binds `||` looser than the per-clause `!` and `.` (matches
    // C/Python/Rust precedence), so `!a.X || b.Y` parses as
    // `(!a.X) || (b.Y)`. Recursion handles 3-clause chains (`a || b || c`)
    // by parsing the head and re-entering on the remainder.
    let (head_raw, tail_raw_opt) = match trimmed.split_once("||") {
        Some((h, t)) => (h, Some(t)),
        None => (trimmed, None),
    };
    let head_trim = head_raw.trim();
    if head_trim.is_empty() {
        return Err(invalid());
    }
    // Negation: optional leading `!` (per-clause).
    let (negate, body) = match head_trim.strip_prefix('!') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, head_trim),
    };
    let is_ident = crate::scxml_identifier::is_code_identifier;
    // Flag-input bare-name form (Input scope) — when the clause has
    // no dot, treat the whole body as the leaf-declared flag-input name.
    // Cross-codec carrier/bit-position assertions live on the parent's
    // `<sce:flag-bind>` directive, so this leaf-side form references only
    // a name in the codec's own scope.
    let (lhs, rhs) = match body.split_once('.') {
        Some((l, r)) => (l.trim(), r.trim()),
        None => {
            let name = body.trim();
            if !is_ident(name) {
                return Err(invalid());
            }
            let or_with_input = match tail_raw_opt {
                Some(tail) => {
                    let tail_pred = parse_present_if_predicate(tail, node, doc_name, field_id)?;
                    Some(Box::new(tail_pred))
                }
                None => None,
            };
            return Ok(PresentIfPredicate {
                scope: PresentIfScope::Input,
                field_id: String::new(),
                flag_name: name.to_string(),
                entry_id: None,
                entry_id_text: String::new(),
                negate,
                or_with: or_with_input,
            });
        }
    };
    if lhs.is_empty() || rhs.is_empty() {
        return Err(invalid());
    }
    // Recurse on the tail when present so 3+-clause chains compose
    // (`a || b || c` parses as `a || (b || c)`).
    let or_with = match tail_raw_opt {
        Some(tail) => {
            let tail_pred = parse_present_if_predicate(tail, node, doc_name, field_id)?;
            Some(Box::new(tail_pred))
        }
        None => None,
    };
    // Chain-membership form `<chain_id>.has(<value>)`. The right-hand side
    // is a call, not an identifier, so it is recognised before the
    // identifier check below would refuse it. The value is read in the
    // grammar every integer attribute shares, and kept as the author wrote
    // it for the pseudocode surface.
    if let Some(argument) = rhs.strip_prefix("has(").and_then(|r| r.strip_suffix(')')) {
        let argument = argument.trim();
        let Some(entry_id) = parse_int_u64(argument) else {
            return Err(invalid());
        };
        if !is_ident(lhs) {
            return Err(invalid());
        }
        return Ok(PresentIfPredicate {
            scope: PresentIfScope::Chain,
            field_id: lhs.to_string(),
            flag_name: String::new(),
            entry_id: Some(entry_id),
            entry_id_text: argument.to_string(),
            negate,
            or_with,
        });
    }
    if !is_ident(lhs) || !is_ident(rhs) {
        return Err(invalid());
    }
    Ok(PresentIfPredicate {
        scope: PresentIfScope::Local,
        field_id: lhs.to_string(),
        flag_name: rhs.to_string(),
        entry_id: None,
        entry_id_text: String::new(),
        negate,
        or_with,
    })
}

/// RFC §synth-5-B flags primitive — parse `<sce:flags id=... sce:type=...
/// sce:byte=... sce:bit-size=N>` with `<sce:flag name="X" bit="N"/>`
/// child decls. Reuses [`parse_codec_field_from_node`] for the carrier
/// field (same byte-layout attrs as a plain `<sce:field>`), then walks
/// `<sce:flag>` children. Validates: carrier type is unsigned-int (so
/// shift / mask have well-defined wire semantics), each `bit=` lies
/// within the carrier's bit width, and flag names are unique within
/// the container.
fn parse_codec_flags_from_node(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<CodecField, Located<ForgeError>> {
    let mut field = parse_codec_field_from_node(node, doc_name)?;

    // Reject signed / float / bool / string / bytes carriers — bit
    // accessors would have undefined semantics under shift / mask.
    if !field.sce_type.is_unsigned() {
        return Err(located(
            node,
            doc_name,
            ValidationError::InvalidAttribute {
                element: format!("<sce:flags id='{}'>", field.id),
                attr: "sce:type".into(),
                value: field.sce_type.as_attr(),
                allowed: SceType::scalar_attr_names_where(SceType::is_unsigned),
            },
        ));
    }

    // Reject present-if on a flags carrier — a carrier that is itself
    // gated cannot serve as the LHS of another field's present-if
    // (the flag bit it carries is unreadable when the carrier is
    // absent). v1 forbids this composition; later stages can lift
    // the restriction when a reachable consumer surfaces.
    if field.present_if.is_some() {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("<sce:flags id='{}'>", field.id),
                attr: "sce:present-if".into(),
                value: "<predicate>".into(),
                rule: "<sce:flags> carriers cannot themselves be \
                           gated by present-if (the bit they carry would \
                           be unreadable when the carrier is absent)"
                    .into(),
            },
        ));
    }

    // docs/adr/0100 §3: a carrier's bits are its flags', so a constant of them
    // is stated flag by flag, where each flag's width holds it.
    if field.fixed.is_some() {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("<sce:flags id='{}'>", field.id),
                attr: "sce:fixed".into(),
                value: field.fixed_text.clone(),
                rule: "a carrier of named flags is fixed flag by flag: write fixed=\"...\" on \
                       each <sce:flag> whose bits the frame always holds"
                    .into(),
            },
        ));
    }

    let bit_width = field.sce_type.int_bit_width().expect("unsigned ⇒ Some");

    let mut seen_names: std::collections::BTreeSet<String> = Default::default();
    // Track which bits within the carrier are already claimed so
    // overlapping bit-ranges (multi-bit) are rejected with a
    // precise repair hint.
    let mut occupied: u64 = 0;
    let mut flag_defs: Vec<FlagDef> = Vec::new();
    // Every child is judged below: a `<sce:flag>` or a refusal.
    read_ledger::closed(node);
    for child in node.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(SCE_NAMESPACE) || child.tag_name().name() != "flag"
        {
            return Err(unexpected_child(
                &child,
                doc_name,
                format!("<sce:flags id='{}'>", field.id),
                &["flag"],
            ));
        }
        let name = child
            .attribute("name")
            .ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: "<sce:flag>".into(),
                        attr: "name".into(),
                    },
                )
            })?
            .to_string();
        if !seen_names.insert(name.clone()) {
            return Err(located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag> in <sce:flags id='{}'>", field.id),
                    attr: "name".into(),
                    value: name.clone(),
                    rule: "unique within parent <sce:flags>".into(),
                },
            ));
        }
        let bit_str = child.attribute("bit").ok_or_else(|| {
            located(
                &child,
                doc_name,
                ValidationError::MissingAttribute {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "bit".into(),
                },
            )
        })?;
        let bit = parse_int(bit_str).ok_or_else(|| {
            located(
                &child,
                doc_name,
                ValidationError::NumericParse {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "bit".into(),
                    value: bit_str.to_string(),
                    detail: "expected non-negative integer".into(),
                },
            )
        })?;
        // RFC §synth-5-B multi-bit accessor: optional `width="W"`
        // attribute (defaults to 1 for single-bit back-compat).
        // `bit + width <= carrier_int_bit_width` so the named range
        // stays within the carrier's natural width.
        let width = match child.attribute("width") {
            None => 1u32,
            Some(s) => parse_int(s).ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::NumericParse {
                        element: format!("<sce:flag name='{name}'>"),
                        attr: "width".into(),
                        value: s.to_string(),
                        detail: "expected positive integer".into(),
                    },
                )
            })?,
        };
        if width == 0 {
            return Err(located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "width".into(),
                    value: width.to_string(),
                    rule: format!("1..={bit_width} (carrier is {bit_width}-bit)"),
                },
            ));
        }
        if bit >= bit_width {
            return Err(located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "bit".into(),
                    value: bit.to_string(),
                    rule: format!("0..{bit_width} (carrier is {bit_width}-bit)"),
                },
            ));
        }
        if bit + width > bit_width {
            return Err(located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "width".into(),
                    value: width.to_string(),
                    rule: format!("bit({bit}) + width <= {bit_width} (carrier is {bit_width}-bit)"),
                },
            ));
        }
        // Build the bit-range mask in the carrier's natural width and
        // reject if any bit overlaps a previously-declared sibling.
        let range_mask: u64 = ((1u64 << width) - 1) << bit;
        if occupied & range_mask != 0 {
            return Err(located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:flag name='{name}'>"),
                    attr: "bit".into(),
                    value: format!("{bit}..{}", bit + width),
                    rule: "bit-range disjoint from siblings in same <sce:flags>".into(),
                },
            ));
        }
        occupied |= range_mask;
        // RFC variant-default-uniformity: optional
        // `value="..."` wire-constant baked into the carrier's
        // `Default::default()`. Authors declare this on an inner
        // codec's MID flag so the codec's default instance is
        // wire-valid for its own dispatch tag. Constant must fit
        // the declared bit-range — `(value & ((1 << width) - 1)) ==
        // value` — otherwise the high bits would silently
        // disappear into adjacent flags' ranges. Stored verbatim
        // as `u64`; codegen masks-and-shifts into the carrier at
        // Default-emit time.
        let domain_mask: u64 = if width == 64 {
            u64::MAX
        } else {
            (1u64 << width) - 1
        };
        let value: Option<u64> = match child.attribute("value") {
            None => None,
            Some(s) => {
                let v = parse_int_u64(s).ok_or_else(|| {
                    located(
                        &child,
                        doc_name,
                        ValidationError::NumericParse {
                            element: format!("<sce:flag name='{name}'>"),
                            attr: "value".into(),
                            value: s.to_string(),
                            detail: "expected non-negative integer \
                                     (decimal or 0x-hex)"
                                .into(),
                        },
                    )
                })?;
                if v & !domain_mask != 0 {
                    return Err(located(
                        &child,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: format!("<sce:flag name='{name}'>"),
                            attr: "value".into(),
                            value: s.to_string(),
                            rule: format!(
                                "value must fit the declared bit-range \
                                 (width={width}; max={domain_mask:#x})"
                            ),
                        },
                    ));
                }
                Some(v)
            }
        };
        // docs/adr/0100 §3: `fixed="..."` states the one value the frame
        // holds in the flag, which every encode writes and every decode holds
        // a frame to. It fits the flag's width as `value` does, and is not
        // stated beside it: the two would be two statements of one constant.
        let fixed: Option<u64> = match child.attribute("fixed") {
            None => None,
            Some(s) => {
                let refuse = |rule: String| {
                    located(
                        &child,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: format!("<sce:flag name='{name}'>"),
                            attr: "fixed".into(),
                            value: s.to_string(),
                            rule,
                        },
                    )
                };
                let v = parse_int_u64(s).ok_or_else(|| {
                    located(
                        &child,
                        doc_name,
                        ValidationError::NumericParse {
                            element: format!("<sce:flag name='{name}'>"),
                            attr: "fixed".into(),
                            value: s.to_string(),
                            detail: "expected non-negative integer (decimal or 0x-hex)".into(),
                        },
                    )
                })?;
                if v & !domain_mask != 0 {
                    return Err(refuse(format!(
                        "value must fit the declared bit-range (width={width}; \
                         max={domain_mask:#x})"
                    )));
                }
                if value.is_some() {
                    return Err(refuse(
                        "fixed and value state one constant of the flag twice: fixed is \
                         written by every encode and held by every decode, value seeds the \
                         default alone; keep one"
                            .into(),
                    ));
                }
                Some(v)
            }
        };
        flag_defs.push(FlagDef {
            name,
            bit,
            width,
            value,
            value_text: child
                .attribute("value")
                .map(str::to_string)
                .unwrap_or_default(),
            fixed,
            fixed_text: child
                .attribute("fixed")
                .map(|s| s.trim().to_string())
                .unwrap_or_default(),
            line: Some(row_of(&child)),
        });
    }

    if flag_defs.is_empty() {
        return Err(located(
            node,
            doc_name,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Codec,
                what: format!("<sce:flag> child of <sce:flags id='{}'>", field.id),
            },
        ));
    }

    field.flags = flag_defs;
    Ok(field)
}

/// RFC §synth-5-B B2 repeat primitive — parse `<sce:repeat id="..."
/// type="<imported_alias>" sce:byte="N"
/// (count="<id>" | until-eof="true")
/// [max-count="N"]/>`. Every attribute but `sce:byte` is read
/// unqualified, as the grammar declares it.
///
/// The element produces a `CodecField` whose `bit_size` is
/// [`BitSize::Repeat`] and whose `repeat_body_alias` names the
/// imported codec used for each element. Mutually exclusive
/// `count` / `until-eof` (exactly one required) drives the
/// streaming loop termination strategy.
///
/// `sce:type` does NOT round-trip through [`SceType`] — it carries
/// the imported codec alias verbatim (mirrors `<sce:arm type=...>`).
/// Resolution against `<sce:import>` aliases happens downstream at
/// codegen time when the import set is in scope.
fn parse_codec_repeat_from_node(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<CodecField, Located<ForgeError>> {
    // `id` is unqualified on <sce:repeat> (matches <sce:flags id=...>
    // and <sce:variant tag=...> conventions for SCE-internal attrs).
    let id = node
        .attribute("id")
        .ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::MissingAttribute {
                    element: "<sce:repeat>".into(),
                    attr: "id".into(),
                },
            )
        })?
        .to_string();

    // `type` on <sce:repeat> is the imported codec alias, NOT a
    // primitive sce:sceType — kept unqualified to match <sce:arm
    // type=...>, distinct from the global qualified `sce:type` which
    // restricts to primitive sceType enum values. Stored as
    // `repeat_body_alias`; the parsed CodecField's `sce_type` is a
    // sentinel (SceType::Bytes) since the wire shape is "byte
    // sequence encoding N imported-codec elements" — the host
    // language type (Vec<T> / std::vector<T>) is computed by the
    // generator from the body alias.
    let body_alias = node
        .attribute("type")
        .ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::MissingAttribute {
                    element: format!("<sce:repeat id='{id}'>"),
                    attr: "type".into(),
                },
            )
        })?
        .to_string();

    // `sce:byte` is qualified — same global attribute reused on
    // <sce:field> / <sce:flags> (consistent global usage).
    let byte_offset_str = sce_attr(node, "byte").ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::MissingAttribute {
                element: format!("<sce:repeat id='{id}'>"),
                attr: "sce:byte".into(),
            },
        )
    })?;
    let byte_offset = parse_int(&byte_offset_str).ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::NumericParse {
                element: format!("<sce:repeat id='{id}'>"),
                attr: "sce:byte".into(),
                value: byte_offset_str.clone(),
                detail: "expected integer".into(),
            },
        )
    })?;

    // Mutually exclusive count source: exactly one of count / until-eof,
    // both unqualified (SCE-internal) — the author flips between
    // length-prefix and greedy by editing one attribute.
    if let Some(other) = node
        .attribute("until-eof")
        .filter(|value| !matches!(*value, "true" | "false"))
    {
        return Err(located(
            node,
            doc_name,
            ValidationError::InvalidAttribute {
                element: format!("<sce:repeat id='{id}'>"),
                attr: "until-eof".into(),
                value: other.to_string(),
                allowed: vec!["true".into(), "false".into()],
            },
        ));
    }
    // `until-eof="false"` is written and asserts nothing, so it stands
    // beside `count` as it always has.
    if let Some(refusal) = exactly_one_form(
        node,
        doc_name,
        format!("<sce:repeat id='{id}'>"),
        &[&["count"], &["until-eof"]],
        |a| !(a.name() == "until-eof" && a.value() == "false"),
    ) {
        return Err(refusal);
    }
    // Exactly one form is asserted, so `count` decides which.
    let count_ref = match node.attribute("count") {
        Some(target) => CountRef::LengthField(target.to_string()),
        None => CountRef::UntilEof,
    };

    let (max_count, max_count_limit) = match named_bound(
        node,
        doc_name,
        &format!("<sce:repeat id='{id}'>"),
        "max-count",
        node.attribute("max-count"),
    )? {
        Some(named) => held_bound(named),
        None => (
            read_unsigned_attr(
                node,
                doc_name,
                &format!("<sce:repeat id='{id}'>"),
                ("max-count", false),
                UnsignedInt::NonNegative,
            )?,
            None,
        ),
    };
    // `max-count` is the protocol's bound on the list, stated only where the
    // protocol states one (docs/adr/0077 §7). A list with none and an entry that
    // can take no bytes has no frame that ends its walk, which is refused once
    // the field list is assembled.

    // RFC §synth-5-B — present-if on `<sce:repeat>`.
    // Parses the optional `sce:present-if` attribute identically
    // to `<sce:field>` (`<carrier>.<flag>` Local, `parent.<flag>`
    // Parent, optional `!` negation). Cross-field co-gating with the
    // count source field runs in `validate_codec_repeat_present_if_
    // co_gating` after the field list assembles.
    let present_if = match sce_attr(node, "present-if") {
        None => None,
        Some(raw) => Some(parse_present_if_predicate(&raw, node, doc_name, &id)?),
    };
    let feature = read_field_feature(node, doc_name, &id)?;

    Ok(CodecField {
        id,
        line: Some(row_of(node)),
        // Wire-shape sentinel — the host-language type is derived
        // from `repeat_body_alias` at codegen time. Bytes is the
        // closest primitive (the encoded form is a byte sequence
        // representing concatenated imported-codec encodings).
        sce_type: SceType::Bytes,
        byte_offset,
        bit_offset: None,
        bit_size: BitSize::Repeat { count_ref },
        endian: None,
        max_size: None,
        max_size_limit: None,
        max_size_at_build: false,
        max_count_limit,
        max_depth_limit: None,
        flags: Vec::new(),
        present_if,
        feature,
        repeat_body_alias: Some(body_alias),
        max_count,
        tlv_chain_body_alias: None,
        dma_burst_align: None,
        length_arith: None,
        embed_body_alias: None,
        embed_length_from: None,
        // Repeat fields carry a list of imported-codec entries — no
        // scalar wire value to attach a physical conversion to.
        quantity: None,
        fixed: None,
        fixed_text: String::new(),
        capacity: None,
    })
}

/// Which entries the `<sce:tlv-chain>` `node`, the chain `chain` of the
/// document `doc_name`, admits (docs/adr/0173 decision 5), or `None` where it
/// states nothing of it.
///
/// Admission is one statement, headed by `unknown-mandatory="refuse"`: the
/// entry of an identity the chain does not know is refused where it is marked
/// mandatory. It reads the identity off the chain's `entry-id` and the mark
/// off `mandatory-flag="<carrier>.<flag>"`, so it states both, and each
/// `<sce:known id="..." repeat="last|refuse">` names one identity the chain
/// knows (`repeat` defaults to `last`). `mandatory-flag` or a `<sce:known>`
/// with no `unknown-mandatory` states a part of the admission and not its head,
/// and is refused as one that states the head and not its parts is
/// (`codec/chain-admission-incomplete`); an identity known twice is
/// `codec/chain-known-id-duplicate`. What the flag and the identities are in
/// the entry codec is judged where the import is resolved
/// (`validate_cross_codec_chain_admission`). `place="by-identity"`
/// (docs/adr/0199, D7) is a part of it too, and names each identity's place by
/// its `keep`, so every `<sce:known>` of such a chain names one.
fn parse_tlv_admission(
    node: &roxmltree::Node,
    doc_name: &str,
    chain: &str,
    has_entry_id: bool,
) -> Result<Option<TlvAdmission>, Located<ForgeError>> {
    let element = format!("<sce:tlv-chain id='{chain}'>");
    let codec = node
        .document()
        .root_element()
        .attribute("name")
        .unwrap_or_default()
        .to_string();
    let unknown_mandatory = node.attribute("unknown-mandatory");
    let mandatory_flag = node.attribute("mandatory-flag");
    let reserved_flag = node.attribute("reserved-flag");
    let reserved_value = node.attribute("reserved-value");
    // docs/adr/0199, D7: how the codec's parts hold the chain, `list` the
    // default.
    let place_by_identity = match node.attribute("place").map(str::trim) {
        None | Some("list") => false,
        Some("by-identity") => true,
        Some(other) => {
            return Err(located(
                node,
                doc_name,
                ValidationError::InvalidAttribute {
                    element,
                    attr: "place".into(),
                    value: other.to_string(),
                    allowed: vec!["list".into(), "by-identity".into()],
                },
            ));
        }
    };
    let known_nodes: Vec<roxmltree::Node> = sce_children(node, "known").collect();
    let incomplete = |stated: &str, missing: &str| {
        located(
            node,
            doc_name,
            ValidationError::CodecChainAdmissionIncomplete {
                codec: codec.clone(),
                chain: chain.to_string(),
                stated: stated.to_string(),
                missing: missing.to_string(),
            },
        )
    };
    match unknown_mandatory {
        None => {
            if let Some(flag) = mandatory_flag {
                return Err(incomplete(
                    &format!("mandatory-flag=\"{flag}\""),
                    "unknown-mandatory=\"refuse\"",
                ));
            }
            if !known_nodes.is_empty() {
                return Err(incomplete("<sce:known>", "unknown-mandatory=\"refuse\""));
            }
            // docs/adr/0199, D2: a reserved value is a part of the admission.
            if let Some(flag) = reserved_flag {
                return Err(incomplete(
                    &format!("reserved-flag=\"{flag}\""),
                    "unknown-mandatory=\"refuse\"",
                ));
            }
            if let Some(value) = reserved_value {
                return Err(incomplete(
                    &format!("reserved-value=\"{value}\""),
                    "unknown-mandatory=\"refuse\"",
                ));
            }
            // docs/adr/0199, D7: the parts are placed by the identities the
            // admission knows.
            if place_by_identity {
                return Err(incomplete(
                    "place=\"by-identity\"",
                    "unknown-mandatory=\"refuse\"",
                ));
            }
            return Ok(None);
        }
        Some("refuse") => {}
        Some(other) => {
            return Err(located(
                node,
                doc_name,
                ValidationError::InvalidAttribute {
                    element,
                    attr: "unknown-mandatory".into(),
                    value: other.to_string(),
                    allowed: vec!["refuse".into()],
                },
            ));
        }
    }
    let Some(flag) = mandatory_flag else {
        return Err(incomplete("unknown-mandatory=\"refuse\"", "mandatory-flag"));
    };
    if !has_entry_id {
        return Err(incomplete("unknown-mandatory=\"refuse\"", "entry-id"));
    }
    let is_ident = crate::scxml_identifier::is_code_identifier;
    let Some((mandatory_carrier, mandatory_flag)) = flag
        .trim()
        .split_once('.')
        .map(|(carrier, flag)| (carrier.trim(), flag.trim()))
        .filter(|(carrier, flag)| is_ident(carrier) && is_ident(flag))
    else {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element,
                attr: "mandatory-flag".into(),
                value: flag.to_string(),
                rule: "'<carrier>.<flag>' naming a one-bit flag of the carrier the chain's \
                       entry-id reads; each part is a non-empty identifier"
                    .into(),
            },
        ));
    };
    let reserved = parse_tlv_reserved(
        node,
        doc_name,
        reserved_flag,
        reserved_value,
        &element,
        &incomplete,
    )?;
    if known_nodes.len() > KNOWN_IDENTITIES {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element,
                attr: "unknown-mandatory".into(),
                value: "refuse".into(),
                rule: format!(
                    "a chain knows at most {KNOWN_IDENTITIES} identities, and this one names {}",
                    known_nodes.len()
                ),
            },
        ));
    }
    let mut known: Vec<TlvKnown> = Vec::new();
    for child in &known_nodes {
        let raw = child.attribute("id").unwrap_or_default();
        let refuse_known = |attr: &str, value: &str, rule: &str| {
            located(
                child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:known id='{}'>", raw.trim()),
                    attr: attr.into(),
                    value: value.to_string(),
                    rule: rule.into(),
                },
            )
        };
        let Some(id) = parse_int_u64(raw) else {
            return Err(refuse_known(
                "id",
                raw,
                "an unsigned integer (decimal, 0x or 0b): an identity the chain's entry-id \
                 holds, with the mandatory flag clear, which `mandatory` states",
            ));
        };
        let repeat = match child.attribute("repeat").map(str::trim) {
            None | Some("last") => TlvRepeat::Last,
            Some("refuse") => TlvRepeat::Refuse,
            Some(other) => {
                return Err(located(
                    child,
                    doc_name,
                    ValidationError::InvalidAttribute {
                        element: format!("<sce:known id='{}'>", raw.trim()),
                        attr: "repeat".into(),
                        value: other.to_string(),
                        allowed: vec!["last".into(), "refuse".into()],
                    },
                ));
            }
        };
        if known.iter().any(|seen| seen.id == id) {
            return Err(located(
                child,
                doc_name,
                ValidationError::CodecChainKnownIdDuplicate {
                    codec: codec.clone(),
                    chain: chain.to_string(),
                    id: raw.trim().to_string(),
                },
            ));
        }
        // The field the view keeps the entry in is a name of the codec's
        // own, judged against its fields once they are read
        // (`validate_codec_chain_keeps`).
        let keep = match child.attribute("keep").map(str::trim) {
            None => None,
            Some(field) if is_ident(field) => Some(field.to_string()),
            Some(field) => {
                return Err(refuse_known(
                    "keep",
                    field,
                    "a non-empty identifier: the field of the codec's view that keeps the \
                     last entry of this identity",
                ));
            }
        };
        // docs/adr/0199, D3: the identity is known in a build with the
        // feature, read by the rule an arm's is.
        let feature =
            read_build_feature(child, doc_name, format!("<sce:known id='{}'>", raw.trim()))?;
        // docs/adr/0199, D4: the alias of the codec the body is read by, judged
        // against the document's imports once they are read
        // (`validate_cross_codec_chain_entry_id`).
        let body = match child.attribute("body").map(str::trim) {
            None => None,
            Some(alias) if is_ident(alias) => Some(alias.to_string()),
            Some(alias) => {
                return Err(refuse_known(
                    "body",
                    alias,
                    "a non-empty identifier: the alias of the imported codec the entry's body \
                     is read by",
                ));
            }
        };
        // docs/adr/0199, amendment of 2026-12-10: the mandatory mark the
        // identity's entries bear, a bit of the identity the chain knows, which
        // every `<sce:known>` states: a document states what its chain declares.
        let mandatory = match child.attribute("mandatory").map(str::trim) {
            None => {
                return Err(located(
                    child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: format!("<sce:known id='{}'>", raw.trim()),
                        attr: "mandatory".into(),
                    },
                ));
            }
            Some("true") => true,
            Some("false") => false,
            Some(other) => {
                return Err(located(
                    child,
                    doc_name,
                    ValidationError::InvalidAttribute {
                        element: format!("<sce:known id='{}'>", raw.trim()),
                        attr: "mandatory".into(),
                        value: other.to_string(),
                        allowed: vec!["true".into(), "false".into()],
                    },
                ));
            }
        };
        // docs/adr/0199, D7: a placed chain's parts name each identity's
        // place by the field its view keeps the entry in.
        if place_by_identity && keep.is_none() {
            return Err(incomplete(
                "place=\"by-identity\"",
                &format!("keep on <sce:known id='{}'>", raw.trim()),
            ));
        }
        known.push(TlvKnown {
            id,
            id_text: raw.trim().to_string(),
            repeat,
            keep,
            feature,
            body,
            mandatory,
            line: Some(row_of(child)),
        });
    }
    Ok(Some(TlvAdmission {
        mandatory_carrier: mandatory_carrier.to_string(),
        mandatory_flag: mandatory_flag.to_string(),
        known,
        reserved,
        place_by_identity,
        line: Some(row_of(node)),
    }))
}

/// A chain whose parts are placed by identity (`place="by-identity"`,
/// docs/adr/0199, D7) is one its parts can hold whole: a value that places no
/// entry writes no chain, so a chain ended by an entry flag, which holds one
/// entry at least where it is there, is gated by `sce:present-if`; and its
/// parts hold a place for each identity it knows, so it knows no more of them
/// than its `max-depth`.
fn validate_placed_chain(
    node: &roxmltree::Node,
    doc_name: &str,
    chain: &str,
    admission: &TlvAdmission,
    terminate_on: &TlvTerminateStrategy,
    gated: bool,
    max_depth: Option<u32>,
) -> Result<(), Located<ForgeError>> {
    let refuse = |rule: String| {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("<sce:tlv-chain id='{chain}'>"),
                attr: "place".into(),
                value: "by-identity".into(),
                rule,
            },
        )
    };
    if matches!(terminate_on, TlvTerminateStrategy::EntryFlag { .. }) && !gated {
        return Err(refuse(
            "a chain placed by identity is written from parts that may place no entry, and a \
             chain ended by an entry flag holds one entry at least wherever it is there: gate \
             it by sce:present-if, so that it is there where its parts place an entry"
                .into(),
        ));
    }
    if let Some(depth) = max_depth {
        let known = admission.known.len();
        if known > depth as usize {
            return Err(refuse(format!(
                "a chain placed by identity holds a place for each identity it knows, so it \
                 knows no more of them than its max-depth ({depth}); it knows {known}"
            )));
        }
    }
    Ok(())
}

/// The value a chain reserves of a flag of its carrier (`reserved-flag="<carrier>.<flag>"
/// reserved-value="V"`, docs/adr/0199, D2), stated with both attributes or neither, or `None`
/// where it states neither. Whether the flag is one of the carrier its `entry-id` reads, and the
/// value within it, is judged once the entry codec is read (`resolve_chain_admission`).
fn parse_tlv_reserved(
    node: &roxmltree::Node,
    doc_name: &str,
    flag: Option<&str>,
    value: Option<&str>,
    element: &str,
    incomplete: &dyn Fn(&str, &str) -> Located<ForgeError>,
) -> Result<Option<crate::forge::model::TlvReserved>, Located<ForgeError>> {
    let (flag, value) = match (flag, value) {
        (None, None) => return Ok(None),
        (Some(flag), None) => {
            return Err(incomplete(
                &format!("reserved-flag=\"{flag}\""),
                "reserved-value",
            ));
        }
        (None, Some(value)) => {
            return Err(incomplete(
                &format!("reserved-value=\"{value}\""),
                "reserved-flag",
            ));
        }
        (Some(flag), Some(value)) => (flag, value),
    };
    let refuse = |attr: &str, written: &str, rule: &str| {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: attr.into(),
                value: written.to_string(),
                rule: rule.into(),
            },
        )
    };
    let is_ident = crate::scxml_identifier::is_code_identifier;
    let Some((carrier, flag_name)) = flag
        .trim()
        .split_once('.')
        .map(|(carrier, flag)| (carrier.trim(), flag.trim()))
        .filter(|(carrier, flag)| is_ident(carrier) && is_ident(flag))
    else {
        return Err(refuse(
            "reserved-flag",
            flag,
            "'<carrier>.<flag>' naming a flag of the carrier the chain's entry-id reads; each \
             part is a non-empty identifier",
        ));
    };
    let Some(reserved) = parse_int_u64(value) else {
        return Err(refuse(
            "reserved-value",
            value,
            "an unsigned integer (decimal, 0x or 0b): the value of the reserved flag an entry \
             of the reserved encoding holds",
        ));
    };
    Ok(Some(crate::forge::model::TlvReserved {
        carrier: carrier.to_string(),
        flag: flag_name.to_string(),
        value: reserved,
        value_text: value.trim().to_string(),
    }))
}

/// The admission sets a codec document names (`<sce:admission-set>`, docs/adr/0199, D1), children
/// of its root, in the order it names them: each a name in a build feature's grammar, distinct
/// within the document, three rules, each one of two values, its default the document's
/// admission of docs/adr/0173 decision 5, and the known identities whose body it reads by a codec
/// of its own (`<sce:body>`, amendment of 2026-12-10), each named once, judged against the
/// document's chains and imports once they are read (`validate_admission_set_bodies`).
fn parse_admission_sets(
    root: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<crate::forge::model::AdmissionSetDecl>, Located<ForgeError>> {
    let mut sets: Vec<crate::forge::model::AdmissionSetDecl> = Vec::new();
    for node in sce_children(root, "admission-set") {
        let name = node.attribute("name").unwrap_or_default().trim();
        let refuse_name = |rule: &str| {
            located(
                &node,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:admission-set>".into(),
                    attr: "name".into(),
                    value: name.to_string(),
                    rule: rule.into(),
                },
            )
        };
        if !is_feature_name(name) {
            return Err(refuse_name(
                "a lowercase ASCII letter, then lowercase ASCII letters, digits and `-`: the \
                 name of the set, whose upper snake case names its `static`",
            ));
        }
        if sets.iter().any(|set| set.name == name) {
            return Err(refuse_name(
                "a name no other <sce:admission-set> of the document has",
            ));
        }
        let rule = |attr: &str, refuse: &str, other: &str, by_default: bool| match node
            .attribute(attr)
            .map(str::trim)
        {
            None => Ok(by_default),
            Some(value) if value == refuse => Ok(true),
            Some(value) if value == other => Ok(false),
            Some(value) => Err(located(
                &node,
                doc_name,
                ValidationError::InvalidAttribute {
                    element: format!("<sce:admission-set name='{name}'>"),
                    attr: attr.into(),
                    value: value.to_string(),
                    allowed: vec![refuse.into(), other.into()],
                },
            )),
        };
        let bodies = parse_set_bodies(&node, doc_name, name)?;
        sets.push(crate::forge::model::AdmissionSetDecl {
            name: name.to_string(),
            refuse_unknown_mandatory: rule("unknown-mandatory", "refuse", "read-past", true)?,
            refuse_reserved: rule("reserved", "refuse", "read", false)?,
            refuse_unread_body: rule("unread-body", "refuse", "read-past", false)?,
            bodies,
            line: Some(row_of(&node)),
        });
    }
    Ok(sets)
}

/// The limits a positional codec document declares fixed by the build that
/// compiles the generated tree (`<sce:build-limit name="..."/>`, children of
/// its root, docs/adr/0222), in the order it declares them. Each is a limit's
/// name (`crate::limits`), declared once, and the `sce:max-size="name=N"` of at
/// least one `tail` or `length-ref` byte string or text of the document names
/// it; every field that names it writes one default `N`, which the length
/// field of each can carry. A `max-count` or `max-depth` that names it is
/// refused: the build fixes the bound of a byte string or a text, and a list's
/// count is the multiplier of a frame's size, which no number states then.
fn parse_build_limits(
    root: &roxmltree::Node,
    doc_name: &str,
    fields: &[CodecField],
) -> Result<Vec<String>, Located<ForgeError>> {
    let mut names: Vec<String> = Vec::new();
    for node in sce_children(root, "build-limit") {
        let name = node.attribute("name").unwrap_or_default().trim();
        let refuse = |rule: String| {
            located(
                &node,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:build-limit>".into(),
                    attr: "name".into(),
                    value: name.to_string(),
                    rule,
                },
            )
        };
        if !crate::limits::is_name(name) {
            return Err(refuse(
                "a lowercase ASCII letter, then lowercase ASCII letters, digits and `_`: the \
                 name a `sce:max-size=\"name=N\"` writes, whose upper case names the constant \
                 the build supplies"
                    .into(),
            ));
        }
        if names.iter().any(|declared| declared == name) {
            return Err(refuse(
                "a name no other <sce:build-limit> of the document has".into(),
            ));
        }
        if let Some(list) = fields.iter().find(|f| {
            f.max_count_limit.as_deref() == Some(name) || f.max_depth_limit.as_deref() == Some(name)
        }) {
            return Err(refuse(format!(
                "the name of the bound of a byte string or a text: the field '{}' names it as \
                 the bound of a list, which the build does not fix",
                list.id
            )));
        }
        let named: Vec<&CodecField> = fields
            .iter()
            .filter(|f| f.max_size_limit.as_deref() == Some(name))
            .collect();
        let Some(first) = named.first() else {
            return Err(refuse(
                "a name the `sce:max-size=\"name=N\"` of a byte string or a text of the \
                 document writes"
                    .into(),
            ));
        };
        for &field in &named {
            if !matches!(field.sce_type, SceType::Bytes | SceType::String)
                || !matches!(field.bit_size, BitSize::Tail | BitSize::LengthRef { .. })
            {
                return Err(refuse(format!(
                    "the name of the bound of a byte string or a text: the field '{}' is no \
                     `tail` or `length-ref` byte string or text",
                    field.id
                )));
            }
            if field.max_size != first.max_size {
                return Err(refuse(format!(
                    "one default for the constant: the field '{}' writes {} and the field '{}' \
                     writes {}",
                    first.id,
                    first.max_size.unwrap_or_default(),
                    field.id,
                    field.max_size.unwrap_or_default()
                )));
            }
            // The most the build may give the limit for this field: what its
            // length field carries, at most `u32::MAX`. The default is one of
            // the values the build may give, so the generated tree's own
            // assertion holds of it.
            let at_build = CodecField {
                max_size_at_build: true,
                ..field.clone()
            };
            let most = at_build.length_bound(fields).and_then(|bound| bound.max);
            let default = field.max_size.map(u64::from);
            if let (Some(most), Some(default)) = (most, default) {
                if default > most {
                    return Err(refuse(format!(
                        "a default the length of the field '{}' can carry: it writes {default}, \
                         and its length field carries at most {most}",
                        field.id
                    )));
                }
            }
        }
        names.push(name.to_string());
    }
    Ok(names)
}

/// The bodies the admission set `set`, the element `node`, reads by a codec of its own
/// (`<sce:body chain="..." id="..." codec="..."/>`, docs/adr/0199, amendment of 2026-12-10), in
/// the order it names them: each names a chain of the document by its id, an identity as the
/// chain's `<sce:known id>` states it and the alias of a codec import, all three required, and no
/// two name one identity of one chain.
fn parse_set_bodies(
    node: &roxmltree::Node,
    doc_name: &str,
    set: &str,
) -> Result<Vec<crate::forge::model::SetBodyDecl>, Located<ForgeError>> {
    let is_ident = crate::scxml_identifier::is_code_identifier;
    let mut bodies: Vec<crate::forge::model::SetBodyDecl> = Vec::new();
    for child in sce_children(node, "body") {
        let element = format!("<sce:body> of <sce:admission-set name='{set}'>");
        let required = |attr: &str| {
            child.attribute(attr).map(str::trim).ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: element.clone(),
                        attr: attr.into(),
                    },
                )
            })
        };
        let refuse = |attr: &str, value: &str, rule: &str| {
            located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: element.clone(),
                    attr: attr.into(),
                    value: value.to_string(),
                    rule: rule.into(),
                },
            )
        };
        let chain = required("chain")?;
        if !is_ident(chain) {
            return Err(refuse(
                "chain",
                chain,
                "a non-empty identifier: the id of the document's <sce:tlv-chain> that knows \
                 the identity",
            ));
        }
        let raw = required("id")?;
        let Some(id) = parse_int_u64(raw) else {
            return Err(refuse(
                "id",
                raw,
                "an unsigned integer (decimal, 0x or 0b): the identity as the chain's \
                 <sce:known id> states it",
            ));
        };
        let codec = required("codec")?;
        if !is_ident(codec) {
            return Err(refuse(
                "codec",
                codec,
                "a non-empty identifier: the alias of the imported codec the body is read by",
            ));
        }
        if bodies
            .iter()
            .any(|body| body.chain == chain && body.id == id)
        {
            return Err(refuse(
                "id",
                raw,
                "an identity no other <sce:body> of the set names of the same chain: a set \
                 reads a body by one codec",
            ));
        }
        bodies.push(crate::forge::model::SetBodyDecl {
            chain: chain.to_string(),
            id,
            id_text: raw.to_string(),
            codec: codec.to_string(),
            line: Some(row_of(&child)),
        });
    }
    Ok(bodies)
}

/// The most identities one chain's admission knows: the width of the set its
/// scan notes which of them it has read in (`sce_forge_runtime::codec::KNOWN_IDENTITIES`).
const KNOWN_IDENTITIES: usize = 64;

/// RFC §synth-5-B B3 TLV chain primitive — parse `<sce:tlv-chain id="..."
/// sce:type="<imported_alias>" sce:byte="N" max-depth="N"
/// [on-overflow="reject|truncate"]/>`.
///
/// `max-depth` is the protocol's bound and optional: a chain whose protocol
/// states none has none, and what a node holds of it is its deployment's
/// capacity (docs/adr/0077 §7). A depth of 0 is refused, since it decodes
/// nothing.
///
/// Wire shape mirrors `<sce:repeat until-eof="true">` — the chain
/// iteratively decodes entries off the cursor; each entry's id+len+body
/// shape is enforced inside the imported entry codec (§synth-5-B
/// "Bounded extension list, each has id+len+body"), not by the chain
/// itself.
fn parse_codec_tlv_chain_from_node(
    node: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<CodecField, Located<ForgeError>> {
    let doc_name = label.diagnostic_label;
    let id = node
        .attribute("id")
        .ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::MissingAttribute {
                    element: "<sce:tlv-chain>".into(),
                    attr: "id".into(),
                },
            )
        })?
        .to_string();

    // `type` carries the imported entry codec alias verbatim (mirrors
    // `<sce:repeat type=...>`); resolution against `<sce:import>`
    // aliases happens downstream at codegen time.
    let body_alias = node
        .attribute("type")
        .ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::MissingAttribute {
                    element: format!("<sce:tlv-chain id='{id}'>"),
                    attr: "type".into(),
                },
            )
        })?
        .to_string();

    let byte_offset_str = sce_attr(node, "byte").ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::MissingAttribute {
                element: format!("<sce:tlv-chain id='{id}'>"),
                attr: "sce:byte".into(),
            },
        )
    })?;
    let byte_offset = parse_int(&byte_offset_str).ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::NumericParse {
                element: format!("<sce:tlv-chain id='{id}'>"),
                attr: "sce:byte".into(),
                value: byte_offset_str.clone(),
                detail: "expected integer".into(),
            },
        )
    })?;

    // `max-depth` is the protocol's bound on the chain, stated only where the
    // protocol states one (docs/adr/0077 §7): a chain with none reads entries
    // until it ends, and what a node holds of it is its deployment's capacity.
    // `max-depth="name=N"` names it for the deployment (docs/adr/0077, section 8).
    let named_depth = named_bound(
        node,
        doc_name,
        &format!("<sce:tlv-chain id='{id}'>"),
        "max-depth",
        node.attribute("max-depth"),
    )?;
    let written_depth = match node
        .attribute("max-depth")
        .filter(|_| named_depth.is_none())
    {
        None => None,
        Some(raw) => {
            let depth = parse_int(raw).ok_or_else(|| {
                located(
                    node,
                    doc_name,
                    ValidationError::NumericParse {
                        element: format!("<sce:tlv-chain id='{id}'>"),
                        attr: "max-depth".into(),
                        value: raw.to_string(),
                        detail: "expected positive integer".into(),
                    },
                )
            })?;
            if depth == 0 {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: format!("<sce:tlv-chain id='{id}'>"),
                        attr: "max-depth".into(),
                        value: raw.to_string(),
                        rule: "positive integer (max-depth=\"0\" decodes nothing)".into(),
                    },
                ));
            }
            Some(depth)
        }
    };
    let (max_depth, max_depth_limit) = match named_depth {
        Some(named) => held_bound(named),
        None => (written_depth, None),
    };

    // RFC §synth-5-B — `sce:terminate-on` selects chain termination.
    // Default: cursor-exhaust + max_depth (B3 trunk shape — used when
    // nothing follows the chain on the wire). `entry-flag` reads a
    // named flag on each decoded entry's flags carrier; chain stops
    // when the flag is clear. Required when the wire stream has
    // payload after the chain (zenoh-pico request body, declare body,
    // etc).
    let terminate_on = match node.attribute("terminate-on") {
        None | Some("exhaust-or-depth") => TlvTerminateStrategy::ExhaustOrDepth,
        Some("entry-flag") => {
            let flag_name = node
                .attribute("entry-flag-name")
                .ok_or_else(|| {
                    located(
                        node,
                        doc_name,
                        ValidationError::MissingAttribute {
                            element: format!("<sce:tlv-chain id='{id}'>"),
                            attr: "entry-flag-name".into(),
                        },
                    )
                })?
                .to_string();
            TlvTerminateStrategy::EntryFlag { flag_name }
        }
        Some(other) => {
            return Err(located(
                node,
                doc_name,
                ValidationError::InvalidAttribute {
                    element: format!("<sce:tlv-chain id='{id}'>"),
                    attr: "terminate-on".into(),
                    value: other.to_string(),
                    allowed: vec!["exhaust-or-depth".into(), "entry-flag".into()],
                },
            ));
        }
    };

    // RFC §synth-5-B gated tlv-chain — `<sce:tlv-chain sce:present-if="P">`
    // gates the entire chain field on a flag predicate, mirroring
    // the repeat-with-present-if lift. Required by zenoh
    // network MID bodies (request/response/etc) whose ext chain is
    // `Z`-bit-gated on the per-MID header — when Z=0 the chain is
    // absent from the wire and any subsequent body fields start at
    // the position the chain would have occupied. Without gating,
    // an unconditional decode would mis-read the body's first byte
    // as the chain's first entry header.
    let present_if = match sce_attr(node, "present-if") {
        None => None,
        Some(raw) => Some(parse_present_if_predicate(&raw, node, doc_name, &id)?),
    };
    let feature = read_field_feature(node, doc_name, &id)?;

    // `entry-id` names the part of an entry that tells its kind, so a later
    // field can be gated on which kinds the chain carried
    // (`sce:present-if="<chain>.has(<value>)"`). The grammar is the one
    // `sce:length-field` uses for "a value inside another field":
    // `<carrier>.<flag>` for a flag of the entry codec's flags carrier, a bare
    // name for one of its integer fields. Whether the entry codec has that
    // flag or field is only known once it is imported, and is checked there.
    //
    // `entry-id-except` narrows a bare integer field that is itself a flags
    // carrier to the bits no listed flag occupies, so an entry's continuation
    // flag does not make two entries of one kind two identifiers. It names
    // flags of the field `entry-id` names; which bits they occupy is the
    // entry codec's declaration, read where the import is resolved.
    let refuse_entry_id = |attr: &str, raw: &str, rule: &str| {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("<sce:tlv-chain id='{id}'>"),
                attr: attr.into(),
                value: raw.to_string(),
                rule: rule.into(),
            },
        )
    };
    let is_ident = crate::scxml_identifier::is_code_identifier;
    let mut entry_id = match node.attribute("entry-id") {
        None => None,
        Some(raw) => {
            let spelled = raw.trim();
            let (carrier, name) = match spelled.split_once('.') {
                Some((carrier, name)) => (Some(carrier.trim()), name.trim()),
                None => (None, spelled),
            };
            if !is_ident(name) || carrier.is_some_and(|c| !is_ident(c)) {
                return Err(refuse_entry_id(
                    "entry-id",
                    raw,
                    "'<carrier>.<flag>' naming a flag of the entry codec's flags \
                     carrier, or a bare '<field>' naming one of its integer fields; \
                     each part is a non-empty identifier",
                ));
            }
            Some(TlvEntryId {
                carrier: carrier.map(str::to_string),
                name: name.to_string(),
                except: Vec::new(),
            })
        }
    };
    if let Some(raw) = node.attribute("entry-id-except") {
        let Some(identifier) = entry_id.as_mut() else {
            return Err(refuse_entry_id(
                "entry-id-except",
                raw,
                "entry-id-except narrows the identifier entry-id names, so the chain \
                 must declare entry-id",
            ));
        };
        if identifier.carrier.is_some() {
            return Err(refuse_entry_id(
                "entry-id-except",
                raw,
                "entry-id names a single flag, which has no other flags to leave \
                 out; name the whole field in entry-id (for example \
                 entry-id=\"header\") and leave the flags out of it",
            ));
        }
        use crate::forge::codec_constraints::{read_except_list, ExceptListRefusal};
        let except = read_except_list(raw, &identifier.name).map_err(|refused| {
            let rule = match refused {
                ExceptListRefusal::Malformed => {
                    "a whitespace-separated list of '<field>.<flag>', each part an \
                     identifier, naming flags of the field entry-id names"
                        .to_string()
                }
                ExceptListRefusal::OtherField { token } => format!(
                    "'{token}' is not a flag of '{}', the field entry-id names; \
                     the identifier can only leave out flags of its own field",
                    identifier.name
                ),
                ExceptListRefusal::Repeated { token } => {
                    format!("'{token}' is listed more than once")
                }
                ExceptListRefusal::Empty => {
                    "at least one '<field>.<flag>'; drop the attribute to leave nothing out"
                        .to_string()
                }
            };
            refuse_entry_id("entry-id-except", raw, &rule)
        })?;
        identifier.except = except;
    }

    // `<sce:entry-flag-bind input="X" previous-entry-id="V"/>` supplies a
    // flag-input of the entry codec that no value fixed for the whole chain can:
    // 1 for an entry whose immediately preceding entry has the identifier `V`.
    // The identifier is the chain's `entry-id`, so a chain that binds one has
    // to declare it. Whether the entry codec has the input, how wide it is, and
    // whether `V` is a value the identifier can hold are facts about another
    // document, judged where the import is resolved.
    let mut entry_binds: Vec<TlvEntryFlagBind> = Vec::new();
    for child in sce_children(node, "entry-flag-bind") {
        let input = child.attribute("input").unwrap_or_default().trim();
        let element = format!("<sce:entry-flag-bind input='{input}'>");
        let refuse_bind = |attr: &str, raw: &str, rule: String| {
            located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: element.clone(),
                    attr: attr.into(),
                    value: raw.to_string(),
                    rule,
                },
            )
        };
        if entry_id.is_none() {
            return Err(refuse_bind(
                "input",
                input,
                format!(
                    "the chain '{id}' must declare entry-id: an entry-flag-bind compares \
                     the identifier of the entry before with a value, and entry-id says \
                     where an entry keeps its identifier"
                ),
            ));
        }
        if entry_binds.iter().any(|seen| seen.input == input) {
            return Err(refuse_bind(
                "input",
                input,
                format!("the chain '{id}' binds the input '{input}' more than once"),
            ));
        }
        let raw = child.attribute("previous-entry-id").unwrap_or_default();
        let Some(previous_entry_id) = parse_int_u64(raw) else {
            return Err(refuse_bind(
                "previous-entry-id",
                raw,
                "an unsigned integer (decimal, 0x or 0b): the identifier the entry before \
                 must have for the input to be 1"
                    .into(),
            ));
        };
        entry_binds.push(TlvEntryFlagBind {
            input: input.to_string(),
            previous_entry_id,
            previous_entry_id_text: raw.trim().to_string(),
            line: Some(row_of(&child)),
        });
    }

    let admission = parse_tlv_admission(node, doc_name, &id, entry_id.is_some())?;
    if let Some(admission) = admission.as_ref().filter(|a| a.place_by_identity) {
        validate_placed_chain(
            node,
            doc_name,
            &id,
            admission,
            &terminate_on,
            present_if.is_some(),
            max_depth,
        )?;
    }

    Ok(CodecField {
        id,
        line: Some(row_of(node)),
        sce_type: SceType::Bytes,
        byte_offset,
        bit_offset: None,
        bit_size: BitSize::TlvChain {
            max_depth,
            terminate_on,
            entry_id,
            entry_binds,
            admission: admission.map(Box::new),
        },
        endian: None,
        max_size: None,
        max_size_limit: None,
        max_size_at_build: false,
        max_count_limit: None,
        max_depth_limit,
        flags: Vec::new(),
        present_if,
        feature,
        repeat_body_alias: None,
        max_count: None,
        tlv_chain_body_alias: Some(body_alias),
        dma_burst_align: None,
        length_arith: None,
        embed_body_alias: None,
        embed_length_from: None,
        // TLV chain carries a chain of entries — no scalar wire value
        // to attach a physical conversion to.
        quantity: None,
        fixed: None,
        fixed_text: String::new(),
        capacity: None,
    })
}

/// RFC §synth-5-B embed primitive — parse `<sce:embed id="X" type="codec_Y"
/// sce:byte="N" [sce:present-if="..."] [sce:length-from="<id>"]/>`
/// for a single imported-codec field embedded inline. Mirrors the
/// `<sce:repeat>` / `<sce:tlv-chain>` shape: `id` + `type` (alias) +
/// `sce:byte` are the required tri-attr surface; the embedded codec's
/// wire shape consumes/produces bytes directly via its own
/// decode/encode methods.
///
/// The embed trunk covered always-present + cursor-direct embedding;
/// two optional attributes lift it:
///   - `sce:present-if="<carrier>.<flag>" | "parent.<flag>" | "!..."`
///     gates the embed on a predicate (mirrors the present-if grammar
///     used by `<sce:field>` and `<sce:repeat>`). The host-language
///     type wraps as `Option<T>` / `std::optional<T>` / `T?` / `*T` /
///     `Optional[T]` (C11 keeps the bare struct + carrier-bit-as-truth
///     contract for presence).
///   - `sce:length-from="<sibling_field_id>"` bounds the embedded
///     codec's decode-time cursor scope to the named earlier integer
///     field's value (typical: a VLE total-length prefix). The sibling
///     is a derived element (docs/adr/0058 §1): the encode writes the
///     length of the embedded codec's frame, as it writes a
///     `LengthRef` field's length. First reachable consumer is zenoh-pico
///     `_z_decl_ext_keyexpr_encode` whose outer envelope's VLE
///     `total_length` prefix scopes the inner wireexpr-shaped body.
///
/// Resolution against `<sce:import>` aliases happens downstream at
/// codegen time (mirrors `parse_codec_repeat_from_node` /
/// `parse_codec_tlv_chain_from_node`).
fn parse_codec_embed_from_node(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<CodecField, Located<ForgeError>> {
    let id = node
        .attribute("id")
        .ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::MissingAttribute {
                    element: "<sce:embed>".into(),
                    attr: "id".into(),
                },
            )
        })?
        .to_string();

    // `type` carries the imported codec alias (mirrors `<sce:repeat
    // type=...>` and `<sce:tlv-chain type=...>`); kept unqualified
    // since it names an SCE-level alias rather than a primitive
    // sceType. Stored as `embed_body_alias`; the parsed CodecField's
    // `sce_type` is a sentinel (SceType::Bytes) since the host-
    // language type is the imported codec's struct, not a primitive.
    let body_alias = node
        .attribute("type")
        .ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::MissingAttribute {
                    element: format!("<sce:embed id='{id}'>"),
                    attr: "type".into(),
                },
            )
        })?
        .to_string();

    let byte_offset_str = sce_attr(node, "byte").ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::MissingAttribute {
                element: format!("<sce:embed id='{id}'>"),
                attr: "sce:byte".into(),
            },
        )
    })?;
    let byte_offset = parse_int(&byte_offset_str).ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::NumericParse {
                element: format!("<sce:embed id='{id}'>"),
                attr: "sce:byte".into(),
                value: byte_offset_str.clone(),
                detail: "expected integer".into(),
            },
        )
    })?;

    // RFC §synth-5-B gated embed — `sce:present-if` lifts the always-present
    // restriction. Cross-field validation (carrier exists, predicate
    // resolves, parent-flags scope) runs in
    // `validate_codec_present_if_predicates` after field assembly,
    // identical to <sce:field>/<sce:repeat>.
    let present_if = match sce_attr(node, "present-if") {
        None => None,
        Some(raw) => Some(parse_present_if_predicate(&raw, node, doc_name, &id)?),
    };
    let feature = read_field_feature(node, doc_name, &id)?;

    // RFC §synth-5-B bounded embed — `sce:length-from="<id>"` bounds the embedded
    // codec's decode-time cursor scope. Cross-field validation
    // (length-from references a prior integer-typed field with
    // VLE/Fixed bit-size, no forward references) runs in
    // `validate_codec_embed_length_from`.
    let embed_length_from = sce_attr(node, "length-from").map(|s| s.to_string());

    Ok(CodecField {
        id,
        line: Some(row_of(node)),
        // Wire-shape sentinel — host type is derived from
        // embed_body_alias at codegen time.
        sce_type: SceType::Bytes,
        byte_offset,
        bit_offset: None,
        bit_size: BitSize::Embed,
        endian: None,
        max_size: None,
        max_size_limit: None,
        max_size_at_build: false,
        max_count_limit: None,
        max_depth_limit: None,
        flags: Vec::new(),
        present_if,
        feature,
        repeat_body_alias: None,
        max_count: None,
        tlv_chain_body_alias: None,
        dma_burst_align: None,
        length_arith: None,
        embed_body_alias: Some(body_alias),
        embed_length_from,
        // Embedded inline codec — its inner fields carry their own
        // wire interpretation; the embed envelope itself has no
        // scalar physical reading.
        quantity: None,
        fixed: None,
        fixed_text: String::new(),
        capacity: None,
    })
}

/// RFC §synth-5-B B2 repeat cross-field validation. Walks the field list
/// in source order; every `BitSize::Repeat { LengthField(id) }` must
/// RFC §synth-5-B — `sce:length-field` cross-field validation.
///
/// Dotted-path form `<carrier>.<flag>` mirrors the present-if
/// validator on three axes (forward-reference, carrier-shape, flag
/// existence) plus a fourth specific to length semantics: the flag
/// must be MULTI-BIT (`width > 1`) since width-1 flags are 0/1
/// (present-if domain), not length sources.
///
/// Plain bare-id form requires the sibling to (a) exist earlier in
/// the codec (forward-reference guard, matches the dotted-path
/// rule) and (b) carry a shape that can supply a usize-bound
/// length value: byte-aligned Fixed bits ∈ {8, 16, 24, 32} (the
/// widths `decode_multibyte_unified` natively folds across all 6
/// backends) or Vle (streaming-path `compute_n_*` reads the typed
/// local). uint64 Fixed is rejected because it can exceed usize on
/// 32-bit targets; non-byte-aligned Fixed (e.g. bits=12) is
/// rejected because the per-language emit table doesn't cover
/// those widths. Sub-bit length sources route through the dotted
/// form instead.
///
/// All failure modes fold into `validation/attribute-rule-violated` —
/// the repair is attribute-text-level (pick a different sibling,
/// declare it earlier, widen/narrow the bit-size, switch to
/// dotted form). No new diagnostic.
/// SCE Forge layout rule: a `<sce:field sce:bit-size="tail">` consumes
/// every remaining frame byte by definition, so no field can follow it on
/// the wire — a trailing field is unreachable because the tail's decode
/// has already eaten its bytes. Reject the contradictory layout at parse
/// time with a clear diagnostic.
///
/// This is the tail counterpart to the path-selection allowlist
/// [`crate::forge::model::CodecModel::positional_layout_is_valid`]: a
/// `length-ref` payload has a bounded length and *may* be followed by
/// further fields (that shape is routed to the streaming cursor path and is
/// valid), whereas a `tail` followed by anything is never well-formed.
fn validate_codec_tail_is_last(
    fields: &[CodecField],
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    let last = fields.len().saturating_sub(1);
    for (i, field) in fields.iter().enumerate() {
        if matches!(field.bit_size, BitSize::Tail) && i < last {
            let next = &fields[i + 1];
            return Err(located(
                &field_element(datamodel, &field.id),
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("field '{}' in codec '{}'", field.id, label.identifier),
                    attr: "sce:bit-size".into(),
                    value: "tail".into(),
                    rule: format!(
                        "a tail field consumes the rest of the frame, so it must be the \
                         last field in the codec; '{}' is declared after it. Use \
                         sce:bit-size=\"length-ref\" if the payload has a bounded length \
                         that a trailing field follows",
                        next.id
                    ),
                },
            ));
        }
    }
    Ok(())
}

/// The member of a chain's placed parts that holds the entries the sender
/// forwards unread (docs/adr/0199, D7), which no identity is kept in.
pub(crate) const PLACED_FORWARDED: &str = "forwarded";

/// Each field a chain's `<sce:known keep="...">` names is a field of the
/// codec's view of its own (docs/adr/0180, D6): no field of the codec, nor the
/// body of its variant, has its name in any backend's spelling, no two
/// identities are kept in one field, and none of a chain placed by identity
/// in the member its parts hold the forwarded entries in (docs/adr/0199, D7).
fn validate_codec_chain_keeps(
    fields: &[CodecField],
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    let spelled = |name: &str| crate::filters::to_snake_case(name.to_string());
    let mut kept: Vec<String> = Vec::new();
    for chain in fields {
        let BitSize::TlvChain {
            admission: Some(admission),
            ..
        } = &chain.bit_size
        else {
            continue;
        };
        for known in &admission.known {
            let Some(keep) = &known.keep else {
                continue;
            };
            let named = spelled(keep);
            let clash = if fields.iter().any(|f| spelled(&f.id) == named) || named == "body" {
                Some("a field of the codec has this name")
            } else if kept.contains(&named) {
                Some("another identity is kept in a field of this name")
            } else if admission.place_by_identity && named == PLACED_FORWARDED {
                // docs/adr/0199, D7: the member of the placed parts that
                // holds the entries the sender forwards unread.
                Some("the chain's placed parts hold the entries forwarded unread in a member of this name")
            } else {
                None
            };
            if let Some(clash) = clash {
                return Err(located(
                    &field_element(datamodel, &chain.id),
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: format!(
                            "<sce:known id='{}'> of the chain '{}' in codec '{}'",
                            crate::source_literal::as_written(&known.id_text, known.id),
                            chain.id,
                            label.identifier
                        ),
                        attr: "keep".into(),
                        value: keep.clone(),
                        rule: format!(
                            "the name of a field the codec's view adds to keep the entry in, \
                             and {clash}"
                        ),
                    },
                ));
            }
            kept.push(named);
        }
    }
    Ok(())
}

/// The bits of every fixed field are bits a backend can read, of a type that
/// holds them, and no two fields of a frame laid out by byte share one
/// (docs/adr/0095 §3). `bit_layout::refusal` states the rules once. An enum's
/// carrier is not known here: the rule that reads it is judged again once the
/// imports are resolved (`refuse_codec_bits_by_carrier`).
fn validate_codec_bit_layout(
    fields: &[CodecField],
    default_endian: Endian,
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    let positional = crate::forge::model::fields_lay_out_by_byte(fields);
    let Some(refusal) =
        crate::forge::bit_layout::refusal(fields, default_endian, positional, |_: &str| None)
    else {
        return Ok(());
    };
    Err(located(
        &field_element(datamodel, &refusal.field),
        label.diagnostic_label,
        ValidationError::AttributeRuleViolated {
            element: format!("field '{}' in codec '{}'", refusal.field, label.identifier),
            attr: refusal.attr.into(),
            value: refusal.value,
            rule: refusal.rule,
        },
    ))
}

/// [`validate_codec_bit_layout`] once the codec's imports are resolved, with
/// the carrier of each enum it imports, which `carrier` answers by alias: a
/// field of part of its bytes holds an unsigned number, so an enum there has
/// an unsigned carrier (docs/adr/0095 §3). The refusal is the one the parse
/// gives, on the row the field is declared on, before any language is
/// rendered.
pub(crate) fn refuse_codec_bits_by_carrier(
    m: &CodecModel,
    label: DocumentLabel<'_>,
    carrier: impl Fn(&str) -> Option<SceType>,
) -> Result<(), Located<ForgeError>> {
    let positional = crate::forge::model::fields_lay_out_by_byte(&m.fields);
    let Some(refusal) =
        crate::forge::bit_layout::refusal(&m.fields, m.default_endian, positional, carrier)
    else {
        return Ok(());
    };
    let line = m
        .fields
        .iter()
        .find(|f| f.id == refusal.field)
        .and_then(|f| f.line);
    Err(located_at_line(
        label.diagnostic_label,
        line,
        ValidationError::AttributeRuleViolated {
            element: format!("field '{}' in codec '{}'", refusal.field, label.identifier),
            attr: refusal.attr.into(),
            value: refusal.value,
            rule: refusal.rule,
        },
    ))
}

/// docs/adr/0100 §3: the value a field of an enum type is fixed to is one of
/// the enum's variants. `variants` answers the name and the number of each
/// variant of the enum an alias names, `None` for an alias that names no enum
/// (which the import's own check refuses). Judged once the codec's imports
/// are resolved, as the bits of such a field are
/// ([`refuse_codec_bits_by_carrier`]), on the row the field is declared on,
/// before any language is rendered.
pub(crate) fn refuse_fixed_value_no_variant_declares(
    m: &CodecModel,
    label: DocumentLabel<'_>,
    variants: impl Fn(&str) -> Option<Vec<(String, i128)>>,
) -> Result<(), Located<ForgeError>> {
    for field in &m.fields {
        let (Some(fixed), SceType::Enum(named)) = (field.fixed, &field.sce_type) else {
            continue;
        };
        let Some(declared) = variants(named.alias.as_str()) else {
            continue;
        };
        if declared
            .iter()
            .any(|(_, number)| *number == i128::from(fixed))
        {
            continue;
        }
        let each: Vec<String> = declared
            .iter()
            .map(|(name, number)| format!("{name} = {number}"))
            .collect();
        return Err(located_at_line(
            label.diagnostic_label,
            field.line,
            ValidationError::AttributeRuleViolated {
                element: format!("field '{}' in codec '{}'", field.id, label.identifier),
                attr: "sce:fixed".into(),
                value: field.fixed_text.clone(),
                rule: format!(
                    "a field of an enum is fixed to one of the enum's variants, and `{}` \
                     declares {}",
                    field.sce_type.as_attr(),
                    each.join(", ")
                ),
            },
        ));
    }
    Ok(())
}

/// A `bytes` field carries a LENGTH, never a bit count.
///
/// `sce:type="bytes"` lowers to a byte container on every backend
/// (`std::vector<uint8_t>` / `Vec<u8>` / `uint8_t[CAP]`), and the decode
/// path for a FIXED bit-size assembles an integer by shifting bytes
/// together. Give a bytes field `sce:bit-size="24"` and the two meet: the
/// emitted C++ reads
///
/// ```text
/// std::vector<uint8_t> dataRecord = static_cast<uint32_t>(...);
/// ```
///
/// which is accepted with exit 0 and does not compile.
///
/// ⚠ The fence is `text` because rustdoc reads an INDENTED block as a Rust
/// doctest and tried to compile this C++ as Rust — `cargo test -p sce-build`
/// was red on it while `cargo test --lib`, which does not run doctests,
/// stayed green. Found 2026-09-18 alongside the same mistake in
/// `forge::expr::reject_unknown_callees`. That is a refusal
/// arriving in a consumer's build log instead of on the document that
/// caused it — the shape this check exists to close.
///
/// ⚠ The mistake is natural rather than exotic: a UDS frame table reads
/// `| 4-6 | Data Record | Format: ASCII (3Byte) |`, and three bytes is
/// twenty-four bits. `sce:bit-size="length-ref"` (with a sibling length
/// field) or `"tail"` is how a byte run is spelled here; a run whose length
/// is fixed by the frame is `length-ref` against a constant-valued sibling,
/// or a sequence of `uint8` fields when the bytes are individually named.
fn validate_codec_bytes_is_variable(
    fields: &[CodecField],
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    for field in fields {
        if !matches!(field.sce_type, SceType::Bytes) {
            continue;
        }
        if field.is_variable_length() {
            continue;
        }
        return Err(located(
            &field_element(datamodel, &field.id),
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: format!("field '{}' in codec '{}'", field.id, label.identifier),
                attr: "sce:bit-size".into(),
                value: field.bit_size.as_attr(),
                rule: "a bytes field is a RUN of bytes, so its size is a length and not \
                           a bit count: use sce:bit-size=\"length-ref\" with \
                           sce:length-field=\"<sibling>\", or \"tail\" when it runs to the \
                           end of the frame. A fixed bit-size makes the decoder assemble an \
                           integer, which cannot be stored in a byte container"
                    .into(),
            },
        ));
    }
    Ok(())
}

fn validate_codec_length_field_refs(
    fields: &[CodecField],
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    use std::collections::BTreeMap;
    let mut by_id_so_far: BTreeMap<&str, &CodecField> = BTreeMap::new();
    for field in fields {
        if let Some(raw) = field.length_field() {
            let invalid = |rule: String| {
                located(
                    &field_element(datamodel, &field.id),
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: format!("field '{}' in codec '{}'", field.id, label.identifier),
                        attr: "sce:length-field".into(),
                        value: raw.to_string(),
                        rule,
                    },
                )
            };
            if let Some((carrier_id, flag_name)) = raw.split_once('.') {
                let carrier_id = carrier_id.trim();
                let flag_name = flag_name.trim();
                if carrier_id.is_empty() || flag_name.is_empty() {
                    return Err(invalid(
                        "dotted-path 'sce:length-field=\"<carrier>.<flag>\"' \
                         requires non-empty carrier and flag identifiers"
                            .into(),
                    ));
                }
                let carrier = by_id_so_far.get(carrier_id).ok_or_else(|| {
                    invalid(format!(
                        "carrier '{carrier_id}' must be a flags-bearing field \
                         declared earlier in the same codec (forward references \
                         are rejected so the streaming decoder reads the carrier \
                         before reaching the length-ref payload)"
                    ))
                })?;
                if !carrier.is_flags_carrier() {
                    return Err(invalid(format!(
                        "dotted-path LHS must reference a flags-bearing carrier \
                         (declared via <sce:flags>); '{carrier_id}' is a plain field"
                    )));
                }
                let flag = carrier
                    .flags
                    .iter()
                    .find(|f| f.name == flag_name)
                    .ok_or_else(|| {
                        let known: Vec<&str> =
                            carrier.flags.iter().map(|f| f.name.as_str()).collect();
                        invalid(format!(
                            "flag name must be declared on carrier '{carrier_id}': \
                         known flags = [{}]",
                            known.join(", ")
                        ))
                    })?;
                if flag.width <= 1 {
                    return Err(invalid(format!(
                        "flag '{carrier_id}.{flag_name}' has width={} but \
                         length-source semantics require multi-bit \
                         (width > 1); single-bit flags are the domain of \
                         sce:present-if, not sce:length-field",
                        flag.width
                    )));
                }
            } else {
                let sibling_id = raw.trim();
                if sibling_id.is_empty() {
                    return Err(invalid(
                        "'sce:length-field' requires a non-empty sibling \
                         field identifier"
                            .into(),
                    ));
                }
                let sibling = by_id_so_far.get(sibling_id).ok_or_else(|| {
                    invalid(format!(
                        "sibling '{sibling_id}' must be declared earlier in \
                         the same codec (forward references are rejected so \
                         the decoder reads the length value before reaching \
                         the length-ref payload)"
                    ))
                })?;
                match &sibling.bit_size {
                    BitSize::Fixed {
                        bits: 8 | 16 | 24 | 32,
                    } => {
                        // OK — byte-aligned width that decode_multibyte_unified
                        // folds natively across all 6 backends.
                    }
                    BitSize::Vle { .. } | BitSize::QuicVarint { .. } => {
                        // OK — streaming-path compute_n_* reads the typed
                        // local that the VLE or QUIC varint decode bound
                        // earlier (docs/adr/0198).
                    }
                    BitSize::Fixed { bits } => {
                        return Err(invalid(format!(
                            "sibling '{sibling_id}' has bit-size={bits} but \
                             plain-id length-field requires Fixed bits ∈ \
                             {{8, 16, 24, 32}} (byte-aligned widths fold \
                             cleanly to usize via decode_multibyte_unified; \
                             uint64 can exceed usize on 32-bit targets; \
                             non-byte-aligned widths are not in the per- \
                             language emit table). Use a dotted-path form \
                             '<carrier>.<flag>' for sub-byte length sources"
                        )));
                    }
                    other => {
                        let kind = match other {
                            BitSize::Tail => "tail",
                            BitSize::LengthRef { .. } => "length-ref",
                            BitSize::Repeat { .. } => "repeat",
                            BitSize::TlvChain { .. } => "tlv-chain",
                            BitSize::Embed => "embed",
                            BitSize::Fixed { .. }
                            | BitSize::Vle { .. }
                            | BitSize::QuicVarint { .. } => {
                                unreachable!("matched by prior arms")
                            }
                        };
                        return Err(invalid(format!(
                            "sibling '{sibling_id}' has bit-size '{kind}' \
                             which cannot supply a length value; only Fixed \
                             (bits ∈ {{8, 16, 24, 32}}), Vle and quic-varint \
                             integer fields are valid length-sources"
                        )));
                    }
                }
            }
        }
        by_id_so_far.insert(field.id.as_str(), field);
    }
    Ok(())
}

/// RFC §synth-5-B bounded embed — `<sce:embed sce:length-from="<id>"/>` cross-field
/// validator. The named sibling MUST be declared earlier in the same
/// codec (forward references are rejected so the streaming decoder
/// reads the length value before reaching the embed payload) AND its
/// host-language type must be integer (so the value drives an inner
/// cursor scope size) AND must not be gated by `sce:present-if`: a gated
/// sibling is a value that may be absent, and an absent length bounds
/// nothing. Folds into `validation/attribute-rule-violated` —
/// the rule text names the offending sibling so the author can
/// reorder, retype or ungate directly.
fn validate_codec_embed_length_from(
    fields: &[CodecField],
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    use std::collections::BTreeMap;
    let mut by_id_so_far: BTreeMap<&str, &CodecField> = BTreeMap::new();
    for field in fields {
        if let Some(target) = field.embed_length_from.as_deref() {
            let invalid = |rule: String| {
                located(
                    &field_element(datamodel, &field.id),
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: format!(
                            "<sce:embed id='{}'> in codec '{}'",
                            field.id, label.identifier
                        ),
                        attr: "sce:length-from".into(),
                        value: target.to_string(),
                        rule,
                    },
                )
            };
            let carrier = by_id_so_far.get(target).ok_or_else(|| {
                let known: Vec<&str> = by_id_so_far.keys().copied().collect();
                invalid(format!(
                    "length source '{target}' must be a sibling field declared \
                     earlier in the same codec (known earlier fields: [{}])",
                    known.join(", ")
                ))
            })?;
            let is_int = carrier.sce_type.is_unsigned() || carrier.sce_type.is_signed();
            if !is_int {
                return Err(invalid(format!(
                    "length source must be an integer field; \
                     '{target}' is sce:type=\"{:?}\"",
                    carrier.sce_type
                )));
            }
            // A gated sibling is a value that may be absent (docs/adr/0055): every
            // language's decode would read it as the number it is not, and an
            // absent length bounds nothing, so the embed is bounded by an entry
            // every frame carries.
            if carrier.present_if.is_some() {
                return Err(invalid(format!(
                    "length source must be a field every frame carries; '{target}' \
                     is gated by sce:present-if, so it may be absent where the \
                     embed is decoded and bounds nothing"
                )));
            }
        }
        by_id_so_far.insert(field.id.as_str(), field);
    }
    Ok(())
}

/// reference a previously-declared sibling field whose `sce_type` is
/// integer (so the decoded value is a valid element count).
///
/// Forward / unknown count target → typed
/// `codec/repeat-count-refs-later-field` (the repair is structural —
/// reorder the count to come before the repeat). Non-integer count
/// target reuses the generic `validation/attribute-rule-violated` (the
/// repair is "fix the attribute text" — pick a different field or
/// retype the existing one).
///
/// `CountRef::UntilEof` needs no validation here: there is no field
/// reference, the loop terminates on cursor exhaustion alone.
fn validate_codec_repeat_count_refs(
    fields: &[CodecField],
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    use std::collections::BTreeMap;
    let mut by_id_so_far: BTreeMap<&str, &CodecField> = BTreeMap::new();
    for field in fields {
        if let BitSize::Repeat {
            count_ref: CountRef::LengthField(target),
        } = &field.bit_size
        {
            match by_id_so_far.get(target.as_str()) {
                None => {
                    return Err(located(
                        &field_element(datamodel, &field.id),
                        label.diagnostic_label,
                        ValidationError::CodecRepeatCountRefsLaterField {
                            codec: label.identifier.to_string(),
                            field: field.id.clone(),
                            refers_to: target.clone(),
                        },
                    ));
                }
                Some(carrier) => {
                    let is_int = carrier.sce_type.is_unsigned() || carrier.sce_type.is_signed();
                    if !is_int {
                        return Err(located(
                            &field_element(datamodel, &field.id),
                            label.diagnostic_label,
                            ValidationError::AttributeRuleViolated {
                                element: format!(
                                    "<sce:repeat id='{}'> in codec '{}'",
                                    field.id, label.identifier
                                ),
                                // Read unqualified, as the document writes it.
                                attr: "count".into(),
                                value: target.clone(),
                                rule: format!(
                                    "count target must be an integer field; \
                                     '{}' is {}",
                                    target,
                                    carrier.sce_type.as_attr()
                                ),
                            },
                        ));
                    }
                }
            }
        }
        by_id_so_far.insert(field.id.as_str(), field);
    }
    Ok(())
}

/// RFC §synth-5-B — repeat-with-present-if co-gating validator.
/// A `<sce:repeat count="X"/>` requires its count source `X` to be
/// readable on the wire WHENEVER the repeat is decoded. Field presence is
/// governed by at most one `sce:present-if` predicate, so the rule reduces
/// to a presence-set containment check on `X` vs the repeat:
///   - `X` UNCONDITIONAL — always on the wire, and
///     `validate_codec_repeat_count_refs` forces `X` to precede the
///     repeat, so the loop driver is always read first. Safe for ANY
///     repeat (gated or not); the decoder loads `X` plainly (generator
///     `count_is_gated`).
///   - `X` gated by `Q` — `X` vanishes when `Q` is off, so the repeat
///     MUST be gated by the IDENTICAL `Q` (they appear/vanish together;
///     the True-arm reads `X.unwrap()`). Two shapes are rejected:
///       * repeat UNCONDITIONAL — an always-present repeat would be
///         decoded with no count when `Q` is off.
///       * repeat gated by `P != Q` — the count could be absent while the
///         repeat is present.
///
/// `CountRef::UntilEof` skips this check (no count target). Predicate
/// identity compares all four fields of `PresentIfPredicate` (scope,
/// field_id, flag_name, negate); any drift folds into `validation/
/// attribute-rule-violated` with a rule naming both fields.
fn validate_codec_repeat_present_if_co_gating(
    fields: &[CodecField],
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    for field in fields {
        let BitSize::Repeat {
            count_ref: CountRef::LengthField(target),
        } = &field.bit_size
        else {
            continue;
        };
        let count_field = fields
            .iter()
            .find(|f| f.id.as_str() == target.as_str())
            .expect("validate_codec_repeat_count_refs ensured target exists");
        // Unconditional count source: always read before the repeat, so safe
        // for any repeat (gated or not). The decoder loads it plainly.
        let Some(count_pred) = &count_field.present_if else {
            continue;
        };
        // Gated count: the repeat must carry the IDENTICAL predicate so the
        // count is present exactly when the repeat is.
        let reject = match &field.present_if {
            Some(repeat_pred) if repeat_pred == count_pred => None,
            Some(repeat_pred) => Some((
                format!(
                    "repeat='{}' vs count='{}'",
                    format_present_if_predicate_for_diag(repeat_pred),
                    format_present_if_predicate_for_diag(count_pred)
                ),
                format!(
                    "co-gating contract: count source field '{}' MUST carry \
                     the IDENTICAL sce:present-if predicate as the repeat — \
                     scope, field_id, flag_name, and negate must match",
                    target
                ),
            )),
            None => Some((
                format!(
                    "repeat unconditional, count='{}' gated on '{}'",
                    target,
                    format_present_if_predicate_for_diag(count_pred)
                ),
                format!(
                    "co-gating contract: an unconditional <sce:repeat> is \
                     always on the wire, so its count source '{}' must also be \
                     unconditional — gate the repeat with the same \
                     sce:present-if as '{}', or drop the present-if on '{}'",
                    target, target, target
                ),
            )),
        };
        if let Some((value, rule)) = reject {
            return Err(located(
                &field_element(datamodel, &field.id),
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!(
                        "<sce:repeat id='{}'> in codec '{}'",
                        field.id, label.identifier
                    ),
                    attr: "sce:present-if".into(),
                    value,
                    rule,
                },
            ));
        }
    }
    Ok(())
}

/// The co-gating rule of
/// [`validate_codec_repeat_present_if_co_gating`], for the sibling a
/// `sce:length-field="X"` names. A gated `X` is absent from the wire where
/// its gate is off, so the field it measures must be gated by the IDENTICAL
/// predicate: the two are then present together, and the decode reads the
/// length as the value `X`'s local holds, under the one test of that value,
/// with no unwrap that a frame could reach. Two shapes are rejected:
///   * the field UNCONDITIONAL — it would be read with no length when `X`'s
///     gate is off;
///   * the field gated by `P != Q` — the length could be absent while the
///     field is present.
///
/// An unconditional `X` suits any field, gated or not. A dotted
/// `<carrier>.<flag>` length is bits of a carrier, which no predicate gates,
/// and is not checked here.
fn validate_codec_length_present_if_co_gating(
    fields: &[CodecField],
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    for field in fields {
        let Some(target) = field.length_field().map(str::trim) else {
            continue;
        };
        if target.contains('.') {
            continue;
        }
        let Some(length_pred) = fields
            .iter()
            .find(|f| f.id.as_str() == target)
            .and_then(|f| f.present_if.as_ref())
        else {
            continue;
        };
        let reject = match &field.present_if {
            Some(field_pred) if field_pred == length_pred => None,
            Some(field_pred) => Some((
                format!(
                    "field='{}' vs length='{}'",
                    format_present_if_predicate_for_diag(field_pred),
                    format_present_if_predicate_for_diag(length_pred)
                ),
                format!(
                    "co-gating contract: length source field '{target}' MUST carry \
                     the IDENTICAL sce:present-if predicate as the field it \
                     measures — scope, field_id, flag_name, and negate must match"
                ),
            )),
            None => Some((
                format!(
                    "field unconditional, length='{target}' gated on '{}'",
                    format_present_if_predicate_for_diag(length_pred)
                ),
                format!(
                    "co-gating contract: an unconditional field is always on the \
                     wire, so its length source '{target}' must also be \
                     unconditional — gate the field with the same sce:present-if \
                     as '{target}', or drop the present-if on '{target}'"
                ),
            )),
        };
        if let Some((value, rule)) = reject {
            return Err(located(
                &field_element(datamodel, &field.id),
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("field '{}' in codec '{}'", field.id, label.identifier),
                    attr: "sce:present-if".into(),
                    value,
                    rule,
                },
            ));
        }
    }
    Ok(())
}

/// Render a `PresentIfPredicate` back to its source-text form for
/// diagnostic messages. Mirrors `parse_present_if_predicate` inverse
/// so the repair hint reads as the author wrote it. Disjunction
/// chains render as `<a> || <b> [|| ...]`.
fn format_present_if_predicate_for_diag(p: &PresentIfPredicate) -> String {
    let prefix = if p.negate { "!" } else { "" };
    let head = match p.scope {
        PresentIfScope::Local => format!("{prefix}{}.{}", p.field_id, p.flag_name),
        PresentIfScope::Input => format!("{prefix}{}", p.flag_name),
        PresentIfScope::Chain => format!(
            "{prefix}{}.has({})",
            p.field_id,
            crate::source_literal::as_written(&p.entry_id_text, p.entry_id.unwrap_or_default())
        ),
    };
    match &p.or_with {
        None => head,
        Some(tail) => format!("{head} || {}", format_present_if_predicate_for_diag(tail)),
    }
}

/// RFC §synth-5-B B3 DMA alignment cross-field validation. For every field
/// carrying `sce:dma-burst-align="N"`:
///
/// 1. The field's authored `sce:byte` MUST be divisible by N (the
///    primitive guarantees a wire-level alignment, so the offset
///    itself has to be aligned — author, not codegen, owns the byte
///    layout).
/// 2. Every preceding field MUST be Fixed bit-size (§synth-5-B
///    "fixed-offset positions only — no VLE-following alignment").
///    Variable-length predecessors (Vle / LengthRef / Tail / Repeat /
///    TlvChain) make the wire offset of the aligned field runtime-
///    dependent, so static padding cannot honor the constraint.
///
/// Both failure modes fold into `codec/dma-alignment-unsatisfiable`
/// (the repair is structural — either reorder fields, lower the
/// alignment requirement, or change the variable predecessor to a
/// fixed-width carrier). Power-of-2 / parse validation on N already
/// happened in `parse_codec_field_from_node`.
fn validate_codec_dma_alignment(
    fields: &[CodecField],
    label: DocumentLabel<'_>,
    datamodel: &roxmltree::Node,
) -> Result<(), Located<ForgeError>> {
    for (idx, field) in fields.iter().enumerate() {
        let Some(burst_align) = field.dma_burst_align else {
            continue;
        };
        // Gate 1: byte offset divisible by burst-align.
        if field.byte_offset % burst_align != 0 {
            return Err(located(
                &field_element(datamodel, &field.id),
                label.diagnostic_label,
                ValidationError::CodecDmaAlignmentUnsatisfiable {
                    codec: label.identifier.to_string(),
                    field: field.id.clone(),
                    burst_align,
                    reason: format!(
                        "field's authored sce:byte={} is not divisible by burst-align {} \
                         (offset must land on a {}-byte boundary; the closest aligned \
                         offsets are {} and {})",
                        field.byte_offset,
                        burst_align,
                        burst_align,
                        (field.byte_offset / burst_align) * burst_align,
                        ((field.byte_offset / burst_align) + 1) * burst_align,
                    ),
                },
            ));
        }
        // Gate 2: every preceding field must be Fixed.
        for prev in &fields[..idx] {
            if !matches!(prev.bit_size, BitSize::Fixed { .. }) {
                let kind = match &prev.bit_size {
                    BitSize::Tail => "tail",
                    BitSize::LengthRef { .. } => "length-ref",
                    BitSize::Vle { .. } => "vle",
                    BitSize::QuicVarint { .. } => "quic-varint",
                    BitSize::Repeat { .. } => "repeat",
                    BitSize::TlvChain { .. } => "tlv-chain",
                    BitSize::Embed => "embed",
                    BitSize::Fixed { .. } => unreachable!("matches! guard"),
                };
                return Err(located(
                    &field_element(datamodel, &field.id),
                    label.diagnostic_label,
                    ValidationError::CodecDmaAlignmentUnsatisfiable {
                        codec: label.identifier.to_string(),
                        field: field.id.clone(),
                        burst_align,
                        reason: format!(
                            "preceding field '{}' has bit-size '{}' (variable-length); static padding \
                             cannot honor sce:dma-burst-align when any prior field's wire size depends \
                             on runtime values (RFC §5.B \"fixed-offset positions only — no VLE-\
                             following alignment\")",
                            prev.id, kind,
                        ),
                    },
                ));
            }
        }
    }
    Ok(())
}

// ── RFC §synth-5-B codec test-vector parsing ────────────────────
//
// `<sce:test-vector hex="cafe">
//    <sce:decoded field="sn" value="1"/>
//    <sce:decoded field="payload" hex="ca fe"/>
//  </sce:test-vector>`
//
// Trunk shape: each row binds one wire byte sequence to a flat
// list of `<sce:decoded>` field assignments. Field name must
// resolve to a `CodecField` declared in the same codec; the
// value form (`value=` / `hex=` / `string=`) must match that
// field's `SceType` (parser rejects mismatches via
// `validation/attribute-rule-violated`). Variant / TLV-chain / parent-
// flags codecs reject downstream at the per-language sidecar
// emitter so the parser surface stays uniform.

fn parse_codec_test_vectors(
    root: &roxmltree::Node,
    fields: &[CodecField],
    label: DocumentLabel<'_>,
) -> Result<Vec<CodecTestVector>, Located<ForgeError>> {
    let mut vectors = Vec::new();
    for child in sce_children(root, "test-vector") {
        vectors.push(parse_one_codec_test_vector(&child, fields, label)?);
    }
    Ok(vectors)
}

fn parse_one_codec_test_vector(
    node: &roxmltree::Node,
    fields: &[CodecField],
    label: DocumentLabel<'_>,
) -> Result<CodecTestVector, Located<ForgeError>> {
    let hex_attr = node.attribute("hex").ok_or_else(|| {
        located(
            node,
            label.diagnostic_label,
            ValidationError::MissingAttribute {
                element: "sce:test-vector".into(),
                attr: "hex".into(),
            },
        )
    })?;
    let hex = decode_hex(&strip_hex_whitespace(hex_attr)).map_err(|reason| {
        located(
            node,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: "sce:test-vector".into(),
                attr: "hex".into(),
                value: hex_attr.to_string(),
                rule: reason,
            },
        )
    })?;

    let mut decoded_fields = Vec::new();
    // Every SCE child is judged below: a `<sce:decoded>` or a refusal.
    read_ledger::closed(node);
    for child in node.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        match child.tag_name().name() {
            "decoded" => {
                decoded_fields.push(parse_one_decoded_field(&child, fields, label)?);
            }
            // `<sce:decoded-variant>` / `-chain` / `-entry` are not
            // supported in a test vector: a row names one field's value.
            _ => {
                return Err(unexpected_child(
                    &child,
                    label.diagnostic_label,
                    "<sce:test-vector>".into(),
                    &["decoded"],
                ));
            }
        }
    }

    Ok(CodecTestVector {
        hex,
        // Kept only when it has no whitespace in it: the pseudocode
        // grammar puts `@line <n>` after this value, and a spelling
        // carrying a space would decide where that line breaks. See
        // the field doc.
        hex_text: if hex_attr.contains(char::is_whitespace) {
            String::new()
        } else {
            hex_attr.to_string()
        },
        decoded: DecodedValue::Plain {
            fields: decoded_fields,
        },
        source_line: node.document().text_pos_at(node.range().start).row as usize,
    })
}

fn parse_one_decoded_field(
    node: &roxmltree::Node,
    fields: &[CodecField],
    label: DocumentLabel<'_>,
) -> Result<DecodedField, Located<ForgeError>> {
    let name = node.attribute("field").ok_or_else(|| {
        located(
            node,
            label.diagnostic_label,
            ValidationError::MissingAttribute {
                element: "sce:decoded".into(),
                attr: "field".into(),
            },
        )
    })?;
    let codec_field = fields.iter().find(|f| f.id == name).ok_or_else(|| {
        located(
            node,
            label.diagnostic_label,
            // The codec's own fields are the set a row may name.
            ValidationError::InvalidAttribute {
                element: "sce:decoded".into(),
                attr: "field".into(),
                value: name.to_string(),
                allowed: fields.iter().map(|f| f.id.clone()).collect(),
            },
        )
    })?;

    let value_attr = node.attribute("value");
    let hex_attr = node.attribute("hex");
    let string_attr = node.attribute("string");
    if let Some(refusal) = exactly_one_form(
        node,
        label.diagnostic_label,
        "<sce:decoded>".into(),
        &[&["value"], &["hex"], &["string"]],
        |_| true,
    ) {
        return Err(refusal);
    }

    let typed = match &codec_field.sce_type {
        SceType::Bytes => {
            let raw = hex_attr.ok_or_else(|| {
                located(
                    node,
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: "sce:decoded".into(),
                        attr: "value-form".into(),
                        value: "value= or string=".into(),
                        rule: format!(
                            "field '{}' is declared bytes — must use hex=\"...\" form",
                            codec_field.id
                        ),
                    },
                )
            })?;
            let bytes = decode_hex(&strip_hex_whitespace(raw)).map_err(|reason| {
                located(
                    node,
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: "sce:decoded".into(),
                        attr: "hex".into(),
                        value: raw.to_string(),
                        rule: reason,
                    },
                )
            })?;
            DecodedFieldValue::Bytes(bytes)
        }
        SceType::String => {
            let s = string_attr.ok_or_else(|| {
                located(
                    node,
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: "sce:decoded".into(),
                        attr: "value-form".into(),
                        value: "value= or hex=".into(),
                        rule: format!(
                            "field '{}' is declared string — must use string=\"...\" form",
                            codec_field.id
                        ),
                    },
                )
            })?;
            DecodedFieldValue::String(s.to_string())
        }
        SceType::Bool => {
            let v = value_attr.ok_or_else(|| {
                located(
                    node,
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: "sce:decoded".into(),
                        attr: "value-form".into(),
                        value: "hex= or string=".into(),
                        rule: format!(
                            "field '{}' is declared bool — must use value=\"true|false\"",
                            codec_field.id
                        ),
                    },
                )
            })?;
            match v.trim() {
                "true" => DecodedFieldValue::Bool(true),
                "false" => DecodedFieldValue::Bool(false),
                _ => {
                    return Err(located(
                        node,
                        label.diagnostic_label,
                        ValidationError::InvalidAttribute {
                            element: "sce:decoded".into(),
                            attr: "value".into(),
                            value: v.to_string(),
                            allowed: vec!["true".into(), "false".into()],
                        },
                    ));
                }
            }
        }
        ty if ty.is_unsigned() || ty.is_signed() => {
            let v = value_attr.ok_or_else(|| {
                located(
                    node,
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: "sce:decoded".into(),
                        attr: "value-form".into(),
                        value: "hex= or string=".into(),
                        rule: format!(
                            "field '{}' is declared an integer type — must use value=\"...\" form",
                            codec_field.id
                        ),
                    },
                )
            })?;
            parse_decoded_int_literal(v, ty).map_err(|reason| {
                located(
                    node,
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: "sce:decoded".into(),
                        attr: "value".into(),
                        value: v.to_string(),
                        rule: reason,
                    },
                )
            })?
        }
        other => {
            return Err(located(
                node,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: "sce:decoded".into(),
                    attr: "field".into(),
                    value: name.to_string(),
                    rule: format!(
                        "field '{}' is declared {}, which is not supported in \
                         test vectors (bool/integer/bytes/string only); float closures defer to \
                         the first float-bearing codec consumer",
                        codec_field.id,
                        other.as_attr()
                    ),
                },
            ));
        }
    };

    Ok(DecodedField {
        name: name.to_string(),
        // The author's spelling, kept only where the value is a number.
        // A `Bytes` or `String` field carries its text in another
        // attribute and is not this companion's subject.
        value_text: match &typed {
            DecodedFieldValue::Uint(_) | DecodedFieldValue::Int(_) => {
                value_attr.unwrap_or_default().trim().to_string()
            }
            _ => String::new(),
        },
        value: typed,
    })
}

/// Strip ASCII whitespace from a hex string so authors can use
/// space-separated nibbles for readability (`"01 02 03"` ≡ `"010203"`).
fn strip_hex_whitespace(s: &str) -> String {
    s.chars().filter(|c| !c.is_ascii_whitespace()).collect()
}

/// An integer test-vector value, read by the grammar every integer-valued
/// attribute shares and held to the field's type
/// ([`SceType::numeric_literal`]) — so `value="300"` on a `uint8` field is
/// refused here instead of being narrowed to 44 when the test is emitted.
fn parse_decoded_int_literal(s: &str, ty: &SceType) -> Result<DecodedFieldValue, String> {
    Ok(match int_literal_of(s, ty)? {
        IntOfType::Signed(n) => DecodedFieldValue::Int(n),
        IntOfType::Unsigned(n) => DecodedFieldValue::Uint(n),
    })
}

/// An integer literal already held to its type's range, split by
/// signedness into the widths the test-vector models store.
enum IntOfType {
    Signed(i64),
    Unsigned(u64),
}

/// `s` as a value of the integer type `ty`, or the rule it breaks. The
/// conversions cannot fail once [`SceType::numeric_literal`] has held the
/// value to the type's range; they are checked anyway rather than cast, so
/// a type wider than 64 bits added later is refused instead of truncated.
fn int_literal_of(s: &str, ty: &SceType) -> Result<IntOfType, String> {
    match ty.numeric_literal(s)? {
        NumericLiteral::Int(n) if ty.is_signed() => i64::try_from(n)
            .map(IntOfType::Signed)
            .map_err(|_| format!("a value representable in 64 bits ({})", ty.as_attr())),
        NumericLiteral::Int(n) => u64::try_from(n)
            .map(IntOfType::Unsigned)
            .map_err(|_| format!("a value representable in 64 bits ({})", ty.as_attr())),
        NumericLiteral::Float(_) => Err(format!("an integer ({})", ty.as_attr())),
    }
}

// ── Validator parsing ──────────────────────────────────────

fn parse_validator(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<ValidatorModel, Located<ForgeError>> {
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Validator,
                element: "datamodel".into(),
            },
        )
    })?;

    let mut inputs = Vec::new();
    let mut ranges = Vec::new();
    let mut rate_of_changes = Vec::new();
    let mut plausibility: Option<String> = None;
    let mut plausibility_spelling = None;

    for data in data_children(&datamodel) {
        let field = parse_forge_field(&data, label.diagnostic_label)?;
        match field.direction {
            Direction::In => {
                // Extract validator rules from sce: attributes on input <data>
                // elements. Every bound is read as a value of the field's own
                // type and stored in the spelling every backend accepts.
                //
                // ⚠ These strings used to reach the templates as written:
                // `sce:range-min="low"` was emitted into the check verbatim,
                // on a bool field as readily as on a number, and `min > max`
                // generated a validator that rejects every input.
                // Each bound keeps the author's spelling beside its value: a
                // refusal names what was written, the generated check reads
                // the value.
                type Bound = Option<(String, NumericLiteral)>;
                let bound = |attr: &str| -> Result<Bound, Located<ForgeError>> {
                    let Some(text) = sce_attr(&data, attr) else {
                        return Ok(None);
                    };
                    field
                        .sce_type
                        .numeric_literal(&text)
                        .map(|value| Some((text.clone(), value)))
                        .map_err(|rule| {
                            located(
                                &data,
                                label.diagnostic_label,
                                ValidationError::AttributeRuleViolated {
                                    element: format!("field '{}'", field.id),
                                    attr: format!("sce:{attr}"),
                                    value: text,
                                    rule,
                                },
                            )
                        })
                };
                let min = bound("range-min")?;
                let max = bound("range-max")?;
                if let (Some((lo_text, lo)), Some((hi_text, hi))) = (&min, &max) {
                    if lo > hi {
                        return Err(located(
                            &data,
                            label.diagnostic_label,
                            ValidationError::AttributeRuleViolated {
                                element: format!("field '{}'", field.id),
                                attr: "sce:range-max".into(),
                                value: hi_text.clone(),
                                rule: format!("at least sce:range-min ({lo_text})"),
                            },
                        ));
                    }
                }
                if min.is_some() || max.is_some() {
                    let spelled = |bound: &Bound| {
                        bound
                            .as_ref()
                            .map_or_else(String::new, |(text, _)| text.clone())
                    };
                    ranges.push(RangeRule {
                        id: field.id.clone(),
                        min_text: spelled(&min),
                        max_text: spelled(&max),
                        min: min.map(|(_, value)| value.to_source()),
                        max: max.map(|(_, value)| value.to_source()),
                    });
                }

                if let Some((max_delta_text, max_delta)) = bound("max-delta")? {
                    if !max_delta.is_positive() {
                        return Err(located(
                            &data,
                            label.diagnostic_label,
                            ValidationError::AttributeRuleViolated {
                                element: format!("field '{}'", field.id),
                                attr: "sce:max-delta".into(),
                                value: max_delta_text,
                                rule: "a positive change — a limit of zero or less rejects \
                                       every sample that differs from the last"
                                    .into(),
                            },
                        ));
                    }
                    let sample_interval_str =
                        sce_attr(&data, "sample-interval").unwrap_or_else(|| "100ms".to_string());
                    let sample_interval_ms = parse_time_interval(&sample_interval_str)
                        .map_err(|e| located(&data, label.diagnostic_label, e))?;
                    rate_of_changes.push(RateOfChangeRule {
                        id: field.id.clone(),
                        max_delta: max_delta.to_source(),
                        sample_interval_ms,
                    });
                }

                inputs.push(field);
            }
            Direction::Out => {
                // Extract sce:plausibility expression from output <data> element.
                if let Some(expr) = sce_attr(&data, "plausibility") {
                    if plausibility.is_some() {
                        return Err(located(
                            &data,
                            label.diagnostic_label,
                            ValidationError::SingletonViolation {
                                kind: ForgeKind::Validator,
                                attr: "sce:plausibility".into(),
                            },
                        ));
                    }
                    plausibility = Some(expr);
                    plausibility_spelling =
                        AttributeSpelling::of(&data, Some(SCE_NAMESPACE), "plausibility");
                }
            }
            Direction::Internal => {
                return Err(located(
                    &data,
                    label.diagnostic_label,
                    ValidationError::InvalidDirection {
                        kind: ForgeKind::Validator,
                        direction: "internal".into(),
                        field: field.id,
                    },
                ));
            }
        }
    }

    if inputs.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Validator,
                what: "input field".into(),
            },
        ));
    }

    if ranges.is_empty() && rate_of_changes.is_empty() && plausibility.is_none() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Validator,
                what: "rule (sce:range-min/max, sce:max-delta, or sce:plausibility)".into(),
            },
        ));
    }

    Ok(ValidatorModel {
        name: label.identifier.to_string(),
        inputs,
        rules: ValidatorRules {
            ranges,
            rate_of_changes,
            plausibility,
            plausibility_spelling,
        },
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

// ── Procedure parsing ──────────────────────────────────────

fn parse_procedure(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<ProcedureModel, Located<ForgeError>> {
    let initial = root
        .attribute("initial")
        .ok_or_else(|| {
            located(
                root,
                label.diagnostic_label,
                ValidationError::MissingAttribute {
                    element: "Procedure <scxml>".into(),
                    attr: "initial".into(),
                },
            )
        })?
        .to_string();

    // Parse input and internal fields from <datamodel>
    let mut inputs = Vec::new();
    let mut internals = Vec::new();
    let mut helpers = Vec::new();
    if let Some(datamodel) = find_child(root, "datamodel") {
        for data in data_children(&datamodel) {
            let field = parse_forge_field(&data, label.diagnostic_label)?;
            match field.direction {
                Direction::In => inputs.push(field),
                Direction::Internal => {
                    // An internal with no `expr` starts at its type's default,
                    // and an enum has none: zero need not be a declared
                    // variant, and the generated Rust enum derives no
                    // `Default`. The document must say where it starts.
                    if matches!(field.sce_type, SceType::Enum(_)) && field.expr.is_none() {
                        return Err(located(
                            &data,
                            label.diagnostic_label,
                            ValidationError::MissingAttribute {
                                element: format!("field '{}'", field.id),
                                attr: "expr".into(),
                            },
                        ));
                    }
                    internals.push(field)
                }
                Direction::Out => {
                    // Output fields are not used as execute() parameters
                }
            }
        }
        // Collect <sce:helper> DI declarations — user-provided closure members
        // injected via per-language setters. The parser treats them as typed
        // free-function signatures so the expression pipeline can infer return
        // types through enclosing arithmetic / member access. Duplicate names
        // are rejected here so the downstream generator emits clean per-field
        // errors rather than a decipher-the-duplicate-struct-field tailspin.
        for child in sce_children(&datamodel, "helper") {
            let helper = parse_procedure_helper(&child, label.diagnostic_label)?;
            if helpers
                .iter()
                .any(|h: &ProcedureHelper| h.name == helper.name)
            {
                return Err(located(
                    &child,
                    label.diagnostic_label,
                    ValidationError::DuplicateId {
                        kind: ForgeKind::Procedure,
                        what: "<sce:helper>".into(),
                        id: helper.name,
                    },
                ));
            }
            helpers.push(helper);
        }
    }

    // Parse <state> and <final> elements
    let mut states = Vec::new();
    let mut state_ids = std::collections::BTreeSet::new();

    for child in root.children().filter(|n| n.is_element()) {
        let tag = child.tag_name().name();
        let is_final = tag == "final";
        if tag != "state" && tag != "final" {
            continue;
        }

        let id = child
            .attribute("id")
            .ok_or_else(|| {
                located(
                    &child,
                    label.diagnostic_label,
                    ValidationError::MissingAttribute {
                        element: format!("<{tag}>"),
                        attr: "id".into(),
                    },
                )
            })?
            .to_string();

        if !state_ids.insert(id.clone()) {
            return Err(located(
                &child,
                label.diagnostic_label,
                ValidationError::DuplicateId {
                    kind: ForgeKind::Procedure,
                    what: "state id".into(),
                    id,
                },
            ));
        }

        let transitions = if is_final {
            Vec::new()
        } else {
            parse_procedure_transitions(&child, label.diagnostic_label)?
        };

        // Parse <onentry> → <send> actions
        let on_entry_sends = parse_procedure_onentry(&child, label.diagnostic_label)?;

        // Parse <donedata> on <final> elements
        let done_params = if is_final {
            parse_procedure_donedata(&child, label.diagnostic_label)?
        } else {
            Vec::new()
        };

        let line = Some(row_of(&child));
        states.push(ProcedureState {
            id,
            is_final,
            transitions,
            on_entry_sends,
            done_params,
            line,
        });
    }

    if states.is_empty() {
        return Err(located(
            root,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Procedure,
                what: "<state> or <final> element".into(),
            },
        ));
    }

    // Validate: initial state must exist
    if !state_ids.contains(&initial) {
        return Err(located(
            root,
            label.diagnostic_label,
            ValidationError::InvalidReference {
                kind: ForgeKind::Procedure,
                name: initial.clone(),
                what: "state".into(),
                available: state_ids.iter().cloned().collect(),
            },
        ));
    }

    // Validate: must have at least one final state
    if !states.iter().any(|s| s.is_final) {
        return Err(located(
            root,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Procedure,
                what: "<final> element".into(),
            },
        ));
    }

    // Validate: all transition targets must reference existing states.
    // Anchor the diagnostic at the offending <transition>'s own line —
    // ProcedureTransition carries it directly so we don't need a twin
    // `state_nodes` Vec whose lockstep invariant a future loop edit
    // could silently break.
    for state in &states {
        for tr in &state.transitions {
            if !state_ids.contains(&tr.target) {
                return Err(located_at_line(
                    label.diagnostic_label,
                    tr.line,
                    ValidationError::InvalidReference {
                        kind: ForgeKind::Procedure,
                        name: format!("transition target '{}' in state '{}'", tr.target, state.id),
                        what: "state".into(),
                        available: state_ids.iter().cloned().collect(),
                    },
                ));
            }
        }
    }

    // Validate: non-final states must have at least one transition. The
    // raise anchors at the owning <state> via the line ProcedureState
    // captured during construction.
    for state in &states {
        if !state.is_final && state.transitions.is_empty() {
            return Err(located_at_line(
                label.diagnostic_label,
                state.line,
                ValidationError::EmptyCollection {
                    kind: ForgeKind::Procedure,
                    what: format!("<transition> in non-final state '{}'", state.id),
                },
            ));
        }
    }

    let model = ProcedureModel {
        name: label.identifier.to_string(),
        inputs,
        internals,
        helpers,
        initial,
        states,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    };

    // Bounded-bytes static consistency: catch
    // self-contradicting bytes max-size declarations before any
    // backend codegen runs. The runtime enforcement path (error.execution
    // raised at the actual cap-violation site in the generated
    // procedure runtime) covers data exceeding a consistently
    // declared cap; this static pass covers the orthogonal class of
    // declarations whose source cap is *itself* larger than the
    // destination cap. Anchored at the procedure root so the
    // diagnostic carries its identifier in the message.
    if let Err(err) = crate::forge::validate::validate_bytes_max_size_consistency(&model) {
        return Err(located_at_line(label.diagnostic_label, None, err));
    }

    // A payload that is not bytes cannot be lowered by any backend — the
    // runtimes type it as a wire blob — so it is refused here rather than
    // emitted as source that does not compile.
    crate::forge::validate::validate_payload_is_bytes(&model, label.diagnostic_label)?;

    Ok(model)
}

/// Parse `<sce:helper name="..." args="bytes,uint32" returns="bytes"/>`.
/// Zero-arg helpers use `args=""`. Both `args` and `returns` accept the full
/// `SceType::from_attr` vocabulary.
///
/// The name flows verbatim into generated source, per-language error
/// messages and rename-map keys, so it must be a code identifier — which
/// `scxml_identifier::reject_malformed` enforced on this attribute, empty
/// value included, before any kind was parsed.
fn parse_procedure_helper(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<ProcedureHelper, Located<ForgeError>> {
    let helper_name = node
        .attribute("name")
        .ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::MissingAttribute {
                    element: "<sce:helper>".into(),
                    attr: "name".into(),
                },
            )
        })?
        .to_string();
    let args_raw = node.attribute("args").unwrap_or("");
    let mut args = Vec::new();
    for part in args_raw
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        let sce_ty = read_type_attr(
            node,
            doc_name,
            TypeGrammar::Scalar,
            format!("<sce:helper name=\"{helper_name}\">"),
            "args",
            part,
        )?;
        args.push(sce_ty);
    }
    let returns_raw = node.attribute("returns").ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::MissingAttribute {
                element: format!("<sce:helper name=\"{helper_name}\">"),
                attr: "returns".into(),
            },
        )
    })?;
    let returns = read_type_attr(
        node,
        doc_name,
        TypeGrammar::Scalar,
        format!("<sce:helper name=\"{helper_name}\">"),
        "returns",
        returns_raw,
    )?;
    // Bounded-bytes contract: the cap on a bytes-typed return's output
    // buffer — optional there, and meaningless on any other return.
    //
    // ⚠ This said a validator pass flagged the cap on a non-bytes return;
    // none did, and a helper returning `uint16` with a cap was accepted and
    // the cap dropped (measured 2026-09-23). It is judged here, on the
    // element that carries it.
    let returns_max_size = if matches!(returns, SceType::Bytes) {
        read_unsigned_attr(
            node,
            doc_name,
            &format!("<sce:helper name=\"{helper_name}\">"),
            ("returns-max-size", true),
            UnsignedInt::Positive,
        )?
    } else if let Some(stray) = sce_attr(node, "returns-max-size") {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("<sce:helper name=\"{helper_name}\">"),
                attr: "sce:returns-max-size".into(),
                value: stray,
                rule: "omitted — returns-max-size bounds a bytes return only".into(),
            },
        ));
    } else {
        None
    };

    Ok(ProcedureHelper {
        name: helper_name,
        args,
        returns,
        returns_max_size,
    })
}

/// Parse `<transition>` children of a procedure state.
/// Level 1: target + cond only.
/// Level 2: + event + `<assign>` children.
fn parse_procedure_transitions(
    state: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<ProcedureTransition>, Located<ForgeError>> {
    let mut transitions = Vec::new();

    for child in state.children().filter(|n| n.is_element()) {
        if child.tag_name().name() != "transition" {
            continue;
        }

        let target = child
            .attribute("target")
            .ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: format!(
                            "<transition> in state '{}'",
                            state.attribute("id").unwrap_or("?")
                        ),
                        attr: "target".into(),
                    },
                )
            })?
            .to_string();

        let cond = child.attribute("cond").map(|s| s.to_string());
        let cond_spelling = AttributeSpelling::of(&child, None, "cond");
        let event = child.attribute("event").map(|s| s.to_string());

        // Parse <assign> children within the transition (Level 2)
        let assigns = parse_procedure_assigns(&child, doc_name)?;

        let line = Some(row_of(&child));
        transitions.push(ProcedureTransition {
            target,
            cond,
            cond_spelling,
            event,
            assigns,
            line,
        });
    }

    Ok(transitions)
}

/// Parse `<assign>` children within a `<transition>` element.
fn parse_procedure_assigns(
    transition: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<ProcedureAssign>, Located<ForgeError>> {
    let mut assigns = Vec::new();
    for child in transition.children().filter(|n| n.is_element()) {
        if child.tag_name().name() != "assign" {
            continue;
        }
        let location_attr = child
            .attribute("location")
            .ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: "<assign>".into(),
                        attr: "location".into(),
                    },
                )
            })?
            .to_string();
        let expr = child
            .attribute("expr")
            .ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: "<assign>".into(),
                        attr: "expr".into(),
                    },
                )
            })?
            .to_string();
        assigns.push(ProcedureAssign {
            location: location_attr,
            location_spelling: AttributeSpelling::of(&child, None, "location"),
            expr,
            expr_spelling: AttributeSpelling::of(&child, None, "expr"),
        });
    }
    Ok(assigns)
}

/// Parse `<onentry>` → `<send>` actions within a procedure state.
fn parse_procedure_onentry(
    state: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<ProcedureSendAction>, Located<ForgeError>> {
    let mut sends = Vec::new();
    for onentry in state
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "onentry")
    {
        for child in onentry.children().filter(|n| n.is_element()) {
            if child.tag_name().name() != "send" {
                continue;
            }
            // ⚠ A `<send delay=…>` here is an author asking for a clock, and
            // `procedure` has none: `run_procedure` is a bounded synchronous
            // loop with no suspension point, on every runtime in this crate.
            // Saying only "add sce:service" answers a question they did not
            // ask — it names the attribute a service call needs, for a site
            // that wanted a timer. Measured 2026-09-17 while converting a
            // spec section with a two-minute deadline: the refusal was
            // correct and told the author nothing about where the deadline
            // belongs.
            if sce_attr(&child, "service").is_none()
                && (child.attribute("delay").is_some() || child.attribute("delayexpr").is_some())
            {
                return Err(located(
                    &child,
                    doc_name,
                    ValidationError::IncompatibleAttributes {
                        element: "<send> in procedure <onentry>".into(),
                        detail: "a delayed send has no meaning in a procedure — it runs to \
                                 completion synchronously and never waits. Put the delay in a \
                                 sce:kind=\"timer\" document (<sce:period>, <sce:fire-event>) \
                                 and let this procedure take a transition on the event it fires"
                            .into(),
                    },
                ));
            }
            let service = sce_attr(&child, "service").ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: "<send> in procedure <onentry>".into(),
                        attr: "sce:service".into(),
                    },
                )
            })?;
            let subfunc = sce_attr(&child, "subfunc");
            let addr = sce_attr(&child, "addr");
            let payload = sce_attr(&child, "payload");
            // Bounded-bytes contract: cap on
            // the bytes the service handler may return as `_event.data`.
            let response_max_size =
                sce_attr(&child, "response-max-size").and_then(|s| parse_int(&s));
            sends.push(ProcedureSendAction {
                service,
                subfunc,
                addr,
                addr_spelling: AttributeSpelling::of(&child, Some(SCE_NAMESPACE), "addr"),
                payload,
                payload_spelling: AttributeSpelling::of(&child, Some(SCE_NAMESPACE), "payload"),
                response_max_size,
            });
        }
    }
    Ok(sends)
}

/// Parse `<donedata>` → `<param>` children within a `<final>` element.
fn parse_procedure_donedata(
    final_elem: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<ProcedureDoneParam>, Located<ForgeError>> {
    let mut params = Vec::new();
    for donedata in final_elem
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "donedata")
    {
        for child in donedata.children().filter(|n| n.is_element()) {
            if child.tag_name().name() != "param" {
                continue;
            }
            let param_name = child
                .attribute("name")
                .ok_or_else(|| {
                    located(
                        &child,
                        doc_name,
                        ValidationError::MissingAttribute {
                            element: "<param> in <donedata>".into(),
                            attr: "name".into(),
                        },
                    )
                })?
                .to_string();
            let expr = child
                .attribute("expr")
                .ok_or_else(|| {
                    located(
                        &child,
                        doc_name,
                        ValidationError::MissingAttribute {
                            element: "<param> in <donedata>".into(),
                            attr: "expr".into(),
                        },
                    )
                })?
                .to_string();
            params.push(ProcedureDoneParam {
                name: param_name,
                expr,
                expr_spelling: AttributeSpelling::of(&child, None, "expr"),
            });
        }
    }
    Ok(params)
}

/// Parse time interval like "100ms" or "1s" into milliseconds.
fn parse_time_interval(s: &str) -> Result<u32, Box<ValidationError>> {
    let s = s.trim();
    if let Some(ms_str) = s.strip_suffix("ms") {
        ms_str.parse::<u32>().map_err(|_| {
            Box::new(ValidationError::NumericParse {
                element: "time interval".into(),
                attr: "value".into(),
                value: s.to_string(),
                detail: "expected integer with 'ms' suffix".into(),
            })
        })
    } else if let Some(s_str) = s.strip_suffix('s') {
        s_str.parse::<u32>().map(|secs| secs * 1000).map_err(|_| {
            Box::new(ValidationError::NumericParse {
                element: "time interval".into(),
                attr: "value".into(),
                value: s.to_string(),
                detail: "expected integer with 's' suffix".into(),
            })
        })
    } else {
        Err(Box::new(ValidationError::NumericParse {
            element: "time interval".into(),
            attr: "value".into(),
            value: s.to_string(),
            detail: "must end with 'ms' or 's'".into(),
        }))
    }
}

// ── Filter parsing ────────────────────────────────────────────

fn parse_filter(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<FilterModel, Located<ForgeError>> {
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Filter,
                element: "datamodel".into(),
            },
        )
    })?;

    let mut input: Option<ForgeField> = None;
    let mut input_node: Option<roxmltree::Node> = None;
    let mut output: Option<ForgeField> = None;
    let mut output_node: Option<roxmltree::Node> = None;
    let mut filter_type: Option<FilterType> = None;
    let mut window: Option<u32> = None;
    let mut alpha: Option<f64> = None;

    for data in data_children(&datamodel) {
        let dir = sce_attr(&data, "direction");
        match dir.as_deref() {
            Some("in") => {
                input = Some(parse_forge_field(&data, label.diagnostic_label)?);
                input_node = Some(data);
            }
            Some("out") => {
                output = Some(parse_forge_field(&data, label.diagnostic_label)?);
                output_node = Some(data);

                let ft_str = sce_attr(&data, "filter").ok_or_else(|| {
                    located(
                        &data,
                        label.diagnostic_label,
                        ValidationError::MissingAttribute {
                            element: "Filter output".into(),
                            attr: "sce:filter".into(),
                        },
                    )
                })?;
                filter_type = Some(FilterType::from_attr(&ft_str).ok_or_else(|| {
                    located(
                        &data,
                        label.diagnostic_label,
                        ValidationError::InvalidAttribute {
                            element: "Filter output".into(),
                            attr: "sce:filter".into(),
                            value: ft_str.clone(),
                            allowed: FilterType::ALL_NAMES.iter().map(|s| (*s).into()).collect(),
                        },
                    )
                })?);

                // ⚠ A malformed value used to read as an absent one — the
                // parse was `.ok()` — so `sce:window="five"` was reported as
                // a MISSING window, and `sce:window="0"` was accepted
                // although every runtime refuses it (Rust and Go panic, C++
                // fails a static_assert). `sce:alpha` had no range at all:
                // `NaN` reached the Rust template as `NaN_f64`.
                let refuse = |attr: &str, value: String, rule: &str| {
                    located(
                        &data,
                        label.diagnostic_label,
                        ValidationError::AttributeRuleViolated {
                            element: "Filter output".into(),
                            attr: attr.into(),
                            value,
                            rule: rule.into(),
                        },
                    )
                };
                window = match sce_attr(&data, "window") {
                    None => None,
                    Some(text) => match text.trim().parse::<u32>() {
                        Ok(n) if n >= 1 => Some(n),
                        _ => {
                            return Err(refuse(
                                "sce:window",
                                text,
                                "a positive integer — the number of samples the window holds",
                            ))
                        }
                    },
                };
                alpha = match sce_attr(&data, "alpha") {
                    None => None,
                    Some(text) => match text.trim().parse::<f64>() {
                        Ok(a) if a.is_finite() && a > 0.0 && a <= 1.0 => Some(a),
                        _ => {
                            return Err(refuse(
                                "sce:alpha",
                                text,
                                "a number in (0, 1] — the weight each new sample carries",
                            ))
                        }
                    },
                };
            }
            _ => {
                return Err(located(
                    &data,
                    label.diagnostic_label,
                    ValidationError::InvalidDirection {
                        kind: ForgeKind::Filter,
                        direction: dir.unwrap_or_default(),
                        field: String::new(),
                    },
                ));
            }
        }
    }

    let input = input.ok_or_else(|| {
        located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Filter,
                element: "input field (sce:direction=\"in\")".into(),
            },
        )
    })?;
    let output = output.ok_or_else(|| {
        located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Filter,
                element: "output field (sce:direction=\"out\")".into(),
            },
        )
    })?;
    let filter_type = filter_type.ok_or_else(|| {
        located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::MissingAttribute {
                element: "Filter output".into(),
                attr: "sce:filter".into(),
            },
        )
    })?;

    // Validate required parameters per filter type. The `sce:filter`
    // attribute that determined which param is required lives on the
    // output `<data>`; anchor the diagnostic there so a consumer can
    // jump to the offending element instead of the surrounding
    // `<datamodel>`. The `unwrap_or` is defensive — `filter_type`
    // requires a present output, so output_node is always populated
    // by the time we reach this match.
    let param_anchor = output_node.as_ref().unwrap_or(&datamodel);
    match filter_type {
        FilterType::MovingAverage => {
            if window.is_none() {
                return Err(located(
                    param_anchor,
                    label.diagnostic_label,
                    ValidationError::MissingAttribute {
                        element: "Moving-average filter".into(),
                        attr: "sce:window".into(),
                    },
                ));
            }
        }
        FilterType::LowPass => {
            if alpha.is_none() {
                return Err(located(
                    param_anchor,
                    label.diagnostic_label,
                    ValidationError::MissingAttribute {
                        element: "Low-pass filter".into(),
                        attr: "sce:alpha".into(),
                    },
                ));
            }
        }
        FilterType::Debounce => {
            if window.is_none() {
                return Err(located(
                    param_anchor,
                    label.diagnostic_label,
                    ValidationError::MissingAttribute {
                        element: "Debounce filter".into(),
                        attr: "sce:window".into(),
                    },
                ));
            }
        }
    }

    // The field types each filter's runtime can carry. The Rust, C++ and Go
    // runtimes agree: moving-average and low-pass are generic over a FLOAT
    // type and take their input through a numeric cast; debounce latches
    // one of its own samples, so its output IS its input type, and it needs
    // equality and a default value — a number or a bool, not a string, not
    // bytes, and not an enum (whose Rust type derives no `Default`).
    //
    // ⚠ Nothing checked this. A `bool` moving average, or a `uint8` output
    // on a low-pass, generated with exit 0 and failed to compile in every
    // backend whose runtime states the contract (measured 2026-09-21).
    let input_anchor = input_node.as_ref().unwrap_or(&datamodel);
    let wrong_input = |rule: &str| {
        located(
            input_anchor,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: format!("field '{}'", input.id),
                attr: "sce:type".into(),
                value: input.sce_type.as_attr(),
                rule: rule.into(),
            },
        )
    };
    let wrong_output = |allowed: Vec<String>| {
        located(
            param_anchor,
            label.diagnostic_label,
            ValidationError::InvalidAttribute {
                element: format!("field '{}'", output.id),
                attr: "sce:type".into(),
                value: output.sce_type.as_attr(),
                allowed,
            },
        )
    };
    match filter_type {
        FilterType::MovingAverage | FilterType::LowPass => {
            if !input.sce_type.is_numeric() {
                return Err(wrong_input(
                    "a numeric type — an averaging filter does arithmetic on its input",
                ));
            }
            if !output.sce_type.is_float() {
                return Err(wrong_output(SceType::scalar_attr_names_where(
                    SceType::is_float,
                )));
            }
        }
        FilterType::Debounce => {
            if !(input.sce_type.is_numeric() || matches!(input.sce_type, SceType::Bool)) {
                return Err(wrong_input(
                    "a numeric or bool type — debounce compares samples and starts from a default",
                ));
            }
            if output.sce_type != input.sce_type {
                return Err(wrong_output(vec![input.sce_type.as_attr()]));
            }
        }
    }

    Ok(FilterModel {
        name: label.identifier.to_string(),
        input,
        output,
        filter_type,
        window,
        alpha,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

// ── Interpolation parsing ─────────────────────────────────────

fn parse_interpolation(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<InterpolationModel, Located<ForgeError>> {
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Interpolation,
                element: "datamodel".into(),
            },
        )
    })?;

    let mut inputs = Vec::new();
    let mut input_nodes: Vec<roxmltree::Node> = Vec::new();
    let mut output: Option<ForgeField> = None;
    let mut output_node: Option<roxmltree::Node> = None;
    let mut method: Option<InterpolationMethod> = None;
    let mut out_of_bounds = OutOfBounds::default();
    let mut values = Vec::new();

    for data in data_children(&datamodel) {
        let dir = sce_attr(&data, "direction");
        match dir.as_deref() {
            Some("in") => {
                inputs.push(parse_forge_field(&data, label.diagnostic_label)?);
                input_nodes.push(data);
            }
            Some("out") => {
                output = Some(parse_forge_field(&data, label.diagnostic_label)?);
                output_node = Some(data);

                let method_str = sce_attr(&data, "interpolation").ok_or_else(|| {
                    located(
                        &data,
                        label.diagnostic_label,
                        ValidationError::MissingAttribute {
                            element: "Interpolation output".into(),
                            attr: "sce:interpolation".into(),
                        },
                    )
                })?;
                method = Some(InterpolationMethod::from_attr(&method_str).ok_or_else(|| {
                    located(
                        &data,
                        label.diagnostic_label,
                        ValidationError::InvalidAttribute {
                            element: "Interpolation output".into(),
                            attr: "sce:interpolation".into(),
                            value: method_str.clone(),
                            allowed: InterpolationMethod::ALL_NAMES
                                .iter()
                                .map(|s| (*s).into())
                                .collect(),
                        },
                    )
                })?);

                if let Some(oob_str) = sce_attr(&data, "out-of-bounds") {
                    out_of_bounds = OutOfBounds::from_attr(&oob_str).ok_or_else(|| {
                        located(
                            &data,
                            label.diagnostic_label,
                            ValidationError::InvalidAttribute {
                                element: "Interpolation output".into(),
                                attr: "sce:out-of-bounds".into(),
                                value: oob_str.clone(),
                                allowed: OutOfBounds::ALL_NAMES
                                    .iter()
                                    .map(|s| (*s).into())
                                    .collect(),
                            },
                        )
                    })?;
                }

                // The `sce:axis-<input>` attributes are read after the loop:
                // an input declared below this output is still an input.

                // Parse table values from text content
                let text = data.text().unwrap_or("").trim().to_string();
                if !text.is_empty() {
                    values = parse_finite_list(&text).map_err(|detail| {
                        located(
                            &data,
                            label.diagnostic_label,
                            ValidationError::NumericParse {
                                element: "Interpolation output".into(),
                                attr: "table values".into(),
                                value: text.clone(),
                                detail,
                            },
                        )
                    })?;
                }
            }
            _ => {
                return Err(located(
                    &data,
                    label.diagnostic_label,
                    ValidationError::InvalidDirection {
                        kind: ForgeKind::Interpolation,
                        direction: dir.unwrap_or_default(),
                        field: String::new(),
                    },
                ));
            }
        }
    }

    let output = output.ok_or_else(|| {
        located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Interpolation,
                element: "output field (sce:direction=\"out\")".into(),
            },
        )
    })?;
    let method = method.ok_or_else(|| {
        located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::MissingAttribute {
                element: "Interpolation output".into(),
                attr: "sce:interpolation".into(),
            },
        )
    })?;

    if inputs.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Interpolation,
                what: "input field".into(),
            },
        ));
    }

    // Every runtime interpolates in double precision — Rust's and Go's take
    // `f64` slices, C++'s `const double (&)[N]` — and the tables are
    // declared in the output's type, so the output IS `float64` and each
    // input is a number the lookup can convert.
    let out_node = output_node.expect("a present output recorded its node");
    for (inp, node) in inputs.iter().zip(&input_nodes) {
        if !inp.sce_type.is_numeric() {
            return Err(located(
                node,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("field '{}'", inp.id),
                    attr: "sce:type".into(),
                    value: inp.sce_type.as_attr(),
                    rule: "a numeric type — an interpolation axis is a number line".into(),
                },
            ));
        }
    }
    if output.sce_type != SceType::Float64 {
        return Err(located(
            &out_node,
            label.diagnostic_label,
            ValidationError::InvalidAttribute {
                element: format!("field '{}'", output.id),
                attr: "sce:type".into(),
                value: output.sce_type.as_attr(),
                allowed: vec![SceType::Float64.as_attr()],
            },
        ));
    }

    // Each `sce:axis-<input>` names a declared input. ⚠ The `axis-` prefix
    // is exempt from the unknown-attribute check, which meant a misspelt
    // `sce:axis-rmp` was accepted and then silently had no input to index.
    for attr in out_node.attributes() {
        if attr.namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        if let Some(indexed) = attr.name().strip_prefix("axis-") {
            if !inputs.iter().any(|inp| inp.id == indexed) {
                let axis_names: Vec<String> = inputs
                    .iter()
                    .map(|inp| format!("axis-{}", inp.id))
                    .collect();
                return Err(unknown_sce_attr(
                    &out_node,
                    label.diagnostic_label,
                    attr.name(),
                    axis_names.iter().map(String::as_str),
                ));
            }
        }
    }

    // One axis per input that declares one, in input order. ⚠ This used to
    // run inside the loop, over the inputs seen SO FAR — so an input
    // declared below its output lost its axis without a word, and the
    // refusal that followed blamed the axis count.
    let mut axes = Vec::new();
    for inp in &inputs {
        let attr = format!("axis-{}", inp.id);
        let Some(bp_str) = sce_attr(&out_node, &attr) else {
            continue;
        };
        let breakpoints = parse_finite_list(&bp_str).map_err(|detail| {
            located(
                &out_node,
                label.diagnostic_label,
                ValidationError::NumericParse {
                    element: format!("Interpolation axis-{}", inp.id),
                    attr: format!("sce:{attr}"),
                    value: bp_str.clone(),
                    detail,
                },
            )
        })?;
        // The lookup locates a sample by walking the breakpoints in order,
        // so they must rise strictly; a repeat would divide by zero.
        if let Some(pair) = breakpoints.windows(2).find(|w| w[1] <= w[0]) {
            return Err(located(
                &out_node,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: "Interpolation output".into(),
                    attr: format!("sce:{attr}"),
                    value: bp_str.clone(),
                    rule: format!(
                        "strictly increasing breakpoints ({} is followed by {})",
                        pair[0], pair[1]
                    ),
                },
            ));
        }
        axes.push(InterpolationAxis {
            input_id: inp.id.clone(),
            breakpoints,
        });
    }

    if axes.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Interpolation,
                what: "sce:axis-* attribute".into(),
            },
        ));
    }
    if values.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Interpolation,
                what: "table values in the output element text".into(),
            },
        ));
    }

    // Validate axis count matches method
    match method {
        InterpolationMethod::Linear => {
            if axes.len() != 1 {
                return Err(located(
                    &datamodel,
                    label.diagnostic_label,
                    ValidationError::CountMismatch {
                        kind: ForgeKind::Interpolation,
                        detail: "linear: requires exactly 1 axis".into(),
                    },
                ));
            }
            if values.len() != axes[0].breakpoints.len() {
                return Err(located(
                    &datamodel,
                    label.diagnostic_label,
                    ValidationError::CountMismatch {
                        kind: ForgeKind::Interpolation,
                        detail: format!(
                            "linear: value count ({}) must match axis breakpoints ({})",
                            values.len(),
                            axes[0].breakpoints.len()
                        ),
                    },
                ));
            }
        }
        InterpolationMethod::Bilinear => {
            if axes.len() != 2 {
                return Err(located(
                    &datamodel,
                    label.diagnostic_label,
                    ValidationError::CountMismatch {
                        kind: ForgeKind::Interpolation,
                        detail: "bilinear: requires exactly 2 axes".into(),
                    },
                ));
            }
            let expected = axes[0].breakpoints.len() * axes[1].breakpoints.len();
            if values.len() != expected {
                return Err(located(
                    &datamodel,
                    label.diagnostic_label,
                    ValidationError::CountMismatch {
                        kind: ForgeKind::Interpolation,
                        detail: format!(
                            "bilinear: value count ({}) must equal rows({}) x cols({}) = {}",
                            values.len(),
                            axes[0].breakpoints.len(),
                            axes[1].breakpoints.len(),
                            expected
                        ),
                    },
                ));
            }
        }
    }

    Ok(InterpolationModel {
        name: label.identifier.to_string(),
        inputs,
        output,
        method,
        out_of_bounds,
        axes,
        values,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

// ── Timer parsing ─────────────────────────────────────────────

/// Parse `<sce:period>` body-text with unit suffix (SCE Protocol-Synthesis
/// RFC §synth-5-D — `<sce:period>5s</sce:period>`). Accepted
/// units: `us`, `ms`, `s`, `m`. Returns the period normalized to
/// microseconds (u64) so a single integer type covers MCU
/// microsecond ticks and AP minute-scale watchdogs uniformly.
fn parse_duration_to_us(s: &str) -> Result<u64, String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err("empty duration string".into());
    }
    // Find the unit suffix — scan from the end for the first ASCII
    // alphabetic character. Numeric portion is everything before.
    let unit_start = trimmed
        .char_indices()
        .find_map(|(i, c)| c.is_ascii_alphabetic().then_some(i))
        .ok_or_else(|| {
            format!("missing unit suffix on '{trimmed}': expected one of us / ms / s / m")
        })?;
    let (number, unit) = trimmed.split_at(unit_start);
    let n: u64 = number
        .trim()
        .parse()
        .map_err(|_| format!("non-integer duration value '{number}'"))?;
    let multiplier_us: u64 = match unit {
        "us" => 1,
        "ms" => 1_000,
        "s" => 1_000_000,
        "m" => 60_000_000,
        other => {
            return Err(format!(
                "unsupported duration unit '{other}': expected one of us / ms / s / m"
            ));
        }
    };
    n.checked_mul(multiplier_us)
        .ok_or_else(|| format!("duration overflow on '{trimmed}'"))
}

/// Parse `<scxml sce:kind="timer">` per SCE Protocol-Synthesis RFC §synth-5-D.
/// Single-timer-per-doc shape with body-text durations
/// and event-driven reset / state-exit cancel lifecycle.
fn parse_timer(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<TimerModel, Located<ForgeError>> {
    // <sce:period>5s</sce:period> — required body text.
    let period_node = find_sce_child(root, "period").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Timer,
                element: "sce:period".into(),
            },
        )
    })?;
    let period_text = period_node.text().unwrap_or("").trim().to_string();
    let period_us = parse_duration_to_us(&period_text).map_err(|detail| {
        located(
            &period_node,
            label.diagnostic_label,
            ValidationError::NumericParse {
                element: format!("Timer '{}'", label.identifier),
                attr: "sce:period (body text)".into(),
                value: period_text.clone(),
                detail,
            },
        )
    })?;

    // <sce:fire-event>X</sce:fire-event> — required body text.
    let fire_node = find_sce_child(root, "fire-event").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Timer,
                element: "sce:fire-event".into(),
            },
        )
    })?;
    let fire_event = fire_node.text().unwrap_or("").trim().to_string();
    if fire_event.is_empty() {
        return Err(located(
            &fire_node,
            label.diagnostic_label,
            ValidationError::EmptyValue {
                element: format!("Timer '{}'", label.identifier),
                attr: "sce:fire-event (body text)".into(),
            },
        ));
    }

    // <sce:reset-on event="X"/> — optional attribute.
    let reset_on_event = find_sce_child(root, "reset-on")
        .and_then(|n| n.attribute("event").map(|s| s.to_string()))
        .filter(|s| !s.is_empty());

    // <sce:cancel-on state-exit="X"/> — optional attribute.
    let cancel_on_state_exit = find_sce_child(root, "cancel-on")
        .and_then(|n| n.attribute("state-exit").map(|s| s.to_string()))
        .filter(|s| !s.is_empty());

    Ok(TimerModel {
        name: label.identifier.to_string(),
        period_us,
        reset_on_event,
        cancel_on_state_exit,
        fire_event,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

// ── Observer parsing ──────────────────────────────────────────

fn parse_observer(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<ObserverModel, Located<ForgeError>> {
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Observer,
                element: "datamodel".into(),
            },
        )
    })?;

    let event_domain = sce_attr(root, "event-domain");

    let mut inputs = Vec::new();
    let mut monitors = Vec::new();

    for data in data_children(&datamodel) {
        let dir = sce_attr(&data, "direction");

        if dir.as_deref() == Some("in") {
            inputs.push(parse_forge_field(&data, label.diagnostic_label)?);
            continue;
        }

        // Monitor definitions have sce:monitor attribute
        if let Some(monitor_type) = sce_attr(&data, "monitor") {
            if monitor_type != "threshold" {
                return Err(located(
                    &data,
                    label.diagnostic_label,
                    ValidationError::InvalidAttribute {
                        element: "Observer monitor".into(),
                        attr: "sce:monitor".into(),
                        value: monitor_type,
                        allowed: vec!["threshold".into()],
                    },
                ));
            }

            let id = data
                .attribute("id")
                .ok_or_else(|| {
                    located(
                        &data,
                        label.diagnostic_label,
                        ValidationError::MissingAttribute {
                            element: "Observer monitor <data>".into(),
                            attr: "id".into(),
                        },
                    )
                })?
                .to_string();

            let enter_expr = sce_attr(&data, "enter").ok_or_else(|| {
                located(
                    &data,
                    label.diagnostic_label,
                    ValidationError::MissingAttribute {
                        element: format!("Monitor '{id}'"),
                        attr: "sce:enter".into(),
                    },
                )
            })?;

            let leave_expr = sce_attr(&data, "leave");

            let on_enter = sce_attr(&data, "on-enter").ok_or_else(|| {
                located(
                    &data,
                    label.diagnostic_label,
                    ValidationError::MissingAttribute {
                        element: format!("Monitor '{id}'"),
                        attr: "sce:on-enter".into(),
                    },
                )
            })?;

            let on_leave = sce_attr(&data, "on-leave");

            monitors.push(ThresholdMonitor {
                id,
                enter_expr,
                enter_spelling: AttributeSpelling::of(&data, Some(SCE_NAMESPACE), "enter"),
                leave_expr,
                leave_spelling: AttributeSpelling::of(&data, Some(SCE_NAMESPACE), "leave"),
                on_enter,
                on_leave,
            });
        }
    }

    if inputs.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Observer,
                what: "input field".into(),
            },
        ));
    }
    if monitors.is_empty() {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Observer,
                what: "monitor definition".into(),
            },
        ));
    }

    Ok(ObserverModel {
        name: label.identifier.to_string(),
        inputs,
        monitors,
        event_domain,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

// ── Algorithm parsing (RFC §synth-5-A) ──────────────────────────────

fn parse_algorithm(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<AlgorithmModel, Located<ForgeError>> {
    // docs/adr/0164, D8: a local function and the measure of a recursion are
    // the grammar of a structural recursion over an inductive value, which no
    // lowering holds yet; each is refused by name where it is written, never
    // read past.
    if let Some(function) = sce_children(root, "function").next() {
        return Err(recursion_unlowered(
            &function,
            label.diagnostic_label,
            &format!(
                "<sce:function name=\"{}\">",
                function.attribute("name").unwrap_or_default()
            ),
            "a local function of an algorithm, which recurses on disjoint parts of a value of \
             an inductive type (docs/adr/0164, D8)",
        ));
    }
    let signature_node = find_sce_child(root, "signature").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Algorithm,
                element: "sce:signature".into(),
            },
        )
    })?;
    if let Some(measure) = sce_children(&signature_node, "measure").next() {
        return Err(recursion_unlowered(
            &measure,
            label.diagnostic_label,
            &format!(
                "<sce:measure param=\"{}\">",
                measure.attribute("param").unwrap_or_default()
            ),
            "the measure of a recursion, the parameter of an inductive type each recursive \
             call takes a strict part of (docs/adr/0164, D8)",
        ));
    }
    let signature = parse_algorithm_signature(&signature_node, label.diagnostic_label)?;

    let mut consts = Vec::new();
    for child in sce_children(root, "const") {
        consts.push(parse_algorithm_const(&child, label.diagnostic_label)?);
    }

    let body_node = find_sce_child(root, "body").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Algorithm,
                element: "sce:body".into(),
            },
        )
    })?;
    let body = parse_algorithm_body(&body_node, label.diagnostic_label)?;
    // docs/adr/0209, D5: a form of a generic that holds a static statement is
    // a part of it, and the part an arm with no statement leaves may hold
    // none; the generic itself holds the statement the form was made from.
    if body.is_empty() && !crate::forge::field_walk::in_form() {
        return Err(located(
            &body_node,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Algorithm,
                what: "body statement".into(),
            },
        ));
    }

    // RFC §synth-5-A `algorithm/lvalue-unsupported`: assigning to a parameter
    // is forbidden in v1. Walk the parsed body once at parse time, so the
    // refusal is backend-independent and placed at the assignment's target.
    reject_param_assignment(&body, &signature, label.diagnostic_label)?;

    // RFC §synth-5-A `algorithm/return-missing`: when the signature declares
    // a non-void return type, the body's terminal statement must be
    // `<sce:return>`. A body that holds a value of an enum, a union's tag among
    // them, may instead end where its tests have returned on every variant, a
    // point no path passes (docs/adr/0092, section 6.1 item 4, and its
    // amendment of 2026-12-14). Only a body whose last statement is such a test
    // can end there; only the enum's variants say whether it does, so that body
    // is judged where its imports resolve
    // ([`crate::forge::algorithm_end::check_algorithm`]), and every other body
    // is refused here, on its `<sce:body>`.
    if signature.return_type.is_some()
        && !matches!(body.last(), Some(AlgorithmStmt::Return { .. }))
        && !(matches!(body.last(), Some(AlgorithmStmt::If { .. }))
            && crate::forge::model::algorithm_holds_cases(&signature, &body))
    {
        return Err(located(
            &body_node,
            label.diagnostic_label,
            ValidationError::AlgorithmReturnMissing,
        ));
    }

    // SCE byte-buffer-build (SCE_FORGE.md §4.12): the buffer rules that
    // relate a buffer to the rest of the document (one output, which is the
    // returned value, with capacity == returns-max-size, and any number of
    // working lists beside it). The rules one element breaks alone were
    // judged as it was read. Runs once at parse time so the diagnostic is
    // backend-independent.
    validate_byte_buffer_build(&signature, &body, label.diagnostic_label)?;

    // RFC §synth-5-A example + item C7 keyexpr fixture
    // (2026-05-13): the `<scxml sce:kind="algorithm" name="X">`
    // attribute is the algorithm's canonical author-facing name and
    // becomes the emitted function symbol per RFC §synth-5-J-5 lowering
    // (Rust `pub fn <name_snake>`, Cpp `inline <return> <name_snake>`,
    // Kotlin `fun <name_camel>`, etc.). When absent the file-stem
    // identifier is the documentary fallback (preserves the legacy
    // `algorithm_crc16.scxml` → `algorithm_crc16` shape exercised by
    // the conformance harness). Resolving the attribute here keeps
    // `StatelessFunction::symbol` + `build_qualified_call` (through
    // `StatelessFunction::qualified_call`) aligned with the template emit on the
    // cross-doc dispatch path (the item C7 lowering renames pipeline
    // substitutes `alias` with `<namespace>::<algorithm_name>` and
    // the consumed symbol must match).
    let name = root
        .attribute("name")
        .map_or_else(|| label.identifier.to_string(), |s| s.to_string());

    // SCE_FORGE.md §3.4.1: a precondition fails to the caller, which only a
    // `may-fail` algorithm has. Judged once here, so every backend and
    // `check` refuse the same documents.
    reject_require_without_may_fail(&body, &signature, &name, label.diagnostic_label)?;

    // docs/adr/0108, D3 to D6: an `inout` slot only where nothing can fail, and
    // the map statements and loops of the body, judged once here for the same
    // reason.
    reject_inout_on_may_fail(&signature, &name, label.diagnostic_label)?;
    let enum_imports: Vec<(String, String)> = sce_children(root, "import")
        .filter(|import| import.attribute("kind") == Some("enum"))
        .filter_map(|import| {
            Some((
                import.attribute("as")?.trim().to_string(),
                import.attribute("src")?.trim().to_string(),
            ))
        })
        .collect();
    let mut bindings = Vec::new();
    crate::forge::model::collect_algorithm_bindings(&body, &mut bindings);
    let locals = || {
        bindings.iter().filter_map(|binding| match *binding {
            crate::forge::model::AlgorithmBinding::Local { name, sce_type } => {
                Some((name, sce_type))
            }
            _ => None,
        })
    };
    let slots = MapSlots {
        maps: signature
            .params
            .iter()
            .map(|p| (p.name.as_str(), &p.sce_type))
            .chain(locals())
            .filter(|(_, ty)| ty.map_key().is_some())
            .collect(),
        enum_locals: locals()
            .filter_map(|(name, ty)| match ty.scalar() {
                Some(SceType::Enum(reference)) => Some((name, reference.alias.as_str())),
                _ => None,
            })
            .collect(),
        enum_imports: &enum_imports,
        may_fail: signature.may_fail,
    };
    judge_map_statements(&body, &slots, label.diagnostic_label)?;
    // A row is judged where every type it may name and every parameter the
    // generated function takes are known.
    let unwritable = test_vector_unwritable(root, &signature, locals().map(|(_, ty)| ty));
    let test_vectors = parse_test_vectors(root, &signature, unwritable, label.diagnostic_label)?;

    Ok(AlgorithmModel {
        name,
        signature,
        consts,
        body,
        test_vectors,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

// ── Test vectors of an algorithm (RFC §synth-5-B) ──────────────────────
//
// `<sce:test-vector value="0x29B1">` holding one `<sce:given param value/>`
// per parameter, or `<sce:test-vector hex="..." value="..."/>` alone for an
// algorithm whose one parameter is a byte string: an inline reference oracle.
// Each argument and the expected value are read by the type the signature
// declares for their slot, a number, a `bool`, a text or a byte string, and
// held to the bound it states. A slot of any other type, and an algorithm whose
// generated function takes more than its declared parameters, have no row a
// sidecar can call, and are refused here, where `check` reads the document,
// rather than emitted as nothing (`validation/attribute-rule-violated` —
// repair stays attribute-text-level).

fn parse_test_vectors(
    root: &roxmltree::Node,
    signature: &AlgorithmSignature,
    unwritable: Option<&str>,
    diagnostic_label: &str,
) -> Result<Vec<TestVector>, Located<ForgeError>> {
    let mut vectors = Vec::new();
    for child in sce_children(root, "test-vector") {
        if let Some(why) = unwritable {
            let attr = if child.attribute("hex").is_some() {
                "hex"
            } else {
                "value"
            };
            return Err(test_vector_refused(
                &child,
                diagnostic_label,
                "sce:test-vector",
                attr,
                child.attribute(attr).unwrap_or_default(),
                format!(
                    "a test-vector row hands the algorithm the parameters it declares and \
                     nothing else, and {why}; check it through the conformance harness instead"
                ),
            ));
        }
        vectors.push(parse_one_test_vector(&child, signature, diagnostic_label)?);
    }
    Ok(vectors)
}

/// Why no test-vector row can call the algorithm, or `None` where a row hands
/// it every argument it takes: its generated function takes a parameter after
/// the declared ones where it holds a map or a set (the seed and the storage of
/// its maps, docs/adr/0108, D4 and D8) or imports a bounded collection.
fn test_vector_unwritable<'a>(
    root: &roxmltree::Node,
    signature: &'a AlgorithmSignature,
    mut locals: impl Iterator<Item = &'a AlgorithmValueType>,
) -> Option<&'static str> {
    let held_map = signature
        .params
        .iter()
        .map(|p| &p.sce_type)
        .chain(signature.return_type.iter())
        .any(|ty| ty.map_key().is_some())
        || locals.any(|ty| ty.map_key().is_some());
    if held_map {
        return Some(
            "this algorithm holds a map or a set, so its generated function also takes \
             the seed and the storage of its maps",
        );
    }
    if sce_children(root, "import")
        .any(|import| import.attribute("kind") == Some("bounded-collection"))
    {
        return Some(
            "this algorithm imports a bounded collection, which its generated function \
             also takes",
        );
    }
    None
}

/// A refusal of what a test-vector row writes, placed at `node`.
fn test_vector_refused(
    node: &roxmltree::Node,
    diagnostic_label: &str,
    element: &str,
    attr: &str,
    value: &str,
    rule: String,
) -> Located<ForgeError> {
    located(
        node,
        diagnostic_label,
        ValidationError::AttributeRuleViolated {
            element: element.into(),
            attr: attr.into(),
            value: value.to_string(),
            rule,
        },
    )
}

/// `node`'s attribute `attr`, which `element` requires.
fn required_vector_attribute<'a>(
    node: &roxmltree::Node<'a, '_>,
    diagnostic_label: &str,
    element: &str,
    attr: &str,
) -> Result<&'a str, Located<ForgeError>> {
    node.attribute(attr).ok_or_else(|| {
        located(
            node,
            diagnostic_label,
            ValidationError::MissingAttribute {
                element: element.into(),
                attr: attr.into(),
            },
        )
    })
}

fn parse_one_test_vector(
    node: &roxmltree::Node,
    signature: &AlgorithmSignature,
    diagnostic_label: &str,
) -> Result<TestVector, Located<ForgeError>> {
    let value_attr = required_vector_attribute(node, diagnostic_label, "sce:test-vector", "value")?;
    let return_type = signature.return_type.as_ref().ok_or_else(|| {
        test_vector_refused(
            node,
            diagnostic_label,
            "sce:test-vector",
            "value",
            value_attr,
            "<sce:test-vector> requires a non-void return type on the algorithm signature; \
             declare <sce:return type=\"...\"/> before adding test vectors"
                .into(),
        )
    })?;
    let value = read_test_vector_value(value_attr, return_type, return_type.stated_outer_bound())
        .map_err(|rule| {
        test_vector_refused(
            node,
            diagnostic_label,
            "sce:test-vector",
            "value",
            value_attr,
            rule,
        )
    })?;
    let args = parse_test_vector_args(node, signature, diagnostic_label)?;
    Ok(TestVector {
        args,
        value_text: value.kept_spelling(value_attr),
        value,
        source_line: node.document().text_pos_at(node.range().start).row as usize,
    })
}

/// The arguments a test-vector row hands the algorithm, one per parameter in
/// the signature's order: each `<sce:given param value/>` child, or the `hex`
/// attribute alone where the one parameter is a byte string.
fn parse_test_vector_args(
    node: &roxmltree::Node,
    signature: &AlgorithmSignature,
    diagnostic_label: &str,
) -> Result<Vec<TestVectorArg>, Located<ForgeError>> {
    // Every SCE child is judged below: a `<sce:given>` or a refusal.
    read_ledger::closed(node);
    let mut given = Vec::new();
    for child in node.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        if child.tag_name().name() != "given" {
            return Err(unexpected_child(
                &child,
                diagnostic_label,
                "<sce:test-vector>".into(),
                &["given"],
            ));
        }
        let param = required_vector_attribute(&child, diagnostic_label, "sce:given", "param")?;
        let value = required_vector_attribute(&child, diagnostic_label, "sce:given", "value")?;
        given.push((child, param, value));
    }
    let declared = || {
        signature
            .params
            .iter()
            .map(|p| format!("`{}`", p.name))
            .collect::<Vec<_>>()
            .join(", ")
    };

    if let Some(hex_attr) = node.attribute("hex") {
        if let Some((child, param, _)) = given.first() {
            return Err(test_vector_refused(
                child,
                diagnostic_label,
                "sce:given",
                "param",
                param,
                "a test-vector row writes its argument as `hex` or its arguments as \
                 <sce:given> children, never both"
                    .into(),
            ));
        }
        let [param] = signature.params.as_slice() else {
            return Err(test_vector_refused(
                node,
                diagnostic_label,
                "sce:test-vector",
                "hex",
                hex_attr,
                format!(
                    "`hex` writes the one argument of an algorithm whose one parameter is a \
                     byte string, and this one declares {} parameter(s) ({}); write one \
                     <sce:given param=\"...\" value=\"...\"/> per parameter",
                    signature.params.len(),
                    declared()
                ),
            ));
        };
        if param.sce_type.scalar() != Some(&SceType::Bytes) {
            return Err(test_vector_refused(
                node,
                diagnostic_label,
                "sce:test-vector",
                "hex",
                hex_attr,
                format!(
                    "`hex` writes a byte string, and the parameter `{}` is {}; write \
                     <sce:given param=\"{}\" value=\"...\"/>",
                    param.name,
                    param.sce_type.as_attr(),
                    param.name
                ),
            ));
        }
        let value = read_test_vector_value(hex_attr, &param.sce_type, param.bound.as_ref())
            .map_err(|rule| {
                test_vector_refused(
                    node,
                    diagnostic_label,
                    "sce:test-vector",
                    "hex",
                    hex_attr,
                    rule,
                )
            })?;
        return Ok(vec![TestVectorArg {
            param: param.name.clone(),
            value,
            value_text: String::new(),
        }]);
    }

    for (at, (child, param, _)) in given.iter().enumerate() {
        let rule = if !signature.params.iter().any(|p| p.name == *param) {
            format!(
                "the algorithm declares no parameter `{param}`; it declares {}",
                declared()
            )
        } else if given[..at].iter().any(|(_, earlier, _)| earlier == param) {
            format!("a test-vector row hands the parameter `{param}` one argument, and this is its second")
        } else {
            continue;
        };
        return Err(test_vector_refused(
            child,
            diagnostic_label,
            "sce:given",
            "param",
            param,
            rule,
        ));
    }
    signature
        .params
        .iter()
        .map(|p| {
            let Some((child, _, value)) = given.iter().find(|(_, param, _)| *param == p.name)
            else {
                return Err(located(
                    node,
                    diagnostic_label,
                    ValidationError::MissingElement {
                        kind: ForgeKind::Algorithm,
                        element: format!("<sce:given param=\"{}\">", p.name),
                    },
                ));
            };
            let read =
                read_test_vector_value(value, &p.sce_type, p.bound.as_ref()).map_err(|rule| {
                    test_vector_refused(child, diagnostic_label, "sce:given", "value", value, rule)
                })?;
            Ok(TestVectorArg {
                param: p.name.clone(),
                value_text: read.kept_spelling(value),
                value: read,
            })
        })
        .collect()
}

fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    if s.is_empty() {
        return Ok(Vec::new());
    }
    if !s.len().is_multiple_of(2) {
        return Err(format!(
            "hex string must have an even number of digits (got {} characters)",
            s.len()
        ));
    }
    let mut bytes = Vec::with_capacity(s.len() / 2);
    let bs = s.as_bytes();
    for i in (0..bs.len()).step_by(2) {
        let hi = hex_nibble(bs[i])?;
        let lo = hex_nibble(bs[i + 1])?;
        bytes.push((hi << 4) | lo);
    }
    Ok(bytes)
}

fn hex_nibble(b: u8) -> Result<u8, String> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(10 + (b - b'a')),
        b'A'..=b'F' => Ok(10 + (b - b'A')),
        _ => Err(format!(
            "invalid hex character '{}' (allowed: 0-9, a-f, A-F)",
            b as char
        )),
    }
}

/// One literal of a test-vector row, read by the type of the slot it fills: a
/// parameter's, with `bound` the bound the parameter states, or the return's.
///
/// A number, a `bool`, a text and a byte string each have one literal every
/// backend reads to the same value. Every other type is refused with the reason
/// it has none: a float is computed in each backend's own precision and a row
/// compares exactly, a value of an enum is named by a variant its own document
/// declares, and a list, a record, a union, an optional value, a map, a set and
/// a decimal are no one literal.
fn read_test_vector_value(
    written: &str,
    ty: &AlgorithmValueType,
    bound: Option<&Bound>,
) -> Result<TestVectorValue, String> {
    let instead = "check it through the conformance harness instead";
    let Some(scalar) = ty.scalar() else {
        return Err(format!(
            "a test-vector literal writes a number, a `bool`, a text or a byte string, and \
             this slot is {}; {instead}",
            ty.as_attr()
        ));
    };
    let within = |len: usize| match bound.filter(|bound| bound.expr.is_none()) {
        Some(bound) if len > bound.max as usize => Err(format!(
            "{len} bytes, past the {} that {} holds at most",
            bound.max,
            ty.as_attr()
        )),
        _ => Ok(()),
    };
    match scalar {
        SceType::Bool => match written.trim() {
            "true" => Ok(TestVectorValue::Bool(true)),
            "false" => Ok(TestVectorValue::Bool(false)),
            other => Err(format!(
                "expected boolean literal 'true' or 'false' for a bool (got '{other}')"
            )),
        },
        // A text is the attribute's value as written, its spaces included.
        SceType::String => {
            if written.contains('\0') {
                return Err(
                    "a C11 caller hands a text over as a string that ends at its first NUL, so \
                     a test-vector text holds none"
                        .into(),
                );
            }
            within(written.len())?;
            Ok(TestVectorValue::Text(written.to_string()))
        }
        SceType::Bytes => {
            let bytes = decode_hex(&strip_hex_whitespace(written))?;
            within(bytes.len())?;
            Ok(TestVectorValue::Bytes(bytes))
        }
        SceType::Float32 | SceType::Float64 => Err(format!(
            "a {} has no test-vector literal: each backend computes it in its own precision, \
             and a row compares exactly; {instead}, which compares within a tolerance",
            scalar.as_attr()
        )),
        SceType::Enum(reference) => Err(format!(
            "a value of enum:{} is named by a variant its own document declares, which no \
             test-vector literal names; {instead}",
            reference.alias
        )),
        integer => {
            let trimmed = written.trim();
            if trimmed.is_empty() {
                return Err("value attribute is empty".into());
            }
            // The same grammar and the same range check as a codec's test vector.
            Ok(match int_literal_of(trimmed, integer)? {
                IntOfType::Signed(n) => TestVectorValue::Int(n),
                IntOfType::Unsigned(n) => TestVectorValue::Uint(n),
            })
        }
    }
}

/// `node`'s unprefixed `xs:boolean` attribute `attr` on `element`: `false`
/// where it is absent, and each of the two spellings of each value the schema
/// admits; anything else is refused rather than read as `false`, so a build
/// without the schema cannot drop the declaration.
pub(crate) fn read_boolean_attr(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
) -> Result<bool, Located<ForgeError>> {
    match node.attribute(attr).map(str::trim) {
        None | Some("false" | "0") => Ok(false),
        Some("true" | "1") => Ok(true),
        Some(_) => Err(located(
            node,
            doc_name,
            ValidationError::InvalidAttribute {
                element: element.to_string(),
                attr: attr.to_string(),
                value: node.attribute(attr).unwrap_or_default().into(),
                allowed: vec!["true".into(), "false".into()],
            },
        )),
    }
}

/// The name an algorithm's refusals call it by, `node` any element of its
/// document read from `doc_name`: the `name` its root writes, or the stem of
/// the file where it writes none.
fn algorithm_name_of(node: &roxmltree::Node, doc_name: &str) -> String {
    match node.document().root_element().attribute("name") {
        Some(name) => name.to_string(),
        None => std::path::Path::new(doc_name).file_stem().map_or_else(
            || doc_name.to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        ),
    }
}

pub(crate) fn parse_algorithm_signature(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<AlgorithmSignature, Located<ForgeError>> {
    let mut params = Vec::new();
    let mut return_type: Option<AlgorithmValueType> = None;
    let mut may_fail = false;
    let mut seen_return = false;
    let mut ensures = Vec::new();
    let mut budget: Option<crate::forge::budget::DeclaredBudget> = None;
    let mut exemptions = Vec::new();
    // docs/adr/0231, D1: whether the algorithm is evaluated where its caller is
    // built, declared on the signature, a property of the whole function. Read
    // as `may-fail` is: either spelling of each `xs:boolean` value, and
    // anything else refused rather than read as `false`.
    let evaluated_at_build = match node.attribute("evaluated-at-build").map(str::trim) {
        None | Some("false" | "0") => false,
        Some("true" | "1") => true,
        Some(_) => {
            return Err(located(
                node,
                doc_name,
                ValidationError::InvalidAttribute {
                    element: "<sce:signature>".into(),
                    attr: "evaluated-at-build".into(),
                    value: node
                        .attribute("evaluated-at-build")
                        .unwrap_or_default()
                        .into(),
                    allowed: vec!["true".into(), "false".into()],
                },
            ));
        }
    };

    let signature: &'static [&'static str] = &["param", "return", "ensure", "budget", "exempt"];
    for child in sce_children_among(node, signature) {
        match child.tag_name().name() {
            "param" => {
                let name = child
                    .attribute("name")
                    .ok_or_else(|| {
                        located(
                            &child,
                            doc_name,
                            ValidationError::MissingAttribute {
                                element: "<sce:param>".into(),
                                attr: "name".into(),
                            },
                        )
                    })?
                    .to_string();
                let type_str = child.attribute("type").ok_or_else(|| {
                    located(
                        &child,
                        doc_name,
                        ValidationError::MissingAttribute {
                            element: format!("<sce:param name=\"{name}\">"),
                            attr: "type".into(),
                        },
                    )
                })?;
                let element = format!("<sce:param name=\"{name}\">");
                let (sce_type, bound) = read_algorithm_slot_type(
                    &child,
                    doc_name,
                    &element,
                    type_str,
                    AlgorithmSlot::Parameter,
                )?;
                // docs/adr/0169, D2.4: a parameter of a list, a map, a set, a
                // text or a byte string, seen through every `optional<…>`,
                // states the most its argument holds. It is the precondition of
                // every call, which a call from a document is held to
                // ([`crate::forge::expr`]'s judges of an argument) and the body
                // reads `len` of the parameter as at most; a parameter that
                // stated none would take an argument of any length, and no loop
                // over it nor the cost of a call would have a bound.
                //
                // It is a rule of the signature a call is held to, so a form of
                // a generic does not judge it (docs/adr/0209, D5): no call is
                // made of a form, the generic's own read has held every
                // parameter of its signature to the rule before any form is
                // read, and the parameter a form adds for a walk's item stands
                // for a field of a record, whose bound the record's schema
                // states and each instance is judged at.
                if bound.is_none()
                    && sce_type.outermost_bounded().is_some()
                    && !crate::forge::field_walk::in_form()
                {
                    let refusal: ForgeError = ValidationError::AlgorithmParamUnbounded {
                        algorithm: algorithm_name_of(node, doc_name),
                        param: name,
                        ty: type_as_written(&child, "type", type_str),
                    }
                    .into();
                    let spelling = AttributeSpelling::of(&child, None, "type");
                    return Err(Located::in_file(
                        WrittenAt::value(spelling.as_ref()).place_reporting(refusal),
                        doc_name,
                    ));
                }
                // A parameter is a view of its argument (SCE_FORGE.md §4.12):
                // its type is passed with no outermost bound. The bound written
                // there is the most the argument may hold, which each call is
                // held to and the body reads `len` of the parameter as at most
                // (docs/adr/0192, D3; docs/adr/0169, D2.4). Every bound inside
                // the type is stated, as in every type.
                let sce_type = match bound {
                    Some(_) => sce_type.without_outer_bound(),
                    None => sce_type,
                };
                // A `map<K, V>` or `set<K>` parameter declared `inout` is the
                // one a body writes, in place (docs/adr/0108, D6 item 2); on any
                // other type the declaration would be read by nothing.
                let inout = read_boolean_attr(&child, doc_name, &element, "inout")?;
                if inout && sce_type.map_key().is_none() {
                    return Err(located(
                        &child,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element,
                            attr: "inout".into(),
                            value: child.attribute("inout").unwrap_or_default().into(),
                            rule: format!(
                                "omitted — only a map or a set parameter is written in place \
                                 (docs/adr/0108, D6), and this one is of type {}",
                                sce_type.as_attr()
                            ),
                        },
                    ));
                }
                // A `list<T>` parameter is a read-only view of the caller's
                // elements (SCE_FORGE.md §4.12): read by index, `len` and
                // `<sce:foreach>`, and refused as an assignment or append
                // target like every parameter (`reject_param_assignment`).
                params.push(AlgorithmParam {
                    name,
                    sce_type,
                    type_spelling: AttributeSpelling::of(&child, None, "type"),
                    inout,
                    inout_spelling: AttributeSpelling::of(&child, None, "inout"),
                    bound,
                });
            }
            "return" => {
                if seen_return {
                    return Err(located(
                        &child,
                        doc_name,
                        ValidationError::DuplicateId {
                            kind: ForgeKind::Algorithm,
                            what: "return declaration".into(),
                            id: "sce:return".into(),
                        },
                    ));
                }
                seen_return = true;
                // The bound of a buffer return: its bracket, or the legacy
                // `returns-max-size` beside it (docs/adr/0086, section 1.3).
                let mut return_bound: Option<Bound> = None;
                if let Some(type_str) = child.attribute("type") {
                    let (sce_type, bound) = read_algorithm_slot_type(
                        &child,
                        doc_name,
                        "<sce:return>",
                        type_str,
                        AlgorithmSlot::Held {
                            legacy: "returns-max-size",
                        },
                    )?;
                    return_type = Some(sce_type);
                    return_bound = bound;
                }
                // The integer arithmetic contract (SCE_FORGE.md §3.4.1): the
                // declaration a caller reads to know the algorithm can fail.
                // The schema types it `xs:boolean`, whose two spellings of
                // each value are all admitted; anything else is refused
                // rather than read as `false`, so a build without the
                // schema cannot drop the declaration.
                may_fail = match child.attribute("may-fail").map(str::trim) {
                    None | Some("false" | "0") => false,
                    Some("true" | "1") => true,
                    Some(_) => {
                        return Err(located(
                            &child,
                            doc_name,
                            ValidationError::InvalidAttribute {
                                element: "<sce:return>".into(),
                                attr: "may-fail".into(),
                                value: child.attribute("may-fail").unwrap_or_default().into(),
                                allowed: vec!["true".into(), "false".into()],
                            },
                        ));
                    }
                };
                // A map or a set returned is built by puts, each of which
                // fails on a full map unless it names an outcome, and is taken
                // whole by a variable that holds its bound: it declares
                // `may-fail`, as a list a statechart takes does (docs/adr/0108,
                // D5).
                if let Some(ret) = return_type
                    .as_ref()
                    .filter(|ty| ty.map_key().is_some() && !may_fail)
                {
                    return Err(located(
                        &child,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: format!("<sce:return type=\"{}\">", ret.as_attr()),
                            attr: "may-fail".into(),
                            value: child.attribute("may-fail").unwrap_or_default().into(),
                            rule: "true — a map or a set an algorithm returns declares may-fail \
                                   (docs/adr/0108, D5)"
                                .into(),
                        },
                    ));
                }
                // Cap on a buffer return's output buffer — `bytes` or
                // `list<T>` (the no-alloc profile's fixed capacity). Mirrors
                // the `<sce:helper returns-max-size>` attribute. A buffer
                // return must declare it and nothing else has a buffer to
                // bound, so both halves of that rule are judged here, on this
                // element.
                //
                // ⚠ Only the first half was judged, after the body was read
                // and at the body's row; a `returns-max-size` on a scalar
                // return was accepted and dropped (measured 2026-09-23).
                //
                // The bound is the type's own (docs/adr/0086): its bracket, or the
                // legacy attribute folded into it where the type is read.
                let buffer_return = return_type.as_ref().filter(|t| t.is_append_buffer());
                match (buffer_return, return_bound) {
                    (Some(ret), None) => {
                        return Err(located(
                            &child,
                            doc_name,
                            ValidationError::MissingAttribute {
                                element: format!("<sce:return type=\"{}\">", ret.as_attr()),
                                attr: "returns-max-size".into(),
                            },
                        ));
                    }
                    // A buffer's bound, or a text's (docs/adr/0086, section 1.4),
                    // which the reader has already required of a held text: it
                    // is the return type's own.
                    (_, Some(_)) => {}
                    (None, None) if child.attribute("returns-max-size").is_none() => {}
                    // A bound beside a return with no length: nothing holds it.
                    (None, None) => {
                        let stray = child.attribute("returns-max-size").unwrap_or_default();
                        return Err(located(
                            &child,
                            doc_name,
                            ValidationError::AttributeRuleViolated {
                                element: match &return_type {
                                    Some(ty) => format!("<sce:return type=\"{}\">", ty.as_attr()),
                                    None => "<sce:return>".into(),
                                },
                                attr: "returns-max-size".into(),
                                value: stray.into(),
                                rule: "omitted — returns-max-size bounds a bytes, string or \
                                       list<T> return only"
                                    .into(),
                            },
                        ));
                    }
                }
            }
            // docs/adr/0170, the amendment of order step 2, item 8: what the
            // algorithm promises when it returns, after its parameters and its
            // return.
            "ensure" => ensures.push(read_contract_clause(&child, "<sce:ensure>", doc_name)?),
            // docs/adr/0169, D2 item 5: the most ticks a call of the algorithm
            // may cost, in place of the default budget of a call.
            "budget" => {
                if budget.is_some() {
                    return Err(located(
                        &child,
                        doc_name,
                        ValidationError::DuplicateId {
                            kind: ForgeKind::Algorithm,
                            what: "budget declaration".into(),
                            id: "sce:budget".into(),
                        },
                    ));
                }
                budget = Some(read_budget_ticks(&child, doc_name, true)?);
            }
            // docs/adr/0169, D4: an obligation of a call the document waives,
            // with its reason.
            "exempt" => {
                read_exemption(
                    &child,
                    doc_name,
                    ForgeKind::Algorithm,
                    "<sce:signature>",
                    &mut exemptions,
                )?;
            }
            other => unreachable!("sce_children_among yields only {signature:?}, not {other}"),
        }
    }

    Ok(AlgorithmSignature {
        params,
        return_type,
        may_fail,
        evaluated_at_build,
        ensures,
        budget,
        exemptions,
    })
}

/// `<sce:exempt obligation="..." reason="..." answers="..."/>`
/// (docs/adr/0169, D4), read into `exemptions`, those of the element written
/// as `under` so far: one that no element may carry is refused where it is read
/// ([`crate::forge::exemption::Exemption::refusal`]), and so is a second of an
/// obligation one already waives. Whether a `cost` exemption waives a cost the
/// document fails is judged where the cost is.
pub(crate) fn read_exemption(
    node: &roxmltree::Node,
    doc_name: &str,
    kind: ForgeKind,
    under: &str,
    exemptions: &mut Vec<crate::forge::exemption::Exemption>,
) -> Result<(), Located<ForgeError>> {
    let Some(obligation) = node.attribute("obligation") else {
        return Err(located(
            node,
            doc_name,
            ValidationError::MissingAttribute {
                element: "<sce:exempt>".into(),
                attr: "obligation".into(),
            },
        ));
    };
    let written = |attr: &str| node.attribute(attr).map(str::trim).unwrap_or_default();
    let exemption = crate::forge::exemption::Exemption {
        obligation: obligation.trim().to_string(),
        reason: written("reason").to_string(),
        answers: Some(written("answers"))
            .filter(|answers| !answers.is_empty())
            .map(str::to_string),
    };
    if let Some(refused) = exemption.refusal(under) {
        return Err(located(node, doc_name, refused));
    }
    if crate::forge::exemption::of(exemptions, &exemption.obligation).is_some() {
        return Err(located(
            node,
            doc_name,
            ValidationError::DuplicateId {
                kind,
                what: "exemption".into(),
                id: exemption.obligation,
            },
        ));
    }
    exemptions.push(exemption);
    Ok(())
}

/// `<sce:budget ticks="N"/>`: the most ticks a call of an algorithm, or a
/// macrostep of a statechart, may cost (docs/adr/0169, D2 item 5), a positive
/// number held to 64 bits or a term of named limits read at the build's limits
/// ([`crate::forge::budget`]), and in an algorithm's signature, where
/// `parameters` holds, a term of the generic's bound parameters too. A budget
/// is the claim a reviewer reads, so a spelling none of them takes is refused
/// rather than read as the default.
pub(crate) fn read_budget_ticks(
    node: &roxmltree::Node,
    doc_name: &str,
    parameters: bool,
) -> Result<crate::forge::budget::DeclaredBudget, Located<ForgeError>> {
    let Some(raw) = node.attribute("ticks") else {
        return Err(located(
            node,
            doc_name,
            ValidationError::MissingAttribute {
                element: "<sce:budget>".into(),
                attr: "ticks".into(),
            },
        ));
    };
    let read = if parameters {
        crate::forge::budget::DeclaredBudget::read_admitting_parameters(raw)
    } else {
        crate::forge::budget::DeclaredBudget::read(raw)
    };
    read.ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: "<sce:budget>".into(),
                attr: "ticks".into(),
                value: raw.into(),
                rule: crate::forge::budget::DeclaredBudget::RULE.into(),
            },
        )
    })
}

fn parse_algorithm_const(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<AlgorithmConst, Located<ForgeError>> {
    let name = node
        .attribute("name")
        .ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::MissingAttribute {
                    element: "<sce:const>".into(),
                    attr: "name".into(),
                },
            )
        })?
        .to_string();
    let type_str = node.attribute("type").ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::MissingAttribute {
                element: format!("<sce:const name=\"{name}\">"),
                attr: "type".into(),
            },
        )
    })?;
    // ⚠ The rule names no enum, and none is a const's type: the fold path
    // refuses an enum element, and an enum scalar reached code generation
    // unchecked — `AlgorithmConstType::from_attr` reads its scalar with
    // `SceType::from_attr`, which accepts any `enum:<alias>`.
    let names_an_enum = |t: &AlgorithmConstType| {
        matches!(
            t,
            AlgorithmConstType::Scalar(SceType::Enum(_))
                | AlgorithmConstType::Array {
                    elem: SceType::Enum(_),
                    ..
                }
        )
    };
    let sce_type = AlgorithmConstType::from_attr(type_str)
        .filter(|t| !names_an_enum(t))
        .ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:const name=\"{name}\">"),
                    attr: "type".into(),
                    value: type_str.into(),
                    rule: "scalar (uint8..uint64, int8..int64, float32, float64, bool, string) \
                           or array<elem, len> (RFC §5.F)"
                        .into(),
                },
            )
        })?;

    // RFC §synth-5-F: `sce:compute-at="build"` is the only legal value for
    // the attribute. Anything else is a hard error so future values
    // (e.g. `link`/`runtime`) can be added without silently sliding
    // past the parser. `None` (attribute absent) is the v1 default.
    let compute_at_attr = sce_attr(node, "compute-at");
    let compute_at_build = match compute_at_attr.as_deref() {
        None => false,
        Some("build") => true,
        Some(other) => {
            return Err(located(
                node,
                doc_name,
                ValidationError::InvalidAttribute {
                    element: format!("<sce:const name=\"{name}\">"),
                    attr: "sce:compute-at".into(),
                    value: other.into(),
                    allowed: vec!["build".into()],
                },
            ));
        }
    };

    let fold_node = find_sce_child(node, "fold");
    let init_attr = node.attribute("init").map(str::to_string);

    let const_label = format!("<sce:const name=\"{name}\">");
    // RFC §synth-5-F: a `<sce:const>` is either a scalar literal
    // (`init=`) or a build-time fold (`<sce:fold>` body with
    // `sce:compute-at="build"`). The two forms are mutually exclusive.
    match (init_attr, fold_node, compute_at_build) {
        (Some(_), Some(fold), _) => Err(located(
            &fold,
            doc_name,
            ValidationError::IncompatibleAttributes {
                element: const_label.clone(),
                detail: "init= attribute conflicts with <sce:fold> body — \
                         scalar consts use init=, build-time consts use <sce:fold>"
                    .into(),
            },
        )),
        (None, None, _) => Err(located(
            node,
            doc_name,
            ValidationError::RequireEither {
                element: const_label.clone(),
                alternatives: vec!["init= attribute".into(), "<sce:fold> body".into()],
            },
        )),
        (Some(_), None, true) => Err(located(
            node,
            doc_name,
            ValidationError::IncompatibleAttributes {
                element: const_label.clone(),
                detail: "init= attribute conflicts with sce:compute-at=\"build\" — \
                         scalar literal consts cannot declare compute-at; \
                         use <sce:fold> for build-time evaluation"
                    .into(),
            },
        )),
        (Some(init), None, false) => {
            // Scalar literal form must declare a scalar type — array
            // forms only exist for fold-bodies.
            if matches!(sce_type, AlgorithmConstType::Array { .. }) {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::IncompatibleAttributes {
                        element: const_label.clone(),
                        detail: format!(
                            "type=\"{type_str}\" requires <sce:fold> body — \
                             array<...> consts cannot use init= \
                             (RFC §5.F build-time const-fold)"
                        ),
                    },
                ));
            }
            Ok(AlgorithmConst {
                name,
                sce_type,
                init: Some(init),
                init_spelling: AttributeSpelling::of(node, None, "init"),
                fold: None,
                compute_at_build: false,
                line: Some(row_of(node)),
            })
        }
        (None, Some(fold_node), compute_at) => {
            if !compute_at {
                return Err(located(
                    &fold_node,
                    doc_name,
                    ValidationError::RequireEither {
                        element: const_label.clone(),
                        alternatives: vec!["sce:compute-at=\"build\" with <sce:fold> body".into()],
                    },
                ));
            }
            // A fold body requires an `array<elem, len>` outer type;
            // the host interpreter (§synth-5-F build-time fold) emits one element per
            // iteration into a fixed-length array.
            let (expected_elem, expected_len) = match &sce_type {
                AlgorithmConstType::Array { elem, len } => (elem.clone(), *len),
                AlgorithmConstType::Scalar(_) => {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::IncompatibleAttributes {
                            element: const_label.clone(),
                            detail: format!(
                                "type=\"{type_str}\" is scalar but body is <sce:fold> — \
                                 fold-form consts require an array<elem, len> outer type"
                            ),
                        },
                    ));
                }
            };
            let fold = parse_fold_body(&fold_node, doc_name, &expected_elem, expected_len)?;
            Ok(AlgorithmConst {
                name,
                sce_type,
                init: None,
                init_spelling: None,
                fold: Some(fold),
                compute_at_build: true,
                line: Some(row_of(node)),
            })
        }
    }
}

/// Parse an `<sce:fold>` element. Validates structure (range, iter
/// var, elem-type, terminating `<sce:yield>`) and that the outer
/// const's `array<elem, len>` matches the fold's declared `elem-type`
/// and the implied length (`range_end - range_start`).
fn parse_fold_body(
    node: &roxmltree::Node,
    doc_name: &str,
    expected_elem: &SceType,
    expected_len: u32,
) -> Result<FoldBody, Located<ForgeError>> {
    let range_str = require_attr(node, "range", "<sce:fold>", doc_name)?;
    let (range_start, range_end) = parse_fold_range(&range_str, node, doc_name)?;
    let iter_var = require_attr(node, "as", "<sce:fold>", doc_name)?;
    let elem_type_str = require_attr(node, "elem-type", "<sce:fold>", doc_name)?;
    let elem_type = parse_scetype_with_aliases_or_err(&elem_type_str, node, doc_name)?;

    if &elem_type != expected_elem {
        return Err(located(
            node,
            doc_name,
            ValidationError::IncompatibleAttributes {
                element: "<sce:fold>".into(),
                detail: format!(
                    "elem-type=\"{elem_type_str}\" does not match outer const's \
                     array element ({expected_elem:?}) — \
                     fold's elem-type must match the surrounding const's element type"
                ),
            },
        ));
    }

    let actual_len = range_end.saturating_sub(range_start);
    if actual_len != expected_len {
        return Err(located(
            node,
            doc_name,
            ValidationError::CountMismatch {
                kind: ForgeKind::Algorithm,
                detail: format!(
                    "<sce:fold> range produces {actual_len} elements but \
                     outer const declares array length {expected_len}"
                ),
            },
        ));
    }

    // Walk children: every sce:* element except the trailing
    // <sce:yield/> reuses the algorithm-statement vocabulary.
    let mut body: Vec<AlgorithmStmt> = Vec::new();
    let mut yield_expr: Option<String> = None;
    let mut yield_spelling = None;
    // Every SCE child is judged below: the `<sce:yield>` or a statement.
    read_ledger::closed(node);
    for child in node.children().filter(|c| c.is_element()) {
        if child.tag_name().namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        let local = child.tag_name().name();
        if local == "yield" {
            if yield_expr.is_some() {
                return Err(located(
                    &child,
                    doc_name,
                    ValidationError::SingletonViolation {
                        kind: ForgeKind::Algorithm,
                        attr: "<sce:yield> in <sce:fold>".into(),
                    },
                ));
            }
            yield_expr = Some(require_attr(&child, "expr", "<sce:yield>", doc_name)?);
            yield_spelling = AttributeSpelling::of(&child, None, "expr");
            continue;
        }
        if yield_expr.is_some() {
            return Err(located(
                &child,
                doc_name,
                ValidationError::UnsupportedKind(format!(
                    "<sce:{local}> after <sce:yield> in <sce:fold>; \
                     yield must be the terminal element"
                )),
            ));
        }
        body.push(parse_algorithm_stmt(&child, doc_name)?);
    }
    let yield_expr = yield_expr.ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::MissingElement {
                kind: ForgeKind::Algorithm,
                element: "<sce:yield> as terminal child of <sce:fold>".into(),
            },
        )
    })?;

    Ok(FoldBody {
        range_start,
        range_end,
        iter_var,
        elem_type,
        body,
        yield_expr,
        yield_spelling,
    })
}

/// Parse `<sce:fold range="START..END">`. RFC §synth-5-F worked example
/// uses the exclusive `0..256` form; that's the only shape accepted.
/// Negative starts and inclusive `..=` form are deferred until a
/// fixture actually demands them.
fn parse_fold_range(
    s: &str,
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<(u32, u32), Located<ForgeError>> {
    let s = s.trim();
    let (lo, hi) = s.split_once("..").ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: "<sce:fold>".into(),
                attr: "range".into(),
                value: s.into(),
                rule: "START..END (exclusive upper bound, RFC §5.F)".into(),
            },
        )
    })?;
    let lo: u32 = lo.trim().parse().map_err(|_| {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: "<sce:fold>".into(),
                attr: "range".into(),
                value: s.into(),
                rule: "START..END with non-negative u32 endpoints".into(),
            },
        )
    })?;
    let hi: u32 = hi.trim().parse().map_err(|_| {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: "<sce:fold>".into(),
                attr: "range".into(),
                value: s.into(),
                rule: "START..END with non-negative u32 endpoints".into(),
            },
        )
    })?;
    if hi < lo {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: "<sce:fold>".into(),
                attr: "range".into(),
                value: s.into(),
                rule: "START..END with END >= START".into(),
            },
        ));
    }
    Ok((lo, hi))
}

fn parse_scetype_with_aliases_or_err(
    s: &str,
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<SceType, Located<ForgeError>> {
    crate::forge::model::AlgorithmConstType::from_attr(s)
        .and_then(|t| match t {
            crate::forge::model::AlgorithmConstType::Scalar(s) => Some(s),
            _ => None,
        })
        .ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::InvalidAttribute {
                    element: "<sce:fold>".into(),
                    attr: "elem-type".into(),
                    value: s.into(),
                    allowed: SceType::scalar_attr_names(),
                },
            )
        })
}

pub(crate) fn parse_algorithm_body(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<AlgorithmStmt>, Located<ForgeError>> {
    let mut stmts = Vec::new();
    // Every SCE child is a statement, which `parse_algorithm_stmt` reads or
    // refuses.
    read_ledger::closed(node);
    for child in node.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        stmts.push(parse_algorithm_stmt(&child, doc_name)?);
    }
    Ok(stmts)
}

/// The `<sce:set name expr>` children that build a record whole — an
/// algorithm's record local and a `sce-static` statechart's record variable
/// alike (SCE_FORGE.md §4.12, SCE Accepted Subset §2.15). Any other child is
/// refused on its own row; which fields must be given is the schema's, judged
/// where the import resolves.
pub(crate) fn read_record_fields(
    node: &roxmltree::Node,
    doc_name: &str,
    element: String,
) -> Result<Vec<RecordFieldInit>, Located<ForgeError>> {
    let mut fields = Vec::new();
    // Every child is judged below: a `<sce:set>` or a refusal.
    read_ledger::closed(node);
    for child in node.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(SCE_NAMESPACE) || child.tag_name().name() != "set" {
            return Err(unexpected_child(&child, doc_name, element, &["set"]));
        }
        fields.push(RecordFieldInit {
            name: require_attr(&child, "name", "<sce:set>", doc_name)?,
            name_spelling: AttributeSpelling::of(&child, None, "name"),
            expr: require_attr(&child, "expr", "<sce:set>", doc_name)?,
            expr_spelling: AttributeSpelling::of(&child, None, "expr"),
        });
    }
    Ok(fields)
}

/// The `<sce:bind table expr [view] [follows]>` children of a `<data sce:view>`
/// (docs/adr/0151, D9), each a table of the view the variable holds bound to a
/// variable of the machine. Any other child is refused on its own row; which
/// tables must be bound, and to what, is the view's, judged where the import
/// resolves ([`crate::forge::view::held`]).
pub(crate) fn read_view_bindings(
    node: &roxmltree::Node,
    doc_name: &str,
    element: String,
) -> Result<Vec<crate::model::ViewBinding>, Located<ForgeError>> {
    let mut bindings = Vec::new();
    // Every child is judged below: a `<sce:bind>` or a refusal.
    read_ledger::closed(node);
    for child in node.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(SCE_NAMESPACE) || child.tag_name().name() != "bind"
        {
            return Err(unexpected_child(&child, doc_name, element, &["bind"]));
        }
        bindings.push(crate::model::ViewBinding {
            table: require_attr(&child, "table", "<sce:bind>", doc_name)?,
            view: child.attribute("view").map(str::to_string),
            expr: require_attr(&child, "expr", "<sce:bind>", doc_name)?,
            follows: child.attribute("follows").map(str::to_string),
            source_location: crate::parser::source_location_of(&child, doc_name),
        });
    }
    Ok(bindings)
}

pub(crate) fn parse_algorithm_stmt(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<AlgorithmStmt, Located<ForgeError>> {
    let local = node.tag_name().name();
    match local {
        "var" => {
            let name = require_attr(node, "name", "<sce:var>", doc_name)?;
            let type_str = require_attr(node, "type", "<sce:var>", doc_name)?;
            // The bound of a buffer local: its bracket, or the legacy
            // `capacity` beside it (docs/adr/0086, section 1.3).
            let (sce_type, bound) = read_algorithm_slot_type(
                node,
                doc_name,
                &format!("<sce:var name=\"{name}\">"),
                &type_str,
                AlgorithmSlot::Held { legacy: "capacity" },
            )?;
            // A record local is built whole from one `<sce:set>` per schema
            // field, or received whole from a call's `init` (SCE_FORGE.md
            // §4.12) — never both: there is no record literal to merge into.
            // It takes no `capacity` (it is not a buffer). Which fields it
            // must give, and whether the call returns this record, are judged
            // where the import resolves.
            if let Some(alias) = sce_type.record_alias() {
                if let Some(init) = node.attribute("init") {
                    if let Some(value) = node.attribute("capacity") {
                        return Err(located(
                            node,
                            doc_name,
                            ValidationError::AttributeRuleViolated {
                                element: format!("<sce:var name=\"{name}\">"),
                                attr: "capacity".into(),
                                value: value.into(),
                                rule: "omitted — a record local is not a buffer".into(),
                            },
                        ));
                    }
                    if node.children().any(|n| n.is_element()) {
                        return Err(located(
                            node,
                            doc_name,
                            ValidationError::AttributeRuleViolated {
                                element: format!("<sce:var name=\"{name}\">"),
                                attr: "init".into(),
                                value: init.into(),
                                rule: format!(
                                    "omitted, or the <sce:set> children are — a record local \
                                     of {alias} is received from a call, copied from an \
                                     element or built field by field, not both"
                                ),
                            },
                        ));
                    }
                    return Ok(AlgorithmStmt::RecordFromCall {
                        name,
                        name_spelling: AttributeSpelling::of(node, None, "name"),
                        alias: alias.to_string(),
                        type_spelling: AttributeSpelling::of(node, None, "type"),
                        init: init.to_string(),
                        init_spelling: AttributeSpelling::of(node, None, "init"),
                    });
                }
                if let Some(value) = node.attribute("capacity") {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: format!("<sce:var name=\"{name}\">"),
                            attr: "capacity".into(),
                            value: value.into(),
                            rule: format!(
                                "omitted — a record local is built from one <sce:set> \
                                 per field of {alias}"
                            ),
                        },
                    ));
                }
                let fields =
                    read_record_fields(node, doc_name, format!("<sce:var name=\"{name}\">"))?;
                return Ok(AlgorithmStmt::RecordVar {
                    name,
                    name_spelling: AttributeSpelling::of(node, None, "name"),
                    alias: alias.to_string(),
                    type_spelling: AttributeSpelling::of(node, None, "type"),
                    fields,
                });
            }
            // A union local is built whole as a record local is: one
            // `<sce:set>` names the tag with a variant of its enum and one names
            // each field of that case's record (docs/adr/0092, section 6.1
            // item 5). Which case the tag names, and whether the fields are
            // that case's, need the union and are judged where the import
            // resolves. Or it is copied whole from an element of a list of its
            // union, `init="xs[i]"` (docs/adr/0099, section 5.2), which the
            // judge of the body holds to that shape; never both. It is not a
            // buffer, so it takes no `capacity`.
            if let Some(alias) = sce_type.union_alias() {
                if let Some(value) = node.attribute("capacity") {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: format!("<sce:var name=\"{name}\">"),
                            attr: "capacity".into(),
                            value: value.into(),
                            rule: format!(
                                "omitted — a union local of {alias} is built from its \
                                 <sce:set>s or copied from an element of a list of its union, \
                                 and holds no buffer"
                            ),
                        },
                    ));
                }
                if let Some(init) = node.attribute("init") {
                    if node.children().any(|n| n.is_element()) {
                        return Err(located(
                            node,
                            doc_name,
                            ValidationError::AttributeRuleViolated {
                                element: format!("<sce:var name=\"{name}\">"),
                                attr: "init".into(),
                                value: init.into(),
                                rule: format!(
                                    "omitted, or the <sce:set> children are — a union local \
                                     of {alias} is copied from an element or built from its \
                                     case, not both"
                                ),
                            },
                        ));
                    }
                    return Ok(AlgorithmStmt::UnionCopied {
                        name,
                        name_spelling: AttributeSpelling::of(node, None, "name"),
                        alias: alias.to_string(),
                        type_spelling: AttributeSpelling::of(node, None, "type"),
                        init: init.to_string(),
                        init_spelling: AttributeSpelling::of(node, None, "init"),
                    });
                }
                let fields =
                    read_record_fields(node, doc_name, format!("<sce:var name=\"{name}\">"))?;
                return Ok(AlgorithmStmt::UnionVar {
                    name,
                    name_spelling: AttributeSpelling::of(node, None, "name"),
                    alias: alias.to_string(),
                    type_spelling: AttributeSpelling::of(node, None, "type"),
                    fields,
                });
            }
            // A `bytes` or `list<T>` local is a growable buffer seeded empty
            // and filled via `<sce:append>`: it takes a `capacity`, which it
            // must declare, and no `init`. A scalar takes the required `init`
            // and no `capacity`, but a text, which without one is a text
            // buffer (docs/adr/0184, D3). Each is refused here, on the element, rather
            // than silently dropped; the rules relating the buffer to the
            // signature run once the body is read
            // (`validate_byte_buffer_build`).
            //
            // ⚠ The `capacity` rules ran there too, and placed every refusal
            // at `<sce:body>` — a row the attribute is not on — with a scalar's
            // capacity reported as the text `(present)` (measured 2026-09-23).
            // A map or a set local starts empty and is filled by `<sce:put>`
            // (docs/adr/0108, D5), as a statechart's map variable is: it takes
            // no `init`, and its bound is its type's, which the reader has
            // already required of a held map.
            let init = if sce_type.map_key().is_some() {
                if let Some(stray) = node.attribute("init") {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: format!("<sce:var name=\"{name}\">"),
                            attr: "init".into(),
                            value: stray.into(),
                            rule: format!(
                                "no init — a {} local starts empty and is filled by <sce:put> \
                                 (docs/adr/0108, D5)",
                                sce_type.constructor()
                            ),
                        },
                    ));
                }
                None
            } else if sce_type.is_append_buffer() {
                // Named by its shape, as every buffer refusal names it.
                let buffer_attr = sce_type.without_outer_bound().as_attr();
                if let Some(stray) = node.attribute("init") {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: format!("<sce:var name=\"{name}\">"),
                            attr: "init".into(),
                            value: stray.into(),
                            rule: format!(
                                "no init — a {buffer_attr} buffer starts empty and is filled via \
                                 <sce:append>"
                            ),
                        },
                    ));
                }
                let element = format!("<sce:var name=\"{name}\" type=\"{buffer_attr}\">");
                if bound.is_none() {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::MissingAttribute {
                            element,
                            attr: "capacity".into(),
                        },
                    ));
                }
                None
            } else {
                // A text's bound (docs/adr/0086, section 1.4), which the reader
                // has already required of a held text; a `capacity` beside a
                // local with no length bounds nothing.
                if let (None, Some(stray)) = (&bound, node.attribute("capacity")) {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: format!("<sce:var name=\"{name}\">"),
                            attr: "capacity".into(),
                            value: stray.into(),
                            rule: "omitted — capacity is only valid on a type=\"bytes\", \
                                   type=\"string\" or type=\"list<T>\" local"
                                .into(),
                        },
                    ));
                }
                // A text local that states no `init` is a text buffer, empty and
                // filled only by `<sce:append>` (docs/adr/0184, D3), its bound
                // the type's; every other scalar starts at its `init`.
                if matches!(sce_type, AlgorithmValueType::Text { .. }) {
                    node.attribute("init").map(str::to_string)
                } else {
                    Some(require_attr(node, "init", "<sce:var>", doc_name)?)
                }
            };
            Ok(AlgorithmStmt::Var {
                name,
                name_spelling: AttributeSpelling::of(node, None, "name"),
                sce_type,
                type_spelling: AttributeSpelling::of(node, None, "type"),
                init,
                init_spelling: AttributeSpelling::of(node, None, "init"),
                // The bound is the type's; a refusal of it is placed on the legacy
                // `capacity` where one states it.
                capacity_spelling: AttributeSpelling::of(node, None, "capacity"),
            })
        }
        "assign" => {
            let target = require_attr(node, "target", "<sce:assign>", doc_name)?;
            let expr = require_attr(node, "expr", "<sce:assign>", doc_name)?;
            if let Some(outcome) = node.attribute("outcome") {
                return Err(recursion_unlowered(
                    node,
                    doc_name,
                    &format!("<sce:assign target=\"{target}\" outcome=\"{outcome}\">"),
                    "the outcome of a write that adds nodes to an inout value of an inductive \
                     type, which an algorithm that cannot fail names (docs/adr/0164, D7)",
                ));
            }
            Ok(AlgorithmStmt::Assign {
                target,
                target_spelling: AttributeSpelling::of(node, None, "target"),
                expr,
                expr_spelling: AttributeSpelling::of(node, None, "expr"),
            })
        }
        "append" => {
            let target = require_attr(node, "target", "<sce:append>", doc_name)?;
            let expr = require_attr(node, "expr", "<sce:append>", doc_name)?;
            // docs/adr/0157, D4: a full policy, a limit and an outcome are a
            // statechart list's append's. An algorithm's append fills a buffer
            // its own bound holds, which declares none of them.
            if let Some((attr, value)) = ["on-full", "limit", "outcome"]
                .into_iter()
                .find_map(|attr| node.attribute(attr).map(|value| (attr, value)))
            {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: format!("<sce:append target=\"{target}\">"),
                        attr: attr.into(),
                        value: value.into(),
                        rule: "omitted: on-full, limit and outcome declare what a statechart's \
                               append does when its list is full (docs/adr/0157, D4), and an \
                               algorithm's append fills a buffer, which declares none of them"
                            .into(),
                    },
                ));
            }
            Ok(AlgorithmStmt::Append {
                target,
                target_spelling: AttributeSpelling::of(node, None, "target"),
                expr,
                expr_spelling: AttributeSpelling::of(node, None, "expr"),
            })
        }
        "if" => {
            let cond = require_attr(node, "cond", "<sce:if>", doc_name)?;
            let mut then_body = Vec::new();
            let mut else_body: Option<Vec<AlgorithmStmt>> = None;
            let mut else_node: Option<roxmltree::Node> = None;
            // Every SCE child is judged below: the `<sce:else>` or a
            // statement, and every SCE child of the else a statement.
            read_ledger::closed(node);
            for child in node.children().filter(|n| n.is_element()) {
                if child.tag_name().namespace() != Some(SCE_NAMESPACE) {
                    continue;
                }
                if child.tag_name().name() == "else" {
                    if else_body.is_some() {
                        return Err(located(
                            &child,
                            doc_name,
                            ValidationError::DuplicateId {
                                kind: ForgeKind::Algorithm,
                                what: "else branch".into(),
                                id: "sce:else".into(),
                            },
                        ));
                    }
                    let mut else_stmts = Vec::new();
                    read_ledger::closed(&child);
                    for c in child.children().filter(|n| n.is_element()) {
                        if c.tag_name().namespace() == Some(SCE_NAMESPACE) {
                            else_stmts.push(parse_algorithm_stmt(&c, doc_name)?);
                        }
                    }
                    else_body = Some(else_stmts);
                    else_node = Some(child);
                } else if let Some(else_node) = else_node {
                    // SCE_FORGE.md §4.12: the else branch is what
                    // `<sce:else>` contains, and an `<sce:if>` ends with it.
                    // A statement after it belongs to neither branch as
                    // written, so it is refused rather than read into one.
                    let else_tag = written_tag(&else_node);
                    return Err(located(
                        &child,
                        doc_name,
                        ValidationError::AlgorithmStatementAfterElse {
                            statement: written_tag(&child),
                            else_tag: else_tag.clone(),
                        },
                    )
                    .related_to(related_at(
                        &else_node,
                        doc_name,
                        crate::forge::error::RelatedRole::MustFollow,
                        Some(else_tag),
                    )));
                } else {
                    then_body.push(parse_algorithm_stmt(&child, doc_name)?);
                }
            }
            Ok(AlgorithmStmt::If {
                cond,
                cond_spelling: AttributeSpelling::of(node, None, "cond"),
                then_body,
                else_body,
            })
        }
        "while" => {
            let cond = require_attr(node, "cond", "<sce:while>", doc_name)?;
            // Read unqualified, as `cond` on the line above is. The
            // grammar declares `max-iter` LOCALLY on `<sce:while>`
            // (`sce-forge-ext.xsd`), and that file sets
            // `attributeFormDefault="unqualified"`, so an author writes
            // it with no prefix and every fixture does. Read through
            // `sce_attr` it could never match: that asks for the
            // attribute in the SCE namespace, which an unprefixed
            // attribute is not in. The declared bound was accepted by
            // the XSD and dropped here — the silent-drop class this
            // file's `SCE_ATTRIBUTES` comment names, one namespace over.
            let cond_spelling = AttributeSpelling::of(node, None, "cond");
            // docs/adr/0169, D2.3: every loop of an algorithm states the most
            // passes it makes, so a loop that states none is refused where it
            // is read, on every backend and in `check` alike.
            let Some(max_iter) = read_iteration_bound(node, doc_name)? else {
                let refusal: ForgeError = ValidationError::AlgorithmWhileUnbounded {
                    algorithm: algorithm_name_of(node, doc_name),
                    cond: value_as_written(node, "cond", &cond),
                }
                .into();
                return Err(Located::in_file(
                    WrittenAt::value(cond_spelling.as_ref()).place_reporting(refusal),
                    doc_name,
                ));
            };
            let body = parse_algorithm_body(node, doc_name)?;
            Ok(AlgorithmStmt::While {
                cond,
                cond_spelling,
                body,
                max_iter,
            })
        }
        "foreach" => {
            let item = require_attr(node, "item", "<sce:foreach>", doc_name)?;
            let source = require_attr(node, "in", "<sce:foreach>", doc_name)?;
            let body = parse_algorithm_body(node, doc_name)?;
            Ok(AlgorithmStmt::Foreach {
                item,
                source,
                source_spelling: AttributeSpelling::of(node, None, "in"),
                // docs/adr/0108, D5: a walk over a map binds each entry's key
                // beside its value. Which source it walks is judged once the
                // body is read ([`judge_map_statements`]).
                key: node.attribute("key").map(str::to_string),
                key_spelling: AttributeSpelling::of(node, None, "key"),
                body,
            })
        }
        // docs/adr/0108, D3 and D5: write, remove and empty the entries of a map
        // or a set local, or of an `inout` map or set parameter. Which name
        // each statement may write is judged once the body is read
        // ([`judge_map_statements`]).
        "put" => Ok(AlgorithmStmt::Put {
            target: require_attr(node, "target", "<sce:put>", doc_name)?,
            target_spelling: AttributeSpelling::of(node, None, "target"),
            key: require_attr(node, "key", "<sce:put>", doc_name)?,
            key_spelling: AttributeSpelling::of(node, None, "key"),
            expr: node.attribute("expr").map(str::to_string),
            expr_spelling: AttributeSpelling::of(node, None, "expr"),
            outcome: node.attribute("outcome").map(str::to_string),
            outcome_spelling: AttributeSpelling::of(node, None, "outcome"),
        }),
        "remove" => {
            if let Some(stray) = node.attribute("expr") {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:remove>".into(),
                        attr: "expr".into(),
                        value: stray.into(),
                        rule: "omitted — a remove names the key of the entry it removes, and \
                               takes no value (docs/adr/0108, D3)"
                            .into(),
                    },
                ));
            }
            Ok(AlgorithmStmt::Remove {
                target: require_attr(node, "target", "<sce:remove>", doc_name)?,
                target_spelling: AttributeSpelling::of(node, None, "target"),
                key: require_attr(node, "key", "<sce:remove>", doc_name)?,
                key_spelling: AttributeSpelling::of(node, None, "key"),
                outcome: node.attribute("outcome").map(str::to_string),
                outcome_spelling: AttributeSpelling::of(node, None, "outcome"),
            })
        }
        "clear" => Ok(AlgorithmStmt::Clear {
            target: require_attr(node, "target", "<sce:clear>", doc_name)?,
            target_spelling: AttributeSpelling::of(node, None, "target"),
        }),
        "return" => {
            // Whether the algorithm can fail is its signature's to declare;
            // on a body's return it would be a second, disagreeing answer.
            if let Some(value) = node.attribute("may-fail") {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:return> in <sce:body>".into(),
                        attr: "may-fail".into(),
                        value: value.into(),
                        rule:
                            "omitted — may-fail is declared on the <sce:signature>'s <sce:return>"
                                .into(),
                    },
                ));
            }
            let expr = node.attribute("expr").map(|s| s.to_string());
            Ok(AlgorithmStmt::Return {
                expr,
                expr_spelling: AttributeSpelling::of(node, None, "expr"),
            })
        }
        "call" => {
            // A statechart's `<sce:call expr location>` (docs/adr/0108, D6 item
            // 2) is a statement of another shape, read by the statechart's
            // parser; the grammar declares one element for both, so each reader
            // refuses the other's attributes.
            if let Some((attr, value)) = ["expr", "location"]
                .into_iter()
                .find_map(|attr| node.attribute(attr).map(|value| (attr, value)))
            {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:call>".into(),
                        attr: attr.into(),
                        value: value.to_string(),
                        rule: "an algorithm's <sce:call> names the algorithm it calls in `target` \
                               and its arguments in `args`; `expr` and `location` are a \
                               statechart's spelling of a call"
                            .into(),
                    },
                ));
            }
            let target = require_attr(node, "target", "<sce:call>", doc_name)?;
            let args_spelling = AttributeSpelling::of(node, None, "args");
            let args = match node.attribute("args") {
                Some(list) => call_arguments(list, args_spelling.as_ref(), doc_name)?,
                None => Vec::new(),
            };
            Ok(AlgorithmStmt::Call {
                target,
                target_spelling: AttributeSpelling::of(node, None, "target"),
                args,
                args_spelling,
            })
        }
        "require" => {
            let cond = require_attr(node, "cond", "<sce:require>", doc_name)?;
            Ok(AlgorithmStmt::Require {
                cond,
                cond_spelling: AttributeSpelling::of(node, None, "cond"),
            })
        }
        // docs/adr/0209, D2: the static statements of a generic over a
        // `product` record, each read with its rules of form. An arm met
        // here stands outside a shape, which its reader refuses.
        "fields" | "shape" | "when" | "build" | "give" => {
            crate::forge::field_walk::read(node, doc_name).map(AlgorithmStmt::Static)
        }
        other => Err(located(
            node,
            doc_name,
            ValidationError::UnsupportedKind(format!("<sce:{other}> in algorithm body")),
        )),
    }
}

/// The arguments `<sce:call args>` lists, split where a call's argument
/// grammar splits them ([`crate::forge::expr::argument_ranges`]), each with
/// where it is written. A list that grammar refuses is refused here, at the
/// token it refuses.
fn call_arguments(
    list: &str,
    spelling: Option<&AttributeSpelling>,
    doc_name: &str,
) -> Result<Vec<CallArg>, Located<ForgeError>> {
    // Trimmed first: a refusal's range and every argument's range then index
    // the text the placement reads them against.
    let list = list.trim();
    let ranges = crate::forge::expr::argument_ranges(list).map_err(|refusal| {
        Located::in_file(ExpressionSite::new(list, spelling).place(refusal), doc_name)
    })?;
    Ok(ranges
        .into_iter()
        .map(|range| CallArg {
            expr: list[range.clone()].to_string(),
            spelling: spelling.and_then(|spelling| spelling.piece_trimmed(range)),
        })
        .collect())
}

/// A `bytes` or `list<T>` local as the buffer rules read it: its name, its
/// type, its capacity, and where each is written.
struct AppendBuffer<'a> {
    name: &'a str,
    name_spelling: Option<&'a AttributeSpelling>,
    /// The buffer's type, its bound inside it.
    ty: &'a AlgorithmValueType,
    /// The legacy `capacity`, where one states the buffer's bound.
    capacity_spelling: Option<&'a AttributeSpelling>,
    /// The `type`, whose bracket states the bound where no `capacity` does.
    type_spelling: Option<&'a AttributeSpelling>,
}

impl<'a> AppendBuffer<'a> {
    /// Where the buffer's bound is written, reporting it as written
    /// (SCE_ERROR_CONTRACT.md section 3.1.1): its `capacity` where one states
    /// it, and else the upper part of the outermost bracket of its `type`,
    /// the token a refusal of the bound is about. The whole `type` where its
    /// bracket does not read back.
    fn bound_at(&self) -> WrittenAt<'a> {
        if self.capacity_spelling.is_some() {
            return WrittenAt::value(self.capacity_spelling);
        }
        let upper = self
            .type_spelling
            .and_then(AttributeSpelling::decoded)
            .and_then(|written| outer_bound_range(written.trim()));
        match upper {
            Some(range) => WrittenAt::piece(self.type_spelling, range),
            None => WrittenAt::value(self.type_spelling),
        }
    }
}

/// The range of `ty`, a type as written and trimmed, that the upper part of
/// its outermost bound spans: the text inside its last bracket, after a lower
/// count `J..`, without the whitespace around it. `None` for a type that
/// ends in no bracket.
fn outer_bound_range(ty: &str) -> Option<std::ops::Range<usize>> {
    let close = ty.strip_suffix(']')?.len();
    let open = ty[..close].rfind('[')? + 1;
    let start = open + ty[open..close].find("..").map_or(0, |at| at + 2);
    let upper = &ty[start..close];
    let from = start + (upper.len() - upper.trim_start().len());
    let to = close - (upper.len() - upper.trim_end().len());
    (from < to).then_some(from..to)
}

/// SCE byte-buffer-build (SCE_FORGE.md §4.12): every `bytes` or `list<T>`
/// local of the body, and every text buffer (docs/adr/0184, D3), in document
/// order. Recurses into block statements so a buffer declared at any nesting
/// depth is seen.
fn collect_append_buffers<'a>(stmts: &'a [AlgorithmStmt], buffers: &mut Vec<AppendBuffer<'a>>) {
    for s in stmts {
        match s {
            AlgorithmStmt::Var {
                name,
                name_spelling,
                sce_type,
                type_spelling,
                init,
                capacity_spelling,
                ..
            } if is_buffer_local(sce_type, init.as_deref()) => buffers.push(AppendBuffer {
                name,
                name_spelling: name_spelling.as_ref(),
                ty: sce_type,
                capacity_spelling: capacity_spelling.as_ref(),
                type_spelling: type_spelling.as_ref(),
            }),
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                collect_append_buffers(then_body, buffers);
                if let Some(eb) = else_body {
                    collect_append_buffers(eb, buffers);
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                collect_append_buffers(body, buffers);
            }
            AlgorithmStmt::Var { .. }
            | AlgorithmStmt::RecordVar { .. }
            | AlgorithmStmt::RecordFromCall { .. }
            | AlgorithmStmt::UnionVar { .. }
            | AlgorithmStmt::UnionCopied { .. }
            | AlgorithmStmt::Assign { .. }
            | AlgorithmStmt::Append { .. }
            // A map's statements write a map, which is no buffer
            // (docs/adr/0108, D5).
            | AlgorithmStmt::Put { .. }
            | AlgorithmStmt::Remove { .. }
            | AlgorithmStmt::Clear { .. }
            | AlgorithmStmt::Return { .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. }
            // docs/adr/0209, D5: what a static statement holds is judged in
            // the forms of its generic.
            | AlgorithmStmt::Static(_) => {}
        }
    }
}

/// SCE byte-buffer-build (SCE_FORGE.md §4.12): the buffer rules that relate
/// a `bytes` or `list<T>` local to the rest of the document. v2 accepts one
/// output buffer, which is the algorithm's returned value
/// ([`output_buffer_of`]), declared with the return's own type and
/// `capacity == returns-max-size`, and beside it any number of working
/// `list<T>` buffers, each held to its own capacity. The rules of the output
/// bind the list or the byte string a body returns, which Rust and C11 write
/// into the destination its caller hands them (docs/adr/0082), and no list
/// the body only holds: a body whose signature returns no buffer holds working
/// lists alone ([`judge_buffers_beside_no_output`]; docs/adr/0082, section 8).
/// Every return names the output, and a loop over a buffer does not append to
/// it. What a `<sce:var>` or the signature's `<sce:return>` breaks on its own
/// is refused when that element is read.
///
/// Each refusal is placed at the buffer it is about — its `name`, or the
/// attribute that states its bound, its `capacity` or its `type` — however
/// deeply the buffer is nested. Each spells the buffer's
/// type through [`AlgorithmValueType::as_attr`], which is `bytes` for a byte
/// buffer, so every message a `bytes` document could already receive is
/// unchanged.
///
/// ⚠ They were placed at `<sce:body>`, whose row holds neither, with the
/// capacity's `actual` on another row (measured 2026-09-23).
fn validate_byte_buffer_build(
    sig: &AlgorithmSignature,
    body: &[AlgorithmStmt],
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    let mut buffers = Vec::new();
    collect_append_buffers(body, &mut buffers);
    let returns_buffer = sig
        .return_type
        .as_ref()
        .is_some_and(AlgorithmValueType::is_append_buffer);
    if buffers.is_empty() {
        if returns_buffer {
            refuse_returns_besides_the_output(body, sig, None, doc_name)?;
        }
        return Ok(());
    }
    let place = |at: WrittenAt<'_>, refusal: ValidationError| {
        Located::in_file(at.place_reporting(refusal.into()), doc_name)
    };
    let names: Vec<&str> = buffers.iter().map(|b| b.name).collect();
    // The output, the buffer the signature returns. A signature that returns
    // no buffer has none, and its body holds working lists alone.
    let Some(buffer) =
        output_buffer_of(sig, body).and_then(|name| buffers.iter().find(|b| b.name == name))
    else {
        return judge_buffers_beside_no_output(body, &buffers, &names, doc_name);
    };
    // The buffer's type as its shape, its bound left out: the bound is judged on
    // its own below, so every message names the buffer as it always has.
    let shape = buffer.ty.without_outer_bound();
    let buffer_attr = shape.as_attr();

    // The buffer is the algorithm's output — the signature must return
    // exactly the buffer's type: a `list<int64>` buffer is not a `list<int32>`
    // return, nor a `bytes` one.
    if sig
        .return_type
        .as_ref()
        .map(AlgorithmValueType::without_outer_bound)
        != Some(shape)
    {
        return Err(place(
            WrittenAt::attribute(buffer.name_spelling),
            buffer_not_returned(buffer),
        ));
    }

    // Capacity and returns-max-size describe the same buffer from two angles
    // (the `<sce:var>` bound and the function contract); the Rust `SceBytes<N>`
    // type and the C11 result struct's `bytes[N]` array must agree. In a
    // generic either may be an expression of its bound parameters, whose
    // number is its instance's: the two are one bound where their normal forms
    // are equal, and nothing else is decided of them (docs/adr/0192, D2).
    let returned = sig
        .return_type
        .as_ref()
        .and_then(AlgorithmValueType::stated_outer_bound);
    let held = buffer.ty.stated_outer_bound();
    if let (Some(returned), Some(held)) = (returned, held) {
        if (returned.expr.is_some() || held.expr.is_some()) && returned.expr != held.expr {
            return Err(place(
                buffer.bound_at(),
                ValidationError::BoundExprNotComparable {
                    site: format!("<sce:var name=\"{}\" type=\"{buffer_attr}\">", buffer.name),
                    value: held.upper(),
                    place: returned.upper(),
                },
            ));
        }
    }
    let rms = sig
        .returns_max_size()
        .expect("a buffer return without returns-max-size is refused when it is read");
    let capacity = buffer
        .ty
        .stated_outer_bound()
        .map(|bound| bound.max)
        .expect("a buffer <sce:var> without capacity is refused when it is read");
    if capacity != rms {
        return Err(place(
            buffer.bound_at(),
            ValidationError::InvalidAttribute {
                element: format!("<sce:var name=\"{}\" type=\"{buffer_attr}\">", buffer.name),
                attr: "capacity".into(),
                value: capacity.to_string(),
                // The signature's returns-max-size is the one legal value.
                allowed: vec![rms.to_string()],
            },
        ));
    }

    // Every other buffer is a working one, which only a list is: a byte
    // string is built to be returned, and a second one has nothing to be.
    if let Some(extra) = buffers
        .iter()
        .find(|b| b.name != buffer.name && b.ty.list_elem().is_none())
    {
        let extra_attr = extra.ty.without_outer_bound().as_attr();
        return Err(place(
            WrittenAt::attribute(extra.name_spelling),
            ValidationError::IncompatibleAttributes {
                element: "<sce:body>".into(),
                detail: format!(
                    "{extra_attr} buffer '{}' beside the output buffer '{}'; byte-buffer-build v2 \
                     builds a {extra_attr} buffer only as the returned value, and a working \
                     buffer is a list<T> — SCE_FORGE.md §4.12",
                    extra.name, buffer.name
                ),
            },
        ));
    }

    judge_buffer_uses(body, Some(buffer.name), &names, &[], doc_name)?;
    if returns_buffer {
        refuse_returns_besides_the_output(body, sig, Some(buffer.name), doc_name)?;
    }
    let texts: Vec<&str> = buffers
        .iter()
        .filter(|b| matches!(b.ty, AlgorithmValueType::Text { .. }))
        .map(|b| b.name)
        .collect();
    refuse_text_buffer_writes(body, &texts, doc_name)
}

/// The refusal of `buffer`, at its `name`, as a buffer of a type the signature
/// does not return: a byte string or a text built where nothing returns it, or
/// an output of another type than the return (SCE_FORGE.md §4.12).
fn buffer_not_returned(buffer: &AppendBuffer<'_>) -> ValidationError {
    let buffer_attr = buffer.ty.without_outer_bound().as_attr();
    ValidationError::IncompatibleAttributes {
        element: "<sce:body>".into(),
        detail: format!(
            "{buffer_attr} buffer '{}' is declared but the signature does not return \
             `{buffer_attr}`; byte-buffer-build v2 builds a byte string or a text only as \
             the value the signature returns, and the buffer a body returns is of the \
             returned type — SCE_FORGE.md §4.12",
            buffer.name
        ),
    }
}

/// SCE byte-buffer-build v2 (SCE_FORGE.md §4.12; docs/adr/0082, section 8):
/// the buffers of a body whose signature returns no buffer. Each is a working
/// list, an ordinary bounded local: declared with its bound, built by
/// `<sce:append>` or taken whole from a call that returns a list, and read by
/// `len`, an index, a `<sce:foreach>` and as an argument. The rules of the
/// output bind the list a body returns, the destination its caller hands it,
/// and no list the body only holds. Its appends are held to each list's bound
/// as every list's are: proven within it in a body that declares no
/// `may-fail`, or the algorithm is refused at the append
/// (`algorithm/append-past-capacity`, judged once with the body's integer
/// operations), and checked where it runs in one that does, whose return
/// reports the failure. What is refused here:
///
/// - a byte string or a text buffer, which is built only to be returned, at
///   its `name` ([`buffer_not_returned`]);
/// - a return of a working list, and a loop that appends to the list it walks
///   ([`judge_buffer_uses`]).
fn judge_buffers_beside_no_output(
    body: &[AlgorithmStmt],
    buffers: &[AppendBuffer<'_>],
    names: &[&str],
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    if let Some(built) = buffers.iter().find(|b| b.ty.list_elem().is_none()) {
        return Err(Located::in_file(
            WrittenAt::attribute(built.name_spelling)
                .place_reporting(buffer_not_returned(built).into()),
            doc_name,
        ));
    }
    judge_buffer_uses(body, None, names, &[], doc_name)
}

/// docs/adr/0184, D3: a text buffer is written by `<sce:append>` alone, each
/// append a whole text or one encoded scalar value, which is why what it holds
/// is UTF-8 with no check of the whole. An `<sce:assign>` to it, whole or at an
/// index, would write it some other way, so it is refused at its `target`, at
/// any depth of `stmts`; `text_buffers` names every text buffer of the body.
fn refuse_text_buffer_writes(
    stmts: &[AlgorithmStmt],
    text_buffers: &[&str],
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    if text_buffers.is_empty() {
        return Ok(());
    }
    for s in stmts {
        match s {
            AlgorithmStmt::Assign {
                target,
                target_spelling,
                ..
            } => {
                let root = target
                    .trim()
                    .split(['[', '.'])
                    .next()
                    .unwrap_or_default()
                    .trim();
                if text_buffers.contains(&root) {
                    let refusal = ValidationError::IncompatibleAttributes {
                        element: "<sce:assign>".into(),
                        detail: format!(
                            "writes the text buffer '{root}', which is written by <sce:append> \
                             alone, a whole text or one encoded code point at a time, so that \
                             what it holds is UTF-8 — docs/adr/0184, D3"
                        ),
                    };
                    return Err(Located::in_file(
                        WrittenAt::attribute(target_spelling.as_ref())
                            .place_reporting(refusal.into()),
                        doc_name,
                    ));
                }
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                refuse_text_buffer_writes(then_body, text_buffers, doc_name)?;
                if let Some(eb) = else_body {
                    refuse_text_buffer_writes(eb, text_buffers, doc_name)?;
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                refuse_text_buffer_writes(body, text_buffers, doc_name)?;
            }
            AlgorithmStmt::Var { .. }
            | AlgorithmStmt::RecordVar { .. }
            | AlgorithmStmt::RecordFromCall { .. }
            | AlgorithmStmt::UnionVar { .. }
            | AlgorithmStmt::UnionCopied { .. }
            | AlgorithmStmt::Append { .. }
            | AlgorithmStmt::Put { .. }
            | AlgorithmStmt::Remove { .. }
            | AlgorithmStmt::Clear { .. }
            | AlgorithmStmt::Return { .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. }
            // docs/adr/0209, D5: what a static statement holds is judged in
            // the forms of its generic.
            | AlgorithmStmt::Static(_) => {}
        }
    }
    Ok(())
}

/// SCE byte-buffer-build v2 (SCE_FORGE.md §4.12): an algorithm that returns a
/// byte string or a list returns its output buffer, by name, from every
/// `<sce:return>` at any depth of `stmts`. Rust and C11 write the returned
/// value into a destination the caller holds, which is the output buffer, so
/// a return of any other value (a parameter, a call, a literal) has nothing
/// it is written into. A list another algorithm returns is taken whole by an
/// `<sce:assign>` to the output, which is then returned. `output` is the
/// body's output buffer, `None` for a body that declares no buffer, whose
/// first return is refused.
fn refuse_returns_besides_the_output(
    stmts: &[AlgorithmStmt],
    sig: &AlgorithmSignature,
    output: Option<&str>,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    for s in stmts {
        match s {
            AlgorithmStmt::Return {
                expr: Some(expr),
                expr_spelling,
            } => {
                let written = expr.trim();
                if Some(written) == output {
                    continue;
                }
                let returned = sig
                    .return_type
                    .as_ref()
                    .map(AlgorithmValueType::as_attr)
                    .unwrap_or_default();
                let detail = match output {
                    Some(output) => format!(
                        "returns `{written}`, but the body's output buffer is '{output}'; \
                         byte-buffer-build v2 returns the output buffer, by name, from every \
                         return — SCE_FORGE.md §4.12"
                    ),
                    None => format!(
                        "returns `{written}`, but the signature returns `{returned}`, which \
                         byte-buffer-build v2 returns only as a buffer the body declares and \
                         builds: declare `<sce:var name=\"out\" type=\"{returned}\"/>`, fill \
                         it (a list another algorithm returns is taken whole by \
                         `<sce:assign target=\"out\" expr=\"f(...)\"/>`) and return it — \
                         SCE_FORGE.md §4.12"
                    ),
                };
                let refusal = ValidationError::IncompatibleAttributes {
                    element: "<sce:return>".into(),
                    detail,
                };
                return Err(Located::in_file(
                    WrittenAt::attribute(expr_spelling.as_ref()).place_reporting(refusal.into()),
                    doc_name,
                ));
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                refuse_returns_besides_the_output(then_body, sig, output, doc_name)?;
                if let Some(eb) = else_body {
                    refuse_returns_besides_the_output(eb, sig, output, doc_name)?;
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                refuse_returns_besides_the_output(body, sig, output, doc_name)?;
            }
            AlgorithmStmt::Var { .. }
            | AlgorithmStmt::RecordVar { .. }
            | AlgorithmStmt::RecordFromCall { .. }
            | AlgorithmStmt::UnionVar { .. }
            | AlgorithmStmt::UnionCopied { .. }
            | AlgorithmStmt::Assign { .. }
            | AlgorithmStmt::Append { .. }
            | AlgorithmStmt::Put { .. }
            | AlgorithmStmt::Remove { .. }
            | AlgorithmStmt::Clear { .. }
            | AlgorithmStmt::Return { expr: None, .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. }
            // docs/adr/0209, D5: what a static statement holds is judged in
            // the forms of its generic.
            | AlgorithmStmt::Static(_) => {}
        }
    }
    Ok(())
}

/// SCE byte-buffer-build v2 (SCE_FORGE.md §4.12): the rules that relate a
/// buffer to the statements that read it, at any depth of `stmts`.
///
/// - A `<sce:return>` that names a buffer names `output`: Rust and C11 write
///   the output into the caller's destination, so a body that returned one
///   buffer here and another there would have two destinations. `output` is
///   `None` for a body whose signature returns no buffer, which returns none
///   of the working lists it holds.
/// - A `<sce:foreach>` over a buffer does not append to it, at any depth of
///   its body: the loop walks the elements the buffer holds when it starts,
///   and an append inside it would move the end it walks to. `iterating` is
///   every enclosing loop over a buffer, with the `in` it is written at.
fn judge_buffer_uses(
    stmts: &[AlgorithmStmt],
    output: Option<&str>,
    buffers: &[&str],
    iterating: &[(&str, Option<&AttributeSpelling>)],
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    let place = |at: WrittenAt<'_>, refusal: ValidationError| {
        Located::in_file(at.place_reporting(refusal.into()), doc_name)
    };
    for s in stmts {
        match s {
            AlgorithmStmt::Return {
                expr: Some(expr),
                expr_spelling,
            } => {
                let name = expr.trim();
                if Some(name) != output && buffers.contains(&name) {
                    let detail = match output {
                        Some(output) => format!(
                            "returns the buffer '{name}', but the body's output buffer is \
                             '{output}'; byte-buffer-build v2 returns one buffer, by name, \
                             from every return — SCE_FORGE.md §4.12"
                        ),
                        None => format!(
                            "returns the list '{name}', which the body holds, but the signature \
                             returns no list; byte-buffer-build v2 returns a buffer only as the \
                             value the signature returns — SCE_FORGE.md §4.12"
                        ),
                    };
                    return Err(place(
                        WrittenAt::attribute(expr_spelling.as_ref()),
                        ValidationError::IncompatibleAttributes {
                            element: "<sce:return>".into(),
                            detail,
                        },
                    ));
                }
            }
            AlgorithmStmt::Append { target, .. } => {
                let target = target.trim();
                if let Some((walked, at)) = iterating.iter().find(|(walked, _)| *walked == target) {
                    return Err(place(
                        WrittenAt::attribute(*at),
                        ValidationError::IncompatibleAttributes {
                            element: format!("<sce:foreach in=\"{walked}\">"),
                            detail: format!(
                                "the loop appends to '{walked}', the buffer it walks; an append \
                                 would move the end the loop walks to, so byte-buffer-build v2 \
                                 walks a buffer only in a loop that does not append to it — \
                                 SCE_FORGE.md §4.12"
                            ),
                        },
                    ));
                }
            }
            AlgorithmStmt::Foreach {
                source,
                source_spelling,
                body,
                ..
            } => {
                let source = source.trim();
                if buffers.contains(&source) {
                    let mut inner = iterating.to_vec();
                    inner.push((source, source_spelling.as_ref()));
                    judge_buffer_uses(body, output, buffers, &inner, doc_name)?;
                } else {
                    judge_buffer_uses(body, output, buffers, iterating, doc_name)?;
                }
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                judge_buffer_uses(then_body, output, buffers, iterating, doc_name)?;
                if let Some(eb) = else_body {
                    judge_buffer_uses(eb, output, buffers, iterating, doc_name)?;
                }
            }
            AlgorithmStmt::While { body, .. } => {
                judge_buffer_uses(body, output, buffers, iterating, doc_name)?;
            }
            AlgorithmStmt::Var { .. }
            | AlgorithmStmt::RecordVar { .. }
            | AlgorithmStmt::RecordFromCall { .. }
            | AlgorithmStmt::UnionVar { .. }
            | AlgorithmStmt::UnionCopied { .. }
            | AlgorithmStmt::Assign { .. }
            | AlgorithmStmt::Put { .. }
            | AlgorithmStmt::Remove { .. }
            | AlgorithmStmt::Clear { .. }
            | AlgorithmStmt::Return { expr: None, .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. }
            // docs/adr/0209, D5: what a static statement holds is judged in
            // the forms of its generic.
            | AlgorithmStmt::Static(_) => {}
        }
    }
    Ok(())
}

/// RFC §synth-5-A `algorithm/lvalue-unsupported`: parameters are read-only
/// in v1, and so is a `<sce:foreach>` item, which is an element of the
/// collection it iterates — a parameter or an imported collection, both
/// read-only. Walks the body recursively, and refuses an assignment or an
/// append to either at its `target` — the attribute the name is written in,
/// however deeply the statement is nested.
///
/// ⚠ It was refused at `<sce:body>`, "the nearest container element the
/// diagnostic can point to without re-threading nodes through the IR" — a
/// row that holds neither the statement nor the name (measured 2026-09-23).
/// The IR now carries where each attribute is written.
fn reject_param_assignment(
    stmts: &[AlgorithmStmt],
    sig: &AlgorithmSignature,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    reject_read_only_assignment(stmts, sig, &[], doc_name)
}

/// [`reject_param_assignment`] with the foreach `items` in scope.
fn reject_read_only_assignment(
    stmts: &[AlgorithmStmt],
    sig: &AlgorithmSignature,
    items: &[&str],
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    for s in stmts {
        match s {
            AlgorithmStmt::Assign {
                target,
                target_spelling,
                ..
            }
            | AlgorithmStmt::Append {
                target,
                target_spelling,
                ..
            } => {
                let head = target.split(['.', '[']).next().unwrap_or(target).trim();
                let restriction = if sig.params.iter().any(|p| p.name == head) {
                    Some("algorithm parameters are read-only in v1")
                } else if items.contains(&head) {
                    Some(
                        "a foreach item is read-only in v1 — it is an element of the \
                         collection it iterates",
                    )
                } else {
                    None
                };
                if let Some(restriction) = restriction {
                    let refusal: ForgeError = ValidationError::AlgorithmLvalueUnsupported {
                        target: target.clone(),
                        restriction: restriction.into(),
                    }
                    .into();
                    return Err(Located::in_file(
                        WrittenAt::value(target_spelling.as_ref()).place_reporting(refusal),
                        doc_name,
                    ));
                }
            }
            // A map's statements write a parameter only where it is declared
            // `inout`, and never a loop's item (docs/adr/0108, D6 item 2).
            AlgorithmStmt::Put {
                target,
                target_spelling,
                ..
            }
            | AlgorithmStmt::Remove {
                target,
                target_spelling,
                ..
            }
            | AlgorithmStmt::Clear {
                target,
                target_spelling,
            } => {
                let head = target.trim();
                let restriction = if sig.inout_param(head).is_some() {
                    None
                } else if sig.params.iter().any(|p| p.name == head) {
                    Some(
                        "a map or a set parameter is written only where it is declared \
                         inout=\"true\" (docs/adr/0108, D6)",
                    )
                } else if items.contains(&head) {
                    Some(
                        "a foreach item is read-only in v1 — it is an element of the \
                         collection it iterates",
                    )
                } else {
                    None
                };
                if let Some(restriction) = restriction {
                    let refusal: ForgeError = ValidationError::AlgorithmLvalueUnsupported {
                        target: target.clone(),
                        restriction: restriction.into(),
                    }
                    .into();
                    return Err(Located::in_file(
                        WrittenAt::value(target_spelling.as_ref()).place_reporting(refusal),
                        doc_name,
                    ));
                }
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                reject_read_only_assignment(then_body, sig, items, doc_name)?;
                if let Some(eb) = else_body {
                    reject_read_only_assignment(eb, sig, items, doc_name)?;
                }
            }
            AlgorithmStmt::While { body, .. } => {
                reject_read_only_assignment(body, sig, items, doc_name)?;
            }
            AlgorithmStmt::Foreach {
                item, key, body, ..
            } => {
                let mut inner = items.to_vec();
                inner.push(item.as_str());
                inner.extend(key.as_deref());
                reject_read_only_assignment(body, sig, &inner, doc_name)?;
            }
            // Bound to a local's own name, which no statement here writes.
            AlgorithmStmt::Var { .. }
            | AlgorithmStmt::RecordVar { .. }
            | AlgorithmStmt::RecordFromCall { .. }
            | AlgorithmStmt::UnionVar { .. }
            | AlgorithmStmt::UnionCopied { .. }
            | AlgorithmStmt::Return { .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. }
            // docs/adr/0209, D5: what a static statement holds is judged in
            // the forms of its generic.
            | AlgorithmStmt::Static(_) => {}
        }
    }
    Ok(())
}

/// SCE_FORGE.md §3.4.1: a precondition hands its failure to the caller, and
/// only an algorithm that declares `may-fail` has a failure to hand. Walks
/// the body recursively and refuses the first `<sce:require>` of one that
/// does not, at its `cond`.
fn reject_require_without_may_fail(
    stmts: &[AlgorithmStmt],
    sig: &AlgorithmSignature,
    algorithm: &str,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    if sig.may_fail {
        return Ok(());
    }
    for s in stmts {
        match s {
            AlgorithmStmt::Require {
                cond,
                cond_spelling,
            } => {
                let refusal: ForgeError = ValidationError::AlgorithmRequireWithoutMayFail {
                    algorithm: algorithm.to_string(),
                    cond: cond.clone(),
                }
                .into();
                return Err(Located::in_file(
                    WrittenAt::value(cond_spelling.as_ref()).place_reporting(refusal),
                    doc_name,
                ));
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                reject_require_without_may_fail(then_body, sig, algorithm, doc_name)?;
                if let Some(eb) = else_body {
                    reject_require_without_may_fail(eb, sig, algorithm, doc_name)?;
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                reject_require_without_may_fail(body, sig, algorithm, doc_name)?;
            }
            AlgorithmStmt::Var { .. }
            | AlgorithmStmt::RecordVar { .. }
            | AlgorithmStmt::RecordFromCall { .. }
            | AlgorithmStmt::UnionVar { .. }
            | AlgorithmStmt::UnionCopied { .. }
            | AlgorithmStmt::Assign { .. }
            | AlgorithmStmt::Append { .. }
            | AlgorithmStmt::Put { .. }
            | AlgorithmStmt::Remove { .. }
            | AlgorithmStmt::Clear { .. }
            | AlgorithmStmt::Return { .. }
            | AlgorithmStmt::Call { .. }
            // docs/adr/0209, D5: a precondition an arm holds is judged in the
            // arm's form.
            | AlgorithmStmt::Static(_) => {}
        }
    }
    Ok(())
}

/// docs/adr/0108, D6 item 2: an `inout` slot is given only to an algorithm
/// that does not declare `may-fail`, whose writes are never left half done;
/// the first `inout` parameter of one that does is refused at its `inout`.
fn reject_inout_on_may_fail(
    sig: &AlgorithmSignature,
    algorithm: &str,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    if !sig.may_fail {
        return Ok(());
    }
    let Some(param) = sig.params.iter().find(|p| p.inout) else {
        return Ok(());
    };
    let refusal: ForgeError = ValidationError::AlgorithmInoutOnMayFail {
        algorithm: algorithm.to_string(),
        param: param.name.clone(),
        value: "true".to_string(),
    }
    .into();
    Err(Located::in_file(
        WrittenAt::value(param.inout_spelling.as_ref()).place_reporting(refusal),
        doc_name,
    ))
}

/// The map and set slots an algorithm's statements write and walk
/// (docs/adr/0108, D3 to D6), by name: each parameter and local of a map or a
/// set type, with its type, and each local of an enum, with the alias of its
/// enum, which an `outcome` names.
struct MapSlots<'a> {
    maps: Vec<(&'a str, &'a AlgorithmValueType)>,
    enum_locals: Vec<(&'a str, &'a str)>,
    /// The document each enum the algorithm imports is, by its alias: what
    /// tells a local of the standard outcome enum from a local of another.
    enum_imports: &'a [(String, String)],
    may_fail: bool,
}

impl MapSlots<'_> {
    fn map(&self, name: &str) -> Option<&AlgorithmValueType> {
        let name = name.trim();
        self.maps
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, ty)| *ty)
    }
}

/// The structure of the map statements and loops of an algorithm's body
/// (docs/adr/0108, D3 to D6), judged once the body is read so the refusal is
/// backend-independent: a `<sce:put>`, `<sce:remove>` and `<sce:clear>` name a
/// map or set slot by `target`; a put into a map names its value and one into
/// a set none; an `outcome` names a local of the standard enum of its
/// statement; in an algorithm that does not declare `may-fail`, every put
/// names one, since a put with none fails on a full map (D6 item 2); and a
/// `<sce:foreach key>` walks a map, a set binding its keys as the item. Which
/// key and value fit the map's types is judged with the rest of the body's
/// expressions, where a backend renders it. Whether a parameter may be
/// written at all is [`reject_read_only_assignment`]'s.
fn judge_map_statements(
    stmts: &[AlgorithmStmt],
    slots: &MapSlots<'_>,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    let rule = |spelling: Option<&AttributeSpelling>,
                element: String,
                attr: &str,
                value: &str,
                rule: String| {
        let refusal: ForgeError = ValidationError::AttributeRuleViolated {
            element,
            attr: attr.to_string(),
            value: value.to_string(),
            rule,
        }
        .into();
        Located::in_file(
            WrittenAt::value(spelling).place_reporting(refusal),
            doc_name,
        )
    };
    let target_rule = |target: &str, spelling: Option<&AttributeSpelling>, element: &str| {
        rule(
            spelling,
            format!("<sce:{element}>"),
            "target",
            target,
            format!(
                "the name of a map or a set local, or of an inout map or set parameter — \
                 `{}` is none (docs/adr/0108, D5)",
                target.trim()
            ),
        )
    };
    let outcome_rule = |outcome: &Option<String>,
                        spelling: Option<&AttributeSpelling>,
                        element: &str,
                        document: &str,
                        variants: &str|
     -> Result<(), Located<ForgeError>> {
        let Some(outcome) = outcome else {
            return Ok(());
        };
        let named = outcome.trim();
        let standard = slots
            .enum_locals
            .iter()
            .find(|(local, _)| *local == named)
            .and_then(|(_, alias)| {
                slots
                    .enum_imports
                    .iter()
                    .find(|(imported, _)| imported.as_str() == *alias)
            })
            .is_some_and(|(_, src)| src.trim() == document);
        if standard {
            return Ok(());
        }
        Err(rule(
            spelling,
            format!("<sce:{element}>"),
            "outcome",
            outcome,
            format!(
                "the name of a local of the standard enum `{document}` ({variants}), which the \
                 statement writes what it did to (docs/adr/0108, D4)"
            ),
        ))
    };
    for s in stmts {
        match s {
            AlgorithmStmt::Put {
                target,
                target_spelling,
                expr,
                expr_spelling,
                outcome,
                outcome_spelling,
                ..
            } => {
                let Some(ty) = slots.map(target) else {
                    return Err(target_rule(target, target_spelling.as_ref(), "put"));
                };
                let element = format!("<sce:put target=\"{}\">", target.trim());
                match (ty, expr) {
                    (AlgorithmValueType::Map { value, .. }, None) => {
                        return Err(rule(
                            target_spelling.as_ref(),
                            element,
                            "expr",
                            "",
                            format!(
                                "the value the put writes at the key, a value of `{value}` \
                                 (docs/adr/0108, D3)"
                            ),
                        ));
                    }
                    (AlgorithmValueType::Set { .. }, Some(stray)) => {
                        return Err(rule(
                            expr_spelling.as_ref(),
                            element,
                            "expr",
                            stray,
                            format!(
                                "omitted — the set `{}` holds keys that carry no value, so a put \
                                 into it names the key alone (docs/adr/0108, D3)",
                                target.trim()
                            ),
                        ));
                    }
                    _ => {}
                }
                if outcome.is_none() && !slots.may_fail {
                    return Err(rule(
                        target_spelling.as_ref(),
                        element,
                        "outcome",
                        "",
                        "the name of a local of the standard enum \
                         `sce:std/collection/put_outcome.scxml` — an algorithm that does not \
                         declare may-fail names an outcome on every put, since a put with none \
                         fails on a full map (docs/adr/0108, D6)"
                            .to_string(),
                    ));
                }
                outcome_rule(
                    outcome,
                    outcome_spelling.as_ref(),
                    "put",
                    crate::forge::static_datamodel::PUT_OUTCOME_DOCUMENT,
                    "inserted, replaced, full",
                )?;
            }
            AlgorithmStmt::Remove {
                target,
                target_spelling,
                outcome,
                outcome_spelling,
                ..
            } => {
                if slots.map(target).is_none() {
                    return Err(target_rule(target, target_spelling.as_ref(), "remove"));
                }
                outcome_rule(
                    outcome,
                    outcome_spelling.as_ref(),
                    "remove",
                    crate::forge::static_datamodel::REMOVE_OUTCOME_DOCUMENT,
                    "removed, absent",
                )?;
            }
            AlgorithmStmt::Clear {
                target,
                target_spelling,
            } => {
                if slots.map(target).is_none() {
                    return Err(target_rule(target, target_spelling.as_ref(), "clear"));
                }
            }
            AlgorithmStmt::Foreach {
                source,
                key: Some(key),
                key_spelling,
                body,
                ..
            } => {
                if !matches!(slots.map(source), Some(AlgorithmValueType::Map { .. })) {
                    let why = if slots.map(source).is_some() {
                        "omitted — a walk over a set binds each key as its item, and no other"
                    } else {
                        "omitted — only a walk over a map binds each entry's key beside its value"
                    };
                    return Err(rule(
                        key_spelling.as_ref(),
                        format!("<sce:foreach in=\"{}\">", source.trim()),
                        "key",
                        key,
                        format!("{why} (docs/adr/0108, D5)"),
                    ));
                }
                judge_map_statements(body, slots, doc_name)?;
            }
            AlgorithmStmt::Foreach { body, .. } | AlgorithmStmt::While { body, .. } => {
                judge_map_statements(body, slots, doc_name)?;
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                judge_map_statements(then_body, slots, doc_name)?;
                if let Some(eb) = else_body {
                    judge_map_statements(eb, slots, doc_name)?;
                }
            }
            AlgorithmStmt::Var { .. }
            | AlgorithmStmt::RecordVar { .. }
            | AlgorithmStmt::RecordFromCall { .. }
            | AlgorithmStmt::UnionVar { .. }
            | AlgorithmStmt::UnionCopied { .. }
            | AlgorithmStmt::Assign { .. }
            | AlgorithmStmt::Append { .. }
            | AlgorithmStmt::Return { .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. }
            // docs/adr/0209, D5: what a static statement holds is judged in
            // the forms of its generic.
            | AlgorithmStmt::Static(_) => {}
        }
    }
    Ok(())
}

// ── Link kind parser (RFC §synth-5-C, item B6) ───────────────────────
//
// Byte-stream link endpoint surface with the parse-time pair of
// the §synth-5-C negative-coverage diagnostics. The OS-axis pair is
// not emitted here because the parser cannot see the value it would
// judge: `platform.os` lives per-machine in deploy.yaml (RFC
// §synth-5-C), which this parser never reads. Emitting
// it requires the forge × deploy.yaml join, not a change to this
// surface.
// Surface: `<sce:link-class>` enum (5 classes; unknown values
// raise the dedicated `link/link-class-unknown`) +
// `<sce:framer ref="..."/>` required (`link/framer-missing` if
// absent) + `<sce:backpressure>` required
// (`link/backpressure-undeclared` if absent — declared
// intentionally rather than inheriting an implicit default) +
// `<sce:events>` rows + the `<sce:rx-pool>` / `<sce:tx-pool>`
// references into a sibling buffer-pool document (RFC §synth-5-E).
fn parse_link(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<LinkModel, Located<ForgeError>> {
    let doc_name = label.identifier;

    // `<sce:link-class>` body text — the closed enum at
    // `LinkClass::ALL_NAMES`. Missing element raises
    // `validation/missing-element`; unknown body text raises the
    // dedicated `link/link-class-unknown` diagnostic (item B6 — RFC
    // §synth-5-C 5-class enum).
    let class_node = find_sce_child(root, "link-class").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Link,
                element: "sce:link-class".into(),
            },
        )
    })?;
    let class_text = class_node.text().unwrap_or("").trim().to_string();
    let class = LinkClass::from_attr(&class_text).ok_or_else(|| {
        located(
            &class_node,
            label.diagnostic_label,
            ValidationError::LinkLinkClassUnknown {
                name: doc_name.to_string(),
                value: class_text.clone(),
            },
        )
    })?;

    // `<sce:framer ref="...">` is required on every link kind
    // (RFC §synth-5-C). Absence raises the dedicated `link/framer-missing`
    // diagnostic; presence without a `ref=` attribute raises the
    // generic `validation/missing-attribute`.
    let framer_node = find_sce_child(root, "framer").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::LinkFramerMissing {
                name: doc_name.to_string(),
            },
        )
    })?;
    let framer = require_attr(&framer_node, "ref", "<sce:framer>", doc_name)?;
    // `length-field="F" length-counts="following|frame"`: the framer's field that
    // states a frame's length, where the link frames a stream by its framer's
    // header (docs/adr/0111, amendment of 2026-12-07). Unwritten, a prefix of
    // the link's own frames it, and a count with no field counts nothing.
    let counts = match framer_node.attribute("length-counts") {
        None => None,
        Some(value) => Some(LengthCounts::from_attr(value).ok_or_else(|| {
            located(
                &framer_node,
                label.diagnostic_label,
                ValidationError::InvalidAttribute {
                    element: "<sce:framer>".into(),
                    attr: "length-counts".into(),
                    value: value.to_string(),
                    allowed: LengthCounts::ALL_NAMES
                        .iter()
                        .map(|s| (*s).into())
                        .collect(),
                },
            )
        })?),
    };
    let framer_length = match (framer_node.attribute("length-field"), counts) {
        (Some(field), counts) => Some(FramerLength {
            field: field.trim().to_string(),
            counts: counts.unwrap_or_default(),
        }),
        (None, None) => None,
        (None, Some(counts)) => {
            return Err(located(
                &framer_node,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:framer>".into(),
                    attr: "length-counts".into(),
                    value: counts.to_string(),
                    rule: "counts the length a length-field states, and the framer names none"
                        .into(),
                },
            ))
        }
    };

    // `<sce:backpressure>` body text — required per RFC §synth-5-C body.
    // Earlier revisions tolerated absence with a parser-side
    // default-to-`drop`; a missing element is now a hard error
    // (`link/backpressure-undeclared`) so authors must declare the
    // policy intentionally rather than inheriting an implicit default.
    // Its `event`, the event the policy `signal-event` posts, is read once
    // the rows and the table's events are (`link_backpressure_event`).
    let backpressure_node = find_sce_child(root, "backpressure").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::LinkBackpressureUndeclared {
                name: doc_name.to_string(),
            },
        )
    })?;
    let backpressure_text = backpressure_node.text().unwrap_or("").trim().to_string();
    let backpressure = BackpressurePolicy::from_attr(&backpressure_text).ok_or_else(|| {
        located(
            &backpressure_node,
            label.diagnostic_label,
            ValidationError::InvalidAttribute {
                element: "<sce:backpressure>".into(),
                attr: "body text".into(),
                value: backpressure_text,
                allowed: BackpressurePolicy::ALL_NAMES
                    .iter()
                    .map(|s| (*s).into())
                    .collect(),
            },
        )
    })?;

    // `<sce:events>` carries `<sce:inbound>` / `<sce:outbound>` rows.
    // Both are optional; an empty events block is legal (the
    // listener-link sibling pairing covers inbound-only rows).
    let mut inbound: Vec<LinkInboundEvent> = Vec::new();
    let mut outbound: Vec<LinkOutboundEvent> = Vec::new();
    if let Some(events_node) = find_sce_child(root, "events") {
        // ⚠ Rows other than these two were ignored as "forward-compatible"
        // until 2026-09-24 — a misspelled `<sce:inbnd>` declared nothing and
        // said so nowhere. The read ledger refuses what this does not take.
        let event_rows: &'static [&'static str] = &["inbound", "outbound"];
        for child in sce_children_among(&events_node, event_rows) {
            match child.tag_name().name() {
                "inbound" => inbound.push(parse_link_inbound(&child, label)?),
                "outbound" => {
                    let event = require_attr(&child, "event", "<sce:outbound>", doc_name)?;
                    let encode = require_attr(&child, "encode", "<sce:outbound>", doc_name)?;
                    outbound.push(LinkOutboundEvent { event, encode });
                }
                other => {
                    unreachable!("sce_children_among yields only {event_rows:?}, not {other}")
                }
            }
        }
    }

    // RFC §synth-5-C body + §synth-5-E item B7 schema-only: `<sce:rx-pool ref="..."/>`
    // / `<sce:tx-pool ref="..."/>` bind the link to a `sce:kind="buffer-pool"`
    // sibling document. The parser accepts the elements + validates
    // ref-attribute presence; cross-resolution validator (link/pool-slot-
    // smaller-than-framer-max) defers to a later atomic that wires the
    // pool ↔ framer through `compile_forge_with_imports`. Absence is
    // legal — pool binding is optional.
    let rx_pool = match find_sce_child(root, "rx-pool") {
        Some(node) => Some(require_attr(&node, "ref", "<sce:rx-pool>", doc_name)?),
        None => None,
    };
    // `headroom="H"` on the same element: the bytes a lent slot keeps in
    // front of its frame for the link's prefix (docs/adr/0111, D4).
    let (tx_pool, headroom) = match find_sce_child(root, "tx-pool") {
        Some(node) => (
            Some(require_attr(&node, "ref", "<sce:tx-pool>", doc_name)?),
            parse_tx_headroom(&node, label)?,
        ),
        None => (None, 0),
    };
    // RFC §synth-5-E sample-callback stage-pool: link-side `<sce:stage-pool ref="X"/>`
    // names the buffer-pool kind whose slots back `Sample::take()`'s
    // owned-copy destination. Schema locality on the link kind (not
    // on deploy.yaml) puts the source of truth alongside rx_pool/
    // tx_pool — the link is the unit that owns the RX-side buffer
    // pipeline. Absence is legal (borrow-only callbacks never call
    // `take()`); the SCXML on-sample validator
    // (`validate_on_sample_link_references`) raises
    // `pool/sample-take-without-stage-pool` when a state declares
    // `<sce:on-sample link="X">` but link X's `stage_pool` is None.
    let stage_pool = match find_sce_child(root, "stage-pool") {
        Some(node) => Some(require_attr(&node, "ref", "<sce:stage-pool>", doc_name)?),
        None => None,
    };

    // RFC §synth-5-K — per-link opt-out for
    // the §synth-5-M / ARCHITECTURE §9.3 stage-copy-rate gate. Item C13
    // recognizes the element's presence as the opt-out signal; body
    // text / `justification` attribute parsing defers until a
    // consumer exists per `[[feedback-no-versioning]]`. Under
    // `pool_defaults.stage_copy_policy: forbid` the opt-out itself
    // is rejected; the deploy-aware validator carries that contract.
    let accept_stage_copy_rate = find_sce_child(root, "accept-stage-copy-rate").is_some();

    let tx = parse_link_transmit(root, label, headroom)?;
    let mut instances = parse_link_instances(root, label)?;
    judge_link_refused(root, label, &instances, &inbound)?;
    instances.backpressure_event = link_backpressure_event(
        &backpressure_node,
        label,
        backpressure,
        &instances,
        &inbound,
    )?;

    Ok(LinkModel {
        name: doc_name.to_string(),
        class,
        framer,
        framer_length,
        backpressure,
        inbound,
        outbound,
        rx_pool,
        tx_pool,
        stage_pool,
        accept_stage_copy_rate,
        tx,
        instances,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

/// One `<sce:inbound>` row (docs/adr/0111, D1): the event it injects, the
/// `when` that chooses it, the codec `decode` names, which reads the bytes after
/// the framer's, the list field `each` names, each entry of which is an event of
/// its own, and the `<sce:input>` children, each the value of a flag input of
/// that codec, read from the framer's decoded frame. An input of a row that
/// names no codec is refused, since the framer's value is decoded from the bytes
/// alone; an input bound twice is refused. What `decode`, `each` and each input
/// name is judged where the link's codecs are read.
fn parse_link_inbound(
    row: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<LinkInboundEvent, Located<ForgeError>> {
    let doc_name = label.identifier;
    let event = require_attr(row, "event", "<sce:inbound>", doc_name)?;
    let decode = row.attribute("decode").map(str::to_string);
    let mut inputs: Vec<LinkRowInput> = Vec::new();
    for node in sce_children_among(row, &["input"]) {
        let name = require_attr(&node, "name", "<sce:input>", doc_name)?;
        let expr = require_attr(&node, "expr", "<sce:input>", doc_name)?;
        if decode.is_none() {
            return Err(located(
                &node,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:inbound event=\"{event}\">"),
                    attr: "decode".into(),
                    value: String::new(),
                    rule: format!(
                        "a row that binds the input '{name}' names the codec it is an input of: \
                         a row that names none carries the framer's value, whose decode takes \
                         the bytes alone (docs/adr/0111, D1)"
                    ),
                },
            ));
        }
        if inputs.iter().any(|given| given.name == name) {
            return Err(located(
                &node,
                label.diagnostic_label,
                ValidationError::DuplicateId {
                    kind: ForgeKind::Link,
                    what: format!("<sce:input> of <sce:inbound event=\"{event}\">"),
                    id: name,
                },
            ));
        }
        let expr_spelling = AttributeSpelling::of(&node, None, "expr");
        inputs.push(LinkRowInput {
            name,
            expr,
            expr_spelling,
        });
    }
    Ok(LinkInboundEvent {
        when: row.attribute("when").map(str::to_string),
        when_spelling: AttributeSpelling::of(row, None, "when"),
        each: row.attribute("each").map(str::to_string),
        decode,
        inputs,
        event,
    })
}

/// What a link declares of the table a machine keeps of its instances
/// (docs/adr/0111, D1): `<sce:instances capacity>`, the table's bound, a
/// positive `u32`, `<sce:opened event>`, the event the host's own open of
/// an instance posts, `<sce:closed event>`, the event its close posts,
/// whoever closes it and whether it batches or not, `<sce:refused event>`,
/// the event each frame or value an instance refuses is posted as (D2), and
/// `<sce:listeners>`, the names of the endpoints the host accepts instances
/// on ([`parse_link_listeners`]).
/// Whether a machine that imports the link has the bound it needs is judged
/// where the machine reads its imports.
fn parse_link_instances(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<LinkInstances, Located<ForgeError>> {
    let doc_name = label.identifier;
    let capacity = match find_sce_child(root, "instances") {
        Some(node) => {
            let written = require_attr(&node, "capacity", "<sce:instances>", doc_name)?;
            let capacity = written
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|capacity| *capacity > 0)
                .ok_or_else(|| {
                    located(
                        &node,
                        label.diagnostic_label,
                        ValidationError::AttributeRuleViolated {
                            element: "<sce:instances>".into(),
                            attr: "capacity".into(),
                            value: written.clone(),
                            rule: "an integer from 1 to 4294967295: how many instances a \
                                   machine holds open at once"
                                .into(),
                        },
                    )
                })?;
            Some(capacity)
        }
        None => None,
    };
    let opened = match find_sce_child(root, "opened") {
        Some(node) => Some(require_attr(&node, "event", "<sce:opened>", doc_name)?),
        None => None,
    };
    let closed = match find_sce_child(root, "closed") {
        Some(node) => Some(require_attr(&node, "event", "<sce:closed>", doc_name)?),
        None => None,
    };
    let refused = match find_sce_child(root, "refused") {
        Some(node) => Some(require_attr(&node, "event", "<sce:refused>", doc_name)?),
        None => None,
    };
    let listeners = parse_link_listeners(root, label, opened.as_deref())?;
    Ok(LinkInstances {
        capacity,
        opened,
        closed,
        refused,
        backpressure_event: None,
        listeners,
    })
}

/// The names a link gives the endpoints its host accepts instances on
/// (docs/adr/0111, D1, as amended 2026-12-08): each `<sce:listener name>` of
/// `<sce:listeners>`, in document order. None for a link that declares no
/// `<sce:listeners>`.
///
/// The names are the variants of the enum the event `<sce:opened>` names
/// carries as `listener`, so they are held to it
/// ([`crate::forge::link_rows::judge_listeners`]): one at least, each an ASCII
/// letter followed by letters, digits and underscores, given once and spelled
/// by generated code as no other is, and no more than the enum has values. A
/// link that names its listeners names that event too: no other event of an
/// instance carries the one it came in on. Judged where the link is read, so
/// a link checked alone and one read through a machine that imports it are
/// refused alike.
fn parse_link_listeners(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
    opened: Option<&str>,
) -> Result<Vec<String>, Located<ForgeError>> {
    use crate::forge::link_rows::{judge_listeners, ListenersRefused, LISTENERS_MAX};
    let Some(list) = find_sce_child(root, "listeners") else {
        return Ok(Vec::new());
    };
    let nodes: Vec<roxmltree::Node> = sce_children(&list, "listener").collect();
    let mut names: Vec<String> = Vec::with_capacity(nodes.len());
    for node in &nodes {
        names.push(require_attr(
            node,
            "name",
            "<sce:listener>",
            label.identifier,
        )?);
    }
    let of_the_list = |attr: String, rule: String| {
        located(
            &list,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: "<sce:listeners>".into(),
                attr,
                value: String::new(),
                rule,
            },
        )
    };
    let count = || {
        of_the_list(
            format!("<sce:listener> count {}", names.len()),
            format!(
                "from 1 to {LISTENERS_MAX} <sce:listener>: the listener an instance came in on \
                 is a value of a uint8, one for each name"
            ),
        )
    };
    let named_twice = |at: usize, what: String| {
        located(
            &nodes[at],
            label.diagnostic_label,
            ValidationError::DuplicateId {
                kind: ForgeKind::Link,
                what,
                id: names[at].clone(),
            },
        )
    };
    match judge_listeners(&names) {
        Ok(()) => {}
        Err(ListenersRefused::Empty | ListenersRefused::TooMany) => return Err(count()),
        Err(ListenersRefused::NotAName { at }) => {
            return Err(located(
                &nodes[at],
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:listener>".into(),
                    attr: "name".into(),
                    value: names[at].clone(),
                    rule: "an ASCII letter, then letters, digits and '_': a statechart writes \
                           the name as a variant of the link's listeners and a deployment as \
                           the key of its endpoint"
                        .into(),
                },
            ))
        }
        Err(ListenersRefused::Twice { at }) => {
            return Err(named_twice(at, "name of a <sce:listener>".to_string()))
        }
        Err(ListenersRefused::Alike { first, at }) => {
            return Err(named_twice(
                at,
                format!(
                    "name of a <sce:listener>, which generated code spells as it spells '{}'",
                    names[first]
                ),
            ))
        }
    }
    if opened.is_none() {
        return Err(of_the_list(
            "<sce:opened>".to_string(),
            "a link that names the event its host's open of an instance posts \
             (<sce:opened event>): that event alone carries the listener an instance came in \
             on"
            .to_string(),
        ));
    }
    Ok(names)
}

/// Hold the event `<sce:refused event>` names to the link that declares it
/// (docs/adr/0111, D2). A link with no `<sce:inbound>` row decodes no frame,
/// so nothing of it is refused; and the event is one no row raises and neither
/// `<sce:opened>` nor `<sce:closed>` names, since an event carries one record.
/// Judged where the link is read, so a link checked alone and one read through
/// a machine that imports it are refused alike.
fn judge_link_refused(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
    instances: &LinkInstances,
    inbound: &[LinkInboundEvent],
) -> Result<(), Located<ForgeError>> {
    let Some(event) = instances.refused.as_deref() else {
        return Ok(());
    };
    let Some(node) = find_sce_child(root, "refused") else {
        return Ok(());
    };
    if inbound.is_empty() {
        return Err(located(
            &node,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: "<sce:refused>".into(),
                attr: "event".into(),
                value: event.to_string(),
                rule: "the event of a link that declares an <sce:inbound> row: a link with \
                       none decodes no frame to refuse"
                    .into(),
            },
        ));
    }
    let named_by = if inbound.iter().any(|row| row.event == event) {
        Some("an <sce:inbound> row raises")
    } else if instances.opened.as_deref() == Some(event) {
        Some("<sce:opened> names")
    } else if instances.closed.as_deref() == Some(event) {
        Some("<sce:closed> names")
    } else {
        None
    };
    match named_by {
        Some(other) => Err(located(
            &node,
            label.diagnostic_label,
            ValidationError::DuplicateId {
                kind: ForgeKind::Link,
                what: format!(
                    "event of <sce:refused>, which {other} too: an event carries one record"
                ),
                id: event.to_string(),
            },
        )),
        None => Ok(()),
    }
}

/// The event `<sce:backpressure event>` names, held to the link that declares
/// it (docs/adr/0111, D2, as amended 2026-12-08): the event that tells a
/// machine how many events of an instance its inbox had no room for, under the
/// policy `signal-event`. No other policy posts an event, so the attribute is
/// written with that policy alone. A link with no `<sce:inbound>` row raises no
/// event an inbox could have no room for, so its policy governs nothing and it
/// names no event; a link with a row names one. And the event is one no row
/// raises and none of `<sce:opened>`, `<sce:closed>` and `<sce:refused>`
/// names, since an event carries one record. Judged where the link is read, so
/// a link checked alone and one read through a machine that imports it are
/// refused alike.
fn link_backpressure_event(
    node: &roxmltree::Node,
    label: DocumentLabel<'_>,
    policy: BackpressurePolicy,
    instances: &LinkInstances,
    inbound: &[LinkInboundEvent],
) -> Result<Option<String>, Located<ForgeError>> {
    let signals = policy == BackpressurePolicy::SignalEvent;
    let broken = |event: &str, rule: &str| {
        located(
            node,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: "<sce:backpressure>".into(),
                attr: "event".into(),
                value: event.to_string(),
                rule: rule.into(),
            },
        )
    };
    let event = match node.attribute("event") {
        None if signals && !inbound.is_empty() => {
            return require_attr(node, "event", "<sce:backpressure>", label.identifier).map(Some)
        }
        None => return Ok(None),
        Some(event) if !signals => {
            return Err(broken(
                event,
                "written with the policy `signal-event` alone: no other policy posts an event",
            ))
        }
        Some(event) if inbound.is_empty() => {
            return Err(broken(
                event,
                "the event of a link that declares an <sce:inbound> row: a link with none \
                 raises no event an inbox could have no room for",
            ))
        }
        Some(event) => event,
    };
    let named_by = if inbound.iter().any(|row| row.event == event) {
        Some("an <sce:inbound> row raises")
    } else if instances.opened.as_deref() == Some(event) {
        Some("<sce:opened> names")
    } else if instances.closed.as_deref() == Some(event) {
        Some("<sce:closed> names")
    } else if instances.refused.as_deref() == Some(event) {
        Some("<sce:refused> names")
    } else {
        None
    };
    match named_by {
        Some(other) => Err(located(
            node,
            label.diagnostic_label,
            ValidationError::DuplicateId {
                kind: ForgeKind::Link,
                what: format!(
                    "event of <sce:backpressure>, which {other} too: an event carries one record"
                ),
                id: event.to_string(),
            },
        )),
        None => Ok(Some(event.to_string())),
    }
}

/// `headroom="H"` of `<sce:tx-pool>`, 0 where it is not written.
fn parse_tx_headroom(
    node: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<u32, Located<ForgeError>> {
    match node.attribute("headroom") {
        Some(written) => written.trim().parse::<u32>().map_err(|_| {
            located(
                node,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:tx-pool>".into(),
                    attr: "headroom".into(),
                    value: written.to_string(),
                    rule: "a count of bytes from 0 to 4294967295".into(),
                },
            )
        }),
        None => Ok(0),
    }
}

/// A link's batching transmit side (docs/adr/0111, D3 and D4): `<sce:stages
/// count>`, the headroom of `<sce:tx-pool>` (read with its `ref`), and the
/// events its instances post, `<sce:tx-room>` and `<sce:tx-idle>`. An
/// instance's `<sce:closed>` is its table's (`parse_link_instances`), whether it
/// batches or not. What they need of the rest of the document (a transmit
/// pool, an outbound row) is judged where the link is generated, against its
/// imports.
fn parse_link_transmit(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
    headroom: u32,
) -> Result<LinkTransmit, Located<ForgeError>> {
    let doc_name = label.identifier;
    let stages = match find_sce_child(root, "stages") {
        Some(node) => {
            let written = require_attr(&node, "count", "<sce:stages>", doc_name)?;
            let count = written
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|count| *count > 0)
                .ok_or_else(|| {
                    located(
                        &node,
                        label.diagnostic_label,
                        ValidationError::AttributeRuleViolated {
                            element: "<sce:stages>".into(),
                            attr: "count".into(),
                            value: written.clone(),
                            rule: "an integer from 1 to 255: a stage is a uint8 below the count"
                                .into(),
                        },
                    )
                })?;
            Some(count)
        }
        None => None,
    };
    let event_of = |local: &str, element: &str| -> Result<Option<String>, Located<ForgeError>> {
        match find_sce_child(root, local) {
            Some(node) => Ok(Some(require_attr(&node, "event", element, doc_name)?)),
            None => Ok(None),
        }
    };
    Ok(LinkTransmit {
        stages,
        headroom,
        tx_room: event_of("tx-room", "<sce:tx-room>")?,
        tx_idle: event_of("tx-idle", "<sce:tx-idle>")?,
    })
}

// ── BufferPool kind parser (RFC §synth-5-E, item B7) ────────────────────
//
// SRAM-placed, DMA-aligned slot table. The parser covers the minimum
// shape of 6 fields (`slot-count`, `slot-size`, `section`,
// `alignment`, `dma-channel?`, `cache-policy`). The 7-state lifecycle
// FSM is declared canonically in `buffer_pool_fsm.rs` (consumed by
// the Rust + C11 templates); cache maintenance pinning rides the
// §synth-5-I `<sce:call>` intrinsic registry
// (`pool/cache-maintenance-misplaced`). Burst absorption analysis is
// absent because its inputs are: it reads the §synth-5-K deploy.yaml
// fields, and those fields have no parser surface yet.
//
// Schema validation here is intentionally narrow: parser rejects only
// the load-bearing absences (missing element, malformed body text,
// zero-valued count/size/alignment). Cross-resolution checks
// (`mem/pool-section-conflict`, `mem/dma-channel-collision`) live on
// `compile_forge_with_deploy` (second-consumer pattern).
fn parse_buffer_pool(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<BufferPoolModel, Located<ForgeError>> {
    let doc_name = label.identifier;

    let slot_count = require_u32_body(root, label, "slot-count", doc_name)?;
    let slot_size = require_u32_body(root, label, "slot-size", doc_name)?;
    let alignment = require_u32_body(root, label, "alignment", doc_name)?;

    // Reject zero-valued count/size/alignment at parse time (load-bearing
    // for any subsequent layout / FSM logic).
    for (name, value) in [
        ("slot-count", slot_count),
        ("slot-size", slot_size),
        ("alignment", alignment),
    ] {
        if value == 0 {
            let node = find_sce_child(root, name).expect("required-element resolution above");
            return Err(located(
                &node,
                label.diagnostic_label,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:{name}>"),
                    attr: "body text".into(),
                    value: "0".into(),
                    rule: "positive integer".into(),
                },
            ));
        }
    }

    // `<sce:alignment>` reaches the emit as `_Alignas(n)` on the C11
    // slot type and `#[repr(align(n))]` on the Rust one, and both
    // languages admit only powers of two. Until this check existed the
    // value was carried through untouched: `<sce:alignment>3</...>`
    // produced a header whose *consumer* failed with "requested
    // alignment '3' is not a positive power of 2", and a linker
    // fragment whose `ALIGN(3)` rounds to a boundary that is not one.
    // The build that produced them reported success.
    if !alignment.is_power_of_two() {
        let node = find_sce_child(root, "alignment").expect("required-element resolution above");
        // `next_power_of_two` on an already-higher value and a shift
        // for the lower one; `alignment` is non-zero by the check
        // above, so both are defined.
        let next_power = alignment.next_power_of_two();
        return Err(located(
            &node,
            label.diagnostic_label,
            ValidationError::BufferPoolAlignmentNotPowerOfTwo {
                name: doc_name.to_string(),
                alignment,
                previous_power: next_power / 2,
                next_power,
            },
        ));
    }

    // A slot's alignment is a property of every slot, not of the table
    // that holds them. `slot-size` is the stride between slots, so a
    // stride that is not a multiple of the alignment puts slot 0 on the
    // boundary and every later slot off it — which is what both
    // backends shipped: with `slot-size 100, alignment 32`, slot 1
    // landed at +100. Two things then break at once. The peripheral is
    // handed an address it may not accept, and the per-slot cache
    // maintenance (`sce_dcache_*_by_addr(slot, SLOT_SIZE)`, §synth-5-E)
    // operates by cache line, so maintaining slot i touches
    // the line slot i±1 shares with it — the intra-pool form of exactly
    // the cross-contamination the inter-pool ALIGN sentinel exists to
    // prevent (§synth-5-E).
    //
    // Rejected rather than padded: padding would silently spend up to
    // `alignment - 1` bytes of SRAM per slot that the author's memory
    // budget never accounted for, and `mem/pool-too-large` would then
    // be checked against a size the author never wrote. The author
    // gets to choose which way to round.
    let stride_remainder = slot_size % alignment;
    if stride_remainder != 0 {
        let node = find_sce_child(root, "slot-size").expect("required-element resolution above");
        return Err(located(
            &node,
            label.diagnostic_label,
            ValidationError::BufferPoolSlotSizeNotAlignmentMultiple {
                name: doc_name.to_string(),
                slot_size,
                alignment,
                remainder: stride_remainder,
                previous_multiple: slot_size - stride_remainder,
                next_multiple: slot_size - stride_remainder + alignment,
            },
        ));
    }

    let section_node = find_sce_child(root, "section").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::BufferPool,
                element: "sce:section".into(),
            },
        )
    })?;
    let section = section_node.text().unwrap_or("").trim().to_string();
    if section.is_empty() {
        return Err(located(
            &section_node,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: "<sce:section>".into(),
                attr: "body text".into(),
                value: "".into(),
                rule: "non-empty SRAM region name".into(),
            },
        ));
    }

    // `<sce:dma-channel>` is optional — pure CPU-managed pools omit it.
    let dma_channel = find_sce_child(root, "dma-channel").and_then(|node| {
        let text = node.text().unwrap_or("").trim().to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    });

    let cache_node = find_sce_child(root, "cache-policy").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::BufferPool,
                element: "sce:cache-policy".into(),
            },
        )
    })?;
    let cache_text = cache_node.text().unwrap_or("").trim().to_string();
    let cache_policy = CachePolicy::from_attr(&cache_text).ok_or_else(|| {
        located(
            &cache_node,
            label.diagnostic_label,
            ValidationError::InvalidAttribute {
                element: "<sce:cache-policy>".into(),
                attr: "body text".into(),
                value: cache_text,
                allowed: CachePolicy::ALL_NAMES.iter().map(|s| (*s).into()).collect(),
            },
        )
    })?;

    // RFC §synth-5-M item C9 — parse the optional `<sce:variant>` discriminator.
    // Absent / "default" body text → `BufferPoolVariant::Default` (the
    // pre-C9 regular RX/TX/stage pool semantics). Body text "reassembly"
    // → `BufferPoolVariant::Reassembly(ReassemblyConfig { ... })` with
    // its three required sibling elements parsed inline. Unknown body
    // text → typed `InvalidAttribute` (closed-enum gate).
    let variant = parse_buffer_pool_variant(root, label, doc_name)?;

    // `<sce:sharing>` is optional (docs/adr/0111 D4): a pool that only the
    // holder of the drive moves says nothing, and one that a driver context
    // moves too says `shared`. Any other body text is refused against the
    // closed set, as `<sce:cache-policy>` is.
    let sharing = match find_sce_child(root, "sharing") {
        None => PoolSharing::Owner,
        Some(node) => {
            let text = node.text().unwrap_or("").trim().to_string();
            PoolSharing::from_attr(&text).ok_or_else(|| {
                located(
                    &node,
                    label.diagnostic_label,
                    ValidationError::InvalidAttribute {
                        element: "<sce:sharing>".into(),
                        attr: "body text".into(),
                        value: text,
                        allowed: PoolSharing::ALL_NAMES.iter().map(|s| (*s).into()).collect(),
                    },
                )
            })?
        }
    };

    Ok(BufferPoolModel {
        name: doc_name.to_string(),
        slot_count,
        slot_size,
        section,
        alignment,
        dma_channel,
        cache_policy,
        sharing,
        variant,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

/// Parse the `<sce:variant>` discriminator on a `<scxml sce:kind="buffer-pool">`
/// document per RFC §synth-5-M (item C9).
///
/// **Closed enum body-text set**: `default` (or absent) → `Default` arm;
/// `reassembly` → `Reassembly(ReassemblyConfig { ... })` arm with the
/// three required reassembly-only siblings parsed inline. Any other
/// body-text value parse-rejects via `InvalidAttribute` (closed-enum
/// gate; the open-set repair would require new spec primitives so a
/// `FixCarriesCandidates` shape is appropriate downstream — but the
/// parser keeps the surface narrow: no new MCU-class codes).
///
/// **Cross-arm exclusivity**: the three reassembly-only siblings
/// (`<sce:max-fragments-per-message>`, `<sce:reassembly-timeout-ms>`,
/// `<sce:per-peer-quota>`) are **forbidden** when variant is `Default`
/// (absent or "default" body text) — their presence in that context
/// raises `InvalidAttribute` naming the misapplied element. This is the
/// type-system mirror at parse time of the sum-type's "only-on-arm"
/// invariant.
///
/// **Missing reassembly-only siblings** under variant=`reassembly`:
/// `<sce:max-fragments-per-message>` absence fires
/// `MemReassemblyPoolVariantMissingMaxFragments`;
/// `<sce:reassembly-timeout-ms>` absence fires
/// `MemReassemblyPoolVariantMissingTimeout`. Both are the two spec-
/// named codes at RFC §synth-5-M. `<sce:per-peer-quota>`
/// absence reuses the generic `MissingElement` per the [[feedback-no-versioning]]
/// rule — §synth-5-M names only the first two codes.
///
/// **Zero-value rejection**: any of the three siblings with `value == 0`
/// raises generic `InvalidAttribute` (mirrors `slot-count`/`slot-size`/
/// `alignment` zero-rejection 6234-6252 above).
fn parse_buffer_pool_variant(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
    doc_name: &str,
) -> Result<crate::forge::model::BufferPoolVariant, Located<ForgeError>> {
    use crate::forge::model::{BufferPoolVariant, ReassemblyConfig};

    let variant_node = find_sce_child(root, "variant");
    let variant_text = variant_node
        .as_ref()
        .map(|n| n.text().unwrap_or("").trim().to_string())
        .unwrap_or_default();

    // Closed enum decision: absent → Default; explicit "default" → Default;
    // "reassembly" → Reassembly; anything else → typed rejection.
    let is_reassembly = match variant_text.as_str() {
        "" | "default" => false,
        "reassembly" => true,
        _ => {
            // Element exists with unknown body text → typed reject.
            let node = variant_node.as_ref().expect(
                "variant_text non-empty implies variant_node was Some — \
                 enforced by the `unwrap_or_default` chain above",
            );
            return Err(located(
                node,
                label.diagnostic_label,
                ValidationError::InvalidAttribute {
                    element: "<sce:variant>".into(),
                    attr: "body text".into(),
                    value: variant_text,
                    allowed: vec!["default".into(), "reassembly".into()],
                },
            ));
        }
    };

    // Reassembly-only siblings; presence and value rules differ by arm.
    let max_fragments_node = find_sce_child(root, "max-fragments-per-message");
    let timeout_node = find_sce_child(root, "reassembly-timeout-ms");
    let per_peer_quota_node = find_sce_child(root, "per-peer-quota");

    if !is_reassembly {
        // variant=Default — reassembly-only siblings forbidden. §synth-5-M
        // names <sce:variant>reassembly as the gate for the
        // three extra fields; their presence outside that arm is an
        // author-misapplied configuration.
        for (name, node) in [
            ("max-fragments-per-message", &max_fragments_node),
            ("reassembly-timeout-ms", &timeout_node),
            ("per-peer-quota", &per_peer_quota_node),
        ] {
            if let Some(n) = node.as_ref() {
                return Err(located(
                    n,
                    label.diagnostic_label,
                    ValidationError::AttributeRuleViolated {
                        element: format!("<sce:{name}>"),
                        attr: "context".into(),
                        value: "buffer-pool without <sce:variant>reassembly</sce:variant>".into(),
                        rule: "only allowed when <sce:variant>reassembly</sce:variant> is declared"
                            .into(),
                    },
                ));
            }
        }
        return Ok(BufferPoolVariant::Default);
    }

    // variant=Reassembly — all three siblings required + positive.
    let max_fragments_per_message = if max_fragments_node.is_some() {
        let v = require_u32_body(root, label, "max-fragments-per-message", doc_name)?;
        reject_zero_field(root, label, "max-fragments-per-message", v)?;
        v
    } else {
        return Err(located(
            root,
            label.diagnostic_label,
            ValidationError::MemReassemblyPoolVariantMissingMaxFragments {
                pool_name: doc_name.to_string(),
            },
        ));
    };

    let reassembly_timeout_ms = if timeout_node.is_some() {
        let v = require_u32_body(root, label, "reassembly-timeout-ms", doc_name)?;
        reject_zero_field(root, label, "reassembly-timeout-ms", v)?;
        v
    } else {
        return Err(located(
            root,
            label.diagnostic_label,
            ValidationError::MemReassemblyPoolVariantMissingTimeout {
                pool_name: doc_name.to_string(),
            },
        ));
    };

    let per_peer_quota = if per_peer_quota_node.is_some() {
        let v = require_u32_body(root, label, "per-peer-quota", doc_name)?;
        reject_zero_field(root, label, "per-peer-quota", v)?;
        v
    } else {
        // Per RFC stub §3 commentary: the third reassembly-only
        // element reuses the generic MissingElement code; §synth-5-M
        // only names the first two reassembly-specific codes.
        return Err(located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::BufferPool,
                element: "sce:per-peer-quota".into(),
            },
        ));
    };

    Ok(BufferPoolVariant::Reassembly(ReassemblyConfig {
        max_fragments_per_message,
        reassembly_timeout_ms,
        per_peer_quota,
    }))
}

/// Reject `value == 0` on a reassembly-variant sibling; mirrors the
/// inline zero-rejection in `parse_buffer_pool` for slot-count /
/// slot-size / alignment. Refactor surface: extracted here only
/// because the item C9 reassembly siblings reuse the pattern; the
/// existing inline form in `parse_buffer_pool` stays unchanged to
/// avoid touching the original buffer-pool golden test surface.
fn reject_zero_field(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
    name: &str,
    value: u32,
) -> Result<(), Located<ForgeError>> {
    if value == 0 {
        let node = find_sce_child(root, name).expect("caller verified the element exists");
        return Err(located(
            &node,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: format!("<sce:{name}>"),
                attr: "body text".into(),
                value: "0".into(),
                rule: "positive integer".into(),
            },
        ));
    }
    Ok(())
}

/// Parse `<scxml sce:kind="worker">` per RFC §synth-5-D.
///
/// **Schema (item C2).**
/// - `<sce:link-rx ref="...">` (required) — driving link kind name.
///   Cross-resolution validator (`worker/link-rx-ref-unknown`) lives
///   in [`crate::validate_worker_cross_refs`] (item C2).
/// - `<sce:inbox ref="..."/>` (required) — alias of the worker's
///   `<sce:import kind="queue">`. Resolution and the single-consumer
///   check live in [`crate::validate_worker_cross_refs`]; the removed
///   inline `depth` / `ordering` fire `worker/inbox-inline-removed`.
/// - `<sce:outbox ref="...">` (optional) — recipient inbox path.
///   Cross-resolution validators
///   (`worker/outbox-ref-unknown` +
///   `worker/outbox-target-wrong-kind` +
///   `worker/outbox-target-suffix-invalid`) live in
///   [`crate::validate_worker_outbox_references`] (item C2
///   follow-up). The parser accepts any non-empty value; semantic
///   resolution rides the orchestrator's cross-doc registry.
/// - `<sce:body>` (optional) — SCXML actions; usually empty per
///   §synth-5-D ("link-rx drives event injection automatically").
///
/// **Parse-time author guard (item C2, §synth-5-D layers 1 + 2).**
/// `worker/shared-mutable-state` fires when:
///   1. A sibling `<sce:import kind="worker">` declares the document
///      imports another worker (workers cannot import other workers'
///      kinds — encapsulation boundary).
///   2. The `<sce:body>` contains an SCXML descendant whose
///      `location` / `target` / `expr` attribute carries a dotted
///      ref whose prefix names a foreign owner (not in the allowlist
///      `[<self-name>, _event, _data, _name, _iolocation, <outbox-
///      target>]`). Pure non-identifier prefixes (numeric literals,
///      keywords) are skipped — only valid SCXML namespace prefixes
///      reach the foreign check.
///
/// Layer 3 (`<sce:extern>` non-inbox symbol use in body) defers to
/// a tracked follow-up atomic gated on C4 intrinsic-registry
/// composition surface.
///
/// MachineSchedulerConfig deploy-aware validation
/// (`worker/scheduler-unsupported` +
/// `deploy/scheduler-incompatible-with-worker-count`) lives in the item C2
/// scheduler-capacity validator.
fn parse_worker(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<WorkerModel, Located<ForgeError>> {
    let doc_name = label.identifier;

    // ── Layer 1 guard: `<sce:import kind="worker">` siblings forbidden ──
    //
    // Workers communicate with other workers only through their own
    // inbox (consume) and the recipient's inbox via `<sce:outbox
    // ref="...">` (produce). Importing another worker as an alias
    // would expose the imported worker's data model under a named
    // namespace (`<alias>.field`), which is exactly the non-inbox
    // access path §synth-5-D forbids. Detected at parse-time
    // before the full `<sce:import>` parser runs (which would
    // otherwise succeed and produce a stage-valid AST).
    for child in root.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() == Some(SCE_NAMESPACE)
            && child.tag_name().name() == "import"
            && child.attribute("kind") == Some("worker")
        {
            let imported_alias = child.attribute("as").unwrap_or("").to_string();
            let imported_src = child.attribute("src").unwrap_or("").to_string();
            return Err(located(
                &child,
                label.diagnostic_label,
                ValidationError::WorkerSharedMutableState {
                    worker_name: doc_name.to_string(),
                    reason: WorkerSharedStateReason::WorkerImportForbidden {
                        imported_alias,
                        imported_src,
                    },
                },
            ));
        }
    }

    // ── Required: <sce:link-rx ref="..."/> ──
    let link_rx_node = find_sce_child(root, "link-rx").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Worker,
                element: "sce:link-rx".into(),
            },
        )
    })?;
    let link_rx = require_attr(
        &link_rx_node,
        "ref",
        "<sce:link-rx>",
        label.diagnostic_label,
    )?;
    if link_rx.is_empty() {
        return Err(located(
            &link_rx_node,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: "<sce:link-rx>".into(),
                attr: "ref".into(),
                value: link_rx,
                rule: "non-empty link kind name".into(),
            },
        ));
    }

    // ── Required: <sce:inbox ref="<queue alias>"/> ──
    //
    // The inbox is a queue the worker imports (RFC §synth-5-P, Migration). The
    // inline `depth` and `ordering` it used to carry are removed: a document
    // that still writes either is refused with `worker/inbox-inline-removed`,
    // whose message names the queue document that holds exactly what the old
    // ring held. That refusal comes first, so a document that carries the old
    // attributes alone is told what to write instead of that `ref` is missing.
    let inbox_node = find_sce_child(root, "inbox").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::Worker,
                element: "sce:inbox".into(),
            },
        )
    })?;
    let removed: Vec<String> = ["depth", "ordering"]
        .iter()
        .filter_map(|name| {
            inbox_node
                .attribute(*name)
                .map(|value| format!("{name}=\"{value}\""))
        })
        .collect();
    if !removed.is_empty() {
        // The ring held `depth - 1` elements (one slot was the full/empty
        // sentinel), one producer, one consumer, wait-free.
        let capacity = match inbox_node
            .attribute("depth")
            .and_then(|depth| depth.parse::<u32>().ok())
        {
            Some(depth) if depth > 1 => (depth - 1).to_string(),
            _ => "depth - 1".to_string(),
        };
        return Err(located(
            &inbox_node,
            label.diagnostic_label,
            ValidationError::WorkerInboxInlineRemoved {
                worker_name: doc_name.to_string(),
                removed: removed.join(" "),
                replacement: format!(
                    "`<sce:bounded capacity=\"{capacity}\"/>`, producers `one`, consumers `one` and progress `wait-free`"
                ),
            },
        ));
    }
    let queue_ref = require_attr(&inbox_node, "ref", "<sce:inbox>", label.diagnostic_label)?;
    if queue_ref.is_empty() {
        return Err(located(
            &inbox_node,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: "<sce:inbox>".into(),
                attr: "ref".into(),
                value: queue_ref,
                rule: "non-empty queue import alias".into(),
            },
        ));
    }

    // ── Optional: <sce:outbox ref="..."/> ──
    let outbox = find_sce_child(root, "outbox").and_then(|node| {
        node.attribute("ref")
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
    });

    // Outbox target prefix for layer-2 allowlist. §synth-5-D example
    // `session_fsm.inbox` → prefix `session_fsm` (the recipient's name).
    // Sending to a recipient is the *one* legitimate cross-namespace
    // access; layer 2 must not reject the outbox-target's own ref.
    let outbox_target_prefix: Option<String> = outbox
        .as_ref()
        .map(|s| s.split('.').next().unwrap_or(s).to_string());

    // ── Layer 2 guard: <sce:body> SCXML data-refs to foreign namespaces ──
    if let Some(body) = find_sce_child(root, "body") {
        // The body is the worker's own machine, judged element by element
        // below rather than read as forge children.
        read_ledger::delegated(&body);
        let mut allowlist: Vec<String> = vec![
            doc_name.to_string(),
            "_event".to_string(),
            "_data".to_string(),
            "_name".to_string(),
            "_iolocation".to_string(),
        ];
        if let Some(t) = outbox_target_prefix.as_ref() {
            allowlist.push(t.clone());
        }
        for descendant in body.descendants().filter(|n| n.is_element()) {
            for attr_name in ["location", "target", "expr"] {
                if let Some(v) = descendant.attribute(attr_name) {
                    if let Some(prefix) = extract_namespace_prefix(v) {
                        if !allowlist.iter().any(|a| a == &prefix) {
                            return Err(located(
                                &descendant,
                                label.diagnostic_label,
                                ValidationError::WorkerSharedMutableState {
                                    worker_name: doc_name.to_string(),
                                    reason: WorkerSharedStateReason::BodyForeignNamespace {
                                        element: descendant.tag_name().name().to_string(),
                                        attr: attr_name.to_string(),
                                        value: v.to_string(),
                                        foreign_prefix: prefix,
                                    },
                                },
                            ));
                        }
                    }
                }
            }
        }
    }

    Ok(WorkerModel {
        name: doc_name.to_string(),
        link_rx,
        inbox: InboxConfig { queue_ref },
        outbox,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

/// Extract a leading namespace identifier from an SCXML attribute
/// value if the value begins with `<NCName>.<rest>`. Returns `None`
/// when the value has no `.`, when the prefix is non-NCName (starts
/// with a digit, contains punctuation other than `_`), or when the
/// `.` is part of a numeric literal (`3.14`). Used by `parse_worker`'s
/// layer-2 shared-state guard to detect foreign-namespace data-refs
/// without flagging legitimate numeric expressions.
fn extract_namespace_prefix(value: &str) -> Option<String> {
    let dot_pos = value.find('.')?;
    let prefix = &value[..dot_pos];
    let mut chars = prefix.chars();
    let first = chars.next()?;
    if !(first.is_alphabetic() || first == '_') {
        return None;
    }
    if !chars.all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    Some(prefix.to_string())
}

fn require_u32_body(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
    element: &str,
    doc_name: &str,
) -> Result<u32, Located<ForgeError>> {
    let node = find_sce_child(root, element).ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::BufferPool,
                element: format!("sce:{element}"),
            },
        )
    })?;
    let _ = doc_name; // documented context for future error elaboration
    let text = node.text().unwrap_or("").trim().to_string();
    text.parse::<u32>().map_err(|_| {
        located(
            &node,
            label.diagnostic_label,
            ValidationError::AttributeRuleViolated {
                element: format!("<sce:{element}>"),
                attr: "body text".into(),
                value: text,
                rule: "u32 integer".into(),
            },
        )
    })
}

// ── Bounded-collection kind parsing (RFC §synth-5-L) ────────────────

/// Parse a `<scxml sce:kind="bounded-collection">` document body per
/// SCE Protocol-Synthesis RFC §synth-5-L.
///
/// Item C6 parse-time scope: schema + parse + 2 parse-time structure validators
/// (`collection/ordering-sorted-requires-index-by` from §synth-5-L +
/// `collection/overflow-policy-oldest-wins-requires-ordering-insertion`
/// from §synth-5-L). The other four diagnostics listed in
/// the spec body (`collection/capacity-unresolved` deploy-time;
/// `collection/element-type-not-a-kind` + `collection/index-by-field-
/// missing` + `collection/multi-writer-without-atomics` cross-doc)
/// live with their cross-resolution / deploy-time producers in the
/// orchestrator passes.
fn parse_bounded_collection(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<BoundedCollectionModel, Located<ForgeError>> {
    use crate::forge::model::{
        BoundedCollectionModel, CollectionOrdering, ConcurrencyMode, OverflowPolicy,
    };

    let doc_name = label.identifier;

    // ── Required: <sce:element-type>NAME</sce:element-type> ──
    //
    // §synth-5-L verbatim element form. The parser stores the body text
    // as opaque String; cross-doc resolution against
    // `SceCrossDocRegistry` (verifying the name resolves AND is a
    // codec/procedure kind per §synth-5-L) is enforced by
    // the orchestrator cross-doc pass behind
    // `collection/element-type-not-a-kind`.
    let element_type =
        read_element_type(root, label.diagnostic_label, ForgeKind::BoundedCollection)?;

    // ── Required: <sce:capacity .../> (one of source="deploy" key=... OR const=...) ──
    let capacity_node = find_sce_child(root, "capacity").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::BoundedCollection,
                element: "sce:capacity".into(),
            },
        )
    })?;
    let capacity = read_capacity_source(
        &capacity_node,
        label.diagnostic_label,
        "<sce:capacity>",
        "const",
    )?;

    // ── Optional: <sce:index-by field="..."/> ──
    let index_by = find_sce_child(root, "index-by")
        .map(|n| {
            require_attr(&n, "field", "<sce:index-by>", label.diagnostic_label).and_then(|v| {
                let v = v.trim().to_string();
                if v.is_empty() {
                    Err(located(
                        &n,
                        label.diagnostic_label,
                        ValidationError::AttributeRuleViolated {
                            element: "<sce:index-by>".into(),
                            attr: "field".into(),
                            value: String::new(),
                            rule: "non-empty field name from element-type struct".into(),
                        },
                    ))
                } else {
                    Ok(v)
                }
            })
        })
        .transpose()?;

    // ── Optional: <sce:on-overflow>policy</sce:on-overflow> (default DiagnosticEvent) ──
    let on_overflow = match find_sce_child(root, "on-overflow") {
        None => OverflowPolicy::DiagnosticEvent,
        Some(n) => match n.text().unwrap_or("").trim() {
            "diagnostic-event" => OverflowPolicy::DiagnosticEvent,
            "reject" => OverflowPolicy::Reject,
            "oldest-wins" => OverflowPolicy::OldestWins,
            other => {
                return Err(located(
                    &n,
                    label.diagnostic_label,
                    ValidationError::InvalidAttribute {
                        element: "<sce:on-overflow>".into(),
                        attr: "<body>".into(),
                        value: other.to_string(),
                        allowed: vec![
                            "diagnostic-event".into(),
                            "reject".into(),
                            "oldest-wins".into(),
                        ],
                    },
                ));
            }
        },
    };

    // ── Optional: <sce:ordering>mode</sce:ordering> (default Insertion) ──
    let ordering = match find_sce_child(root, "ordering") {
        None => CollectionOrdering::Insertion,
        Some(n) => {
            let raw = n.text().unwrap_or("").trim();
            // §synth-5-L: `sorted-by(index-by)` is the
            // canonical literal text; accept either the parenthesised
            // form or the bare `sorted-by` keyword for ergonomics.
            match raw {
                "insertion" => CollectionOrdering::Insertion,
                "sorted-by(index-by)" | "sorted-by" => CollectionOrdering::SortedByIndex,
                other => {
                    return Err(located(
                        &n,
                        label.diagnostic_label,
                        ValidationError::InvalidAttribute {
                            element: "<sce:ordering>".into(),
                            attr: "<body>".into(),
                            value: other.to_string(),
                            allowed: vec!["insertion".into(), "sorted-by(index-by)".into()],
                        },
                    ));
                }
            }
        }
    };

    // ── Optional: <sce:concurrency>mode</sce:concurrency> (default SingleWriter) ──
    let concurrency = match find_sce_child(root, "concurrency") {
        None => ConcurrencyMode::SingleWriter,
        Some(n) => match n.text().unwrap_or("").trim() {
            "single-writer" => ConcurrencyMode::SingleWriter,
            "multi-writer" => ConcurrencyMode::MultiWriter,
            other => {
                return Err(located(
                    &n,
                    label.diagnostic_label,
                    ValidationError::InvalidAttribute {
                        element: "<sce:concurrency>".into(),
                        attr: "<body>".into(),
                        value: other.to_string(),
                        allowed: vec!["single-writer".into(), "multi-writer".into()],
                    },
                ));
            }
        },
    };

    // ── Parse-time structure validator #1: sorted-by requires index-by ──
    // §synth-5-L — fires `collection/ordering-sorted-requires-index-by`.
    if matches!(ordering, CollectionOrdering::SortedByIndex) && index_by.is_none() {
        return Err(located(
            root,
            label.diagnostic_label,
            ValidationError::CollectionOrderingSortedRequiresIndexBy {
                collection_name: doc_name.to_string(),
            },
        ));
    }

    // ── Parse-time structure validator #2: oldest-wins requires insertion ──
    // §synth-5-L — fires
    // `collection/overflow-policy-oldest-wins-requires-ordering-insertion`.
    if matches!(on_overflow, OverflowPolicy::OldestWins)
        && !matches!(ordering, CollectionOrdering::Insertion)
    {
        return Err(located(
            root,
            label.diagnostic_label,
            ValidationError::CollectionOverflowPolicyOldestWinsRequiresOrderingInsertion {
                collection_name: doc_name.to_string(),
            },
        ));
    }

    Ok(BoundedCollectionModel {
        name: doc_name.to_string(),
        element_type,
        capacity,
        index_by,
        on_overflow,
        ordering,
        concurrency,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

/// The required `<sce:element-type>NAME</sce:element-type>` of a kind that
/// holds elements: a bounded collection (RFC §synth-5-L) and a queue (RFC
/// §synth-5-P). The body is kept as an opaque name; whether it resolves, and
/// to a kind that can be an element, is the cross-document pass's question.
fn read_element_type(
    root: &roxmltree::Node,
    doc_name: &str,
    kind: ForgeKind,
) -> Result<String, Located<ForgeError>> {
    let node = find_sce_child(root, "element-type").ok_or_else(|| {
        located(
            root,
            doc_name,
            ValidationError::MissingElement {
                kind,
                element: "sce:element-type".into(),
            },
        )
    })?;
    let element_type = node.text().unwrap_or("").trim().to_string();
    if element_type.is_empty() {
        return Err(located(
            &node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: "<sce:element-type>".into(),
                attr: "<body>".into(),
                value: String::new(),
                rule: "non-empty kind name (codec or procedure)".into(),
            },
        ));
    }
    Ok(element_type)
}

/// A required child whose body is one of a closed set of words — the
/// `<sce:producers>`, `<sce:consumers>` and `<sce:progress>` of a queue. It
/// has no default, so a document that omits it is refused as missing, not
/// read as the first word.
fn read_required_word<'a>(
    root: &roxmltree::Node,
    doc_name: &str,
    kind: ForgeKind,
    local: &str,
    allowed: &[&'a str],
) -> Result<&'a str, Located<ForgeError>> {
    let node = find_sce_child(root, local).ok_or_else(|| {
        located(
            root,
            doc_name,
            ValidationError::MissingElement {
                kind,
                element: format!("sce:{local}"),
            },
        )
    })?;
    let body = node.text().unwrap_or("").trim();
    allowed
        .iter()
        .copied()
        .find(|word| *word == body)
        .ok_or_else(|| {
            located(
                &node,
                doc_name,
                ValidationError::InvalidAttribute {
                    element: format!("<sce:{local}>"),
                    attr: "<body>".into(),
                    value: body.to_string(),
                    allowed: allowed.iter().map(|w| (*w).to_string()).collect(),
                },
            )
        })
}

/// A required `<sce:producers>` or `<sce:consumers>`: `one` or `many`, no
/// default. The same two words for a queue (RFC §synth-5-P) and a broadcast
/// log (ADR 0062), so the closed set is stated once.
fn read_cardinality(
    root: &roxmltree::Node,
    doc_name: &str,
    kind: ForgeKind,
    local: &str,
) -> Result<QueueCardinality, Located<ForgeError>> {
    Ok(
        match read_required_word(root, doc_name, kind, local, &["one", "many"])? {
            "one" => QueueCardinality::One,
            _ => QueueCardinality::Many,
        },
    )
}

/// The required `<sce:progress>`: `wait-free`, `lock-free` or `blocking`, no
/// default. Shared by the queue (RFC §synth-5-P) and the broadcast log (ADR
/// 0062), which state progress in the same lattice.
fn read_progress(
    root: &roxmltree::Node,
    doc_name: &str,
    kind: ForgeKind,
) -> Result<QueueProgress, Located<ForgeError>> {
    Ok(
        match read_required_word(
            root,
            doc_name,
            kind,
            "progress",
            &["wait-free", "lock-free", "blocking"],
        )? {
            "wait-free" => QueueProgress::WaitFree,
            "lock-free" => QueueProgress::LockFree,
            _ => QueueProgress::Blocking,
        },
    )
}

/// Parse `<scxml sce:kind="broadcast-log">…</scxml>` into a
/// [`BroadcastLogModel`] — SCE Protocol-Synthesis RFC §synth-5-S, ADR 0062.
///
/// **Required, no default:** `<sce:element-type>`, `<sce:producers>`,
/// `<sce:progress>` and `<sce:retention>` (`entries="N"`, or `source="deploy"
/// key="…"`). **Refused here, once the document is read:** `producers` `many`
/// (`broadcast-log/producers-many-unsupported`, ADR 0062 §8) and a declared
/// progress the selection table does not give
/// (`broadcast-log/progress-unreachable`). What needs another document, the
/// deploy file or the target (the element's kind, a deploy key, the stamp
/// width) is judged where those are in hand.
fn parse_broadcast_log(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<BroadcastLogModel, Located<ForgeError>> {
    let doc_name = label.identifier;
    let diag = label.diagnostic_label;

    let element_type = read_element_type(root, diag, ForgeKind::BroadcastLog)?;
    let producers = read_cardinality(root, diag, ForgeKind::BroadcastLog, "producers")?;
    let progress = read_progress(root, diag, ForgeKind::BroadcastLog)?;
    // Both were read just above, so the root is only the fallback of a
    // refusal that has to be placed somewhere.
    let producers_node = find_sce_child(root, "producers").unwrap_or(*root);
    let progress_node = find_sce_child(root, "progress").unwrap_or(*root);
    let retention_node = find_sce_child(root, "retention").ok_or_else(|| {
        located(
            root,
            diag,
            ValidationError::MissingElement {
                kind: ForgeKind::BroadcastLog,
                element: "sce:retention".into(),
            },
        )
    })?;
    let retention = read_capacity_source(&retention_node, diag, "<sce:retention>", "entries")?;

    let model = BroadcastLogModel {
        name: doc_name.to_string(),
        element_type,
        producers,
        progress,
        retention,
        source_location: forge_source_location_of(root, diag),
        element_type_line: find_sce_child(root, "element-type").map(|node| row_of(&node)),
        progress_line: Some(row_of(&progress_node)),
        retention_line: Some(row_of(&retention_node)),
    };

    // ── Judged on the document alone: the selection table ──
    let Some(selection) = model.selection() else {
        return Err(located(
            &producers_node,
            diag,
            ValidationError::BroadcastLogProducersManyUnsupported {
                log_name: doc_name.to_string(),
            },
        ));
    };
    if model.progress > selection.reachable() {
        let progress_word = |p: QueueProgress| match p {
            QueueProgress::WaitFree => "wait-free",
            QueueProgress::LockFree => "lock-free",
            QueueProgress::Blocking => "blocking",
        };
        return Err(located(
            &progress_node,
            diag,
            ValidationError::BroadcastLogProgressUnreachable {
                log_name: doc_name.to_string(),
                declared: progress_word(model.progress).into(),
                reachable: progress_word(selection.reachable()).into(),
            },
        ));
    }
    Ok(model)
}

/// Parse `<scxml sce:kind="queue">…</scxml>` into a [`QueueModel`] — RFC
/// §synth-5-P.
///
/// **Required:** `<sce:element-type>`, `<sce:producers>`, `<sce:consumers>`,
/// `<sce:progress>` (no defaults: each selects the algorithm), and exactly
/// one of `<sce:bounded>`, `<sce:segmented>`, `<sce:intrusive>`.
/// **Optional:** `<sce:participants>`, which the selected algorithm may
/// require. **Refused here, once the document is read:** the removed
/// `<sce:intrusive link-field>` (`queue/intrusive-link-field-removed`), a
/// declared progress the selected algorithm cannot give
/// (`queue/progress-unreachable`), and an algorithm that sizes its ring from
/// the participants with none written (`queue/participants-unresolved`). What
/// needs another document or the deploy file (the element's kind, a deploy
/// key) is judged where those are in hand.
fn parse_queue(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<QueueModel, Located<ForgeError>> {
    let doc_name = label.identifier;
    let diag = label.diagnostic_label;

    let element_type = read_element_type(root, diag, ForgeKind::Queue)?;
    let producers = read_cardinality(root, diag, ForgeKind::Queue, "producers")?;
    let consumers = read_cardinality(root, diag, ForgeKind::Queue, "consumers")?;
    let progress = read_progress(root, diag, ForgeKind::Queue)?;

    // ── Storage: exactly one of three ──
    let bounded = find_sce_child(root, "bounded");
    let segmented = find_sce_child(root, "segmented");
    let intrusive = find_sce_child(root, "intrusive");
    let mut written: Vec<(u32, &str)> = [
        (bounded, "<sce:bounded>"),
        (segmented, "<sce:segmented>"),
        (intrusive, "<sce:intrusive>"),
    ]
    .iter()
    .filter_map(|(node, name)| node.map(|n| (n.range().start as u32, *name)))
    .collect();
    written.sort_unstable();
    if written.len() != 1 {
        return Err(located(
            root,
            diag,
            ValidationError::QueueStorageNotExactlyOne {
                queue_name: doc_name.to_string(),
                written: written
                    .iter()
                    .map(|(_, name)| (*name).to_string())
                    .collect(),
            },
        ));
    }
    let storage = if let Some(node) = bounded {
        QueueStorage::Bounded {
            capacity: read_capacity_source(&node, diag, "<sce:bounded>", "capacity")?,
        }
    } else if let Some(node) = segmented {
        let raw = node.attribute("segment").ok_or_else(|| {
            located(
                &node,
                diag,
                ValidationError::MissingAttribute {
                    element: "<sce:segmented>".into(),
                    attr: "segment".into(),
                },
            )
        })?;
        let segment: u32 = raw.trim().parse().ok().filter(|n| *n > 0).ok_or_else(|| {
            located(
                &node,
                diag,
                ValidationError::AttributeRuleViolated {
                    element: "<sce:segmented>".into(),
                    attr: "segment".into(),
                    value: raw.to_string(),
                    rule: "positive u32 (slots per segment)".into(),
                },
            )
        })?;
        let allocator_progress = match node.attribute("allocator-progress").map(str::trim) {
            None => {
                return Err(located(
                    &node,
                    diag,
                    ValidationError::QueueAllocatorProgressMissing {
                        queue_name: doc_name.to_string(),
                    },
                ))
            }
            Some("wait-free") => QueueProgress::WaitFree,
            Some("lock-free") => QueueProgress::LockFree,
            Some("blocking") => QueueProgress::Blocking,
            Some(other) => {
                return Err(located(
                    &node,
                    diag,
                    ValidationError::InvalidAttribute {
                        element: "<sce:segmented>".into(),
                        attr: "allocator-progress".into(),
                        value: other.to_string(),
                        allowed: vec!["wait-free".into(), "lock-free".into(), "blocking".into()],
                    },
                ))
            }
        };
        QueueStorage::Segmented {
            segment,
            allocator_progress,
        }
    } else {
        // `<sce:intrusive/>` takes no attribute. The queue links nodes its
        // runtime defines and each node holds an element as its value (ADR
        // 0088), so the element carries no link. A document that still names
        // one with `link-field` is refused with the removal as its fix.
        let node = intrusive.expect("one storage element was written, and it is not the others");
        if let Some(link_field) = node.attribute("link-field") {
            return Err(located(
                &node,
                diag,
                ValidationError::QueueIntrusiveLinkFieldRemoved {
                    queue_name: doc_name.to_string(),
                    link_field: link_field.trim().to_string(),
                    element_type: element_type.clone(),
                },
            ));
        }
        QueueStorage::Intrusive
    };

    let participants = find_sce_child(root, "participants")
        .map(|node| read_capacity_source(&node, diag, "<sce:participants>", "const"))
        .transpose()?;

    // ── ADR 0157 D2: the full policy, the fullness, the close, the sharing ──
    // Each is optional, and each word is refused against its closed set and
    // named, as `<sce:progress>`'s is.
    let on_full_node = find_sce_child(root, "on-full");
    let (on_full, fullness) = match on_full_node {
        None => (QueueOnFull::Refuse, None),
        Some(node) => {
            let text = node.text().unwrap_or("").trim();
            let on_full = match QueueOnFull::from_word(text) {
                Some(on_full) => on_full,
                None => {
                    return Err(located(
                        &node,
                        diag,
                        ValidationError::InvalidAttribute {
                            element: "<sce:on-full>".into(),
                            attr: "body text".into(),
                            value: text.to_string(),
                            allowed: vec![
                                "refuse".into(),
                                "drop-newest".into(),
                                "evict-oldest".into(),
                            ],
                        },
                    ))
                }
            };
            let fullness = match node.attribute("fullness").map(str::trim) {
                None => None,
                Some("exact") => Some(QueueFullness::Exact),
                Some("at-rest") => Some(QueueFullness::AtRest),
                Some(other) => {
                    return Err(located(
                        &node,
                        diag,
                        ValidationError::InvalidAttribute {
                            element: "<sce:on-full>".into(),
                            attr: "fullness".into(),
                            value: other.to_string(),
                            allowed: vec!["exact".into(), "at-rest".into()],
                        },
                    ))
                }
            };
            (on_full, fullness)
        }
    };
    let closable_node = find_sce_child(root, "closable");
    let sharing_node = find_sce_child(root, "sharing");
    let sharing = match sharing_node {
        None => QueueSharing::Shared,
        Some(node) => match node.text().unwrap_or("").trim() {
            "shared" => QueueSharing::Shared,
            "owner" => QueueSharing::Owner,
            other => {
                return Err(located(
                    &node,
                    diag,
                    ValidationError::InvalidAttribute {
                        element: "<sce:sharing>".into(),
                        attr: "body text".into(),
                        value: other.to_string(),
                        allowed: vec!["shared".into(), "owner".into()],
                    },
                ))
            }
        },
    };

    // Exactly one of the three was written (checked above), so this is the
    // storage element's own row.
    let storage_line = bounded
        .or(segmented)
        .or(intrusive)
        .map(|node| row_of(&node));
    let model = QueueModel {
        name: doc_name.to_string(),
        element_type,
        producers,
        consumers,
        progress,
        storage,
        participants,
        on_full,
        fullness,
        closable: closable_node.is_some(),
        sharing,
        source_location: forge_source_location_of(root, diag),
        storage_line,
        element_type_line: find_sce_child(root, "element-type").map(|node| row_of(&node)),
        progress_line: find_sce_child(root, "progress").map(|node| row_of(&node)),
        on_full_line: on_full_node.map(|node| row_of(&node)),
        closable_line: closable_node.map(|node| row_of(&node)),
        sharing_line: sharing_node.map(|node| row_of(&node)),
    };

    // ── Judged on the document alone: the selection table ──
    let selection = match model.selection() {
        Ok(selection) => selection,
        Err(no_row) => {
            // Placed on the element that asks for what no row serves.
            let at = match no_row {
                QueueNoRow::FullPolicyNotForStorage => on_full_node,
                QueueNoRow::CloseNotForStorage => closable_node,
                QueueNoRow::OwnerQueueInTwoContexts => sharing_node,
            };
            return Err(located(
                at.as_ref().unwrap_or(root),
                diag,
                queue_no_row_refusal(&model, no_row),
            ));
        }
    };
    let storage_word = queue_storage_word(&model.storage);
    let cardinality_word = |c: QueueCardinality| match c {
        QueueCardinality::One => "one",
        QueueCardinality::Many => "many",
    };
    let progress_word = |p: QueueProgress| match p {
        QueueProgress::WaitFree => "wait-free",
        QueueProgress::LockFree => "lock-free",
        QueueProgress::Blocking => "blocking",
    };
    if model.progress > selection.reachable() {
        // The other repair: a row whose algorithm gives the declaration. For
        // the locked ring it is not another storage or cardinality but owner
        // sharing, or a queue the published rows serve (ADR 0157 D2).
        let otherwise = if selection.algorithm == QueueAlgorithm::LockedRing {
            let declared = progress_word(model.progress);
            if model.on_full.is_refuse() && !model.closable {
                format!(
                    "declare <sce:sharing>owner</sce:sharing> where one context runs every producer and consumer, or drop fullness=\"exact\": the SCQ row that gives {declared} refuses at rest, and the locked ring is the row that keeps an exact fullness for them"
                )
            } else {
                format!(
                    "declare <sce:sharing>owner</sce:sharing> where one context runs every producer and consumer, or refuse with no close: the locked ring is the row that drops, evicts or closes until a row that gives {declared} is checked (ADR 0157 D3)"
                )
            }
        } else {
            format!(
                "change the cardinality or the storage mode to one whose algorithm gives {}",
                progress_word(model.progress)
            )
        };
        return Err(located(
            root,
            diag,
            ValidationError::QueueProgressUnreachable {
                queue_name: doc_name.to_string(),
                declared: progress_word(model.progress).into(),
                reachable: progress_word(selection.reachable()).into(),
                algorithm: selection.algorithm.name().into(),
                storage: storage_word.into(),
                producers: cardinality_word(model.producers).into(),
                consumers: cardinality_word(model.consumers).into(),
                otherwise,
            },
        ));
    }
    if selection.algorithm.needs_ring_sized_by_participants() && model.participants.is_none() {
        return Err(located(
            root,
            diag,
            ValidationError::QueueParticipantsUnresolved {
                queue_name: doc_name.to_string(),
                algorithm: selection.algorithm.name().into(),
                storage: storage_word.into(),
                producers: cardinality_word(model.producers).into(),
                consumers: cardinality_word(model.consumers).into(),
            },
        ));
    }
    Ok(model)
}

/// A queue's storage mode as a document spells it.
pub(crate) fn queue_storage_word(storage: &QueueStorage) -> &'static str {
    match storage {
        QueueStorage::Bounded { .. } => "bounded",
        QueueStorage::Segmented { .. } => "segmented",
        QueueStorage::Intrusive => "intrusive",
    }
}

/// The refusal of a queue the selection table has no row for (ADR 0157 D2),
/// with what the document wrote and why no row of its storage mode serves
/// it. One place, so the parser and the generator, which may meet a model
/// built without the parser, say the same thing.
pub(crate) fn queue_no_row_refusal(model: &QueueModel, no_row: QueueNoRow) -> ValidationError {
    let storage = queue_storage_word(&model.storage);
    match no_row {
        QueueNoRow::FullPolicyNotForStorage => {
            let (written, reason) = match (&model.storage, model.on_full) {
                (QueueStorage::Intrusive, QueueOnFull::Refuse) => (
                    format!(
                        "fullness=\"{}\"",
                        model.fullness.map_or("at-rest", QueueFullness::word)
                    ),
                    "the caller owns every node, so a push never meets a full queue (ADR 0088)",
                ),
                (QueueStorage::Intrusive, policy) => (
                    format!("<sce:on-full>{}</sce:on-full>", policy.word()),
                    "the caller owns every node, so a push never meets a full queue (ADR 0088)",
                ),
                (_, QueueOnFull::EvictOldest) => (
                    "<sce:on-full>evict-oldest</sce:on-full>".to_string(),
                    "the oldest element sits in a segment its consumers retire, and claiming it from the producer side is a second algorithm (ADR 0157 D6)",
                ),
                (_, QueueOnFull::DropNewest) => (
                    "<sce:on-full>drop-newest</sce:on-full>".to_string(),
                    "no segmented row counts a dropped element in the step that refuses it until its candidate is promoted (ADR 0157 D3)",
                ),
                (_, QueueOnFull::Refuse) => (
                    "fullness=\"exact\"".to_string(),
                    "LSCQ, the segmented row for several producers or consumers, refuses while other participants hold slots, and no segmented row keeps an exact fullness for them",
                ),
            };
            ValidationError::QueueFullPolicyNotForStorage {
                queue_name: model.name.clone(),
                written,
                storage: storage.to_string(),
                reason: reason.to_string(),
            }
        }
        QueueNoRow::CloseNotForStorage => ValidationError::QueueCloseNotForStorage {
            queue_name: model.name.clone(),
            storage: storage.to_string(),
            reason: match model.storage {
                QueueStorage::Intrusive => "the Vyukov push is an exchange that cannot fail, so it cannot meet a close in the word it writes (ADR 0157 D6)",
                _ => "no segmented row holds a close until its candidate is promoted (ADR 0157 D3)",
            }
            .to_string(),
        },
        QueueNoRow::OwnerQueueInTwoContexts => ValidationError::QueueOwnerQueueInTwoContexts {
            queue_name: model.name.clone(),
            contexts: if model.producers == QueueCardinality::Many {
                "<sce:producers>many</sce:producers>".to_string()
            } else {
                "<sce:consumers>many</sce:consumers>".to_string()
            },
        },
    }
}

/// A [`CapacitySource`] from an element that writes it as one of two forms —
/// `source="deploy" key="…"`, or `<const_attr>="N"` — and refuses an element
/// that writes neither or both.
///
/// `<sce:capacity const="N">` of a bounded collection (RFC §synth-5-L),
/// `<sce:bounded capacity="N">` and `<sce:participants const="N">` of a
/// queue (RFC §synth-5-P) are the same choice spelled with the element and
/// the constant's attribute their documents give them, so the rules for it
/// live here once. `element` is the element as an author writes it, for the
/// refusal to quote.
fn read_capacity_source(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    const_attr: &str,
) -> Result<CapacitySource, Located<ForgeError>> {
    // One of two forms: `source="deploy" key="…"`, or the constant.
    let forms: [&[&str]; 2] = [&["source", "key"], &[const_attr]];
    if let Some(refusal) = exactly_one_form(node, doc_name, element.into(), &forms, |_| true) {
        return Err(refusal);
    }
    // Exactly one form is written, so the constant decides which. The deploy
    // form, incomplete or naming a source other than `deploy`, is refused for
    // what it lacks or holds rather than as a choice of form.
    match node.attribute(const_attr) {
        // `source="deploy" key="machines.X.limits.Y"` — §synth-5-L.
        None => {
            let key = match (node.attribute("source"), node.attribute("key")) {
                (None, _) => {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::MissingAttribute {
                            element: element.into(),
                            attr: "source".into(),
                        },
                    ));
                }
                (Some(source), _) if source != "deploy" => {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::InvalidAttribute {
                            element: element.into(),
                            attr: "source".into(),
                            value: source.to_string(),
                            allowed: vec!["deploy".into()],
                        },
                    ));
                }
                (Some(_), None) => {
                    return Err(located(
                        node,
                        doc_name,
                        ValidationError::MissingAttribute {
                            element: element.into(),
                            attr: "key".into(),
                        },
                    ));
                }
                (Some(_), Some(key)) => key,
            };
            let key = key.trim().to_string();
            if key.is_empty() {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: element.into(),
                        attr: "key".into(),
                        value: String::new(),
                        rule: "non-empty dotted key path (e.g. \"machines.X.limits.Y\")".into(),
                    },
                ));
            }
            Ok(CapacitySource::DeployKey { key })
        }
        // The constant — §synth-5-L.
        Some(c) => {
            let value: u32 = c.parse().map_err(|_| {
                located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: element.into(),
                        attr: const_attr.into(),
                        value: c.to_string(),
                        rule: "positive u32 (build-time slot count)".into(),
                    },
                )
            })?;
            if value == 0 {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: element.into(),
                        attr: const_attr.into(),
                        value: c.to_string(),
                        rule: "positive non-zero u32".into(),
                    },
                ));
            }
            Ok(CapacitySource::CompileConst { value })
        }
    }
}

// ── Event-schema kind parser ──────────────────────────────────

/// Parse `<scxml sce:kind="event-schema" sce:event-name="X">…</scxml>` into
/// an [`EventSchemaModel`].
///
/// **Required attributes / structure**
///   * `sce:event-name` attribute on the `<scxml>` root — names the SCXML
///     event the schema constrains (e.g. `"job.completed"`).
///   * A `<datamodel>` element containing one or more `<data>` children
///     with `sce:type="..."` + `sce:direction="in"`. Schemas with zero
///     fields surface as an empty-collection diagnostic — a typed
///     payload contract with no fields would not type any expression
///     and is almost certainly an authoring mistake.
///
/// **Built-in event rejection**
///   Events whose name lies in the W3C SCXML reserved namespace
///   (`error.*`, `done.invoke.*`, `done.state.*`) are rejected with
///   `validation/event-schema-on-builtin-event`. The platform raises
///   these events with implementation-defined payload shape; an
///   authored schema cannot meaningfully constrain them.
///
/// **Direction invariant**
///   Each `<data>` must declare `sce:direction="in"`. The payload is the
///   receiver's read-only view; an `out` field on a schema has no
///   meaning and would surface as confusing codegen in the EventSchema payload lowering.
///
/// **Duplicate field-id rejection**
///   Each field's `id` must be unique across the schema (the receive-
///   side typecheck would otherwise have to pick one declaration to
///   honor on `_event.data.<id>`, hiding the conflict from the author).
///
/// **Revisions**
///   `sce:revision` on the root is a positive integer, the first when
///   absent. A field a later revision added declares `sce:since` (in
///   `2..=revision`) and `sce:default` (a value of the field), and a
///   field of the first revision declares neither: [`read_field_revision`]
///   refuses each other combination. Whether an enum default names a
///   variant needs the enum document, and is asked where the imports are
///   read ([`crate::forge::schema_revision::check`]).
///
/// **Out of scope here (lives elsewhere)**
///   * Send-side payload validation against the schema (event_schema_check).
///   * Mesh cross-machine schema match (mesh/deploy validator).
///   * Per-backend payload struct lowering (generator).
///   * The inline `<sce:event-schema>` form, which is a second
///     authoring syntax for what the named form already expresses —
///     one surface stays one surface until the named form proves
///     insufficient, not until someone asks.
fn parse_event_schema(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<EventSchemaModel, Located<ForgeError>> {
    let event_name = sce_attr(root, "event-name").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingAttribute {
                element: "EventSchema <scxml>".into(),
                attr: "sce:event-name".into(),
            },
        )
    })?;

    if EventSchemaModel::is_builtin_event_name(&event_name) {
        return Err(located(
            root,
            label.diagnostic_label,
            ValidationError::EventSchemaOnBuiltinEvent {
                event_name: event_name.clone(),
            },
        ));
    }

    // EventSchema fields live inside a `<datamodel>` wrapper as
    // `<data>` elements — matches the Lookup / Validator / Transform
    // surface and lets the codec-targeted `<sce:field>` XSD shape stay
    // single-purpose. Each `<data>` parses through `parse_forge_field`
    // (the same helper every other kind uses), so SceType /
    // Direction / sce:quantity / sce:max-size validation is reused
    // verbatim.
    let datamodel = find_child(root, "datamodel").ok_or_else(|| {
        located(
            root,
            label.diagnostic_label,
            ValidationError::MissingElement {
                kind: ForgeKind::EventSchema,
                element: "datamodel".into(),
            },
        )
    })?;

    let revision = read_revision(
        root,
        "EventSchema <scxml>",
        "schema",
        label.diagnostic_label,
    )?;

    let fields = read_schema_fields(
        &datamodel,
        label.diagnostic_label,
        ForgeKind::EventSchema,
        "EventSchema",
        revision,
        FieldPlace::Schema,
    )?;

    // A schema with no field has to say why it has none. Silence is refused:
    // an empty `<datamodel>` reads the same as a field the author forgot,
    // and it is the difference between an event that carries nothing and
    // one nobody has decided about that a closed interface has to keep
    // apart. Two statements are admitted, both on the `<datamodel>` that
    // would have held the fields: the specification says the event carries
    // no data (`sce:payload="none"`), or it does not settle it — a question
    // it leaves open (`sce:unresolved`) or a payload the author chose without
    // it (`sce:assumed`), the two markers every other open matter uses. The
    // first blocks the strict check and the second does not, as everywhere
    // else, and both reach the manifest's `open`.
    let payload_none = match sce_attr(&datamodel, "payload").as_deref() {
        None => false,
        Some("none") => true,
        Some(other) => {
            return Err(located(
                &datamodel,
                label.diagnostic_label,
                ValidationError::InvalidAttribute {
                    element: "EventSchema <datamodel>".into(),
                    attr: "sce:payload".into(),
                    value: other.to_string(),
                    allowed: vec!["none".into()],
                },
            ));
        }
    };
    let datamodel_markers: Vec<crate::provenance::UnresolvedMarker> =
        crate::parser::collect_sce_unresolved(&datamodel, label.diagnostic_label)
            .into_iter()
            .map(|marker| crate::provenance::UnresolvedMarker {
                location: None,
                ..marker
            })
            .collect();
    // Either kind: what the marker says is that the specification did not
    // settle the payload, whichever way the author went on.
    let left_open = !datamodel_markers.is_empty();

    if payload_none {
        if let Some(field) = fields.first() {
            return Err(located(
                &datamodel,
                label.diagnostic_label,
                ValidationError::IncompatibleAttributes {
                    element: "EventSchema <datamodel>".into(),
                    detail: format!(
                        "sce:payload=\"none\" says the event carries no data, and the \
                         datamodel declares the field '{}' — drop one of them",
                        field.id
                    ),
                },
            ));
        }
        if left_open {
            return Err(located(
                &datamodel,
                label.diagnostic_label,
                ValidationError::IncompatibleAttributes {
                    element: "EventSchema <datamodel>".into(),
                    detail: "sce:payload=\"none\" says the specification settles that the event \
                             carries no data, and sce:unresolved or sce:assumed says it does \
                             not — keep the one that is true"
                        .into(),
                },
            ));
        }
    }
    if fields.is_empty() && !payload_none && !left_open {
        return Err(located(
            &datamodel,
            label.diagnostic_label,
            ValidationError::EmptyCollection {
                kind: ForgeKind::EventSchema,
                what: "<data> field with sce:direction=\"in\" (an event that carries no data \
                       says so with sce:payload=\"none\" on its <datamodel>; one whose \
                       payload the specification leaves open marks that <datamodel> \
                       sce:unresolved, or sce:assumed for a payload you chose without it)"
                    .into(),
            },
        ));
    }

    Ok(EventSchemaModel {
        name: label.identifier.to_string(),
        event_name,
        fields,
        payload_none,
        datamodel_markers,
        revision,
        source_location: forge_source_location_of(root, label.diagnostic_label),
    })
}

/// The fields of a record, each a `<data>` of `datamodel` read as an event
/// schema's field is ([`parse_schema_field`]): an event schema's, and a record
/// member's of an inductive document, whose fields are an event schema's
/// fields (docs/adr/0164, D1). Each field is `sce:direction="in"`, its `id`
/// once, its revision within `revision` ([`read_field_revision`]), and at most
/// one field the valid time. `kind` and `owner` name the document and the
/// record a refusal is about (`EventSchema`, `record member 'Node'`).
fn read_schema_fields(
    datamodel: &roxmltree::Node,
    doc_name: &str,
    kind: ForgeKind,
    owner: &str,
    revision: Option<u32>,
    place: FieldPlace,
) -> Result<Vec<SchemaField>, Located<ForgeError>> {
    let mut fields: Vec<SchemaField> = Vec::new();
    let mut seen_ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for data in data_children(datamodel) {
        let mut field = parse_schema_field(&data, doc_name, place)?;
        if field.direction != Direction::In {
            // Reproduce the offending direction value verbatim so the
            // diagnostic mirrors the authored token. `Direction::In`
            // is excluded by the predicate so the third arm is
            // structurally unreachable.
            let value = match field.direction {
                Direction::Out => "out".to_string(),
                Direction::Internal => "internal".to_string(),
                Direction::In => {
                    unreachable!("guarded by the `field.direction != Direction::In` check above")
                }
            };
            return Err(located(
                &data,
                doc_name,
                // A record's fields are the receive-side payload view; `out`
                // and `internal` mean nothing on it.
                ValidationError::InvalidAttribute {
                    element: format!("{owner} field '{}'", field.id),
                    attr: "sce:direction".into(),
                    value,
                    allowed: vec!["in".into()],
                },
            ));
        }
        if !seen_ids.insert(field.id.clone()) {
            return Err(located(
                &data,
                doc_name,
                ValidationError::DuplicateId {
                    kind,
                    what: "field".into(),
                    id: field.id.clone(),
                },
            ));
        }
        read_field_revision(&data, &mut field, revision, doc_name)?;
        read_sensitivity(&data, &mut field, doc_name)?;
        read_valid_time(&data, &mut field, doc_name)?;
        if field.valid_time {
            if let Some(first) = fields.iter().find(|f| f.valid_time) {
                return Err(located(
                    &data,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: format!("{owner} field '{}'", field.id),
                        attr: "sce:valid-time".into(),
                        value: "from".into(),
                        rule: format!(
                            "a schema marks one field its valid time (docs/adr/0114, D5), and \
                             the field '{}' is marked already",
                            first.id
                        ),
                    },
                ));
            }
        }
        fields.push(field);
    }
    Ok(fields)
}

/// `sce:sensitivity` on one field of an event schema (docs/adr/0109, D14):
/// `secret`, on a field of any type, never written to a durable log, or
/// `personal`, on a text or an optional text, written there as its keyed
/// digest. Any other value is refused, and so is `personal` on a field whose
/// value is no text, since a keyed digest of a number or a record would say
/// nothing a reader could correlate.
fn read_sensitivity(
    data: &roxmltree::Node,
    field: &mut SchemaField,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    use crate::forge::model::Sensitivity;
    use crate::forge::value_type::ValueType;

    let Some(text) = sce_attr(data, "sensitivity") else {
        return Ok(());
    };
    let element = format!("EventSchema field '{}'", field.id);
    let Some(mark) = Sensitivity::from_name(text.trim()) else {
        return Err(located(
            data,
            doc_name,
            ValidationError::InvalidAttribute {
                element,
                attr: "sce:sensitivity".into(),
                value: text.clone(),
                allowed: Sensitivity::ALL
                    .iter()
                    .map(|mark| mark.name().to_string())
                    .collect(),
            },
        ));
    };
    let holds_text = match &field.sce_type {
        ValueType::Text { .. } => true,
        ValueType::Optional { elem } => matches!(**elem, ValueType::Text { .. }),
        ValueType::Scalar(_)
        | ValueType::Bytes { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::Inductive { .. } => false,
    };
    if mark == Sensitivity::Personal && !holds_text {
        return Err(located(
            data,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element,
                attr: "sce:sensitivity".into(),
                value: text.clone(),
                rule: format!(
                    "`personal` marks a text or an optional text, written to a log as its keyed \
                     digest so that equal values still correlate, and this field is `{}`: mark \
                     it `secret`, which writes no value of it at all",
                    field.sce_type
                ),
            },
        ));
    }
    field.sensitivity = Some(mark);
    Ok(())
}

/// `sce:valid-time` on one field of an event schema (docs/adr/0114, D5): `from`,
/// the one value, on an `int64` field of the schema's first revision, which says
/// when a fact of the schema holds from in the world, in milliseconds since the
/// Unix epoch, before it for a negative number. Any other value is refused, and
/// so is the mark on a field of another type, or on one a later revision added,
/// since every revision's entry is ordered by the same field.
fn read_valid_time(
    data: &roxmltree::Node,
    field: &mut SchemaField,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    use crate::forge::value_type::ValueType;

    let Some(text) = sce_attr(data, "valid-time") else {
        return Ok(());
    };
    let element = format!("EventSchema field '{}'", field.id);
    if text.trim() != "from" {
        return Err(located(
            data,
            doc_name,
            ValidationError::InvalidAttribute {
                element,
                attr: "sce:valid-time".into(),
                value: text.clone(),
                allowed: vec!["from".into()],
            },
        ));
    }
    let refuse = |rule: String| {
        Err(located(
            data,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: element.clone(),
                attr: "sce:valid-time".into(),
                value: text.clone(),
                rule,
            },
        ))
    };
    if !matches!(field.sce_type, ValueType::Scalar(SceType::Int64)) {
        return refuse(format!(
            "the valid time is when a fact holds from, in milliseconds since the Unix epoch, \
             before it for a negative number: an `int64`, and this field is `{}`",
            field.sce_type
        ));
    }
    if let Some(since) = field.since {
        return refuse(format!(
            "the valid time orders the entries of every revision of the schema alike, so it is a \
             field of the first revision, and revision {since} added this one"
        ));
    }
    field.valid_time = true;
    Ok(())
}

/// `sce:revision` on the root of a kind that grows by revisions — an event
/// schema, an enum (docs/adr/0044): a positive integer, `None` when the
/// document declares none (its first revision). `element` names the root in a
/// refusal and `what` the kind (`schema`, `enum`).
fn read_revision(
    root: &roxmltree::Node,
    element: &str,
    what: &str,
    doc_name: &str,
) -> Result<Option<u32>, Located<ForgeError>> {
    let Some(text) = sce_attr(root, "revision") else {
        return Ok(None);
    };
    match text.trim().parse::<u32>() {
        Ok(n) if n >= 1 => Ok(Some(n)),
        _ => Err(located(
            root,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: element.into(),
                attr: "sce:revision".into(),
                value: text.clone(),
                rule: format!(
                    "a positive integer: the revision of the {what} this document is (a \
                     document that declares none is its first)"
                ),
            },
        )),
    }
}

/// `sce:since`, `sce:default` and `sce:optional-since` on one field of an
/// event schema whose root declares `revision`.
///
/// A field a later revision added says which revision added it, `2..=` the
/// schema's own, and what a delivery that lacks it takes; a field of the
/// first revision says neither, because every delivery carries it. An
/// optional field a later revision added may leave its default out, and a
/// delivery that lacks it then reads absent (docs/adr/0055, section 4). Each
/// other combination is refused here, and so is a default that is no value of
/// its field ([`crate::forge::schema_revision::wire_of`]), except an enum
/// default naming no variant, which needs the enum document
/// ([`crate::forge::schema_revision::check`]). An optional field widened from
/// `T` by a later revision says which ([`read_optional_since`]).
fn read_field_revision(
    data: &roxmltree::Node,
    field: &mut SchemaField,
    revision: Option<u32>,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    use crate::forge::schema_revision::{wire_of, Unfit};

    let element = format!("EventSchema field '{}'", field.id);
    let latest = revision.unwrap_or(1);
    let since = match sce_attr(data, "since") {
        None => None,
        Some(text) => match text.trim().parse::<u32>() {
            Ok(n) if (2..=latest).contains(&n) => Some(n),
            _ => {
                let rule = if latest < 2 {
                    "the revision that added the field, from 2 up to the schema's sce:revision \
                     — this schema declares no revision past the first, so none of its fields \
                     was added later"
                        .to_string()
                } else {
                    format!(
                        "the revision that added the field, an integer from 2 up to the \
                         schema's sce:revision ({latest}); a field of the first revision \
                         declares none"
                    )
                };
                return Err(located(
                    data,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element,
                        attr: "sce:since".into(),
                        value: text,
                        rule,
                    },
                ));
            }
        },
    };
    let default = sce_attr(data, "default");
    match (since, default.as_deref()) {
        (None, None) => {}
        // An optional field a later revision added may leave its default out:
        // a delivery written before the field existed said nothing of it, which
        // is what absent means, and it reads absent (docs/adr/0055, section 4).
        (Some(_), None) if matches!(field.sce_type, ValueType::Optional { .. }) => {}
        // A list a later revision added reads empty from an earlier delivery, the
        // one value meaning the sender said nothing (docs/adr/0086, section 10.2),
        // which a lower count would refuse: such a list states none (section
        // 15.8).
        (Some(_), None) if matches!(&field.sce_type, ValueType::List { max, .. } if max.min > 0) => {
            let text = sce_attr(data, "type").unwrap_or_default();
            return Err(type_rule_refusal(
                data,
                doc_name,
                &element,
                "sce:type",
                &text,
                &TypeRefusal::CountMisplaced {
                    place: field.sce_type.to_string(),
                    why: CountPlace::Added,
                },
            ));
        }
        (Some(_), None) if matches!(field.sce_type, ValueType::List { .. }) => {}
        // A record has no literal a delivery that lacks it could take: one a later
        // revision adds is an optional record, which reads absent. A union is
        // a record of the case its tag names, and is held to the same rule
        // (docs/adr/0092, section 1.1).
        (Some(added), None)
            if matches!(
                field.sce_type,
                ValueType::Record { .. } | ValueType::Union { .. }
            ) =>
        {
            return Err(located(
                data,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element,
                    attr: "sce:since".into(),
                    value: added.to_string(),
                    rule: "a field of the first revision, or one a delivery that lacks it \
                           can read — a record has no literal default, so a record a later \
                           revision adds is declared optional<record:…> and reads absent"
                        .into(),
                },
            ));
        }
        (Some(_), Some(value)) if matches!(field.sce_type, ValueType::List { .. }) => {
            return Err(located(
                data,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element,
                    attr: "sce:default".into(),
                    value: value.to_string(),
                    rule: "no default on a list — a list a later revision added reads empty \
                           from a delivery that lacks it, the one value meaning the sender \
                           said nothing (docs/adr/0086, section 10.2)"
                        .into(),
                },
            ));
        }
        (None, Some(value)) => {
            return Err(located(
                data,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element,
                    attr: "sce:default".into(),
                    value: value.to_string(),
                    rule: "a field a later revision added (sce:since) — a default is what a \
                           delivery that lacks the field takes, and every delivery carries a \
                           field of the first revision"
                        .into(),
                },
            ));
        }
        // docs/adr/0166, D3: a field a later revision adds whose type is a type
        // parameter is judged by the check once, which knows the parameter's
        // classes: only a numeric one has a literal of every member, which is
        // held to each member where the document is read at it
        // ([`crate::forge::check_once`]).
        (Some(_), _) if matches!(field.sce_type, ValueType::Param { .. }) => {}
        (Some(added), None) => {
            return Err(located(
                data,
                doc_name,
                ValidationError::MissingAttribute {
                    element: format!("{element} (sce:since=\"{added}\")"),
                    attr: "sce:default".into(),
                },
            ));
        }
        (Some(_), Some(value)) => {
            // A default is a value of what the field holds when present: absence
            // is never spelled by one (docs/adr/0055). A literal is one value of a
            // leaf; a composition has none to write.
            let (entry, bound) = field.sce_type.entry().map_err(|composition| {
                located(
                    data,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: element.clone(),
                        attr: "sce:default".into(),
                        value: value.to_string(),
                        rule: format!(
                            "a literal of a number, bool, enum, string or bytes — `{}` is a \
                             {}, which no literal spells",
                            composition.place, composition.constructor
                        ),
                    },
                )
            })?;
            let bound = bound.map(|b| b.max).or(field.max_size);
            if let Err(unfit) = wire_of(entry.present_type(), bound, value) {
                let error = match unfit {
                    Unfit::Rule(rule) => ValidationError::AttributeRuleViolated {
                        element,
                        attr: "sce:default".into(),
                        value: value.to_string(),
                        rule,
                    },
                    Unfit::OneOf(allowed) => ValidationError::InvalidAttribute {
                        element,
                        attr: "sce:default".into(),
                        value: value.to_string(),
                        allowed,
                    },
                };
                return Err(located(data, doc_name, error));
            }
        }
    }
    // Read only on an optional field (docs/adr/0055, section 6): written on a
    // field of `T`, nothing reads it, and the parse refuses it as unread.
    let optional_since = match field.sce_type {
        ValueType::Optional { .. } => read_optional_since(data, &element, since, latest, doc_name)?,
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Bytes { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::Inductive { .. } => None,
    };
    field.since = since;
    field.optional_since = optional_since;
    field.default_spelling = AttributeSpelling::of(data, Some(SCE_NAMESPACE), "default");
    field.default = default;
    Ok(())
}

/// `sce:optional-since` on the optional field `data` of an event schema whose
/// root declares `latest` as its revision: the revision that widened the field
/// from `T` to `optional<T>` (docs/adr/0055, section 6), an integer past the
/// revision that added the field (its `since`, or 1 for a field of the first
/// revision) and at most `latest`. `None` when the field declares none: it was
/// optional from the revision that added it. `element` names the field in a
/// refusal.
fn read_optional_since(
    data: &roxmltree::Node,
    element: &str,
    since: Option<u32>,
    latest: u32,
    doc_name: &str,
) -> Result<Option<u32>, Located<ForgeError>> {
    let Some(text) = sce_attr(data, "optional-since") else {
        return Ok(None);
    };
    let added = since.unwrap_or(1);
    match text.trim().parse::<u32>() {
        Ok(n) if n > added && n <= latest => Ok(Some(n)),
        _ => {
            let rule = if added >= latest {
                format!(
                    "the revision that widened the field from its present type, past the \
                     revision that added it ({added}) and at most the schema's sce:revision \
                     ({latest}) — this schema declares no revision past the one that added \
                     the field, so none widened it"
                )
            } else {
                format!(
                    "the revision that widened the field from its present type, an integer \
                     from {} up to the schema's sce:revision ({latest}); a field optional \
                     from the revision that added it declares none",
                    added + 1
                )
            };
            Err(located(
                data,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: element.to_string(),
                    attr: "sce:optional-since".into(),
                    value: text,
                    rule,
                },
            ))
        }
    }
}

/// One `<sce:require cond>` or `<sce:ensure cond>` of a contract
/// (docs/adr/0170, D1; docs/adr/0115, D10): its condition as written, with
/// where it is written, so a refusal of it is placed at the token it names. A
/// condition with nothing in it is refused here; what it says is judged where
/// its scope is known ([`crate::forge::contract`]).
fn read_contract_clause(
    node: &roxmltree::Node,
    element: &str,
    doc_name: &str,
) -> Result<ContractClause, Located<ForgeError>> {
    let cond = require_attr(node, "cond", element, doc_name)?;
    if cond.trim().is_empty() {
        return Err(located(
            node,
            doc_name,
            ValidationError::EmptyValue {
                element: element.into(),
                attr: "cond".into(),
            },
        ));
    }
    Ok(ContractClause {
        cond,
        cond_spelling: AttributeSpelling::of(node, None, "cond"),
    })
}

pub(crate) fn require_attr(
    node: &roxmltree::Node,
    attr: &str,
    element: &str,
    doc_name: &str,
) -> Result<String, Located<ForgeError>> {
    node.attribute(attr).map(|s| s.to_string()).ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::MissingAttribute {
                element: element.into(),
                attr: attr.into(),
            },
        )
    })
}

/// The first SCE child of `node` named `local`. The ask and what it finds
/// go on the parse's read ledger ([`crate::read_ledger`]).
fn find_sce_child<'a>(node: &'a roxmltree::Node, local: &str) -> Option<roxmltree::Node<'a, 'a>> {
    read_ledger::asked(node, local);
    let found = node.children().find(|n| {
        n.is_element()
            && n.tag_name().namespace() == Some(SCE_NAMESPACE)
            && n.tag_name().name() == local
    });
    if let Some(found) = &found {
        read_ledger::taken(found);
    }
    found
}

/// Every SCE child of `node` named `local`, in document order, each put on
/// the parse's read ledger as it is handed out.
pub(crate) fn sce_children<'a, 'input>(
    node: &roxmltree::Node<'a, 'input>,
    local: &'static str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'input>> {
    read_ledger::asked(node, local);
    node.children()
        .filter(move |n| {
            n.is_element()
                && n.tag_name().namespace() == Some(SCE_NAMESPACE)
                && n.tag_name().name() == local
        })
        .inspect(read_ledger::taken)
}

/// Every SCE child of `node` whose name is one of `locals`, in document
/// order, each put on the parse's read ledger as it is handed out — for a
/// reader that takes several kinds of child from one parent and leaves the
/// rest to the ledger to refuse.
pub(crate) fn sce_children_among<'a, 'input>(
    node: &roxmltree::Node<'a, 'input>,
    locals: &'static [&'static str],
) -> impl Iterator<Item = roxmltree::Node<'a, 'input>> {
    for local in locals {
        read_ledger::asked(node, local);
    }
    node.children()
        .filter(move |n| {
            n.is_element()
                && n.tag_name().namespace() == Some(SCE_NAMESPACE)
                && locals.contains(&n.tag_name().name())
        })
        .inspect(read_ledger::taken)
}

// ── Import parsing ────────────────────────────────────────────

/// Parse `<sce:import>` children from the `<scxml>` root element.
///
/// ```xml
/// <sce:import src="can_frame.scxml" kind="codec" as="frame"/>
/// ```
///
/// - `src` (required): relative path to the imported SCXML file.
/// - `kind` (required): the forge kind of the imported document.
/// - `as` (required): alias used in expressions.
///
/// Exposed
/// `pub` so the SCXML parser (`crate::parser::SCXMLParser`) can capture
/// `<sce:import>` declarations on the statechart root into
/// `SCXMLModel::forge_imports`, enabling per-statechart EventSchema
/// visibility for the receive/send-side validators and the mesh
/// cross-machine validator.
pub fn parse_imports(
    root: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<ForgeImport>, Located<ForgeError>> {
    let mut imports = Vec::new();
    let mut aliases = std::collections::BTreeSet::new();

    for child in sce_children(root, "import") {
        let src = child
            .attribute("src")
            .ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: "<sce:import>".into(),
                        attr: "src".into(),
                    },
                )
            })?
            .to_string();

        let kind_str = child.attribute("kind").ok_or_else(|| {
            located(
                &child,
                doc_name,
                ValidationError::MissingAttribute {
                    element: "<sce:import>".into(),
                    attr: "kind".into(),
                },
            )
        })?;
        let kind = ForgeKind::from_attr(kind_str).ok_or_else(|| {
            located(
                &child,
                doc_name,
                ValidationError::UnsupportedKind(kind_str.to_string()),
            )
        })?;
        if !kind.is_supported() {
            return Err(located(
                &child,
                doc_name,
                ValidationError::UnsupportedKind(kind.to_string()),
            ));
        }
        if kind == ForgeKind::Statechart {
            return Err(located(
                &child,
                doc_name,
                ValidationError::WrongPipeline {
                    kind: ForgeKind::Statechart,
                    pipeline: crate::Pipeline::Forge,
                },
            ));
        }

        let alias = child
            .attribute("as")
            .ok_or_else(|| {
                located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: "<sce:import>".into(),
                        attr: "as".into(),
                    },
                )
            })?
            .to_string();

        if !aliases.insert(alias.clone()) {
            return Err(located(
                &child,
                doc_name,
                ValidationError::DuplicateId {
                    kind,
                    what: "alias".into(),
                    id: alias,
                },
            ));
        }

        let line = Some(row_of(&child));

        // RFC §synth-5-B parent-side variant-dispatch — parse the
        // optional `<sce:variant-dispatch flag="X.Y"/>` child element.
        // Cross-doc validator (`validate_cross_codec_variant_dispatch`)
        // resolves the dotted reference against the importing codec's
        // own field+flag space. Parse-time only checks shape: the
        // attribute is present, non-empty, and contains exactly one
        // dot separating carrier and flag identifiers.
        let mut embed_dispatch: Option<crate::forge::model::EmbedDispatch> = None;
        for grandchild in sce_children(&child, "variant-dispatch") {
            if embed_dispatch.is_some() {
                return Err(located(
                    &grandchild,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:variant-dispatch>".into(),
                        attr: "(element)".into(),
                        value: String::new(),
                        rule: "at most one <sce:variant-dispatch> per <sce:import> — multiple \
                             dispatch sources for a single imported variant codec are \
                             structurally meaningless"
                            .into(),
                    },
                ));
            }
            let flag_source = grandchild
                .attribute("flag")
                .ok_or_else(|| {
                    located(
                        &grandchild,
                        doc_name,
                        ValidationError::MissingAttribute {
                            element: "<sce:variant-dispatch>".into(),
                            attr: "flag".into(),
                        },
                    )
                })?
                .to_string();
            // Shape validation: dotted `<carrier>.<flag>` form. Both
            // halves must be non-empty identifiers. Cross-doc validator
            // resolves the actual existence of carrier/flag against the
            // parent's `fields` list.
            let parts: Vec<&str> = flag_source.splitn(2, '.').collect();
            if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
                return Err(located(
                    &grandchild,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:variant-dispatch>".into(),
                        attr: "flag".into(),
                        value: flag_source.clone(),
                        rule: "dotted `<carrier>.<flag>` form (e.g. \"header.M\") naming a \
                             carrier field and one of its declared flags in this codec"
                            .into(),
                    },
                ));
            }
            let dispatch_line = Some(
                grandchild
                    .document()
                    .text_pos_at(grandchild.range().start)
                    .row,
            );
            embed_dispatch = Some(crate::forge::model::EmbedDispatch {
                flag_source,
                line: dispatch_line,
            });
        }

        // RFC flag inversion — parse `<sce:flag-bind>` children. Each
        // supplies one of the imported leaf codec's declared
        // `<sce:flag-inputs>` from either a local flags-carrier flag
        // (dotted form) or one of this codec's own flag-inputs (chain-
        // forwarder bare-name form). Cross-doc resolution (binding
        // completeness, source existence, width agreement) defers to
        // `validate_cross_codec_flag_bind` once both parent and leaf
        // models are in scope.
        let flag_binds = parse_flag_binds(&child, doc_name)?;
        // docs/adr/0166, D3: the arguments of a generic document's parameters.
        let arguments = crate::forge::type_param::read_arguments(&child, doc_name)?;

        // docs/adr/0164, D1: an import of an inductive document names the one
        // member its alias stands for, and no other import names one.
        let member = match (kind, child.attribute("member")) {
            (ForgeKind::Inductive, Some(member)) if !member.trim().is_empty() => {
                Some(member.trim().to_string())
            }
            (ForgeKind::Inductive, Some(_)) => {
                return Err(located(
                    &child,
                    doc_name,
                    ValidationError::EmptyValue {
                        element: "<sce:import kind=\"inductive\">".into(),
                        attr: "member".into(),
                    },
                ));
            }
            (ForgeKind::Inductive, None) => {
                return Err(located(
                    &child,
                    doc_name,
                    ValidationError::MissingAttribute {
                        element: "<sce:import kind=\"inductive\">".into(),
                        attr: "member".into(),
                    },
                ));
            }
            (_, Some(member)) => {
                return Err(located(
                    &child,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: format!("<sce:import kind=\"{kind}\">"),
                        attr: "member".into(),
                        value: member.to_string(),
                        rule: "omitted: an import names a member of the document it imports \
                               only where that document is of the kind inductive, a group of \
                               types imported one member at a time (docs/adr/0164, D1)"
                            .into(),
                    },
                ));
            }
            (_, None) => None,
        };

        imports.push(ForgeImport {
            src,
            kind,
            alias,
            member,
            line,
            embed_dispatch,
            flag_binds,
            // A statechart's reader stamps these against its feature model
            // (ADR 0057 §7); a forge document is written against none.
            presence: None,
            requires: None,
            arguments,
        });
    }
    // docs/adr/0166, D3 and D5: the documents each import's arguments name,
    // read from the imports beside it, and the refusal of arguments that name
    // each other in a cycle.
    crate::forge::type_param::resolve_argument_documents(&mut imports, doc_name)?;

    Ok(imports)
}

/// Extract only the import list from a forge SCXML (lightweight — no model parse).
/// Used by the manifest scanner to build dependency graphs.
///
/// `doc_name` is passed through so per-file import-validation errors
/// carry the correct filename even in the manifest-scanning path,
/// where each scanned file is processed separately.
pub fn parse_imports_only(
    content: &str,
    doc_name: &str,
) -> Result<Vec<ForgeImport>, Located<ForgeError>> {
    let doc = roxmltree::Document::parse(content)
        .map_err(|e| Located::new(XmlError::from_roxmltree(&e).into(), doc_name, None, None))?;
    let root = doc.root_element();
    parse_imports(&root, doc_name)
}

// ── Shared helpers ─────────────────────────────────────────────

/// Read an `sce:xxx` attribute from a node (namespace-qualified), through
/// the channel that records the read ([`crate::sce_attr`]).
fn sce_attr(node: &roxmltree::Node, local_name: &str) -> Option<String> {
    crate::sce_attr::read(node, local_name).map(|s| s.to_string())
}

/// The aliases of every `<sce:import kind="enum">` in `node`'s document —
/// the only names an `enum:<alias>` type may use there.
fn enum_import_aliases(node: &roxmltree::Node) -> Vec<String> {
    import_aliases_of(node, ForgeKind::Enum)
}

/// The aliases of every `<sce:import kind="…">` of `kind` on the document
/// `node` belongs to — what a type spelling that names an import (`enum:`,
/// `record:`) may name.
fn import_aliases_of(node: &roxmltree::Node, kind: ForgeKind) -> Vec<String> {
    node.document()
        .root_element()
        .children()
        .filter(|c| {
            c.is_element()
                && c.tag_name().name() == "import"
                && c.tag_name().namespace() == Some(SCE_NAMESPACE)
                && c.attribute("kind") == Some(kind.as_attr())
        })
        .filter_map(|c| c.attribute("as").map(str::to_string))
        .collect()
}

/// The aliases a `record:<alias>` of a type spelling may name on the document
/// `node` belongs to: every event schema it imports, and, in an algorithm,
/// every codec it imports, whose value is the codec's fields read as a record
/// (docs/adr/0205, D1). Whether a backend holds the value of a codec in an
/// algorithm is asked where the backend renders it
/// ([`crate::forge::codec_call::held_value`]).
fn record_import_aliases(node: &roxmltree::Node) -> Vec<String> {
    let mut records = import_aliases_of(node, ForgeKind::EventSchema);
    let root = node.document().root_element();
    if root.attribute((SCE_NAMESPACE, "kind")) == Some(ForgeKind::Algorithm.as_attr()) {
        records.extend(import_aliases_of(node, ForgeKind::Codec));
    }
    records
}

/// Which of the schema's two type grammars a position declares its type
/// in — `sce-forge-ext.xsd` names them `sceType` and `sceTypeOrEnumRef`.
///
/// ⚠ The parser must admit no more than the schema: where the schema is
/// not loaded, this reading is the only one. Every position read its type
/// with [`SceType::from_attr`], which accepts `enum:<alias>` everywhere,
/// so an algorithm parameter the schema types `sceType` took an enum in
/// any build without the schema (measured 2026-09-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TypeGrammar {
    /// `sceType` — a scalar: an algorithm's parameters, return and
    /// locals, a helper's signature.
    Scalar,
    /// `sceTypeOrEnumRef` — a scalar, or `enum:<alias>` naming an enum
    /// this document imports: a field's `sce:type`.
    ScalarOrEnumRef,
}

/// Read a type-valued attribute in `grammar`. The `Err` is the refusal,
/// with every type the document could have written there as its
/// candidates.
///
/// ⚠ ONE reading for every position that declares a type. Each of them
/// called [`SceType::from_attr`] and offered the scalar names alone, so
/// `enum:<alias>` — the one spelling that depends on the document — was
/// never a candidate, and an alias naming no enum import passed every
/// stage until code generation panicked on it (measured 2026-09-21:
/// `sce:type="enum:Nope"` exited 101 on every backend).
pub(crate) fn read_type_attr(
    node: &roxmltree::Node,
    doc_name: &str,
    grammar: TypeGrammar,
    element: String,
    attr: &str,
    text: &str,
) -> Result<SceType, Located<ForgeError>> {
    // An optional value (docs/adr/0055) is read where a `sce-static`
    // statechart's variable is ([`read_static_variable_type`]), where an event
    // schema's field is ([`read_schema_value_type`]), where a codec's entry is
    // ([`read_entry_type`]) and where an algorithm's
    // parameter, return and local are ([`read_algorithm_slot_type`]); every
    // position that reads its type here takes none, and says so by name rather
    // than offering the scalars as if the type were misspelled.
    if text.trim().starts_with(AlgorithmValueType::OPTIONAL_PREFIX) {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element,
                attr: attr.into(),
                value: value_as_written(node, attr, text),
                rule: "an optional value (docs/adr/0055) is held by a `sce-static` \
                       statechart's variable, an event schema's field and an algorithm's \
                       parameter, return and local, and this position does not take one"
                    .into(),
            },
        ));
    }
    let aliases = match grammar {
        TypeGrammar::Scalar => Vec::new(),
        TypeGrammar::ScalarOrEnumRef => enum_import_aliases(node),
    };
    let parsed = SceType::from_attr(text).filter(|ty| match ty {
        SceType::Enum(r) => aliases.contains(&r.alias),
        _ => true,
    });
    parsed.ok_or_else(|| {
        let mut allowed = SceType::scalar_attr_names();
        allowed.extend(aliases.iter().map(|a| format!("enum:{a}")));
        located(
            node,
            doc_name,
            ValidationError::InvalidAttribute {
                element,
                attr: attr.into(),
                value: text.to_string(),
                allowed,
            },
        )
    })
}

/// Read a content-line codec entry's `sce:type` ([`EntryType`]): what
/// [`read_type_attr`] reads in [`TypeGrammar::ScalarOrEnumRef`], and
/// `optional<T>` (docs/adr/0055) over a scalar or a value of an imported enum.
///
/// An entry describes a field of a foreign protocol's frame, RFC 5545's, not a
/// value of the language (docs/adr/0086, section 1.7, which docs/adr/0101
/// section 1.4 keeps for a content-line codec alone; a CBOR codec's entry is
/// read by [`read_cbor_entry_type`]): it takes no record, no list and no
/// bracket, and its bound is its codec's `sce:max-size`. Anything else written
/// there is refused with the closed set of entry types as its candidates.
pub(crate) fn read_entry_type(
    node: &roxmltree::Node,
    doc_name: &str,
    element: String,
    attr: &str,
    text: &str,
) -> Result<EntryType, Located<ForgeError>> {
    if !text.trim().starts_with(AlgorithmValueType::OPTIONAL_PREFIX) {
        return read_type_attr(
            node,
            doc_name,
            TypeGrammar::ScalarOrEnumRef,
            element,
            attr,
            text,
        )
        .map(EntryType::Scalar);
    }
    read_optional_scalar(node, doc_name, element, attr, text)
        .map(|elem| EntryType::Optional { elem })
}

/// What may stand inside an `optional<…>` a position declares, as its
/// refusal offers it ([`optional_elem_refusal`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OptionalElems {
    /// A scalar or a value of an imported enum: an event schema's field.
    Scalar,
    /// Those, or a record of an imported event schema: a statechart's
    /// variable.
    OrRecord,
}

/// The scalar inside the `optional<…>` `text` spells, a value of an enum
/// judged against the document's enum imports: what a codec's entry may hold
/// inside an optional. Anything else is refused with the optional scalars the
/// document could have written as its candidates.
fn read_optional_scalar(
    node: &roxmltree::Node,
    doc_name: &str,
    element: String,
    attr: &str,
    text: &str,
) -> Result<SceType, Located<ForgeError>> {
    let enums = enum_import_aliases(node);
    AlgorithmValueType::optional_inner(text)
        .and_then(|inner| SceType::from_attr(inner.trim()))
        .filter(|elem| match elem {
            SceType::Enum(reference) => enums.contains(&reference.alias),
            _ => true,
        })
        .ok_or_else(|| {
            optional_elem_refusal(node, doc_name, element, attr, text, OptionalElems::Scalar)
        })
}

/// The refusal of an `optional<…>` whose element `admitted` does not take, with
/// every type the document could have written there as its candidates, each
/// spelled as the whole type.
fn optional_elem_refusal(
    node: &roxmltree::Node,
    doc_name: &str,
    element: String,
    attr: &str,
    text: &str,
    admitted: OptionalElems,
) -> Located<ForgeError> {
    let mut inside = SceType::scalar_attr_names();
    inside.extend(
        enum_import_aliases(node)
            .iter()
            .map(|alias| format!("enum:{alias}")),
    );
    if admitted == OptionalElems::OrRecord {
        inside.extend(
            record_import_aliases(node)
                .iter()
                .map(|alias| format!("{}{alias}", AlgorithmValueType::RECORD_PREFIX)),
        );
    }
    located(
        node,
        doc_name,
        ValidationError::InvalidAttribute {
            element,
            attr: attr.into(),
            value: value_as_written(node, attr, text),
            allowed: inside
                .into_iter()
                .map(|t| format!("{}{t}>", AlgorithmValueType::OPTIONAL_PREFIX))
                .collect(),
        },
    )
}

// ── The one type grammar where a value is declared (docs/adr/0086) ─────────

/// A bound a position wrote as an attribute before the type held it
/// (docs/adr/0086, section 1.3): the attribute as a refusal names it, the
/// number it states as written, and the name of the `sce:limit` beside it.
pub(crate) struct LegacyBound {
    pub(crate) attr: String,
    pub(crate) max: u32,
    pub(crate) limit: Option<String>,
}

impl LegacyBound {
    /// The number the build holds: the one written, or the one the build gave
    /// the name ([`crate::limits`]).
    fn resolved(&self) -> u32 {
        match &self.limit {
            Some(name) => crate::limits::resolve(name, self.max),
            None => self.max,
        }
    }
}

/// `attr` of `node` as the document spells it, its prefix read as the SCE
/// namespace: the record's `actual` for a refusal of a type, which a
/// consumer finds on the record's line (SCE_ERROR_CONTRACT.md §3.1.1) only in
/// the spelling the document wrote (`list&lt;int64&gt;[4]`).
fn type_as_written(node: &roxmltree::Node, attr: &str, decoded: &str) -> String {
    let spelling = match attr.strip_prefix("sce:") {
        Some(local) => AttributeSpelling::of(node, Some(SCE_NAMESPACE), local),
        None => AttributeSpelling::of(node, None, attr),
    };
    spelling
        .and_then(|spelling| {
            spelling
                .locate(0..decoded.len())
                .map(|written| written.text.to_string())
        })
        .unwrap_or_else(|| decoded.to_string())
}

/// The refusal of a type whose text breaks a rule of the grammar, naming the
/// place in the type that breaks it.
///
/// A list's lower count that leaves the type no value, and one where nothing
/// reads it, are facts of their own (docs/adr/0086, section 15.13): the second
/// carries the type with its lower counts removed, as the document spells it,
/// as its one replacement.
fn type_rule_refusal(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    text: &str,
    refusal: &TypeRefusal,
) -> Located<ForgeError> {
    let value = type_as_written(node, attr, text);
    let error = match refusal {
        TypeRefusal::CountPastBound { .. } => ValidationError::LowerCountPastBound {
            element: element.to_string(),
            attr: attr.into(),
            value,
            rule: refusal.rule(),
        },
        TypeRefusal::CountMisplaced { .. } => ValidationError::LowerCountMisplaced {
            element: element.to_string(),
            attr: attr.into(),
            to: crate::forge::value_type::without_lower_counts(&value),
            value,
            rule: refusal.rule(),
        },
        // docs/adr/0108, D1: a key is a fact of its own, its code the map's.
        TypeRefusal::NotAKey { .. } => ValidationError::MapKeyType {
            element: element.to_string(),
            attr: attr.into(),
            value,
            rule: refusal.rule(),
        },
        // docs/adr/0206, D2: an open bound where none stands.
        TypeRefusal::OpenBoundMisplaced { .. } => ValidationError::OpenBoundMisplaced {
            element: element.to_string(),
            attr: attr.into(),
            value,
            rule: refusal.rule(),
        },
        _ => ValidationError::AttributeRuleViolated {
            element: element.to_string(),
            attr: attr.into(),
            value,
            rule: refusal.rule(),
        },
    };
    located(node, doc_name, error)
}

/// The refusal of a word that names no type, with the scalars and the
/// document's enums as its candidates, as [`read_type_attr`] offers them.
fn unknown_type_refusal(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    text: &str,
) -> Located<ForgeError> {
    let mut allowed = SceType::scalar_attr_names();
    allowed.extend(
        enum_import_aliases(node)
            .iter()
            .map(|alias| format!("enum:{alias}")),
    );
    located(
        node,
        doc_name,
        ValidationError::InvalidAttribute {
            element: element.to_string(),
            attr: attr.into(),
            value: text.to_string(),
            allowed,
        },
    )
}

/// The refusal of `written`, a construct of an algorithm over a value of an
/// inductive type that `what` describes, by name: the grammar declares it, and
/// no lowering holds it yet (`generate/unsupported-feature`, docs/adr/0164,
/// D13), as a composition no lowering holds is refused where it is read.
fn recursion_unlowered(
    node: &roxmltree::Node,
    doc_name: &str,
    written: &str,
    what: &str,
) -> Located<ForgeError> {
    located(
        node,
        doc_name,
        crate::forge::error::GenerateError::unsupported(format!(
            "{written}: {what} is a construct of the language, and no lowering holds it yet \
             ({})",
            crate::forge::value_type::INDUCTIVE_LANDING
        )),
    )
}

/// The refusal of a type the position's lowerings do not hold yet, by name
/// (docs/adr/0086, section 7.3): the grammar takes it, and no backend lowers
/// it in this position.
fn composition_refusal(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    position: &str,
    composition: &Composition,
) -> Located<ForgeError> {
    located(
        node,
        doc_name,
        crate::forge::error::GenerateError::unsupported(composition.sentence(element, position)),
    )
}

/// Read `text`, the type-valued `attr` of a position that declares a value,
/// through the one type grammar ([`WrittenType::read`]), and judge every alias
/// it names, at every depth, against the document's imports.
///
/// A refusal of a type written as `optional<…>` whose inside names no type, or
/// is itself optional, offers every type the position could have written
/// inside it (`admitted`), as [`read_optional_scalar`] does for an entry; a word
/// that names no type elsewhere offers the scalars and the document's enums; a
/// record alias no import declares offers the document's records. Every other
/// breach of the grammar is refused naming the place in the type
/// ([`TypeRefusal::rule`]).
fn read_written_type(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    text: &str,
    admitted: OptionalElems,
) -> Result<WrittenType, Located<ForgeError>> {
    read_written_type_by(
        node,
        doc_name,
        element,
        attr,
        text,
        admitted,
        WrittenType::read,
    )
}

/// [`read_written_type`], the text read by `read`: [`WrittenType::read`] for
/// every position but a statechart's own variable, whose type alone may name
/// an open value (`[@room]`, docs/adr/0206, D2) and is read by
/// [`WrittenType::read_admitting_open`].
fn read_written_type_by(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    text: &str,
    admitted: OptionalElems,
    read: fn(&str) -> Result<WrittenType, TypeRefusal>,
) -> Result<WrittenType, Located<ForgeError>> {
    let optional = text.trim().starts_with(AlgorithmValueType::OPTIONAL_PREFIX);
    let written = read(text).map_err(|refusal| match refusal {
        TypeRefusal::Unknown { .. } | TypeRefusal::NestedOptional { .. } if optional => {
            optional_elem_refusal(node, doc_name, element.to_string(), attr, text, admitted)
        }
        TypeRefusal::Unknown { .. } => unknown_type_refusal(node, doc_name, element, attr, text),
        other => type_rule_refusal(node, doc_name, element, attr, text, &other),
    })?;
    judge_member_uses(node, doc_name, element, attr, text, &written)?;
    let enums = enum_import_aliases(node);
    // docs/adr/0164, D1: inside an inductive document a record member or a
    // union member is named with no import.
    let mut records = record_import_aliases(node);
    records.extend(member_names(node, "record"));
    let unknown_enum = written
        .enum_aliases()
        .into_iter()
        .any(|alias| !enums.iter().any(|e| e.as_str() == alias));
    let unknown_record = written
        .record_aliases()
        .into_iter()
        .any(|alias| !records.iter().any(|r| r.as_str() == alias));
    // A union is named through `<sce:import kind="union">` (docs/adr/0092,
    // section 1.1, item 2).
    let mut unions = import_aliases_of(node, ForgeKind::Union);
    unions.extend(member_names(node, "union"));
    let unknown_union = written
        .union_aliases()
        .into_iter()
        .any(|alias| !unions.iter().any(|u| u.as_str() == alias));
    if optional && (unknown_enum || unknown_record || unknown_union) {
        return Err(optional_elem_refusal(
            node,
            doc_name,
            element.to_string(),
            attr,
            text,
            admitted,
        ));
    }
    if unknown_record {
        return Err(located(
            node,
            doc_name,
            ValidationError::InvalidAttribute {
                element: element.to_string(),
                attr: attr.into(),
                value: text.to_string(),
                allowed: records
                    .iter()
                    .map(|alias| format!("{}{alias}", AlgorithmValueType::RECORD_PREFIX))
                    .collect(),
            },
        ));
    }
    if unknown_union {
        return Err(located(
            node,
            doc_name,
            ValidationError::InvalidAttribute {
                element: element.to_string(),
                attr: attr.into(),
                value: text.to_string(),
                allowed: unions
                    .iter()
                    .map(|alias| format!("{}{alias}", AlgorithmValueType::UNION_PREFIX))
                    .collect(),
            },
        ));
    }
    if unknown_enum {
        return Err(unknown_type_refusal(node, doc_name, element, attr, text));
    }
    Ok(written)
}

/// [`read_written_type`], with every named bound at the number the build gives
/// its name ([`WrittenType::resolve_limits`], `crate::limits`): the type a
/// position that takes no legacy bound attribute holds, so a bound the
/// deployment moves moves it wherever it is read (docs/adr/0086; a seam's
/// types, docs/adr/0170, the amendment for the first seam written above
/// another, item 4).
fn read_resolved_type(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    text: &str,
    admitted: OptionalElems,
) -> Result<WrittenType, Located<ForgeError>> {
    Ok(
        read_written_type(node, doc_name, element, attr, text, admitted)?
            .resolve_limits(&mut crate::limits::resolve),
    )
}

/// Refuse the bracket of a record or a union that is no use of a member of an
/// inductive document `node`'s document imports, and a use of such a member
/// with no bracket (docs/adr/0164, D3): a use of a member outside its document
/// states its node bound, and a member named inside its document is a part of
/// the value it stands in, which takes none. A bracket after an imported event
/// schema or union is a bound on a type that takes none, as it always was; one
/// after an alias nothing imports offers the document's inductive imports.
/// Whether the member a bracket's alias names is of the sort its use writes,
/// and whether the bounds leave the type a value, is judged where the imports
/// are read ([`crate::forge::inductive::check_uses`]).
fn judge_member_uses(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    text: &str,
    written: &WrittenType,
) -> Result<(), Located<ForgeError>> {
    let inductive = import_aliases_of(node, ForgeKind::Inductive);
    let rule = |rule: String| {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: attr.into(),
                value: type_as_written(node, attr, text),
                rule,
            },
        )
    };
    let inside: Vec<String> = member_names(node, "record")
        .into_iter()
        .chain(member_names(node, "union"))
        .collect();
    // The first use whose alias is no inductive import's.
    if let Some(used) = written
        .member_uses()
        .into_iter()
        .find(|used| !inductive.iter().any(|alias| alias == used.alias))
    {
        let word = used.sort.word();
        let alias = used.alias;
        if inside.iter().any(|member| member == alias) {
            return Err(rule(format!(
                "`{word}:{alias}` names a member of this inductive document, a part of the \
                 value it stands in and counted against that value's bound: inside its document \
                 a member is written with no bracket, `{word}:{alias}` (docs/adr/0164, D3)"
            )));
        }
        let imported_kind = match used.sort {
            crate::forge::value_type::MemberSort::Record => ForgeKind::EventSchema,
            crate::forge::value_type::MemberSort::Union => ForgeKind::Union,
        };
        if import_aliases_of(node, imported_kind)
            .iter()
            .any(|imported| imported == alias)
        {
            return Err(type_rule_refusal(
                node,
                doc_name,
                element,
                attr,
                text,
                &TypeRefusal::BoundOnUnboundable {
                    place: format!("{word}:{alias}"),
                },
            ));
        }
        return Err(located(
            node,
            doc_name,
            ValidationError::InvalidAttribute {
                element: element.to_string(),
                attr: attr.into(),
                value: text.to_string(),
                allowed: inductive
                    .iter()
                    .map(|alias| format!("{word}:{alias}[N]"))
                    .collect(),
            },
        ));
    }
    let bare = written
        .record_aliases()
        .into_iter()
        .map(|alias| ("record", alias))
        .chain(
            written
                .union_aliases()
                .into_iter()
                .map(|alias| ("union", alias)),
        );
    for (word, alias) in bare {
        if inductive.iter().any(|imported| imported == alias) {
            return Err(rule(format!(
                "`{word}:{alias}` names a member of an inductive document, and a use of a member \
                 outside its document states its node bound, the most nodes a value holds: \
                 `{word}:{alias}[N]`, with a depth bound after a comma where one is stated, \
                 `{word}:{alias}[N, depth D]` (docs/adr/0164, D3)"
            )));
        }
    }
    Ok(())
}

/// `written` with the bound `legacy` states folded in as the bracket on its
/// outermost bounded type (docs/adr/0086, section 1.3), and each named bound
/// at the number the build gives its name.
///
/// A type that already writes that bracket is refused
/// (`validation/incompatible-attributes`): one bound, one spelling, even when
/// the numbers agree. A legacy bound beside a type with no length is handed
/// back unplaced, for the position to judge as it judged the attribute before
/// the type held bounds.
fn fold_legacy_bound(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    (attr, text): (&str, &str),
    written: WrittenType,
    legacy: Option<LegacyBound>,
) -> Result<(WrittenType, Option<LegacyBound>), Located<ForgeError>> {
    let resolve = |ty: WrittenType| ty.resolve_limits(&mut crate::limits::resolve);
    let Some(legacy) = legacy else {
        return Ok((resolve(written), None));
    };
    // A legacy attribute states no lower count (docs/adr/0086, section 15.2).
    let bound = Bound {
        max: legacy.max,
        limit: legacy.limit.clone(),
        min: 0,
        expr: None,
        open: None,
    };
    match written.clone().with_outer_bound(bound) {
        Ok(folded) => Ok((resolve(folded), None)),
        Err(TypeRefusal::BothForms { place }) => Err(located(
            node,
            doc_name,
            ValidationError::IncompatibleAttributes {
                element: element.to_string(),
                detail: format!(
                    "{} and the bracket of `{place}` in {attr}=\"{text}\" each state the same \
                     bound: one bound, one spelling, even when the numbers agree; keep the \
                     bracket and remove {}",
                    legacy.attr, legacy.attr
                ),
            },
        )),
        Err(_) => Ok((resolve(written), Some(legacy))),
    }
}

/// A legacy bound as its attribute writes it, the number and the limit that
/// names it: a positive whole number of 32 bits with the `sce:limit` beside it,
/// or `name=N` in the attribute itself, as every bound attribute names its
/// limit (docs/adr/0077, section 8). A bound named both ways is refused: one
/// bound, one spelling.
fn legacy_bound(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    value: &str,
) -> Result<(u32, Option<String>), Located<ForgeError>> {
    let beside = sce_attr(node, "limit").map(|name| name.trim().to_string());
    match named_bound(node, doc_name, element, attr, Some(value))? {
        None => Ok((legacy_number(node, doc_name, element, attr, value)?, beside)),
        Some((max, name)) => match beside {
            None => Ok((max, Some(name))),
            Some(_) => Err(located(
                node,
                doc_name,
                ValidationError::IncompatibleAttributes {
                    element: element.to_string(),
                    detail: format!(
                        "{attr}=\"{value}\" names its limit and sce:limit beside it names one \
                         again: one bound, one spelling; remove sce:limit"
                    ),
                },
            )),
        },
    }
}

/// A positive whole number of 32 bits, as a legacy bound is written; the
/// refusal names the attribute.
fn legacy_number(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    value: &str,
) -> Result<u32, Located<ForgeError>> {
    parse_int(value).filter(|n| *n > 0).ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: attr.into(),
                value: value.to_string(),
                rule: "a positive integer that fits in 32 bits".into(),
            },
        )
    })
}

/// Where a field read as an event schema's field is ([`read_schema_value_type`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FieldPlace {
    /// A position a wire form holds: a template's hole, a union's tag. No map
    /// stands in one (docs/adr/0108, D7).
    Wire,
    /// An event schema's field (docs/adr/0108, D13 item 2): its type may be a
    /// map or a set, outermost, which no wire form holds, so the record that
    /// holds one is refused at each wire use of it, not where it is declared.
    /// A map or a set inside another type of the field (a list's element, an
    /// optional value) is refused here as a wire position refuses one, and one
    /// whose type names the order it is walked in (docs/adr/0207, D6) is
    /// refused by name, at any depth.
    Schema,
    /// A field of a record member of an inductive document (docs/adr/0164,
    /// D1), a part of a tree whose map of children is the tree's: a member that
    /// holds a map stands in no wire position, which is judged where the
    /// member is used (D9), not where it is declared.
    Member,
}

/// The refusal of a map or a set in the type `written`, read from `attr` of
/// `node`, at a place that crosses the wire (docs/adr/0108, D7): a union's
/// tag, a text template's hole, a codec's entry, a test message's type, and
/// inside another type of an event schema's field (D13 item 2). No wire form
/// holds a map yet, so it is refused where it is declared, naming the
/// outermost one, before anything sizes or lowers the type.
fn refuse_map_on_the_wire(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    text: &str,
    written: &WrittenType,
) -> Result<(), Located<ForgeError>> {
    match written.keyed() {
        None => Ok(()),
        Some(keyed) => Err(located(
            node,
            doc_name,
            ValidationError::MapInWirePosition {
                element: element.to_string(),
                attr: attr.to_string(),
                value: type_as_written(node, attr, text),
                place: keyed.to_string(),
            },
        )),
    }
}

/// Read an event schema's field's `sce:type` through the one type grammar
/// (docs/adr/0086, section 1): its type, every bound inside it.
///
/// The outermost bound is the bracket, or its legacy synonym, `sce:max-size`
/// on a text or a byte string and `sce:max-count` on a list, with the
/// `sce:limit` beside it. Every text, byte string and list is bounded, the
/// field's own included (section 1.4). Every type of the grammar is a field's
/// type: a position that does not lower a composition yet refuses it where it
/// reads the schema (section 7.3), not here. A map and a set are the
/// exception, refused here at any depth in a wire position: no wire form holds
/// one yet (`validation/map-in-wire-position`, docs/adr/0108, D7). An event
/// schema's field may be a map or a set outermost (D13 item 2), and holds none
/// inside another type; the one it holds is walked in the order its keys were
/// put, and a field whose type names an order (docs/adr/0207, D6) is refused
/// by name (`generate/unsupported-feature`). A `sce:max-size`
/// beside a type with no length is handed back with the `sce:limit` beside
/// it, kept as the field's bound as it always was; its rule is the
/// validators'.
fn read_schema_value_type(
    data: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    text: &str,
    place: FieldPlace,
) -> Result<(ValueType, Option<u32>, Option<String>), Located<ForgeError>> {
    let written = read_written_type(
        data,
        doc_name,
        element,
        "sce:type",
        text,
        OptionalElems::Scalar,
    )?;
    let outermost_keyed = matches!(written, WrittenType::Map { .. } | WrittenType::Set { .. });
    match place {
        FieldPlace::Wire => {
            refuse_map_on_the_wire(data, doc_name, element, "sce:type", text, &written)?;
        }
        FieldPlace::Schema if !outermost_keyed => {
            refuse_map_on_the_wire(data, doc_name, element, "sce:type", text, &written)?;
        }
        // docs/adr/0207, D2 and D6: an order is a comparison judged where a
        // statechart's variable or an algorithm declares the type, and no
        // judge reads a schema's field for one, so the map or the set a field
        // holds is walked in the order its keys were put, and a field whose
        // type names an order at any depth is refused by name.
        FieldPlace::Schema => {
            if let Some(ordered) = written.ordered_map() {
                return Err(located(
                    data,
                    doc_name,
                    crate::forge::error::GenerateError::unsupported(format!(
                        "{element}: {}",
                        crate::forge::value_type::record_map_order_unheld(&ordered.to_string())
                    )),
                ));
            }
        }
        FieldPlace::Member => {}
    }
    let bound_attr = match written.outermost_bounded() {
        Some(WrittenType::List { .. }) => "max-count",
        _ => "max-size",
    };
    let legacy = match sce_attr(data, bound_attr) {
        None => None,
        Some(value) => {
            let attr = format!("sce:{bound_attr}");
            let (max, limit) = legacy_bound(data, doc_name, element, &attr, &value)?;
            Some(LegacyBound { max, attr, limit })
        }
    };
    let (written, unplaced) =
        fold_legacy_bound(data, doc_name, element, ("sce:type", text), written, legacy)?;
    let value_type = written.bounded().map_err(|refusal| {
        type_rule_refusal(data, doc_name, element, "sce:type", text, &refusal)
    })?;
    Ok(match unplaced {
        Some(legacy) => (value_type, Some(legacy.resolved()), legacy.limit),
        None => (value_type, None, None),
    })
}

/// Read a `sce-static` statechart variable's `sce:type` through the one type
/// grammar (docs/adr/0086, section 1): its type, its outermost bound inside
/// it, the bracket or its legacy synonym `sce:capacity` with the `sce:limit`
/// beside it. Every bound inside the type is stated; whether the outermost one
/// is, is judged where the variable's other rules are
/// (`enforce_static_datamodel`), and is checked again here. Every type of the
/// language is read and judged (docs/adr/0086, section 6); a composition no
/// backend lowers yet is refused by name where the machine is generated
/// ([`crate::forge::event_schema_check::check_composed_uses`]).
pub(crate) fn read_static_variable_type(
    data: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    text: &str,
) -> Result<AlgorithmValueType, Located<ForgeError>> {
    // docs/adr/0206, D2: a statechart's own variable is the one place a bound
    // may name an open value; the statechart binds each to its range once its
    // variables are read.
    let written = read_written_type_by(
        data,
        doc_name,
        element,
        "sce:type",
        text,
        OptionalElems::OrRecord,
        WrittenType::read_admitting_open,
    )?;
    // `sce:capacity` is the synonym only where the type has a length to bound;
    // anywhere else it is refused where the variable's rules are.
    let capacity = written
        .outermost_bounded()
        .and(crate::sce_attr::read(data, "capacity"));
    let legacy = match capacity {
        None => None,
        Some(value) => {
            let (max, limit) = legacy_bound(data, doc_name, element, "sce:capacity", value)?;
            Some(LegacyBound {
                max,
                attr: "sce:capacity".into(),
                limit,
            })
        }
    };
    let (written, _) =
        fold_legacy_bound(data, doc_name, element, ("sce:type", text), written, legacy)?;
    if let Err(refusal) = written.clone().bounded() {
        return Err(type_rule_refusal(
            data, doc_name, element, "sce:type", text, &refusal,
        ));
    }
    // A variable starts empty and is filled an element at a time, so its own
    // type states no lower count (docs/adr/0086, section 15.7).
    if let Some(refusal) = written.lower_count_inside() {
        return Err(type_rule_refusal(
            data, doc_name, element, "sce:type", text, &refusal,
        ));
    }
    Ok(written)
}

/// Which of an algorithm's slots a type is read for (docs/adr/0086, section 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AlgorithmSlot {
    /// A parameter: a view of its argument, which holds the argument's bound.
    /// Its outermost type may state the most the argument holds
    /// (docs/adr/0192, D3) or none; every bound inside it is stated.
    Parameter,
    /// A return or a local, which holds its value: every text, byte string and
    /// list states its bound, the outermost in its bracket or in `legacy`, the
    /// attribute that stated it before the type held bounds.
    Held { legacy: &'static str },
}

/// Read an algorithm's parameter, return or local `type=` through the one
/// type grammar (docs/adr/0086, section 1): its type and its outermost bound.
/// Every bound inside the type is stated. A held slot's outermost text or byte
/// string that states no bound is refused at the type, naming it (section 1.4);
/// a buffer's missing bound is the position's to refuse, naming the attribute
/// its rule has always named. A composition no algorithm lowers yet is refused
/// by name.
fn read_algorithm_slot_type(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    text: &str,
    slot: AlgorithmSlot,
) -> Result<(AlgorithmValueType, Option<Bound>), Located<ForgeError>> {
    let legacy = match slot {
        AlgorithmSlot::Parameter => None,
        AlgorithmSlot::Held { legacy } => Some(legacy),
    };
    let written = read_written_type(
        node,
        doc_name,
        element,
        "type",
        text,
        OptionalElems::OrRecord,
    )?;
    // The attribute is a synonym only where the type has a length to bound;
    // anywhere else it is left to the position's own rule of where it stands.
    let legacy = match (legacy, written.outermost_bounded()) {
        (Some(attr), Some(_)) => read_unsigned_written(
            node,
            doc_name,
            element,
            (attr, false),
            UnsignedInt::Positive,
        )?
        .map(|max| LegacyBound {
            attr: attr.to_string(),
            max,
            limit: sce_attr(node, "limit").map(|name| name.trim().to_string()),
        }),
        _ => None,
    };
    let (written, _) = fold_legacy_bound(node, doc_name, element, ("type", text), written, legacy)?;
    if let Some(refusal) = written.unbounded_inside() {
        return Err(type_rule_refusal(
            node, doc_name, element, "type", text, &refusal,
        ));
    }
    // A slot starts empty, or views its argument, and is filled an element at
    // a time: its own type states no lower count (docs/adr/0086, section 15.7).
    if let Some(refusal) = written.lower_count_inside() {
        return Err(type_rule_refusal(
            node, doc_name, element, "type", text, &refusal,
        ));
    }
    // A union is held whole (docs/adr/0092, Landing order step 5); a backend
    // that does not lower one refuses it by name where it renders the
    // algorithm, and no backend holds one inside another type yet. A list of
    // enum values is refused the same way by a backend that lowers none.
    // A parameter holds a list of texts besides what every slot of an
    // algorithm holds (docs/adr/0223, D6).
    match slot {
        AlgorithmSlot::Parameter => written.parameter_view(),
        AlgorithmSlot::Held { .. } => written.algorithm_view(),
    }
    .map_err(|composition| {
        composition_refusal(node, doc_name, element, "an algorithm", &composition)
    })?;
    // docs/adr/0207, D2 and D6: the comparison the type of a map or a set
    // names as its order is the algorithm's own import, which is read after
    // the document is: the order is judged where the imports are
    // ([`crate::forge::map_order::check_algorithm`]).
    // The bound stays in the type (docs/adr/0086, section 1.2); it is handed
    // back beside it for the position's own rules of where one stands.
    let bound = written.stated_outer_bound().cloned();
    let sce_type = written;
    // A held text or byte string has a length, and the build sizes the value
    // held by it: one that states no bound is no type of the language. A buffer
    // (`bytes`, `list<T>`) is the exception only in the code its refusal carries.
    if let (AlgorithmSlot::Held { .. }, None, false) = (slot, &bound, sce_type.is_append_buffer()) {
        if let Some(outer) = sce_type.outermost_bounded() {
            return Err(type_rule_refusal(
                node,
                doc_name,
                element,
                "type",
                text,
                &TypeRefusal::Unbounded {
                    place: outer.to_string(),
                },
            ));
        }
    }
    Ok((sce_type, bound))
}

/// `node`'s unprefixed attribute `attr`, whose decoded value is `decoded`,
/// as the document spells it — for a record's `actual`, which
/// SCE_ERROR_CONTRACT.md §2.1 defines as the value "as the document spells
/// it" and §3.1.1 has a consumer find on the record's line. A `list<T>`
/// type is the case that makes the two differ: it is written
/// `list&lt;int64&gt;`, and the decoded `list<int64>` occurs on no line of
/// the document. `decoded` itself when the spelling cannot be read back.
fn value_as_written(node: &roxmltree::Node, attr: &str, decoded: &str) -> String {
    AttributeSpelling::of(node, None, attr)
        .and_then(|spelling| {
            spelling
                .locate(0..decoded.len())
                .map(|written| written.text.to_string())
        })
        .unwrap_or_else(|| decoded.to_string())
}

/// Every SCE-namespace attribute name this tree reads.
///
/// ⚠ WHY A LIST EXISTS AT ALL. This parser looks attributes up BY NAME
/// (`sce_attr` above), so an attribute nobody looks for is not unused —
/// it is INVISIBLE. Measured 2026-09-18, before this list:
/// `sce:totallyMadeUpAttribute` generated with exit 0, and the
/// conformance fixture `crossfile_filter_transform.scxml` carried
/// `sce:pre-transform="tempConvert(rawSensor)"` — with a comment telling
/// the reader the transform was applied — while nothing read it and the
/// filter smoothed the raw input. A misspelling behaves identically:
/// `sce:directon="out"` leaves the field at its default in silence.
///
/// ⚠⚠ HOW IT WAS BUILT, AND HOW TO REBUILD IT. Measured, not recalled:
/// the union of (a) every name the sources look up, across `sce_attr`
/// and the namespace-tuple form, and (b) every name that appears on a
/// real element of a committed `.scxml`. (b) is parsed, never grepped —
/// a first attempt regexed the text and counted `sce:terminate-on` out
/// of a fixture's COMMENT, which is not markup and is not read by
/// anything. The union errs wide on purpose: too narrow refuses a valid
/// document, too wide only weakens the check.
///
/// ⚠⚠ THAT DERIVATION HAS A THIRD SOURCE AND THE FIRST CUT MISSED IT:
/// documents a TEST SYNTHESISES at runtime are in neither (a) nor (b),
/// because they are neither read by the sources nor committed as files.
/// Measured 2026-09-18 — `sce:codec-id` is used at 79 sites inside
/// `forge_conformance.rs`, appears in no `.scxml` and is read by no
/// source, and adding this check therefore turned 29 conformance cases
/// red. Anyone re-deriving this roster must sweep the test sources for
/// `sce:` markup too, not only the tree's own documents.
///
/// ⚠⚠⚠ AND THE RED WAS INVISIBLE FOR A WHILE. `cargo test` stops at the
/// first failing TARGET, so an unrelated failure in `b9_drift_detection`
/// meant `forge_conformance` never ran and the suite reported one
/// failure rather than thirty. A green-looking run is not evidence that
/// the targets after the first red one were measured.
///
/// ⚠⚠⚠ THIS IS A NAME CHECK, NOT A PLACEMENT CHECK. It answers "is this
/// a name the tree knows", not "is this name legal on this element". A
/// valid name on the wrong element passes here — and, on a W3C element,
/// is refused when the parse ends by the placement rule, which derives
/// what each element takes from the parser's own reads
/// (`crate::read_ledger`, since 2026-09-28). This roster still answers
/// first, for the near-miss suggestions a placement rule cannot give.
const KNOWN_SCE_ATTRS: &[&str] = &[
    "addr",
    "alpha",
    // `assumed*` is the non-blocking half of the marker pair; see
    // `provenance::MarkerKind` for why the two kinds are distinct.
    "assumed",
    "assumed-candidates",
    "assumed-reason",
    "bit-offset",
    "bit-size",
    "byte",
    "capacity",
    // The format a CBOR or content-line codec document is written in, on its
    // root: the only one read is `2`, and a document in format 1 is refused with
    // its rewrite (docs/adr/0055, section 8; `forge::codec_format`).
    "codec-format",
    // A content-line codec names its component on the root (SCE_FORGE.md §4.6.4).
    "component",
    // ⚠ `codec-id` left this roster on 2026-09-28. It was read by NOTHING
    // and was kept because "a name that is merely unread costs the check
    // nothing" — but it did cost: 79 conformance documents carried a
    // declaration that meant nothing, and the reader of each believed it
    // named the codec. The placement rule (`crate::read_ledger`) refuses
    // an unread `sce:` attribute on a W3C element, so the sites were
    // removed rather than excused.
    "compute-at",
    // The test configuration a `test-case` names on its root
    // (docs/SCE_TEST_PROFILE.md §11.7).
    "configuration",
    "default",
    // The answering half of the value-space coverage report — the
    // variants an author says reach the default on purpose. Named
    // rather than boolean so it expires when the value space grows;
    // see `forge::model::ForgeField::default_covers`.
    "default-covers",
    "default-endian",
    "direction",
    "dma-burst-align",
    // A tensor graph's input or output: its TOSA data type, and its static shape
    // beside it (docs/adr/0177, D5; `forge::parser::tensor_graph`).
    "dtype",
    // A codec's statement that its encode can refuse a value (SCE_FORGE.md
    // §4.6, docs/adr/0065).
    "encode-may-fail",
    // A codec's wire layout, and a CBOR entry's map key (SCE_FORGE.md §4.6).
    "encoding",
    "endian",
    "enter",
    "event-domain",
    "event-name",
    "exhaustive",
    "filter",
    // The one value every frame holds in a whole field (docs/adr/0100 §3); a
    // flag states its own as `fixed=`, outside the namespace.
    "fixed",
    // How often a frame of a codec is exchanged (docs/adr/0137, amendment of
    // 2026-12-13; `parse_frequency`).
    "frequency",
    // A field's value before anything has written it — read by the store
    // `retain` names, or by `previous(<field>)`; see `parse_retention_attrs`.
    "initial",
    // ⚠ `input` left this roster on 2026-09-22 with the inline dialect
    // that was its only reader. `sce:input-type`, the attribute beside
    // it in the schema and in SCE_FORGE.md's example, was never ON the
    // roster — so a document following that example was refused as an
    // unknown `sce:` attribute, which is how long a second grammar can
    // sit in a spec without anyone writing it.
    "interpolation",
    "key",
    "kind",
    "leave",
    "length",
    "length-arith",
    "length-field",
    "length-from",
    // Names the bound a `capacity`, a `returns-max-size` or a field's `max-size` is, so
    // that a build can give it another number than the one written (`crate::limits`).
    "limit",
    // The most lines of a repeated property a content-line codec holds, beside
    // `repeated`.
    "max-count",
    "max-delta",
    "max-iter",
    "max-size",
    // The most values one line of a content-line codec entry holds, when it has a
    // `sce:separator` (docs/adr/0014).
    "max-values",
    "monitor",
    "offset",
    "on-enter",
    "on-leave",
    "on-miss",
    // The revision of an event schema that widened an optional field from the
    // type its present value is (docs/adr/0055, section 6;
    // `read_optional_since`, `forge::schema_revision`).
    "optional-since",
    "out-of-bounds",
    // A content-line codec entry that is a parameter of a property.
    "param",
    "payload",
    "plausibility",
    "present-if",
    // A content-line codec entry's property name (SCE_FORGE.md §4.6.4).
    "property",
    "provenance",
    "quantity",
    "range-max",
    "range-min",
    // A content-line property that may occur on several lines, whose bound, where
    // the protocol states one, is `max-count` (docs/adr/0077 §7).
    "repeated",
    "req",
    // A codec entry the decode refuses a map or component without, in format 1
    // of a CBOR or content-line codec (SCE_FORGE.md §4.6). Not part of format 2,
    // where the type says it; it stays on the roster so that a document in
    // format 2 that writes one is refused by the rule that names the two
    // spellings of what it meant, and not as an unknown name.
    "required",
    "response-max-size",
    // `retain` names the store a field's value outlives the program in.
    // The label is OPAQUE — SCE compares it for equality and never
    // interprets it, so one domain's vocabulary stays out of a general
    // tool. See the Retention section of `forge::model`.
    "retain",
    "returns-max-size",
    // Which revision of an event schema or an enum a document is (its root),
    // and which revision added a field (an event schema's `<data>`) or a
    // variant (an enum's `<sce:variant>`); with `default`, what lets a schema
    // grow without refusing an older delivery, and an enum grow without
    // parting two builds (`parse_event_schema`, `parse_enum`,
    // `forge::schema_revision`, docs/adr/0044).
    "revision",
    "sample-interval",
    "scale",
    // How a field of an event schema is redacted where a record of it is written
    // to a durable log (docs/adr/0109, D14; `read_sensitivity`).
    "sensitivity",
    // The character that cuts the value of one line of a content-line codec entry
    // into a list (docs/adr/0014).
    "separator",
    "service",
    "shape",
    "since",
    "strict-variants",
    "subfunc",
    // The text a content-line codec writes and reads for an enum variant
    // (docs/adr/0015).
    "text",
    // The TOSA profile a tensor graph is of, on its root (docs/adr/0177, D2).
    "tosa-profile",
    // Whether a text hole of a text template is the program's own or came from
    // outside it, which the fence marks (docs/adr/0087, section 3.1).
    "trust",
    "type",
    "underlying-type",
    "unhandled",
    "unit",
    "unresolved",
    "unresolved-candidates",
    "unresolved-reason",
    // The field of an event schema that says when a fact of the schema holds from
    // in the world, the valid time of an entry of the event journal
    // (docs/adr/0114, D5; `read_valid_time`).
    "valid-time",
    // `sce:value="text"`: a content-line string that is an RFC 5545 TEXT.
    "value",
    "window",
];

/// Names whose SUFFIX the author chooses, so no literal list can hold
/// them. `sce:axis-<input id>` names an interpolation breakpoint vector
/// after the input it indexes, and the parser builds the lookup key with
/// `format!("axis-{}", inp.id)` — a document with an input called
/// `pressure` writes `sce:axis-pressure`, which no fixed list anticipates.
const KNOWN_SCE_ATTR_PREFIXES: &[&str] = &["axis-"];

// Edit distance, used only to turn a refusal into a suggestion — the one
// metric in `crate::near_miss`; the ≤3-and-take-4 selection below is this
// refusal's own.
use crate::near_miss::edit_distance;

/// Refuse any SCE-namespace attribute the tree does not read.
///
/// One walk over the parsed document rather than a check at each of the
/// sixty-odd read sites. The read sites would be the stricter design —
/// they know which names belong on which element — but they also go
/// stale one kind at a time, and this check must not be the thing that
/// silently stops covering a kind added tomorrow.
pub fn reject_unknown_sce_attrs(content: &str, doc_name: &str) -> Result<(), Located<ForgeError>> {
    let doc = roxmltree::Document::parse(content)
        .map_err(|e| Located::new(XmlError::from_roxmltree(&e).into(), doc_name, None, None))?;
    reject_unknown_sce_attrs_below(&doc.root_element(), doc_name)
}

/// The same walk, from a node that is already parsed.
///
/// An inline kind is a forge document whose root is a `<data>` element
/// inside a statechart, so it reaches this check with a node rather than
/// a file — and the statechart around it carries the other `sce:`
/// vocabulary (`sce:req`, the datamodel families), which this list does
/// not describe. Walking from the element is what keeps the forge rule
/// on forge content.
pub fn reject_unknown_sce_attrs_below(
    root: &roxmltree::Node,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    for node in root.descendants().filter(|n| n.is_element()) {
        for attr in node.attributes() {
            if attr.namespace() != Some(SCE_NAMESPACE) {
                continue;
            }
            let name = attr.name();
            if KNOWN_SCE_ATTRS.contains(&name)
                || KNOWN_SCE_ATTR_PREFIXES.iter().any(|p| name.starts_with(p))
            {
                continue;
            }
            // Suggestions, nearest first — a refusal that lists all
            // fifty-odd names answers nothing.
            let mut near: Vec<(usize, &str)> = KNOWN_SCE_ATTRS
                .iter()
                .map(|k| (edit_distance(name, k), *k))
                .filter(|(d, _)| *d <= 3)
                .collect();
            near.sort();
            return Err(unknown_sce_attr(
                &node,
                doc_name,
                name,
                near.into_iter().take(4).map(|(_, k)| k),
            ));
        }
    }
    Ok(())
}

/// The prefix `node`'s document binds to the SCE namespace, so a name this
/// parser proposes is spelled the way the document spells its own.
fn sce_prefix_of<'a>(node: &roxmltree::Node<'a, '_>) -> &'a str {
    node.lookup_prefix(SCE_NAMESPACE).unwrap_or("sce")
}

/// The refusal of an SCE-namespace attribute nothing reads, located at its
/// element, with `known` — local names — offered as replacements. Both the
/// offending name and each suggestion carry the document's SCE prefix.
fn unknown_sce_attr<'k>(
    node: &roxmltree::Node,
    doc_name: &str,
    name: &str,
    known: impl Iterator<Item = &'k str>,
) -> Located<ForgeError> {
    let prefix = sce_prefix_of(node);
    located(
        node,
        doc_name,
        ValidationError::UnknownSceAttribute {
            element: format!("<{}>", node.tag_name().name()),
            attr: format!("{prefix}:{name}"),
            known: known.map(|k| format!("{prefix}:{k}")).collect(),
        },
    )
}

/// Parse `<sce:entry key="..." value="..."/>` children from a node.
///
/// Takes `doc_name` so each raise can anchor at the offending
/// `<sce:entry>` child rather than at the calling `<data>` parent —
/// the difference a consumer sees as "row 12 of the lookup table" vs.
/// "somewhere in the datamodel".
///
/// Duplicate-key detection runs here (with the entry node still in
/// scope) rather than in the caller — both miss policies require
/// distinct keys to make the lookup deterministic, and anchoring
/// the diagnostic at the duplicating entry beats anchoring at the
/// surrounding `<datamodel>`.
fn parse_sce_entries(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<LookupEntry>, Located<ForgeError>> {
    let mut entries = Vec::new();
    let mut seen_keys = std::collections::BTreeSet::new();
    read_ledger::asked(node, "entry");
    for child in node.children().filter(|n| n.is_element()) {
        if child.tag_name().name() == "entry" && child.tag_name().namespace() == Some(SCE_NAMESPACE)
        {
            read_ledger::taken(&child);
            let key = child
                .attribute("key")
                .ok_or_else(|| {
                    located(
                        &child,
                        doc_name,
                        ValidationError::MissingAttribute {
                            element: "<sce:entry>".into(),
                            attr: "key".into(),
                        },
                    )
                })?
                .to_string();
            let value = child
                .attribute("value")
                .ok_or_else(|| {
                    located(
                        &child,
                        doc_name,
                        ValidationError::MissingAttribute {
                            element: "<sce:entry>".into(),
                            attr: "value".into(),
                        },
                    )
                })?
                .to_string();
            if !seen_keys.insert(key.clone()) {
                return Err(located(
                    &child,
                    doc_name,
                    ValidationError::DuplicateId {
                        kind: ForgeKind::Lookup,
                        what: "key".into(),
                        id: key,
                    },
                ));
            }
            // Row G3: the row's own requirement claim, read through the
            // one reader both families share so the duplicate rule and
            // the token split cannot differ between them.
            let requirements = crate::parser::collect_sce_req(
                &child,
                || format!("<sce:entry key=\"{key}\">"),
                doc_name,
            )?;
            entries.push(LookupEntry {
                key,
                value,
                requirements,
            });
        }
    }
    Ok(entries)
}

/// Parse a typed forge field from a `<data>` element.
///
/// `doc_name` is threaded through so the helper can raise
/// `Located<ForgeError>` itself — keeps the call-site wrap-plumbing
/// uniform with every other kind parser instead of scattering
/// `.map_err(|e| located(&data, label.diagnostic_label, e))?` across the module.
fn parse_forge_field(
    data: &roxmltree::Node,
    doc_name: &str,
) -> Result<ForgeField, Located<ForgeError>> {
    let (id, type_str) = field_id_and_type(data, doc_name)?;
    let sce_type = read_type_attr(
        data,
        doc_name,
        TypeGrammar::ScalarOrEnumRef,
        format!("field '{id}'"),
        "sce:type",
        &type_str,
    )?;
    let present = sce_type.clone();
    // Bounded-bytes contract: an optional cap on a bytes-typed slot. Parsed for
    // every field; the validator pass decides whether to flag it on a non-bytes
    // field.
    //
    // `sce:limit` beside it names the bound for the deployment (`crate::limits`):
    // the number a build gives the name replaces the one written. Read only beside
    // a `sce:max-size`, as a statechart reads it only beside a capacity: one
    // written alone names no bound and is left unread, which the read ledger
    // refuses.
    //
    // `sce:max-size="name=N"` names it in the attribute itself, as every bound
    // attribute may (docs/adr/0077, section 8), and is read as the pair is.
    let written_size = sce_attr(data, "max-size");
    let (max_size, limit) = match named_bound(
        data,
        doc_name,
        &format!("field '{id}'"),
        "sce:max-size",
        written_size.as_deref(),
    )? {
        Some(named) => held_bound(named),
        None => {
            let max_size =
                written_size.as_deref().and_then(parse_int).map(|written| {
                    match sce_attr(data, "limit") {
                        Some(name) => crate::limits::resolve(name.trim(), written),
                        None => written,
                    }
                });
            // The name itself, kept beside the bound it names, so the generated
            // code names the bound and a statechart reads it by name
            // (docs/adr/0050).
            let limit =
                max_size.and_then(|_| sce_attr(data, "limit").map(|name| name.trim().to_string()));
            (max_size, limit)
        }
    };
    parse_field_body(
        data,
        doc_name,
        id,
        sce_type,
        Some(&present),
        max_size,
        limit,
    )
}

/// Parse a field of an event schema from a `<data>` element: what
/// [`parse_forge_field`] reads, typed through the one type grammar
/// ([`read_schema_value_type`], docs/adr/0086), so the field may be optional
/// (docs/adr/0055) and its bound is written in its type.
///
/// An optional field declares no `sce:quantity`: a quantity scales a number
/// every value of the field holds, and a value of an optional field may be
/// absent, so a field that would be both is refused on the attribute. A field
/// whose type is a composition (a list, a record, an optional over either)
/// holds no one value a quantity scales or a retained initial value states, so
/// it declares none of those attributes either.
fn parse_schema_field(
    data: &roxmltree::Node,
    doc_name: &str,
    place: FieldPlace,
) -> Result<SchemaField, Located<ForgeError>> {
    let (id, type_str) = field_id_and_type(data, doc_name)?;
    let (sce_type, max_size, limit) =
        read_schema_value_type(data, doc_name, &format!("field '{id}'"), &type_str, place)?;
    // docs/adr/0162, D1: a decimal is one value, whose quantity is read with
    // its own rules ([`read_decimal_quantity`]).
    let decimal_quantity = if matches!(sce_type, ValueType::Decimal(_)) {
        Some(read_decimal_quantity(data, doc_name, &id, &type_str)?)
    } else {
        None
    };
    let present = match sce_type.entry() {
        Ok((entry, _)) => Some(entry.present_type().clone()),
        Err(_) if decimal_quantity.is_some() => None,
        Err(_) => {
            let one_value = ["quantity", "scale", "offset", "retain", "initial"];
            if let Some((attr, value)) = one_value
                .iter()
                .find_map(|attr| sce_attr(data, attr).map(|value| (*attr, value)))
            {
                return Err(located(
                    data,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: format!("field '{id}'"),
                        attr: format!("sce:{attr}"),
                        value,
                        rule: format!(
                            "a field that holds one value — `{type_str}` is a list, a record \
                             or an optional one, which holds no one value a quantity scales \
                             or an initial value states"
                        ),
                    },
                ));
            }
            None
        }
    };
    if let (ValueType::Optional { .. }, Some(quantity)) = (&sce_type, sce_attr(data, "quantity")) {
        return Err(located(
            data,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("field '{id}'"),
                attr: "sce:quantity".into(),
                value: quantity,
                rule: "a field whose value is a number every value holds — an optional field \
                       (docs/adr/0055) may hold no value, and a quantity scales one"
                    .into(),
            },
        ));
    }
    let mut field = parse_field_body(
        data,
        doc_name,
        id,
        sce_type,
        present.as_ref(),
        max_size,
        limit,
    )?;
    if let Some(quantity) = decimal_quantity {
        field.quantity = quantity;
    }
    Ok(field)
}

/// The physical quantity of a field of a decimal type, `type_str` as written
/// (docs/adr/0162, D1): its unit alone, from `sce:quantity`, so the unit checks
/// hold of it as of any number. `sce:scale` and `sce:offset` are refused: a
/// decimal holds its scale in its type, and the physical value they declare is
/// computed in binary64, which would round what the type holds exactly. A
/// retained initial value (`sce:retain`, `sce:initial`) is refused until a
/// decimal's literal is read, with its expressions (that record's order of
/// work).
fn read_decimal_quantity(
    data: &roxmltree::Node,
    doc_name: &str,
    id: &str,
    type_str: &str,
) -> Result<Option<crate::forge::quantity::Quantity>, Located<ForgeError>> {
    use crate::forge::quantity::{Quantity, Rational, UnitTag};

    let refused = |attr: &str, value: String, rule: String| {
        Err(located(
            data,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: format!("field '{id}'"),
                attr: format!("sce:{attr}"),
                value,
                rule,
            },
        ))
    };
    for attr in ["scale", "offset"] {
        if let Some(value) = sce_attr(data, attr) {
            return refused(
                attr,
                value,
                format!(
                    "no conversion factor on `{type_str}`: a decimal holds its scale in its \
                     type, and `sce:scale` and `sce:offset` declare a physical value computed in \
                     binary64, which would round what the type holds exactly; a decimal takes \
                     `sce:quantity` alone (docs/adr/0162, D1)"
                ),
            );
        }
    }
    for attr in ["retain", "initial"] {
        if let Some(value) = sce_attr(data, attr) {
            return refused(
                attr,
                value,
                format!(
                    "no retained initial value on `{type_str}` yet: a decimal's initial value is \
                     read from its literal, which lands with its expressions ({})",
                    crate::forge::value_type::DECIMAL_LANDING
                ),
            );
        }
    }
    let Some(unit) = sce_attr(data, "quantity") else {
        return Ok(None);
    };
    if unit.trim().is_empty() {
        return refused(
            "quantity",
            unit,
            "non-empty unit name (e.g. `celsius`, `s`, `m/s^2`)".to_string(),
        );
    }
    Ok(Some(Quantity {
        scale: Rational::one(),
        offset: Rational::zero(),
        unit: UnitTag::intern(unit.trim()),
    }))
}

/// A field's `id` and its `sce:type` as written, each refused by name when
/// the `<data>` leaves it out.
fn field_id_and_type(
    data: &roxmltree::Node,
    doc_name: &str,
) -> Result<(String, String), Located<ForgeError>> {
    let id = data
        .attribute("id")
        .ok_or_else(|| {
            located(
                data,
                doc_name,
                ValidationError::MissingAttribute {
                    element: "Forge <data> field".into(),
                    attr: "id".into(),
                },
            )
        })?
        .to_string();

    // SCE_FORGE.md §3.3 defines `sce:unit` as documentation only, with no
    // codegen effect — a unit the build checks is `sce:quantity`, read by
    // `parse_quantity_attrs`. Left unread on purpose, which is not the same
    // as unread (`crate::sce_attr`).
    crate::sce_attr::acknowledge(
        data,
        "unit",
        "documentation only per SCE_FORGE.md §3.3; sce:quantity is the checked unit",
    );

    let type_str = sce_attr(data, "type").ok_or_else(|| {
        located(
            data,
            doc_name,
            ValidationError::MissingAttribute {
                element: format!("Field '{id}'"),
                attr: "sce:type".into(),
            },
        )
    })?;
    Ok((id, type_str))
}

/// Everything a field declares besides its id, its type and its bound, read the
/// same for every kind. `present` is the type a present value of the field is —
/// the declared type itself for every kind but an event schema's optional field —
/// which the quantity and the retained initial value are judged against; `None`
/// for an event schema's field whose type is a composition, which holds no one
/// value and whose caller has refused those attributes on it.
/// `max_size` and `limit` are a bound beside the type as its kind reads it: an
/// event schema's legacy `sce:max-size` on a type with no length (its bounds are
/// in its type, docs/adr/0086), every other kind's `sce:max-size`.
fn parse_field_body<T>(
    data: &roxmltree::Node,
    doc_name: &str,
    id: String,
    sce_type: T,
    present: Option<&SceType>,
    max_size: Option<u32>,
    limit: Option<String>,
) -> Result<ForgeField<T>, Located<ForgeError>> {
    let dir_str = sce_attr(data, "direction").ok_or_else(|| {
        located(
            data,
            doc_name,
            ValidationError::MissingAttribute {
                element: format!("Field '{id}'"),
                attr: "sce:direction".into(),
            },
        )
    })?;
    let direction = Direction::from_attr(&dir_str).ok_or_else(|| {
        located(
            data,
            doc_name,
            ValidationError::InvalidAttribute {
                element: format!("field '{id}'"),
                attr: "sce:direction".into(),
                value: dir_str.clone(),
                allowed: vec!["in".into(), "out".into(), "internal".into()],
            },
        )
    })?;

    let expr = data.attribute("expr").map(|s| s.to_string());
    let expr_spelling = AttributeSpelling::of(data, None, "expr");
    let quantity = match present {
        Some(present) => parse_quantity_attrs(data, doc_name, &format!("field '{id}'"), present)?,
        None => None,
    };

    // Whitespace-separated, like every other list-valued SCE attribute
    // in the tree (`sce:req`, `sce:unresolved-candidates`) — one
    // spelling for "several names in one attribute" rather than a
    // second, comma-shaped one.
    //
    // ⚠ Parsed for EVERY field, and checked for none of them here. What
    // makes a claim true depends on the document's expressions and on an
    // imported enum's variants, neither of which this function has;
    // `forge::coverage::check` owns the whole relation so the covered
    // and uncovered sets are computed in exactly one place.
    let default_covers = sce_attr(data, "default-covers")
        .map(|s| s.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default();

    let (retain, initial) = match present {
        Some(present) => parse_retention_attrs(data, doc_name, &format!("field '{id}'"), present)?,
        None => (None, None),
    };
    let initial_spelling = AttributeSpelling::of(data, Some(SCE_NAMESPACE), "initial");

    Ok(ForgeField {
        id,
        sce_type,
        direction,
        expr,
        expr_spelling,
        // Nothing has assembled the text yet; a later pass that does
        // records where its pieces were written.
        expr_splices: None,
        quantity,
        max_size,
        limit,
        default_covers,
        retain,
        initial,
        initial_spelling,
        // A revision is an event schema's alone: `parse_event_schema` reads
        // `sce:since` and `sce:default` for its own fields, and on a field of
        // any other kind they are left unread and refused as such.
        since: None,
        optional_since: None,
        default: None,
        default_spelling: None,
        // A mark is an event schema's field's alone: `parse_event_schema` reads
        // `sce:sensitivity` for its own fields (docs/adr/0109, D14).
        sensitivity: None,
        valid_time: false,
        line: Some(row_of(data)),
    })
}

/// Retention surface — parse the `sce:retain` / `sce:initial` pair.
///
/// ⚠ A retained field with no initial value is refused HERE: it is
/// undefined on the first run, before anything has ever been stored, and
/// nothing else about the document can change that.
///
/// ⚠⚠ An initial value with no retention is NOT refused here, and that is
/// deliberate. Whether it is an orphan depends on whether anything reads
/// the field's value from before it was first written — a store does, and
/// so does `previous(<field>)` in a transform's expression — and this
/// parse has not read the expressions. The relation is decided in one
/// place that has, [`crate::forge::retention::check`], exactly as
/// `sce:default-covers` is parsed here and judged by `forge::coverage`.
///
/// Reuses `validation/attribute-rule-violated` rather than minting codes,
/// exactly as [`parse_quantity_attrs`] does for the same orphan shape one
/// screen below. The rule names the missing partner, which is the whole
/// repair.
///
/// The SCOPE is not validated here or anywhere: it is an opaque label
/// (see the Retention section of [`crate::forge::model`]). What IS
/// checked — that `initial` names a value the field's type can hold —
/// needs the imported enum's variants, so it lives in
/// [`crate::forge::retention::check`] rather than in this parse.
///
/// ⚠ A `string` or `bytes` field's initial value is its TEXT: an empty one
/// is the empty value, which is how a latch that shows nothing yet starts,
/// and surrounding spaces are part of it. Every other type's is a literal,
/// for which empty means "not written" and spaces mean nothing.
///
/// Returns `(sce:retain, sce:initial)`: the scope trimmed, the initial value
/// trimmed unless it is text.
fn parse_retention_attrs(
    node: &roxmltree::Node,
    doc_name: &str,
    owner_label: &str,
    sce_type: &SceType,
) -> Result<(Option<String>, Option<String>), Located<ForgeError>> {
    let scope = sce_attr(node, "retain");
    let is_text = matches!(sce_type, SceType::String | SceType::Bytes);
    let initial = sce_attr(node, "initial").map(|i| if is_text { i } else { i.trim().to_string() });
    let orphan = |attr: &str, value: String, rule: &str| {
        Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: owner_label.to_string(),
                attr: attr.into(),
                value,
                rule: rule.into(),
            },
        ))
    };
    match (scope, initial) {
        (None, None) => Ok((None, None)),
        (Some(s), None) => orphan(
            "sce:retain",
            s,
            "a retained field also needs `sce:initial=\"<value>\"` on the same element — \
             without it the field has no value on the first run, before anything has been stored",
        ),
        (None, Some(i)) => {
            if i.is_empty() && !is_text {
                return orphan("sce:initial", i, "a non-empty value");
            }
            Ok((None, Some(i)))
        }
        (Some(s), Some(i)) => {
            if s.trim().is_empty() {
                return orphan("sce:retain", s, "a non-empty scope label");
            }
            if i.is_empty() && !is_text {
                return orphan("sce:initial", i, "a non-empty value");
            }
            Ok((Some(s.trim().to_string()), Some(i)))
        }
    }
}

/// Physical-quantity surface — parse the `sce:quantity` /
/// `sce:scale` / `sce:offset` attribute trio.
///
/// Returns `Ok(None)` when no attribute is present; returns `Ok(Some(q))`
/// when at least `sce:quantity` is set. Rejects the four malformed
/// combinations:
///
/// 1. `sce:scale` or `sce:offset` without `sce:quantity` — orphan
///    conversion factor (no unit to anchor against).
/// 2. Empty `sce:quantity` string — a unit name is required.
/// 3. Malformed `sce:scale` / `sce:offset` rational text.
/// 4. `sce:scale` parses to zero (raw value never influences the
///    physical reading, so the annotation has no observable effect).
fn parse_quantity_attrs(
    node: &roxmltree::Node,
    doc_name: &str,
    owner_label: &str,
    ty: &SceType,
) -> Result<Option<crate::forge::quantity::Quantity>, Located<ForgeError>> {
    use crate::forge::quantity::{Quantity, Rational, UnitTag};

    let unit_attr = sce_attr(node, "quantity");
    let scale_attr = sce_attr(node, "scale");
    let offset_attr = sce_attr(node, "offset");

    if unit_attr.is_none() && scale_attr.is_none() && offset_attr.is_none() {
        return Ok(None);
    }

    let unit_str = match unit_attr {
        Some(s) => s,
        None => {
            // Decide which orphan attribute is the proximate culprit;
            // prefer scale's diagnostic when both are present (alphabetical
            // — deterministic so the diagnostic text is stable).
            let orphan = if scale_attr.is_some() {
                "sce:scale"
            } else {
                "sce:offset"
            };
            return Err(located(
                node,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: owner_label.to_string(),
                    attr: orphan.into(),
                    value: scale_attr.or(offset_attr).unwrap_or_default(),
                    rule: "physical-quantity conversion factor requires `sce:quantity=\"<unit>\"` on the same element"
                        .into(),
                },
            ));
        }
    };
    if unit_str.trim().is_empty() {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: owner_label.to_string(),
                attr: "sce:quantity".into(),
                value: unit_str,
                rule: "non-empty unit name (e.g. `celsius`, `s`, `m/s^2`)".into(),
            },
        ));
    }
    // A unit annotates a number. ⚠ Inference used to keep a non-numeric
    // field's raw type and move on, beside a comment saying validation
    // refused this earlier — no stage did, so `sce:quantity="celsius"`
    // on a `bool` or a `string` generated with exit 0.
    if !ty.is_numeric() {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: owner_label.to_string(),
                attr: "sce:quantity".into(),
                value: unit_str,
                rule: format!(
                    "a numeric field — a unit annotates a number, and this field is declared {}",
                    ty.as_attr()
                ),
            },
        ));
    }

    let scale = match scale_attr {
        Some(s) => {
            let r = Rational::parse(&s).ok_or_else(|| {
                located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: owner_label.to_string(),
                        attr: "sce:scale".into(),
                        value: s.clone(),
                        rule: "rational literal: integer, decimal, or `num/denom`".into(),
                    },
                )
            })?;
            if r.is_zero() {
                return Err(located(
                    node,
                    doc_name,
                    ValidationError::AttributeRuleViolated {
                        element: owner_label.to_string(),
                        attr: "sce:scale".into(),
                        value: s,
                        rule: "non-zero rational — raw value would never influence the physical reading"
                            .into(),
                    },
                ));
            }
            r
        }
        None => Rational::one(),
    };

    let offset = match offset_attr {
        Some(s) => Rational::parse(&s).ok_or_else(|| {
            located(
                node,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: owner_label.to_string(),
                    attr: "sce:offset".into(),
                    value: s.clone(),
                    rule: "rational literal: integer, decimal, or `num/denom`".into(),
                },
            )
        })?,
        None => Rational::zero(),
    };

    Ok(Some(Quantity {
        scale,
        offset,
        unit: UnitTag::intern(unit_str.trim()),
    }))
}

/// Find a direct child element by local name. What it finds goes on the
/// parse's read ledger ([`crate::read_ledger`]).
fn find_child<'a>(node: &'a roxmltree::Node, name: &str) -> Option<roxmltree::Node<'a, 'a>> {
    let found = node
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == name);
    if let Some(found) = &found {
        read_ledger::taken(found);
    }
    found
}

/// Iterate over `<data>` children of a `<datamodel>` element, each put on the
/// parse's read ledger as it is handed out.
fn data_children<'a>(
    datamodel: &'a roxmltree::Node,
) -> impl Iterator<Item = roxmltree::Node<'a, 'a>> {
    datamodel
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "data")
        .inspect(read_ledger::taken)
}

/// Parse a `u32` from a string, in the grammar every integer-valued
/// attribute shares ([`crate::forge::model::parse_int_literal`]).
fn parse_int(s: &str) -> Option<u32> {
    crate::forge::model::parse_int_literal(s.trim()).and_then(|n| u32::try_from(n).ok())
}

/// Parse a `u64` the same way. Used by RFC §synth-5-B variant arm
/// `value=` attributes, which must hold any tag width up to uint64.
fn parse_int_u64(s: &str) -> Option<u64> {
    crate::forge::model::parse_int_literal(s.trim()).and_then(|n| u64::try_from(n).ok())
}

/// Which unsigned integers an attribute admits — the two XSD types such
/// attributes are declared with.
#[derive(Clone, Copy)]
enum UnsignedInt {
    /// `xs:positiveInteger`.
    Positive,
    /// `xs:nonNegativeInteger`.
    NonNegative,
}

/// The unsigned integer `node`'s attribute `attr` holds — in the SCE
/// namespace when `namespaced`, unqualified otherwise — or `None` when the
/// attribute is absent; `element` names the element in a refusal.
///
/// The value space is the one `schemas/sce-forge-ext.xsd` declares for such
/// attributes — an optional sign and decimal digits, zero only where the
/// type admits it, a sign on zero alone — held to `u32`, the width every
/// reader takes it at. A build without the schema speaks the same closed
/// set, and a value outside it is refused at the attribute.
///
/// ⚠ These attributes were read with `.and_then(parse_int)`, which made a
/// value outside that space ABSENT. Without the schema a malformed value
/// vanished; with it, so did any value past `u32::MAX`, which the unbounded
/// XSD types admit — a `max-iter` bound was dropped, and a buffer's
/// `capacity` was reported missing (measured 2026-09-23).
fn read_unsigned_attr(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    (attr, namespaced): (&str, bool),
    admits: UnsignedInt,
) -> Result<Option<u32>, Located<ForgeError>> {
    Ok(
        read_unsigned_written(node, doc_name, element, (attr, namespaced), admits)?
            .map(|written| under_the_deployments_limit(node, attr, written)),
    )
}

/// The number [`read_unsigned_attr`] reads, as written: before the build gives
/// a name the bound carries its number. What a bound folded into a type takes,
/// whose names are resolved with the type's own
/// ([`crate::forge::value_type::WrittenType::resolve_limits`]).
fn read_unsigned_written(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    (attr, namespaced): (&str, bool),
    admits: UnsignedInt,
) -> Result<Option<u32>, Located<ForgeError>> {
    let raw = if namespaced {
        crate::sce_attr::read(node, attr)
    } else {
        node.attribute(attr)
    };
    let Some(raw) = raw else {
        return Ok(None);
    };
    let text = raw.trim();
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'+') => (false, &text[1..]),
        Some(b'-') => (true, &text[1..]),
        _ => (false, text),
    };
    let value = (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse::<u32>().ok())
        .flatten()
        .filter(|&n| !negative || n == 0)
        .filter(|&n| n > 0 || matches!(admits, UnsignedInt::NonNegative));
    let written = value.ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: if namespaced {
                    format!("sce:{attr}")
                } else {
                    attr.to_string()
                },
                value: raw.into(),
                rule: match admits {
                    UnsignedInt::Positive => "a positive integer that fits in 32 bits",
                    UnsignedInt::NonNegative => "a non-negative integer that fits in 32 bits",
                }
                .into(),
            },
        )
    })?;
    Ok(Some(written))
}

/// The bound `node` is built with: the number it wrote, or the number the build
/// gave the name `sce:limit` names (`crate::limits`). A bound is a `capacity` or a
/// `returns-max-size`; any other number on an element that carries a `sce:limit`
/// is not what the name stands for, and is the number written.
fn under_the_deployments_limit(node: &roxmltree::Node, attr: &str, written: u32) -> u32 {
    if !matches!(attr, "capacity" | "returns-max-size") {
        return written;
    }
    match crate::sce_attr::read(node, "limit") {
        Some(name) => crate::limits::resolve(name.trim(), written),
        None => written,
    }
}

/// `<sce:while max-iter>`, read unqualified as `cond` is: the most passes the
/// loop takes (docs/adr/0169, D2), a non-negative number held to 32 bits, a
/// named limit (`merge_values=512`, the number this build gives the name), or
/// in a generic an expression of its bound parameters, `$N` or
/// `($N + 4) / 5` (docs/adr/0192, D1), which each instance writes as its
/// number (D4). Every parameter such a bound names is held to the document's
/// own before this reads it (`type_param::hold_uses`). `None` where the loop
/// states no bound, which its reader refuses (`algorithm/while-unbounded`).
fn read_iteration_bound(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<Option<Bound>, Located<ForgeError>> {
    let Some(raw) = node.attribute("max-iter") else {
        return Ok(None);
    };
    let refused = || {
        located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: "<sce:while>".to_string(),
                attr: "max-iter".to_string(),
                value: raw.into(),
                rule: "a non-negative integer that fits in 32 bits, a named limit as a type's \
                       bracket names one (`merge_values=512`), or an expression of the \
                       document's bound parameters as a type's bracket writes one (`$N`, \
                       `($N + 4) / 5`)"
                    .into(),
            },
        )
    };
    if !raw.contains('$') {
        // A named limit is the number this build gives the name
        // (docs/adr/0050): a loop that walks a list a limit bounds is bounded
        // by the same name, and moves with it.
        if let Some(named) = Bound::named_in_attribute(raw) {
            let limit = named.ok().and_then(|bound| {
                let written = bound.max;
                bound.limit.map(|name| (name, written))
            });
            let Some((name, written)) = limit else {
                return Err(refused());
            };
            return Ok(Some(Bound::named(
                &name,
                crate::limits::resolve(&name, written),
            )));
        }
        return Ok(read_unsigned_attr(
            node,
            doc_name,
            "<sce:while>",
            ("max-iter", false),
            UnsignedInt::NonNegative,
        )?
        .map(Bound::of));
    }
    match Bound::read(raw.trim()) {
        Ok(bound) if bound.expr.is_some() && bound.limit.is_none() && bound.min == 0 => {
            Ok(Some(bound))
        }
        _ => Err(refused()),
    }
}

/// The rule a bound attribute's value is held to, named in each refusal of one.
const BOUND_ATTRIBUTE_RULE: &str = "a whole number, or `name=N` as a type's bracket names a \
     bound (`bytes[frame_max=64]`): a name that starts with a letter or `_` and holds letters, \
     digits, `_`, `-` and `.`, and a whole number of at least one that fits 32 bits";

/// The limit a bound attribute names (docs/adr/0077, section 8): `name=N`,
/// written as a type's bracket writes a named bound, answered as `(N, name)`,
/// the default and the name, not yet resolved. `None` where the attribute is
/// absent or writes a bare number, which its reader reads as it always has.
/// A text with `=` that is no `name=N` is refused on the attribute.
fn named_bound(
    node: &roxmltree::Node,
    doc_name: &str,
    element: &str,
    attr: &str,
    text: Option<&str>,
) -> Result<Option<(u32, String)>, Located<ForgeError>> {
    let Some(text) = text else {
        return Ok(None);
    };
    match Bound::named_in_attribute(text) {
        None => Ok(None),
        Some(Ok(Bound {
            max,
            limit: Some(name),
            ..
        })) => Ok(Some((max, name))),
        Some(_) => Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: attr.to_string(),
                value: text.to_string(),
                rule: BOUND_ATTRIBUTE_RULE.into(),
            },
        )),
    }
}

/// The number a build holds for the bound `named` names, and the name: the
/// number the build gives the name, or the default written beside it
/// (`crate::limits`). Every analysis and generator reads that number, and
/// the name is kept beside it for the AST and the review page.
fn held_bound(named: (u32, String)) -> (Option<u32>, Option<String>) {
    let (default, name) = named;
    (Some(crate::limits::resolve(&name, default)), Some(name))
}

/// A whitespace-separated list of finite numbers — an interpolation axis
/// or table. `Err` names the first token that is not one.
///
/// ⚠ Finite, not merely parseable: `f64::from_str` accepts `NaN` and `inf`,
/// which a breakpoint search and a table lookup cannot use and which no
/// backend spells the same way.
fn parse_finite_list(text: &str) -> Result<Vec<f64>, String> {
    text.split_whitespace()
        .map(|token| match token.parse::<f64>() {
            Ok(v) if v.is_finite() => Ok(v),
            _ => Err(format!("'{token}' is not a finite number")),
        })
        .collect()
}

#[cfg(test)]
mod located_tests {
    use super::*;
    use crate::forge::diagnostic::ToDiagnostics;

    /// A refusal placed at an attribute whose value the document escapes
    /// reports it as written, the token a consumer finds on the row, and
    /// keeps the identity of the decoded value.
    #[test]
    fn an_escaped_value_is_reported_as_written_and_keyed_as_read() {
        let xml = format!(
            "<p xmlns:sce=\"{SCE_NAMESPACE}\">\n  <data id=\"d\"\n        sce:type=\"a&amp;b\"/>\n</p>"
        );
        let doc = roxmltree::Document::parse(&xml).expect("fixture parses");
        let data = doc
            .root_element()
            .first_element_child()
            .expect("fixture has a child");
        let refusal = || ValidationError::InvalidAttribute {
            element: "<data>".into(),
            attr: "sce:type".into(),
            value: "a&b".into(),
            allowed: vec!["uint8".into()],
        };
        let placed = located(&data, "t.scxml", refusal());
        assert_eq!(placed.location.line, Some(3), "the attribute's row");
        // `        sce:type="` is eighteen characters: the value begins at
        // column 19, where `actual` begins (SCE_ERROR_CONTRACT.md §2.2).
        assert_eq!(placed.location.col, Some(19), "where the value begins");
        let record = &placed.to_diagnostics()[0];
        assert_eq!(record.actual.as_deref(), Some("a&amp;b"));

        let unplaced: Located<ForgeError> =
            Located::new(refusal().into(), "t.scxml", Some(3), None);
        assert_eq!(
            record.id,
            unplaced.to_diagnostics()[0].id,
            "the identity is the decoded value's"
        );
        assert_eq!(
            unplaced.to_diagnostics()[0].actual.as_deref(),
            Some("a&b"),
            "control: unplaced, the record names the decoded value"
        );
    }

    /// A value the document writes as it reads is not restated.
    #[test]
    fn a_plain_value_is_reported_as_it_is() {
        let xml = format!("<p xmlns:sce=\"{SCE_NAMESPACE}\"><data sce:type=\"blob\"/></p>");
        let doc = roxmltree::Document::parse(&xml).expect("fixture parses");
        let data = doc
            .root_element()
            .first_element_child()
            .expect("fixture has a child");
        let placed = located(
            &data,
            "t.scxml",
            ValidationError::InvalidAttribute {
                element: "<data>".into(),
                attr: "sce:type".into(),
                value: "blob".into(),
                allowed: vec!["uint8".into()],
            },
        );
        assert_eq!(placed.as_written(), None);
        assert_eq!(placed.to_diagnostics()[0].actual.as_deref(), Some("blob"));
    }
}

#[cfg(test)]
mod unexpected_child_tests {
    use super::*;

    /// The stray tag and every candidate come out in the document's own
    /// spelling, whatever prefix it binds to the SCE namespace — the
    /// property that lets a candidate stand where the stray tag stands.
    ///
    /// Called directly rather than through `parse_forge`: where the XSD is
    /// available it refuses a stray child before the parser's own check,
    /// and the check exists for the builds where it is not.
    #[test]
    fn spells_the_stray_tag_and_the_candidates_as_the_document_does() {
        for prefix in ["sce", "x"] {
            let xml = format!(r#"<p xmlns:{prefix}="{SCE_NAMESPACE}"><{prefix}:flga/></p>"#);
            let doc = roxmltree::Document::parse(&xml).expect("fixture parses");
            let child = doc
                .root_element()
                .first_element_child()
                .expect("fixture has a child");
            let err = unexpected_child(&child, "t.scxml", "<sce:flags>".into(), &["flag"]);
            match err.error {
                ForgeError::Validation(boxed) => match *boxed {
                    ValidationError::UnexpectedChildElement { child, allowed, .. } => {
                        assert_eq!(child, format!("{prefix}:flga"));
                        assert_eq!(allowed, [format!("{prefix}:flag")]);
                    }
                    other => panic!("expected UnexpectedChildElement, got {other:?}"),
                },
                other => panic!("expected a validation error, got {other:?}"),
            }
            assert!(
                err.location.line.is_some(),
                "the refusal is located at the child"
            );
        }
    }
}

#[cfg(test)]
mod filter_parameter_tests {
    use super::*;

    /// The attribute a filter output is refused on, or `None` when the
    /// filter parses.
    fn refused_attr(output_attrs: &str) -> Option<String> {
        let xml = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="{SCE_NAMESPACE}"
                      sce:kind="filter">
                 <datamodel>
                   <data id="raw" sce:type="float64" sce:direction="in"/>
                   <data id="out" sce:type="float64" sce:direction="out" {output_attrs}/>
                 </datamodel>
               </scxml>"#
        );
        let doc = roxmltree::Document::parse(&xml).expect("fixture parses");
        match parse_filter(&doc.root_element(), DocumentLabel::symmetric("t.scxml")) {
            Ok(_) => None,
            Err(err) => match err.error {
                ForgeError::Validation(boxed) => match *boxed {
                    ValidationError::AttributeRuleViolated { attr, .. } => Some(attr),
                    other => panic!("expected AttributeRuleViolated, got {other:?}"),
                },
                other => panic!("expected a validation error, got {other:?}"),
            },
        }
    }

    /// Every runtime refuses an empty window, and a malformed one is not an
    /// absent one. Called directly rather than through `parse_forge`: the
    /// XSD types `sce:window` as a positive integer and answers first where
    /// it is available, and this check is what a build without it has.
    #[test]
    fn a_window_is_a_positive_integer() {
        for window in ["0", "five", "-3", "2.5"] {
            assert_eq!(
                refused_attr(&format!(
                    r#"sce:filter="moving-average" sce:window="{window}""#
                ))
                .as_deref(),
                Some("sce:window"),
                "sce:window=\"{window}\""
            );
        }
        assert_eq!(
            refused_attr(r#"sce:filter="moving-average" sce:window="1""#),
            None
        );
    }

    /// A low-pass weight lies in (0, 1]. The XSD types it `decimal`, which
    /// admits `0` and `1.5`; without the XSD, `NaN` and `inf` arrive too.
    #[test]
    fn a_low_pass_weight_lies_in_the_unit_interval() {
        for alpha in ["0", "-0.5", "1.5", "NaN", "inf", "x"] {
            assert_eq!(
                refused_attr(&format!(r#"sce:filter="low-pass" sce:alpha="{alpha}""#)).as_deref(),
                Some("sce:alpha"),
                "sce:alpha=\"{alpha}\""
            );
        }
        for alpha in ["1", "0.1", "1.0"] {
            assert_eq!(
                refused_attr(&format!(r#"sce:filter="low-pass" sce:alpha="{alpha}""#)),
                None,
                "sce:alpha=\"{alpha}\""
            );
        }
    }
}

/// The reading an XSD-less build relies on. Called directly because the
/// schema answers these cases first wherever it is loaded.
#[cfg(test)]
mod type_attr_tests {
    use super::*;

    /// `read_type_attr` over a `<data>` in a document importing the enum
    /// `Nrc`.
    fn read(grammar: TypeGrammar, text: &str) -> Result<SceType, Vec<String>> {
        let xml = format!(
            r#"<scxml xmlns:sce="{SCE_NAMESPACE}">
                 <sce:import as="Nrc" src="nrc.scxml" kind="enum"/>
                 <sce:import as="frame" src="f.scxml" kind="codec"/>
                 <data/>
               </scxml>"#
        );
        let doc = roxmltree::Document::parse(&xml).expect("fixture parses");
        let data = doc
            .root_element()
            .children()
            .find(|n| n.has_tag_name("data"))
            .expect("fixture has a data element");
        read_type_attr(
            &data,
            "t.scxml",
            grammar,
            "field 'x'".into(),
            "sce:type",
            text,
        )
        .map_err(|err| match err.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::InvalidAttribute { allowed, .. } => allowed,
                other => panic!("expected InvalidAttribute, got {other:?}"),
            },
            other => panic!("expected a validation error, got {other:?}"),
        })
    }

    /// A misspelled type is offered every type the document can write —
    /// the scalars and its enum, and not its codec import, which is no type.
    #[test]
    fn a_misspelled_type_is_offered_the_documents_enums() {
        let allowed = read(TypeGrammar::ScalarOrEnumRef, "uint88").unwrap_err();
        assert!(allowed.contains(&"uint8".to_string()), "{allowed:?}");
        assert!(allowed.contains(&"enum:Nrc".to_string()), "{allowed:?}");
        assert!(!allowed.contains(&"enum:frame".to_string()), "{allowed:?}");
    }

    #[test]
    fn an_imported_enum_reads_where_the_grammar_admits_one() {
        assert!(matches!(
            read(TypeGrammar::ScalarOrEnumRef, "enum:Nrc"),
            Ok(SceType::Enum(r)) if r.alias == "Nrc"
        ));
        assert!(read(TypeGrammar::ScalarOrEnumRef, "enum:Nope").is_err());
        assert!(read(TypeGrammar::ScalarOrEnumRef, "enum:frame").is_err());
    }

    /// A scalar-only position refuses even an imported enum, and offers
    /// none — the schema's `sceType` has no enum in it.
    #[test]
    fn a_scalar_position_refuses_every_enum() {
        let allowed = read(TypeGrammar::Scalar, "enum:Nrc").unwrap_err();
        assert!(allowed.contains(&"uint8".to_string()), "{allowed:?}");
        assert!(
            !allowed.iter().any(|a| a.starts_with("enum:")),
            "{allowed:?}"
        );
        assert_eq!(read(TypeGrammar::Scalar, "uint16"), Ok(SceType::Uint16));
    }
}

/// `<sce:call args>` is read by a call's own argument grammar, and each
/// argument keeps where it is written.
#[cfg(test)]
mod call_argument_tests {
    use super::*;
    use crate::forge::diagnostic::SingleDiagnostic;

    /// The one statement `element` is, as an algorithm body reads it.
    fn statement(element: &str) -> Result<AlgorithmStmt, Located<ForgeError>> {
        let xml = format!(r#"<sce:body xmlns:sce="{SCE_NAMESPACE}">{element}</sce:body>"#);
        let doc = roxmltree::Document::parse(&xml).expect("fixture parses");
        let node = doc
            .root_element()
            .first_element_child()
            .expect("fixture has a statement");
        parse_algorithm_stmt(&node, "t.scxml")
    }

    /// Split at the list's own commas only, each argument placed on the row
    /// and column it starts at — the second row for the one continued there.
    #[test]
    fn a_comma_inside_a_call_or_a_string_separates_nothing() {
        let stmt = statement(
            "<sce:call target=\"matched\"\n          args=\"clamp(level, limit), 'a,b',\n                reading\"/>",
        )
        .expect("the call parses");
        let AlgorithmStmt::Call { args, .. } = stmt else {
            panic!("not a call: {stmt:?}");
        };
        let written: Vec<(&str, u32, u32)> = args
            .iter()
            .map(|arg| {
                let at = arg.spelling.as_ref().expect("a written argument");
                assert!(at.spells(&arg.expr), "{arg:?}");
                (arg.expr.as_str(), at.row(), at.col())
            })
            .collect();
        assert_eq!(
            written,
            [
                ("clamp(level, limit)", 2, 17),
                ("'a,b'", 2, 38),
                ("reading", 3, 17)
            ]
        );
    }

    /// An argument that is not there is refused at the comma that leaves it
    /// empty, rather than dropped.
    #[test]
    fn an_empty_argument_is_refused_at_the_comma_that_leaves_it() {
        let refused = statement("<sce:call target=\"matched\"\n          args=\"reading,, 1\"/>")
            .expect_err("an empty argument");
        assert_eq!(
            (refused.location.line, refused.location.col),
            (Some(2), Some(25)),
            "{refused:?}"
        );
        assert_eq!(
            refused.diagnostic_payload().actual.as_deref(),
            Some(","),
            "{refused:?}"
        );
    }
}

/// An unsigned integer attribute admits what the schema's integer types
/// admit, held to `u32`, and a build without the schema refuses the rest.
#[cfg(test)]
mod unsigned_attr_tests {
    use super::*;

    /// `n="value"`, read as `admits` — `None` when it is refused.
    fn read(value: &str, admits: UnsignedInt) -> Option<Option<u32>> {
        let xml = format!(r#"<t n="{value}"/>"#);
        let doc = roxmltree::Document::parse(&xml).expect("fixture parses");
        read_unsigned_attr(&doc.root_element(), "t.scxml", "<t>", ("n", false), admits).ok()
    }

    #[test]
    fn the_value_space_is_the_schemas_held_to_32_bits() {
        for (text, n) in [("8", 8), (" +8 ", 8), ("0008", 8), ("4294967295", u32::MAX)] {
            assert_eq!(read(text, UnsignedInt::Positive), Some(Some(n)), "{text}");
        }
        for text in ["0", "-0", "+0"] {
            assert_eq!(
                read(text, UnsignedInt::NonNegative),
                Some(Some(0)),
                "{text}"
            );
            assert_eq!(read(text, UnsignedInt::Positive), None, "{text}");
        }
        // Past 32 bits — which the unbounded schema types admit — hex, a
        // sign on anything but zero, a fraction, and no digits at all.
        for text in ["4294967296", "0x10", "-1", "1.0", "", "+", "8 8"] {
            assert_eq!(read(text, UnsignedInt::NonNegative), None, "{text}");
        }
        let doc = roxmltree::Document::parse("<t/>").expect("fixture parses");
        assert_eq!(
            read_unsigned_attr(
                &doc.root_element(),
                "t.scxml",
                "<t>",
                ("n", false),
                UnsignedInt::Positive
            )
            .ok(),
            Some(None),
            "an absent attribute is absent, not refused"
        );
    }
}

#[cfg(test)]
mod quic_varint_tests {
    use crate::forge::error::{ForgeError, ValidationError};
    use crate::forge::model::{BitSize, CodecModel, ForgeDocument};

    /// The codec whose data model is `body`, or the validation error it is
    /// refused with, boxed as the parser hands it over (the error is past
    /// `clippy::result_large_err`).
    fn codec(imports: &str, body: &str) -> Result<CodecModel, Box<ValidationError>> {
        let xml = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t">{imports}<datamodel>{body}</datamodel></scxml>"#
        );
        let label = crate::DocumentLabel {
            identifier: "t",
            diagnostic_label: ".scxml-fixture",
        };
        match super::parse_forge(&xml, label) {
            Ok(Some(ForgeDocument::Codec(m))) => Ok(m),
            Ok(_) => panic!("the fixture is not a codec document"),
            Err(located) => match located.error {
                ForgeError::Validation(v) => Err(v),
                other => panic!("not a validation error: {other:?}"),
            },
        }
    }

    /// Every unsigned type is a `quic-varint` of its width (docs/adr/0198 D1).
    #[test]
    fn a_quic_varint_of_each_unsigned_type_holds_its_width() {
        for (ty, width) in [("uint8", 8), ("uint16", 16), ("uint32", 32), ("uint64", 64)] {
            let m = codec(
                "",
                &format!(
                    r#"<sce:field id="n" sce:type="{ty}" sce:byte="0" sce:bit-size="quic-varint"/>"#
                ),
            )
            .unwrap_or_else(|e| panic!("{ty}: {e:?}"));
            assert!(
                matches!(m.fields[0].bit_size, BitSize::QuicVarint { width_bits } if width_bits == width),
                "{ty}"
            );
            assert!(
                m.fields[0].is_quic_varint() && m.fields[0].is_varint(),
                "{ty}"
            );
        }
    }

    /// A signed type is refused as `vle` refuses one, with the rule written
    /// out (docs/adr/0198 D2).
    #[test]
    fn a_signed_quic_varint_is_refused_as_a_signed_vle_is() {
        for ty in ["int8", "int16", "int32", "int64"] {
            let refused = codec(
                "",
                &format!(
                    r#"<sce:field id="n" sce:type="{ty}" sce:byte="0" sce:bit-size="quic-varint"/>"#
                ),
            )
            .expect_err("a signed quic-varint is refused");
            match *refused {
                ValidationError::AttributeRuleViolated { value, rule, .. } => {
                    assert_eq!(value, "quic-varint", "{ty}");
                    assert!(
                        rule.contains("uint8, uint16, uint32, uint64"),
                        "{ty}: {rule}"
                    );
                }
                other => panic!("{ty}: {other:?}"),
            }
        }
    }

    /// A known arm of a tag a 64-bit `quic-varint` carries whole holds at most
    /// 2^62 - 1 (docs/adr/0198 D5). The variant has a catch-all
    /// `<sce:default>`: no 64-bit tag's arms are every value it takes.
    #[test]
    fn an_arm_past_62_bits_of_a_quic_varint_tag_is_refused() {
        let imports = r#"<sce:import src="a.scxml" kind="codec" as="a"/>"#;
        let variant = |value: &str| {
            format!(
                r#"<sce:field id="kind" sce:type="uint64" sce:byte="0" sce:bit-size="quic-varint"/>
                   <sce:variant tag="kind">
                     <sce:arm value="{value}" type="a" default="true"/>
                     <sce:default type="a"/>
                   </sce:variant>"#
            )
        };
        if let Err(refused) = codec(imports, &variant("0x3FFFFFFFFFFFFFFF")) {
            panic!("2^62 - 1 is a tag a QUIC integer carries: {refused:?}");
        }
        match codec(imports, &variant("0x4000000000000000")).map_err(|refused| *refused) {
            Err(ValidationError::AttributeRuleViolated { attr, value, .. }) => {
                assert_eq!(attr, "value");
                assert_eq!(value, "0x4000000000000000");
            }
            other => panic!("{other:?}"),
        }
    }
}

#[cfg(test)]
mod known_sce_attr_tests {
    use super::*;
    use std::collections::BTreeMap;

    /// The local names `source` reads in the SCE namespace by a literal, each
    /// with the first line that reads it: the second argument of a call of this
    /// file's reader or of `crate::sce_attr`'s, and the name of a namespace
    /// pair. A line that is a comment reads nothing.
    fn names_read(source: &str) -> BTreeMap<String, usize> {
        let code = source
            .lines()
            .map(|line| {
                if line.trim_start().starts_with("//") {
                    ""
                } else {
                    line
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        // Assembled, so the text of this module holds none of them and reads
        // no name of its own.
        let needles = [
            concat!("sce", "_attr("),
            concat!("sce_attr::", "read("),
            concat!("sce_attr::", "attribute("),
            concat!("(SCE", "_NAMESPACE,"),
        ];
        let bytes = code.as_bytes();
        let mut read = BTreeMap::new();
        for needle in needles {
            let open = needle
                .find('(')
                .expect("every needle opens a call or a pair");
            for (at, _) in code.match_indices(needle) {
                // The tail of a longer name (`unknown_...`) is another call.
                if at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_') {
                    continue;
                }
                let args = arguments(&code[at + open + 1..]);
                let name = args
                    .get(1)
                    .and_then(|arg| arg.strip_prefix('"'))
                    .and_then(|arg| arg.strip_suffix('"'))
                    .filter(|name| !name.contains('"'));
                if let Some(name) = name {
                    let line = code[..at].matches('\n').count() + 1;
                    read.entry(name.to_string()).or_insert(line);
                }
            }
        }
        read
    }

    /// The arguments of a call whose opening parenthesis `rest` follows, each
    /// trimmed, split at the commas outside a bracket and a string literal.
    fn arguments(rest: &str) -> Vec<&str> {
        let mut args = Vec::new();
        let (mut depth, mut start, mut in_string, mut escaped) = (0usize, 0usize, false, false);
        for (i, b) in rest.bytes().enumerate() {
            if in_string {
                match b {
                    _ if escaped => escaped = false,
                    b'\\' => escaped = true,
                    b'"' => in_string = false,
                    _ => {}
                }
                continue;
            }
            match b {
                b'"' => in_string = true,
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' if depth == 0 => {
                    args.push(rest[start..i].trim());
                    break;
                }
                b')' | b']' | b'}' => depth -= 1,
                b',' if depth == 0 => {
                    args.push(rest[start..i].trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
        args
    }

    /// Turns red where a read of this file names an `sce:` attribute that
    /// `KNOWN_SCE_ATTRS` and `KNOWN_SCE_ATTR_PREFIXES` leave out: every forge
    /// document is held to that roster before any read, so a name read and not
    /// listed is refused in every document that writes it, as `sce:fixed` was.
    #[test]
    fn every_name_the_forge_parser_reads_is_one_the_roster_knows() {
        let read = names_read(include_str!("parser.rs"));
        // A floor, so a scan that stopped finding reads cannot pass.
        assert!(
            read.len() >= 50,
            "the scan found only {} name(s) read: {read:?}",
            read.len()
        );
        let unknown: Vec<String> = read
            .iter()
            .filter(|(name, _)| {
                !KNOWN_SCE_ATTRS.contains(&name.as_str())
                    && !KNOWN_SCE_ATTR_PREFIXES.iter().any(|p| name.starts_with(p))
            })
            .map(|(name, line)| format!("  sce:{name}, read at parser.rs:{line}"))
            .collect();
        assert!(
            unknown.is_empty(),
            "the parser reads names its roster refuses first:\n{}",
            unknown.join("\n")
        );
    }

    /// Turns red where the scan misses a form of a read, or reads a comment or
    /// a call of another name.
    #[test]
    fn the_scan_reads_each_form_of_a_read_and_no_comment() {
        let reader = concat!("sce", "_attr");
        let pair = concat!("SCE", "_NAMESPACE");
        let source = [
            format!("let a = {reader}(node, \"alpha\");"),
            format!("let b = crate::{reader}::read(&node, \"beta\");"),
            format!("let c = node.attribute(({pair}, \"gamma\"));"),
            format!("let d = {reader}("),
            "    &child,".to_string(),
            "    \"delta\",".to_string(),
            ");".to_string(),
            format!("// {reader}(node, \"epsilon\")"),
            format!("let e = unknown_{reader}(node, \"zeta\");"),
            format!("let f = {reader}(node, local_name);"),
            format!("let g = crate::{reader}::attribute(node, \"eta\");"),
        ]
        .join("\n");
        let read = names_read(&source);
        let expected: BTreeMap<String, usize> = [
            ("alpha", 1),
            ("beta", 2),
            ("gamma", 3),
            ("delta", 4),
            ("eta", 11),
        ]
        .into_iter()
        .map(|(name, line)| (name.to_string(), line))
        .collect();
        assert_eq!(read, expected);
    }
}

#[cfg(test)]
mod frequency_tests {
    use super::*;

    /// `sce:frequency` read where no schema has validated the document: the
    /// two values the schema enumerates, absent read as `per-message`, and any
    /// other refused by name rather than read as the default.
    ///
    /// Turns red where `parse_frequency` reads a value it does not know as
    /// `per-message`, or reads `per-link` as anything else.
    #[test]
    fn a_frequency_is_one_of_its_two_values_and_any_other_is_refused() {
        let read = |attr: &str| {
            let xml = format!("<scxml xmlns:sce=\"{SCE_NAMESPACE}\"{attr}/>");
            let doc = roxmltree::Document::parse(&xml).expect("fixture parses");
            parse_frequency(&doc.root_element(), "probe.scxml").map_err(|e| e.to_string())
        };
        assert_eq!(read(""), Ok(CodecFrequency::PerMessage));
        assert_eq!(
            read(" sce:frequency=\"per-message\""),
            Ok(CodecFrequency::PerMessage)
        );
        assert_eq!(
            read(" sce:frequency=\"per-link\""),
            Ok(CodecFrequency::PerLink)
        );
        let refused = read(" sce:frequency=\"per-frame\"").expect_err("a third value is refused");
        assert!(
            refused.contains("unknown sce:frequency value 'per-frame'"),
            "the refusal does not name the statement: {refused}"
        );
    }
}
