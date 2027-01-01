// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCXML Parser — ports scxml_parser.py using roxmltree.
// Parses W3C SCXML files into SCXMLModel for code generation.

use crate::attribute_spelling::AttributeSpelling;
use crate::document_source::DocumentLabel;
use crate::forge::delay_count::DelayUnit;
use crate::model::*;
use crate::rows::Placed as _;
use crate::scxml_semantic::{ScxmlSemanticError, UnsupportedDatamodelKind};

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Reserved `<sce:context id="...">` names, derived from the C++
/// codegen template at first access.
///
/// The C++ codegen emits `using {Id}Type = ...;` on the generated
/// state-machine class (see `tools/codegen/templates/state_machine.jinja2`).
/// Identifiers whose `capitalize`-d form would collide with such an
/// alias must be rejected at parse time so the collision never
/// reaches template rendering or C++ compilation.
///
/// # Single source of truth
///
/// The template is the authoritative source. The build script reads the
/// literal `using {Id}Type =` aliases off it and writes the lowercased prefixes
/// as the reserved list
/// ([`crate::template_names::context_ids_reserved_by`] says which it reads).
/// Adding a new `using FooType = ...` line to the template is
/// therefore sufficient to reserve `foo` — there is no parallel
/// const to update, and no drift can exist between the template's
/// alias set and the reserved list because they are mechanically
/// the same set.
///
/// # Comparison semantics
///
/// Callers lowercase the context id before checking membership
/// because Jinja2's `capitalize` filter lowercases every character
/// after the first (`"POLICY".capitalize() == "Policy"`), so
/// `policy`, `Policy`, and `POLICY` all generate the same
/// `PolicyType` alias and therefore collide identically.
///
/// # Static-slice shape
///
/// The reserved list is published as `&'static [&'static str]` so
/// [`crate::forge::error::ValidationError::ReservedContextId`]'s
/// `reserved: &'static [&'static str]` field accepts it without
/// conversion — the diagnostic wire format stays unchanged.
pub static RESERVED_CONTEXT_IDS: &[&str] =
    include!(concat!(env!("OUT_DIR"), "/reserved_context_ids.rs"));

pub struct SCXMLParser {
    document_order_counter: u32,
    /// XML node id -> document-order rank for every state element, filled
    /// by [`SCXMLParser::assign_document_order`] before the states pass.
    document_order_by_node: BTreeMap<usize, u32>,
    /// XML node id -> the id a state element WITHOUT an `id` attribute is
    /// given, filled by [`SCXMLParser::assign_anonymous_state_ids`] beside the
    /// document-order ranks. Empty for a document whose every state names itself.
    anonymous_state_ids: BTreeMap<usize, String>,
    invoke_counter: u32,
    hybrid_invoke_counter: u32,
    send_counter: u32,
    /// The last [`Action::if_ordinal`] handed out; the next `<if>` takes one more.
    if_counter: u32,
    /// §scxml-3.14: every `<invoke>` id must be document-unique.
    /// Both author-supplied and generated ids feed this set, so an author's
    /// duplicate is caught wherever it stands; a generated id never lands in
    /// it twice, since it is numbered past [`Self::authored_invoke_ids`].
    invoke_ids_seen: BTreeSet<String>,
    /// Every `<invoke id>` the author of the document being parsed wrote, as
    /// written, read before any invoke is parsed. A generated id is numbered
    /// past each of them ([`SCXMLParser::next_generated_invoke_id`]), so it is
    /// neither an id the author wrote further down nor one whose generated
    /// names are an author's.
    authored_invoke_ids: BTreeSet<String>,
    /// Canonical paths of every external file (xi:include target,
    /// sce:use template fragment) consumed by the most recent
    /// `parse_file` call. Populated by [`expand_preprocessors`] and
    /// surfaced via [`SCXMLParser::preprocessor_deps`] so the codegen
    /// CLI can extend the `--write-deps` depfile with the actual
    /// fragment inputs. `parse_string` leaves it empty (no fs access).
    /// Cleared at the start of every `parse_file` so successive parses
    /// do not accumulate stale entries.
    preprocessor_deps: Vec<PathBuf>,
    /// Operator-configured `--include-dir` search path threaded into
    /// the XInclude / `sce:use` resolvers by [`parse_file`] (see
    /// [`expand_preprocessors`]). Empty by default, so `new()` parsers
    /// resolve fragments exactly as `absolute → base → cwd`. Set via
    /// [`SCXMLParser::with_include_dirs`]. `parse_string` ignores it
    /// (no fs access).
    ///
    /// [`parse_file`]: SCXMLParser::parse_file
    include_dirs: Vec<PathBuf>,
    /// Directories a hybrid invoke's `sce:candidates` documents are looked
    /// for in, before the directory of the document being parsed. Set via
    /// [`SCXMLParser::with_candidate_roots`] to the build's `--input-root`,
    /// the order the CLI stages candidates in: a build that parses a STAGED
    /// copy of the document has only that copy beside it, and the candidates
    /// arrive there after the parse — so without this every candidate reads
    /// as unreadable, declares nothing, and is given no argument at all.
    /// The same directories are where a staged copy's relative
    /// `<sce:import>`s are read from when they are not beside it
    /// ([`SCXMLParser::import_dir`]).
    candidate_roots: Vec<PathBuf>,
    /// The features a parse selects (ADR 0057 §6): set, the parse reads the
    /// variant of the document those features denote rather than the
    /// document. Set via [`SCXMLParser::with_features`].
    features: Option<Vec<String>>,
    /// The text of the variant the most recent parse read, when it read one
    /// ([`SCXMLParser::project_file`]).
    variant: Option<String>,
    /// While a variant is parsed: the document-order rank and the generated id
    /// each state element has in the document it was derived from, by the row
    /// and column it starts at (which the derivation keeps). A variant's states
    /// are ranked and named as the document's are, so a state has one name and
    /// one place in the order whatever features are on (ADR 0057 §9).
    inherited: Option<InheritedNames>,
    /// Where the document being parsed stands when its author wrote it
    /// in-line, in an `<invoke>`'s `<content>`: set by
    /// [`SCXMLParser::for_inline_child`]. The children it carries in turn are
    /// labelled from it, so a child at any depth is named by the file its
    /// author edits and the invokes that lead to it there.
    inline_origin: Option<InlineOrigin>,
}

/// Where an in-line child stands: the label of the document whose text holds
/// it, as the caller named that document, and the ids of the `<invoke>`s that
/// lead to it from there, outermost first. The label the child is parsed
/// under is spelled from it ([`InlineOrigin::label`]).
#[derive(Debug, Clone)]
struct InlineOrigin {
    document: String,
    invoke_path: Vec<String>,
}

impl InlineOrigin {
    /// `<document>#<invoke path>` (`crate::inline_child_label`): what every
    /// record raised against the child names until it is placed on a row its
    /// author wrote, and what its positions are keyed by.
    fn label(&self) -> String {
        crate::inline_child::inline_child_label(
            &self.document,
            &self
                .invoke_path
                .join(crate::inline_child::INLINE_INVOKE_PATH_SEPARATOR),
        )
    }
}

/// The ranks and generated ids of a document's state elements, by where each
/// starts — what a variant of it inherits ([`SCXMLParser::inherit_names`]).
#[derive(Debug, Clone, Default)]
struct InheritedNames {
    order: BTreeMap<(u32, u32), u32>,
    anonymous: BTreeMap<(u32, u32), String>,
}

impl InheritedNames {
    /// The ranks and generated ids of `doc`'s state elements, assigned by the
    /// passes a parse of it runs, read off by position.
    fn of(doc: &roxmltree::Document) -> Self {
        let root = doc.root_element();
        let mut ranking = SCXMLParser::new();
        ranking.assign_document_order(&root);
        ranking.assign_anonymous_state_ids(&root);
        let at = |node: &roxmltree::Node| {
            let pos = doc.place_at(node.range().start);
            (pos.row, pos.col)
        };
        let mut names = InheritedNames::default();
        for node in root.descendants().filter(roxmltree::Node::is_element) {
            let id = node.id().get_usize();
            if let Some(rank) = ranking.document_order_by_node.get(&id) {
                names.order.insert(at(&node), *rank);
            }
            if let Some(anonymous) = ranking.anonymous_state_ids.get(&id) {
                names.anonymous.insert(at(&node), anonymous.clone());
            }
        }
        names
    }
}

/// Run the XInclude + `sce:template` preprocessors on raw SCXML
/// content and return the post-expansion text together with a
/// [`crate::position_map::PositionMap`] that remaps expanded-byte coordinates back to
/// author source coordinates.
///
/// Shared by [`SCXMLParser::parse_file`] (which then feeds the
/// expanded text into [`SCXMLParser::parse_impl`] and remaps any
/// downstream diagnostic via the returned map) and by the
/// `sce-codegen expand` subcommand (which prints the expanded text
/// to stdout for the SSOT parity harness —
/// `tests/w3c_template_parity/` consumes the same bytes the
/// codegen pipeline consumes).
///
/// Extracting this into a free function keeps the preprocessor
/// sequence single-source: any future third pass, or any change
/// to the xinclude/template ordering, is picked up by both the
/// codegen consumer and the parity harness without a second edit.
/// This SSOT guarantee holds at the Rust-side boundary; the
/// cross-language SSOT guarantee is enforced by the C++ harness
/// driver diffing canonicalised outputs.
///
/// `extra_dirs` is the operator-configured `--include-dir` search
/// path, threaded unchanged into both expanders so `<xi:include>` and
/// `<sce:use>` resolve fragments by name against a shared directory
/// list instead of only a depth-coupled relative path. The C++
/// runtime mirrors the same precedence (see
/// `PugiXMLDocument::setIncludeDirs`).
pub fn expand_preprocessors(
    content: &str,
    scxml_path: &str,
    base_dir: Option<&Path>,
    extra_dirs: &[PathBuf],
) -> Result<
    (String, crate::position_map::PositionMap, Vec<PathBuf>),
    crate::forge::error::Located<crate::forge::error::ForgeError>,
> {
    // XInclude parity with `PugiXMLDocument::processXInclude`
    // (sce/src/parsing/PugiXMLParser.cpp:212). The C++ runtime
    // expands `<xi:include>` at parse time; without this step
    // the AOT code generator consumes a different effective
    // document than the interpreter, silently producing state
    // machines that diverge from runtime behaviour.
    //
    // The expander also returns a `PositionMap` keyed by expanded
    // bytes — every subsequent diagnostic that fires against the
    // expanded document (XSD line numbers, roxmltree row/col,
    // semantic validation) gets remapped at the parse-impl
    // boundary so `location.{file, row, col}` points at the
    // author source, not at in-memory expanded coordinates.
    // Expander-internal errors (MissingHref, NotFound, ...)
    // already report positions in the pre-expansion outer file,
    // so they wrap directly without going through the map.
    //
    // How deep the text nests is held before each expander reads it, so
    // that the refusal is the document's own and not one of an include.
    use crate::forge::error::{ForgeError, Located, XmlError};
    crate::nesting::shallow(content).map_err(|e| Located::unread(&e, scxml_path))?;
    let (included, xinclude_map, xinclude_deps) = crate::xinclude::expand(
        content, scxml_path, base_dir, extra_dirs,
    )
    .map_err(|(err, loc)| {
        Located::new(
            ForgeError::Xml(XmlError::XInclude(err)),
            scxml_path,
            Some(loc.row),
            Some(loc.col),
        )
    })?;

    // A refusal of the post-XInclude text is placed against `included`.
    // Resolving the byte through `xinclude_map` traces it back to the
    // author file — host or `xi:include`'d fragment — so a `<sce:use>`
    // failure inside a fragment surfaces with fragment-file coordinates
    // instead of host-file post-XInclude coordinates. Mirrors the C++
    // side's `inputMap.lookup` at the useLocation stamp.
    let in_the_source = |error: XmlError, row: u32, col: u32| {
        let origin = xinclude_map.lookup(xinclude_map.offset_of(&included, row, col));
        let origin_path = origin.file.to_string_lossy().into_owned();
        Located::new(
            ForgeError::Xml(error),
            if origin_path.is_empty() {
                scxml_path
            } else {
                origin_path.as_str()
            },
            Some(origin.row),
            Some(origin.col),
        )
    };
    crate::nesting::shallow(&included).map_err(|e| {
        let at = e.pos();
        in_the_source(XmlError::from_refused(&e), at.row, at.col)
    })?;

    // `sce:template` expansion runs immediately after XInclude
    // so templates see a post-XInclude document. The C++
    // Interpreter performs the same string-level expansion
    // (`sce/src/parsing/TemplateExpander.cpp`); the template
    // parity harness keeps both sides byte-equivalent.
    //
    // The expander composes `xinclude_map` with its own entries
    // (File origins for template-body bytes, CallSite origins
    // for `{$param}` splices per SCE_ACCEPTED_
    // SUBSET.md §2.9) and returns a `final_map` that replaces
    // `xinclude_map` for post-expansion remapping — every
    // emitted byte, wherever it came from, traces back to a
    // source file the author can open.
    let (expanded, final_map, template_deps) =
        crate::template::expand(&included, scxml_path, base_dir, extra_dirs, &xinclude_map)
            .map_err(|(err, loc)| in_the_source(XmlError::Template(err), loc.row, loc.col))?;

    // Concatenate xinclude → template open order so the depfile
    // mirrors the actual preprocessor pipeline order. Both expanders
    // already de-duplicate via canonicalisation at their own boundary
    // (cycle detection's `stack`), but the same canon path can still
    // appear in both lists if a `<xi:include>`'d fragment also
    // arrives via `<sce:use>` in another document — `write_depfile`
    // collapses duplicates at the sink, so order > uniqueness here.
    let mut deps = xinclude_deps;
    deps.extend(template_deps);

    Ok((expanded, final_map, deps))
}

/// Refuse a document that still carries a preprocessor directive.
///
/// [`expand_preprocessors`] consumes every `<xi:include>` and
/// `<sce:use>` it is given, so one surviving into a parsed tree means
/// the pass never ran. That is a caller-side mistake, and without this
/// check an invisible one: both the statechart and forge parsers select
/// children by tag name and have no else-branch, so the directive is
/// skipped in silence and whatever it was carrying never arrives. A
/// `lookup` with `sce:default` then answers for the missing key, which
/// reads as a correct table from every side — compiler, generated code,
/// runtime — and a statechart loses whole states just as quietly.
///
/// Held at both parse entries rather than at one: the file-based entries
/// expand for their callers, so only the in-memory ones can arrive in
/// this state, and they exist on both pipelines.
///
/// This is deliberately not an XSD rule. `<sce:use>` is a declared
/// element and the elements admitting it are `xs:any
/// processContents="lax"`, so the schema calls an unexpanded document
/// valid by construction; making it invalid there would also make the
/// editor-integration and template-authoring cases invalid. The
/// document tree is the layer that can tell "not yet expanded" from
/// "not expandable", so the check lives here.
///
/// The predicates come from the two expanders rather than from a copy
/// kept here, so the guard rejects exactly the shapes expansion would
/// have consumed — including `<include>` written without its namespace
/// prefix, which [`crate::xinclude`] accepts for C++ runtime parity.
pub fn reject_unexpanded_directives(
    root: &roxmltree::Node,
    doc_name: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::{ForgeError, Located, XmlError};

    for node in root.descendants() {
        let element = if crate::template::is_sce_use_element(&node) {
            "sce:use"
        } else if crate::xinclude::is_xinclude_element(&node) {
            // Report the prefixed spelling even when the author wrote
            // the bare `<include>`: the prefixed form is what the docs
            // and the fix both name.
            "xi:include"
        } else {
            continue;
        };

        let pos = node.document().place_at(node.range().start);
        return Err(Located::new(
            ForgeError::Xml(XmlError::PreprocessorNotRun {
                element: element.to_string(),
            }),
            doc_name,
            Some(pos.row),
            Some(pos.col),
        ));
    }

    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-O: capture the post-preprocessor
/// source position of an XML element for the SCE-MAP traceability
/// chain. Templates lower the returned [`crate::forge::error::SourceLocation`] to a
/// per-backend marker (`#line` / `//line` / `// SCE-MAP:` / `#[doc]`)
/// above the function header the IR node lowers to.
///
/// `source_name` is the document label the outer parser threads down —
/// for [`SCXMLParser::parse_file`] the path the caller named, so that
/// `location.file` on a diagnostic is something the consumer can open.
/// Artifacts need the other spelling; see [`artifact_label`].
#[inline]
pub(crate) fn source_location_of(
    node: &roxmltree::Node,
    source_name: &str,
) -> Option<crate::forge::error::SourceLocation> {
    let pos = node.document().place_at(node.range().start);
    Some(crate::forge::error::SourceLocation {
        file: artifact_label(source_name),
        line: Some(pos.row),
        col: Some(pos.col),
    })
}

/// The artifact-facing spelling of a document label: its basename.
///
/// Two consumers read a document label and they need different
/// spellings. A *diagnostic* names the document so a consumer can open
/// it, which means the path the caller supplied — `main.scxml` alone
/// is openable only from the one directory it happens to sit in, and
/// the CLI-boundary validators have always emitted the full path, so a
/// consumer reading one stream saw two conventions with nothing to
/// tell them apart. An *artifact* — an SCE-MAP marker, a provenance
/// record that lands in committed generated code — cannot carry a
/// path: it would bake one machine's checkout into the tree and move
/// whenever the checkout does.
///
/// Deriving here rather than threading a second parameter through
/// every parse function keeps one value flowing and puts the choice at
/// the two places that actually differ.
#[inline]
pub(crate) fn artifact_label(source_name: &str) -> String {
    Path::new(source_name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(source_name)
        .to_string()
}

/// A capacity an `sce:` attribute of `<scxml>` declares (`sce:capacity`,
/// `sce:scheduler-capacity`): a whole number of at least one, or none when the
/// attribute is absent. Any other value is refused by the rule it breaks,
/// naming the attribute, so a malformed or zero capacity is never read as none.
fn root_capacity(
    root: &roxmltree::Node<'_, '_>,
    local_name: &str,
    diag_label: &str,
) -> Result<Option<u32>, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    let Some(raw) = crate::sce_attr::read(root, local_name) else {
        return Ok(None);
    };
    match raw.parse::<u32>() {
        Ok(n) if n > 0 => Ok(Some(n)),
        _ => Err(crate::forge::error::Located::new(
            crate::forge::error::ValidationError::AttributeRuleViolated {
                element: "scxml".to_string(),
                attr: format!("sce:{local_name}"),
                value: raw.to_string(),
                rule: "positive u32".to_string(),
            }
            .into(),
            diag_label,
            None,
            None,
        )),
    }
}

/// The budget of a macrostep the `<sce:budget>` under `root` declares, `None`
/// where none is; a second is refused, as a signature's second is.
fn root_budget(
    root: &roxmltree::Node<'_, '_>,
    diag_label: &str,
) -> Result<
    Option<crate::forge::budget::DeclaredBudget>,
    crate::forge::error::Located<crate::forge::error::ForgeError>,
> {
    let mut declared = crate::forge::parser::sce_children(root, "budget");
    let Some(first) = declared.next() else {
        return Ok(None);
    };
    if let Some(second) = declared.next() {
        return Err(crate::forge::parser::located(
            &second,
            diag_label,
            crate::forge::error::ValidationError::DuplicateId {
                kind: crate::forge::model::ForgeKind::Statechart,
                what: "budget declaration".into(),
                id: "sce:budget".into(),
            },
        ));
    }
    crate::forge::parser::read_budget_ticks(&first, diag_label, false).map(Some)
}

/// Refuse the first `<state>`, `<parallel>`, `<final>` or `<history>` of the
/// document whose id an earlier one has, at its own id, with the earlier one
/// as the related site (SCE_ERROR_CONTRACT.md §2.4).
///
/// §scxml-3.14: an id is unique within the session. The model holds a state by
/// its id, so a second one took the place of the first, and what the author
/// wrote in the first was in no machine generated from the document. One file
/// included twice, or a template of states used twice, writes such a pair as
/// two elements of the document do; `crate::model::AuthoredPositions` leads
/// both sites back to the files they are written in.
///
/// A child written in-line in an `<invoke>`'s `<content>` is a document of its
/// own, whose ids are its session's, and is not read here.
fn refuse_repeated_state_ids(
    root: &roxmltree::Node<'_, '_>,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    const WITH_AN_ID: &[&str] = &["state", "parallel", "final", "history"];
    fn read<'a, 'input: 'a>(
        parent: &roxmltree::Node<'a, 'input>,
        first: &mut BTreeMap<&'a str, roxmltree::Node<'a, 'input>>,
        diag_label: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        for child in scxml_children_any_of(parent, WITH_AN_ID) {
            if let Some(id) = child.attribute("id") {
                if let Some(earlier) = first.insert(id, child) {
                    return Err(crate::forge::parser::located(
                        &child,
                        diag_label,
                        crate::forge::error::ValidationError::DuplicateId {
                            kind: crate::forge::model::ForgeKind::Statechart,
                            what: "state id".into(),
                            id: id.to_string(),
                        },
                    )
                    .related_to(crate::forge::parser::related_at(
                        &earlier,
                        diag_label,
                        crate::forge::error::RelatedRole::ConflictingUse,
                        Some(id.to_string()),
                    )));
                }
            }
            read(&child, first, diag_label)?;
        }
        Ok(())
    }
    read(root, &mut BTreeMap::new(), diag_label)
}

/// The obligations of the machine the `<sce:exempt>` children of `root` waive
/// (docs/adr/0169, D4), read as a signature's are.
fn root_exemptions(
    root: &roxmltree::Node<'_, '_>,
    diag_label: &str,
) -> Result<
    Vec<crate::forge::exemption::Exemption>,
    crate::forge::error::Located<crate::forge::error::ForgeError>,
> {
    let mut exemptions = Vec::new();
    for exempt in crate::forge::parser::sce_children(root, "exempt") {
        crate::forge::parser::read_exemption(
            &exempt,
            diag_label,
            crate::forge::model::ForgeKind::Statechart,
            "<scxml>",
            &mut exemptions,
        )?;
    }
    Ok(exemptions)
}

/// Whether `name` may name a kind of host handle (docs/adr/0111, D3): an
/// ASCII letter, then ASCII letters, digits or `_`, the one spelling every
/// backend's identifiers take as written.
fn is_host_handle_kind_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Why `handle`'s `scope` is refused among the `declared` kinds, if it is
/// (docs/adr/0111, D3): its scope names no declared kind, or following the
/// scopes from `handle` comes back to `handle` itself. `None` for a kind
/// with no scope, or whose scopes end at a kind with none; and `None` where
/// the walk meets a fault of another kind on the way (a scope further up that
/// names no declared kind, or a cycle `handle` leads into but is not on),
/// which is refused at that kind's own declaration, every declaration being
/// judged.
fn host_handle_scope_refusal(
    declared: &[crate::model::HostHandleKind],
    handle: &crate::model::HostHandleKind,
) -> Option<String> {
    let mut passed: Vec<&str> = vec![handle.kind.as_str()];
    let mut next = handle.scope.as_deref();
    while let Some(name) = next {
        if let Some(at) = passed.iter().position(|kind| *kind == name) {
            if at != 0 {
                return None;
            }
            passed.push(name);
            return Some(format!(
                "the scopes {} form a cycle, so no handle of them could be taken first",
                passed.join(" -> ")
            ));
        }
        let Some(scope) = declared.iter().find(|kind| kind.kind == name) else {
            if passed.len() > 1 {
                return None;
            }
            return Some(format!(
                "the scope names no kind this document declares; it declares {}",
                declared
                    .iter()
                    .map(|kind| kind.kind.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        };
        passed.push(name);
        next = scope.scope.as_deref();
    }
    None
}

/// Resolve the `datamodel` attribute to the data model SCE will use.
///
/// `None` is an absent attribute, whose value the spec leaves
/// platform-specific; [`Datamodel::default`] is where SCE makes that choice
/// and says why.
///
/// The two rejections are the whole reason this returns a `Result`. Before
/// it existed the attribute was read into a `String` that nothing
/// subsequently consulted, so `datamodel="xpath"` and `datamodel="typo"`
/// both compiled — their expressions handed to whatever script engine the
/// deployment happened to inject, in a language the document never named.
fn resolve_declared_datamodel(declared: Option<&str>) -> Result<Datamodel, ScxmlSemanticError> {
    let Some(declared) = declared else {
        return Ok(Datamodel::default());
    };
    Datamodel::from_attr(declared).ok_or_else(|| ScxmlSemanticError::UnsupportedDatamodel {
        declared: declared.to_string(),
        // §scxml-3.2 names `xpath` as a data model; SCE has no XPath
        // expression pipeline, so it is refused as unimplemented
        // rather than as nonsense. Any other token is a value the
        // spec permits a platform to define and SCE has not.
        kind: if declared == "xpath" {
            UnsupportedDatamodelKind::Unimplemented
        } else {
            UnsupportedDatamodelKind::Undefined
        },
        supported: Datamodel::ALL
            .iter()
            .map(|d| d.as_str().to_string())
            .collect(),
    })
}

/// Elements that need the underlying data model the Null model does not
/// have — a place to declare a variable, store into, or iterate.
///
/// The spec withholds "the elements defined in 5 Data Model and Data
/// Manipulation" wholesale, and SCE is deliberately narrower: the elements
/// listed here are refused, while `<donedata>`, `<content>` and `<param>`
/// are admitted when they carry only literals. That is an SCE extension to
/// the Null data model, recorded as one in `docs/SCE_ACCEPTED_SUBSET.md`,
/// and it is drawn where it is because the Null model withholds four
/// *languages* rather than syntax: a literal payload names no expression
/// in any of them, so refusing it would deny an author a construct that
/// needs nothing the model lacks. An expression on any of those three
/// elements is still refused — by the attribute rules below, under the
/// sub-section that actually withholds the language.
const ELEMENTS_NEEDING_A_DATA_MODEL: &[&str] = &["datamodel", "data", "assign", "foreach"];

/// Attributes that hold a value expression or a location expression,
/// paired with the language each one needs and the rule that withholds it.
const EXPRESSION_ATTRIBUTES: &[(&str, &str, &str)] = &[
    ("expr", "a value expression language", "B.1.4"),
    ("srcexpr", "a value expression language", "B.1.4"),
    ("targetexpr", "a value expression language", "B.1.4"),
    ("delayexpr", "a value expression language", "B.1.4"),
    ("eventexpr", "a value expression language", "B.1.4"),
    ("typeexpr", "a value expression language", "B.1.4"),
    ("location", "a location expression language", "B.1.3"),
    ("idlocation", "a location expression language", "B.1.3"),
];

/// Is `cond` the whole of the Null data model's boolean expression
/// language?
///
/// The boolean expression language consists of the In predicate only, and
/// has the form `In(id)`. Anything else — a comparison, a conjunction,
/// even a negated `In()` — is a language the
/// model does not have. The rule is deliberately literal: widening it to
/// "contains an In()" would readmit `In('a') && x > 1`, which is the
/// value expression language B-1-4 withholds.
fn is_null_datamodel_condition(cond: &str) -> bool {
    // §scxml-B-1-2: "The boolean expression language consists of the In
    // predicate only. It has the form 'In(id)'."
    let c = cond.trim();
    let Some(inner) = c.strip_prefix("In(").and_then(|r| r.strip_suffix(')')) else {
        return false;
    };
    // A single state reference, quoted or bare. Nested parentheses would
    // mean a call or a sub-expression, neither of which B-1-2 admits.
    !inner.contains(['(', ')', ',']) && !inner.trim().is_empty()
}

/// Does this `cond` carry native host code rather than a data model
/// expression?
///
/// SCE spells a native guard as `cond="cpp:…"` (or `kt:`) and lowers the
/// stripped body straight into the generated language — the same door
/// `<script><cpp>` goes through, so the sentence
/// [`is_native_script_block`] carries applies here unchanged: such a
/// condition names no data model expression at all, and §B.1.2 withholds
/// nothing it uses. ADR 0003 took this deliberately and pairs it with a
/// census, because an escape hatch nobody counts becomes the front door.
///
/// ⚠ Deliberately untrimmed. The sites that LOWER a native guard match a
/// literal prefix (`strip_prefix("cpp:")` below, `NATIVE_COND_PREFIXES`
/// in the generator), so admitting `" cpp:x"` here would pass a document
/// the backend then cannot lower — an admission has to match its lowering
/// exactly or it is a refusal moved downstream.
///
/// ⚠ `cond` only. Every native-prefix branch in this tree is a condition
/// or a guard; no `expr=` / `location=` attribute has one. Widening this
/// to the value-expression attributes would admit text nothing lowers.
pub(crate) fn is_native_condition(cond: &str) -> bool {
    // The prefix alone is not a guard. `cond="cpp:"` and `cond="cpp:   "`
    // carry no expression for the backend to lower, and every site that
    // lowers one pastes the stripped body straight into an `if (…)` —
    // which emits `if () {` and fails to compile, a refusal arriving in
    // generated code instead of on the document that caused it.
    //
    // ⚠ This predicate is NOT what stops `if () {` being emitted — the
    // flag set at the strip site in `parse_transition` is, and it carries
    // the same `trim()` for that reason. What the body check does here is
    // keep this answer and that one from disagreeing: `check_expression_needs`
    // and the §B.1.2 call site both read this, and a bodyless prefix
    // classified as native *here* while the strip site declines it there
    // would be two answers to one question.
    //
    // Measured 2026-09-16: an ECMAScript document could already reach the
    // generator with `cond="cpp:"` before the Null data model admitted
    // native guards at all, because this classifier waved any prefixed
    // string through on the prefix alone.
    ["cpp:", "kt:"]
        .iter()
        .any(|prefix| matches!(cond.strip_prefix(prefix), Some(body) if !body.trim().is_empty()))
}

/// Everything a backend needs in order to lower one `cond`, decided once.
///
/// ⚠ This type exists because the decision was made THREE times — in
/// `parse_transition`, in `parse_if_action`, and again per `<elseif>` —
/// and only the first of them knew about the native prefixes. An
/// `<if cond="cpp:…">` therefore reached no native arm, fell through to
/// the constant-fold arm, and emitted `if (false)`: the branch body
/// became dead code and an `<else>` beside it ran unconditionally, with
/// no diagnostic. Measured 2026-09-16 at `ec146c9f3f1e`, where the same
/// text in one document lowered to `if (this->sig_->marker() == 41)` on a
/// `<transition>` and to `if (false)` on an `<if>`.
///
/// ▶ The lesson the shape carries: an admission that lands on one door
/// and not the other fails **silently** at the second, because the second
/// door already had a fallback. Deciding once is what removes the second
/// answer, not remembering to update both.
#[derive(Debug, Default, Clone)]
pub(crate) struct ResolvedCond {
    pub cond_cpp: String,
    pub cond_cpp_transformed: String,
    pub cond_kt: String,
    pub is_pure_in_predicate: bool,
    pub is_cpp_condition: bool,
    pub is_kt_condition: bool,
    pub cond_constant: Option<bool>,
}

/// Decide how one `cond` lowers, for every backend, from one place.
///
/// The three outcomes are mutually exclusive and ordered as the backends
/// branch on them: a native guard is target source and is pasted through
/// (§B.1.2 withholds nothing it uses, ADR 0003); an `In()` predicate has
/// a direct arm on every backend (§scxml-5.9.2); anything else is a data
/// model expression, which the frontend can only answer when it is
/// constant.
pub(crate) fn resolve_cond(
    cond: &str,
    context_object_ids: &std::collections::BTreeSet<String>,
) -> ResolvedCond {
    let mut r = ResolvedCond::default();

    // The prefix alone is not a guard: `cond="cpp:"` carries no body for
    // the backend to lower, and the native arm pastes the stripped text
    // straight into `if (…)`. Leaving the flag unset sends a bodyless
    // prefix down the path any other blank `cond` takes, which is the
    // refusal it deserves rather than `if () {` in generated source.
    // `is_native_condition` carries the same `trim()` so the classifier
    // and this site cannot give two answers to one question.
    if let Some(body) = cond.strip_prefix("cpp:").filter(|b| !b.trim().is_empty()) {
        r.is_cpp_condition = true;
        r.cond_cpp = body.to_string();
        r.cond_cpp_transformed = if context_object_ids.is_empty() {
            r.cond_cpp.clone()
        } else {
            transform_cpp_code_with_named_contexts(&r.cond_cpp, context_object_ids)
        };
    } else if let Some(body) = cond.strip_prefix("kt:").filter(|b| !b.trim().is_empty()) {
        r.is_kt_condition = true;
        r.cond_kt = if context_object_ids.is_empty() {
            body.to_string()
        } else {
            transform_kt_code_with_named_contexts(body, context_object_ids)
        };
    } else if !cond.is_empty() && is_pure_in_predicate(cond) {
        r.is_pure_in_predicate = true;
        r.cond_cpp = convert_in_to_cpp(cond);
        r.cond_kt = convert_in_to_kotlin(cond);
    }

    // Decided only for the author's own language: a `cpp:` / `kt:`
    // condition is target source, and an `In()` predicate has an arm of
    // its own on every backend.
    r.cond_constant = if r.is_cpp_condition || r.is_kt_condition || r.is_pure_in_predicate {
        None
    } else {
        crate::ecmascript::constant_truthiness(cond)
    };
    r
}

/// Does this `<script>` carry native host code rather than data model
/// script text?
///
/// SCE spells a native action as `<script><cpp>…</cpp></script>` (or
/// `<kt>`, or the `urn:sce:cpp` / `urn:sce:kotlin` namespaces) and lowers
/// it straight into the generated host language — see the `is_cpp_function`
/// branch in `parse_executable_content`. Such an element names no data
/// model expression at all.
///
/// Requires *every* element child to be native: a `<script>` mixing native
/// blocks with script text still needs the language for the text.
fn is_native_script_block(node: &roxmltree::Node) -> bool {
    let mut saw_native = false;
    for child in node.children().filter(|n| n.is_element()) {
        let n = child.tag_name().name();
        let ns = child.tag_name().namespace();
        if n == "cpp" || n == "kt" || ns == Some("urn:sce:cpp") || ns == Some("urn:sce:kotlin") {
            saw_native = true;
        } else {
            return false;
        }
    }
    // Text alongside the native blocks is data model script.
    saw_native
        && node
            .children()
            .filter(|n| n.is_text())
            .all(|n| n.text().unwrap_or("").trim().is_empty())
}

/// Refuse constructs the declared data model has no language for.
///
/// Only the Null data model withholds anything today, and the spec says
/// what: `In()` is the entire boolean expression language, there is no
/// location or value expression language, no scripting language, and
/// `<foreach>` plus the data-manipulation elements are unsupported. Each
/// rule is reported
/// under its own sub-section because they are separate absences — an
/// author who wrote `<param expr=…>` needs B-1-4, one who wrote `<script>`
/// needs B-1-5, and telling both of them "the null data model is empty"
/// names none of it.
///
/// Walks only SCXML-namespace elements: `sce:` extensions are governed by
/// `docs/SCE_ACCEPTED_SUBSET.md`, not by Appendix B. A nested `<scxml>`
/// (an inline `<invoke>` document) is skipped with its subtree — it
/// declares its own data model and is validated when it is parsed as the
/// document it is.
fn enforce_datamodel_languages(
    root: &roxmltree::Node,
    datamodel: Datamodel,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    // §scxml-B-1 withholds four languages one sub-section at a time:
    // §scxml-B-1-1 the underlying data model, §scxml-B-1-2 every boolean
    // expression but `In(id)`, §scxml-B-1-3 location expressions,
    // §scxml-B-1-4 value expressions, §scxml-B-1-5 scripting. §scxml-B-1-7
    // withholds `<foreach>` and the §scxml-5 elements wholesale; the
    // narrowing SCE draws against that one is on
    // `ELEMENTS_NEEDING_A_DATA_MODEL`.
    if datamodel != Datamodel::Null {
        return Ok(());
    }
    // Each refusal is placed where its `actual` begins, as
    // SCE_ERROR_CONTRACT.md §2.2 defines `col`: the refused element's name
    // in its start tag, or the attribute value holding the refused value.
    let refused = |node: &roxmltree::Node, err: ScxmlSemanticError| {
        crate::forge::parser::located(node, diag_label, err)
    };

    let mut stack: Vec<roxmltree::Node> = root.children().filter(|n| n.is_element()).collect();
    while let Some(node) = stack.pop() {
        if node.tag_name().namespace() != root.tag_name().namespace() {
            continue;
        }
        let name = node.tag_name().name();
        // A nested inline document owns its own datamodel declaration.
        if name == "scxml" {
            continue;
        }

        // `<script><cpp>…</cpp></script>` / `<kt>` is SCE's native host
        // action (§2.11), not the data model's scripting language: the
        // parser lowers it to host code and no script engine evaluates
        // it. §B-1-5 withholds a scripting language, and a document that
        // uses none is entitled to say so — rejecting this would push
        // honestly engine-free documents onto the scripting tier to
        // satisfy a rule about a language they never used.
        if name == "script" && is_native_script_block(&node) {
            continue;
        }

        // A `<script>` that is not a native block carries data model
        // script text, which B-1-5 has no language for.
        if name == "script" {
            return Err(refused(
                &node,
                ScxmlSemanticError::NullDatamodelForbidsConstruct {
                    construct: "<script>".to_string(),
                    needs: "a scripting language".to_string(),
                    rule: "B.1.5".to_string(),
                    state: owning_state(&node),
                    observed: Some(name.to_string()),
                },
            ));
        }

        if ELEMENTS_NEEDING_A_DATA_MODEL.contains(&name) {
            return Err(refused(
                &node,
                ScxmlSemanticError::NullDatamodelForbidsConstruct {
                    construct: format!("<{name}>"),
                    needs: "the underlying data model it declares or writes to".to_string(),
                    rule: "B.1.1".to_string(),
                    state: owning_state(&node),
                    observed: Some(name.to_string()),
                },
            ));
        }

        for (attr, needs, rule) in EXPRESSION_ATTRIBUTES {
            if let Some(value) = node.attribute(*attr) {
                let written = attribute_as_written(&node, attr)
                    .expect("the attribute `node.attribute` just returned");
                return Err(refused(
                    &node,
                    ScxmlSemanticError::NullDatamodelForbidsConstruct {
                        construct: format!("{attr}=\"{value}\""),
                        needs: (*needs).to_string(),
                        rule: (*rule).to_string(),
                        state: owning_state(&node),
                        observed: (!written.is_empty()).then(|| written.to_string()),
                    },
                ));
            }
        }

        if let Some(cond) = node.attribute("cond") {
            // A native guard is admitted for the reason `<script><cpp>` is
            // admitted a few lines up: it is not a data model expression,
            // so B.1.2 withholds nothing it uses. The asymmetry this closes
            // was reported by a consumer whose documents pair `cpp:` guards
            // with `datamodel="null"` and were refused while the `<script>`
            // form beside them passed (ADR 0003).
            if !is_null_datamodel_condition(cond) && !is_native_condition(cond) {
                let written = attribute_as_written(&node, "cond")
                    .expect("the attribute `node.attribute` just returned");
                return Err(refused(
                    &node,
                    ScxmlSemanticError::NullDatamodelForbidsConstruct {
                        construct: format!("cond=\"{cond}\""),
                        needs: "a boolean expression language beyond In()".to_string(),
                        rule: "B.1.2".to_string(),
                        state: owning_state(&node),
                        observed: (!written.is_empty()).then(|| written.to_string()),
                    },
                ));
            }
        }

        stack.extend(node.children().filter(|n| n.is_element()));
    }
    Ok(())
}

/// The state a refused construct belongs to: the nearest state element
/// holding it, and a `<final>` is one as much as a `<state>` or a
/// `<parallel>` — a construct in a final state's `<onentry>` or
/// `<donedata>` names that state, not the one around it.
pub(crate) fn owning_state(node: &roxmltree::Node) -> String {
    match node
        .ancestors()
        .find(|ancestor| is_scxml_state_element(ancestor))
    {
        Some(state) => match state.attribute("id") {
            Some(id) => id.to_string(),
            // A state that names no id has one given to it (`assign_anonymous_state_ids`),
            // which an author never wrote: name it by where it stands.
            None => format!(
                "<{} at line {}>",
                state.tag_name().name(),
                state.document().place_at(state.range().start).row
            ),
        },
        None => String::new(),
    }
}

/// The member of `_event` an expression reads other than `data`, `origin` and `invokeid`,
/// when it reads one: `name` of `_event.name === 'x'`, outside the string literals the
/// expression holds.
fn event_metadata_member(expression: &str) -> Option<String> {
    /// The members of `_event` a machine of this data model holds: the payload, and the
    /// origin and the invokeid of the event it processes.
    const EVENT_MEMBERS_READ: [&str; 3] = ["data", "origin", "invokeid"];
    let bytes = expression.as_bytes();
    let mut quote: Option<u8> = None;
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        match quote {
            Some(open) => {
                if byte == b'\\' {
                    at += 1;
                } else if byte == open {
                    quote = None;
                }
            }
            None if byte == b'\'' || byte == b'"' => quote = Some(byte),
            None if expression[at..].starts_with("_event.") => {
                let before_is_name = at > 0
                    && (bytes[at - 1].is_ascii_alphanumeric()
                        || bytes[at - 1] == b'_'
                        || bytes[at - 1] == b'.');
                let after = &expression[at + "_event.".len()..];
                let member: String = after
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !before_is_name
                    && !member.is_empty()
                    && !EVENT_MEMBERS_READ.contains(&member.as_str())
                {
                    return Some(member);
                }
                at += "_event.".len() - 1;
            }
            None => {}
        }
        at += 1;
    }
    None
}

/// docs/adr/0172, D1a: the range the input `<data id="{id}">` declares with
/// `sce:range-min` and `sce:range-max`, an end left out at its type's own;
/// `None` where neither is written. A bound is an integer of the input's type,
/// the most value is at least the least, and only an input of a fixed-width
/// integer has a range: each is refused as `validation/input-range`, placed on
/// the bound as written. `value_type` is the input's type, which
/// [`enforce_static_datamodel`] has held to a fixed-width integer, `bool` or an
/// enum.
fn input_range(
    data: &roxmltree::Node,
    id: &str,
    value_type: Option<&crate::forge::model::AlgorithmValueType>,
    source_name: &str,
) -> Result<
    Option<crate::model::InputRange>,
    crate::forge::error::Located<crate::forge::error::ForgeError>,
> {
    declared_range(data, value_type, "an input").map_err(|refusal| {
        crate::forge::parser::located(
            data,
            source_name,
            crate::forge::error::ValidationError::InputRange {
                input: id.to_string(),
                attr: format!("sce:{}", refusal.attr),
                written: refusal.written,
                rule: refusal.rule,
            },
        )
    })
}

/// docs/adr/0206, D1: the range the open value `data` declares, read as an
/// input's is ([`declared_range`]), each end left out at its type's own, which
/// [`enforce_static_datamodel`] has held to `uint8`, `uint16` or `uint32`. Its
/// most is the build maximum of every bound naming it, and its least the value
/// at which the build proves what such a bound's place holds. A range that is no
/// range of the value is a rule of its declaration, `scxml/static-datamodel-rule`,
/// placed on the bound as written.
fn open_value_range(
    data: &roxmltree::Node,
    value_type: Option<&crate::forge::model::AlgorithmValueType>,
    datamodel: Datamodel,
    source_name: &str,
) -> Result<crate::model::InputRange, crate::forge::error::Located<crate::forge::error::ForgeError>>
{
    let whole = || {
        value_type
            .and_then(|ty| ty.scalar())
            .and_then(crate::forge::model::SceType::int_value_range)
            .map(|(min, max)| crate::model::InputRange { min, max })
    };
    match declared_range(data, value_type, "an open value") {
        Ok(range) => Ok(range.or_else(whole).unwrap_or(crate::model::InputRange {
            min: 0,
            max: i128::from(u32::MAX),
        })),
        Err(refusal) => Err(crate::forge::parser::located(
            data,
            source_name,
            ScxmlSemanticError::StaticDatamodelRule {
                construct: format!("sce:{}=\"{}\"", refusal.attr, refusal.written),
                datamodel: datamodel.as_str().to_string(),
                rule: refusal.rule,
                state: owning_state(data),
                observed: Some(refusal.written),
            },
        )),
    }
}

/// docs/adr/0116, the amendment of 2026-12-27: the name `data` settles the value
/// of its deployment under (`sce:settled`), where it has one. A store keeps the
/// value by the name and compares it with the next start's, so the name is
/// words of lower case parted by dots and the value a text or a variant of an
/// enum. Whatever else is written there is a rule of the declaration,
/// `scxml/static-datamodel-rule`, placed on the attribute; and on a `<data>` the
/// deployment gives no value to, the attribute is read by nothing and refused as
/// unread.
fn settled_name(
    data: &roxmltree::Node,
    value_type: Option<&crate::forge::model::AlgorithmValueType>,
    datamodel: Datamodel,
    source_name: &str,
) -> Result<Option<String>, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::model::{AlgorithmValueType, SceType};

    let Some(written) = crate::sce_attr::read(data, "settled") else {
        return Ok(None);
    };
    let word = |word: &str| {
        word.starts_with(|c: char| c.is_ascii_lowercase())
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    let rule = if !written.split('.').all(word) {
        "sce:settled is the name a server's store keeps the value under, words of a-z, 0-9 and _ \
         that begin with a letter, parted by dots (`identity.issuer`)"
    } else if !matches!(
        value_type,
        Some(AlgorithmValueType::Text { .. } | AlgorithmValueType::Scalar(SceType::Enum(_)))
    ) {
        "a value is settled by comparing it with the one a store holds and saying both, so its \
         sce:type is a string or an enum"
    } else {
        return Ok(Some(written.to_string()));
    };
    Err(crate::forge::parser::located(
        data,
        source_name,
        ScxmlSemanticError::StaticDatamodelRule {
            construct: format!("sce:settled=\"{written}\""),
            datamodel: datamodel.as_str().to_string(),
            rule: rule.to_string(),
            state: owning_state(data),
            observed: Some(written.to_string()),
        },
    ))
}

/// docs/adr/0206, D1: each open value among `variables`, as `(id, least, most)`
/// of its range: what a bound naming it is bound to ([`bind_open_bounds`]).
fn open_values<'v>(variables: impl IntoIterator<Item = &'v Variable>) -> Vec<(String, u32, u32)> {
    variables
        .into_iter()
        .filter(|variable| variable.from_open)
        .filter_map(|variable| {
            let range = variable.open_range?;
            Some((
                variable.id.clone(),
                u32::try_from(range.min).ok()?,
                u32::try_from(range.max).ok()?,
            ))
        })
        .collect()
}

/// docs/adr/0206, D2: `variable`'s type with each open bound (`[@room]`) given
/// the least and the most of the open value it names among `opens`
/// ([`open_values`]), the place every judgement of the type reads it at. A
/// value the machine is handed (a value the deployment supplies, an input, an
/// open value itself) is read at a bound the build fixes, so an open bound in
/// its type stands where none does; and one naming no open value of the
/// document names nothing. Each is `validation/open-bound-misplaced`, placed on
/// the type as written in `data`.
fn bind_open_bounds(
    data: &roxmltree::Node,
    variable: &mut Variable,
    opens: &[(String, u32, u32)],
    source_name: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    let Some(ty) = variable.value_type.take() else {
        return Ok(());
    };
    let first = ty.open_values_named().first().map(|name| name.to_string());
    let Some(first) = first else {
        variable.value_type = Some(ty);
        return Ok(());
    };
    let refused = |rule: String| {
        crate::forge::parser::located(
            data,
            source_name,
            crate::forge::error::ValidationError::OpenBoundMisplaced {
                element: format!("<data id=\"{}\">", variable.id),
                attr: "sce:type".to_string(),
                value: crate::sce_attr::read(data, "type")
                    .unwrap_or("")
                    .trim()
                    .to_string(),
                rule,
            },
        )
    };
    let handed = if variable.from_deployment {
        Some("a value the deployment supplies")
    } else if variable.is_input() {
        Some("an input")
    } else if variable.from_open {
        Some("an open value")
    } else {
        None
    };
    if let Some(handed) = handed {
        return Err(refused(format!(
            "`{}` is {handed}, which the machine is handed at a bound the build fixes, \
             since its reader's largest encoding is fixed at build: `[@{first}]` bounds a \
             variable of the machine's own (docs/adr/0206, D2)",
            variable.id
        )));
    }
    let bound = ty.bind_open_values(&|name| {
        opens
            .iter()
            .find(|(id, _, _)| id == name)
            .map(|(_, least, most)| (*least, *most))
    });
    match bound {
        Ok(ty) => {
            variable.value_type = Some(ty);
            Ok(())
        }
        Err(name) => Err(refused(format!(
            "`@{name}` names no open value of the document: an open bound names the id of a \
             <data sce:from=\"open\"> of the document's own <datamodel> (docs/adr/0206, D2)"
        ))),
    }
}

/// Why a range a `<data>` declares is no range of it ([`declared_range`]):
/// `attr` is the attribute refused, without its prefix, `written` its value as
/// written and `rule` what it breaks.
struct RangeRefusal {
    attr: &'static str,
    written: String,
    rule: String,
}

/// The range `data` declares with `sce:range-min` and `sce:range-max`, an end
/// left out at its type's own; `None` where neither is written. A bound is an
/// integer of the type, the most value is at least the least, and only a value
/// of a fixed-width integer has a range. `what` names the value in a refusal's
/// rule (`an input`, `an open value`): one reading for each declaration that
/// takes a range (docs/adr/0172, D1a; docs/adr/0206, D1).
fn declared_range(
    data: &roxmltree::Node,
    value_type: Option<&crate::forge::model::AlgorithmValueType>,
    what: &str,
) -> Result<Option<crate::model::InputRange>, RangeRefusal> {
    let written = |attr: &'static str| crate::sce_attr::read(data, attr).map(|text| (attr, text));
    let min = written("range-min");
    let max = written("range-max");
    let Some((first_attr, first_text)) = min.or(max) else {
        return Ok(None);
    };
    let refused = |attr: &'static str, text: &str, rule: String| RangeRefusal {
        attr,
        written: text.to_string(),
        rule,
    };
    let held = value_type.and_then(|ty| ty.scalar());
    let Some((ty, (least, most))) =
        held.and_then(|ty| ty.int_value_range().map(|values| (ty, values)))
    else {
        let declared = crate::sce_attr::read(data, "type").unwrap_or("").trim();
        return Err(refused(
            first_attr,
            first_text,
            format!(
                "a range bounds {what} of a fixed-width integer, and sce:type '{declared}' is \
                 none"
            ),
        ));
    };
    let read = |attr: &'static str, text: &str| {
        crate::forge::model::parse_int_literal(text.trim())
            .filter(|value| (least..=most).contains(value))
            .ok_or_else(|| {
                refused(
                    attr,
                    text,
                    format!(
                        "a bound of {what}'s range is an integer in {least}..={most} ({})",
                        ty.as_attr()
                    ),
                )
            })
    };
    let lo = min.map(|(attr, text)| read(attr, text)).transpose()?;
    let hi = max.map(|(attr, text)| read(attr, text)).transpose()?;
    if let (Some(lo), Some(hi), Some((_, lo_text)), Some((hi_attr, hi_text))) = (lo, hi, min, max) {
        if lo > hi {
            return Err(refused(
                hi_attr,
                hi_text,
                format!(
                    "a range's most value is at least its least, \
                     sce:range-min=\"{lo_text}\""
                ),
            ));
        }
    }
    Ok(Some(crate::model::InputRange {
        min: lo.unwrap_or(least),
        max: hi.unwrap_or(most),
    }))
}

/// Refuse what SCE's statically typed data model does not accept
/// (docs/SCE_ACCEPTED_SUBSET.md §2.15).
///
/// Under `sce-static` a variable is a native field of the generated
/// machine, so its type must be written (`sce:type`) and its initial value
/// must be an expression the Forge expression language types — neither
/// `src`, which is read at run time, nor in-line content, which has no
/// type, can give it one. `<script>` text needs a scripting language this
/// model does not have; a native `<script><cpp>` / `<kt>` block is admitted
/// for the reason [`enforce_datamodel_languages`] admits it.
///
/// Under any other data model this enforces nothing. An `sce:type` there is
/// not stray: with `sce:direction` it is the statechart's typed input and
/// output declaration the authoring tool drives a machine through
/// (`tools/authoring`), so it is read — only not as a field type.
/// A `<data sce:kind>` declares a kind, not a variable, and is left to its
/// own rules. Walks SCXML-namespace elements only, and skips a nested
/// `<scxml>`, which declares its own data model.
fn enforce_static_datamodel(
    root: &roxmltree::Node,
    datamodel: Datamodel,
    test_component: bool,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::model::SCE_NAMESPACE;

    if datamodel != Datamodel::SceStatic {
        return Ok(());
    }
    // Each refusal is placed on `node` where its `observed` begins
    // (SCE_ERROR_CONTRACT.md §2.2): in the attribute that holds it, or the
    // element's name in its start tag.
    let refused =
        |construct: String, rule: &str, node: &roxmltree::Node, observed: Option<String>| {
            crate::forge::parser::located(
                node,
                diag_label,
                ScxmlSemanticError::StaticDatamodelRule {
                    construct,
                    datamodel: datamodel.as_str().to_string(),
                    rule: rule.to_string(),
                    state: owning_state(node),
                    observed,
                },
            )
        };

    let mut stack: Vec<roxmltree::Node> = root.children().filter(|n| n.is_element()).collect();
    while let Some(node) = stack.pop() {
        if node.tag_name().namespace() != root.tag_name().namespace() {
            continue;
        }
        let name = node.tag_name().name();
        if name == "scxml" {
            continue;
        }

        // An expression of this data model reads the payload of an event, its origin
        // (docs/adr/0113, D2, amended; docs/adr/0214, the amendment of 2026-12-09, S15) and
        // its invokeid (docs/adr/0240, D2), and no other member of `_event`: the generated
        // machine has no `_event` of its own to read the rest of the metadata (the name, the
        // type…) from, so an expression that names one would be written into the code as it
        // stands, and refused only by the compiler of the generated language, or not at all.
        // The origin and the invokeid are the ones the machine holds while it processes the
        // event; a lane whose machine holds none refuses a document that reads one, by its
        // name, where it lowers it (`crate::forge::static_lowering::refuse_event_origin` and
        // `refuse_event_invokeid`).
        for attribute in ["cond", "expr"] {
            if let Some(written) = attribute_as_written(&node, attribute) {
                if let Some(member) = event_metadata_member(written) {
                    return Err(refused(
                        format!("{attribute}=\"{written}\""),
                        "a machine of this data model reads the payload of an event \
                         (`_event.data.<field>`), its origin (`_event.origin`) and its invokeid \
                         (`_event.invokeid`), and no other member of `_event`: the rest of the \
                         metadata of an event is not lowered, so it has nothing to read it from",
                        &node,
                        Some(format!("_event.{member}")),
                    ));
                }
            }
        }

        if name == "data" && crate::sce_attr::read(&node, "kind").is_none() {
            let id = node.attribute("id").unwrap_or("");
            // docs/adr/0151, D9: a variable that holds the value of a view is of
            // the record the build derives for that value, which the tables it
            // binds give whole and nothing else writes: it declares no type and
            // takes no initial value, no source, no in-line content, and is no
            // input. Its `<sce:bind>` children are read with the variable.
            if let Some(view) = attribute_as_written_ns(&node, Some(SCE_NAMESPACE), "view") {
                const HELD: &str = "a variable that holds a view is of the record the build \
                                    derives for the view's value, which only the tables it binds \
                                    write: it takes no sce:type, no expr, no src, no sce:from and \
                                    no in-line content, and is no input (docs/adr/0151, D9)";
                if view.trim().is_empty() {
                    return Err(refused(
                        format!("<data id=\"{id}\" sce:view=\"\">"),
                        "sce:view names the alias the document imports the view under",
                        &node,
                        Some(name.to_string()),
                    ));
                }
                for attribute in ["expr", "src"] {
                    if let Some(written) = attribute_as_written(&node, attribute) {
                        return Err(refused(
                            format!("{attribute}=\"{written}\""),
                            HELD,
                            &node,
                            (!written.is_empty()).then(|| written.to_string()),
                        ));
                    }
                }
                for attribute in ["type", "from"] {
                    if let Some(written) =
                        attribute_as_written_ns(&node, Some(SCE_NAMESPACE), attribute)
                    {
                        return Err(refused(
                            format!("sce:{attribute}=\"{written}\""),
                            HELD,
                            &node,
                            (!written.is_empty()).then(|| written.to_string()),
                        ));
                    }
                }
                if let Some(written) =
                    attribute_as_written_ns(&node, Some(SCE_NAMESPACE), "direction")
                        .filter(|written| written.trim() == "in")
                {
                    return Err(refused(
                        format!("sce:direction=\"{written}\""),
                        HELD,
                        &node,
                        Some(written.to_string()),
                    ));
                }
                if !character_data(&node).trim().is_empty() {
                    return Err(refused(
                        format!("<data id=\"{id}\" sce:view=\"{view}\"> with in-line text"),
                        HELD,
                        &node,
                        Some(name.to_string()),
                    ));
                }
                continue;
            }
            if attribute_as_written_ns(&node, Some(SCE_NAMESPACE), "type").is_none() {
                return Err(refused(
                    format!("<data id=\"{id}\">"),
                    "every <data> declares its type with sce:type",
                    &node,
                    Some(name.to_string()),
                ));
            }
            // `out` publishes a variable to the host and `internal` keeps it
            // the machine's own. `in` declares an input (docs/adr/0172, D1): a
            // value the host holds, which the machine samples when each turn
            // opens and never writes, so it has no value of the document's and
            // is of a type the host hands by value.
            let input = attribute_as_written_ns(&node, Some(SCE_NAMESPACE), "direction")
                .is_some_and(|written| written.trim() == "in");
            if let Some(written) = attribute_as_written(&node, "src") {
                return Err(refused(
                    format!("src=\"{written}\""),
                    "a variable's initial value is its expr, written in the Forge \
                     expression language — src is read at run time and has no type",
                    &node,
                    (!written.is_empty()).then(|| written.to_string()),
                ));
            }
            // docs/adr/0111, D3: a variable of a host handle's type holds the
            // index of a handle the host took and told the machine of in an
            // event. It starts naming no entry, so it takes no initial value of
            // the document's, no other source and no bound, and the host
            // hands it in no input.
            let handle_type =
                crate::sce_attr::read(&node, "type")
                    .map(str::trim)
                    .filter(|written| {
                        written.starts_with(crate::model::HOST_HANDLE_TYPE_PREFIX)
                            || written.starts_with(crate::model::LINK_TYPE_PREFIX)
                    });
            if let Some(handle_type) = handle_type {
                const HANDLE: &str = "a host handle's variable starts naming no entry and \
                                      holds only an index the host took and told the machine of \
                                      in an event: it takes no expr, no sce:from, no bound, no \
                                      <sce:set> and no in-line content, and is no input \
                                      (docs/adr/0111, D3)";
                // docs/adr/0111, D1: a variable of a link's handle type holds the
                // handle the machine's link table minted for an instance and told
                // the machine of in an event, under the same rules.
                const LINK: &str = "a link's handle variable starts naming no instance and \
                                    holds only a handle the machine's link table minted and \
                                    told it of in an event: it takes no expr, no sce:from, no \
                                    bound, no <sce:set> and no in-line content, and is no input \
                                    (docs/adr/0111, D1)";
                let rule = if handle_type.starts_with(crate::model::LINK_TYPE_PREFIX) {
                    LINK
                } else {
                    HANDLE
                };
                if let Some(written) = attribute_as_written(&node, "expr") {
                    return Err(refused(
                        format!("expr=\"{written}\""),
                        rule,
                        &node,
                        (!written.is_empty()).then(|| written.to_string()),
                    ));
                }
                for attribute in ["from", "capacity", "limit"] {
                    if let Some(written) =
                        attribute_as_written_ns(&node, Some(SCE_NAMESPACE), attribute)
                    {
                        return Err(refused(
                            format!("sce:{attribute}=\"{written}\""),
                            rule,
                            &node,
                            (!written.is_empty()).then(|| written.to_string()),
                        ));
                    }
                }
                if input {
                    return Err(refused(
                        "sce:direction=\"in\"".to_string(),
                        rule,
                        &node,
                        Some("in".to_string()),
                    ));
                }
                let builds = node.children().any(|n| {
                    n.is_element()
                        && n.tag_name().namespace() == Some(SCE_NAMESPACE)
                        && n.tag_name().name() == "set"
                });
                if builds || !character_data(&node).trim().is_empty() {
                    return Err(refused(
                        format!("<data id=\"{id}\" sce:type=\"{handle_type}\"> with content"),
                        rule,
                        &node,
                        Some(name.to_string()),
                    ));
                }
                continue;
            }
            // docs/adr/0109, D12: a value the deployment supplies. The
            // deployment is the one source a `<data>` names; the value has no
            // initial value of the document's, so it takes no expr, no
            // `<sce:set>` and no in-line content, and it holds the deployment's
            // value from the start on. Its type is bounded as any variable's.
            // docs/adr/0114, D1: a value held to the journal's facts, a fold
            // of the entries the session said or took in. It takes its initial
            // value as any variable does; what writes it after is judged with
            // the transitions (`crate::forge::journal`).
            let (from_deployment, from_journal, from_open) =
                match attribute_as_written_ns(&node, Some(SCE_NAMESPACE), "from") {
                    None => (false, false, false),
                    Some(written) if written.trim() == crate::model::DEPLOYMENT_SOURCE => {
                        (true, false, false)
                    }
                    Some(written) if written.trim() == crate::model::JOURNAL_SOURCE => {
                        (false, true, false)
                    }
                    Some(written) if written.trim() == crate::model::OPEN_SOURCE => {
                        (false, false, true)
                    }
                    Some(written) => {
                        return Err(refused(
                            format!("sce:from=\"{written}\""),
                            "sce:from names where a variable's value comes from: `deployment`, \
                             the value the machine's deployment supplies, `journal`, a fold of \
                             the facts of the session's journal, or `open`, a value whoever \
                             opens the machine gives once",
                            &node,
                            Some(written.to_string()),
                        ))
                    }
                };
            if from_journal && test_component {
                return Err(refused(
                    format!("<data id=\"{id}\" sce:from=\"journal\">"),
                    "a test component is no session of a keyed pool, and keeps no journal \
                     whose facts a value could be held to",
                    &node,
                    Some(name.to_string()),
                ));
            }
            if from_deployment && test_component {
                return Err(refused(
                    format!("<data id=\"{id}\" sce:from=\"deployment\">"),
                    "a test component is started by the test system, which gives it the \
                     suite's module parameters and no deployment's values: declare the value \
                     a module parameter",
                    &node,
                    Some(name.to_string()),
                ));
            }
            if from_deployment {
                // The host gave the value; publishing it would hand the host
                // back what it gave, and nothing reads a deployment value
                // back.
                if let Some(written) =
                    attribute_as_written_ns(&node, Some(SCE_NAMESPACE), "direction")
                        .filter(|written| written.trim() == "out")
                {
                    return Err(refused(
                        format!("sce:direction=\"{written}\""),
                        "a value the deployment supplies is the host's input to the machine, \
                         not the machine's output: it is not published",
                        &node,
                        Some(written.to_string()),
                    ));
                }
                if let Some(written) = attribute_as_written(&node, "expr") {
                    return Err(refused(
                        format!("expr=\"{written}\""),
                        "a value the deployment supplies has no initial value of the \
                         document's: the deployment gives it before the machine starts, so it \
                         takes no expr",
                        &node,
                        (!written.is_empty()).then(|| written.to_string()),
                    ));
                }
                let builds = node.children().any(|n| {
                    n.is_element()
                        && n.tag_name().namespace() == Some(SCE_NAMESPACE)
                        && n.tag_name().name() == "set"
                });
                if builds || !character_data(&node).trim().is_empty() {
                    return Err(refused(
                        format!("<data id=\"{id}\" sce:from=\"deployment\"> with content"),
                        "a value the deployment supplies has no initial value of the \
                         document's: the deployment gives it whole, so it takes no <sce:set> \
                         and no in-line content",
                        &node,
                        Some(name.to_string()),
                    ));
                }
            }
            // docs/adr/0206, D1: an open value, given once by whoever opens the
            // machine and held for its life. The document gives it no value, so
            // it takes no expr, no `<sce:set>` and no in-line content; it is
            // neither published nor sampled at a turn, so it takes no
            // sce:direction; a machine is opened once, so it is declared in the
            // document's own datamodel and not a state's; and a bound it sets
            // is a 32-bit count, so it is an unsigned integer of at most 32
            // bits. Its range is read with the variable (`open_value_range`).
            if from_open {
                const OPENED: &str = "an open value is given once by whoever opens the machine \
                                      and held for its life: it takes no expr, no \
                                      sce:direction, no <sce:set> and no in-line content, is \
                                      declared in the document's own <datamodel>, and is a \
                                      uint8, a uint16 or a uint32 (docs/adr/0206, D1)";
                if test_component {
                    return Err(refused(
                        format!("<data id=\"{id}\" sce:from=\"open\">"),
                        "a test component is started by the test system, which gives it the \
                         suite's module parameters and opens it with no values of its own: \
                         declare the value a module parameter",
                        &node,
                        Some(name.to_string()),
                    ));
                }
                if let Some(written) = attribute_as_written(&node, "expr") {
                    return Err(refused(
                        format!("expr=\"{written}\""),
                        OPENED,
                        &node,
                        (!written.is_empty()).then(|| written.to_string()),
                    ));
                }
                if let Some(written) =
                    attribute_as_written_ns(&node, Some(SCE_NAMESPACE), "direction")
                {
                    return Err(refused(
                        format!("sce:direction=\"{written}\""),
                        OPENED,
                        &node,
                        (!written.is_empty()).then(|| written.to_string()),
                    ));
                }
                let builds = node.children().any(|n| {
                    n.is_element()
                        && n.tag_name().namespace() == Some(SCE_NAMESPACE)
                        && n.tag_name().name() == "set"
                });
                if builds || !character_data(&node).trim().is_empty() {
                    return Err(refused(
                        format!("<data id=\"{id}\" sce:from=\"open\"> with content"),
                        OPENED,
                        &node,
                        Some(name.to_string()),
                    ));
                }
                let top_level = node
                    .parent()
                    .is_some_and(|datamodel| datamodel.parent() == Some(*root));
                if !top_level {
                    return Err(refused(
                        format!("<data id=\"{id}\" sce:from=\"open\">"),
                        OPENED,
                        &node,
                        Some(name.to_string()),
                    ));
                }
                let written = crate::sce_attr::read(&node, "type").unwrap_or("").trim();
                if !matches!(
                    crate::forge::model::SceType::from_attr(written),
                    Some(
                        crate::forge::model::SceType::Uint8
                            | crate::forge::model::SceType::Uint16
                            | crate::forge::model::SceType::Uint32
                    )
                ) {
                    return Err(refused(
                        format!("sce:type=\"{written}\""),
                        OPENED,
                        &node,
                        Some(written.to_string()),
                    ));
                }
            }
            // docs/adr/0172, D1: an input has one source, the host, and holds
            // its value and no other; a test component's values are the
            // suite's module parameters, so it declares none. Its type is one
            // the host hands by value at each turn.
            if input {
                if let Some(from) = attribute_as_written_ns(&node, Some(SCE_NAMESPACE), "from") {
                    return Err(refused(
                        format!("sce:from=\"{from}\""),
                        "an input's value is its host's (sce:direction=\"in\"), and a value has \
                         one source: sce:from names another",
                        &node,
                        Some(from.to_string()),
                    ));
                }
                if test_component {
                    return Err(refused(
                        format!("<data id=\"{id}\" sce:direction=\"in\">"),
                        "a test component is started by the test system, which gives it the \
                         suite's module parameters and no host's inputs: declare the value a \
                         module parameter",
                        &node,
                        Some(name.to_string()),
                    ));
                }
                let initialized = |what: &str, actual: Option<String>| {
                    crate::forge::parser::located(
                        &node,
                        diag_label,
                        crate::forge::error::ValidationError::InputInitialized {
                            input: id.to_string(),
                            what: what.to_string(),
                            actual,
                        },
                    )
                };
                if let Some(expr) = node.attribute("expr") {
                    return Err(initialized(
                        "expr",
                        (!expr.trim().is_empty()).then(|| expr.to_string()),
                    ));
                }
                let builds = node.children().any(|n| {
                    n.is_element()
                        && n.tag_name().namespace() == Some(SCE_NAMESPACE)
                        && n.tag_name().name() == "set"
                });
                if builds {
                    return Err(initialized("<sce:set>", None));
                }
                if !character_data(&node).trim().is_empty() {
                    return Err(initialized("in-line content", None));
                }
                let written = crate::sce_attr::read(&node, "type").unwrap_or("");
                let held = crate::forge::model::SceType::from_attr(written.trim());
                if !matches!(
                    held,
                    Some(
                        crate::forge::model::SceType::Uint8
                            | crate::forge::model::SceType::Uint16
                            | crate::forge::model::SceType::Uint32
                            | crate::forge::model::SceType::Uint64
                            | crate::forge::model::SceType::Int8
                            | crate::forge::model::SceType::Int16
                            | crate::forge::model::SceType::Int32
                            | crate::forge::model::SceType::Int64
                            | crate::forge::model::SceType::Bool
                            | crate::forge::model::SceType::Enum(_)
                    )
                ) {
                    return Err(crate::forge::parser::located(
                        &node,
                        diag_label,
                        crate::forge::error::ValidationError::InputType {
                            input: id.to_string(),
                            written: written.to_string(),
                        },
                    ));
                }
            }
            // The type as the one type grammar reads it (docs/adr/0086). A text
            // that is no type is the variable's reader's to refuse, by name; the
            // rules below are of the shapes it can be. A bound may name an open
            // value here (docs/adr/0206, D2), which the reader binds or refuses.
            let read = crate::sce_attr::read(&node, "type")
                .map(crate::forge::value_type::WrittenType::read_admitting_open);
            // A type whose key is no key holds a map or a set (docs/adr/0108,
            // D1): its shape is a map's, and its refusal the reader's, which
            // names the key.
            let key_refused = matches!(
                read,
                Some(Err(crate::forge::value_type::TypeRefusal::NotAKey { .. }))
            );
            let written = read.and_then(Result::ok);
            // The outermost bound written in the type's bracket, which states
            // what `sce:capacity` states (docs/adr/0086, section 1.3).
            let bracket = written
                .as_ref()
                .and_then(|w| w.outer_bound())
                .is_some_and(Option::is_some);
            // A record variable is built whole from its `<sce:set>`
            // children, as an algorithm's record local is (SCE_FORGE.md
            // §4.12): those children are its initial value, so it takes no
            // `expr`, and they are not the untyped content refused below. A
            // union variable is built the same way, its tag and then the
            // fields of that case (docs/adr/0092, section 6.1 item 5); the
            // judge holds the children to that rule.
            // A value of a member of an inductive document is built whole the
            // same way, as the record or the union its member is
            // (docs/adr/0164, D6).
            let is_record = matches!(
                written,
                Some(
                    crate::forge::value_type::WrittenType::Record { .. }
                        | crate::forge::value_type::WrittenType::Union { .. }
                        | crate::forge::value_type::WrittenType::Inductive { .. }
                )
            );
            if is_record {
                if let Some(written) = attribute_as_written(&node, "expr") {
                    return Err(refused(
                        format!("expr=\"{written}\""),
                        "a record variable is built from one <sce:set> per field of its \
                         schema, not from an expr",
                        &node,
                        (!written.is_empty()).then(|| written.to_string()),
                    ));
                }
                if !character_data(&node).trim().is_empty() {
                    return Err(refused(
                        format!("<data id=\"{id}\"> with in-line text"),
                        "a record variable is built from one <sce:set> per field of its \
                         schema — in-line text has no type",
                        &node,
                        Some(name.to_string()),
                    ));
                }
                stack.extend(node.children().filter(|n| n.is_element()));
                continue;
            }
            // A list variable starts empty and is filled by `<sce:append>`,
            // as an algorithm's list local is (SCE_FORGE.md §4.12): it takes
            // a bound instead of an initial value. The bound is the one the
            // machine keeps on every backend, so it is required, and it
            // means nothing on any other variable.
            //
            // A map or a set variable starts empty the same way, and is
            // filled by `<sce:put>` (docs/adr/0108, D3 and D4). Its reads and
            // statements are judged where the document's variables are
            // (`crate::forge::static_datamodel::check`), a key that is no key
            // where its type is read, and each lowering that holds no map
            // refuses it by name where it generates.
            let keyed = (
                "map or set",
                "<sce:put>",
                "entries",
                "map<K, T>[N] or set<K>[N]",
            );
            let filled = match &written {
                Some(crate::forge::value_type::WrittenType::List { .. }) => {
                    Some(("list", "<sce:append>", "elements", "list<T>[N]"))
                }
                Some(
                    crate::forge::value_type::WrittenType::Map { .. }
                    | crate::forge::value_type::WrittenType::Set { .. },
                ) => Some(keyed),
                None if key_refused => Some(keyed),
                _ => None,
            };
            let capacity = attribute_as_written_ns(&node, Some(SCE_NAMESPACE), "capacity");
            if let Some((kind, filler, unit, form)) = filled {
                if let Some(written) = attribute_as_written(&node, "expr") {
                    return Err(refused(
                        format!("expr=\"{written}\""),
                        &format!(
                            "a {kind} variable starts empty and is filled by {filler} — it \
                             takes no expr"
                        ),
                        &node,
                        (!written.is_empty()).then(|| written.to_string()),
                    ));
                }
                if !inline_data_value(&node).is_empty() {
                    return Err(refused(
                        format!("<data id=\"{id}\"> with in-line content"),
                        &format!(
                            "a {kind} variable starts empty and is filled by {filler} — \
                             in-line content has no type"
                        ),
                        &node,
                        Some(name.to_string()),
                    ));
                }
                match capacity {
                    // A type the reader refuses is its to name, before any
                    // bound is asked of it.
                    None if bracket || written.is_none() => {}
                    None => {
                        return Err(refused(
                            format!("<data id=\"{id}\">"),
                            &format!(
                                "a {kind} variable declares the most {unit} it holds in its \
                                 type, {form} (or with sce:capacity, the attribute that stated \
                                 it before)"
                            ),
                            &node,
                            Some(name.to_string()),
                        ))
                    }
                    Some(written)
                        if written
                            .trim()
                            .parse::<u32>()
                            .ok()
                            .filter(|n| *n > 0)
                            .is_none() =>
                    {
                        return Err(refused(
                            format!("sce:capacity=\"{written}\""),
                            &format!(
                                "sce:capacity is a whole number of {unit}, at least one, that \
                                 fits 32 bits"
                            ),
                            &node,
                            Some(written.to_string()),
                        ))
                    }
                    Some(_) => {}
                }
                stack.extend(node.children().filter(|n| n.is_element()));
                continue;
            }
            // A string is bounded the way a list is: it declares the most
            // UTF-8 bytes it ever holds, on every backend, so that a machine
            // holds the same value wherever it runs and an engine with no
            // heap holds it at all. An assignment past the bound is an
            // execution error (§scxml-4.9), not growth.
            //
            // A byte string is bounded the same way, in bytes (docs/adr/0005,
            // decision 2): no default stands in for a bound the author left out.
            //
            // An optional text or byte string (docs/adr/0055) is bounded as the
            // value it holds when present is.
            //
            // Seen through every `optional<…>`, the type a bound bounds; a list
            // inside an optional is a list the variable holds, bounded the same.
            let bounded = match written.as_ref().and_then(|w| w.outermost_bounded()) {
                Some(
                    crate::forge::value_type::WrittenType::Text { .. }
                    | crate::forge::value_type::WrittenType::Regexp { .. },
                ) => Some(("string", "UTF-8 bytes", "string[N]")),
                Some(crate::forge::value_type::WrittenType::Bytes { .. }) => {
                    Some(("bytes", "bytes", "bytes[N]"))
                }
                Some(crate::forge::value_type::WrittenType::List { .. }) => {
                    Some(("list", "elements", "list<T>[N]"))
                }
                Some(
                    crate::forge::value_type::WrittenType::Map { .. }
                    | crate::forge::value_type::WrittenType::Set { .. },
                ) => Some(("map or set", "entries", "map<K, T>[N] or set<K>[N]")),
                _ => None,
            };
            if let Some((kind, unit, form)) = bounded {
                match capacity {
                    None if bracket => {}
                    None => {
                        return Err(refused(
                            format!("<data id=\"{id}\">"),
                            &format!(
                                "a {kind} variable declares the most {unit} it holds in its \
                                 type, {form} (or with sce:capacity, the attribute that \
                                 stated it before)"
                            ),
                            &node,
                            Some(name.to_string()),
                        ))
                    }
                    Some(written)
                        if written
                            .trim()
                            .parse::<u32>()
                            .ok()
                            .filter(|n| *n > 0)
                            .is_none() =>
                    {
                        return Err(refused(
                            format!("sce:capacity=\"{written}\""),
                            &format!(
                                "sce:capacity is a whole number of {unit}, at least one, that \
                                 fits 32 bits"
                            ),
                            &node,
                            Some(written.to_string()),
                        ))
                    }
                    Some(_) => {}
                }
            } else if let Some(written) = capacity {
                return Err(refused(
                    format!("sce:capacity=\"{written}\""),
                    "only a list, a string or a bytes variable has a capacity",
                    &node,
                    Some(written.to_string()),
                ));
            }
            if !inline_data_value(&node).is_empty() {
                return Err(refused(
                    format!("<data id=\"{id}\"> with in-line content"),
                    "a variable's initial value is its expr, written in the Forge \
                     expression language — in-line content has no type",
                    &node,
                    Some(name.to_string()),
                ));
            }
            // A field holds a value from the moment the machine exists, so
            // the value is written rather than implied: no zero, no empty
            // string, no first variant stands in for one the author left out.
            //
            // A module parameter of a `test-component` is the one variable
            // whose value is written elsewhere: the suite declares it, with its
            // default (docs/SCE_TEST_PROFILE.md §11.5, §11.8). Asked only of a
            // `test-component`, so in any other statechart the attribute stays
            // unread and refused.
            let module_parameter = test_component
                && crate::sce_attr::read(&node, "module-parameter")
                    .is_some_and(|flag| matches!(flag.trim(), "true" | "1"));
            // A value the deployment supplies is the other: its value is the
            // deployment's (docs/adr/0109, D12).
            // An input's is its host's (docs/adr/0172, D1), and an open value's
            // its opener's (docs/adr/0206, D1).
            if !module_parameter
                && !from_deployment
                && !from_open
                && !input
                && node.attribute("expr").is_none_or(|e| e.trim().is_empty())
            {
                return Err(refused(
                    format!("<data id=\"{id}\">"),
                    "every <data> declares its initial value with expr",
                    &node,
                    Some(name.to_string()),
                ));
            }
        }

        if name == "script" && !is_native_script_block(&node) {
            return Err(refused(
                "<script>".to_string(),
                "script text needs a scripting language, which this data model does not \
                 have — write the effect as <assign> or as a native <script> block",
                &node,
                Some(name.to_string()),
            ));
        }

        stack.extend(node.children().filter(|n| n.is_element()));
    }
    Ok(())
}

/// An unqualified attribute's value as the document's text spells it —
/// entities and all, where `node.attribute` hands back the decoded value.
/// Where a refusal of it stands is [`crate::forge::parser::located`]'s to
/// say, from the value the refusal reports.
fn attribute_as_written<'input>(
    node: &roxmltree::Node<'_, 'input>,
    name: &str,
) -> Option<&'input str> {
    attribute_as_written_ns(node, None, name)
}

/// [`attribute_as_written`] for an attribute in `namespace` (`None` for an
/// unqualified one).
fn attribute_as_written_ns<'input>(
    node: &roxmltree::Node<'_, 'input>,
    namespace: Option<&str>,
    name: &str,
) -> Option<&'input str> {
    let attr = node
        .attributes()
        .find(|a| a.name() == name && a.namespace() == namespace)?;
    crate::sce_attr::note(node, &attr);
    Some(&node.document().input_text()[attr.range_value()])
}

/// Collect `<sce:unresolved>` markers attached to `node` — both
/// the attribute form (`sce:unresolved="id"`,
/// `sce:unresolved-reason="..."`, `sce:unresolved-candidates="a b c"`)
/// and the child-element form
/// (`<sce:unresolved id reason candidates/>`). Multiple element-form
/// children produce multiple markers; the attribute form contributes
/// at most one. The parser silently
/// collects; `--strict-unresolved` lifts to a build-failing error
/// via [`crate::unresolved_check::check_strict_unresolved`].
/// ⚠ `pub(crate)` so the forge pipeline reads markers with THIS reader
/// rather than a second one. Measured 2026-09-18: a forge document could
/// carry `sce:unresolved` and `--strict-unresolved` generated it with
/// exit 0 — the marker was accepted by the XML and understood by nothing.
/// A second reader would have been a second place for the two forms
/// (attribute and child element) to drift apart.
pub(crate) fn collect_sce_unresolved(
    node: &roxmltree::Node,
    source_name: &str,
) -> Vec<crate::provenance::UnresolvedMarker> {
    use crate::forge::error::SourceLocation;
    use crate::forge::model::SCE_NAMESPACE;
    use crate::provenance::{MarkerKind, UnresolvedMarker};

    let split = |raw: &str| {
        raw.split_whitespace()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
    };
    // A marker is located where its id begins (SCE_ERROR_CONTRACT.md §2.2):
    // the attribute's value for the attribute form, the child element's `id`
    // value for the element form.
    // ⚠ The attribute form used to take its element's first row, and an
    // element's attributes span rows — `sce:unresolved="…"` one row down
    // was reported on a row without it (measured 2026-09-21,
    // `SCE_ERROR_CONTRACT.md` §3.1.1).
    let at = |n: &roxmltree::Node, offset: usize| {
        let pos = n.document().place_at(offset);
        Some(SourceLocation {
            file: artifact_label(source_name),
            line: Some(pos.row),
            col: Some(pos.col),
        })
    };

    // ⚠ Both kinds are read by THIS loop rather than by a copy of it.
    // `MarkerKind::ALL` drives the iteration, so a kind added to that
    // enum is read on the day it is added — in both the attribute and
    // the child-element form. The two forms had already been a place
    // where a reader could drift; a second KIND of marker would have
    // doubled that surface again.
    let mut markers: Vec<UnresolvedMarker> = Vec::new();
    for kind in MarkerKind::ALL {
        let attr = kind.attr();
        if let Some(attribute) = crate::sce_attr::attribute(node, attr) {
            let id = attribute.value();
            if !id.is_empty() {
                markers.push(UnresolvedMarker {
                    id: id.to_string(),
                    kind,
                    reason: crate::sce_attr::read(node, &format!("{attr}-reason"))
                        .map(|s| s.to_string()),
                    candidates: crate::sce_attr::read(node, &format!("{attr}-candidates"))
                        .map(split)
                        .unwrap_or_default(),
                    location: at(node, attribute.range_value().start),
                });
            }
        }
        for child in node.children().filter(|c| c.is_element()) {
            if child.tag_name().namespace() != Some(SCE_NAMESPACE)
                || child.tag_name().name() != attr
            {
                continue;
            }
            let Some(id_attribute) = child
                .attributes()
                .find(|a| a.name() == "id" && a.namespace().is_none())
                .filter(|a| !a.value().is_empty())
            else {
                continue;
            };
            markers.push(UnresolvedMarker {
                id: id_attribute.value().to_string(),
                kind,
                reason: child.attribute("reason").map(|s| s.to_string()),
                candidates: child.attribute("candidates").map(split).unwrap_or_default(),
                location: at(&child, id_attribute.range_value().start),
            });
        }
    }
    markers
}

/// Propagate block-level `sce:req` IDs (from `<onentry>` or
/// `<onexit>`) onto every action in that block, skipping ids the
/// action already carries (an inner action may have its own
/// `sce:req` that overlaps with the block's). Order is preserved:
/// inner ids stay first, inherited block-level ids appended.
fn inherit_req(block_req: &[crate::provenance::RequirementId], block: &mut [crate::model::Action]) {
    if block_req.is_empty() {
        return;
    }
    for action in block.iter_mut() {
        for r in block_req {
            if !action.req.contains(r) {
                action.req.push(r.clone());
            }
        }
        // §2.10: "every action inside the block". An action nested in an
        // `<if>` / `<foreach>` inside the block is inside it; stopping at
        // the top level is how its own id arrived without the block's.
        for nested in action.nested_blocks_mut() {
            inherit_req(block_req, nested);
        }
    }
}

/// §scxml-6.4.1: whether `invoke_type` names the SCXML processor — the
/// `scxml` shorthand, the processor URI with and without its trailing slash,
/// or no type at all.
pub(crate) fn is_scxml_invoke_type(invoke_type: &str) -> bool {
    invoke_type.is_empty()
        || invoke_type == "scxml"
        || invoke_type == "http://www.w3.org/TR/scxml"
        || invoke_type == "http://www.w3.org/TR/scxml/"
}

/// The typed interface an `<invoke>` declares: `sce:request` and
/// `sce:result`, each an imported event schema's alias (SCE Accepted Subset
/// §2.12).
#[derive(Default)]
struct TypedInvokeAttrs {
    request: String,
    result: String,
    request_at: Option<crate::forge::error::SourceLocation>,
    result_at: Option<crate::forge::error::SourceLocation>,
    /// `sce:answer` (docs/adr/0087, section 4.1), judged where the imports
    /// resolve (`crate::forge::model_answer::resolve`).
    answer: String,
    answer_at: Option<crate::forge::error::SourceLocation>,
    /// `sce:entry` (docs/adr/0109, D14), judged where the imports resolve
    /// (`crate::forge::audit_entry::resolve`).
    entry: String,
    entry_at: Option<crate::forge::error::SourceLocation>,
    /// `sce:form` (docs/adr/0150, D4), judged where the imports resolve
    /// (`crate::forge::http_form::resolve`).
    form: String,
    form_at: Option<crate::forge::error::SourceLocation>,
    /// `sce:payload` (docs/adr/0109, D9), judged where the imports resolve
    /// (`crate::forge::payload_record::resolve`).
    payload: String,
    payload_at: Option<crate::forge::error::SourceLocation>,
    /// `sce:journal` or `sce:stream` (docs/adr/0114, D5): the stream a page of
    /// the event journal is read from, whether it is an observed one, and where
    /// it is spelled; judged where the imports resolve
    /// (`crate::forge::journal::resolve_reads`).
    journal_stream: String,
    journal_observed: bool,
    journal_stream_at: Option<crate::forge::error::SourceLocation>,
    /// `sce:entries`: the union a page's facts are values of.
    journal_entries: String,
    journal_entries_at: Option<crate::forge::error::SourceLocation>,
}

/// Read `sce:request` / `sce:result` from `node`, refusing them where they
/// cannot mean anything.
///
/// Only an invoke the HOST runs has a typed interface to declare: a type SCE
/// runs itself (`scxml`, `sce:mesh-rpc`) has its own contract, and one named
/// by `typeexpr` is not known to be host-run until the invocation starts. A
/// typed invoke must also carry its own `id`, because the generated host
/// interface names its request and result after it — a generated id would
/// make the host's method names an accident of document order. Each refusal
/// is reported on the attribute's own position, where the alias is spelled.
fn collect_typed_invoke_attrs(
    node: &roxmltree::Node,
    invoke_type: &str,
    host_runnable: bool,
    source_name: &str,
) -> Result<TypedInvokeAttrs, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::{Located, ValidationError};
    use crate::forge::model::SCE_NAMESPACE;
    let mut attrs = TypedInvokeAttrs::default();
    for attribute in node.attributes() {
        if attribute.namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        if attribute.name() == "answer" {
            // An answer schema names the text a model is asked for, and only
            // an invoke the host runs asks a host for one. Whether its type is
            // the model's operation and its alias an import is judged where the
            // imports resolve, under its own code.
            crate::sce_attr::note(node, &attribute);
            let pos = node.document().place_at(attribute.range_value().start);
            if !host_runnable {
                return Err(Located::new(
                    ValidationError::ModelAnswerSchema {
                        invoke_id: node.attribute("id").unwrap_or("").to_string(),
                        alias: attribute.value().to_string(),
                        detail: format!(
                            "is written on an <invoke> of type \"{invoke_type}\", which SCE runs \
                             itself or resolves at run time, and only \
                             {} asks for a text under an answer schema",
                            crate::forge::model_answer::MODEL_GENERATE
                        ),
                    }
                    .into(),
                    source_name,
                    Some(pos.row),
                    Some(pos.col),
                ));
            }
            attrs.answer = attribute.value().to_string();
            attrs.answer_at = Some(crate::forge::error::SourceLocation {
                file: artifact_label(source_name),
                line: Some(pos.row),
                col: Some(pos.col),
            });
            continue;
        }
        if attribute.name() == "entry" {
            // An audit entry's schema names the record an append writes, and
            // only an invoke the host runs appends one. Whether its type is the
            // audit's operation and its alias an import is judged where the
            // imports resolve, under its own code.
            crate::sce_attr::note(node, &attribute);
            let pos = node.document().place_at(attribute.range_value().start);
            if !host_runnable {
                return Err(Located::new(
                    ValidationError::AuditEntrySchema {
                        invoke_id: node.attribute("id").unwrap_or("").to_string(),
                        alias: attribute.value().to_string(),
                        detail: format!(
                            "is written on an <invoke> of type \"{invoke_type}\", which SCE runs \
                             itself or resolves at run time, and only {} appends a record of an \
                             entry schema",
                            crate::forge::audit_entry::AUDIT_APPEND
                        ),
                    }
                    .into(),
                    source_name,
                    Some(pos.row),
                    Some(pos.col),
                ));
            }
            attrs.entry = attribute.value().to_string();
            attrs.entry_at = Some(crate::forge::error::SourceLocation {
                file: artifact_label(source_name),
                line: Some(pos.row),
                col: Some(pos.col),
            });
            continue;
        }
        if attribute.name() == "form" {
            // A form's schema names the record an exchange sends, and only an
            // invoke the host runs sends one. Whether its type is the exchange
            // and its alias an import is judged where the imports resolve.
            crate::sce_attr::note(node, &attribute);
            let pos = node.document().place_at(attribute.range_value().start);
            if !host_runnable {
                return Err(Located::new(
                    ValidationError::TypedInvokeRequest {
                        invoke_id: node.attribute("id").unwrap_or("").to_string(),
                        alias: String::new(),
                        detail: format!(
                            "sce:form is written on an <invoke> of type \"{invoke_type}\", which \
                             SCE runs itself or resolves at run time, and only {} sends a form",
                            crate::forge::standard_host::HTTP_EXCHANGE
                        ),
                        observed: attribute.value().to_string(),
                    }
                    .into(),
                    source_name,
                    Some(pos.row),
                    Some(pos.col),
                ));
            }
            attrs.form = attribute.value().to_string();
            attrs.form_at = Some(crate::forge::error::SourceLocation {
                file: artifact_label(source_name),
                line: Some(pos.row),
                col: Some(pos.col),
            });
            continue;
        }
        if attribute.name() == "payload" {
            // A record signed, sealed, verified or opened by name, and only an
            // invoke the host runs signs one. Whether its type is a COSE
            // operation and its alias an import is judged where the imports
            // resolve, under its own code.
            crate::sce_attr::note(node, &attribute);
            let pos = node.document().place_at(attribute.range_value().start);
            if !host_runnable {
                return Err(Located::new(
                    ValidationError::PayloadRecordSchema {
                        invoke_id: node.attribute("id").unwrap_or("").to_string(),
                        alias: attribute.value().to_string(),
                        detail: format!(
                            "is written on an <invoke> of type \"{invoke_type}\", which SCE runs \
                             itself or resolves at run time, and only a COSE operation of the \
                             standard host signs, verifies, seals or opens a record by name"
                        ),
                    }
                    .into(),
                    source_name,
                    Some(pos.row),
                    Some(pos.col),
                ));
            }
            attrs.payload = attribute.value().to_string();
            attrs.payload_at = Some(crate::forge::error::SourceLocation {
                file: artifact_label(source_name),
                line: Some(pos.row),
                col: Some(pos.col),
            });
            continue;
        }
        if matches!(attribute.name(), "journal" | "stream" | "entries") {
            // docs/adr/0114, D5: the stream a page of the event journal is read
            // from and the union its facts are values of, and only an invoke
            // the host runs reads one. Whether its type is the read and what
            // each names is judged where the imports resolve, under its own
            // code.
            crate::sce_attr::note(node, &attribute);
            let pos = node.document().place_at(attribute.range_value().start);
            let at = Some(crate::forge::error::SourceLocation {
                file: artifact_label(source_name),
                line: Some(pos.row),
                col: Some(pos.col),
            });
            if !host_runnable {
                return Err(Located::new(
                    ValidationError::JournalReadSchema {
                        invoke_id: node.attribute("id").unwrap_or("").to_string(),
                        attr: format!("sce:{}", attribute.name()),
                        value: attribute.value().to_string(),
                        detail: format!(
                            "is written on an <invoke> of type \"{invoke_type}\", which SCE runs \
                             itself or resolves at run time, and only {} reads a page of the \
                             event journal",
                            crate::forge::journal::JOURNAL_READ
                        ),
                    }
                    .into(),
                    source_name,
                    Some(pos.row),
                    Some(pos.col),
                ));
            }
            if attribute.name() == "entries" {
                attrs.journal_entries = attribute.value().to_string();
                attrs.journal_entries_at = at;
            } else {
                if attrs.journal_stream_at.is_some() {
                    return Err(Located::new(
                        ValidationError::JournalReadSchema {
                            invoke_id: node.attribute("id").unwrap_or("").to_string(),
                            attr: format!("sce:{}", attribute.name()),
                            value: attribute.value().to_string(),
                            detail: "a read names one stream, by sce:journal (a machine's) or \
                                     sce:stream (an observed one), and this one names two"
                                .to_string(),
                        }
                        .into(),
                        source_name,
                        Some(pos.row),
                        Some(pos.col),
                    ));
                }
                attrs.journal_stream = attribute.value().to_string();
                attrs.journal_observed = attribute.name() == "stream";
                attrs.journal_stream_at = at;
            }
            continue;
        }
        let (slot, at) = match attribute.name() {
            "request" => (&mut attrs.request, &mut attrs.request_at),
            "result" => (&mut attrs.result, &mut attrs.result_at),
            _ => continue,
        };
        crate::sce_attr::note(node, &attribute);
        let alias = attribute.value().to_string();
        let refusal = if !host_runnable {
            Some(format!(
                "a typed interface is declared only on an <invoke> the host runs; type \"{invoke_type}\" \
                 is one SCE runs itself or resolves at run time"
            ))
        } else if node.attribute("id").is_none() {
            Some(
                "a typed <invoke> needs its own id: the generated host interface names its request \
                 and result after it"
                    .to_string(),
            )
        } else if alias.is_empty() {
            Some("the attribute names no event schema".to_string())
        } else {
            None
        };
        let pos = node.document().place_at(attribute.range_value().start);
        if let Some(detail) = refusal {
            return Err(Located::new(
                ValidationError::TypedInvokeSchema {
                    invoke_id: node.attribute("id").unwrap_or("").to_string(),
                    attr: attribute.name().to_string(),
                    alias,
                    detail,
                }
                .into(),
                source_name,
                Some(pos.row),
                Some(pos.col),
            ));
        }
        *slot = alias;
        *at = Some(crate::forge::error::SourceLocation {
            file: artifact_label(source_name),
            line: Some(pos.row),
            col: Some(pos.col),
        });
    }
    Ok(attrs)
}

/// Read the optional `sce:candidates="a.scxml b.scxml"` attribute on a
/// hybrid `<invoke>` and return one entry per document, in the order the
/// author wrote them.
///
/// Absent, the result is empty and the invoke keeps the build-time stub it
/// has always had — the attribute is additive, so no document that compiles
/// today stops compiling.
///
/// Three refusals, each for a thing the build could otherwise accept and
/// then answer wrongly at run time:
///
/// * **Beside `contentexpr`.** That expression PRODUCES a document rather
///   than naming one, so there is no finite set to choose from and nothing
///   a candidate could be matched against. Accepting the pair would leave
///   the author believing a selection was declared.
/// * **Two candidates with one stem.** The stem is the identity the runtime
///   matches on and the name codegen gives the generated child, so a
///   collision is two documents claiming one answer.
/// * **Present but empty.** An attribute written and left blank reads as a
///   declaration; it declares nothing.
fn collect_invoke_candidates(
    node: &roxmltree::Node,
    srcexpr: &str,
    contentexpr: &str,
    source_name: &str,
) -> Result<
    Vec<crate::model::InvokeCandidate>,
    crate::forge::error::Located<crate::forge::error::ForgeError>,
> {
    use crate::forge::error::ValidationError;
    use crate::model::InvokeCandidate;
    use std::collections::HashSet;

    let raw = match crate::sce_attr::read(node, "candidates") {
        Some(s) => s,
        None => return Ok(Vec::new()),
    };

    // Placed where the refusal's `actual` begins (SCE_ERROR_CONTRACT.md §2.2).
    let at = |err: ValidationError| crate::forge::parser::located(node, source_name, err);

    if !contentexpr.is_empty() || srcexpr.is_empty() {
        return Err(at(ValidationError::IncompatibleAttributes {
            element: "<invoke>".to_string(),
            detail: "sce:candidates names the documents a `srcexpr` may select, so it \
                     belongs only on an invoke that has one; a `contentexpr` produces a \
                     document rather than naming one and has no set to choose from"
                .to_string(),
        }));
    }

    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<InvokeCandidate> = Vec::new();
    for tok in raw.split_whitespace() {
        let candidate = match InvokeCandidate::from_path(tok) {
            Some(c) => c,
            None => {
                return Err(at(ValidationError::IncompatibleAttributes {
                    element: "<invoke>".to_string(),
                    detail: format!("sce:candidates entry '{tok}' names no document"),
                }))
            }
        };
        let stem = candidate.stem.clone();
        if !seen.insert(stem.clone()) {
            return Err(at(ValidationError::IncompatibleAttributes {
                element: "<invoke>".to_string(),
                detail: format!(
                    "sce:candidates names '{stem}' twice; the stem is what the evaluated \
                     value is matched against, so two entries sharing one is two documents \
                     claiming the same answer"
                ),
            }));
        }
        out.push(candidate);
    }

    if out.is_empty() {
        return Err(at(ValidationError::EmptyValue {
            element: "<invoke>".to_string(),
            attr: "sce:candidates".to_string(),
        }));
    }

    Ok(out)
}

/// Read `sce:targets` of a `<send targetexpr>` (docs/adr/0005, decision 3): the
/// routes the expression can take, which a `sce-static` machine has no script
/// engine to learn when the send runs. Read under every data model, as
/// `sce:candidates` is: only a `sce-static` machine holds the value to the set
/// (`static_datamodel` refuses an expression that declares none), and under a
/// script data model the engine routes whatever the expression computes — the
/// declaration is read so that the document an Interpreter lowering writes, which
/// keeps it, is the document it was.
///
/// Four things are refused where the attribute is written, as `sce:candidates`
/// is:
///
/// * **No `targetexpr`.** The attribute names the values an expression may
///   take; with no expression there is nothing it could choose among.
/// * **A `type` other than the SCXML Event I/O Processor.** The entries are
///   targets of that processor. A computed target of another one is a separate
///   lowering.
/// * **An entry that names no route this machine can send by.** `#_internal`,
///   `#_parent`, `#_scxml_<session>`, `#_<invokeid>`, a published
///   `sce://scxml/<session>` location, and the instances of an open machine, as
///   one route `mesh://<machine>/{instance}` (an RFC 6570 URI template over the
///   instance id) or one instance's origin `mesh://<machine>/<instance>`
///   (docs/adr/0113, D2, amended); a `#peer` is a service a backend gains with
///   its own runtime (decision 5), and anything else is a target the processor
///   cannot address (§scxml-6.2.4).
/// * **Two entries naming one route, or none at all.** The value is matched
///   against the set, so a repeat is two entries claiming one answer, and an
///   attribute written and left blank reads as a declaration that declares
///   nothing.
fn collect_send_targets(
    node: &roxmltree::Node,
    action: &Action,
    source_name: &str,
) -> Result<Vec<String>, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::ValidationError;
    use std::collections::HashSet;

    let raw = match crate::sce_attr::read(node, "targets") {
        Some(s) => s,
        None => return Ok(Vec::new()),
    };

    // Placed where the refusal's `actual` begins (SCE_ERROR_CONTRACT.md §2.2).
    let at = |err: ValidationError| crate::forge::parser::located(node, source_name, err);
    let incompatible = |detail: String| {
        at(ValidationError::IncompatibleAttributes {
            element: "<send>".to_string(),
            detail,
        })
    };

    if action.targetexpr.is_empty() {
        return Err(incompatible(
            "sce:targets names the values a `targetexpr` may take, so it belongs only \
             on a send that has one"
                .to_string(),
        ));
    }
    if !action.send_type.is_empty()
        && action.send_type != crate::host_processor_analyzer::SCXML_EVENT_PROCESSOR_TYPE
    {
        return Err(incompatible(format!(
            "sce:targets lists targets of the SCXML Event I/O Processor, and this send's \
             type is `{}`",
            action.send_type
        )));
    }

    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for entry in raw.split_whitespace() {
        let mesh_peer = entry.starts_with('#') && !entry.starts_with("#_");
        // docs/adr/0113, D2 (amended): every instance of an open machine is one
        // route, `mesh://<machine>/{instance}`, since the instances are an open
        // set no document can list; a backend whose core routes no instance
        // refuses the document by name where it is generated.
        let instances = crate::host_processor_analyzer::instance_route(entry).is_some();
        if !instances
            && (crate::host_processor_analyzer::is_unsupported_scxml_target(entry) || mesh_peer)
        {
            return Err(incompatible(format!(
                "sce:targets entry '{entry}' is not a route this machine sends by: the \
                 SCXML Event I/O Processor addresses `#_internal`, `#_parent`, \
                 `#_scxml_<session>`, `#_<invokeid>`, `sce://scxml/<session>`, and the \
                 instances of an open machine as `mesh://<machine>/{{instance}}`{}",
                if mesh_peer {
                    ", and a Mesh peer is not lowered for a computed target yet"
                } else {
                    ""
                }
            )));
        }
        if !seen.insert(entry) {
            return Err(incompatible(format!(
                "sce:targets names '{entry}' twice; the value the expression computes is \
                 matched against the set, so two entries sharing one is two routes \
                 claiming the same answer"
            )));
        }
        out.push(entry.to_string());
    }

    if out.is_empty() {
        return Err(at(ValidationError::EmptyValue {
            element: "<send>".to_string(),
            attr: "sce:targets".to_string(),
        }));
    }
    Ok(out)
}

/// Read `sce:<attribute>` of a `<send>`, a text expression of `datamodel="sce-static"` that
/// names `names`: `sce:answers`, the request a reply answers, by the Correlation Identifier it
/// came with, its `_event.invokeid` (docs/adr/0240, D1); `sce:origin` and `sce:version`, the
/// thing an observation is of and the version it says of it (docs/adr/0238, step 8). Which sends
/// take each is the judge's (`crate::forge::static_datamodel`). Refused where it is written when
/// it is present and blank, and under any other data model, whose script engine no lane hands the
/// expression to: the send would go without what the document named.
fn read_send_text(
    node: &roxmltree::Node,
    attribute: &str,
    names: &str,
    model: &SCXMLModel,
    source_name: &str,
) -> Result<String, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::ValidationError;

    let Some(raw) = crate::sce_attr::read(node, attribute) else {
        return Ok(String::new());
    };
    if raw.trim().is_empty() {
        return Err(crate::forge::parser::located(
            node,
            source_name,
            ValidationError::EmptyValue {
                element: "<send>".to_string(),
                attr: format!("sce:{attribute}"),
            },
        ));
    }
    if model.datamodel != Datamodel::SceStatic {
        return Err(crate::forge::parser::located(
            node,
            source_name,
            ScxmlSemanticError::StaticDatamodelRule {
                construct: format!("sce:{attribute}=\"{raw}\""),
                datamodel: model.datamodel.as_str().to_string(),
                rule: format!(
                    "`sce:{attribute}` names {names} by a text expression of \
                     `datamodel=\"sce-static\"`, the one data model whose machines compute it"
                ),
                state: owning_state(node),
                observed: Some(raw.to_string()),
            },
        ));
    }
    Ok(raw.to_string())
}

/// Read `sce:takes` of a state element (docs/adr/0243, D5): the journals whose entries a
/// follower is handed while its configuration holds the state, each once, in the order first
/// written. Refused where it is written when it is present and blank (`validation/empty-value`).
/// Whether the machine follows each journal named is the deployment's to judge, where the
/// machine is generated with it (`crate::mesh::topology::check_takes`).
fn read_state_takes(
    node: &roxmltree::Node,
    label: impl Fn() -> String,
    source_name: &str,
) -> Result<Vec<String>, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::ValidationError;

    let Some(raw) = crate::sce_attr::read(node, "takes") else {
        return Ok(Vec::new());
    };
    if raw.trim().is_empty() {
        return Err(crate::forge::parser::located(
            node,
            source_name,
            ValidationError::EmptyValue {
                element: label(),
                attr: "sce:takes".to_string(),
            },
        ));
    }
    let mut takes: Vec<String> = Vec::new();
    for journal in raw.split_whitespace() {
        if !takes.iter().any(|taken| taken == journal) {
            takes.push(journal.to_string());
        }
    }
    Ok(takes)
}

/// Read `sce:types` of a `<send typeexpr>` (docs/adr/0005, decision 3): the
/// Event I/O Processor types the expression can take, each the value it computes
/// to name that processor. Read under every data model for the reason
/// [`collect_send_targets`] states, and refused where it is written for the
/// reasons that one is:
///
/// * **No `typeexpr`.** The attribute names the values an expression may take.
/// * **An entry that is no processor this build delivers through.** The
///   processors a computed type can select are the ones every generated language
///   and the Interpreter deliver through — the SCXML Event I/O Processor and
///   BasicHTTP (`SUPPORTED_SEND_TYPES`). A type the host serves is chosen by a
///   written `type`, which the host's declaration claims after the parse.
/// * **Two entries naming one type, or none at all.**
fn collect_send_types(
    node: &roxmltree::Node,
    action: &Action,
    source_name: &str,
) -> Result<Vec<String>, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::ValidationError;
    use std::collections::HashSet;

    let raw = match crate::sce_attr::read(node, "types") {
        Some(s) => s,
        None => return Ok(Vec::new()),
    };

    // Placed where the refusal's `actual` begins (SCE_ERROR_CONTRACT.md §2.2).
    let at = |err: ValidationError| crate::forge::parser::located(node, source_name, err);
    let incompatible = |detail: String| {
        at(ValidationError::IncompatibleAttributes {
            element: "<send>".to_string(),
            detail,
        })
    };

    if action.typeexpr.is_empty() {
        return Err(incompatible(
            "sce:types names the values a `typeexpr` may take, so it belongs only on a \
             send that has one"
                .to_string(),
        ));
    }

    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for entry in raw.split_whitespace() {
        if !crate::host_processor_analyzer::SUPPORTED_SEND_TYPES.contains(&entry) {
            return Err(incompatible(format!(
                "sce:types entry '{entry}' is not an Event I/O Processor a computed type \
                 selects: the SCXML Event I/O Processor and BasicHTTP are, by their \
                 URIs, and a type the host serves is chosen by a written `type`"
            )));
        }
        if !seen.insert(entry) {
            return Err(incompatible(format!(
                "sce:types names '{entry}' twice; the value the expression computes is \
                 matched against the set, so two entries sharing one is two processors \
                 claiming the same answer"
            )));
        }
        out.push(entry.to_string());
    }

    if out.is_empty() {
        return Err(at(ValidationError::EmptyValue {
            element: "<send>".to_string(),
            attr: "sce:types".to_string(),
        }));
    }
    Ok(out)
}

/// Read the optional `sce:req="ID1 ID2 ..."` attribute and return
/// the whitespace-separated requirement IDs. Returns `Ok(vec![])`
/// when the attribute is absent. Rejects the first duplicate token
/// on a single node with `ValidationError::DuplicateRequirementId`
/// — opaque token by design, but
/// duplicates mask a missing annotation in downstream req-coverage
/// NDJSON so they are caught here.
///
/// `element_label_fn` is invoked only on the duplicate error path
/// so callers can build the author-facing description (e.g.
/// `<state id="armed">`) without paying for the format on the
/// happy path.
///
/// ⭐ `pub(crate)` because the forge kinds claim requirements through
/// this same attribute (NL→IR closure ledger row G3). A second reader
/// on the forge side would be a second place for the duplicate rule
/// and the token split to live, and they would drift — the shared-helper
/// rule ARCHITECTURE.md states, applied to an annotation rather than to
/// an engine.
pub(crate) fn collect_sce_req(
    node: &roxmltree::Node,
    element_label_fn: impl FnOnce() -> String,
    source_name: &str,
) -> Result<
    Vec<crate::provenance::RequirementId>,
    crate::forge::error::Located<crate::forge::error::ForgeError>,
> {
    use crate::forge::error::ValidationError;
    use crate::provenance::RequirementId;
    use std::collections::HashSet;
    let raw = match crate::sce_attr::read(node, "req") {
        Some(s) => s,
        None => return Ok(Vec::new()),
    };
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<RequirementId> = Vec::new();
    for tok in RequirementId::split(raw) {
        if !seen.insert(tok.to_string()) {
            return Err(crate::forge::parser::located(
                node,
                source_name,
                ValidationError::DuplicateRequirementId {
                    element: element_label_fn(),
                    id: tok.to_string(),
                },
            ));
        }
        out.push(RequirementId(tok.to_string()));
    }
    Ok(out)
}

/// Propagate block-level `sce:provenance` anchors (from `<onentry>`
/// or `<onexit>`) onto every action in that block, skipping documents
/// the action already anchors at. Order is preserved: the action's own
/// anchors stay first, inherited block-level ones appended.
///
/// Matched on `doc_id` alone rather than on the whole anchor, for the
/// same reason [`collect_sce_provenance`] rejects a repeated `doc_id`:
/// two entries naming one document leave the node with two answers to
/// which revision governs it. An action anchored at `OEM-SPEC@D`
/// inside a block anchored at `OEM-SPEC@C` therefore keeps its own —
/// the inner annotation is the more specific statement, and the block
/// does not get to contradict it.
fn inherit_provenance(
    block_provenance: &[crate::provenance::SpecProvenance],
    block: &mut [crate::model::Action],
) {
    if block_provenance.is_empty() {
        return;
    }
    for action in block.iter_mut() {
        for anchor in block_provenance {
            if !action.provenance.iter().any(|a| a.doc_id == anchor.doc_id) {
                action.provenance.push(anchor.clone());
            }
        }
        // Nested actions inherit exactly as `inherit_req` makes them.
        for nested in action.nested_blocks_mut() {
            inherit_provenance(block_provenance, nested);
        }
    }
}

/// Read the `sce:provenance` spec-document anchors attached to `node`
/// — both the attribute form
/// (`sce:provenance="doc_id[@rev][#section[:page]]"`, the compact URI
/// [`crate::provenance::SpecProvenance::parse_compact`] parses) and
/// the child-element form
/// (`<sce:provenance doc-id rev section page/>`, which is how one node
/// anchors at several documents). Returns `Ok(vec![])` when neither is
/// present, so a document without the annotation is byte-identical to
/// the pre-Item-7 state.
///
/// Both forms are additive and order-preserving — the attribute's
/// anchor first, then the elements in document order — and that is the
/// order [`crate::model::State::provenance`] and its three siblings
/// publish, so a consumer reading the vector reads the document.
///
/// Two rejections, both defending the `(doc_id, rev)` set the
/// requirement report publishes:
///
///   * A value naming no document (`""`, `"@23"`, or an element with
///     no usable `doc-id`) is
///     [`crate::forge::error::ValidationError::MalformedProvenance`].
///     Dropping it instead would be indistinguishable downstream from
///     a node that was never annotated.
///   * The same `doc_id` twice on one node is
///     [`crate::forge::error::ValidationError::DuplicateProvenanceDocId`]
///     — the `sce:req` duplicate rejection one axis over, for the same
///     reason.
///
/// `element_label_fn` is `Fn` rather than `FnOnce` because one node
/// can reach either rejection path; it is still invoked only on an
/// error path, so the happy path pays for no formatting.
///
/// Crate-visible because [`crate::anchor_index::AnchorIndex::build`]
/// reads the same annotation off elements the IR has no node for, and
/// a second reader would be a second answer to "what is an anchor":
/// the two forms, their order, and the two rejections are decided
/// here, once.
pub(crate) fn collect_sce_provenance(
    node: &roxmltree::Node,
    element_label_fn: impl Fn() -> String,
    source_name: &str,
) -> Result<
    Vec<crate::provenance::SpecProvenance>,
    crate::forge::error::Located<crate::forge::error::ForgeError>,
> {
    use crate::forge::error::ValidationError;
    use crate::forge::model::SCE_NAMESPACE;
    use crate::provenance::{Position, SpecProvenance};
    use std::collections::HashSet;

    // Placed where the refusal's `actual` begins (SCE_ERROR_CONTRACT.md §2.2).
    let locate = |err: ValidationError, at: &roxmltree::Node| {
        crate::forge::parser::located(at, source_name, err)
    };

    // Anchors paired with the element that declared them. The duplicate
    // check runs over the assembled list rather than at each push so the
    // rejection names the *second* occurrence, which is the one the author
    // deletes.
    let mut anchors: Vec<(SpecProvenance, roxmltree::Node)> = Vec::new();

    if let Some(raw) = crate::sce_attr::read(node, "provenance") {
        let parsed = SpecProvenance::parse_compact(raw).ok_or_else(|| {
            locate(
                ValidationError::MalformedProvenance {
                    element: element_label_fn(),
                    value: raw.to_string(),
                },
                node,
            )
        })?;
        anchors.push((parsed, *node));
    }

    for child in node.children().filter(|c| c.is_element()) {
        if child.tag_name().namespace() != Some(SCE_NAMESPACE)
            || child.tag_name().name() != PROVENANCE_ELEMENT
        {
            continue;
        }
        // The element form decomposes the same grammar the compact URI
        // spells, so it fails the same way: `doc-id` is the one part
        // with no default. An absent attribute and an empty one are one
        // defect — the anchor names no document — and carry one code,
        // so a consumer branching on `code` never has to know which
        // spelling the author reached for.
        let raw_doc_id = child.attribute("doc-id").unwrap_or("");
        let doc_id = raw_doc_id.trim();
        if doc_id.is_empty() {
            return Err(locate(
                ValidationError::MalformedProvenance {
                    element: element_label_fn(),
                    value: raw_doc_id.to_string(),
                },
                &child,
            ));
        }
        let non_empty = |s: &str| {
            let t = s.trim();
            (!t.is_empty()).then(|| t.to_string())
        };
        // The element form spells a `Position` as one of three sibling
        // attributes, where the compact form spells it `kind=value`.
        // A value that does not parse is dropped rather than rejected,
        // because the compact form does the same (`#4.4.2:draft` reads
        // as the section `4.4.2:draft` with no position) — the two
        // spellings of one grammar must agree about what they accept.
        //
        // ⚠ First match wins, in the order written. Two position
        // attributes on one anchor is an authoring mistake this grammar
        // does not have the vocabulary to report: refusing it needs a
        // diagnostic code, and that is governed by SCE_ERROR_CONTRACT.md
        // rather than by this function.
        let at = child
            .attribute("page")
            .and_then(|p| p.trim().parse::<u32>().ok())
            .map(Position::Page)
            .or_else(|| {
                child
                    .attribute("row")
                    .and_then(|r| r.trim().parse::<u32>().ok())
                    .map(Position::Row)
            })
            .or_else(|| {
                child
                    .attribute("path")
                    .and_then(non_empty)
                    .map(Position::Path)
            });
        anchors.push((
            SpecProvenance {
                doc_id: doc_id.to_string(),
                rev: child.attribute("rev").and_then(non_empty),
                section: child.attribute("section").and_then(non_empty),
                at,
            },
            child,
        ));
    }

    let mut seen: HashSet<&str> = HashSet::new();
    for (anchor, declared_at) in &anchors {
        if !seen.insert(anchor.doc_id.as_str()) {
            return Err(locate(
                ValidationError::DuplicateProvenanceDocId {
                    element: element_label_fn(),
                    doc_id: anchor.doc_id.clone(),
                },
                declared_at,
            ));
        }
    }

    Ok(anchors.into_iter().map(|(anchor, _)| anchor).collect())
}

/// The `sce:req` ids and `sce:provenance` anchors `node` declares,
/// read together in that one order.
///
/// Anchors first, and that is the whole reason this function exists
/// rather than two calls at each site: a rejection raised about this
/// node has to be able to name the documents the author says govern
/// it, and a duplicate-`sce:req` found before the anchors were read
/// could not carry them. The diagnostic wire's `spec_provenance` has
/// been declared since Item 6 with nothing filling it; this is where
/// it is filled.
///
/// The one behaviour this ordering decides, stated rather than left
/// to be discovered: a node that is BOTH malformed in its
/// `sce:provenance` and duplicated in its `sce:req` now reports the
/// provenance defect. That is the right way round — an annotation
/// that cannot be read at all is the more basic failure, and the
/// alternative would attach a half-read anchor list to the other
/// rejection.
/// An [`Action`] of `tag`, carrying every stamp an action gets from the
/// element it was written as.
///
/// ⭐ The one way an action is born. There are three stamps — the source
/// coordinate, the `sce:req` / `sce:provenance` pair, and the
/// `sce:unresolved` markers — and they used to live inline at the single
/// site that parses executable content. That made them unreachable to
/// any OTHER builder, so the top-level `<script>`, which does not travel
/// through that site, hand-copied the coordinate and silently took
/// `Default` for the other two: an `sce:req` an author wrote on it was
/// dropped at parse and no reader could have found it.
///
/// Keeping the three together here is what makes that shape impossible
/// to repeat — a fourth stamp added below reaches every builder, where a
/// fourth line added inline would have reached one.
/// The condition `node` is present under (ADR 0057 §9), as the selector its
/// items are emitted under; `None` when it is present in every variant, which
/// is every element of a document that carries no condition.
fn presence_of(
    model: &SCXMLModel,
    node: &roxmltree::Node,
) -> Option<crate::presence_condition::CanonicalCondition> {
    model.product_line.as_ref()?.presence_at(&node.range())
}

/// The condition `node` carries itself (ADR 0057 §7), in canonical form.
fn requires_of(
    model: &SCXMLModel,
    node: &roxmltree::Node,
) -> Option<crate::presence_condition::CanonicalCondition> {
    model.product_line.as_ref()?.requires_at(&node.range())
}

fn stamped_action(
    tag: &str,
    node: &roxmltree::Node,
    model: &SCXMLModel,
    source_name: &str,
) -> Result<Action, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    let mut action = Action {
        action_type: tag.to_string(),
        presence: presence_of(model, node),
        requires: requires_of(model, node),
        source_location: source_location_of(node, source_name),
        spellings: crate::attribute_spelling::AttributeSpellings::of(node),
        ..Default::default()
    };
    Traceability {
        req: action.req,
        provenance: action.provenance,
        unresolved: action.unresolved,
    } = read_traceability(node, || format!("<{tag}>"), source_name)?;
    Ok(action)
}

/// The element form of `sce:provenance`: `<sce:provenance doc-id …/>`.
const PROVENANCE_ELEMENT: &str = "provenance";

/// Whether `node` is the element form of a §2.10 annotation —
/// `<sce:provenance>` or one of the marker kinds' `<sce:unresolved>` /
/// `<sce:assumed>` — and so says something ABOUT its parent rather than
/// being part of it.
///
/// ⚠ A reader that takes an element's children as content has to ask
/// this. `<data>` does (§scxml-5.4: element children are an in-line
/// value), and before this existed an annotation written in element form
/// inside a `<data>` would have been serialised into the variable's
/// initial value.
fn is_annotation_element(node: &roxmltree::Node) -> bool {
    use crate::forge::model::SCE_NAMESPACE;
    node.is_element() && node.tag_name().namespace() == Some(SCE_NAMESPACE) && {
        let name = node.tag_name().name();
        name == PROVENANCE_ELEMENT
            || crate::provenance::MarkerKind::ALL
                .iter()
                .any(|kind| kind.attr() == name)
    }
}

/// The three `docs/SCE_ACCEPTED_SUBSET.md` §2.10 families one annotatable
/// node carries: `sce:req`, `sce:provenance` and the `sce:unresolved` /
/// `sce:assumed` markers.
///
/// ⚠ One reader for all three, because the three were read inline at
/// every site that builds an annotatable node — nine of them — and an
/// inline triple is exactly what lets a new builder copy two of the
/// three. `stamped_action` exists because a top-level `<script>` copied
/// one (S2, 2026-09-15); a site that destructures this struct cannot
/// forget a field without the compiler saying so.
pub(crate) struct Traceability {
    pub req: Vec<crate::provenance::RequirementId>,
    pub provenance: Vec<crate::provenance::SpecProvenance>,
    pub unresolved: Vec<crate::provenance::UnresolvedMarker>,
}

/// Read every §2.10 annotation `node` carries. See [`Traceability`].
pub(crate) fn read_traceability(
    node: &roxmltree::Node,
    element_label_fn: impl Fn() -> String,
    source_name: &str,
) -> Result<Traceability, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    let (req, provenance) = collect_sce_traceability(node, element_label_fn, source_name)?;
    Ok(Traceability {
        req,
        provenance,
        unresolved: collect_sce_unresolved(node, source_name),
    })
}

fn collect_sce_traceability(
    node: &roxmltree::Node,
    element_label_fn: impl Fn() -> String,
    source_name: &str,
) -> Result<
    (
        Vec<crate::provenance::RequirementId>,
        Vec<crate::provenance::SpecProvenance>,
    ),
    crate::forge::error::Located<crate::forge::error::ForgeError>,
> {
    let provenance = collect_sce_provenance(node, &element_label_fn, source_name)?;
    let req = collect_sce_req(node, &element_label_fn, source_name)
        .map_err(|e| e.with_spec_provenance(provenance.clone()))?;
    Ok((req, provenance))
}

/// Read the optional `sce:unhandled` attribute — the events this
/// state deliberately does not handle.
///
/// Also rejects the withdrawn `sce:exhaustive` attribute by name. That
/// rejection is not tidiness: an unrecognised `sce:` attribute on a
/// statechart element is accepted and ignored, so a document still
/// carrying the old parent-level opt-out would lose its exemption
/// silently and either start failing somewhere else or — on a parent
/// whose gaps have since been closed — keep building while its
/// annotation says something the build no longer honours.
///
/// Token rules, each of which exists to keep the declaration
/// checkable against the literal gap set the validator computes:
///
///   * Whitespace-separated literal event names, declaration order
///     preserved.
///   * Present but empty rejects — an attribute that declares nothing
///     is a mis-edit, not an exemption.
///   * Wildcards (`*`, `.*`, `foo.*`) reject. The gap set is always
///     literal; letting a wildcard in would give this one attribute a
///     second matching semantics to be read under.
///   * Duplicates reject. A repeated token cannot mean more than the
///     single token does, so it is an author error rather than a
///     shorthand.
fn parse_sce_unhandled(
    node: &roxmltree::Node,
    element_label_fn: impl Fn() -> String,
    source_name: &str,
) -> Result<Vec<String>, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::ValidationError;

    // Placed where the refused value begins (SCE_ERROR_CONTRACT.md §2.2).
    let reject = |attr: &str, value: String, rule: String| {
        crate::forge::parser::located(
            node,
            source_name,
            ValidationError::AttributeRuleViolated {
                element: element_label_fn(),
                attr: attr.to_string(),
                value,
                rule,
            },
        )
    };

    if let Some(withdrawn) = crate::sce_attr::read(node, "exhaustive") {
        return Err(reject(
            "sce:exhaustive",
            withdrawn.to_string(),
            "sce:unhandled=\"<event names>\" on each child that deliberately \
             leaves the event unhandled — the parent-level opt-out was \
             withdrawn because it silenced gaps its author never saw"
                .to_string(),
        ));
    }

    let raw = match crate::sce_attr::read(node, "unhandled") {
        Some(s) => s,
        None => return Ok(Vec::new()),
    };

    let mut out: Vec<String> = Vec::new();
    for tok in raw.split_whitespace() {
        // Any pattern is refused, not only the `*` spellings: a trailing-dot
        // `foo.` is equivalent to `foo.*` (§scxml-3.12.1) and, accepted as a
        // literal, would never equal the gap event it was meant to name.
        if crate::event_descriptor::literal_event(tok).is_none() || tok.contains('*') {
            return Err(reject(
                "sce:unhandled",
                tok.to_string(),
                "a literal event name — wildcards cannot be checked against \
                 the literal gap set"
                    .to_string(),
            ));
        }
        if out.iter().any(|seen| seen == tok) {
            return Err(reject(
                "sce:unhandled",
                tok.to_string(),
                "each event named at most once".to_string(),
            ));
        }
        out.push(tok.to_string());
    }
    if out.is_empty() {
        return Err(reject(
            "sce:unhandled",
            raw.to_string(),
            "at least one event name".to_string(),
        ));
    }
    Ok(out)
}

impl Default for SCXMLParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Pre-extracted attribute bundle for [`SCXMLParser::parse_mesh_rpc_invoke`].
/// Five fields the caller already pulled from distinct attribute paths
/// (`id`, the parser-synthesised `_N` field suffix, `src`, `srcexpr`,
/// `idlocation`) bundled so the parse signature stays under clippy's
/// 7-arg ceiling without losing the per-field meaning.
struct MeshRpcInvokeAttrs {
    invoke_id: String,
    id_generated: bool,
    field_suffix: String,
    src: String,
    srcexpr: String,
    idlocation: String,
}

/// The event schemas and enums a document imports, by the alias it imports
/// them under, as `SCXMLParser::parse_imported_forge_siblings` resolves them.
type ImportedSiblings = (
    BTreeMap<String, crate::forge::model::EventSchemaModel>,
    BTreeMap<String, crate::forge::model::EnumModel>,
);

impl SCXMLParser {
    pub fn new() -> Self {
        Self {
            document_order_counter: 0,
            document_order_by_node: BTreeMap::new(),
            anonymous_state_ids: BTreeMap::new(),
            invoke_counter: 0,
            hybrid_invoke_counter: 0,
            send_counter: 0,
            if_counter: 0,
            invoke_ids_seen: BTreeSet::new(),
            authored_invoke_ids: BTreeSet::new(),
            preprocessor_deps: Vec::new(),
            include_dirs: Vec::new(),
            candidate_roots: Vec::new(),
            features: None,
            variant: None,
            inherited: None,
            inline_origin: None,
        }
    }

    /// The variant of the document at `scxml_path` that `features` denote, as
    /// a plain document (ADR 0057 §6) — what `sce-codegen project` writes. It
    /// is the text the parse of that selection reads, and it is returned only
    /// when that parse accepts it, so a projection is always a document SCE
    /// accepts. Positions are the source's, after preprocessor expansion.
    pub fn project_file(
        &mut self,
        scxml_path: &str,
        features: Vec<String>,
    ) -> Result<String, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        self.features = Some(features);
        self.variant = None;
        let parsed = self.parse_file(scxml_path);
        self.features = None;
        parsed?;
        Ok(self
            .variant
            .take()
            .expect("a parse with a selection reads a variant"))
    }

    /// Read the variant of each document that `features` denote (ADR 0057
    /// §6): the document with every element whose condition those features do
    /// not satisfy removed, its condition attributes and its feature-model
    /// import blanked, positions kept ([`crate::product_line::ProductLine::derive`]).
    /// The selection is held to the document's feature model: a name it does
    /// not declare, a feature without one it requires, and a selection for a
    /// document that imports no model are refused. Chains off
    /// [`SCXMLParser::new`].
    pub fn with_features(mut self, features: Vec<String>) -> Self {
        self.features = Some(features);
        self
    }

    /// Configure where a hybrid invoke's `sce:candidates` documents are
    /// found, ahead of the parsed document's own directory — the build's
    /// `--input-root`, which a parse of a staged copy needs because the
    /// candidates are staged beside it only afterwards. Chains off
    /// [`SCXMLParser::new`].
    pub fn with_candidate_roots(mut self, roots: Vec<PathBuf>) -> Self {
        self.candidate_roots = roots;
        self
    }

    /// Configure the `--include-dir` search path used to resolve
    /// `<xi:include href="...">` and `<sce:use template="...">`
    /// fragments by name. Directories are tried in declaration order
    /// after the including file's own directory and before the cwd
    /// fallback (see [`expand_preprocessors`]). Consumes and returns
    /// `self` so it chains off [`SCXMLParser::new`]:
    ///
    /// ```ignore
    /// let mut parser = SCXMLParser::new().with_include_dirs(dirs);
    /// let model = parser.parse_file(path)?;
    /// ```
    pub fn with_include_dirs(mut self, dirs: Vec<PathBuf>) -> Self {
        self.include_dirs = dirs;
        self
    }

    /// Canonical paths of every external file consumed by the most
    /// recent [`parse_file`] (xi:include targets, sce:use template
    /// fragments). Empty after [`parse_string`] (no fs access) and
    /// before the first [`parse_file`] succeeds.
    ///
    /// Consumed by `sce-codegen --write-deps` to extend the Make-style
    /// depfile with fragment inputs so CMake/Ninja invalidate
    /// generated artifacts when a fragment changes.
    ///
    /// [`parse_file`]: SCXMLParser::parse_file
    /// [`parse_string`]: SCXMLParser::parse_string
    pub fn preprocessor_deps(&self) -> &[PathBuf] {
        &self.preprocessor_deps
    }

    /// Parse an SCXML file from disk.
    ///
    /// The error type is `Located<ForgeError>`: location is part of the
    /// error contract — every failure ties back to the file path so
    /// downstream diagnostics (CLI NDJSON, build scripts, consumers) do
    /// not have to attach file context after the fact. I/O errors
    /// carry the path as `ForgeError::Io`; XML / validation errors
    /// use the file stem as the location label to match the naming
    /// W3C batch diagnostics expect.
    pub fn parse_file(
        &mut self,
        scxml_path: &str,
    ) -> Result<SCXMLModel, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::error::{ForgeError, Located, XmlError};
        // A standard statechart (`sce:std/...`) is read from the library this generator
        // embeds and never from disk, as a standard document an import names is: the
        // name it is generated by is the name a parent invokes it by.
        if crate::forge::stdlib::names_standard(Path::new(scxml_path)) {
            let text = standard_document_text(scxml_path, scxml_path, None, None)?;
            return self.parse_standard_as(text, scxml_path, &machine_name_of(scxml_path));
        }
        // Every document is read here: the one named on the command line, a child an `invoke`
        // names, a candidate. One outside the folder a caller confined the generator to is
        // answered as one that is not there (`crate::confine`).
        let content = crate::confine::read_to_string(Path::new(scxml_path)).map_err(|e| {
            // §wire-W4 D2: distinguish "file not found" from generic
            // I/O failure so the wire surface can route the
            // parser-entry retry strategy. Other I/O failures
            // (permission denied, busy, etc.) keep flowing through
            // `ForgeError::Io` so the distinction stays semantically
            // meaningful — the dispatch lambda in
            // `Diagnostic_test.cpp::ParseErrorConsumer` keys on
            // `xml/file-not-found` for path-retry, not on a generic
            // I/O bucket.
            if e.kind() == std::io::ErrorKind::NotFound {
                Located::new(
                    ForgeError::Xml(XmlError::FileNotFound {
                        path: scxml_path.to_string(),
                    }),
                    scxml_path,
                    None,
                    None,
                )
            } else {
                Located::new(
                    ForgeError::Io {
                        path: Path::new(scxml_path).to_path_buf(),
                        source: e,
                    },
                    scxml_path,
                    None,
                    None,
                )
            }
        })?;
        self.parse_file_text(&content, scxml_path)
    }

    /// Parse `content`, the text of the document at `scxml_path` its caller
    /// read, as [`parse_file`] parses the document it reads there: the machine
    /// named by the file's stem, its preprocessors expanded from the file's own
    /// directory and the include directories, its imports, children and
    /// candidates resolved from that directory, and the variant the parser's
    /// selection denotes read. For a caller that reads the file itself, to
    /// answer a file it cannot read in words of its own (the document of
    /// another machine of a deployment, `crate::mesh::topology`), and is
    /// otherwise owed the parse every document a run is handed gets.
    ///
    /// [`parse_file`]: SCXMLParser::parse_file
    pub fn parse_file_text(
        &mut self,
        content: &str,
        scxml_path: &str,
    ) -> Result<SCXMLModel, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        // The machine is named by the file's stem written as an identifier
        // (SCE_ACCEPTED_SUBSET.md §2.1), the name every artifact a backend
        // writes for it derives from.
        let name = machine_name_of(scxml_path);
        // The document label diagnostics carry is the path the caller
        // named, not its basename. `location.file` is what a consumer
        // opens to apply a fix, and it feeds the `id` hash — so a
        // producer that shortens it cannot share a dedup key with one
        // that does not, which is exactly how the parse-time
        // diagnostics diverged from the CLI-boundary ones inside this
        // very binary. Artifacts still get the basename, derived at
        // the two sites that need it (`artifact_label`).
        let diag_label = scxml_path.to_string();
        let base_dir = Path::new(scxml_path).parent().map(|p| p.to_path_buf());

        // Clear any deps captured by a previous parse on this parser
        // before driving the preprocessors — `preprocessor_deps`
        // describes the *current* file's transitive inputs only.
        self.preprocessor_deps.clear();
        // Clone the configured search path so the `&self` borrow ends
        // before `parse_impl` takes `&mut self` below; the list is tiny
        // (operator-supplied include dirs) and cloned once per parse.
        let extra_dirs = self.include_dirs.clone();
        let (expanded, final_map, deps) =
            expand_preprocessors(content, scxml_path, base_dir.as_deref(), &extra_dirs)?;
        self.preprocessor_deps = deps;
        let positions = crate::model::AuthoredPositions::new(&diag_label, expanded, final_map);

        self.parse_impl(
            &positions.expanded,
            DocumentLabel {
                identifier: &name,
                diagnostic_label: &diag_label,
            },
            base_dir.as_deref(),
        )
        .map(|mut model| {
            // The positions the parse recorded index into the expanded
            // text. Hand the model the mapping so validators running after
            // this point can report authored coordinates — the error path
            // gets the same mapping below, and the success path carries
            // positions that outlive it.
            model.authored_positions = Some(positions.clone());
            model
        })
        .map_err(|err| positions.authored(err))
    }

    /// Parse SCXML from a string (no filesystem access).
    /// Suitable for WASM and in-memory code generation.
    ///
    /// In-memory callers carry no filesystem extension to distinguish,
    /// so `name` plays both roles of [`DocumentLabel`] — model identifier
    /// (`SCXMLModel.name`) and diagnostic label (`location.file` on every
    /// emitted record).
    pub fn parse_string(
        &mut self,
        content: &str,
        name: &str,
    ) -> Result<SCXMLModel, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        self.parse_impl(content, DocumentLabel::symmetric(name), None)
    }

    /// Parse SCXML from a string with distinct identifier vs diagnostic-
    /// label. Used by the inline-`<content>` synth-invoke path so the
    /// child's model identifier (synth name, extension-free, drives
    /// template symbols) and diagnostic file label (synth name + `.scxml`,
    /// matches the pre-refactor on-disk-synth byte goldens) are both
    /// authoritative without crossing the [`crate::document_source::DocumentLabel::symmetric`]
    /// contract.
    ///
    /// `base_dir` is the directory the text's relative references resolve
    /// against — its `<sce:import>`s, a `<script src>`, an `<invoke src>`, a
    /// hybrid invoke's candidates. For an in-line child it is the directory
    /// of the document whose `<content>` holds it, which is where its author
    /// wrote those references from; `None` for text that has no place on
    /// disk, which then resolves none of them, as [`parse_string`] resolves
    /// none.
    ///
    /// [`parse_string`]: SCXMLParser::parse_string
    pub fn parse_string_with_label(
        &mut self,
        content: &str,
        label: DocumentLabel<'_>,
        base_dir: Option<&Path>,
    ) -> Result<SCXMLModel, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        self.parse_impl(content, label, base_dir)
    }

    /// A parser for an in-line child of the document this one is parsing:
    /// configured as this one is, so the child's documents are looked for
    /// where the parent's are, and counted afresh, so its ids, document order
    /// and invoke numbering are its own and not continued from the parent's.
    /// `origin` is where the child stands ([`Self::inline_origin`]), which the
    /// children it carries in turn are labelled from.
    fn for_inline_child(&self, origin: InlineOrigin) -> Self {
        let mut child = Self::new()
            .with_include_dirs(self.include_dirs.clone())
            .with_candidate_roots(self.candidate_roots.clone());
        child.inline_origin = Some(origin);
        child
    }

    /// Where the in-line child the invoke `invoke_id` of the document being
    /// parsed (labelled `source_name`) carries stands: the document whose
    /// text holds this one, or this one when it is a document of its own, and
    /// the invokes that lead to the child from there, its own last.
    fn inline_child_origin(&self, source_name: &str, invoke_id: &str) -> InlineOrigin {
        let mut origin = self.inline_origin.clone().unwrap_or_else(|| InlineOrigin {
            document: source_name.to_string(),
            invoke_path: Vec::new(),
        });
        origin.invoke_path.push(invoke_id.to_string());
        origin
    }

    /// The directory the relative `<sce:import>`s of `model`, read from
    /// `base_dir`, are resolved against: `base_dir` when it holds each of them,
    /// else the first of the input roots ([`Self::with_candidate_roots`]) that
    /// does, else `base_dir`, where a missing one is then reported.
    ///
    /// A document whose imports are not beside it is a copy staged away from
    /// the directory its author wrote it in: the parent a build copies into its
    /// output tree, or a child written in-line that a run wrote to `-o` as
    /// `<parent>__sce_synth_invoke__<id>.scxml` and a later `--as-child` pass
    /// reads from there. The input root is that directory — the caller names
    /// it so the `source-hash` covers the documents there — so it is where
    /// those references were written from and where the hash says the inputs
    /// are. A standard (`sce:std/...`) import is read from the library from
    /// any directory and decides nothing. One directory for the whole
    /// document, so each reader of its imports reads the same documents.
    fn import_dir(&self, model: &SCXMLModel, base_dir: &Path) -> PathBuf {
        let holds_every_import = |dir: &Path| {
            model.forge_imports.iter().all(|import| {
                let path = crate::forge::stdlib::resolve(dir, &import.src);
                crate::forge::stdlib::names_standard(&path) || crate::confine::exists(&path)
            })
        };
        if holds_every_import(base_dir) {
            return base_dir.to_path_buf();
        }
        self.candidate_roots
            .iter()
            .find(|root| holds_every_import(root))
            .cloned()
            .unwrap_or_else(|| base_dir.to_path_buf())
    }

    /// The id of an `<invoke>` that names none (§scxml-6.4.1): `_invoke_<n>`,
    /// with `n` the next number for which no id the document's author wrote
    /// ([`Self::authored_invoke_ids`]) is `_invoke_<n>`, or has the identifier
    /// `invoke_<n>` or `invoke<n>` ([`crate::model::invoke_identifier`]). So a
    /// generated id is never an author's — not one written further down the
    /// document, which the uniqueness check would then refuse though the
    /// author wrote it once — and the names built from it are never the names
    /// built from an author's: `invoke<n>` is the one written id whose Pascal
    /// and camel spellings are the generated one's.
    fn next_generated_invoke_id(&mut self) -> String {
        loop {
            let n = self.invoke_counter;
            self.invoke_counter += 1;
            let id = format!("_invoke_{n}");
            let taken = [format!("invoke_{n}"), format!("invoke{n}")];
            let clashes = self.authored_invoke_ids.iter().any(|authored| {
                *authored == id || taken.contains(&crate::model::invoke_identifier(authored, false))
            });
            if !clashes {
                return id;
            }
        }
    }

    /// Parse the standard statechart `src` names (`sce:std/...`), whose text is
    /// `text`, under the model identifier `identifier`: its own stem when it is the
    /// document a run was given, a parent's synthesised child name when a parent
    /// invokes it. Its imports resolve from the library directory it stands in, as a
    /// standard document's imports do wherever it is read, so its schemas and
    /// algorithms are the library's; its diagnostics name it by its library name.
    fn parse_standard_as(
        &mut self,
        text: &str,
        src: &str,
        identifier: &str,
    ) -> Result<SCXMLModel, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        let base_dir = Path::new(src).parent().map(Path::to_path_buf);
        self.preprocessor_deps.clear();
        let extra_dirs = self.include_dirs.clone();
        let (expanded, final_map, deps) =
            expand_preprocessors(text, src, base_dir.as_deref(), &extra_dirs)?;
        self.preprocessor_deps = deps;
        let positions = crate::model::AuthoredPositions::new(src, expanded, final_map);
        self.parse_impl(
            &positions.expanded,
            DocumentLabel {
                identifier,
                diagnostic_label: src,
            },
            base_dir.as_deref(),
        )
        .map(|mut model| {
            model.authored_positions = Some(positions.clone());
            model
        })
        .map_err(|err| positions.authored(err))
    }

    /// Parse every sibling Forge document this statechart imports, keyed
    /// by file stem — the registry shape both canonical per-statechart
    /// resolvers
    /// ([`crate::forge::event_schema_check::resolve_imported_event_schemas`]
    /// and [`crate::forge::event_schema_check::resolve_imported_enums`])
    /// consume. Returns `(event_schemas_by_stem, enums_by_stem)`.
    ///
    /// Mirrors the build orchestrator's forge-doc parse — file stem as
    /// [`crate::document_source::DocumentLabel::identifier`], so a parsed model's `name` equals
    /// its stem — then hands the registries to the canonical resolvers so
    /// the stem→event-name and stem→alias resolution keeps a single
    /// source of truth.
    ///
    /// EventSchema and Enum are resolved in the same walk because the
    /// receive-/send-side typecheck needs both: an enum-typed field's
    /// literal-width narrowing resolves the field's `enum:<alias>` against
    /// the statechart's own Enum imports. Walking only the EventSchema
    /// half would leave this parse path's validators strictly weaker than
    /// the multi-doc build's — the exact divergence class this seam
    /// exists to prevent.
    ///
    /// An import that cannot be resolved is reported here, as the build
    /// orchestrator's import pass reports it, and not skipped: this seam is the
    /// only voice for an import on the entry points that parse one document
    /// (`sce-codegen generate`, `check`), and a sibling skipped in silence left
    /// the typed path with no schema to read, so the author was told that a
    /// field of a record "is not a member" of it (measured 2026-10-04 with
    /// the schema missing, and again with it present and defective) and sent
    /// to the wrong file. A file that is not there, a document that is not a
    /// Forge kind or is of another than the declared one, and one that does not
    /// parse each have a diagnostic of their own, anchored where the author can
    /// act on it: the `<sce:import>` line of this document, or the line of the
    /// sibling's own defect.
    /// The text of the variant of `content` that `features` denote (ADR 0057
    /// §6). A text that is not XML is answered as it came, for the parse of it
    /// to refuse in its own words.
    fn derive_variant(
        &self,
        content: &str,
        features: &[String],
        base_dir: Option<&Path>,
        diag_label: &str,
    ) -> Result<
        (String, Option<InheritedNames>),
        crate::forge::error::Located<crate::forge::error::ForgeError>,
    > {
        use crate::feature_model::SelectionError;
        use crate::forge::error::{Located, ValidationError};
        let Ok(doc) = crate::nesting::document(content) else {
            return Ok((content.to_string(), None));
        };
        let root = doc.root_element();
        let imports = SCXMLModel {
            forge_imports: crate::forge::parser::parse_imports(&root, diag_label)?,
            ..SCXMLModel::default()
        };
        let dir = base_dir.map(|dir| self.import_dir(&imports, dir));
        let Some(line) = Self::read_product_line(&doc, &imports, dir.as_deref(), diag_label)?
        else {
            return Err(crate::forge::parser::located(
                &root,
                diag_label,
                ValidationError::FeatureSelectionWithoutModel {
                    features: features.to_vec(),
                },
            ));
        };
        let model_name = line.model_name().to_string();
        let configuration = line
            .model()
            .select(features.iter().map(String::as_str))
            .map_err(|error| {
                let refusal = match error {
                    SelectionError::Undeclared { name } => {
                        ValidationError::FeatureSelectionUndeclared {
                            feature: name,
                            model: model_name.clone(),
                        }
                    }
                    SelectionError::MissingRequirement { feature, missing } => {
                        ValidationError::FeatureSelectionIncomplete {
                            feature,
                            missing,
                            model: model_name.clone(),
                        }
                    }
                };
                let line_of_import = imports
                    .forge_imports
                    .iter()
                    .find(|import| import.kind == crate::forge::model::ForgeKind::FeatureModel)
                    .and_then(|import| import.line);
                Located::new(refusal.into(), diag_label, line_of_import, None)
            })?;
        Ok((
            line.derive(content, &configuration),
            Some(InheritedNames::of(&doc)),
        ))
    }

    /// The document as a product line (ADR 0057): its feature model, read from
    /// `dir` through the document's `<sce:import kind="feature-model">`, and the
    /// conditions its elements carry. `None` for a document that imports no
    /// model; a condition in such a document is refused by
    /// [`crate::product_line::ProductLine::read`] all the same.
    fn read_product_line(
        doc: &roxmltree::Document,
        model: &SCXMLModel,
        dir: Option<&Path>,
        diag_label: &str,
    ) -> Result<
        Option<crate::product_line::ProductLine>,
        crate::forge::error::Located<crate::forge::error::ForgeError>,
    > {
        use crate::forge::error::{ImportError, Located, ValidationError};
        use crate::forge::model::{ForgeDocument, ForgeKind};
        let root = doc.root_element();
        let Some(node) = crate::product_line::feature_model_import(&root, diag_label)? else {
            return crate::product_line::ProductLine::read(doc, None, diag_label);
        };
        let import = model
            .forge_imports
            .iter()
            .find(|import| import.kind == ForgeKind::FeatureModel)
            .expect("parse_imports read every <sce:import> of the root");
        let at_the_import = |error: crate::forge::error::ForgeError| {
            Located::new(error, diag_label, import.line, None)
        };
        let Some(dir) = dir else {
            return Err(at_the_import(
                ValidationError::FeatureModelNotRead {
                    src: import.src.clone(),
                }
                .into(),
            ));
        };
        // A defect of the model is reported at the model, in its own words.
        let imported = crate::forge::import_source::imported(dir, import)
            .map_err(|failure| failure.located(|error| at_the_import(error.into())))?;
        let Some(parsed) = imported.parsed else {
            return Err(at_the_import(
                ImportError::NotForge {
                    src: import.src.clone(),
                }
                .into(),
            ));
        };
        let ForgeDocument::FeatureModel(features) = &parsed.document else {
            return Err(at_the_import(
                ImportError::KindMismatch {
                    src: import.src.clone(),
                    declared: import.kind.to_string(),
                    actual: parsed.document.kind().to_string(),
                }
                .into(),
            ));
        };
        let feature_model = features.feature_model();
        crate::product_line::ProductLine::read(
            doc,
            Some((&feature_model, features.name.as_str(), node)),
            diag_label,
        )
    }

    fn parse_imported_forge_siblings(
        model: &SCXMLModel,
        base_dir: &Path,
        diag_label: &str,
    ) -> Result<ImportedSiblings, crate::forge::error::Located<crate::forge::error::ForgeError>>
    {
        use crate::forge::error::{ImportError, Located};
        use crate::forge::model::{ForgeDocument, ForgeKind};
        let mut schemas: std::collections::BTreeMap<String, crate::forge::model::EventSchemaModel> =
            std::collections::BTreeMap::new();
        let mut enums: std::collections::BTreeMap<String, crate::forge::model::EnumModel> =
            std::collections::BTreeMap::new();
        for import in &model.forge_imports {
            if !matches!(import.kind, ForgeKind::EventSchema | ForgeKind::Enum) {
                continue;
            }
            let at_the_import =
                |error: ImportError| Located::new(error.into(), diag_label, import.line, None);
            let source = crate::forge::import_source::ImportSource::read(base_dir, import)
                .map_err(|error| Located::new(error.into(), diag_label, import.line, None))?;
            // docs/adr/0166, D3: every event schema a statechart imports is the
            // schema of an event it takes or sends, and an event's name names
            // one schema, so an instance of a parametric schema, a record of a
            // family of many, is refused here, at the import.
            if import.kind == ForgeKind::EventSchema && !import.arguments.is_empty() {
                let generic = crate::forge::parser::parse_forge_with_imports(
                    &source.content,
                    source.label(),
                )?;
                if let Some(ForgeDocument::EventSchema(schema)) = generic
                    .filter(|generic| !generic.parameters.is_empty())
                    .map(|generic| generic.document)
                {
                    return Err(Located::new(
                        crate::forge::error::ValidationError::InstanceAsEvent {
                            src: import.src.clone(),
                            event: schema.event_name,
                        }
                        .into(),
                        diag_label,
                        import.line,
                        None,
                    ));
                }
            }
            // A defect of the sibling is reported at the sibling, in its own words.
            let Some(parsed) = crate::forge::import_source::imported(base_dir, import)
                .map_err(|failure| failure.located(at_the_import))?
                .parsed
            else {
                return Err(at_the_import(ImportError::NotForge {
                    src: import.src.clone(),
                }));
            };
            let actual = parsed.document.kind();
            if actual != import.kind {
                return Err(at_the_import(ImportError::KindMismatch {
                    src: import.src.clone(),
                    declared: import.kind.to_string(),
                    actual: actual.to_string(),
                }));
            }
            // A schema's defaults are what this machine's lift reads for a
            // field an older delivery lacks, so an enum default that names no
            // variant is refused here, at the sibling, and not left for the
            // lift to refuse every delivery it was meant to keep readable.
            // The schema's own imports are read beside the schema.
            crate::forge::schema_revision::check(
                &parsed,
                source.path.parent().unwrap_or(base_dir),
                source.label().diagnostic_label,
            )?;
            // A schema that grew is read only by a `sce-static` machine. There
            // every read of a field is the lift's, which takes a default where
            // a delivery lacks the field; under any other data model the script
            // engine binds `_event.data` to the delivery as it came, so the same
            // document would read one event two ways depending on the engine
            // that runs it. Refused at the import, where the author chose the
            // schema.
            let grew_outside_static = model.datamodel != crate::model::Datamodel::SceStatic
                && matches!(&parsed.document, ForgeDocument::EventSchema(schema) if schema.grew());
            if grew_outside_static {
                return Err(Located::new(
                    crate::forge::error::ValidationError::AttributeRuleViolated {
                        element: "<sce:import kind=\"event-schema\">".into(),
                        attr: "src".into(),
                        value: import.src.clone(),
                        rule: format!(
                            "a schema of one revision under datamodel=\"{}\" — this one grew \
                             (sce:revision past 1, or a field with sce:since or sce:default), \
                             and only a datamodel=\"sce-static\" machine reads a field's \
                             default, since only there is every read of the event's data the \
                             typed lift's",
                            model.datamodel.as_str()
                        ),
                    }
                    .into(),
                    diag_label,
                    import.line,
                    None,
                ));
            }
            match parsed.document {
                // The schema is held whole, a field that is a list, a record or
                // an optional over either included (docs/adr/0086, section 6):
                // a statechart may take its event. A use that reads its fields
                // one entry at a time is refused by name where it is written
                // ([`crate::forge::event_schema_check::check_composed_uses`]).
                ForgeDocument::EventSchema(schema) => {
                    schemas.entry(schema.name.clone()).or_insert(schema);
                }
                ForgeDocument::Enum(em) => {
                    enums.entry(em.name.clone()).or_insert(em);
                }
                _ => {}
            }
        }
        Ok((schemas, enums))
    }

    /// Two-role label contract — see [`DocumentLabel`]. `label.identifier`
    /// is the pure identifier stored in [`SCXMLModel::name`] (flows into
    /// template symbols, must be extension-free). `label.diagnostic_label`
    /// is the file label used by XSD `source_label`, every outer
    /// `Located::new(..., diagnostic_label, ...)` raise-site, and every
    /// helper `source_name` parameter threaded downstream. Should carry
    /// the full basename so `location.file` on NDJSON records is enough
    /// for downstream tooling to open the source without guessing the
    /// suffix.
    fn parse_impl(
        &mut self,
        content: &str,
        label: DocumentLabel<'_>,
        base_dir: Option<&Path>,
    ) -> Result<SCXMLModel, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::error::{ForgeError, Located, XmlError};
        // ADR 0057 §6: a selection reads the variant it denotes, and the parse
        // of that variant is the parse of a plain document — no import, no
        // condition — whose every position is the source's.
        if let Some(features) = self.features.take() {
            let variant = self.derive_variant(content, &features, base_dir, label.diagnostic_label);
            let parsed = variant.and_then(|(text, inherited)| {
                self.inherited = inherited;
                let parsed = self.parse_impl(&text, label, base_dir);
                self.inherited = None;
                self.variant = Some(text);
                parsed
            });
            // The variant knows the configuration it is (ADR 0057 §7): the
            // selection, which the derivation held to the model, as a set.
            let parsed = parsed.map(|mut model| {
                let mut configuration = features.clone();
                configuration.sort();
                configuration.dedup();
                model.configuration = Some(configuration);
                // Each node is named by where it stands in the document (§2),
                // so a variant's symbols are the document's.
                model.document_positions = self
                    .variant
                    .as_deref()
                    .and_then(|variant| document_positions(content, variant, &model));
                model
            });
            self.features = Some(features);
            return parsed;
        }
        let DocumentLabel {
            identifier: name,
            diagnostic_label: diag_label,
        } = label;

        // W3C SCXML + sce: namespace schema validation. Runs before any
        // structural parsing so malformed documents fail fast at the
        // system boundary with libxml2's line/column diagnostics. The
        // schema (`schemas/sce-forge.xsd`) is permissive for W3C SCXML
        // structural elements (xs:any lax) and strict for sce:* — pure
        // statechart documents pass through trivially while inline forge
        // kinds on <data> still get their sce: attributes validated.
        // Not silently skipped when validation cannot run. `validate_or_skip`
        // used to return `Ok(())` for both "validated clean" and "no schema
        // reachable", so a build that stopped validating at the system boundary
        // reported the same success as one that validated — the exact
        // degradation this gate exists to prevent. It now returns which case it
        // is, and a non-validating parse says so once per process on stderr.
        // Once, not per document: N identical lines on a batch run train the
        // reader to ignore them, which is silence with extra steps.
        //
        // How deep the text nests is held first: the validator descends into
        // it, as every reader does.
        crate::nesting::shallow(content).map_err(|e| Located::unread(&e, diag_label))?;
        let outcome =
            crate::forge::xsd_validator::validate_or_skip(content, diag_label).map_err(|errs| {
                Located::new(
                    ForgeError::Xml(XmlError::SchemaValidation(errs)),
                    diag_label,
                    None,
                    None,
                )
            })?;
        crate::forge::xsd_validator::warn_if_not_validated(outcome);

        let doc = crate::nesting::document(content).map_err(|e| Located::unread(&e, diag_label))?;
        let root = doc.root_element();

        // What this parse reads of the document, so an `sce:` attribute
        // nothing reads is refused when it ends rather than dropped. Open
        // before the first read (`sce:kind`, just below).
        let recording = crate::read_ledger::Recording::open(&root);

        // §wire-W4 D2: catch the previously-silent failure mode where
        // the SCXML pipeline is asked to compile a non-SCXML document
        // (root tag isn't `<scxml>` in the SCXML namespace). Without
        // this check, `parse_states` walks an unrecognised tree and
        // yields an empty model — a `feedback_silently_broken_hooks.md`
        // situation. The `classify_document` router upstream sends
        // `<sce:codec>` etc. to the Forge pipeline before they reach
        // here, so this guard only fires for genuinely-misclassified
        // or hand-mangled input. The namespace gate (parallels
        // `sce/src/parsing/SCXMLParser.cpp::parseInternal`) rejects
        // `<framework:scxml>` foreign-NS roots that share the local
        // name; XSD validation upstream catches most of these but
        // this is defense-in-depth and documents the invariant in
        // code at the model-construction boundary.
        if root.tag_name().name() != "scxml" || !is_scxml_ns(&root) {
            // The record's `actual` is the root's own name, placed where it
            // begins in the root's start tag (SCE_ERROR_CONTRACT §2.2).
            return Err(crate::forge::parser::located(
                &root,
                diag_label,
                ForgeError::Xml(XmlError::WrongRootElement {
                    found: root.tag_name().name().to_string(),
                }),
            ));
        }

        // A forge document wears the same `<scxml>` root, so the guard
        // above cannot see it. Left alone it parses to a stateless model
        // and the author is told "No state nodes found in SCXML document"
        // — a repair instruction pointing at the one thing that is not
        // wrong. SCE_ERROR_CONTRACT.md §4.1 makes `sce:kind` the routing
        // key, and `classify_document` is the primitive; the CLI asks it
        // and the library entries did not, so only build.rs consumers
        // got the misleading answer.
        //
        // A `test-component` is a statechart of the test profile
        // (docs/SCE_TEST_PROFILE.md §11.5), and is read here.
        let declared_kind = match crate::forge::parser::detect_kind_from_node(&root) {
            Ok(Some(kind)) if !kind.reads_as_statechart() => {
                return Err(Located::new(
                    crate::forge::error::ValidationError::WrongPipeline {
                        kind,
                        pipeline: crate::pipeline::Pipeline::Scxml,
                    }
                    .into(),
                    diag_label,
                    None,
                    None,
                ));
            }
            Ok(Some(kind)) => kind,
            Ok(None) | Err(_) => crate::forge::model::ForgeKind::Statechart,
        };

        // The same precondition the forge parse entry holds: a document
        // reaching model construction has been through expansion.
        // `parse_file` runs the expander itself, so only the in-memory
        // entries can arrive unexpanded — and `parse_states` selects
        // children by tag name, so a surviving directive is skipped and
        // the states it was carrying are absent from a model that
        // reports no error.
        reject_unexpanded_directives(&root, diag_label)?;

        // §scxml-3.2: every element takes the children its content model
        // names, and the readers below ask for children by name, so a child
        // written anywhere else was never read: a `<transition>` under
        // `<scxml>` was dropped, with its actions, and the document built
        // with exit 0 (reported 2026-12-03). A child an element requires and
        // lacks (the `<transition>` of an `<initial>`, the root's every
        // state) was read as nothing in the same way. Judged here, before the
        // first read, so the refusal names the element written in the wrong
        // place, or the one that lacks a child, rather than whatever that
        // breaks further on.
        crate::scxml_content_model::refuse_outside_content_model(
            &root,
            diag_label,
            crate::scxml_content_model::Role::Statechart,
        )?;

        // §scxml-3.3.1 + §scxml-3.12.1: check every identifier-bearing
        // attribute against the grammar W3C gives it, while the tree is
        // still in hand and before any of it becomes a model field.
        //
        // Here rather than at the twenty-odd sites below that read these
        // attributes: a guard per site is a guard the twenty-first
        // forgets, and one sweep is exhaustive over the document instead
        // of over this function's call graph. It runs after
        // `reject_unexpanded_directives` because a pre-expansion
        // placeholder (`id="s_{$id}"`) is not an identifier yet.
        crate::scxml_identifier::reject_malformed(
            &root,
            diag_label,
            crate::scxml_identifier::Dialect::Statechart,
        )?;

        // §scxml-3.6: Get initial attribute
        let mut initial = root.attribute("initial").unwrap_or("").to_string();
        if initial.is_empty() {
            // Default to first child state in document order
            for child in root.children() {
                if child.is_element() && is_scxml_state_element(&child) {
                    if let Some(id) = child.attribute("id") {
                        initial = id.to_string();
                        break;
                    }
                }
            }
        }

        // SCE Protocol-Synthesis RFC §synth-5-J-2 + §synth-5-L:
        // `<scxml sce:capacity="N">` declares the
        // per-document event-queue capacity. Two-pass extraction:
        // (1) read the namespaced attribute via the SCE_NAMESPACE
        // URI; (2) if present, parse as u32 and reject zero / non-
        // numeric values with `validation/attribute-rule-violated`. Absent
        // ⇒ `None`, deploy.yaml `default_event_queue_capacity`
        // fallback applies later in the toolchain (populator hook
        // mirrors the `cache_platform` precedent in
        // `compile_forge_with_deploy`). The value feeds the
        // `EVENT_QUEUE_CAPACITY` bound of the heapless event queue
        // in `--no-std` emission.
        let event_queue_capacity = root_capacity(&root, "capacity", diag_label)?;
        // docs/adr/0132: `<scxml sce:scheduler-capacity="N">` declares the most
        // delayed events the machine's delayed-send queue holds at once, which a
        // bare-metal build of a document whose capacity the generator proves no
        // bound for is sized by. Read by the same rule as `sce:capacity`.
        let scheduler_capacity = root_capacity(&root, "scheduler-capacity", diag_label)?;
        // docs/adr/0169, D2 item 5: `<sce:budget ticks="N"/>` under the root
        // declares the most ticks one macrostep may cost, in place of the
        // default of a macrostep, read by the reader an algorithm's signature
        // reads its own with.
        let budget = root_budget(&root, diag_label)?;
        // docs/adr/0169, D4: `<sce:exempt obligation reason>` under the root
        // waives an obligation of the machine, with its reason.
        let exemptions = root_exemptions(&root, diag_label)?;

        // SCE Accepted Subset §2.16: `<scxml sce:interface="closed">`
        // declares that every event crossing the statechart's boundary is
        // one an imported event-schema names. One value, because the
        // other is the attribute's absence: the W3C default is open, and a
        // spelling of it would be a second way to say nothing.
        let interface_closed = match crate::sce_attr::read(&root, "interface") {
            None => false,
            Some("closed") => true,
            Some(raw) => {
                return Err(crate::forge::error::Located::new(
                    crate::forge::error::ValidationError::AttributeRuleViolated {
                        element: "scxml".to_string(),
                        attr: "sce:interface".to_string(),
                        value: raw.to_string(),
                        rule: "\"closed\", or absent for an open interface".to_string(),
                    }
                    .into(),
                    diag_label,
                    None,
                    None,
                ));
            }
        };

        // `<scxml sce:transition-table="emit">` declares that the generated
        // machine carries its own transitions as constant data
        // (`docs/SCE_TRANSITION_TABLE.md`). The design says it, and not the
        // build's command line, so the request is part of the source set the
        // machine's `source-hash` covers, and every way of generating the
        // document produces the same machine. One value, for the reason
        // `sce:interface` has one: the other is the attribute's absence.
        let transition_table_declared = match crate::sce_attr::read(&root, "transition-table") {
            None => false,
            Some("emit") => true,
            Some(raw) => {
                return Err(crate::forge::error::Located::new(
                    crate::forge::error::ValidationError::AttributeRuleViolated {
                        element: "scxml".to_string(),
                        attr: "sce:transition-table".to_string(),
                        value: raw.to_string(),
                        rule: "\"emit\", or absent for a machine that carries no transition table"
                            .to_string(),
                    }
                    .into(),
                    diag_label,
                    None,
                    None,
                ));
            }
        };

        // `<scxml sce:transition-function="emit">` declares that the document
        // is also generated as a pure function of (leaf state, event), in a
        // file beside the machine that depends on no SCE runtime
        // (`docs/SCE_TRANSITION_FUNCTION.md`). A fact of the document for the
        // reason `sce:transition-table` is one, and with one value for the
        // same reason: the other is the attribute's absence. What the
        // declaration admits is judged after analysis, by
        // `crate::scxml_transition_function`.
        let transition_function_declared = match crate::sce_attr::read(&root, "transition-function")
        {
            None => false,
            Some("emit") => true,
            Some(raw) => {
                return Err(crate::forge::error::Located::new(
                    crate::forge::error::ValidationError::AttributeRuleViolated {
                        element: "scxml".to_string(),
                        attr: "sce:transition-function".to_string(),
                        value: raw.to_string(),
                        rule: "\"emit\", or absent for a machine generated without a \
                                   transition function"
                            .to_string(),
                    }
                    .into(),
                    diag_label,
                    None,
                    None,
                ));
            }
        };

        // SCE Protocol-Synthesis RFC §synth-5-O: anchor the model at the
        // `<scxml>` root element's post-preprocessor position. Codegen
        // templates lower this to the top-level SCE-MAP marker above
        // the generated state machine. The position is read from the
        // expanded text, and it is the authored one all the same: every
        // `<xi:include>` / `<sce:use>` splice happens inside the root
        // element, so nothing expansion adds can come before `<scxml>`.
        // (This comment used to credit the error-path mapping with the
        // correctness; that mapping never touched a success-path
        // position.)
        let root_pos = root.document().place_at(root.range().start);
        let root_source_location = Some(crate::forge::error::SourceLocation {
            file: artifact_label(diag_label),
            line: Some(root_pos.row),
            col: Some(root_pos.col),
        });

        // Capture `<sce:import>` declarations on the statechart root.
        // The same parser pass used by Forge documents (codec / lookup
        // / event-schema / …) so the wire shape and rejection
        // semantics (missing `src`, missing `kind`, unknown kind,
        // duplicate alias) stay byte-identical with the Forge side.
        //
        // Per-statechart visibility lets validators decide which
        // schemas are in-scope for THIS document, replacing the
        // legacy single-global-registry approach where every kind
        // declaration anywhere in the build became visible to every
        // statechart. Downstream consumers:
        //
        //   * receive-side EventSchema typecheck
        //     (`forge::event_schema_check::check`) — filters to
        //     event-schema imports declared on this statechart so a
        //     schemaless statechart keeps the dynamic `_event.data`
        //     baseline even when other statecharts in the same build
        //     declare schemas.
        //   * send-side EventSchema typecheck
        //     (`forge::event_schema_check::check_send_side`) — same
        //     filter, applied at `<send>` / `<raise>` payload sites.
        //   * mesh cross-machine validator
        //     (`mesh::deploy::validate_event_schemas_cross_machine`)
        //     — compares per-machine import visibility so cross-
        //     machine sends whose sender and receiver declare
        //     different schemas (or only one side declares one)
        //     surface as `mesh/event-schema-mismatch`.
        // docs/adr/0166, D1: a statechart declares no parameter and names none.
        crate::forge::type_param::refuse_in_statechart(&root, diag_label)?;
        let forge_imports = crate::forge::parser::parse_imports(&root, diag_label)?;
        // The same reader a forge root uses, so both pipelines hold a
        // `<sce:kind-basis>` to one set of rules.
        let kind_basis = crate::forge::kind_basis::read(&root, declared_kind, diag_label)?;

        let mut model = SCXMLModel {
            name: name.to_string(),
            scxml_name: root.attribute("name").unwrap_or("").to_string(),
            // §scxml-3.2: the initial transition's target set, as written —
            // taken here, before `resolve_deep_initial` and
            // `apply_parallel_initial_overrides` rewrite `initial`.
            initial_targets: initial.split_whitespace().map(str::to_string).collect(),
            initial,
            initial_spelling: AttributeSpelling::of(&root, None, "initial"),
            binding: root.attribute("binding").unwrap_or("early").to_string(),
            datamodel: resolve_declared_datamodel(root.attribute("datamodel"))
                .map_err(|e| crate::forge::error::Located::new(e.into(), diag_label, None, None))?,
            event_queue_capacity,
            scheduler_capacity,
            budget,
            exemptions,
            interface_closed,
            transition_table_declared,
            transition_function_declared,
            source_location: root_source_location,
            forge_imports,
            kind_basis,
            ..Default::default()
        };
        // docs/adr/0116, D3: `<scxml sce:principal="Person">` names the record the
        // document reads the person an instance acts for as, held to its fields
        // where the imports are read (`forge::principal::check_declaration`). Read
        // before the states, whose transitions may require one.
        model.principal = crate::forge::principal::declared(&root, &model, diag_label)?;

        // docs/SCE_TEST_PROFILE.md §11.5: a `test-component` declares its
        // ports, timers and module parameters, adds statements, and invokes
        // its PTCs; its transitions and sends read the profile's attributes as
        // they are parsed below, because this is set. In any other statechart
        // nothing reads them, and the read ledger refuses each as unread.
        if declared_kind == crate::forge::model::ForgeKind::TestComponent {
            let profile =
                crate::test_component::read(&root, &model.name, model.datamodel, diag_label)?;
            // docs/adr/0091 §3; docs/SCE_TEST_PROFILE.md §8.2, §11.5: what a
            // test component refuses of what it writes itself, before any
            // rule of the data model or of the statechart is asked, so a
            // construct the profile has no place for is refused as the
            // profile's and not as one of those.
            crate::test_component::rules::check_document(
                &root,
                &profile,
                &model.forge_imports,
                &model.name,
                diag_label,
            )?;
            model.test_component = Some(profile);
        }

        // Every reader below takes the one directory `import_dir` chooses, so
        // they cannot disagree about where a relative `src` points.
        let import_dir = base_dir.map(|dir| self.import_dir(&model, dir));
        // ADR 0057: the conditions on the document's elements, read against
        // the feature model it imports, before any element is parsed, so each
        // element's presence is stamped on it as it is built (§9), and the
        // family check of its references. Read here, inside the parse's ledger,
        // so a condition is a read attribute; every reader below sees the
        // document as the variant with every feature on, which holds every
        // element.
        model.product_line =
            Self::read_product_line(&doc, &model, import_dir.as_deref(), diag_label)?;
        if let Some(product_line) = &model.product_line {
            product_line.check_references(diag_label)?;
            // An `<sce:import>` is read above, before the conditions were, so
            // its own are stamped here: one import for each element
            // `parse_imports` read, in its order (ADR 0057 §7).
            for (import, element) in model
                .forge_imports
                .iter_mut()
                .zip(crate::forge::parser::sce_children(&root, "import"))
            {
                import.presence = product_line.presence_at(&element.range());
                import.requires = product_line.requires_at(&element.range());
            }
        }

        // §scxml-B-1: refuse constructs the declared data model has no
        // language for, before anything downstream reads them. Placed
        // ahead of every other parse step because the alternative is to
        // build a model whose expressions were never in a language the
        // document named — the state the `datamodel` attribute existed to
        // prevent and, until now, did not.
        enforce_datamodel_languages(&root, model.datamodel, diag_label)?;
        enforce_static_datamodel(
            &root,
            model.datamodel,
            model.test_component.is_some(),
            diag_label,
        )?;

        // docs/adr/0111, D3: the kinds of handle the host holds of what the
        // machine keeps for it, each a table of the machine's door. Read
        // before the datamodel, whose `handle:<kind>` variables name them.
        self.parse_sce_host_handles(&root, &mut model, diag_label)?;
        // docs/adr/0111, D1: a document that imports a link imports the records
        // its table is typed by, whether its text does or not, before the
        // datamodel, whose `link:<alias>` variables are held in one of them;
        // and the record a refusal carries, where a link it imports posts its
        // refusals (D2).
        crate::forge::link_dial::derive_imports(&mut model, import_dir.as_deref());

        // Parse datamodel
        self.parse_datamodel(&root, &mut model, diag_label)?;

        // docs/adr/0165, D1: the graphs the document declares, each a name
        // for the relation the build reads off two of the datamodel's tables.
        self.parse_sce_graphs(&root, &mut model, diag_label)?;

        // Parse global scripts
        self.parse_global_scripts(&root, &mut model, base_dir, diag_label)?;

        // Parse Named Context declarations (must be before states for transforms)
        self.parse_sce_contexts(&root, &mut model, diag_label)?;

        // Top-level `<sce:driver
        // href="..."/>` references. Resolution against `deploy.yaml`'s
        // `platform.driver_root` happens at compile-model time; this
        // pass only captures the verbatim author-written strings and
        // their source positions so a missing `href` surfaces at parse
        // time and the codegen-time `#include` emit has a stable
        // document-order index.
        self.parse_sce_drivers(&root, &mut model, diag_label)?;

        // Capture every top-level
        // `<sce:session-role kind="..."/>` declaration on the SCXML
        // root. The orchestrator reads `declared_session_
        // roles` to drive the cross-doc listener-pair join (it
        // replaced an earlier `Accepting.*` substate string-match).
        // This pass
        // surfaces parse-time `scxml/unknown-session-role-kind` (kind
        // outside the v1 vocabulary) and `scxml/duplicate-session-
        // role-declaration` (same kind declared twice on one doc).
        self.parse_sce_session_roles(&root, &mut model, diag_label)?;

        // docs/adr/0109, D11: the steps a state an earlier version of this
        // document saved is carried to this one by, each shape file read from
        // the directory the imports are read from. A file read is an input of
        // the build, as an included fragment is.
        let (migrations, shape_files) = crate::forge::saved_migration::read(
            &root,
            model.datamodel,
            import_dir.as_deref(),
            diag_label,
        )?;
        model.migrations = migrations;
        self.preprocessor_deps.extend(shape_files);

        // Every pass from here on names a state element by its id.
        refuse_repeated_state_ids(&root, diag_label)?;

        // Rank state elements by document position before parsing them —
        // `parse_states` visits one element name at a time, so it cannot
        // number a mixed sibling set correctly on its own.
        self.assign_document_order(&root);
        // §scxml-3.14: a state element that names no id is given one, so the
        // states pass below finds every element the ranking above numbered.
        self.assign_anonymous_state_ids(&root);
        // A variant's states keep the ranks and generated ids they have in
        // the document it was derived from (ADR 0057 §9).
        self.inherit_names(&doc);
        // Every invoke id the author wrote, read before the first invoke is
        // parsed, so an id generated for an earlier invoke steers clear of one
        // written after it.
        self.authored_invoke_ids = authored_invoke_ids(&root);

        // SCE Protocol-Synthesis RFC §synth-5-E — `<sce:on-sample>`
        // placement (parent must be `<state>` or `<parallel>`) is a walk of
        // the document alone, so it runs before the states pass: that pass
        // refuses an SCE element where executable content stands that it
        // does not take, and an `<sce:on-sample>` written inside an
        // `<onentry>` is owed this refusal, which names where it belongs,
        // rather than that one's list of executable content.
        validate_on_sample_placement(&root, diag_label)?;

        // Parse states recursively
        self.parse_states(&root, None, &mut model, base_dir, diag_label)?;

        // The rest of the `<sce:on-sample>` structural validators run
        // immediately after the states pass so the diagnostic surfaces
        // before any downstream derivation (feature detection,
        // parallel-region computation, etc.) can mis-interpret a
        // malformed extension. Checks in fixed order:
        //   1. per-state link uniqueness,
        //   2. event-name vs W3C internal-event-prefix collision,
        //   3. callback paths.
        // First failure short-circuits — the early author-facing
        // signal beats accumulating multiple structural diagnostics
        // for the same well-known authoring mistake.
        validate_on_sample_uniqueness(&model, diag_label)?;
        validate_on_sample_event_names(&model, diag_label)?;
        validate_on_sample_callback_paths(&model, diag_label)?;

        // Session-role naming guard —
        // an SCXML carrying any `Accepting` or `Accepting.*` state id
        // claims the canonical session-FSM accept-side state shape;
        // it must declare the role explicitly via
        // `<sce:session-role kind="accept-side"/>` or it is either a
        // missing role declaration or a name collision. The walker
        // (formerly the substate-driven join in
        // `resolve_listener_links`) lives here so the partial-claim
        // surfaces at parse time, independently of any deploy.yaml.
        validate_axis3_accept_side_state_naming(&root, &model, diag_label)?;

        // Feature detection
        self.detect_features(&mut model);

        // Named Context validation
        self.validate_context_usage(&model, diag_label)?;

        // Resolve deep initial state
        self.resolve_deep_initial(&mut model);

        // §scxml-3.13: Apply parallel initial overrides
        self.apply_parallel_initial_overrides(&mut model);

        // Resolve history targets
        self.resolve_history_targets(&mut model);

        // Compute history leaf targets (resolve default_target to leaf state)
        let history_ids: Vec<String> = model.history_states.keys().cloned().collect();
        for hid in &history_ids {
            if let Some(info) = model.history_states.get(hid) {
                let leaf = model.resolve_to_leaf(&info.default_target);
                let info_mut = model.history_states.get_mut(hid).unwrap();
                info_mut.leaf_target = leaf;
            }
        }

        // Compute initial_leaf
        if !model.initial.is_empty() {
            model.initial_leaf = model.resolve_to_leaf(&model.initial);
        }

        // Children in document order, and the parallel regions they make
        self.compute_children(&mut model);

        // Detect transition/entry/exit actions, hierarchy
        self.detect_transition_actions(&mut model);
        self.detect_entry_exit_actions(&mut model);
        self.detect_hierarchy(&mut model);

        // Add done.state events
        self.add_done_state_events(&mut model);

        // Set invoke event flags
        self.set_invoke_event_flags(&mut model);

        // Collect child→parent events
        self.collect_child_to_parent_events(&mut model, base_dir);

        // Parse initial_children
        self.parse_initial_children(&mut model);

        // EventSchema MCU native lowering
        // — resolve `<sce:import kind="event-schema">` siblings into the
        // `event_name → EventSchemaModel` map BEFORE the script-engine
        // analyzer runs, so a transition guard reading a typed
        // `_event.data.<field>` whose event carries an imported schema is
        // recognised as natively lowerable (no runtime script engine —
        // the form no_std MCU targets require). The in-memory
        // `parse_string` path (WASM) passes `base_dir = None` and has no
        // sibling files to follow, so it keeps the dynamic `_event.data`
        // String baseline.
        //
        // [`SCXMLModel::imported_event_schemas`] is written here and
        // nowhere else, and it is the map every downstream typed-path
        // consumer reads: the script-engine analyzer's lowerability
        // verdict, the `native_typed_inject_events` switchboard, and all
        // six backend payload builders. Resolution is therefore the seam
        // that *admits* a document to the typed path, so it is also where
        // the typed path's validators must run — against this very map,
        // not a separately-resolved one.
        //
        // Validating here rather than in the build orchestrator is
        // load-bearing, not incidental. Codegen entry points that parse a
        // single document (`sce-codegen generate`) never reach
        // `compile_scxml_with_imports`, so validators hung off the
        // orchestrator do not run for them: an unresolvable
        // `_event.data.<field>` was lowered into a payload-struct field
        // access that does not exist, and the defect surfaced as a
        // compile error in the *generated* code with nothing pointing back
        // at the offending `cond`. Any future entry point that parses a
        // document is now validated by construction.
        //
        // Every reader below takes the one directory `import_dir` chose above.
        if let Some(dir) = import_dir.as_deref() {
            // docs/SCE_TEST_PROFILE.md §11.5: what a test component asks of
            // the port types, templates and components it names, read from
            // the same directory every reader below reads, and the record each
            // template a receive branch matches with is of, and what a machine
            // names of each template it imports. Nothing for any other
            // statechart.
            let profile =
                crate::test_component::rules::read_imports(&root, &model, dir, diag_label)?;
            model.received_records = profile.received_records;
            model.test_templates = profile.templates;
            let (schemas_by_stem, enums_by_stem) =
                Self::parse_imported_forge_siblings(&model, dir, diag_label)?;
            model.imported_event_schemas =
                crate::forge::event_schema_check::resolve_imported_event_schemas(
                    &model,
                    &schemas_by_stem,
                );
            model.imported_records = crate::forge::event_schema_check::resolve_imported_records(
                &model,
                &schemas_by_stem,
            );
            // The ends of each kind of host handle carry the record the
            // standard library gives them, under each end event's own name
            // (docs/adr/0111, D3), before anything reads the event map.
            crate::forge::host_handle::type_ends(&mut model, diag_label)?;
            // The links the document imports, each a table of instances the
            // machine keeps, and the dials it asks for, judged against them; the
            // events of each table bound to the records they carry before
            // anything reads the event map (docs/adr/0111, D1).
            crate::forge::link_dial::read_kinds(&mut model, dir, diag_label)?;
            // The fields an imported schema types `link:<alias>`, each held to
            // the link of this document's imports whose document its own
            // import names (docs/adr/0111, amendment of 2026-12-14).
            crate::forge::link_handle::bind_schema_links(&mut model, dir, diag_label)?;
            crate::forge::link_dial::resolve(&mut model, diag_label)?;
            // Each record with the scope its own document names types in, so a
            // place inside a record a field holds is typed at any depth
            // (docs/adr/0086, section 6.2). The marks of every record it reaches
            // are read in the same walk (docs/adr/0109, D14 and Open question 9).
            let imported = crate::forge::import_source::imported_types(&model.forge_imports, dir);
            model.imported_type_scope = imported.scope;
            model.imported_marks = imported.marks;
            // A record a schema this document imports holds, at any depth, is
            // known through the imports of the document that declares it, and
            // held by the machine under a name of its own where this document
            // does not import it: a statechart imports a document only for a
            // name its own text writes (docs/adr/0086, section 1.8, amended
            // 2026-12-03). Named once here, before the enum fields of every
            // schema are named below, so a record held this way has its enum
            // fields named as an imported one's are.
            crate::forge::event_schema_check::name_schema_records(
                &mut model,
                &imported.documents.schemas,
            );
            // The rows of each link the document imports, each an event of the
            // machine whose data is the record view of the value its row
            // carries, bound once the records are read and named, before
            // anything reads the event map (docs/adr/0111, D1).
            crate::forge::link_rows::type_rows(&mut model, dir, diag_label)?;
            // The record view of each codec a test component imports, held as
            // the record its messages are, once the records are read and
            // before anything reads the event map (docs/adr/0102, section 1.1).
            crate::forge::record_view::bind_messages(&mut model, dir, diag_label)?;
            // A variable of a member of an inductive document is held to its
            // member's least value and least depth, and each import to the
            // member it names, against the scope just read (docs/adr/0164, D3).
            crate::forge::inductive::check_statechart(&model, dir, diag_label)?;
            // A schema whose field is a list, a record or an optional over
            // either is held whole: the statechart's expressions are typed over
            // it at any depth (docs/adr/0086, section 6), the readers of the
            // entry views below read it as no schema of theirs, and each use no
            // backend lowers yet is refused by name where the machine is
            // generated (`crate::forge::event_schema_check::check_composed_uses`).
            //
            // A record variable's schema has to declare a field: a schema
            // with none names an event that carries no data, and no backend
            // emits a payload struct for it.
            crate::forge::event_schema_check::check_records_carry_payload(
                &model,
                &model.imported_records,
                diag_label,
            )?;
            // The answer schema a model's generation names (docs/adr/0087,
            // section 4.1) is an imported schema too: judged against the same
            // map, and folded here into the machine's table of answer schemas,
            // before the request it writes a field of is judged.
            model.answer_schemas = crate::forge::model_answer::resolve(&model, diag_label)?;
            // The entry schema an audit append names (docs/adr/0109, D14) is an
            // imported schema too, judged against the same map before the
            // request it writes a field of is judged.
            crate::forge::audit_entry::resolve(&model, diag_label)?;
            // The schema of the form an exchange sends (docs/adr/0150, D4) is an
            // imported schema too, judged against the same map before the
            // request it fills a field of is judged.
            crate::forge::http_form::resolve(&model, diag_label)?;
            // The record a COSE operation signs, seals, verifies or opens by
            // name (docs/adr/0109, D9) is an imported schema too, judged
            // against the same map before the request it fills a field of is
            // judged.
            crate::forge::payload_record::resolve(&model, diag_label)?;
            // A fact a session says into its journal is a record of an imported
            // schema too (docs/adr/0114, D1): judged against the same map, and
            // what its entry is made by written onto the send.
            crate::forge::journal::resolve(&mut model, diag_label)?;
            // A person a session says stands no more is a record of an imported
            // schema as well (docs/adr/0238, step 8): judged against the same map.
            crate::forge::revocation::resolve(&model, diag_label)?;
            // A read of the event journal names its stream and the union of the
            // facts it reads (docs/adr/0114, D5), judged against the same scope.
            crate::forge::journal::resolve_reads(&model, diag_label)?;
            // A mark of a schema is followed where a value's type is known, and
            // a statechart of any data model but `sce-static` has none: one that
            // imports a schema marking a field is refused here, by every route
            // that parses it (docs/adr/0109, Open question 9).
            crate::forge::sensitivity::refuse_untyped(&model, diag_label)?;
            // A reference to a blob is found by its type too, and is held by what
            // a store granted it to: refused under a data model that types no
            // value, and in a value the deployment supplies (docs/adr/0153, D3
            // and D9).
            crate::forge::blob_ref::check_statechart(&model, diag_label)?;
            // A host-run `<invoke>`'s typed interface names imported
            // schemas by alias, so it is judged against the alias map just
            // resolved — and its completion is bound to its result schema
            // before any typed-path validator reads the event map below.
            // A call of a seam names the operation of an imported seam, and its
            // request and completion are records the build derives of the
            // operation (docs/adr/0170, the amendment of order step 6, items 1 to
            // 4), so it is judged and its records derived here, against the same
            // imports, before any typed invoke is judged.
            crate::forge::seam_call::resolve(&mut model, dir, diag_label)?;
            crate::forge::typed_invoke::validate(&model, &model.imported_records, diag_label)?;
            // An invoke of a standard host type (docs/SCE_HOST_FEATURES.md) is
            // held to the records the standard library gives that type.
            crate::forge::standard_host::validate(&model, diag_label)?;
            // A verification or an opening that names a record completes with
            // the record the build derives of the library's result, so that is
            // what its completion is bound to below (docs/adr/0109, D9).
            crate::forge::payload_record::derive_completions(&mut model, diag_label)?;
            // A page of the event journal completes with the record the build
            // derives of the library's result, its entries holding the union
            // the read names (docs/adr/0114, D5).
            crate::forge::journal::derive_reads(&mut model, diag_label)?;
            crate::forge::typed_invoke::bind_results(&mut model);
            // A closed interface is judged against the schemas just
            // resolved, here where they are read and for the same reason
            // the typed-path validators are: every entry point that parses
            // a document from a file reaches this seam.
            crate::scxml_interface::validate(&model, dir, diag_label)?;
            model.imported_callees =
                crate::forge::static_imports::resolve(&model, dir, diag_label)?;
            // Each `<sce:call>` names the arguments its algorithm writes in
            // place, read from the callee just resolved, so what the statement
            // writes is the callee's wherever it is walked (docs/adr/0108, D6
            // items 2 and 3).
            crate::forge::static_imports::name_in_place_arguments(&mut model);
            // A variable that holds a view is of the record the build derives
            // for its value, and binds the view's tables (docs/adr/0151, D9):
            // read here, once every record the statechart imports is, before
            // any expression that reads it is judged.
            crate::forge::view::held::resolve(&mut model, dir, diag_label)?;
            // The enums the document imports, kept on the model: an `enum:<alias>`
            // variable is declared from one, and a backend that lowers the document
            // declares its type from the same model.
            model.imported_enums =
                crate::forge::event_schema_check::resolve_imported_enums(&model, &enums_by_stem);
            // Each enum the document holds values of, by the document it is:
            // what a saved state and the Mesh check name an enum by
            // (docs/adr/0044), and what a schema's enum field is named by in this
            // document (docs/adr/0054).
            model.enum_documents = crate::forge::schema_revision::enum_documents(&model, dir);
            // docs/adr/0111, D2: the enum of each link's refusal path is the
            // link's own, held with the enums the document imports, and the
            // `reason` of each link's refusal event is of the enum document the
            // standard record imports.
            crate::forge::link_rows::hold_refusal_enums(&mut model);
            // docs/adr/0111, D1: so is the enum of the listeners of each link
            // that names them, which the event of its open carries a value of.
            crate::forge::link_rows::hold_listener_enums(&mut model);
            // docs/adr/0102, section 1.1: so is the enum of the tag of each
            // union the record view of a codec a test component imports
            // holds, which a value of the union is read by.
            crate::forge::record_view::hold_message_enums(&mut model, dir);
            // Each record and union a schema the document imports holds, at any
            // depth, as the document that declares it declares it: what the Mesh
            // check judges two machines' schemas of one event by, field by field
            // in each schema's own scope (docs/adr/0086, section 10.3). Read in
            // the walk that read the scope above.
            model.record_documents = imported.documents;
            // The text templates the document renders, each with the enum its every
            // enum hole holds and the longest text it renders, keyed as the enum
            // documents above are (docs/adr/0087, section 3.1, item 6).
            model.imported_text_templates =
                crate::forge::text_template::resolve(&model, dir, diag_label)?;
            // The text codecs the document's lifts read a text by, each with the
            // plan of its grammar (docs/adr/0163, D12), held to its checks here
            // where it is imported.
            model.imported_text_codecs = crate::forge::text_lift::resolve(&model, dir, diag_label)?;
            // A schema's enum field holds the enum document the schema imports,
            // whatever this document imports under the alias the schema writes:
            // renamed here to this document's name for that enum, once, before
            // anything reads the field's enum by name.
            crate::forge::event_schema_check::name_schema_enums(&mut model);
            // A record that holds a map or a set has no wire form: a read of
            // its event's data, a send of its event and a lift into it are
            // each refused where they are written (docs/adr/0108, D13).
            crate::forge::record_map::check_statechart(&model, diag_label)?;
            // A JSON object of no schema stands in a variable and in a record
            // the document imports, and in no other place of either
            // (docs/adr/0163, "Amendment (2026-12-25)", A1).
            crate::forge::json_object_positions::check_statechart(&model, diag_label)?;
            // A record or a variable that nests deeper than a runtime reads a
            // JSON text would be delivered or restored by none (docs/adr/0087,
            // "Amendment (2026-12-25)"): asked once every record the build
            // derives is held beside the imported ones.
            crate::forge::json_depth::check_statechart(&model, diag_label)?;
            let held_enums = model.held_enums();
            let entry_schemas = model.entry_event_schemas();
            crate::forge::event_schema_check::check(
                &model,
                &entry_schemas,
                &held_enums,
                diag_label,
            )?;
            crate::forge::event_schema_check::check_send_side(
                &model,
                &entry_schemas,
                &held_enums,
                diag_label,
            )?;
            // §scxml-G-7 — `<sce:action>` native host dispatch is
            // engine-free by definition, so a non-conforming construct is
            // a rejection rather than a degradation to the script engine.
            // It reads the same map, so it belongs to the same seam.
            crate::forge::native_action::validate(&model, &entry_schemas, diag_label)?;
        }

        // docs/adr/0165, D3: each `<sce:prune>` names the tables its graph
        // declares, so what the statement writes is the declaration's wherever
        // it is walked, by every route that parses a document.
        crate::forge::graph::name_pruned_tables(&mut model);

        // docs/adr/0111, D3: what a statement does with a host handle, judged
        // by every route that parses a document, whether its imports resolve
        // or not.
        crate::forge::host_handle::check(&model, diag_label)?;

        // docs/adr/0111, D7: a byte string that holds the slot a pool lent it
        // in is read only where an argument lends it on, by every route that
        // parses a document; with no import resolved there is no such field,
        // and an argument that lends is refused.
        crate::forge::lent::check(&model, diag_label)?;
        crate::forge::link_dial::check(&model, diag_label)?;
        // docs/adr/0111, amendment of 2026-12-14: a send of an event that
        // carries a handle keeps it in the machine and reads it from a place
        // that holds one.
        crate::forge::link_handle::check_sends(&model, diag_label)?;
        // docs/adr/0111, D3: the link each send over a link hands its value to,
        // held to the row it names and the fields it gives, and written on the
        // statement for the judge of its values and for each lane's lowering.
        crate::forge::link_send::resolve(&mut model, diag_label)?;
        // docs/adr/0111, D3, as amended 2026-12-14: the link each close of a
        // link asks an instance of closed, held to its shape and to a handle
        // place or a link the document imports, and written on the statement
        // for each lane's lowering.
        crate::forge::link_close::resolve(&mut model, diag_label)?;

        // SCE Accepted Subset §2.15 — under `datamodel="sce-static"` every
        // expression is judged against the typed scope here, after the
        // imported schemas are resolved (a transition's payload is part of
        // its scope). The scope names each enum by its alias: nothing is
        // lowered here, so no backend's spelling is needed. It holds the enums
        // the document imports and no other, since they are the names its text
        // writes (docs/adr/0054).
        crate::forge::static_datamodel::check(
            &model,
            &crate::forge::type_ctx::StaticEnum::from_imports(&model.imported_enums, |alias, _| {
                crate::forge::type_ctx::StaticEnumSpelling::unlowered(alias)
            }),
            diag_label,
        )?;

        // docs/adr/0111, D1: the open of an instance the host makes on its own
        // is taken by some transition, or every instance it opens is closed as
        // unclaimed. Judged once every statement is, since it reads them all.
        crate::forge::link_dial::refuse_untaken_opens(&model, diag_label)?;

        // SCE script-engine requirement — single source of truth. See
        // [`crate::script_engine_analyzer`]. Must run before the
        // `needs_nonstatic_method` derivation below (which reads the
        // flag) and after every parse step that populates the model
        // elements the analyzer walks (variables, states, invokes,
        // donedata). Parser sub-routines no longer set this flag; each
        // former write site is now a [`NeedsScriptEngineCause`] variant.
        // One traversal, both results. The flag is the boolean projection
        // of the cause list, so deriving them from a single `analyze` call
        // makes `needs_script_engine == !script_engine_causes.is_empty()`
        // true by construction — a later pass cannot mutate the model into
        // a state where the flag and its own explanation disagree.
        model.script_engine_causes = crate::script_engine_analyzer::analyze(&model);
        model.needs_script_engine = !model.script_engine_causes.is_empty();
        // docs/adr/0091 §3: a test component needs no script engine, by any
        // cause, so its manifest shows `needs_script_engine = false`.
        crate::test_component::rules::refuse_script_engine(&model, diag_label)?;
        // docs/adr/0242, D6: a test component whose macrostep is not proven
        // to end, judged once every statement and guard is read.
        crate::test_component::rules::refuse_unbounded_macrostep(&root, &model, diag_label)?;

        // Beside the script-engine walk and for the same reason: both
        // answer "what does the host have to supply?", and both are
        // settled by the parse rather than re-derived downstream. The
        // per-`<send>` flag this reads was decided at
        // `parse_send_action`, where the attribute arrives; the invoke
        // half reads the `Invoke::Unsupported` classification the same
        // parse produced.
        model.host_processor_causes = crate::host_processor_analyzer::analyze(&model);

        // Compute needs_nonstatic_method
        model.needs_nonstatic_method = model.needs_script_engine
            || model.has_scxml_invoke()
            || model.has_parent_communication
            || model.has_parallel_states
            || model.uses_in_predicate
            || !model.context_objects.is_empty();

        // Document rejection → redirect initial to "pass"
        if model.document_rejected {
            if let Some(state_id) = model
                .states
                .iter()
                .find(|(_, s)| s.is_final && s.id.to_lowercase() == "pass")
                .map(|(id, _)| id.clone())
            {
                model.initial = state_id.clone();
                model.initial_targets = vec![state_id.clone()];
                model.initial_leaf = state_id;
            }
        }

        // Assign transition indices
        for state in model.states.values_mut() {
            for (i, trans) in state.transitions.iter_mut().enumerate() {
                trans.transition_index = i;
            }
        }

        // State-level `invokes` is authoritative; `SCXMLModel.invokes` is a
        // template-visible flat view. Build it once, here, after all
        // per-state mutations are finalised.
        model.refresh_invokes_view();

        // NL→IR Mapping Roadmap Item 8 — record where this document's
        // `sce:provenance` anchors are, as regions, while the XML tree
        // is still in hand. Every later stage that raises a diagnostic
        // needs the innermost anchor enclosing the location it is
        // complaining about (SCE_ERROR_CONTRACT.md §2.1.2), and this
        // is the last point at which real element extents exist: the
        // IR records where a node starts and nothing records where it
        // ends.
        //
        // After the model is otherwise complete, so a parse that
        // rejects builds no index — which is correct rather than a
        // gap. The anchors on a document that failed to parse are the
        // ones the parse could not finish reading.
        model.anchor_index = crate::anchor_index::AnchorIndex::build(root, diag_label);

        // ⚠ The schema admits any `sce:` attribute on a W3C element laxly,
        // so one nothing reads — an invented name, or a real one on an
        // element that does not take it — built without a word until
        // 2026-09-28. Last, so every reader above has recorded its reads.
        crate::read_ledger::refuse_unread_attributes(&recording.finish(), &root, diag_label)?;

        // ⚠ The same wrapper takes an unqualified attribute the Recommendation
        // does not define for its element: `<state type="parallel">` built
        // with exit 0 and was read as an ordinary state (2026-10-11). The
        // parsers ask only for what they know, so nothing else would say so.
        crate::scxml_attributes::refuse_unknown_scxml_attributes(&root, diag_label)?;

        Ok(model)
    }

    fn parse_datamodel(
        &mut self,
        root: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        let mut read = Vec::new();
        for datamodel in scxml_children(root, "datamodel") {
            for data in scxml_children(&datamodel, "data") {
                if let Some(variable) = Self::read_data(&data, model, source_name)? {
                    read.push((data, variable));
                }
            }
        }
        // docs/adr/0206, D2: a bound names an open value of this datamodel,
        // which may be declared after the variable whose type names it.
        let opens = open_values(read.iter().map(|(_, variable)| variable));
        for (data, mut variable) in read {
            bind_open_bounds(&data, &mut variable, &opens, source_name)?;
            model.variables.push(variable);
        }
        Ok(())
    }

    /// §scxml-5.3: one `<data>` element, read the same way in the document's
    /// `<datamodel>` and in a state's.
    ///
    /// A `<data sce:kind="...">` is a kind declared in place, parsed by the
    /// same path a standalone document takes; it goes to
    /// [`SCXMLModel::inline_kinds`] and gives no variable, so this answers
    /// `None`. Any other `<data>` is a variable, whose in-line value
    /// [`inline_data_value`] reads unless `src` names one.
    ///
    /// ⚠ A kind this site cannot admit is REFUSED, not demoted. Until
    /// 2026-09-22 an unknown value and a stateful kind both fell through to
    /// "ordinary variable", so a document that opted into `sce:kind` got a
    /// datamodel variable carrying the same id — and every guard naming it
    /// read the variable, which is the silent half of the failure `sce:kind`
    /// exists to make loud.
    ///
    /// ⚠ The two scopes had two readings until 2026-09-24. A state's `<data>`
    /// took its text alone, so an in-line XML value was initialised as null,
    /// and it never looked at `sce:kind`: a kind declared in a state's
    /// datamodel generated nothing and said nothing (measured 2026-09-24).
    fn read_data(
        data: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<Option<Variable>, crate::forge::error::Located<crate::forge::error::ForgeError>>
    {
        use crate::forge::model::SCE_NAMESPACE;

        if let Some(kind_attr) = crate::sce_attr::read(data, "kind") {
            let inline = Self::parse_inline_kind(
                data,
                kind_attr,
                source_name,
                &model.name,
                model.forge_imports.clone(),
            )?;
            model.inline_kinds.push(inline);
            return Ok(None);
        }

        let src = data.attribute("src").unwrap_or("").to_string();
        let content = if src.is_empty() {
            inline_data_value(data)
        } else {
            String::new()
        };
        let id = data.attribute("id").unwrap_or("").to_string();
        // docs/adr/0151, D9: a variable that holds the value of a view, of the
        // record the build derives for the view's value where the imports
        // resolve ([`crate::forge::view::held`]), over the tables its
        // `<sce:bind>` children name. `enforce_static_datamodel` has already
        // refused a type, an initial value and every other source beside it.
        // Under any other data model the attribute is read by nothing and
        // refused as unread.
        if model.datamodel == Datamodel::SceStatic {
            if let Some(view) = crate::sce_attr::read(data, "view") {
                return Self::read_held_view(data, model, source_name, id, view.trim()).map(Some);
            }
        }
        // `sce:type` is the variable's field type only under
        // `datamodel="sce-static"`, where `enforce_static_datamodel` has
        // already required it. Elsewhere it is the typed I/O declaration the
        // authoring tool reads beside `sce:direction`, and the model does not
        // carry it. The grammar is a field's (`sceTypeOrEnumRef`): a
        // datamodel variable is typed the way an event-schema field is.
        //
        // A `record:<alias>` variable (E9's record, SCE_FORGE.md §4.12) is
        // read by the value-type reader that judges the alias against this
        // document's event-schema imports, and is built whole from its
        // `<sce:set>` children. A `list<T>` variable (E8's list) is read by the
        // same reader, which holds its element to the types a list admits, and so
        // is an `optional<T>` variable (docs/adr/0055), which holds what may
        // stand inside it to the scalars and the enums and records the document
        // imports.
        //
        // The type is read through the one type grammar (docs/adr/0086): its
        // outermost bound is its bracket, or `sce:capacity` beside it, the
        // attribute that stated it before the type held bounds.
        let element = format!("<data id=\"{id}\">");
        //
        // A list's, a text's or a byte string's bound is in the type;
        // `enforce_static_datamodel` has already required it on each and refused
        // `sce:capacity` anywhere else. A named bound (`[name=N]`, or `sce:limit`
        // beside `sce:capacity`) is the number the build gave the name
        // (`crate::limits`), here and in every document that names the same bound,
        // so a list the machine holds and the algorithm that returns it grow
        // together.
        // docs/adr/0111, D3: `handle:<kind>` is the index of a handle of a
        // kind the document declares, held in the record the document imports
        // `sce:std/collection/slot_index.scxml` by, and starting as the index
        // no entry is taken at. `enforce_static_datamodel` has already refused
        // a value of the document's beside it.
        let host_handle = crate::sce_attr::read(data, "type")
            .filter(|_| model.datamodel == Datamodel::SceStatic)
            .map(str::trim)
            .and_then(|text| {
                text.strip_prefix(crate::model::HOST_HANDLE_TYPE_PREFIX)
                    .map(|kind| (text, kind))
            });
        // docs/adr/0111, D1: `link:<alias>` is the handle of an instance of the
        // link the document imports as `alias`, held in the record a host
        // handle's index is held in and starting as the same index, which names
        // no instance.
        let link = crate::sce_attr::read(data, "type")
            .filter(|_| model.datamodel == Datamodel::SceStatic)
            .map(str::trim)
            .and_then(|text| {
                text.strip_prefix(crate::model::LINK_TYPE_PREFIX)
                    .map(|alias| (text, alias))
            });
        let link_record = match link {
            Some((written, alias)) => {
                let refused = |rule: String| {
                    crate::forge::parser::located(
                        data,
                        source_name,
                        crate::scxml_semantic::ScxmlSemanticError::StaticDatamodelRule {
                            construct: element.clone(),
                            datamodel: model.datamodel.as_str().to_string(),
                            rule,
                            state: String::new(),
                            observed: Some(written.to_string()),
                        },
                    )
                };
                let imported: Vec<&str> = model
                    .forge_imports
                    .iter()
                    .filter(|import| import.kind == crate::forge::model::ForgeKind::Link)
                    .map(|import| import.alias.as_str())
                    .collect();
                if !imported.contains(&alias) {
                    return Err(refused(format!(
                        "the type link:<alias> names a link this document imports, and '{alias}' \
                         names none; {} (docs/adr/0111, D1)",
                        if imported.is_empty() {
                            "it imports none".to_string()
                        } else {
                            format!("it imports {}", imported.join(", "))
                        }
                    )));
                }
                let record = model
                    .host_handle_record(crate::model::SLOT_INDEX_SRC)
                    .ok_or_else(|| {
                        refused(format!(
                            "the document imports no record {} for the handle to be held in",
                            crate::model::SLOT_INDEX_SRC
                        ))
                    })?;
                Some(crate::forge::model::AlgorithmValueType::Record {
                    alias: record.to_string(),
                })
            }
            None => None,
        };
        let value_type = match host_handle {
            Some((written, kind)) => {
                let refused = |detail: String| {
                    crate::forge::parser::located(
                        data,
                        source_name,
                        crate::forge::error::ValidationError::HostHandleType {
                            construct: element.clone(),
                            written: written.to_string(),
                            detail,
                        },
                    )
                };
                if !model
                    .host_handles
                    .iter()
                    .any(|declared| declared.kind == kind)
                {
                    let declared: Vec<&str> =
                        model.host_handles.iter().map(|h| h.kind.as_str()).collect();
                    return Err(refused(format!(
                        "the type names a kind of handle this document does not declare; {}",
                        if declared.is_empty() {
                            "it declares none".to_string()
                        } else {
                            format!("it declares {}", declared.join(", "))
                        }
                    )));
                }
                let alias = model
                    .host_handle_record(crate::model::SLOT_INDEX_SRC)
                    .ok_or_else(|| {
                        refused(format!(
                            "the document imports no record {} for the index to be held in",
                            crate::model::SLOT_INDEX_SRC
                        ))
                    })?;
                Some(crate::forge::model::AlgorithmValueType::Record {
                    alias: alias.to_string(),
                })
            }
            None if link_record.is_some() => link_record,
            None => crate::sce_attr::read(data, "type")
                .filter(|_| model.datamodel == Datamodel::SceStatic)
                .map(|text| {
                    crate::forge::parser::read_static_variable_type(
                        data,
                        source_name,
                        &element,
                        text,
                    )
                })
                .transpose()?,
        };
        // docs/adr/0153, D7: the bound of the blobs its references name.
        let blob = value_type
            .as_ref()
            .map(|ty| crate::forge::parser::read_blob_bound(data, source_name, &element, ty))
            .transpose()?
            .flatten();
        // A `union:<alias>` variable is built the same way: one `<sce:set>` for
        // the tag and one for each field of its case (docs/adr/0092, section
        // 6.1 item 5), judged where the union's document is read.
        // docs/adr/0109, D12: `enforce_static_datamodel` has already refused a
        // source other than the deployment, and an initial value beside it;
        // under any other data model the attribute is read by nothing and
        // refused as unread.
        let from_deployment = model.datamodel == Datamodel::SceStatic
            && crate::sce_attr::read(data, "from")
                .is_some_and(|text| text.trim() == crate::model::DEPLOYMENT_SOURCE);
        let settled = if from_deployment {
            settled_name(data, value_type.as_ref(), model.datamodel, source_name)?
        } else {
            None
        };
        // docs/adr/0114, D1: held to the journal's facts, judged with the
        // transitions that write it.
        let from_journal = model.datamodel == Datamodel::SceStatic
            && crate::sce_attr::read(data, "from")
                .is_some_and(|text| text.trim() == crate::model::JOURNAL_SOURCE);
        // docs/adr/0206, D1: given once by whoever opens the machine, which
        // `enforce_static_datamodel` has held to its rules; its range is the
        // build maximum and the least of every bound that names it.
        let from_open = model.datamodel == Datamodel::SceStatic
            && crate::sce_attr::read(data, "from")
                .is_some_and(|text| text.trim() == crate::model::OPEN_SOURCE);
        // A value the deployment supplies is not built here: the deployment
        // gives it whole.
        let built_whole = !from_deployment
            && value_type.as_ref().is_some_and(|ty| {
                ty.record_alias().is_some()
                    || matches!(
                        ty,
                        crate::forge::model::AlgorithmValueType::Union { .. }
                            | crate::forge::model::AlgorithmValueType::Inductive { .. }
                    )
            });
        let record_fields = if host_handle.is_some() || link.is_some() {
            crate::model::HOST_HANDLE_NO_ENTRY
                .iter()
                .map(|(name, expr)| crate::forge::model::RecordFieldInit {
                    name: (*name).to_string(),
                    name_spelling: None,
                    expr: (*expr).to_string(),
                    expr_spelling: None,
                })
                .collect()
        } else if built_whole {
            crate::forge::parser::read_record_fields(data, source_name, element)?
        } else {
            Vec::new()
        };
        // The bound is carried where the type is: under any data model but sce-static
        // the `sce:capacity` an authoring tool writes is carried by nothing, and so is
        // the `sce:limit` that names it. A document lowered for the Interpreter keeps
        // both as its author wrote them, with the number the build resolved already in
        // every expression that holds a value to it.
        if model.datamodel != Datamodel::SceStatic {
            crate::sce_attr::acknowledge(
                data,
                "capacity",
                "it is the bound of a sce-static variable's type, which only sce-static \
                 carries; under any other data model it is the authoring tool's declaration",
            );
            crate::sce_attr::acknowledge(
                data,
                "limit",
                "it names the bound sce:capacity declares, which only sce-static carries; \
                 under any other data model both are the authoring tool's declaration",
            );
        }
        // Whether the host sees the variable, or provides it: `in` is an input
        // (docs/adr/0172, D1), which `enforce_static_datamodel` has already
        // held to its rules, and reaches the model as `Direction::In`.
        let direction = (model.datamodel == Datamodel::SceStatic).then(|| {
            crate::sce_attr::read(data, "direction")
                .and_then(|text| crate::forge::model::Direction::from_attr(text.trim()))
                .unwrap_or(crate::forge::model::Direction::Internal)
        });
        if direction.is_none() {
            crate::sce_attr::acknowledge(
                data,
                "direction",
                "under any data model but sce-static it is the authoring tool's \
                 input/output declaration, which the model does not carry",
            );
        }
        // docs/adr/0172, D1a: the range an input declares. On any other `<data>`
        // the two attributes are read by nothing, and refused as unread.
        let input_range = if direction == Some(crate::forge::model::Direction::In) {
            input_range(data, &id, value_type.as_ref(), source_name)?
        } else {
            None
        };
        // docs/adr/0206, D1: the range an open value declares, read the same way.
        let open_range = if from_open {
            Some(open_value_range(
                data,
                value_type.as_ref(),
                model.datamodel,
                source_name,
            )?)
        } else {
            None
        };
        // §2.10 annotations, read by the reader every other annotatable
        // node uses. A variable's initial value is where a guessed
        // threshold lives, and a marker written there used to be dropped.
        let Traceability {
            req,
            provenance,
            unresolved,
        } = read_traceability(data, || format!("<data id=\"{id}\">"), source_name)?;
        // `needs_script_engine` is derived post-parse by
        // [`crate::script_engine_analyzer`] —
        // [`NeedsScriptEngineCause::DatamodelVariableInit`].
        Ok(Some(Variable {
            id,
            presence: presence_of(model, data),
            requires: requires_of(model, data),
            expr: data.attribute("expr").unwrap_or("").to_string(),
            expr_spelling: AttributeSpelling::of(data, None, "expr"),
            src,
            content,
            var_type: String::new(),
            source_location: source_location_of(data, source_name),
            value_type,
            value_type_spelling: AttributeSpelling::of(data, Some(SCE_NAMESPACE), "type"),
            record_fields,
            direction,
            input_range,
            from_deployment,
            settled,
            from_journal,
            from_open,
            open_range,
            host_handle: host_handle.map(|(_, kind)| kind.to_string()),
            link: link.map(|(_, alias)| alias.to_string()),
            blob,
            // The analyzer names readers, once it knows which variables
            // have one (`reader_names::assign`).
            reader: None,
            req,
            provenance,
            unresolved,
        }))
    }

    /// docs/adr/0151, D9: a `<data id sce:view="Alias">` of a `sce-static`
    /// statechart, read as the variable it is and the view it holds. The
    /// variable is of the record the build derives for the value of the view
    /// [`crate::forge::view::held::value_alias`] names, which starts with no
    /// row and a total of 0, as the empty tables a machine starts with give;
    /// the view, with its bindings, is kept on `model.views`.
    fn read_held_view(
        data: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
        id: String,
        view: &str,
    ) -> Result<Variable, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::model::SCE_NAMESPACE;
        let element = format!("<data id=\"{id}\" sce:view=\"{view}\">");
        let bindings = crate::forge::parser::read_view_bindings(data, source_name, element)?;
        let direction = crate::sce_attr::read(data, "direction")
            .and_then(|text| crate::forge::model::Direction::from_attr(text.trim()))
            .unwrap_or(crate::forge::model::Direction::Internal);
        let Traceability {
            req,
            provenance,
            unresolved,
        } = read_traceability(data, || format!("<data id=\"{id}\">"), source_name)?;
        let source_location = source_location_of(data, source_name);
        model.views.push(crate::model::HeldView {
            id: id.clone(),
            view: view.to_string(),
            bindings,
            source_location: source_location.clone(),
            resolved: None,
        });
        Ok(Variable {
            presence: presence_of(model, data),
            requires: requires_of(model, data),
            source_location,
            value_type: Some(crate::forge::model::AlgorithmValueType::Record {
                alias: crate::forge::view::held::value_alias(view),
            }),
            value_type_spelling: AttributeSpelling::of(data, Some(SCE_NAMESPACE), "view"),
            record_fields: vec![crate::forge::model::RecordFieldInit {
                name: crate::forge::view::held::TOTAL.to_string(),
                name_spelling: None,
                expr: "0".to_string(),
                expr_spelling: None,
            }],
            direction: Some(direction),
            req,
            provenance,
            unresolved,
            id,
            ..Variable::default()
        })
    }

    /// SCE Forge: read a `<data sce:kind="...">` as a kind declared in
    /// place — a standalone kind whose `<data>` element takes the role a
    /// `<scxml>` root takes in a document of its own.
    ///
    /// The whole reader is [`crate::forge::parser::parse_inline_forge`],
    /// which is the document path. What stood here was a second reader:
    /// 200 lines that understood four of the eighteen kinds, and
    /// understood three of those four differently from the document form
    /// — `sce:input` instead of `sce:direction="in"` on a transform, no
    /// `<sce:import>` resolution, no cycle declarations, and a codec
    /// whose fields were read by a different walk than
    /// `parse_codec_field_from_node`'s callers use.
    ///
    /// The refusals are this function's own, because they are about the
    /// SITE rather than the kind: which kinds a statechart may declare
    /// inline is a statement about the SCXML surface.
    fn parse_inline_kind(
        data: &roxmltree::Node,
        kind_attr: &str,
        source_name: &str,
        machine_name: &str,
        imports: Vec<crate::forge::model::ForgeImport>,
    ) -> Result<
        crate::forge::model::InlineKind,
        crate::forge::error::Located<crate::forge::error::ForgeError>,
    > {
        use crate::forge::error::ValidationError;
        use crate::forge::model::{ForgeKind, InlineKind};

        let locate = |err: ValidationError| crate::forge::parser::located(data, source_name, err);

        let kind = ForgeKind::from_attr(kind_attr).ok_or_else(|| {
            locate(ValidationError::KindNotInlineEligible {
                value: kind_attr.to_string(),
                why: "no kind goes by that name".to_string(),
            })
        })?;
        if !kind.is_inline_eligible() {
            return Err(locate(ValidationError::KindNotInlineEligible {
                value: kind_attr.to_string(),
                why: format!(
                    "'{kind}' requires its own document; only transform, lookup, condition \
                     and codec may be declared in a statechart's datamodel"
                ),
            }));
        }

        let id = data
            .attribute("id")
            .ok_or_else(|| {
                locate(ValidationError::MissingAttribute {
                    element: format!("inline <data sce:kind=\"{kind}\">"),
                    attr: "id".to_string(),
                })
            })?
            .to_string();

        // The sibling artifact's name, and the name the emitted symbols
        // carry: one machine may declare two kinds, and two machines may
        // each declare one called `frame`.
        let identifier = format!("{machine_name}_{id}");
        let forge = crate::forge::parser::parse_inline_forge(
            data,
            crate::document_source::DocumentLabel {
                identifier: &identifier,
                diagnostic_label: source_name,
            },
            kind,
            imports,
        )?;

        Ok(InlineKind { id, forge })
    }

    /// Returns `Err` when a global `<script>`'s own traceability is
    /// malformed. It became fallible with [`stamped_action`]: reading an
    /// author's `sce:req` is what can fail, and this element now reads
    /// it like every other. Swallowing that here would put the top-level
    /// `<script>` back outside the rules it is finally inside.
    fn parse_global_scripts(
        &mut self,
        root: &roxmltree::Node,
        model: &mut SCXMLModel,
        base_dir: Option<&Path>,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        for child in scxml_children(root, "script") {
            let src = child.attribute("src").unwrap_or("").to_string();
            let mut content = character_data(&child);

            // §scxml-5.8: "A conformant SCXML document MUST specify
            // either the 'src' attribute or child content, but not
            // both." Both halves of that sentence reject the document:
            // neither is the empty `<script/>`, both is a `src` with a
            // body beside it. Only the first was implemented, so a
            // document naming a script twice over parsed cleanly and
            // the `src` silently won.
            if src.is_empty() && content.trim().is_empty() {
                model.document_rejected = true;
                continue;
            }
            if !src.is_empty() && !content.trim().is_empty() {
                model.document_rejected = true;
                continue;
            }

            if !src.is_empty() {
                if let Some(dir) = base_dir {
                    let normalized = src
                        .strip_prefix("file://")
                        .or_else(|| src.strip_prefix("file:"))
                        .unwrap_or(&src);
                    let script_path = dir.join(normalized);
                    // A script outside the folder a caller confined the generator to is one
                    // that cannot be read (`crate::confine`): the document is rejected, as it is
                    // for a script that is not there.
                    match crate::confine::read_to_string(&script_path) {
                        Ok(c) => content = c,
                        Err(_) => {
                            model.document_rejected = true;
                            continue;
                        }
                    }
                } else {
                    // No filesystem access (WASM) — skip external scripts.
                    // Record the document fact so the analyzer can surface
                    // [`NeedsScriptEngineCause::UnresolvedExternalScript`]
                    // even though `global_scripts` stays empty.
                    model.has_unresolved_external_script = true;
                    continue;
                }
            }

            // §synth-5-O: this `Action` is emission-eligible, so
            // `forge::provenance` requires the coordinate — and an
            // author's `sce:req` / `sce:provenance` / `sce:unresolved`
            // on it are as real here as on any other action. The
            // top-level `<script>` does not travel through
            // `parse_executable_content_single`, so it takes its stamps
            // from `stamped_action`, the site that defines them, rather
            // than copying the one it happened to need.
            let mut script = stamped_action("script", &child, model, source_name)?;
            script.content = content.trim().to_string();
            // A `src` body was read from another file, and `content` holds
            // it rather than this element's text.
            if src.is_empty() {
                script.content_spelling = AttributeSpelling::of_character_data(&child);
            }
            model.global_scripts.push(script);
            // [`NeedsScriptEngineCause::GlobalScript`] —
            // derived post-parse from `model.global_scripts`.
        }
        Ok(())
    }

    /// Pin every state element's `document_order` to its position in the
    /// document, keyed by XML node identity.
    ///
    /// Pre-order traversal IS document order for XML, so this walk hands
    /// out the same dense numbering the parse-order counter used to, only
    /// in the right order. It ranks every state element it meets and
    /// recurses through all of them, so the set it numbers is exactly
    /// what [`Self::parse_states`] later looks up: an element without an
    /// `id` is given one by [`Self::assign_anonymous_state_ids`], and is
    /// parsed and descended into like any other.
    /// Replace the ranks and generated ids the passes above gave `doc`'s state
    /// elements with those the document this variant was derived from gave
    /// them, matched by the position each starts at; a parse of a document,
    /// not of a variant, inherits nothing.
    fn inherit_names(&mut self, doc: &roxmltree::Document) {
        let Some(inherited) = self.inherited.take() else {
            return;
        };
        for node in doc
            .root_element()
            .descendants()
            .filter(roxmltree::Node::is_element)
        {
            let pos = doc.place_at(node.range().start);
            let id = node.id().get_usize();
            if let Some(rank) = inherited.order.get(&(pos.row, pos.col)) {
                self.document_order_by_node.insert(id, *rank);
            }
            if let Some(anonymous) = inherited.anonymous.get(&(pos.row, pos.col)) {
                self.anonymous_state_ids.insert(id, anonymous.clone());
            }
        }
    }

    fn assign_document_order(&mut self, elem: &roxmltree::Node) {
        // §scxml-3.2 and §scxml-3.3 both make "the first child state in
        // document order" the default initial state, and the rank is emitted
        // into generated code as the state's document-order index (the
        // conflict-resolution and exit-set order every backend reads). But
        // `parse_states` visits one element name at a time — every <state>,
        // then every <final>, then every <parallel> — so a counter bumped as
        // elements are parsed ranks a mixed sibling set by element name
        // instead of by position, and a <parallel> written before a <state>
        // came out second. Hence a separate pass over document positions.
        for child in scxml_children_any_of(elem, STATE_ELEMENT_TAGS) {
            self.document_order_by_node
                .insert(child.id().get_usize(), self.document_order_counter);
            self.document_order_counter += 1;
            self.assign_document_order(&child);
        }
    }

    /// Give every state element that names no `id` one (§scxml-3.14: "if the
    /// author does not provide a value, the processor will generate a unique
    /// one"), for `<state>`, `<parallel>`, `<final>` and `<history>` alike.
    ///
    /// ⚠ This replaces a silent drop. `parse_states` used to `continue` past an
    /// element without an `id`, and with it past everything inside: a
    /// `<parallel>` written without one lost every region, the machine kept
    /// the states around it, and `check` found nothing wrong because it read
    /// the same model. Measured 2026-10-16 on a 140-transition document whose
    /// two `<parallel>` elements had no id: three states and no events were
    /// left, and `verify` reported the events "undeclared".
    ///
    /// The id is `sce_anon_<element>_<document order rank>`, deterministic
    /// for one document, and made distinct from every id the document
    /// writes itself (an underscore is appended until it is). It is a name for
    /// the generated code and the sourcemap; nothing in the document can
    /// target it, which is also all the specification asks of it.
    fn assign_anonymous_state_ids(&mut self, root: &roxmltree::Node) {
        fn written(elem: &roxmltree::Node, taken: &mut BTreeSet<String>) {
            for child in scxml_children_any_of(elem, STATE_ELEMENT_TAGS) {
                if let Some(id) = child.attribute("id") {
                    taken.insert(id.to_string());
                }
                written(&child, taken);
            }
            for history in scxml_children(elem, "history") {
                if let Some(id) = history.attribute("id") {
                    taken.insert(id.to_string());
                }
            }
        }
        let mut taken = BTreeSet::new();
        written(root, &mut taken);
        self.give_ids_to_anonymous(root, &mut taken);
    }

    fn give_ids_to_anonymous(&mut self, elem: &roxmltree::Node, taken: &mut BTreeSet<String>) {
        for child in scxml_children_any_of(elem, STATE_ELEMENT_TAGS) {
            if child.attribute("id").is_none() {
                let mut id = format!(
                    "sce_anon_{}_{}",
                    child.tag_name().name(),
                    self.document_order_of(&child)
                );
                while !taken.insert(id.clone()) {
                    id.push('_');
                }
                self.anonymous_state_ids.insert(child.id().get_usize(), id);
            }
            self.give_ids_to_anonymous(&child, taken);
        }
        // A `<history>` is not ranked in document order (it is no state to enter), so its id
        // is made from where it stands in the text, which is as stable for one document.
        for history in scxml_children(elem, "history") {
            if history.attribute("id").is_none() {
                let mut id = format!("sce_anon_history_{}", history.range().start);
                while !taken.insert(id.clone()) {
                    id.push('_');
                }
                self.anonymous_state_ids
                    .insert(history.id().get_usize(), id);
            }
        }
    }

    /// The id of a state element: the one it names, or the one
    /// [`Self::assign_anonymous_state_ids`] gave it.
    fn state_id_of(&self, elem: &roxmltree::Node) -> String {
        match elem.attribute("id") {
            Some(id) => id.to_string(),
            None => self.anonymous_state_ids[&elem.id().get_usize()].clone(),
        }
    }

    /// Document-order rank of a state element, assigned by
    /// [`Self::assign_document_order`]. Indexing is deliberate: that pass
    /// ranks a superset of the elements reaching this lookup, so a miss is
    /// a broken invariant rather than a document the parser should guess a
    /// rank for — and rank 0 would claim "first in document order".
    fn document_order_of(&self, elem: &roxmltree::Node) -> u32 {
        self.document_order_by_node[&elem.id().get_usize()]
    }

    /// Threaded `source_name` lets leaf validation errors
    /// (`parse_invoke` mesh-rpc reserved-param rules) construct
    /// `Located<ForgeError>` records with the same file label the
    /// top-level parse used, without reaching back to `model.name` at
    /// every call site.
    fn parse_states(
        &mut self,
        parent_elem: &roxmltree::Node,
        parent_id: Option<&str>,
        model: &mut SCXMLModel,
        base_dir: Option<&Path>,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        // Parse <state> elements
        for child in scxml_children(parent_elem, "state") {
            let state_id = self.state_id_of(&child);

            let mut state = State {
                id: state_id.clone(),
                presence: presence_of(model, &child),
                requires: requires_of(model, &child),
                initial: child.attribute("initial").unwrap_or("").to_string(),
                parent: parent_id.map(|s| s.to_string()),
                document_order: self.document_order_of(&child),
                source_location: source_location_of(&child, source_name),
                ..Default::default()
            };
            let state_label = || format!("<state id=\"{state_id}\">");
            Traceability {
                req: state.req,
                provenance: state.provenance,
                unresolved: state.unresolved,
            } = read_traceability(&child, state_label, source_name)?;
            state.unhandled = parse_sce_unhandled(&child, state_label, source_name)
                .map_err(|e| e.with_spec_provenance(state.provenance.clone()))?;
            state.takes = read_state_takes(&child, state_label, source_name)?;

            // Parse transitions
            for trans_elem in scxml_children(&child, "transition") {
                let transition = self.parse_transition(&trans_elem, model, source_name)?;
                // Collect event names: literal descriptors only. A pattern
                // (`*`, `foo.*`, `foo.`) matches events and declares none —
                // §scxml-3.12.1, via `crate::event_descriptor::literal_event`.
                for e in transition.event.split_whitespace() {
                    if let Some(literal) = crate::event_descriptor::literal_event(e) {
                        model.events.insert(literal.to_string());
                    }
                }
                state.transitions.push(transition);
            }

            // Parse onentry blocks
            for entry_elem in scxml_children(&child, "onentry") {
                let block = self.parse_annotated_block(&entry_elem, model, source_name, || {
                    format!("<onentry> in <state id=\"{state_id}\">")
                })?;
                if !block.is_empty() {
                    state.on_entry_blocks.push(block);
                }
            }

            // Parse onexit blocks
            for exit_elem in scxml_children(&child, "onexit") {
                let block = self.parse_annotated_block(&exit_elem, model, source_name, || {
                    format!("<onexit> in <state id=\"{state_id}\">")
                })?;
                if !block.is_empty() {
                    state.on_exit_blocks.push(block);
                }
            }

            // Parse <initial> transition
            if let Some(initial_elem) = scxml_child(&child, "initial") {
                if let Some(initial_trans) = scxml_child(&initial_elem, "transition") {
                    state.initial_transition_actions =
                        self.parse_executable_content(&initial_trans, model, source_name)?;
                    if state.initial.is_empty() {
                        if let Some(target) = initial_trans.attribute("target") {
                            state.initial = target.to_string();
                        }
                    }
                }
            }

            // Parse state-level datamodel, read as the document's is.
            for dm_elem in scxml_children(&child, "datamodel") {
                for data in scxml_children(&dm_elem, "data") {
                    if let Some(mut variable) = Self::read_data(&data, model, source_name)? {
                        // docs/adr/0206, D2: the document's own datamodel,
                        // read before any state's, declares every open value.
                        let opens = open_values(&model.variables);
                        bind_open_bounds(&data, &mut variable, &opens, source_name)?;
                        state.datamodel.push(variable);
                    }
                }
            }

            // Parse invokes — parse_invoke returns the typed Invoke variant
            // directly. Unsupported classifications yield `Ok(None)` and
            // are skipped silently; reserved-param violations on
            // `<invoke type="sce:mesh-rpc">` short-circuit via `?`.
            for invoke_elem in scxml_children(&child, "invoke") {
                if let Some(mut invoke) =
                    self.parse_invoke(&invoke_elem, model, &state_id, base_dir, source_name)?
                {
                    // ADR 0057 §9: stamped here, the one site every kind of
                    // invoke passes, rather than in each of their builders.
                    invoke.base_mut().presence = presence_of(model, &invoke_elem);
                    invoke.base_mut().requires = requires_of(model, &invoke_elem);
                    state.invokes.push(invoke);
                }
            }

            // SCE Protocol-Synthesis RFC §synth-5-E:
            // `<sce:on-sample>` is valid inside `<state>` and `<parallel>` only.
            // The AST nodes are collected here; a separate placement
            // validator (`validate_on_sample_placement`) walks the rest of
            // the document for stray nodes outside these two parents.
            collect_on_sample_blocks(&child, &mut state.on_sample_blocks);

            model.states.insert(state_id.clone(), state);

            // Recurse into child states
            self.parse_states(&child, Some(&state_id), model, base_dir, source_name)?;

            // Set default initial (first child in document order)
            let state = model.states.get_mut(&state_id).unwrap();
            if state.initial.is_empty() {
                let first_child = model
                    .states
                    .iter()
                    .filter(|(_, s)| s.parent.as_deref() == Some(&state_id))
                    .filter(|(id, _)| !model.history_states.contains_key(id.as_str()))
                    .min_by_key(|(_, s)| s.document_order);
                if let Some((child_id, _)) = first_child {
                    let child_id = child_id.clone();
                    model.states.get_mut(&state_id).unwrap().initial = child_id;
                }
            }

            // §scxml-3.3: the initial transition's target set, as written or
            // as defaulted just above — taken before any later pass rewrites
            // `initial`. Only a compound state has one; a <state> without
            // child states is atomic.
            let compound = model
                .states
                .values()
                .any(|s| s.parent.as_deref() == Some(state_id.as_str()));
            if compound {
                let state = model.states.get_mut(&state_id).unwrap();
                state.initial_targets = state
                    .initial
                    .split_whitespace()
                    .map(str::to_string)
                    .collect();
            }
        }

        // Parse <final> elements
        for child in scxml_children(parent_elem, "final") {
            let final_id = self.state_id_of(&child);

            let mut state = State {
                id: final_id.clone(),
                presence: presence_of(model, &child),
                requires: requires_of(model, &child),
                is_final: true,
                parent: parent_id.map(|s| s.to_string()),
                document_order: self.document_order_of(&child),
                source_location: source_location_of(&child, source_name),
                ..Default::default()
            };
            let final_label = || format!("<final id=\"{final_id}\">");
            Traceability {
                req: state.req,
                provenance: state.provenance,
                unresolved: state.unresolved,
            } = read_traceability(&child, final_label, source_name)?;
            // A `<final>` is excluded from the exhaustiveness comparison
            // (it has no transition surface), so it can never be a
            // non-handler and any declaration here is stale. Reading the
            // attribute is what makes that verdict happen: an element
            // that skipped this call would swallow both the declaration
            // and the withdrawn `sce:exhaustive` in silence.
            state.unhandled = parse_sce_unhandled(&child, final_label, source_name)
                .map_err(|e| e.with_spec_provenance(state.provenance.clone()))?;
            state.takes = read_state_takes(&child, final_label, source_name)?;

            for entry_elem in scxml_children(&child, "onentry") {
                let block = self.parse_annotated_block(&entry_elem, model, source_name, || {
                    format!("<onentry> in <final id=\"{final_id}\">")
                })?;
                if !block.is_empty() {
                    state.on_entry_blocks.push(block);
                }
            }
            for exit_elem in scxml_children(&child, "onexit") {
                let block = self.parse_annotated_block(&exit_elem, model, source_name, || {
                    format!("<onexit> in <final id=\"{final_id}\">")
                })?;
                if !block.is_empty() {
                    state.on_exit_blocks.push(block);
                }
            }

            // Parse donedata
            if let Some(dd_elem) = scxml_child(&child, "donedata") {
                state.donedata = Some(self.parse_donedata(&dd_elem, source_name)?);
            }

            model.states.insert(final_id, state);
        }

        // Parse <parallel> elements
        for child in scxml_children(parent_elem, "parallel") {
            let parallel_id = self.state_id_of(&child);

            let mut state = State {
                id: parallel_id.clone(),
                presence: presence_of(model, &child),
                requires: requires_of(model, &child),
                is_parallel: true,
                parent: parent_id.map(|s| s.to_string()),
                document_order: self.document_order_of(&child),
                source_location: source_location_of(&child, source_name),
                ..Default::default()
            };
            let parallel_label = || format!("<parallel id=\"{parallel_id}\">");
            Traceability {
                req: state.req,
                provenance: state.provenance,
                unresolved: state.unresolved,
            } = read_traceability(&child, parallel_label, source_name)?;
            // A `<parallel>` carrying transitions is a sibling in the
            // exhaustiveness comparison exactly like a `<state>`, so it
            // can be a non-handler and needs the same way to say the gap
            // is deliberate.
            state.unhandled = parse_sce_unhandled(&child, parallel_label, source_name)
                .map_err(|e| e.with_spec_provenance(state.provenance.clone()))?;
            state.takes = read_state_takes(&child, parallel_label, source_name)?;

            for trans_elem in scxml_children(&child, "transition") {
                let transition = self.parse_transition(&trans_elem, model, source_name)?;
                // Literal descriptors only, as for `<state>` above.
                for e in transition.event.split_whitespace() {
                    if let Some(literal) = crate::event_descriptor::literal_event(e) {
                        model.events.insert(literal.to_string());
                    }
                }
                state.transitions.push(transition);
            }

            for entry_elem in scxml_children(&child, "onentry") {
                let block = self.parse_annotated_block(&entry_elem, model, source_name, || {
                    format!("<onentry> in <parallel id=\"{parallel_id}\">")
                })?;
                if !block.is_empty() {
                    state.on_entry_blocks.push(block);
                }
            }
            for exit_elem in scxml_children(&child, "onexit") {
                let block = self.parse_annotated_block(&exit_elem, model, source_name, || {
                    format!("<onexit> in <parallel id=\"{parallel_id}\">")
                })?;
                if !block.is_empty() {
                    state.on_exit_blocks.push(block);
                }
            }

            // SCE Protocol-Synthesis RFC §synth-5-E:
            // `<sce:on-sample>` valid inside `<parallel>` symmetric to
            // `<state>` above. The single helper keeps the two arms in
            // lockstep so a future placement-rule extension touches one
            // call site, not two.
            collect_on_sample_blocks(&child, &mut state.on_sample_blocks);

            model.states.insert(parallel_id.clone(), state);
            model.has_parallel_states = true;
            self.parse_states(&child, Some(&parallel_id), model, base_dir, source_name)?;
        }

        // Parse <history> elements
        for child in scxml_children(parent_elem, "history") {
            let history_id = self.state_id_of(&child);
            let history_type = child.attribute("type").unwrap_or("shallow").to_string();

            let mut default_target = String::new();
            let mut default_actions = Vec::new();
            for trans_elem in scxml_children(&child, "transition") {
                if let Some(target) = trans_elem.attribute("target") {
                    default_target = target.to_string();
                    default_actions =
                        self.parse_executable_content(&trans_elem, model, source_name)?;
                    break;
                }
            }

            // §scxml-3.10.2: the default `<transition>` child is
            // required. Rejecting here rather than dropping the element
            // is what keeps the model faithful to the document — a
            // silently discarded `<history>` left every transition
            // naming it to fall through to `State::<HistoryId>`, a
            // variant the generated enum never declares because a
            // history pseudostate is not a state. The document then
            // passed `check`, passed `generate`, and failed in the
            // consumer's compiler.
            if default_target.is_empty() {
                let parent = parent_id.unwrap_or("").to_string();
                let mut siblings: Vec<&crate::model::State> = model
                    .states
                    .values()
                    .filter(|s| s.parent.as_deref() == parent_id)
                    .collect();
                siblings.sort_by_key(|s| s.document_order);
                // At the `<history>` itself: the record names it in
                // `actual`, and a record with no row sends a consumer to
                // search the whole file for an id as short as `h`
                // (measured 2026-09-21: seven hits in a twelve-line
                // fixture).
                return Err(crate::forge::parser::located(
                    &child,
                    source_name,
                    crate::forge::error::ForgeError::from(
                        crate::scxml_semantic::ScxmlSemanticError::HistoryDefaultTransitionMissing {
                            history_id,
                            parent_id: parent,
                            available: siblings.into_iter().map(|s| s.id.clone()).collect(),
                        },
                    ),
                ));
            }
            model
                .history_default_targets
                .insert(history_id.clone(), default_target.clone());
            let presence = presence_of(model, &child);
            model.history_states.insert(
                history_id,
                HistoryInfo {
                    parent: parent_id.unwrap_or("").to_string(),
                    presence,
                    history_type,
                    leaf_target: String::new(), // resolved later
                    default_targets: default_target
                        .split_whitespace()
                        .map(str::to_string)
                        .collect(),
                    default_target,
                    default_actions,
                    source_location: source_location_of(&child, source_name),
                },
            );
            model.has_history_states = true;
        }
        Ok(())
    }

    fn parse_transition(
        &mut self,
        elem: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<Transition, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        let cond = elem
            .attribute("cond")
            .or_else(|| elem.attribute("expr"))
            .unwrap_or("")
            .to_string();
        // The same attribute, in the same order, as the value above.
        let cond_spelling = AttributeSpelling::of(elem, None, "cond")
            .or_else(|| AttributeSpelling::of(elem, None, "expr"));
        // docs/adr/0116, D3: `sce:principal="required"` is the guard
        // `_x.principal !== null`, joined before the transition's own condition.
        let cond = crate::forge::principal::guard_with_required(elem, model, source_name, cond)?;

        // One decision for every backend, shared with `<if>` / `<elseif>`
        // — see [`resolve_cond`] for why deciding it here alone was the
        // defect.
        let resolved = resolve_cond(&cond, &model.context_object_ids);

        let target = elem.attribute("target").unwrap_or("");
        let mut transition = Transition {
            event: elem.attribute("event").unwrap_or("").to_string(),
            presence: presence_of(model, elem),
            requires: requires_of(model, elem),
            target: target.to_string(),
            // §scxml-3.13: the target set, one id per token, as written.
            targets: target.split_whitespace().map(str::to_string).collect(),
            target_spelling: AttributeSpelling::of(elem, None, "target"),
            cond,
            cond_spelling,
            cond_cpp: resolved.cond_cpp,
            cond_cpp_transformed: resolved.cond_cpp_transformed,
            is_pure_in_predicate: resolved.is_pure_in_predicate,
            is_cpp_condition: resolved.is_cpp_condition,
            cond_kt: resolved.cond_kt,
            is_kt_condition: resolved.is_kt_condition,
            cond_constant: resolved.cond_constant,
            transition_type: elem.attribute("type").unwrap_or("external").to_string(),
            source_location: source_location_of(elem, source_name),
            ..Default::default()
        };
        let transition_label = || {
            let event_attr = elem.attribute("event").unwrap_or("");
            let target_attr = elem.attribute("target").unwrap_or("");
            format!(
                "<transition{}{}>",
                if event_attr.is_empty() {
                    String::new()
                } else {
                    format!(" event=\"{event_attr}\"")
                },
                if target_attr.is_empty() {
                    String::new()
                } else {
                    format!(" target=\"{target_attr}\"")
                },
            )
        };
        // Passed by value: the closure captures only `elem`, a shared
        // reference, so it is `Copy`. Borrowing here would satisfy the same
        // bounds and `clippy::needless_borrows_for_generic_args` is what
        // rejects it.
        Traceability {
            req: transition.req,
            provenance: transition.provenance,
            unresolved: transition.unresolved,
        } = read_traceability(elem, transition_label, source_name)?;

        // docs/SCE_TEST_PROFILE.md §4.2: in a `test-component` a transition
        // is a branch by its `sce:receive` or `sce:timeout`. Read only there,
        // so in any other statechart the attributes stay unread and refused.
        if model.test_component.is_some() {
            transition.test_branch = crate::test_component::TestBranch::read(elem);
        }

        transition.actions = self.parse_executable_content(elem, model, source_name)?;

        // Detect guard conditions requiring In() predicate. The
        // script-engine side of this check is re-evaluated post-parse by
        // [`crate::script_engine_analyzer`] —
        // [`NeedsScriptEngineCause::TransitionGuard`].
        if !transition.cond.is_empty()
            && !transition.is_cpp_condition
            && !transition.is_kt_condition
        {
            let (_needs_se, has_in) = check_expression_needs(&transition.cond);
            if has_in {
                model.uses_in_predicate = true;
            }
        }

        Ok(transition)
    }

    /// Parse one `<onentry>` / `<onexit>` block, including the
    /// block-level annotations that have no model node of their own.
    ///
    /// `<onentry>` and `<onexit>` are not represented in the IR — a
    /// state carries `on_entry_blocks` / `on_exit_blocks` as bare
    /// action vectors — so an annotation written on the block element
    /// has nowhere to live except the actions inside it. Every
    /// annotation family that attaches to a block therefore inherits
    /// downward, and this is the single place that says so: the six
    /// call sites (`<state>` / `<final>` / `<parallel>` × entry /
    /// exit) differ only in the author-facing label they build for a
    /// rejection, and adding a seventh family touches this function
    /// rather than all six.
    fn parse_annotated_block(
        &mut self,
        block_elem: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
        element_label_fn: impl Fn() -> String,
    ) -> Result<Vec<Action>, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        let (req, provenance) =
            collect_sce_traceability(block_elem, &element_label_fn, source_name)?;
        let mut block = self.parse_executable_content(block_elem, model, source_name)?;
        inherit_req(&req, &mut block);
        inherit_provenance(&provenance, &mut block);
        Ok(block)
    }

    fn parse_executable_content(
        &mut self,
        parent: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<Vec<Action>, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        let mut actions = Vec::new();
        for child in parent.children() {
            if let Some(action) =
                self.parse_executable_content_single(&child, model, source_name)?
            {
                actions.push(action);
            }
        }
        Ok(actions)
    }

    fn parse_send_action(
        &mut self,
        elem: &roxmltree::Node,
        action: &mut Action,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        action.event = elem.attribute("event").unwrap_or("").to_string();
        action.eventexpr = elem.attribute("eventexpr").unwrap_or("").to_string();
        action.target = elem.attribute("target").unwrap_or("").to_string();
        action.targetexpr = elem.attribute("targetexpr").unwrap_or("").to_string();
        // docs/adr/0090, section 4: a processor's alias is read as its type
        // URI where the type is resolved, so every backend delivers it and
        // `_event.origintype` carries the URI rather than the spelling.
        action.send_type = crate::host_processor_analyzer::canonical_send_type(
            elem.attribute("type").unwrap_or(""),
        );
        action.typeexpr = elem.attribute("typeexpr").unwrap_or("").to_string();
        action.targets = collect_send_targets(elem, action, source_name)?;
        action.types = collect_send_types(elem, action, source_name)?;
        action.answers = read_send_text(
            elem,
            "answers",
            "the request a reply answers",
            model,
            source_name,
        )?;
        action.answers_spelling =
            AttributeSpelling::of(elem, Some(crate::forge::model::SCE_NAMESPACE), "answers");
        action.observed_origin = read_send_text(
            elem,
            "origin",
            "the thing an observation is of",
            model,
            source_name,
        )?;
        action.observed_origin_spelling =
            AttributeSpelling::of(elem, Some(crate::forge::model::SCE_NAMESPACE), "origin");
        action.observed_version = read_send_text(
            elem,
            "version",
            "the version an observation says of its thing",
            model,
            source_name,
        )?;
        action.observed_version_spelling =
            AttributeSpelling::of(elem, Some(crate::forge::model::SCE_NAMESPACE), "version");
        // docs/adr/0116, D4: a quote of the person the event came for, refused
        // until a deployment lists the machines a machine takes one from.
        crate::forge::principal::refuse_quote(elem, model, source_name)?;
        // Decided where the attribute arrives, so every backend's send
        // template reads one answer instead of re-deriving it from its
        // own copy of the accepted set.
        //
        // Deliberately says nothing about `typeexpr`: each backend
        // already decides for itself how a literal `type` and a
        // `typeexpr` on one element interact, and this flag replaces the
        // duplicated *set* without moving that boundary. Whether a
        // `typeexpr` should override a literal `type` (§scxml-6.2.4
        // calls it the dynamic alternative) is a separate question from
        // which literals are accepted, and answering it here would
        // change emitted code under cover of a refactor.
        action.send_type_unsupported = !action.send_type.is_empty()
            && !crate::host_processor_analyzer::is_supported_send_type(&action.send_type)
            // docs/adr/0114, D1: a fact said into the session's journal is
            // judged where the document's imports are read, and made by the
            // host core that keeps the journal (`crate::forge::journal`).
            && action.send_type != crate::forge::journal::SEND_TYPE;
        // §scxml-6.2.4: a written target the SCXML Event I/O Processor cannot
        // address — `bogus` as much as `!invalid` — is the element's own
        // argument error. Decided once, here, for every backend; a
        // `targetexpr` is judged by each runtime's target table when it is
        // evaluated, and a `typeexpr` leaves the processor unknown until then.
        action.target_unsupported = action.targetexpr.is_empty()
            && action.typeexpr.is_empty()
            && (action.send_type.is_empty()
                || action.send_type == crate::host_processor_analyzer::SCXML_EVENT_PROCESSOR_TYPE)
            && crate::host_processor_analyzer::is_unsupported_scxml_target(&action.target);
        action.delay = elem.attribute("delay").unwrap_or("").to_string();
        action.delayexpr = elem.attribute("delayexpr").unwrap_or("").to_string();
        // §scxml-6.2: a `delay` written but not a CSS2 time is not read as
        // some default wait. The fact is decided here, once, and every
        // backend raises the argument error at the send — where the
        // Interpreter, which has no build step, raises it too.
        if elem.attribute("delay").is_some() {
            match parse_delay_to_us(&action.delay) {
                Some(us) => action.delay_us = us,
                None => action.delay_invalid = true,
            }
        }
        action.id = elem.attribute("id").unwrap_or("").to_string();
        action.idlocation = elem.attribute("idlocation").unwrap_or("").to_string();
        action.namelist = elem.attribute("namelist").unwrap_or("").to_string();
        // docs/SCE_TEST_PROFILE.md §11.5: a `test-component`'s send names
        // the template it sends. Read only there, so in any other statechart
        // the attributes stay unread and refused.
        if model.test_component.is_some() {
            let used = crate::test_component::TemplateUse::read(elem);
            action.test_template = (!used.is_empty()).then_some(used);
        }

        if action.id.is_empty() {
            action.auto_send_id = format!("__send_{}", self.send_counter);
            self.send_counter += 1;
        } else {
            action.auto_send_id = action.id.clone();
        }

        if action.target == "#_parent" {
            model.has_parent_communication = true;
        } else if action.target == "#_child" {
            model.has_child_communication = true;
        }
        // §scxml-6.2.4 + §scxml-C-1: a `targetexpr` whose processor may be
        // the SCXML one can evaluate to `#_parent` as the literal can, so the
        // document may address its parent either way. A written target that
        // names a session by its id may name the parent too: every lane reads
        // it as the same value computed (docs/adr/0214, the amendment of
        // 2026-12-09), and the parent is one of the sessions it reaches.
        let scxml_processor = action.send_type.is_empty()
            || action.send_type == crate::host_processor_analyzer::SCXML_EVENT_PROCESSOR_TYPE;
        if action.target == "#_parent"
            || (!action.targetexpr.is_empty() && (!action.typeexpr.is_empty() || scxml_processor))
            || (action.targetexpr.is_empty()
                && action.typeexpr.is_empty()
                && scxml_processor
                && static_target_may_name_another_session(&action.target))
        {
            model.may_address_parent = true;
        }

        // [`NeedsScriptEngineCause::SendNamelist`] / `SendParamExpr` —
        // derived post-parse by [`crate::script_engine_analyzer`] from
        // the `namelist` attribute and each param's `expr`/`is_static_literal`.

        // Parse <param> children
        for param_elem in scxml_children(elem, "param") {
            check_param_attributes(&param_elem, source_name)?;
            let param_expr = param_elem.attribute("expr").unwrap_or("").to_string();
            let literal = static_string_literal(&param_expr);
            let is_static_literal = literal.is_some();
            let static_value = literal.unwrap_or_default();
            action.params.push(Param {
                name: param_elem.attribute("name").unwrap_or("").to_string(),
                name_spelling: AttributeSpelling::of(&param_elem, None, "name"),
                expr: param_expr,
                expr_spelling: AttributeSpelling::of(&param_elem, None, "expr"),
                location: param_elem.attribute("location").unwrap_or("").to_string(),
                location_spelling: AttributeSpelling::of(&param_elem, None, "location"),
                is_static_literal,
                static_value,
                envelope_metadata: false,
                source_location: source_location_of(&param_elem, source_name),
                ..Param::default()
            });
        }

        // Parse <content>
        if let Some(content_elem) = scxml_child(elem, "content") {
            action.contentexpr = content_elem.attribute("expr").unwrap_or("").to_string();
            action.contentexpr_spelling = AttributeSpelling::of(&content_elem, None, "expr");
            action.content = content_body(&content_elem);
            if action.contentexpr.is_empty() && !action.content.is_empty() {
                action.content_text_spelling = AttributeSpelling::of_character_data(&content_elem);
            }
        }

        // Dynamic expressions
        if !action.eventexpr.is_empty()
            || !action.targetexpr.is_empty()
            || !action.delayexpr.is_empty()
            || !action.typeexpr.is_empty()
        {
            model.has_dynamic_expressions = true;
            // [`NeedsScriptEngineCause::SendDynamicAttr`] —
            // derived post-parse by [`crate::script_engine_analyzer`].
        }

        if !action.targetexpr.is_empty() || static_target_may_be_unreachable(&action.target) {
            model.events.insert("error.communication".to_string());
        }

        if !action.event.is_empty() {
            model.events.insert(action.event.clone());
        } else if !action.content.is_empty() && action.eventexpr.is_empty() {
            // §scxml-C-2: content-only send (test 520) - empty event name
            model.events.insert(String::new());
        }

        // BasicHTTP send detection
        // docs/adr/0005, decision 3: a computed type that may name BasicHTTP makes the
        // send one over HTTP as a written one does.
        let may_be_basic_http = action.send_type
            == crate::host_processor_analyzer::BASIC_HTTP_EVENT_PROCESSOR_TYPE
            || action
                .types
                .iter()
                .any(|t| t == crate::host_processor_analyzer::BASIC_HTTP_EVENT_PROCESSOR_TYPE);
        if may_be_basic_http
            && (action.target.starts_with("http://") || action.target.starts_with("https://"))
        {
            model.needs_http_send = true;
            // See `SCXMLModel::http_send_location`. Recorded here as
            // well as in the analyzer because either traversal can be
            // the one that first sees a BasicHTTP send, and the field
            // has to mean the same thing whichever did.
            if model.http_send_location.is_none() {
                model.http_send_location = action.source_location.clone();
            }
        }

        Self::refuse_removed_send_attributes(elem, model, &action.event)
    }

    /// SCE_MESH.md §13 path B — SCXML purity: sce:qos / sce:pattern /
    /// sce:reply-event / sce:reply-timeout / sce:deadline / sce:priority
    /// attributes on `<send>` were removed. Stage 2 enforcement: presence
    /// of any removed attribute is a hard build error
    /// (`ValidationError::RemovedAttribute`). No migration tolerance
    /// remains — third-party documents must migrate before building
    /// against Session E1 or later. Asked of every `<send>`, whatever its
    /// type, so a send over a link does not read past one either.
    fn refuse_removed_send_attributes(
        elem: &roxmltree::Node,
        model: &SCXMLModel,
        event: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::error::ValidationError;
        for removed_attr in [
            "qos",
            "pattern",
            "reply-event",
            "reply-timeout",
            "deadline",
            "priority",
        ] {
            if crate::sce_attr::read(elem, removed_attr).is_some() {
                return Err(crate::forge::parser::located(
                    elem,
                    &model.name,
                    ValidationError::RemovedAttribute {
                        attribute: format!("sce:{removed_attr}"),
                        event: if event.is_empty() {
                            None
                        } else {
                            Some(event.to_string())
                        },
                    },
                ));
            }
        }
        Ok(())
    }

    /// docs/adr/0111, D3: `<send type="sce:link" targetexpr="H" event="E">`, a
    /// send over a link, read as the statement `sce_link_send`
    /// ([`crate::forge::link_send`]) and not as a `<send>`: it queues no event,
    /// waits for no delay, mints no id and addresses no session, so none of
    /// what [`Self::parse_send_action`] derives for a send is derived for it.
    ///
    /// The shapes it cannot have are refused here, where they are written
    /// (`scxml/static-datamodel-rule`): under any data model but `sce-static`,
    /// with an attribute or a child of `<send>` it does not take, and without
    /// the `event` that names its row or the `targetexpr` that names its
    /// instance. What the handle names, and the row and the fields the
    /// `<param>`s give, are judged where the document's imports are resolved
    /// ([`crate::forge::link_send::resolve`]).
    fn parse_link_send_action(
        elem: &roxmltree::Node,
        action: &mut Action,
        model: &SCXMLModel,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::link_send::{construct, ACTION_TYPE, SEND_TYPE, UNWRITTEN_ATTRIBUTES};
        let event = elem.attribute("event").unwrap_or("").trim();
        let refused = |at: &roxmltree::Node, observed: &str, rule: String| {
            crate::forge::parser::located(
                at,
                source_name,
                ScxmlSemanticError::StaticDatamodelRule {
                    construct: construct(event),
                    datamodel: model.datamodel.as_str().to_string(),
                    rule,
                    state: owning_state(elem),
                    observed: Some(observed.to_string()),
                },
            )
        };
        if model.datamodel != Datamodel::SceStatic {
            return Err(refused(
                elem,
                SEND_TYPE,
                "a send over a link exists only under datamodel=\"sce-static\": the instance is \
                 named by a handle and the value by typed fields, which need every value typed \
                 (docs/adr/0111, D3)"
                    .to_string(),
            ));
        }
        for &(attribute, why) in UNWRITTEN_ATTRIBUTES {
            if elem.attribute(attribute).is_some() {
                return Err(refused(
                    elem,
                    attribute,
                    format!("`{attribute}` is written, and {why} (docs/adr/0111, D3)"),
                ));
            }
        }
        for attribute in ["targets", "types"] {
            if crate::sce_attr::read(elem, attribute).is_some() {
                return Err(refused(
                    elem,
                    &format!("sce:{attribute}"),
                    format!(
                        "`sce:{attribute}` is written, and it lists what an expression of a send \
                         of an Event I/O Processor may name, which a send over a link is not \
                         (docs/adr/0111, D3)"
                    ),
                ));
            }
        }
        if crate::sce_attr::read(elem, "answers").is_some() {
            return Err(refused(
                elem,
                "sce:answers",
                "`sce:answers` is written, and it names the request of a Mesh peer a reply \
                 answers, which a frame sent over a link is not (docs/adr/0240, D1)"
                    .to_string(),
            ));
        }
        for attribute in ["origin", "version"] {
            if crate::sce_attr::read(elem, attribute).is_some() {
                return Err(refused(
                    elem,
                    &format!("sce:{attribute}"),
                    format!(
                        "`sce:{attribute}` is written, and it names what an entry of an observed \
                         stream is of, which a frame sent over a link is not (docs/adr/0238, \
                         step 8)"
                    ),
                ));
            }
        }
        if let Some(content) = scxml_child(elem, "content") {
            return Err(refused(
                &content,
                "content",
                "a send over a link has no <content>: it gives each field of the row's value by \
                 a <param> that names it (docs/adr/0111, D3)"
                    .to_string(),
            ));
        }
        if event.is_empty() {
            return Err(refused(
                elem,
                SEND_TYPE,
                "a send over a link names the row of the link it encodes by event, an \
                 <sce:outbound event> of the link, and this one names none (docs/adr/0111, D3)"
                    .to_string(),
            ));
        }
        if elem.attribute("targetexpr").unwrap_or("").trim().is_empty() {
            return Err(refused(
                elem,
                SEND_TYPE,
                "a send over a link names the instance it sends over by targetexpr, a handle \
                 the machine holds, and this one names none (docs/adr/0111, D3)"
                    .to_string(),
            ));
        }
        Self::refuse_removed_send_attributes(elem, model, event)?;
        action.action_type = ACTION_TYPE.to_string();
        action.send_type = SEND_TYPE.to_string();
        action.event = event.to_string();
        action.targetexpr = elem.attribute("targetexpr").unwrap_or("").to_string();
        action.id = elem.attribute("id").unwrap_or("").to_string();
        for param_elem in scxml_children(elem, "param") {
            check_param_attributes(&param_elem, source_name)?;
            action.params.push(Param {
                name: param_elem.attribute("name").unwrap_or("").to_string(),
                name_spelling: AttributeSpelling::of(&param_elem, None, "name"),
                expr: param_elem.attribute("expr").unwrap_or("").to_string(),
                expr_spelling: AttributeSpelling::of(&param_elem, None, "expr"),
                location: param_elem.attribute("location").unwrap_or("").to_string(),
                location_spelling: AttributeSpelling::of(&param_elem, None, "location"),
                envelope_metadata: false,
                source_location: source_location_of(&param_elem, source_name),
                ..Param::default()
            });
        }
        Ok(())
    }

    /// §scxml-G-7: parse a Custom Action Element
    /// `<sce:action name="op"><sce:arg expr="..."/>...</sce:action>` into a
    /// native host-trait dispatch action.
    ///
    /// The `name` attribute names a host operation that codegen lowers to a
    /// direct call on a generated `Actions` trait method — no script engine.
    /// Each ordered `<sce:arg expr="...">` child supplies one positional
    /// argument expression; codegen lowers it through the typed-expression
    /// pipeline (the path event-schema guards already use), deriving the
    /// trait parameter types from the triggering event's payload schema. A
    /// non-statically-lowerable argument is rejected at codegen time by the
    /// same `expression/*` machinery — this construct is engine-free by
    /// definition, so it never silently falls back to a runtime engine.
    fn parse_native_action(
        &mut self,
        elem: &roxmltree::Node,
        action: &mut Action,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::error::ValidationError;
        use crate::forge::model::SCE_NAMESPACE;

        let require_attr = |present: bool, element: &str, attr: &str, node: &roxmltree::Node| {
            if present {
                return Ok(());
            }
            Err(crate::forge::parser::located(
                node,
                source_name,
                ValidationError::MissingAttribute {
                    element: element.into(),
                    attr: attr.into(),
                },
            ))
        };

        let name = elem.attribute("name").unwrap_or("").trim().to_string();
        require_attr(!name.is_empty(), "<sce:action>", "name", elem)?;

        // docs/adr/0038: every action says whether the machine depends on the
        // host performing it. An action that does not is the gap the ADR closes,
        // so it is refused here, at the element, as a missing `name` is.
        let effect = elem.attribute("effect").unwrap_or("").trim().to_string();
        require_attr(!effect.is_empty(), "<sce:action>", "effect", elem)?;
        if !matches!(effect.as_str(), "duty" | "notice") {
            return Err(crate::forge::parser::located(
                elem,
                source_name,
                ValidationError::InvalidAttribute {
                    element: "<sce:action>".into(),
                    attr: "effect".into(),
                    value: effect,
                    allowed: vec!["duty".into(), "notice".into()],
                },
            ));
        }

        action.action_type = "native_action".to_string();
        action.native_action_name = name;
        action.native_action_effect = effect;
        action.native_action_released_by = elem
            .attribute("released-by")
            .unwrap_or("")
            .trim()
            .to_string();

        for arg in elem.children().filter(|c| {
            c.is_element()
                && c.tag_name().name() == "arg"
                && c.tag_name().namespace() == Some(SCE_NAMESPACE)
        }) {
            let expr = arg.attribute("expr").unwrap_or("").trim().to_string();
            require_attr(!expr.is_empty(), "<sce:arg>", "expr", &arg)?;
            // docs/adr/0111, D7: an argument that lends the host the slot a
            // byte string lies in says so; what it may lend is judged once the
            // imports resolve (`crate::forge::lent::check`).
            let lent = match arg.attribute("lent").map(str::trim) {
                None | Some("false") => false,
                Some("true") => true,
                Some(other) => {
                    return Err(crate::forge::parser::located(
                        &arg,
                        source_name,
                        ValidationError::InvalidAttribute {
                            element: "<sce:arg>".into(),
                            attr: "lent".into(),
                            value: other.to_string(),
                            allowed: vec!["true".into(), "false".into()],
                        },
                    ));
                }
            };
            action.params.push(Param {
                name: arg.attribute("name").unwrap_or("").to_string(),
                expr,
                expr_spelling: AttributeSpelling::of(&arg, None, "expr"),
                location: String::new(),
                location_spelling: None,
                is_static_literal: false,
                static_value: String::new(),
                envelope_metadata: false,
                lent,
                source_location: source_location_of(&arg, source_name),
                ..Param::default()
            });
        }

        Ok(())
    }

    fn parse_if_action(
        &mut self,
        elem: &roxmltree::Node,
        action: &mut Action,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        self.if_counter += 1;
        action.if_ordinal = self.if_counter;

        let cond = elem.attribute("cond").unwrap_or("").to_string();
        if !cond.is_empty() {
            // [`NeedsScriptEngineCause::IfCondition`] is derived post-parse
            // by [`crate::script_engine_analyzer`]; we only surface the
            // In()-predicate side of the check here.
            let (_needs_se, has_in) = check_expression_needs(&cond);
            if has_in {
                model.uses_in_predicate = true;
            }
        }

        // The same decision a `<transition cond>` gets. Before this, an
        // `<if cond="cpp:…">` reached no native arm and lowered to
        // `if (false)` — see [`resolve_cond`].
        let resolved = resolve_cond(&cond, &model.context_object_ids);
        action.cond_constant = resolved.cond_constant;
        action.cond = cond;
        action.cond_cpp = resolved.cond_cpp;
        action.cond_kt = resolved.cond_kt;
        action.cond_cpp_transformed = resolved.cond_cpp_transformed;
        action.is_pure_in_predicate = resolved.is_pure_in_predicate;
        action.is_cpp_condition = resolved.is_cpp_condition;
        action.is_kt_condition = resolved.is_kt_condition;

        let mut current_branch: usize = 0; // 0 = then, 1+ = elseif, usize::MAX = else
        for child in elem.children() {
            if !child.is_element() {
                continue;
            }
            // Only SCXML's own `<elseif>` and `<else>` partition the
            // branches (§scxml-4.3); an element of another namespace that
            // shares the name is content like any other, and
            // [`Self::parse_executable_content_single`] decides what that
            // content is (§scxml-4.10).
            let tag = local_name(&child);
            match (is_scxml_ns(&child), tag.as_str()) {
                (true, "elseif") => {
                    let ei_cond = child.attribute("cond").unwrap_or("").to_string();
                    if !ei_cond.is_empty() {
                        // [`NeedsScriptEngineCause::ElseIfCondition`] —
                        // derived post-parse by
                        // [`crate::script_engine_analyzer`]. In()-predicate
                        // is still surfaced here for
                        // `uses_in_predicate` gating.
                        let (_needs_se, has_in) = check_expression_needs(&ei_cond);
                        if has_in {
                            model.uses_in_predicate = true;
                        }
                    }
                    // An `<elseif>` reaches the same arms its `<if>` does,
                    // so it takes the same decision — it lowered to
                    // `else if (false)` for the same reason.
                    let ei = resolve_cond(&ei_cond, &model.context_object_ids);
                    action.elseif_branches.push(ElseIfBranch {
                        cond: ei_cond,
                        cond_spelling: AttributeSpelling::of(&child, None, "cond"),
                        source_location: source_location_of(&child, source_name),
                        cond_cpp: ei.cond_cpp,
                        cond_kt: ei.cond_kt,
                        // Filled per backend at generate time, never parsed.
                        native_cond: String::new(),
                        native_cond_fails: false,
                        cond_cpp_transformed: ei.cond_cpp_transformed,
                        is_pure_in_predicate: ei.is_pure_in_predicate,
                        is_cpp_condition: ei.is_cpp_condition,
                        is_kt_condition: ei.is_kt_condition,
                        cond_constant: ei.cond_constant,
                        actions: Vec::new(),
                    });
                    current_branch = action.elseif_branches.len(); // 1-indexed
                }
                (true, "else") => {
                    action.else_location = source_location_of(&child, source_name);
                    current_branch = usize::MAX;
                }
                _ => {
                    // Parse the nested action
                    let nested_actions =
                        self.parse_executable_content_single(&child, model, source_name)?;
                    if let Some(nested) = nested_actions {
                        match current_branch {
                            0 => action.then_actions.push(nested),
                            usize::MAX => action.else_actions.push(nested),
                            n => {
                                if let Some(branch) = action.elseif_branches.get_mut(n - 1) {
                                    branch.actions.push(nested);
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn parse_executable_content_single(
        &mut self,
        child: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<Option<Action>, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        if !child.is_element() {
            return Ok(None);
        }
        // §scxml-4.10: executable content may carry elements from other
        // namespaces, and a name alone does not make an element SCXML's — a
        // `<raise>` another vocabulary defines is not `<raise>`. What is read
        // here is the SCXML namespace's executable content and SCE's own
        // actions (`<sce:action>`, §scxml-G-7, and the rest of
        // [`SCE_EXECUTABLE_CONTENT`]); an element of any other namespace is
        // skipped, the behaviour §scxml-4.10 leaves to the platform. An element
        // of either namespace this reader does not take is refused, since both
        // namespaces are ones the build defines. Until 2026-09-24 every arm but
        // `<sce:action>`'s matched the local name alone.
        let scxml = is_scxml_ns(child);
        if !scxml && child.tag_name().namespace() != Some(crate::forge::model::SCE_NAMESPACE) {
            return Ok(None);
        }
        let tag = local_name(child);
        let mut action = stamped_action(&tag, child, model, source_name)?;
        // docs/adr/0165, D3: a statement over a graph the document declares:
        // the graph it reads, the roots its search starts from, and each
        // result it names with the variable the result is written to. Which
        // graph it names, what its roots hold and whether each result fits its
        // variable is judged with the rest of the typed scope.
        let over_a_graph = if scxml {
            None
        } else {
            crate::forge::graph::Search::of_element(&tag)
        };
        if let Some(search) = over_a_graph {
            action.action_type = search.action_type().to_string();
            action.graph_statement = Some(read_graph_statement(search, child, model, source_name)?);
            return Ok(Some(action));
        }
        match (scxml, tag.as_str()) {
            (true, "raise") => {
                action.event = child.attribute("event").unwrap_or("").to_string();
                if !action.event.is_empty() {
                    model.events.insert(action.event.clone());
                    // Authoritative internal-signal capture: every `<raise>`
                    // in the document — including inside `<finalize>` (which
                    // is stringified to JS below and invisible to any later
                    // action-tree walk) — flows through this one arm. Record
                    // the event so the externally-drivable surface can exclude
                    // it. See `SCXMLModel::internal_queue_events`.
                    model.internal_queue_events.insert(action.event.clone());
                }
            }
            // docs/adr/0111, D3: a send over a link is no send of an Event I/O
            // Processor, and is read as the statement it is.
            (true, "send")
                if child.attribute("type") == Some(crate::forge::link_send::SEND_TYPE) =>
            {
                Self::parse_link_send_action(child, &mut action, model, source_name)?;
            }
            (true, "send") => {
                self.parse_send_action(child, &mut action, model, source_name)?;
                // §scxml-6.2.4: a send to `#_internal` is on the same queue as
                // a `<raise>`, so it is the same owned signal, and it is
                // captured here for the same reason: `<finalize>` is
                // stringified below.
                if action.eventexpr.is_empty()
                    && !action.event.is_empty()
                    && crate::scxml_self_send::sends_to_internal_queue(&action)
                {
                    model.internal_queue_events.insert(action.event.clone());
                }
            }
            (true, "assign") => {
                check_assign_attributes(child, source_name)?;
                action.location = child.attribute("location").unwrap_or("").to_string();
                action.expr = child.attribute("expr").unwrap_or("").to_string();
                // §scxml-5.4: "The children of the <assign> element provide
                // an in-line specification of the legal data value (see
                // §scxml-5.9.3) to be inserted into the data model at the
                // specified location."
                // That is the same reading `<data>`'s in-line content gets,
                // so it is read by the same function rather than by a second
                // copy — and the second copy that used to be here had only
                // half of it. See [`inline_data_value`] for what the missing
                // half cost.
                //
                // Read only when 'expr' is absent. A document carrying both
                // never reaches here: [`check_assign_attributes`] refuses it.
                if action.expr.is_empty() {
                    action.content = inline_data_value(child);
                }
                // [`NeedsScriptEngineCause::AssignAction`] — every
                // `<assign>` routes through the engine-bound helper.
            }
            (true, "log") => {
                action.label = child.attribute("label").unwrap_or("").to_string();
                action.expr = child.attribute("expr").unwrap_or("").to_string();
                // [`NeedsScriptEngineCause::LogExpr`] is derived post-parse
                // by [`crate::script_engine_analyzer`] when `expr` is non-empty.
            }
            (true, "script") => {
                // Check for <cpp> or <kt> native code child elements (same as parse_executable_content)
                let mut found_native = false;
                for sc in child.children().filter(|n| n.is_element()) {
                    let sc_name = sc.tag_name().name();
                    if sc_name == "cpp" || sc.tag_name().namespace() == Some("urn:sce:cpp") {
                        let cpp_code = character_data(&sc);
                        action.is_cpp_function = true;
                        action.content = cpp_code.clone();
                        action.content_transformed = if !model.context_object_ids.is_empty() {
                            transform_cpp_code_with_named_contexts(
                                &cpp_code,
                                &model.context_object_ids,
                            )
                        } else {
                            cpp_code
                        };
                        found_native = true;
                        break;
                    } else if sc_name == "kt" || sc.tag_name().namespace() == Some("urn:sce:kotlin")
                    {
                        let kt_code = character_data(&sc);
                        action.is_kt_function = true;
                        action.content = kt_code.clone();
                        action.content_kt = if !model.context_object_ids.is_empty() {
                            transform_kt_code_with_named_contexts(
                                &kt_code,
                                &model.context_object_ids,
                            )
                        } else {
                            kt_code
                        };
                        found_native = true;
                        break;
                    }
                }
                if !found_native {
                    action.content = character_data(child);
                    action.content_spelling = AttributeSpelling::of_character_data(child);
                    // [`NeedsScriptEngineCause::InlineScriptAction`] —
                    // inline `<script>` body requires runtime evaluation.
                }
            }
            (true, "cancel") => {
                action.sendid = child.attribute("sendid").unwrap_or("").to_string();
                action.sendidexpr = child.attribute("sendidexpr").unwrap_or("").to_string();
                // §scxml-6.3: <cancel> MUST have either sendid or
                // sendidexpr. Mirrors the invoke-duplicate-id check
                // (parse_invoke) — a parse-time ValidationError emit
                // routes through the same Located + Diagnostic pipeline,
                // reusing wire code `validation/require-either` per
                // W4 D4 fold (concept identity over namespace
                // duplication). 5-backend cancel templates may safely
                // assume at least one attribute is non-empty post-parse.
                if action.sendid.is_empty() && action.sendidexpr.is_empty() {
                    return Err(crate::forge::parser::located(
                        child,
                        source_name,
                        crate::forge::error::ValidationError::RequireEither {
                            element: "<cancel>".into(),
                            alternatives: vec!["sendid".into(), "sendidexpr".into()],
                        },
                    ));
                }
                // [`NeedsScriptEngineCause::CancelExpr`] — derived post-parse
                // by [`crate::script_engine_analyzer`] from `sendidexpr`.
            }
            (true, "foreach") => {
                // [`NeedsScriptEngineCause::ForeachAction`] — every
                // `<foreach>` iterates a runtime expression.
                action.array = child.attribute("array").unwrap_or("").to_string();
                action.item = child.attribute("item").unwrap_or("").to_string();
                action.index = child.attribute("index").unwrap_or("").to_string();
                // docs/adr/0108, D5: a walk over a map binds each entry's key
                // beside its value. Only a `sce-static` variable holds a map.
                if let Some(key) = crate::sce_attr::read(child, "key") {
                    if model.datamodel != Datamodel::SceStatic {
                        return Err(crate::forge::parser::located(
                            child,
                            source_name,
                            ScxmlSemanticError::StaticDatamodelRule {
                                construct: format!("<foreach sce:key=\"{key}\">"),
                                datamodel: model.datamodel.as_str().to_string(),
                                rule: "a <foreach> binds the key of a map's entry only where a \
                                       variable holds a map: under datamodel=\"sce-static\""
                                    .to_string(),
                                state: owning_state(child),
                                observed: Some(key.to_string()),
                            },
                        ));
                    }
                    action.key = key.to_string();
                }
                action.actions = self.parse_executable_content(child, model, source_name)?;
            }
            (true, "if") => self.parse_if_action(child, &mut action, model, source_name)?,
            // §scxml-G-7: Custom Action Element. Only the SCE namespace
            // claims `<action>`; an `<action>` from any other vocabulary is
            // skipped like every foreign element this dispatcher meets.
            (false, "action") => self.parse_native_action(child, &mut action, source_name)?,
            // SCE Accepted Subset §2.15: fill and empty a `sce-static`
            // `list<T>` variable. `target` names it, as E8's `<sce:append>`
            // does inside an algorithm — one element, one spelling. Which
            // variable it names, and whether the value fits its element, is
            // judged with the rest of the typed scope.
            (false, name @ ("append" | "clear")) => {
                if model.datamodel != Datamodel::SceStatic {
                    return Err(crate::forge::parser::located(
                        child,
                        source_name,
                        ScxmlSemanticError::StaticDatamodelRule {
                            construct: format!("<sce:{name}>"),
                            datamodel: model.datamodel.as_str().to_string(),
                            rule: "a list variable, and so the statements that fill and empty \
                                   one, exist only under datamodel=\"sce-static\""
                                .to_string(),
                            state: owning_state(child),
                            observed: Some(name.to_string()),
                        },
                    ));
                }
                action.action_type = format!("sce_{name}");
                action.location = child.attribute("target").unwrap_or("").to_string();
                action.expr = child.attribute("expr").unwrap_or("").to_string();
                // docs/adr/0157, D4: what an append to a full list does, the
                // limit it is full at, and the variable it writes what it did
                // to; the checker judges each with the rest of the typed scope.
                // The grammar declares the three on `<sce:append>` alone.
                if name == "append" {
                    action.on_full = child.attribute("on-full").unwrap_or("").to_string();
                    action.limit = child.attribute("limit").unwrap_or("").to_string();
                    action.outcome = child.attribute("outcome").unwrap_or("").to_string();
                }
            }
            // docs/adr/0108, D3 and D4: write and remove an entry of a
            // `sce-static` map or set variable `target` names, at `key`, the
            // value a put writes `expr` and what each did `outcome`. Which
            // variable each names, and whether its key and value fit, is judged
            // with the rest of the typed scope.
            (false, name @ ("put" | "remove")) => {
                if model.datamodel != Datamodel::SceStatic {
                    return Err(crate::forge::parser::located(
                        child,
                        source_name,
                        ScxmlSemanticError::StaticDatamodelRule {
                            construct: format!("<sce:{name}>"),
                            datamodel: model.datamodel.as_str().to_string(),
                            rule: "a map or a set variable, and so the statements that write \
                                   one, exist only under datamodel=\"sce-static\""
                                .to_string(),
                            state: owning_state(child),
                            observed: Some(name.to_string()),
                        },
                    ));
                }
                action.action_type = format!("sce_{name}");
                action.location = child.attribute("target").unwrap_or("").to_string();
                action.key = child.attribute("key").unwrap_or("").to_string();
                action.expr = child.attribute("expr").unwrap_or("").to_string();
                action.outcome = child.attribute("outcome").unwrap_or("").to_string();
            }
            // docs/adr/0111, D3: the machine ends the host handle the variable
            // `handle` names, from its side. Which variable it names is judged
            // with the document's handles (`crate::forge::host_handle::check`).
            (false, "handle-end") => {
                if model.datamodel != Datamodel::SceStatic {
                    return Err(crate::forge::parser::located(
                        child,
                        source_name,
                        ScxmlSemanticError::StaticDatamodelRule {
                            construct: "<sce:handle-end>".to_string(),
                            datamodel: model.datamodel.as_str().to_string(),
                            rule: "a host handle, and so the statement that ends one, exists \
                                   only under datamodel=\"sce-static\""
                                .to_string(),
                            state: owning_state(child),
                            observed: Some("handle-end".to_string()),
                        },
                    ));
                }
                action.action_type = "sce_handle_end".to_string();
                action.location = child.attribute("handle").unwrap_or("").to_string();
            }
            // docs/adr/0111, D3, as amended 2026-12-14: the machine asks the host
            // to close the instance the handle place `link` names, or each
            // instance of the link `every` names, at once where `armed` says
            // so. Its shape and what it names are judged with the document's
            // links (`crate::forge::link_close::resolve`).
            (false, "link-close") => {
                if model.datamodel != Datamodel::SceStatic {
                    return Err(crate::forge::parser::located(
                        child,
                        source_name,
                        ScxmlSemanticError::StaticDatamodelRule {
                            construct: crate::forge::link_close::ELEMENT.to_string(),
                            datamodel: model.datamodel.as_str().to_string(),
                            rule: "a link, and so the statement that closes an instance of \
                                   one, exists only under datamodel=\"sce-static\""
                                .to_string(),
                            state: owning_state(child),
                            observed: Some("link-close".to_string()),
                        },
                    ));
                }
                action.action_type = crate::forge::link_close::ACTION_TYPE.to_string();
                action.location = child.attribute("link").unwrap_or("").to_string();
                action.target = child.attribute("every").unwrap_or("").to_string();
                action.armed = child.attribute("armed").unwrap_or("").to_string();
            }
            // docs/adr/0108, D6 item 2: call an imported algorithm that writes a
            // map in place, as a statement: `expr` the call whole, and
            // `location`, when written, the variable that takes what it returns.
            // An algorithm's body writes its own `<sce:call target args>`, a
            // statement of another shape the forge parser reads; each reader
            // refuses the other's attributes, which the grammar declares on the
            // one element for both. Which algorithm it calls, and what each
            // argument and the location hold, is judged with the rest of the
            // typed scope.
            (false, "call") => {
                let refused = |rule: &str, observed: &str| {
                    crate::forge::parser::located(
                        child,
                        source_name,
                        ScxmlSemanticError::StaticDatamodelRule {
                            construct: "<sce:call>".to_string(),
                            datamodel: model.datamodel.as_str().to_string(),
                            rule: rule.to_string(),
                            state: owning_state(child),
                            observed: Some(observed.to_string()),
                        },
                    )
                };
                if model.datamodel != Datamodel::SceStatic {
                    return Err(refused(
                        "an algorithm that writes a map in place is called where a variable \
                         holds a map, which exists only under datamodel=\"sce-static\"",
                        "call",
                    ));
                }
                if let Some((attr, value)) = ["target", "args"]
                    .into_iter()
                    .find_map(|attr| child.attribute(attr).map(|value| (attr, value)))
                {
                    return Err(refused(
                        &format!(
                            "a statechart's <sce:call> writes the call whole in `expr` \
                             (`Algorithm(a, b)`) and what it returns in `location`; `{attr}` \
                             is an algorithm body's spelling of a call"
                        ),
                        value,
                    ));
                }
                let expr = child.attribute("expr").unwrap_or("");
                if expr.trim().is_empty() {
                    return Err(refused(
                        "a <sce:call> writes the call of the algorithm in `expr`",
                        "call",
                    ));
                }
                action.action_type = "sce_call".to_string();
                action.expr = expr.to_string();
                action.location = child.attribute("location").unwrap_or("").to_string();
            }
            // docs/adr/0087, section 2.1: read a text the statechart holds into a
            // record of an imported event schema, or by the grammar of an imported
            // text codec (docs/adr/0163, D12), or keep why it is not one in a
            // refusal record. Which names it reads and writes, and whether each
            // is of the type the statement needs, is judged with the rest of the
            // typed scope ([`crate::forge::static_datamodel`]).
            (false, "lift") => {
                if model.datamodel != Datamodel::SceStatic {
                    return Err(crate::forge::parser::located(
                        child,
                        source_name,
                        ScxmlSemanticError::StaticDatamodelRule {
                            construct: "<sce:lift>".to_string(),
                            datamodel: model.datamodel.as_str().to_string(),
                            rule: "a text is read into a record of its schema, and a refusal kept \
                                   as a record, only where every variable has a type: under \
                                   datamodel=\"sce-static\""
                                .to_string(),
                            state: owning_state(child),
                            observed: Some("lift".to_string()),
                        },
                    ));
                }
                action.action_type = "sce_lift".to_string();
                action.lift_text = child.attribute("text").unwrap_or("").to_string();
                action.lift_schema = child.attribute("schema").unwrap_or("").to_string();
                action.lift_codec = child.attribute("codec").unwrap_or("").to_string();
                action.location = child.attribute("location").unwrap_or("").to_string();
                action.lift_refusal = child.attribute("refusal").unwrap_or("").to_string();
                // A text is read one way: as JSON into a record of a schema, or
                // by the grammar of a text codec (docs/adr/0163, D12). The
                // grammar the XSD is written in cannot say "one of two
                // attributes", so the parser says it.
                if child.attribute("schema").is_some() && child.attribute("codec").is_some() {
                    return Err(crate::forge::parser::located(
                        child,
                        source_name,
                        crate::forge::error::ValidationError::AttributeRuleViolated {
                            element: "<sce:lift>".to_string(),
                            attr: "codec".to_string(),
                            value: action.lift_codec.clone(),
                            rule: "one of `schema` and `codec`: a lift reads its text as the JSON \
                                   of a schema or by the grammar of a text codec, not both"
                                .to_string(),
                        },
                    ));
                }
            }
            // docs/adr/0185, D1: print a value the statechart holds as the JSON
            // text of an imported schema into a text place, or keep why it could
            // not in a refusal record. Which names it reads and writes, whether
            // each is of the type the statement needs, and whether the print may
            // be refused at all, is judged with the rest of the typed scope
            // ([`crate::forge::static_datamodel`]).
            (false, "print") => {
                if model.datamodel != Datamodel::SceStatic {
                    return Err(crate::forge::parser::located(
                        child,
                        source_name,
                        ScxmlSemanticError::StaticDatamodelRule {
                            construct: "<sce:print>".to_string(),
                            datamodel: model.datamodel.as_str().to_string(),
                            rule: "a value is printed as the JSON text of its schema, and a \
                                   refusal kept as a record, only where every variable has a \
                                   type: under datamodel=\"sce-static\""
                                .to_string(),
                            state: owning_state(child),
                            observed: Some("print".to_string()),
                        },
                    ));
                }
                action.action_type = "sce_print".to_string();
                action.expr = child.attribute("expr").unwrap_or("").to_string();
                action.print_schema = child.attribute("schema").unwrap_or("").to_string();
                action.location = child.attribute("location").unwrap_or("").to_string();
                action.print_refusal = child.attribute("refusal").unwrap_or("").to_string();
            }
            // docs/adr/0087, section 3.1, item 6: render an imported text template
            // into a string variable, one `<sce:set name expr>` per hole. Which
            // template and variable it names, and whether each value fits its
            // hole, is judged with the rest of the typed scope
            // ([`crate::forge::static_datamodel`]).
            (false, "render") => {
                let refused = |node: &roxmltree::Node, rule: &str, observed: &str| {
                    crate::forge::parser::located(
                        node,
                        source_name,
                        ScxmlSemanticError::StaticDatamodelRule {
                            construct: "<sce:render>".to_string(),
                            datamodel: model.datamodel.as_str().to_string(),
                            rule: rule.to_string(),
                            state: owning_state(child),
                            observed: Some(observed.to_string()),
                        },
                    )
                };
                if model.datamodel != Datamodel::SceStatic {
                    return Err(refused(
                        child,
                        "a text template is rendered into a variable whose bound the build \
                         proves, which exists only where every variable has a type: under \
                         datamodel=\"sce-static\"",
                        "render",
                    ));
                }
                action.action_type = "sce_render".to_string();
                action.render_template = child.attribute("template").unwrap_or("").to_string();
                action.location = child.attribute("location").unwrap_or("").to_string();
                for set in child.children().filter(|n| n.is_element()) {
                    let is_set = set.tag_name().namespace()
                        == Some(crate::forge::model::SCE_NAMESPACE)
                        && set.tag_name().name() == "set";
                    if !is_set {
                        return Err(refused(
                            &set,
                            "a <sce:render> holds one <sce:set name expr> per hole of its \
                             template, and nothing else",
                            set.tag_name().name(),
                        ));
                    }
                    action.render_sets.push(RenderSet {
                        name: set.attribute("name").unwrap_or("").to_string(),
                        expr: set.attribute("expr").unwrap_or("").to_string(),
                        expr_spelling: AttributeSpelling::of(&set, None, "expr"),
                    });
                }
            }
            // docs/SCE_TEST_PROFILE.md §4.4, §11.5: a test component's statements are actions of
            // the block that holds them, run in their place among its other actions (P4). Only a
            // test component reads them: in any other statechart each is an element its
            // executable content does not take, refused rather than skipped, so a verdict the
            // author wrote is never dropped in silence.
            (false, name) if TEST_COMPONENT_STATEMENTS.contains(&name) => {
                if model.test_component.is_none() {
                    return Err(not_executable_content(
                        child,
                        format!("sce:{tag}"),
                        model,
                        source_name,
                    ));
                }
                let statement = crate::test_component::read_statement(child, source_name)?
                    .expect("each of the three local names is a statement of the profile");
                action.action_type = statement.action_type().to_string();
                action.test_statement = Some(statement);
            }
            // §scxml-4.10: an element of the SCXML namespace here is executable content, and the
            // ones that are not (`<onentry>` inside a `<transition>`, a `<state>` inside an
            // `<onexit>`, a misspelt `<asign>`) have no place. They used to be skipped with
            // everything inside them, so the author's intent ("send again every round") was
            // not run and nothing said so. The document is refused instead, naming the element
            // and the closed set it could have been.
            (true, _) => {
                return Err(not_executable_content(
                    child,
                    tag.clone(),
                    model,
                    source_name,
                ))
            }
            // SCE Accepted Subset §2.10: an annotation in element form says something about
            // the block it sits in, and `read_traceability` reads it there.
            (false, _) if is_annotation_element(child) => return Ok(None),
            // Any other SCE element is one this reader does not take, refused for the reason
            // an SCXML one is. Until 2026-11-26 it was skipped as a foreign element: an
            // `<sce:foreach item in>`, the algorithm kind's loop, written in a transition
            // of a `sce-static` statechart built with exit 0, and the generated machine
            // never ran the loop. A statechart's loop is the SCXML `<foreach array item>`.
            (false, _) => {
                return Err(not_executable_content(
                    child,
                    format!("sce:{tag}"),
                    model,
                    source_name,
                ))
            }
        }
        Ok(Some(action))
    }

    /// §scxml-6.4: Parse `<invoke>` into the typed [`Invoke`] sum.
    ///
    /// Returns `None` if the element neither resolves to a static SCXML
    /// session (`src` / inline `<content><scxml>`) nor to a hybrid session
    /// (`srcexpr` / `contentexpr`). The caller pushes the result directly
    /// onto `state.invokes`; there is no intermediate JSON representation.
    /// Parse a single `<invoke>` element into a typed [`Invoke`] variant.
    ///
    /// Returns `Ok(Some(_))` for a successful classification (scxml,
    /// hybrid, or sce:mesh-rpc), `Ok(None)` for unsupported invoke
    /// types that the parser skips silently, and `Err(_)` for SCE
    /// Mesh §9.5 reserved-param rule violations on
    /// `<invoke type="sce:mesh-rpc">`. The error surfaces the source
    /// label (`source_name`) and roxmltree row/col so downstream
    /// NDJSON diagnostics land with the same precision as every other
    /// parser-stage failure.
    fn parse_invoke(
        &mut self,
        elem: &roxmltree::Node,
        model: &mut SCXMLModel,
        state_id: &str,
        base_dir: Option<&Path>,
        source_name: &str,
    ) -> Result<Option<Invoke>, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        // §scxml-6.4.1: Generate invoke ID if not provided. Auto-ids carry
        // a leading underscore by spec convention; every name generated for
        // the invoke is built from `field_suffix` instead, the one identifier
        // derivation (`crate::model::invoke_identifier`).
        let mut invoke_id = elem.attribute("id").unwrap_or("").to_string();
        let id_generated = invoke_id.is_empty();
        if id_generated {
            invoke_id = self.next_generated_invoke_id();
        }
        let field_suffix = crate::model::invoke_identifier(&invoke_id, id_generated);

        // §scxml-3.14: `<invoke>` id must be document-unique. Downstream
        // identity axes — AOT `done.invoke.<id>` / `error.invoke.<id>` event
        // matching, `idlocation` datamodel assignment (§6.4.2), mesh
        // `active_invokes_` keying — all assume this; a silent duplicate
        // collapses lifecycle event delivery and mis-cancels in-flight work.
        // Author-supplied ids and generated ids share one set; a generated id
        // is numbered past every id the author wrote, so what this refuses is
        // an author's own duplicate.
        if !self.invoke_ids_seen.insert(invoke_id.clone()) {
            return Err(crate::forge::parser::located(
                elem,
                source_name,
                crate::forge::error::ValidationError::DuplicateId {
                    kind: crate::forge::model::ForgeKind::Statechart,
                    what: "<invoke id>".into(),
                    id: invoke_id,
                },
            ));
        }

        let invoke_type = elem.attribute("type").unwrap_or("").to_string();
        let src = elem.attribute("src").unwrap_or("").to_string();
        let srcexpr = elem.attribute("srcexpr").unwrap_or("").to_string();
        let idlocation = elem.attribute("idlocation").unwrap_or("").to_string();
        let autoforward = elem.attribute("autoforward").unwrap_or("false") == "true";
        if autoforward {
            // §scxml-6.4 / test229: stamp the SM-wide predicate so the
            // c11 codegen emits `forward_to_autoforward_children` and its
            // process_event_queues call site. Per-invoke `autoforward` flag
            // (assigned below into `InvokeSessionCommon::autoforward`) drives
            // the per-child arm inside that helper.
            model.has_autoforward_invoke = true;
        }
        let namelist = elem.attribute("namelist").unwrap_or("").to_string();
        let typed = collect_typed_invoke_attrs(
            elem,
            &invoke_type,
            invoke_type != "sce:mesh-rpc"
                && !is_scxml_invoke_type(&invoke_type)
                && elem.attribute("typeexpr").is_none(),
            source_name,
        )?;
        // docs/adr/0170, the amendment of order step 6, items 2 and 3: a call of
        // an operation of an imported seam, its shape judged here where it is
        // written; what it names is judged where the imports resolve.
        let seam_call = crate::forge::seam_call::read(elem, &invoke_type, source_name)?;
        // docs/adr/0111, D1: a dial of an imported link, its shape judged here
        // where it is written; the link it names is judged where the imports
        // resolve.
        let link_dial = crate::forge::link_dial::read(elem, &invoke_type, source_name)?;

        // SCE Mesh §9.5: <invoke type="sce:mesh-rpc"> — short-lived RPC
        // layered on W3C invoke lifecycle. Parsed through a dedicated
        // path because reserved `_mesh_*` `<param>` names are structural
        // metadata (strip from payload, populate envelope fields) rather
        // than author data, and the static/hybrid classifier below
        // would otherwise silently drop the invoke (scxml_type=false).
        if invoke_type == "sce:mesh-rpc" {
            let info = self.parse_mesh_rpc_invoke(
                elem,
                state_id,
                source_name,
                MeshRpcInvokeAttrs {
                    invoke_id,
                    id_generated,
                    field_suffix,
                    src: src.clone(),
                    srcexpr: srcexpr.clone(),
                    idlocation,
                },
            )?;
            return Ok(Some(Invoke::MeshRpc(info)));
        }

        let mut contentexpr = String::new();
        let mut contentexpr_spelling = None;
        let mut inline_document: Option<InlineDocument> = None;
        // The body as a host that runs the type receives it; the scxml arm
        // reads an inline `<scxml>` child instead.
        let mut content_text = String::new();

        // Parse inline <content>
        if let Some(content_elem) = scxml_child(elem, "content") {
            contentexpr = content_elem.attribute("expr").unwrap_or("").to_string();
            contentexpr_spelling = AttributeSpelling::of(&content_elem, None, "expr");
            content_text = content_body(&content_elem);

            // Check for inline <scxml> child element (static content)
            if let Some(scxml_child_elem) = scxml_child(&content_elem, "scxml") {
                inline_document = Some(InlineDocument::of(&scxml_child_elem, source_name));
            }
        }
        let has_inline_scxml = inline_document.is_some();

        // Parse <param> children. Static invokes retain a static-literal
        // optimisation flag so codegen can inline literal values.
        let mut static_params: Vec<Param> = Vec::new();
        let mut hybrid_params: Vec<Param> = Vec::new();
        for param in scxml_children(elem, "param") {
            check_param_attributes(&param, source_name)?;
            let name = param.attribute("name").unwrap_or("").to_string();
            let expr = param.attribute("expr").unwrap_or("").to_string();
            let location = param.attribute("location").unwrap_or("").to_string();
            let literal = static_string_literal(&expr);
            let is_sl = literal.is_some();
            let param_at = source_location_of(&param, source_name);
            let name_spelling = AttributeSpelling::of(&param, None, "name");
            let expr_spelling = AttributeSpelling::of(&param, None, "expr");
            let location_spelling = AttributeSpelling::of(&param, None, "location");
            static_params.push(Param {
                name: name.clone(),
                name_spelling: name_spelling.clone(),
                expr: expr.clone(),
                expr_spelling: expr_spelling.clone(),
                location: location.clone(),
                location_spelling: location_spelling.clone(),
                is_static_literal: is_sl,
                static_value: literal.unwrap_or_default(),
                envelope_metadata: false,
                source_location: param_at.clone(),
                ..Param::default()
            });
            hybrid_params.push(Param {
                name,
                name_spelling,
                expr,
                expr_spelling,
                location,
                location_spelling,
                source_location: param_at,
                ..Default::default()
            });
        }

        // Parse <finalize>
        //
        // §scxml-6.5.2 gives an EMPTY `<finalize>` a meaning of its own, and
        // says so in the one sentence that separates it from an absent one
        // (the content it stands for is built by
        // `synthesize_automatic_finalize`, which implements the clause):
        // "Note that the automatic update does not take place if the
        // <finalize> element is absent as opposed to empty." With no
        // executable content, the clause requires the Processor to update the
        // data model instead — "for each item in the 'namelist' attribute and
        // each such <param> element, the Processor MUST update the
        // corresponding location as if by <assign> with any return value that
        // has a name that matches".
        //
        // "As if by `<assign>`" is what makes this a codegen-time answer
        // rather than seven runtime ones: the clause names the executable
        // content the empty element stands for, so synthesising that content
        // here lets every channel's existing `<finalize>` path run it
        // unchanged. Measured 2026-08-22: no channel implemented the automatic
        // update at all — every engine, the Interpreter included, gates on
        // `finalize_content.is_empty()`, and the model had no way to tell an
        // empty element from a missing one, so the clause was unrepresentable
        // rather than merely unimplemented. The whole corpus contains two
        // `<finalize>` documents (W3C 233/234) and zero empty ones.
        //
        // A body is executable content like any other block (§scxml-6.5), so it is
        // read by the parse every other block is, and kept whole as
        // `finalize_actions`: what it holds is not decided by what a script can
        // say. Empty means no executable content, which is the clause above —
        // whatever the body's script form turns out to be.
        let mut finalize_content = String::new();
        let mut finalize_actions = Vec::new();
        if let Some(finalize_elem) = scxml_child(elem, "finalize") {
            finalize_actions = self.parse_executable_content(&finalize_elem, model, source_name)?;
            if finalize_actions.is_empty() {
                // The update an empty `<finalize>` stands for, as script text
                // and as the executable content the bounds count.
                finalize_content = synthesize_automatic_finalize(&namelist, &hybrid_params);
                finalize_actions = automatic_finalize_actions(&namelist, &hybrid_params);
            } else {
                // A body that holds an element its script has no statement for
                // has no script: the generated backends refuse it by that
                // element (`generator::reject_unscripted_finalize`), so no
                // script that runs only the rest of the body is ever written.
                finalize_content = finalize_script(&finalize_actions).unwrap_or_default();
            }
        }

        // §scxml-6.4: Classify invoke type
        let has_static_child = !src.is_empty() || has_inline_scxml;
        let scxml_type = is_scxml_invoke_type(&invoke_type);

        let is_static_invoke =
            scxml_type && srcexpr.is_empty() && contentexpr.is_empty() && has_static_child;
        let is_hybrid_invoke = scxml_type && (!srcexpr.is_empty() || !contentexpr.is_empty());

        if is_hybrid_invoke {
            // [`NeedsScriptEngineCause::HybridInvoke`] — the hybrid
            // lifecycle resolves `srcexpr`/`contentexpr` at runtime.
            let idx = self.hybrid_invoke_counter;
            self.hybrid_invoke_counter += 1;

            // §scxml-6.4 + SCE_ACCEPTED_SUBSET.md §2.13: `sce:candidates`
            // names the documents this invoke may start, which is what lets
            // an AOT target honour the VALUE the expression computes instead
            // of only the fact that it computed. Optional: without it the
            // build-time stub stays, exactly as before the attribute existed.
            let mut candidates =
                collect_invoke_candidates(elem, &srcexpr, &contentexpr, source_name)?;
            // §scxml-6.4.3: which names a `<param>` or `namelist` item may add
            // to the child depends on the child, so each candidate is read as
            // a static `src` child is. It is found where the CLI stages it
            // from — the input root first, then beside the document — and it
            // is an input of this document's output, so it joins the deps a
            // `--write-deps` build regenerates on.
            if base_dir.is_some() || !self.candidate_roots.is_empty() {
                // A candidate that does not parse refuses this document, with
                // its entry of `sce:candidates` as the site it was reached from.
                let listed = AttributeSpelling::of(
                    elem,
                    Some(crate::forge::model::SCE_NAMESPACE),
                    "candidates",
                );
                for candidate in &mut candidates {
                    let named_at =
                        ChildReference::of(elem, listed.as_ref(), &candidate.path, source_name);
                    let written = Path::new(&candidate.path);
                    match locate_child_document(&self.candidate_roots, base_dir, written) {
                        Some(found) => {
                            self.populate_candidate_metadata(
                                Some(found.as_path()),
                                &named_at,
                                candidate,
                            )?;
                            self.preprocessor_deps
                                .push(crate::confine::canonicalize(&found).unwrap_or(found));
                        }
                        // Not found: answered as a static `src` that is not there.
                        None => self.populate_candidate_metadata(None, &named_at, candidate)?,
                    }
                }
            }
            let Traceability {
                req: invoke_req,
                provenance: invoke_provenance,
                unresolved: invoke_unresolved,
            } = read_traceability(elem, || format!("<invoke id=\"{invoke_id}\">"), source_name)?;
            return Ok(Some(Invoke::Hybrid(HybridInvokeInfo {
                common: InvokeSessionCommon {
                    base: InvokeBase {
                        // Stamped by the caller (ADR 0057 §9).
                        presence: None,
                        requires: None,
                        source_location: source_location_of(elem, source_name),
                        invoke_id,
                        id_generated,
                        field_suffix,
                        state_name: state_id.to_string(),
                        params: hybrid_params,
                        idlocation,
                        req: invoke_req,
                        provenance: invoke_provenance,
                        unresolved: invoke_unresolved,
                    },
                    child_name: format!("{}_hybrid{idx}", model.name),
                    autoforward,
                    ..Default::default()
                },
                srcexpr,
                srcexpr_spelling: AttributeSpelling::of(elem, None, "srcexpr"),
                contentexpr,
                contentexpr_spelling,
                candidates,
                namelist,
                finalize_content,
                finalize_actions,
                // What lowering fills in, for a document that has it lowered.
                ..HybridInvokeInfo::default()
            })));
        }

        if is_static_invoke {
            // §scxml-6.4.1: `namelist` requires datamodel evaluation.
            // [`NeedsScriptEngineCause::StaticInvokeNamelist`] —
            // derived post-parse by [`crate::script_engine_analyzer`].

            // §scxml-6.4: Inline `<content><scxml>` and external `src="..."`
            // resolve to a concrete child reference eagerly, at parse time.
            //
            // Inline `<content>`: the parser pre-parses the inner SCXML into
            // a structured submodel and stashes it on
            // [`ScxmlInvokeInfo::inline_child`]. The Mesh §9.6.6 naming
            // convention still applies — `common.child_name` is set to the
            // synth name and `src` rewritten to `#<synth>` so peer-classifier
            // (`classify_remote_scxml_invokes`) and codegen continue to
            // treat it as a canonical mesh peer reference — but the synth
            // child no longer materialises as a sibling `.scxml` file in
            // the parent's source directory. Disk emission is a codegen
            // concern, not a parser side-effect.
            //
            // WASM (`base_dir == None`) takes the same in-memory path; the
            // historical empty-`child_name` skip is gone because inline
            // parsing has no filesystem dependency.
            let (
                resolved_src,
                resolved_child_name,
                inline_child_model,
                inline_child_source_xml,
                inline_child_range,
                inline_child_positions,
            ) = if let Some(inline) = inline_document.as_ref() {
                let synth_name = synthesised_child_name(&model.name, &field_suffix);
                // Recursive parse uses a fresh parser instance — sharing
                // `self` would cross-contaminate document_order_counter /
                // invoke_counter between parent and child. The child is read
                // from this document's directory: an in-line document has no
                // place of its own, and the references its author wrote in
                // it (`<sce:import src>` among them) were written from where
                // the document that holds it stands. A library name
                // (`sce:std/...`) is read from the library, whatever that
                // directory is. Asymmetric [`DocumentLabel`]: identifier =
                // synth name (extension-free, drives template symbols),
                // diagnostic label = the document that holds the child's text
                // and the invokes that lead to it (`crate::inline_child_label`),
                // the one name every record about the child carries until it is
                // placed on a row its author wrote, and never a file a run
                // writes.
                //
                // A child that does not parse refuses its parent, at the
                // row its author wrote. ⚠ Until 2026-09-24 the failure
                // was one `Warning:` line on stderr and no child at all:
                // the parent generated, its code still included the
                // child's header, and the build failed later, far from
                // the cause.
                let origin = self.inline_child_origin(source_name, &invoke_id);
                let child_label = origin.label();
                // Kept on the invoke as well: a refusal raised against the
                // child after this parse (its declared transition function,
                // judged once the child is analysed) is moved to the rows its
                // author wrote by the same mapping.
                let positions = inline.positions(&child_label);
                let mut child_parser = self.for_inline_child(origin);
                let inline_child = child_parser
                    .parse_string_with_label(
                        &inline.text,
                        DocumentLabel::asymmetric(&synth_name, &child_label),
                        base_dir,
                    )
                    .map_err(|err| positions.authored(err))?;
                // A document the child read (a candidate it may start) is an
                // input of this document's output as much as one this
                // document read itself.
                self.preprocessor_deps
                    .extend(child_parser.preprocessor_deps);
                // SCE Mesh §9.6.6 rule 2: the rewritten `<invoke>`
                // carries the canonical `#<machine>` mesh peer
                // reference so `classify_remote_scxml_invokes`
                // treats the synth peer through the same axis as
                // author-declared peers. `child_name` carries the
                // synth identifier for local child session codegen
                // (`invoke_methods.jinja2` etc.) and for
                // `parse_child_metadata` below. `xml_content` rides
                // on the invoke so codegen can re-emit it to `-o`
                // for the consumers that read the child as a document
                // (`ScxmlInvokeInfo::inline_child_xml` names them).
                (
                    format!("#{synth_name}"),
                    synth_name,
                    Some(Box::new(inline_child)),
                    Some(inline.text.clone()),
                    Some(inline.range.clone()),
                    Some(positions),
                )
            } else if crate::forge::stdlib::names_standard(Path::new(&src)) {
                // A child named by its library name (`sce:std/...`) is a standard
                // statechart: its text is the one this generator embeds, so it is
                // never looked up beside the parent, and it is carried in memory as
                // an in-line child is, under the same synthesised name, so every
                // backend generates it beside its parent as it generates one written
                // in `<content>`. Its imports resolve inside the library. It has no
                // place in the parent's text (`inline_child_range` stays empty), so
                // a lowering that rewrites an in-line child where it stands lowers it
                // instead as a document of its own named by `src`, and a refusal
                // raised against it stays in its own coordinates, under its library
                // name.
                let synth_name = synthesised_child_name(&model.name, &field_suffix);
                // Placed where the name the library does not hold begins: the
                // `src` value (SCE_ERROR_CONTRACT.md §2.2).
                let at = elem.document().place_at(
                    elem.attribute_node("src")
                        .map_or(elem.range().start, |attribute| {
                            attribute.range_value().start
                        }),
                );
                let text = standard_document_text(&src, source_name, Some(at.row), Some(at.col))?;
                let standard_child =
                    SCXMLParser::new().parse_standard_as(text, &src, &synth_name)?;
                (
                    format!("#{synth_name}"),
                    synth_name,
                    Some(Box::new(standard_child)),
                    Some(text.to_string()),
                    None,
                    None,
                )
            } else if !src.is_empty() {
                let child_name = ScxmlInvokeInfo::file_child_name(&src);
                (src.clone(), child_name, None, None, None, None)
            } else {
                (src.clone(), String::new(), None, None, None, None)
            };

            let Traceability {
                req: invoke_req,
                provenance: invoke_provenance,
                unresolved: invoke_unresolved,
            } = read_traceability(elem, || format!("<invoke id=\"{invoke_id}\">"), source_name)?;
            let mut scxml_info = ScxmlInvokeInfo {
                common: InvokeSessionCommon {
                    base: InvokeBase {
                        // Stamped by the caller (ADR 0057 §9).
                        presence: None,
                        requires: None,
                        source_location: source_location_of(elem, source_name),
                        invoke_id,
                        id_generated,
                        field_suffix,
                        state_name: state_id.to_string(),
                        params: static_params,
                        idlocation,
                        req: invoke_req,
                        provenance: invoke_provenance,
                        unresolved: invoke_unresolved,
                    },
                    child_name: resolved_child_name,
                    autoforward,
                    ..Default::default()
                },
                finalize_content,
                finalize_actions,
                src: resolved_src,
                namelist,
                inline_child: inline_child_model,
                inline_child_xml: inline_child_source_xml,
                inline_child_range,
                inline_child_positions,
                // A child written in `<content>` is started from it, whatever
                // `src` says; one named by `src` keeps where its name was written.
                src_spelling: if has_inline_scxml {
                    None
                } else {
                    AttributeSpelling::of(elem, None, "src")
                },
                remote_mesh_target: None,
                remote_mesh_transport: None,
            };

            // Populate child-side metadata (script-engine flag, datamodel
            // variable list). For inline children the model is already
            // parsed in-memory; external (`src=`) children are read from
            // disk, found as a candidate is ([`locate_child_document`]). A
            // child read from disk that does not parse refuses this
            // document, as an in-line one does, with the `src` that names it
            // as the site it was reached from.
            if let Some(inline_model) = scxml_info.inline_child.as_deref() {
                populate_child_metadata_from_model(inline_model, base_dir, &mut scxml_info.common);
            } else if let (true, Some(written)) = (
                base_dir.is_some() || !self.candidate_roots.is_empty(),
                scxml_info.child_document_path(),
            ) {
                let found = locate_child_document(&self.candidate_roots, base_dir, &written);
                let named_at = ChildReference::of(
                    elem,
                    scxml_info.src_spelling.as_ref(),
                    &scxml_info.src,
                    source_name,
                );
                self.parse_child_metadata(found.as_deref(), &named_at, &mut scxml_info.common)?;
                // Read for its interface as a candidate is, so it is an input
                // of this document's output as a candidate is: a recorded read
                // (ADR 0094 section 1, rule 4), which a depfile declares, an
                // action key (ADR 0097, `--reads`) holds and an input closure
                // must hold.
                if let Some(found) = found {
                    self.preprocessor_deps
                        .push(crate::confine::canonicalize(&found).unwrap_or(found));
                }
            }

            return Ok(Some(Invoke::Scxml(scxml_info)));
        }

        // §scxml-6.4.1: a `type` naming no processor this platform
        // implements. The spec defines the case — "MUST place
        // error.execution in the internal event queue" — so the document
        // is valid SCXML with defined meaning, not an author error the
        // compiler may reject. Carrying it as a typed variant is what
        // makes the backends emit that raise; the earlier `Ok(None)` here
        // dropped the `<invoke>` from the model outright, so AOT produced
        // no observable at all where the Interpreter produced one.
        //
        // `typeexpr` resolves the type at runtime, so a document carrying
        // one cannot be classified statically and is left alone.
        if !scxml_type && elem.attribute("typeexpr").is_none() {
            let Traceability {
                req: invoke_req,
                provenance: invoke_provenance,
                unresolved: invoke_unresolved,
            } = read_traceability(elem, || format!("<invoke id=\"{invoke_id}\">"), source_name)?;
            // §scxml-6.4.1: an `idlocation` with no `id` asks for a generated
            // id of the form `stateid.platformid`, written to that location,
            // and that id is the invocation's `_event.invokeid`. For an invoke
            // the host runs it is also the id the host is handed and the one
            // `done.invoke.<id>` names, so it is decided here, once, rather
            // than at run time: the auto-id is already unique within the
            // session, and prefixing the state gives the form the clause
            // asks for. The SCXML child path is unchanged: it generates its
            // id per instance at entry (`entry_exit_actions.jinja2`).
            let invoke_id = if elem.attribute("id").is_none() && !idlocation.is_empty() {
                let generated = format!("{state_id}.{invoke_id}");
                if !self.invoke_ids_seen.insert(generated.clone()) {
                    return Err(crate::forge::parser::located(
                        elem,
                        source_name,
                        crate::forge::error::ValidationError::DuplicateId {
                            kind: crate::forge::model::ForgeKind::Statechart,
                            what: "<invoke id>".into(),
                            id: generated,
                        },
                    ));
                }
                generated
            } else {
                invoke_id
            };
            return Ok(Some(Invoke::Unsupported(UnsupportedInvokeInfo {
                base: InvokeBase {
                    // Stamped by the caller (ADR 0057 §9).
                    presence: None,
                    requires: None,
                    source_location: source_location_of(elem, source_name),
                    invoke_id,
                    id_generated,
                    field_suffix,
                    state_name: state_id.to_string(),
                    // Delivered to a host that RUNS the type (§scxml-6.4.1);
                    // inert for one nobody declared, where it is carried
                    // so the AST export reports what the author wrote.
                    params: static_params,
                    idlocation,
                    req: invoke_req,
                    provenance: invoke_provenance,
                    unresolved: invoke_unresolved,
                },
                invoke_type,
                // Verbatim, not resolved: nothing this platform implements
                // is being started, so there is no file to find. A host
                // that RUNS the type is the one that reads it, and what a
                // src means is that processor's business (§scxml-6.4.1).
                src: elem.attribute("src").unwrap_or("").to_string(),
                // The rest of what §scxml-6.4.1 lets the document say about
                // the invocation, read as the other arms read them. Dropped
                // here until 2026-09-25, so a host that ran the type got the
                // `src` and the literal params and nothing else.
                srcexpr_spelling: AttributeSpelling::of(elem, None, "srcexpr"),
                srcexpr,
                namelist,
                content: content_text,
                contentexpr,
                contentexpr_spelling,
                // Decided after the parse, by the build's `--host-invoker`
                // declaration: the parser answers what the DOCUMENT says,
                // and whether this platform can run the type is not in the
                // document.
                host_served: false,
                request_schema: typed.request,
                result_schema: typed.result,
                request_schema_at: typed.request_at,
                result_schema_at: typed.result_at,
                answer_schema: typed.answer,
                answer_schema_at: typed.answer_at,
                entry_schema: typed.entry,
                entry_schema_at: typed.entry_at,
                form_schema: typed.form,
                form_schema_at: typed.form_at,
                payload_schema: typed.payload,
                payload_schema_at: typed.payload_at,
                journal: (typed.journal_stream_at.is_some() || typed.journal_entries_at.is_some())
                    .then(|| {
                        Box::new(crate::forge::journal::JournalReadInvoke {
                            stream: typed.journal_stream,
                            observed: typed.journal_observed,
                            stream_at: typed.journal_stream_at,
                            entries: typed.journal_entries,
                            entries_at: typed.journal_entries_at,
                            ..crate::forge::journal::JournalReadInvoke::default()
                        })
                    }),
                seam_call: seam_call.map(Box::new),
                link_dial: link_dial.map(Box::new),
                // What lowering fills in, for a document that has it lowered.
                ..UnsupportedInvokeInfo::default()
            })));
        }

        // A supported type that resolves to no child at all — `<invoke
        // type="scxml">` with neither `src`, inline `<content>`, `srcexpr`
        // nor `contentexpr`. §scxml-6.4.1 requires one of them, so this is
        // a malformed `<invoke>` rather than an unsupported processor. It
        // stays a silent skip here; making it loud is a separate axis from
        // the type-support boundary above and needs its own diagnostic.
        Ok(None)
    }

    // ── parse_mesh_rpc_invoke attribute bundle ──
    //
    // Pre-parsed `<invoke type="sce:mesh-rpc">` attributes grouped into
    // a single argument so the call doesn't trip clippy's 7-arg ceiling
    // — these five fields are extracted together by the caller from
    // distinct XML attribute paths (`id`, generated `_N` suffix,
    // `src`, `srcexpr`, `idlocation`) and stay together as the
    // identifying tuple for the invoke through validation.

    /// SCE Mesh §9.5: parse an `<invoke type="sce:mesh-rpc">` element.
    ///
    /// Enforces the reserved-`_mesh_*` `<param>` rules at parse time
    /// (missing required, duplicate, unknown prefix, invalid deadline)
    /// and strips the reserved names from the payload passed to the
    /// envelope. All four rule variants surface as the same
    /// [`crate::forge::error::ValidationError::MeshRpcReservedParam`] variant — the repair
    /// surface is uniform ("rename or retype your `<param>`"), and a
    /// single `DiagnosticCode` keeps the wire catalog tight.
    fn parse_mesh_rpc_invoke(
        &mut self,
        elem: &roxmltree::Node,
        state_id: &str,
        source_name: &str,
        attrs: MeshRpcInvokeAttrs,
    ) -> Result<MeshRpcInvokeInfo, crate::forge::error::Located<crate::forge::error::ForgeError>>
    {
        use crate::forge::error::ValidationError;
        let MeshRpcInvokeAttrs {
            invoke_id,
            id_generated,
            field_suffix,
            src,
            srcexpr,
            idlocation,
        } = attrs;

        // Placed where the refusal's `actual` begins (SCE_ERROR_CONTRACT.md §2.2).
        let locate = |err: ValidationError| crate::forge::parser::located(elem, source_name, err);

        // SCE Mesh §9.5 exactly-one rule: `src` and `srcexpr` are
        // mutually exclusive on `<invoke type="sce:mesh-rpc">`. Both
        // absent or both present is a build-time hard error. The
        // validation runs *before* constructing [`MeshRpcTarget`] so the
        // sum type is only built on well-formed inputs — its two
        // variants map 1:1 to the surviving cases.
        let src_present = !src.is_empty();
        let srcexpr_present = !srcexpr.is_empty();
        if !src_present && !srcexpr_present {
            return Err(locate(ValidationError::MeshRpcMissingTarget));
        }
        if src_present && srcexpr_present {
            return Err(locate(ValidationError::MeshRpcDuplicateTarget));
        }
        let target = if src_present {
            crate::model::MeshRpcTarget::Src { src }
        } else {
            // SCE Mesh §9.5 runtime target resolution — the `srcexpr`
            // entry block emitted by codegen calls `evaluateExpression`.
            // [`NeedsScriptEngineCause::MeshRpcSrcExpr`] is derived
            // post-parse by [`crate::script_engine_analyzer`] when the
            // invoke's [`MeshRpcTarget::SrcExpr`] variant is chosen here.
            crate::model::MeshRpcTarget::SrcExpr { srcexpr }
        };

        // First pass: scan every `<param>` to detect reserved-name
        // violations and extract `_mesh_event` / `_mesh_deadline_ms`.
        // Only after all four rules pass do we construct the final
        // struct, so author errors report before the downstream
        // payload is assembled.
        let mut mesh_event: Option<String> = None;
        let mut mesh_event_count = 0usize;
        let mut deadline_ms: Option<u64> = None;
        let mut deadline_count = 0usize;
        let mut payload_params: Vec<Param> = Vec::new();

        for param in scxml_children(elem, "param") {
            check_param_attributes(&param, source_name)?;
            let name = param.attribute("name").unwrap_or("").to_string();
            let expr = param.attribute("expr").unwrap_or("").to_string();
            let location = param.attribute("location").unwrap_or("").to_string();

            if name == "_mesh_event" {
                mesh_event_count += 1;
                // Rule 1: exactly-one. Even the first duplicate fires
                // eagerly so the diagnostic pinpoints the second
                // occurrence rather than waiting for the end of the
                // loop to count and lose the document order signal.
                if mesh_event_count > 1 {
                    return Err(locate(ValidationError::MeshRpcReservedParam {
                        param: "_mesh_event".into(),
                        detail: "<param name=\"_mesh_event\"> must appear exactly once".into(),
                    }));
                }
                // The literal's value, its escapes read; an expression that is
                // not one literal is kept as written.
                mesh_event =
                    Some(static_string_literal(&expr).unwrap_or_else(|| expr.trim().to_string()));
            } else if name == "_mesh_deadline_ms"
                || name == crate::host_processor_analyzer::HOST_INVOKE_DEADLINE_PARAM
            {
                // `_sce_deadline_ms` is the name a host-run `<invoke>` gives its
                // deadline, accepted here as an alias so one document spells a
                // deadline one way whichever invoke type it names. Either
                // spelling counts toward the one deadline an invoke may have:
                // two would be two answers to one question.
                deadline_count += 1;
                if deadline_count > 1 {
                    return Err(locate(ValidationError::MeshRpcReservedParam {
                        param: name.clone(),
                        detail: format!(
                            "a deadline may be given once — `_mesh_deadline_ms` or its alias `{}`",
                            crate::host_processor_analyzer::HOST_INVOKE_DEADLINE_PARAM
                        ),
                    }));
                }
                // §9.5: the deadline is a whole number of milliseconds. The
                // literal may be quoted (`expr="'50'"`) or bare
                // (`expr="50"`); either is read by the deadline grammar every
                // runtime shares, so this build accepts exactly what a host
                // invoke's runtime would.
                let raw = static_string_literal(&expr).unwrap_or_else(|| expr.trim().to_string());
                match crate::host_processor_analyzer::parse_deadline_ms(&raw) {
                    Some(v) => deadline_ms = Some(v),
                    None => {
                        return Err(locate(ValidationError::MeshRpcReservedParam {
                            param: name.clone(),
                            detail: format!("value '{raw}' is not a whole number of milliseconds"),
                        }));
                    }
                }
            } else if name.starts_with("_mesh_") {
                return Err(locate(ValidationError::MeshRpcReservedParam {
                    param: name.clone(),
                    detail: "unknown _mesh_* name is reserved for future envelope metadata".into(),
                }));
            } else {
                let literal = static_string_literal(&expr);
                payload_params.push(Param {
                    name,
                    name_spelling: AttributeSpelling::of(&param, None, "name"),
                    expr: expr.clone(),
                    expr_spelling: AttributeSpelling::of(&param, None, "expr"),
                    location,
                    location_spelling: AttributeSpelling::of(&param, None, "location"),
                    is_static_literal: literal.is_some(),
                    static_value: literal.unwrap_or_default(),
                    envelope_metadata: false,
                    source_location: source_location_of(&param, source_name),
                    ..Param::default()
                });
            }
        }

        let mesh_event = mesh_event.ok_or_else(|| {
            locate(ValidationError::MeshRpcReservedParam {
                param: "_mesh_event".into(),
                detail: "required <param name=\"_mesh_event\"> is missing".into(),
            })
        })?;

        let Traceability {
            req: invoke_req,
            provenance: invoke_provenance,
            unresolved: invoke_unresolved,
        } = read_traceability(elem, || format!("<invoke id=\"{invoke_id}\">"), source_name)?;
        Ok(MeshRpcInvokeInfo {
            base: InvokeBase {
                // Stamped by the caller (ADR 0057 §9).
                presence: None,
                requires: None,
                source_location: source_location_of(elem, source_name),
                invoke_id,
                id_generated,
                field_suffix,
                state_name: state_id.to_string(),
                params: payload_params,
                idlocation,
                req: invoke_req,
                provenance: invoke_provenance,
                unresolved: invoke_unresolved,
            },
            target,
            mesh_event,
            deadline_ms,
            srcexpr_spelling: AttributeSpelling::of(elem, None, "srcexpr"),
            ..Default::default()
        })
    }

    fn parse_donedata(
        &mut self,
        elem: &roxmltree::Node,
        source_name: &str,
    ) -> Result<DoneData, crate::forge::error::Located<crate::forge::error::ForgeError>> {
        let mut dd = DoneData::default();

        // §scxml-5.7: Parse <param> elements.
        // [`NeedsScriptEngineCause::DonedataParam`] is derived post-parse
        // by [`crate::script_engine_analyzer`] from `DoneData.params`.
        for child in scxml_children(elem, "param") {
            check_param_attributes(&child, source_name)?;
            dd.params.push(DoneDataParam {
                name: child.attribute("name").unwrap_or("").to_string(),
                expr: child.attribute("expr").map(|s| s.to_string()),
                location: child.attribute("location").map(|s| s.to_string()),
                source_location: source_location_of(&child, source_name),
                expr_spelling: AttributeSpelling::of(&child, None, "expr"),
                location_spelling: AttributeSpelling::of(&child, None, "location"),
                ..Default::default()
            });
        }

        // §scxml-5.5 + 5.6 + §scxml-B-2-6:
        //   - `<content expr="X"/>` → Expression (MUST be evaluated against
        //     the datamodel at runtime — script engine required).
        //   - `<content>text</content>` → InlineText, under every data model,
        //     which takes the one reading inline content has
        //     (`inline_content::inline_content_reading`): under ECMAScript an
        //     expression if it is one (`21` yields number 21, `'foo'` yields
        //     string "foo", which W3C tests 529 and 294 require), and
        //     otherwise the XML as written or the string. Emitting it as an
        //     Expression instead made the second reading unreachable —
        //     `<content>inline payload</content>` lowered to an expression
        //     that could only raise. Under the "null" datamodel, which has no
        //     expressions, the text is the XML as written or the
        //     space-normalized string, finished at build time with no script
        //     engine: the reading a `<send>`'s content takes there, and no
        //     second, verbatim one.
        //   - Omitted → None.
        //
        // The children are read by `inline_data_value`, the one reading
        // `<data>` and `<assign>` take: element children serialise, anything
        // else is the text. Until 2026-09-24 this read the text alone, so a
        // `<content>` holding only XML (`<result code="7">finished</result>`)
        // arrived as no content — the done event carried nothing, with exit
        // 0 and no diagnostic — while the interpreter passed the XML on.
        if let Some(content_elem) = scxml_child(elem, "content") {
            dd.content_location = source_location_of(&content_elem, source_name);
            dd.content_spelling = AttributeSpelling::of(&content_elem, None, "expr");
            if let Some(expr) = content_elem.attribute("expr") {
                dd.content = crate::model::DoneDataContent::Expression(expr.to_string());
            } else {
                let value = inline_data_value(&content_elem);
                let trimmed = value.trim();
                if !trimmed.is_empty() {
                    dd.content_text_spelling = AttributeSpelling::of_character_data(&content_elem);
                    dd.content = crate::model::DoneDataContent::InlineText(trimmed.to_string());
                }
            }
        }

        Ok(dd)
    }

    // ── Feature detection ────────────────────────────────

    fn detect_features(&mut self, model: &mut SCXMLModel) {
        for state in model.states.values() {
            if state.is_parallel {
                model.has_parallel_states = true;
            }
            if state.parent.is_some() {
                model.has_hierarchy = true;
            }
            // Note: `uses_in_predicate` is already set during
            // `parse_transition` via `check_expression_needs`; no redundant
            // re-check here. `needs_script_engine` is derived post-parse
            // by [`crate::script_engine_analyzer`].
            // W3C SCXML: detect _event.* usage in guard conditions (transitions + if/elseif)
            for trans in &state.transitions {
                if trans.cond.contains("_event.") {
                    model.has_event_metadata = true;
                }
            }
        }
        // Every block of executable content, the content of an `<initial>`
        // and of a `<history>`'s default transition included.
        if model
            .content_blocks()
            .iter()
            .any(|block| actions_contain_event_metadata(block.actions()))
        {
            model.has_event_metadata = true;
        }
    }

    fn resolve_deep_initial(&self, model: &mut SCXMLModel) {
        if model.initial.is_empty() {
            return;
        }
        // §scxml-3.13: Check for space-separated parallel initial states
        let initial_states: Vec<&str> = model.initial.split_whitespace().collect();
        if initial_states.len() > 1 {
            // Multiple initial states (parallel entry) — verify all exist
            if initial_states.iter().all(|s| model.states.contains_key(*s)) {
                return; // Keep space-separated format
            }
            // Fallback: treat as single state
        }
        // Single initial state — resolve to leaf by following initial chain
        let mut current = initial_states[0].to_string();
        // As many steps as [`SCXMLModel::resolve_to_leaf`] takes, for its reason.
        for _ in 0..model.states.len() {
            let state = match model.states.get(&current) {
                Some(s) => s,
                None => break,
            };
            if !state.initial.is_empty() && model.states.contains_key(&state.initial) {
                current = state.initial.clone();
            } else {
                break;
            }
        }
        // §scxml-3.6: Update model.initial to the resolved leaf state
        model.initial = current;
    }

    fn apply_parallel_initial_overrides(&self, model: &mut SCXMLModel) {
        // §scxml-3.6 / §scxml-3.13: Multi-target initial declarations enter every
        // listed descendant simultaneously. Walk up from each target
        // through all ancestors up to (but not crossing) the multi-target
        // origin state, overriding each compound ancestor's `initial` to
        // the child on the path so a consumer that follows `initial`
        // routes to the path leaf rather than the doc-order default.
        // Skip parallel ancestors (they enter every region automatically).
        // Two scopes covered:
        //   - Root `<scxml initial="A B">` (origin = the document root).
        //   - Nested `<state initial="A B">` (origin = that state). cpp
        //     handles the nested case via `enterDeepInitialTargets_*` +
        //     `StateEntryHelper::enterDeepTargets`, which builds an entry
        //     chain per target. C11 collapses both scopes to per-ancestor
        //     `initial` overrides so the existing chain walk-up reaches
        //     every leaf without a multi-target dispatch helper.
        let mut overrides: Vec<(String, String)> = Vec::new();
        let collect = |targets: &[String],
                       stop_at: Option<&str>,
                       out: &mut Vec<(String, String)>| {
            for state_id in targets {
                if !model.states.contains_key(state_id) {
                    continue;
                }
                let mut current = state_id.clone();
                loop {
                    let parent_id = match model.states.get(&current).and_then(|s| s.parent.clone())
                    {
                        Some(p) if model.states.contains_key(&p) => p,
                        _ => break,
                    };
                    if Some(parent_id.as_str()) == stop_at {
                        break;
                    }
                    let is_parallel = model.states.get(&parent_id).is_some_and(|s| s.is_parallel);
                    if !is_parallel {
                        out.push((parent_id.clone(), current.clone()));
                    }
                    current = parent_id;
                }
            }
        };

        // Root-scope multi-target.
        let root_targets: Vec<String> = if model.initial.is_empty() {
            Vec::new()
        } else {
            let parts: Vec<String> = model.initial.split_whitespace().map(String::from).collect();
            if parts.len() > 1 {
                parts
            } else {
                Vec::new()
            }
        };
        if !root_targets.is_empty() {
            collect(&root_targets, None, &mut overrides);
        }

        // Nested-scope multi-target — every state whose own `initial` lists
        // more than one target. Snapshot ids first so we can iterate while
        // mutating later.
        let nested_origins: Vec<(String, Vec<String>)> = model
            .states
            .iter()
            .filter_map(|(id, s)| {
                let parts: Vec<String> = s.initial.split_whitespace().map(String::from).collect();
                if parts.len() > 1 && parts.iter().all(|t| model.states.contains_key(t)) {
                    Some((id.clone(), parts))
                } else {
                    None
                }
            })
            .collect();
        for (origin_id, targets) in &nested_origins {
            collect(targets, Some(origin_id.as_str()), &mut overrides);
        }

        // Apply collected overrides. A path child takes precedence — the
        // first override wins per ancestor (root-scope first, nested
        // afterwards), preserving the path determined by the outer
        // multi-target. Conflicts inside one scope can't arise because
        // each path through a parallel ancestor enters its own region.
        let mut applied: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for (parent_id, child_id) in overrides {
            if applied.contains(&parent_id) {
                continue;
            }
            if let Some(parent) = model.states.get_mut(&parent_id) {
                parent.initial = child_id;
            }
            applied.insert(parent_id);
        }

        // After overrides, collapse model.initial to the first state of a
        // root-scope multi-target so the chain entry helper has a single
        // leaf to start from (sibling regions enter via parallel
        // expansion).
        if !root_targets.is_empty() {
            model.initial = root_targets[0].clone();
        }
    }

    fn resolve_history_targets(&self, model: &mut SCXMLModel) {
        // §scxml-3.11: Resolve history default targets to leaf states
        let mut history_leaf_targets: BTreeMap<String, String> = BTreeMap::new();
        for (history_id, history_info) in &model.history_states {
            let default_target = &history_info.default_target;
            let leaf = model.resolve_to_leaf(default_target);
            history_leaf_targets.insert(history_id.clone(), leaf);
        }

        let history_defaults = model.history_default_targets.clone();
        for state in model.states.values_mut() {
            // Resolve initial that points to history state
            if !state.initial.is_empty() {
                if let Some(default_target) = history_defaults.get(&state.initial) {
                    let history_id = state.initial.clone();
                    state.initial_history_id = history_id.clone();
                    state.initial_history_default_target = default_target.clone();
                    state.initial = default_target.clone();
                }
            }
            // Resolve transition targets that point to history states
            for trans in &mut state.transitions {
                if !trans.target.is_empty() {
                    if let Some(default_target) = history_defaults.get(&trans.target) {
                        trans.history_target = Some(trans.target.clone());
                        // §scxml-3.11: Resolved leaf target for the Kotlin backend
                        trans.history_leaf_target =
                            history_leaf_targets.get(&trans.target).cloned();
                        trans.target = default_target.clone();
                    }
                }
            }
        }
    }

    /// Every state's children in document order, and every `<parallel>`'s
    /// regions — which are exactly its children.
    ///
    /// `states` is keyed by id, so a walk over it answers in id order: the
    /// regions used to come out alphabetically, and every backend entering a
    /// `<parallel>` region by region entered them in that order rather than
    /// the document's.
    fn compute_children(&self, model: &mut SCXMLModel) {
        // §scxml-D-getChildStates: a state's children, ranked by the
        // document-order index `assign_document_order` gave each element.
        let mut ranked: BTreeMap<String, Vec<(u32, String)>> = BTreeMap::new();
        for (id, state) in &model.states {
            if let Some(parent) = &state.parent {
                ranked
                    .entry(parent.clone())
                    .or_default()
                    .push((state.document_order, id.clone()));
            }
        }
        for (parent, mut children) in ranked {
            children.sort();
            if let Some(state) = model.states.get_mut(&parent) {
                state.children = children.into_iter().map(|(_, id)| id).collect();
            }
        }
        for (id, state) in &model.states {
            if state.is_parallel {
                model
                    .parallel_regions
                    .insert(id.clone(), state.children.clone());
            }
        }
    }

    fn detect_transition_actions(&self, model: &mut SCXMLModel) {
        for state in model.states.values() {
            for trans in &state.transitions {
                if !trans.actions.is_empty() {
                    model.has_transition_actions = true;
                    return;
                }
            }
        }
    }

    fn detect_entry_exit_actions(&self, model: &mut SCXMLModel) {
        for state in model.states.values() {
            if !model.has_entry_actions
                && (!state.on_entry_blocks.is_empty()
                    || state.has_scxml_invoke()
                    || state.has_hybrid_invoke()
                    || state.has_mesh_rpc_invoke()
                    || state.has_unsupported_invoke()
                    || !state.datamodel.is_empty()
                    || !state.initial_transition_actions.is_empty()
                    || !state.initial_history_id.is_empty()
                    || (state.is_final && (state.donedata.is_some() || state.parent.is_some())))
            {
                model.has_entry_actions = true;
            }
            if !model.has_exit_actions
                && (!state.on_exit_blocks.is_empty()
                    || state.has_scxml_invoke()
                    || state.has_hybrid_invoke()
                    || state.has_mesh_rpc_invoke()
                    // §scxml-6.4.1: the pending entry must be cancellable
                    // when the state exits before the macrostep ends.
                    || state.has_unsupported_invoke())
            {
                model.has_exit_actions = true;
            }
            if model.has_entry_actions && model.has_exit_actions {
                break;
            }
        }
    }

    fn detect_hierarchy(&self, model: &mut SCXMLModel) {
        model.has_hierarchy = model.states.values().any(|s| s.parent.is_some());
    }

    /// Register the `done.state.*` events the generated machines raise.
    ///
    /// Two producers, not one. A compound state raises
    /// `done.state.<id>` when a `<final>` child is entered — that is the
    /// direct-parent rule. A `<parallel>` raises `done.state.<id>` when
    /// *every* region has reached a final, and a parallel owns no `<final>`
    /// of its own: its finals sit one level down, inside the regions. Walking
    /// only to the direct parent therefore never reaches it.
    ///
    /// It stayed invisible because the event was still *raised*: the C++ and
    /// C11 emitters raise `Done_state_<parallel>` at the same site they raise
    /// the region's, so the generated code referenced an enumerator this
    /// function never declared and did not compile. `check` reported the
    /// document acceptable for every backend, because acceptance is decided
    /// before anything is compiled.
    ///
    /// The grandparent condition here is deliberately the emitters' own —
    /// `entry_exit_actions.jinja2` guards its raise on
    /// `states[state.parent].parent and states[...].is_parallel`. A rule that
    /// merely resembled it would drift; this one is the same rule.
    fn add_done_state_events(&self, model: &mut SCXMLModel) {
        let parent_ids_with_finals: Vec<String> = model
            .states
            .values()
            .filter(|s| s.is_final)
            .filter_map(|s| s.parent.clone())
            .collect();
        let mut event_names: Vec<String> = Vec::new();
        for parent_id in parent_ids_with_finals {
            event_names.push(format!("done.state.{parent_id}"));
            let enclosing_parallel = model
                .states
                .get(&parent_id)
                .and_then(|region| region.parent.as_ref())
                .filter(|id| model.states.get(*id).is_some_and(|s| s.is_parallel));
            if let Some(parallel_id) = enclosing_parallel {
                event_names.push(format!("done.state.{parallel_id}"));
            }
        }
        for event_name in event_names {
            model.events.insert(event_name);
        }
    }

    /// §scxml-6.4: Only add done.invoke.{id} events if transitions actually reference them.
    /// Matches Python _set_invoke_event_flags() behavior.
    fn set_invoke_event_flags(&self, model: &mut SCXMLModel) {
        // Build set of done.invoke.* events actually used in transitions
        let mut used_done_invoke_events = std::collections::BTreeSet::new();
        for state in model.states.values() {
            for trans in &state.transitions {
                if trans.event.starts_with("done.invoke.") {
                    used_done_invoke_events.insert(trans.event.clone());
                }
            }
        }

        // Set the use_specific_event flag on every Scxml/Hybrid invoke whose
        // id shows up in a `done.invoke.<id>` transition. The matching
        // specific event is also added to the model's event set so the
        // generated Event enum exposes it. `state.invokes` is the single
        // owner — no model-level mirror to keep in sync.
        let mut specific_events_to_add: Vec<String> = Vec::new();
        for state in model.states.values_mut() {
            for invoke in state.invokes.iter_mut() {
                let common: &mut InvokeSessionCommon = match invoke {
                    Invoke::Scxml(i) => &mut i.common,
                    Invoke::Hybrid(i) => &mut i.common,
                    // Neither owns an SCXML child session, so neither has
                    // an `InvokeSessionCommon` to enrich.
                    Invoke::MeshRpc(_) | Invoke::Unsupported(_) => continue,
                };
                if common.invoke_id.is_empty() {
                    continue;
                }
                let specific = format!("done.invoke.{}", common.invoke_id);
                common.use_specific_event = used_done_invoke_events.contains(&specific);
                if common.use_specific_event {
                    specific_events_to_add.push(specific);
                }
            }
        }
        for ev in specific_events_to_add {
            model.events.insert(ev);
        }
    }

    /// §scxml-6.2: Collect events from child state machines that send to parent (#_parent).
    /// Auto-adds child-to-parent events to parent Event enum for compile-time type safety.
    /// Also stamps `InvokeSessionCommon::child_has_send_to_parent` per invoke so
    /// codegen can gate the parent_sm / parent_dispatch wiring at child spawn time
    /// (§scxml-6.4 — required for test226/240/241/243/244/245/276).
    ///
    /// Inline `<content>` children are walked in-memory from
    /// [`ScxmlInvokeInfo::inline_child`]; external `src="…"` children are
    /// re-parsed from disk, found where the parse that read their metadata found
    /// them ([`locate_child_document`]): in an input root first, then under
    /// `base_dir`, at the path `src` writes, and failing both as the copy a run
    /// staged beside the document. So a document staged away from
    /// its children (a build copies it into its output tree and names the
    /// directory it came from as the input root) starts a child that addresses
    /// its parent as one that does, as the document read in place starts it.
    /// WASM (`base_dir == None`, no input root) still resolves inline children
    /// fully — only external `src=` invokes are silently skipped there.
    fn collect_child_to_parent_events(&self, model: &mut SCXMLModel, base_dir: Option<&Path>) {
        if !model.has_scxml_invoke() {
            return;
        }
        let mut parsed_children: std::collections::HashSet<String> =
            std::collections::HashSet::new();
        let mut child_send_to_parent: std::collections::HashMap<String, bool> =
            std::collections::HashMap::new();

        // Snapshot ScxmlInvokeInfo (clone) so the parent model can be
        // mutated below (events insertion + per-invoke flag stamping)
        // without borrow conflicts. The cloned `inline_child` Box is the
        // structurally identical child model — no re-parse required.
        let invokes: Vec<ScxmlInvokeInfo> = model
            .states
            .values()
            .flat_map(|s| s.iter_scxml_invokes().cloned())
            .collect();
        for si in &invokes {
            if si.child_name.is_empty() || parsed_children.contains(&si.child_name) {
                continue;
            }
            parsed_children.insert(si.child_name.clone());

            // Inline children carry their parsed model on the invoke; external
            // children load from disk on demand. `owned_external` keeps
            // the disk-parsed model alive long enough for the `&SCXMLModel`
            // borrow used by the walker below.
            let owned_external;
            let child_model_ref: &SCXMLModel = if let Some(inline) = si.inline_child.as_deref() {
                inline
            } else {
                // The document as `src` writes it, directory and all, with the
                // stem it writes: the machine name (`child_name`) spells that
                // stem as an identifier and names no file.
                let Some(written) = si.child_document_path() else {
                    continue;
                };
                // Else the copy a run staged beside this document, which lies
                // there under its file name alone whatever directory `src`
                // names (`sce-codegen generate` stages each child so).
                let staged = || {
                    let beside = base_dir?.join(written.file_name()?);
                    crate::confine::exists(&beside).then_some(beside)
                };
                let Some(child_scxml_path) =
                    locate_child_document(&self.candidate_roots, base_dir, &written)
                        .or_else(staged)
                else {
                    continue;
                };
                match SCXMLParser::new().parse_file(&child_scxml_path.to_string_lossy()) {
                    Ok(m) => {
                        owned_external = m;
                        &owned_external
                    }
                    Err(_) => continue,
                }
            };

            // Scan child for <send target="#_parent" event="xxx"> actions
            let mut child_parent_events = std::collections::BTreeSet::new();
            for block in child_model_ref.content_blocks() {
                collect_parent_send_events(block.actions(), &mut child_parent_events);
            }

            // §scxml-6.4: the parent wires the link whenever the child may
            // use it — the child's own predicate, so the entry point the
            // parent calls is the one the child emits. The event set alone
            // misses an `eventexpr` or a `targetexpr` send.
            child_send_to_parent.insert(si.child_name.clone(), child_model_ref.may_address_parent);

            // Add collected events to parent's event set
            for event in child_parent_events {
                model.events.insert(event);
            }
        }

        // §scxml-6.4: stamp child_has_send_to_parent on every Scxml/Hybrid
        // invoke so codegen knows to wire parent_sm / parent_dispatch before
        // child spawn. Hybrid mirrors the same flag because the spawned child
        // is a regular SCXML session whose parent-routing surface is identical.
        for state in model.states.values_mut() {
            for invoke in state.invokes.iter_mut() {
                let common = match invoke {
                    Invoke::Scxml(i) => &mut i.common,
                    Invoke::Hybrid(i) => &mut i.common,
                    // No child session spawns, so there is no
                    // parent-routing surface to mirror.
                    Invoke::MeshRpc(_) | Invoke::Unsupported(_) => continue,
                };
                if let Some(&has) = child_send_to_parent.get(&common.child_name) {
                    common.child_has_send_to_parent = has;
                }
            }
        }
    }

    fn parse_initial_children(&self, model: &mut SCXMLModel) {
        // §scxml-3.6: Parse initial attribute into list of children for ALL states
        for state in model.states.values_mut() {
            if !state.initial.is_empty() {
                state.initial_children =
                    state.initial.split_whitespace().map(String::from).collect();
            }
        }
    }

    // ── Named Context (sce:context) ─────────────────────────

    /// Parse <sce:context> elements for Named Context declarations.
    fn parse_sce_contexts(
        &self,
        root: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::error::{Located, ValidationError};
        use crate::forge::model::SCE_NAMESPACE;
        for child in root.children().filter(|n| n.is_element()) {
            let is_sce_context = child.tag_name().namespace() == Some(SCE_NAMESPACE)
                && child.tag_name().name() == "context";
            if !is_sce_context {
                continue;
            }
            let ctx_id = child
                .attribute("id")
                .ok_or_else(|| {
                    Located::new(
                        ValidationError::MissingAttribute {
                            element: "<sce:context>".to_string(),
                            attr: "id".to_string(),
                        }
                        .into(),
                        source_name,
                        None,
                        None,
                    )
                })?
                .to_string();
            if model.context_object_ids.contains(&ctx_id) {
                return Err(Located::new(
                    ValidationError::DuplicateContextObject { id: ctx_id }.into(),
                    source_name,
                    None,
                    None,
                ));
            }
            let ctx_id_lower = ctx_id.to_ascii_lowercase();
            if RESERVED_CONTEXT_IDS.iter().any(|&r| r == ctx_id_lower) {
                return Err(Located::new(
                    ValidationError::ReservedContextId {
                        id: ctx_id,
                        reserved: RESERVED_CONTEXT_IDS,
                    }
                    .into(),
                    source_name,
                    None,
                    None,
                ));
            }
            let cpp_type = child
                .attribute(("urn:sce:cpp", "type"))
                .unwrap_or("")
                .to_string();
            let cpp_include = child
                .attribute(("urn:sce:cpp", "include"))
                .unwrap_or("")
                .to_string();
            let kt_type = child
                .attribute(("urn:sce:kotlin", "type"))
                .unwrap_or("")
                .to_string();
            model.context_objects.push(ContextObject {
                id: ctx_id.clone(),
                cpp_type,
                cpp_include,
                kt_type,
            });
            model.context_object_ids.insert(ctx_id);
        }
        Ok(())
    }

    /// Collect every top-level
    /// `<sce:driver href="..."/>` element on the SCXML root. Each
    /// declaration is captured in document order with its source
    /// position so codegen can `#include` the resolved path into the
    /// C11 `*_sm.c` and so a missing `href` surfaces
    /// `validation/missing-attribute` (via [`ValidationError::
    /// MissingAttribute`]) before downstream stages.
    ///
    /// `href` resolution against `deploy.yaml`'s `platform.driver_root`
    /// happens later at compile-model time — this method only stores
    /// the verbatim author-written string. Strays under non-root
    /// elements are ignored by design: the SCXML root content model
    /// is `xs:any namespace="##any" lax`, mirroring the W3C
    /// extension-element convention, so the parser walks only root
    /// children.
    fn parse_sce_drivers(
        &self,
        root: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::error::{SourceLocation, ValidationError};
        use crate::forge::model::SCE_NAMESPACE;
        use crate::model::DriverRef;
        let mut document_order: u32 = 0;
        for child in root.children().filter(|n| n.is_element()) {
            let is_sce_driver = child.tag_name().namespace() == Some(SCE_NAMESPACE)
                && child.tag_name().name() == "driver";
            if !is_sce_driver {
                continue;
            }
            let href = child.attribute("href").ok_or_else(|| {
                crate::forge::parser::located(
                    &child,
                    source_name,
                    ValidationError::MissingAttribute {
                        element: "<sce:driver>".to_string(),
                        attr: "href".to_string(),
                    },
                )
            })?;
            let pos = child.document().place_at(child.range().start);
            let source_location = Some(SourceLocation {
                file: artifact_label(source_name),
                line: Some(pos.row),
                col: Some(pos.col),
            });
            model.driver_refs.push(DriverRef {
                href: href.to_string(),
                resolved_path: None,
                document_order,
                source_location,
            });
            document_order = document_order.saturating_add(1);
        }
        Ok(())
    }

    /// Listener-role declaration parsing — collect every top-level
    /// `<sce:session-role kind="..."/>` element on the SCXML root.
    /// Each declaration nominates one
    /// [`crate::model::SessionRoleKind`] variant; the orchestrator
    /// (`crate::resolve_listener_links`) joins these against
    /// deploy.yaml `LinkConfig.role` declarations.
    ///
    /// Parse-time guarantees:
    /// - `kind` attribute is required (missing fires
    ///   `validation/missing-attribute` via [`ValidationError::
    ///   MissingAttribute`]).
    /// - `kind` value is in the v1 closed set
    ///   ([`SessionRoleKind::all_wire_names`]); anything else fires
    ///   [`crate::forge::error::ValidationError::ScxmlUnknownSessionRoleKind`] with the
    ///   vocabulary list as `expected`.
    /// - The same kind declared twice on one document fires
    ///   [`crate::forge::error::ValidationError::ScxmlDuplicateSessionRoleDeclaration`].
    ///   Set semantics — multiple distinct kinds are permitted
    ///   (forward-compat for an initiator-side v2 entry alongside
    ///   accept-side; v1 has only one variant so the parse path is
    ///   exercised but the multi-kind case has no codegen consumer).
    ///
    /// Strays under non-root elements are ignored by design (same
    /// rationale as `parse_sce_drivers`); the SCXML root
    /// content model is `xs:any namespace="##any" lax`.
    fn parse_sce_session_roles(
        &self,
        root: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::error::ValidationError;
        use crate::forge::model::SCE_NAMESPACE;
        use crate::model::SessionRoleKind;
        for child in root.children().filter(|n| n.is_element()) {
            let is_sce_session_role = child.tag_name().namespace() == Some(SCE_NAMESPACE)
                && child.tag_name().name() == "session-role";
            if !is_sce_session_role {
                continue;
            }
            // Placed where the refusal's `actual` begins (SCE_ERROR_CONTRACT.md §2.2).
            let refused =
                |err: ValidationError| crate::forge::parser::located(&child, source_name, err);
            let raw_kind = child.attribute("kind").ok_or_else(|| {
                refused(ValidationError::MissingAttribute {
                    element: "<sce:session-role>".to_string(),
                    attr: "kind".to_string(),
                })
            })?;
            let kind = SessionRoleKind::parse(raw_kind).ok_or_else(|| {
                refused(ValidationError::ScxmlUnknownSessionRoleKind {
                    kind: raw_kind.to_string(),
                    allowed: SessionRoleKind::all_wire_names()
                        .iter()
                        .map(|s| s.to_string())
                        .collect(),
                })
            })?;
            if !model.declared_session_roles.insert(kind) {
                return Err(refused(
                    ValidationError::ScxmlDuplicateSessionRoleDeclaration {
                        kind: kind.as_str().to_string(),
                    },
                ));
            }
        }
        Ok(())
    }

    /// Every top-level `<sce:host-handle>` on the SCXML root, in document
    /// order (docs/adr/0111, D3): the kinds of handle the host holds of what
    /// the machine keeps for it.
    ///
    /// Parse-time guarantees:
    /// - `kind`, `capacity` and `released` are present
    ///   ([`crate::forge::error::ValidationError::MissingAttribute`]);
    /// - `kind` is an identifier, since the door's operations on the kind's
    ///   table and the datamodel type `handle:<kind>` are spelled with it, and
    ///   `capacity` is a positive `u32`
    ///   ([`crate::forge::error::ValidationError::AttributeRuleViolated`]);
    /// - no two declarations name one kind
    ///   ([`crate::forge::error::ValidationError::DuplicateId`]);
    /// - each `scope` names a declared kind, and following the scopes from
    ///   any kind never comes back to a kind already passed, so they form a
    ///   tree ([`crate::forge::error::ValidationError::HostHandleScope`]);
    /// - the document declares `datamodel="sce-static"`, where a handle's
    ///   index and its ends are typed values
    ///   ([`ScxmlSemanticError::StaticDatamodelRule`]);
    /// - no event ends two kinds, and a kind's `released` is not its own
    ///   `delivery-ended`, so an end event names the kind and the way its
    ///   handle ended ([`crate::forge::error::ValidationError::HostHandleType`]).
    ///
    /// Each end event is one of the machine's events, and the records its
    /// data is of are imported (`derive_host_handle_imports`).
    ///
    /// As with `<sce:driver>`, a stray under a non-root element is not read.
    fn parse_sce_host_handles(
        &self,
        root: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::error::ValidationError;
        use crate::forge::model::{ForgeKind, SCE_NAMESPACE};
        use crate::model::HostHandleKind;
        const ELEMENT: &str = "<sce:host-handle>";
        let mut elements = Vec::new();
        for child in root.children().filter(|n| n.is_element()) {
            let is_sce_host_handle = child.tag_name().namespace() == Some(SCE_NAMESPACE)
                && child.tag_name().name() == "host-handle";
            if !is_sce_host_handle {
                continue;
            }
            // Placed where the refusal's `actual` begins (SCE_ERROR_CONTRACT.md §2.2).
            let refused =
                |err: ValidationError| crate::forge::parser::located(&child, source_name, err);
            if model.datamodel != Datamodel::SceStatic {
                return Err(crate::forge::parser::located(
                    &child,
                    source_name,
                    ScxmlSemanticError::StaticDatamodelRule {
                        construct: ELEMENT.to_string(),
                        datamodel: model.datamodel.as_str().to_string(),
                        rule: "a host handle's index is a value of the record \
                               sce:std/collection/slot_index.scxml and its ends are events \
                               of the record sce:std/host/handle_end.scxml, so its kinds are \
                               declared where every value has a type: under \
                               datamodel=\"sce-static\""
                            .to_string(),
                        state: String::new(),
                        observed: Some("host-handle".to_string()),
                    },
                ));
            }
            let required = |attr: &str| {
                child.attribute(attr).ok_or_else(|| {
                    refused(ValidationError::MissingAttribute {
                        element: ELEMENT.to_string(),
                        attr: attr.to_string(),
                    })
                })
            };
            let kind = required("kind")?;
            if !is_host_handle_kind_name(kind) {
                return Err(refused(ValidationError::AttributeRuleViolated {
                    element: ELEMENT.to_string(),
                    attr: "kind".to_string(),
                    value: kind.to_string(),
                    rule: "an identifier: a letter, then letters, digits or '_'".to_string(),
                }));
            }
            let raw_capacity = required("capacity")?;
            let capacity = match raw_capacity.parse::<u32>() {
                Ok(n) if n > 0 => n,
                _ => {
                    return Err(refused(ValidationError::AttributeRuleViolated {
                        element: ELEMENT.to_string(),
                        attr: "capacity".to_string(),
                        value: raw_capacity.to_string(),
                        rule: "positive u32".to_string(),
                    }))
                }
            };
            let released = required("released")?;
            if model.host_handles.iter().any(|h| h.kind == kind) {
                return Err(refused(ValidationError::DuplicateId {
                    kind: ForgeKind::Statechart,
                    what: "host-handle kind".to_string(),
                    id: kind.to_string(),
                }));
            }
            let declared = HostHandleKind {
                kind: kind.to_string(),
                capacity,
                scope: child.attribute("scope").map(str::to_string),
                released: released.to_string(),
                delivery_ended: child.attribute("delivery-ended").map(str::to_string),
                source_location: source_location_of(&child, source_name),
            };
            // An end event names the kind whose handle ended and how: the
            // machine's door posts it for that kind's table alone, and the
            // machine tells a release from the end of a delivery by it.
            let end_refused = |written: &str, detail: String| {
                refused(ValidationError::HostHandleType {
                    construct: format!("<sce:host-handle kind=\"{kind}\">"),
                    written: written.to_string(),
                    detail,
                })
            };
            if declared.delivery_ended.as_deref() == Some(released) {
                return Err(end_refused(
                    released,
                    "released and delivery-ended name one event, and the machine tells the \
                     release of a handle from the end of its delivery by the event"
                        .to_string(),
                ));
            }
            for end in declared.end_events() {
                if let Some(other) = model
                    .host_handles
                    .iter()
                    .find(|other| other.end_events().any(|e| e == end))
                {
                    return Err(end_refused(
                        end,
                        format!(
                            "the event already ends a handle of the kind {}, and an end event \
                             names the one kind whose handle it ends",
                            other.kind
                        ),
                    ));
                }
            }
            model.host_handles.push(declared);
            elements.push(child);
        }
        for (handle, element) in model.host_handles.iter().zip(&elements) {
            let Some(scope) = handle.scope.as_deref() else {
                continue;
            };
            if let Some(detail) = host_handle_scope_refusal(&model.host_handles, handle) {
                return Err(crate::forge::parser::located(
                    element,
                    source_name,
                    ValidationError::HostHandleScope {
                        kind: handle.kind.clone(),
                        scope: scope.to_string(),
                        detail,
                    },
                ));
            }
        }
        // The door posts each end into the machine's queue, so each is an
        // event of the machine whether or not a transition takes it.
        let ends: Vec<String> = model
            .host_handles
            .iter()
            .flat_map(|kind| kind.end_events().map(str::to_string))
            .collect();
        model.events.extend(ends);
        crate::forge::host_handle::derive_imports(model);
        Ok(())
    }

    /// Read every top-level `<sce:graph id nodes edges tail head [weight]
    /// [symmetric]>` on the document root into `model.graphs`, in document
    /// order (docs/adr/0165, D1).
    ///
    /// A graph holds no value: it names the relation the build reads off two
    /// of the document's map or set variables, `nodes` and `edges`, by the
    /// expressions `tail`, `head` and `weight` over an entry of `edges`.
    /// What each names and holds is judged with the rest of the typed scope
    /// ([`crate::forge::static_datamodel`]); the reader refuses a graph
    /// outside `datamodel="sce-static"`, where no variable is a map, one that
    /// leaves out what the relation is read by, and one whose `id` is no
    /// identifier.
    ///
    /// As with `<sce:host-handle>`, a stray under a non-root element is not
    /// read.
    fn parse_sce_graphs(
        &self,
        root: &roxmltree::Node,
        model: &mut SCXMLModel,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::graph::GRAPH_ELEMENT;
        const ELEMENT: &str = "<sce:graph>";
        for child in crate::forge::parser::sce_children(root, GRAPH_ELEMENT) {
            if model.datamodel != Datamodel::SceStatic {
                return Err(crate::forge::parser::located(
                    &child,
                    source_name,
                    ScxmlSemanticError::StaticDatamodelRule {
                        construct: ELEMENT.to_string(),
                        datamodel: model.datamodel.as_str().to_string(),
                        rule: "a graph is a relation over two map or set variables, which \
                               exist only under datamodel=\"sce-static\""
                            .to_string(),
                        state: String::new(),
                        observed: Some(GRAPH_ELEMENT.to_string()),
                    },
                ));
            }
            let declared = crate::forge::graph::read_decl(&child, source_name)?;
            model.graphs.push(declared);
        }
        Ok(())
    }

    /// Validate that cpp:/kt: code referencing objects has <sce:context> declarations, wherever the
    /// document runs it.
    fn validate_context_usage(
        &self,
        model: &SCXMLModel,
        source_name: &str,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        use crate::forge::error::{Located, ValidationError};
        let missing_context = |site: &str, detail: String| {
            Located::new(
                ValidationError::MissingContext {
                    site: site.to_string(),
                    detail,
                }
                .into(),
                source_name,
                None,
                None,
            )
        };
        if !model.context_object_ids.is_empty() {
            return Ok(());
        }
        static RE_OBJ: LazyLock<regex::Regex> =
            LazyLock::new(|| regex::Regex::new(r"\b([a-zA-Z_][a-zA-Z0-9_]*)\s*\.").unwrap());
        let re_obj = &*RE_OBJ;
        // A native condition, of a `<transition>`, an `<if>` or an `<elseif>`.
        let of_condition = |is_cpp: bool, cond_cpp: &str, is_kt: bool, cond_kt: &str| {
            let (site, code) = match (is_cpp, is_kt) {
                (true, _) => ("cpp: condition", cond_cpp),
                (false, true) => ("kt: condition", cond_kt),
                (false, false) => return None,
            };
            re_obj.is_match(code).then(|| {
                missing_context(
                    site,
                    format!("'{code}' references objects but no <sce:context> declarations found"),
                )
            })
        };
        for state in model.states.values() {
            for trans in &state.transitions {
                if let Some(refused) = of_condition(
                    trans.is_cpp_condition,
                    &trans.cond_cpp,
                    trans.is_kt_condition,
                    &trans.cond_kt,
                ) {
                    return Err(refused);
                }
            }
        }
        // Every action the document runs, at whatever depth of an `<if>` or a
        // `<foreach>`: a generated machine writes the native code of each. A
        // `<finalize>` is none of them, being script a machine runs in its
        // engine, and one that holds a native block is refused by that element
        // ([`finalize_script`]).
        let mut refused = None;
        crate::host_processor_analyzer::walk_model_actions(model, &mut |_state, action| {
            if refused.is_some() {
                return;
            }
            let native = match (action.is_cpp_function, action.is_kt_function) {
                (true, _) => Some("<cpp>"),
                (false, true) => Some("<kt>"),
                (false, false) => None,
            };
            refused = native
                .filter(|_| re_obj.is_match(&action.content))
                .map(|site| {
                    missing_context(
                        site,
                        "action references objects but no <sce:context> declarations found"
                            .to_string(),
                    )
                })
                .or_else(|| {
                    of_condition(
                        action.is_cpp_condition,
                        &action.cond_cpp,
                        action.is_kt_condition,
                        &action.cond_kt,
                    )
                })
                .or_else(|| {
                    action.branch_conditions().find_map(|branch| {
                        of_condition(
                            branch.is_cpp_condition,
                            &branch.cond_cpp,
                            branch.is_kt_condition,
                            &branch.cond_kt,
                        )
                    })
                });
        });
        match refused {
            Some(refused) => Err(refused),
            None => Ok(()),
        }
    }
}

// ── Helper functions ────────────────────────────────

/// Whether a static `<send target>` names a destination only the running
/// session can find — so that a send to it may raise `error.communication`.
///
/// §scxml-C-1 + 6.4: `#_scxml_<sessionid>` names a session, which is this
/// one or none this processor can reach, and `#_<invokeid>` names an
/// invocation, which may not exist or may not be running. The bare
/// `#_scxml_` names this session's own queue (test 190) and `#_internal`
/// the same session's internal queue; neither of those two can miss.
///
/// ⚠ `#_parent` CAN miss, and treating it as reserved-and-therefore-reachable
/// was the defect: a session started by a host rather than by an `<invoke>`
/// has no parent, and C.1 then asks for `error.communication` like any other
/// target that cannot be reached. With the event absent from the model the
/// generated engines had nothing to raise, and dropped the send without a
/// word.
///
/// A published location, `sce://scxml/<id>`, is the other spelling of a
/// session's address, and misses as `#_scxml_<id>` does; one whose id is empty
/// or is not UTF-8 names no session at all.
fn static_target_may_be_unreachable(target: &str) -> bool {
    if target.starts_with("sce://scxml/") {
        return true;
    }
    let Some(name) = target.strip_prefix("#_") else {
        return false;
    };
    !matches!(name, "internal" | "scxml_")
}

/// Whether a static `<send target>` names a session by its id that may be one
/// other than the sender, as `static_target_may_be_unreachable` reads it:
/// `#_scxml_<id>` with an id, or a published location. The bare `#_scxml_`
/// names the sender alone.
fn static_target_may_name_another_session(target: &str) -> bool {
    target.starts_with("sce://scxml/")
        || target
            .strip_prefix("#_scxml_")
            .is_some_and(|id| !id.is_empty())
}

/// Recursively check if any if/elseif conditions within actions reference _event.*.
fn actions_contain_event_metadata(actions: &[Action]) -> bool {
    for action in actions {
        if action.action_type == "if" {
            if action.cond.contains("_event.") {
                return true;
            }
            if actions_contain_event_metadata(&action.then_actions) {
                return true;
            }
            for branch in &action.elseif_branches {
                if branch.cond.contains("_event.") {
                    return true;
                }
                if actions_contain_event_metadata(&branch.actions) {
                    return true;
                }
            }
            if actions_contain_event_metadata(&action.else_actions) {
                return true;
            }
        } else if action.action_type == "foreach" && actions_contain_event_metadata(&action.actions)
        {
            return true;
        }
    }
    false
}

// ── Named Context transforms ────────────────────────

/// Transform C++ code: replace declared context IDs with pointer dereference.
/// e.g., "hardware.powerOff()" → "this->hardware_->powerOff()"
fn transform_cpp_code_with_named_contexts(
    code: &str,
    declared_ids: &std::collections::BTreeSet<String>,
) -> String {
    let (code_with_placeholders, literals) = protect_context_strings(code);
    let mut result = code_with_placeholders;
    // Build single alternation regex for all context IDs (typically 2-3 IDs)
    let alternatives: Vec<String> = declared_ids.iter().map(|id| regex::escape(id)).collect();
    if !alternatives.is_empty() {
        let pattern = regex::Regex::new(&format!(r"\b({})\s*\.", alternatives.join("|"))).unwrap();
        result = pattern
            .replace_all(&result, |caps: &regex::Captures| {
                format!("this->{}_->", &caps[1])
            })
            .to_string();
    }
    restore_context_strings(&result, &literals)
}

/// Transform Kotlin code: replace declared context IDs with camelCase.
/// e.g., "my_hardware.powerOff()" → "myHardware.powerOff()"
fn transform_kt_code_with_named_contexts(
    code: &str,
    declared_ids: &std::collections::BTreeSet<String>,
) -> String {
    let (code_with_placeholders, literals) = protect_context_strings(code);
    let mut result = code_with_placeholders;
    // Build mapping of ids that need renaming, then single alternation regex
    let renames: Vec<(String, String)> = declared_ids
        .iter()
        .map(|id| (id.clone(), id_to_camel_case(id)))
        .filter(|(id, camel)| id != camel)
        .collect();
    if !renames.is_empty() {
        let alternatives: Vec<String> = renames.iter().map(|(id, _)| regex::escape(id)).collect();
        let pattern = regex::Regex::new(&format!(r"\b({})\b", alternatives.join("|"))).unwrap();
        result = pattern
            .replace_all(&result, |caps: &regex::Captures| {
                let matched = &caps[1];
                renames
                    .iter()
                    .find(|(id, _)| id == matched)
                    .map_or_else(|| matched.to_string(), |(_, camel)| camel.clone())
            })
            .to_string();
    }
    restore_context_strings(&result, &literals)
}

/// Convert snake_case/kebab-case identifier to camelCase (delegates to letter_case::to_camel_case).
fn id_to_camel_case(name: &str) -> String {
    crate::letter_case::to_camel_case(name.to_string())
}

/// Protect string literals in Named Context code transforms.
/// Distinct from the ECMAScript path, which no longer protects literals at
/// all: `crate::ecmascript` tokenizes the source, so a string is a token
/// rather than a region a later textual pass has to be kept out of.
fn protect_context_strings(code: &str) -> (String, Vec<String>) {
    static RE_STRING: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r#""(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'"#).unwrap());
    let mut literals = Vec::new();
    let result = RE_STRING.replace_all(code, |caps: &regex::Captures| {
        let idx = literals.len();
        literals.push(caps[0].to_string());
        format!("__STRING_PLACEHOLDER_{idx}__")
    });
    (result.to_string(), literals)
}

/// Restore string literals from Named Context placeholders.
fn restore_context_strings(code: &str, literals: &[String]) -> String {
    let mut result = code.to_string();
    for (i, literal) in literals.iter().enumerate() {
        let placeholder = format!("__STRING_PLACEHOLDER_{i}__");
        result = result.replace(&placeholder, literal);
    }
    result
}

/// §scxml-6.5.2: the executable content an EMPTY `<finalize>` stands for.
///
/// The clause spells the behaviour as content rather than as a rule: "for
/// each item in the 'namelist' attribute and each such `<param>` element, the
/// Processor MUST update the corresponding location as if by `<assign>` with
/// any return value that has a name that matches the 'namelist' item or the
/// 'name' of the `<param>` element". Writing that content here is what lets
/// the seven channels keep one `<finalize>` execution path: none of them needs
/// to learn a second rule, and the update lands at exactly the point the
/// clause requires — "right before the event is pulled off the external event
/// queue" — because that is where a `<finalize>` body already runs.
///
/// "With ANY return value that has a name that matches" is a condition, not an
/// unconditional write: an event that carries no such name must leave the
/// location alone, so each assignment is guarded. Without the guard an event
/// from the child that mentions nothing would blank the parent's data model,
/// which is the opposite of what the clause is for.
///
/// A `<param>` contributes only when it carries `location` — that is the
/// clause's own wording ("`<param>` children containing 'location'
/// attributes") — and the name it matches on is the param's `name`, which may
/// differ from the location it writes.
///
/// Returns the empty string when there is nothing to update, which keeps an
/// empty `<finalize>` on a plain `<invoke>` exactly as inert as the clause
/// leaves it.
fn synthesize_automatic_finalize(namelist: &str, params: &[Param]) -> String {
    let mut lines: Vec<String> = Vec::new();

    for item in namelist.split_whitespace() {
        lines.push(format!(
            "if (_event.data && _event.data.{item} !== undefined) {{ {item} = _event.data.{item}; }}"
        ));
    }
    for param in params {
        if param.location.is_empty() || param.name.is_empty() {
            continue;
        }
        let (name, location) = (&param.name, &param.location);
        lines.push(format!(
            "if (_event.data && _event.data.{name} !== undefined) {{ {location} = _event.data.{name}; }}"
        ));
    }

    lines.join("\n")
}

/// The executable content an empty `<finalize>` stands for: an `<assign>` of
/// each name of `namelist` and each `<param>`'s `location` from the value of
/// that name in the child's event, the update [`synthesize_automatic_finalize`]
/// writes as script text, each read as always run, which raises no less than
/// one that runs only where the event carries the name.
fn automatic_finalize_actions(namelist: &str, params: &[Param]) -> Vec<Action> {
    let assign = |location: &str, name: &str| Action {
        action_type: "assign".to_string(),
        location: location.to_string(),
        expr: format!("_event.data.{name}"),
        ..Action::default()
    };
    namelist
        .split_whitespace()
        .map(|item| assign(item, item))
        .chain(
            params
                .iter()
                .filter(|param| !param.location.is_empty() && !param.name.is_empty())
                .map(|param| assign(&param.location, &param.name)),
        )
        .collect()
}

/// §scxml-6.5: the script a generated machine runs for a `<finalize>` body,
/// written from the body's executable content as the parser read it.
///
/// A generated machine runs a `<finalize>` as one script in its script engine,
/// with `_event` bound to the event the child sent, before it selects on that
/// event ([`ScxmlInvokeInfo::finalize_content`]). A script can say on its own
/// what an `<assign>` of an `expr`, a `<script>`, a `<log>` and an
/// `<if>`/`<elseif>`/`<else>` over them say, and this writes those. Any other
/// element has no statement in it: a `<raise>`, a `<send>` or a `<cancel>`
/// acts on a queue the engine does not reach from a script, a `<foreach>`
/// iterates by rules of its own, an `<assign>` of in-line content gives a
/// value no expression spells, and a native `<script>` block is host code. The
/// first such element, in document order and a nested one included, is the
/// answer instead of a script, so nothing the body says is left out of the
/// script quietly: a backend that runs the script refuses the body by that
/// element.
///
/// Statements are joined by one space; a `<log>` label is written as a string
/// literal, so a quote in it is text.
pub fn finalize_script(actions: &[Action]) -> Result<String, &Action> {
    let mut statements = Vec::new();
    for action in actions {
        match action.action_type.as_str() {
            "assign" if !action.location.is_empty() && !action.expr.is_empty() => {
                statements.push(format!("{} = {};", action.location, action.expr));
            }
            "script" if !action.is_cpp_function && !action.is_kt_function => {
                if !action.content.is_empty() {
                    statements.push(action.content.clone());
                }
            }
            "log" => {
                let label = (!action.label.is_empty()).then(|| {
                    let prefix = if action.expr.is_empty() {
                        action.label.clone()
                    } else {
                        format!("{}: ", action.label)
                    };
                    serde_json::Value::from(prefix).to_string()
                });
                match (label, action.expr.is_empty()) {
                    (Some(label), true) => statements.push(format!("console.log({label});")),
                    (Some(label), false) => {
                        statements.push(format!("console.log({label} + {});", action.expr));
                    }
                    (None, false) => statements.push(format!("console.log({});", action.expr)),
                    // A `<log/>` with neither says nothing.
                    (None, true) => {}
                }
            }
            "if" if !action.cond.is_empty() => {
                statements.push(format!(
                    "if ({}) {{ {} }}",
                    action.cond,
                    finalize_script(&action.then_actions)?
                ));
                for branch in &action.elseif_branches {
                    if branch.cond.is_empty() {
                        return Err(action);
                    }
                    statements.push(format!(
                        "else if ({}) {{ {} }}",
                        branch.cond,
                        finalize_script(&branch.actions)?
                    ));
                }
                if !action.else_actions.is_empty() {
                    statements.push(format!(
                        "else {{ {} }}",
                        finalize_script(&action.else_actions)?
                    ));
                }
            }
            _ => return Err(action),
        }
    }
    Ok(statements.join(" "))
}

fn local_name(node: &roxmltree::Node) -> String {
    node.tag_name().name().to_string()
}

/// Whether `node` is one of SCXML's state elements — named so, and in the
/// SCXML namespace. An element of another vocabulary that shares the name is
/// not a state: taken for one, a foreign first child became the default
/// initial state (§scxml-3.6) of a document that has no state by that id,
/// and the document was refused (measured 2026-09-24).
pub(crate) fn is_scxml_state_element(node: &roxmltree::Node) -> bool {
    is_scxml_ns(node) && STATE_ELEMENT_TAGS.contains(&node.tag_name().name())
}

/// True when `node`'s namespace is the W3C SCXML namespace.
///
/// §scxml-3.5 requires every SCXML document to declare the
/// namespace on the root, and `xsd_validator::validate_or_skip`
/// (run on every input at `parse_impl` boundary) rejects documents
/// that omit the declaration before this predicate is ever consulted.
/// A `None` namespace at this point therefore signals a foreign-NS
/// element inside an otherwise-valid SCXML document, not a malformed
/// root — strict `Some(SCXML_NAMESPACE)` is correct.
fn is_scxml_ns(node: &roxmltree::Node<'_, '_>) -> bool {
    node.tag_name().namespace() == Some(crate::model::SCXML_NAMESPACE)
}

/// Find SCXML-namespaced children with a given local name.
///
/// Filters by both local name AND namespace — a foreign-namespace
/// element whose local name collides with a W3C element (e.g.
/// `<framework:onentry>`) is correctly skipped. Lenient on missing
/// namespace via [`is_scxml_ns`].
fn scxml_children<'a, 'input: 'a>(
    parent: &roxmltree::Node<'a, 'input>,
    tag: &'a str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'input>> + 'a {
    parent
        .children()
        .filter(move |c| c.is_element() && c.tag_name().name() == tag && is_scxml_ns(c))
}

/// The element names that carry a state in the model, in the order the
/// spec lists them. Shared by the document-order pre-pass and the
/// per-name parse loops so the two cannot drift apart.
const STATE_ELEMENT_TAGS: &[&str] = &["state", "final", "parallel"];

/// SCXML-namespaced children matching ANY of the given local names, in
/// document order.
///
/// Calling [`scxml_children`] once per name and chaining the results
/// groups siblings by element name, which is not document order for a
/// mixed set. See [`SCXMLParser::assign_document_order`] for why that
/// distinction is observable.
fn scxml_children_any_of<'a, 'input: 'a>(
    parent: &roxmltree::Node<'a, 'input>,
    tags: &'a [&'a str],
) -> impl Iterator<Item = roxmltree::Node<'a, 'input>> + 'a {
    parent
        .children()
        .filter(move |c| c.is_element() && is_scxml_ns(c) && tags.contains(&c.tag_name().name()))
}

/// Where the transitions, `<onentry>` and `<onexit>` blocks and block actions
/// of `model`, the parse of `variant`, stand in `source`, the document it was
/// derived from (ADR 0057 §2). `None` when either text does not read, which a
/// parse has already refused.
///
/// The derivation writes a removed element as spaces and keeps every line
/// break, and a column counts characters, so a node of the variant starts at
/// the row and column where it starts in the document: that position is the
/// node's identity across the two. A transition's position is the index of the
/// document's element at that position among its state's `<transition>`
/// children. A block's is its index among the state's blocks of its kind that
/// hold an action, since the parser keeps no block that holds none, and an
/// action's its index among its block's children that are actions
/// ([`is_executable_content`]), each counted in the document.
fn document_positions(
    source: &str,
    variant: &str,
    model: &SCXMLModel,
) -> Option<crate::model::DocumentPositions> {
    type Position = (u32, u32);
    let start = |node: &roxmltree::Node| -> Position {
        let pos = node.document().place_at(node.range().start);
        (pos.row, pos.col)
    };
    let written = crate::nesting::document(source).ok()?;
    let derived = crate::nesting::document(variant).ok()?;
    let actions_of = |block: &roxmltree::Node| -> Vec<Position> {
        block
            .children()
            .filter(is_executable_content)
            .map(|child| start(&child))
            .collect()
    };
    // The blocks of `tag` the parser keeps, each with its actions.
    let blocks_of = |parent: &roxmltree::Node, tag: &str| -> Vec<(Position, Vec<Position>)> {
        scxml_children(parent, tag)
            .map(|block| (start(&block), actions_of(&block)))
            .filter(|(_, actions)| !actions.is_empty())
            .collect()
    };
    let elements_at = |doc: &'_ roxmltree::Document<'_>| -> BTreeMap<Position, roxmltree::NodeId> {
        doc.descendants()
            .filter(|node| {
                node.is_element()
                    && is_scxml_ns(node)
                    && matches!(node.tag_name().name(), "state" | "parallel" | "final")
            })
            .map(|node| (start(&node), node.id()))
            .collect()
    };
    let written_states = elements_at(&written);
    let derived_states = elements_at(&derived);
    let index_among = |siblings: &[Position], at: Position| -> usize {
        siblings
            .iter()
            .position(|sibling| *sibling == at)
            .expect("a node of the variant starts where a sibling of the document does")
    };
    let mut positions = crate::model::DocumentPositions::default();
    for (id, state) in &model.states {
        let Some(at) = state
            .source_location
            .as_ref()
            .and_then(|loc| Some((loc.line?, loc.col?)))
        else {
            continue;
        };
        let (Some(&in_document), Some(&in_variant)) =
            (written_states.get(&at), derived_states.get(&at))
        else {
            continue;
        };
        let in_document = written
            .get_node(in_document)
            .expect("an id of the document's own tree");
        let in_variant = derived
            .get_node(in_variant)
            .expect("an id of the variant's own tree");
        let transitions: Vec<Position> = scxml_children(&in_document, "transition")
            .map(|node| start(&node))
            .collect();
        positions.transitions.insert(
            id.clone(),
            state
                .transitions
                .iter()
                .map(|transition| {
                    let loc = transition
                        .source_location
                        .as_ref()
                        .expect("a parsed transition has its position");
                    index_among(&transitions, (loc.line.unwrap_or(0), loc.col.unwrap_or(0)))
                })
                .collect(),
        );
        for (tag, blocks, into) in [
            ("onentry", &state.on_entry_blocks, &mut positions.on_entry),
            ("onexit", &state.on_exit_blocks, &mut positions.on_exit),
        ] {
            let written_blocks = blocks_of(&in_document, tag);
            let written_starts: Vec<Position> = written_blocks.iter().map(|(at, _)| *at).collect();
            let derived_blocks = blocks_of(&in_variant, tag);
            assert_eq!(
                derived_blocks.len(),
                blocks.len(),
                "a state's blocks are the `<{tag}>` children of its element that hold an action"
            );
            let block_positions = derived_blocks
                .iter()
                .zip(blocks)
                .map(|((block_at, _), actions)| {
                    let block = index_among(&written_starts, *block_at);
                    let of_the_document = &written_blocks[block].1;
                    crate::model::BlockPositions {
                        block,
                        actions: actions
                            .iter()
                            .map(|action| {
                                let loc = action
                                    .source_location
                                    .as_ref()
                                    .expect("a parsed action has its position");
                                index_among(
                                    of_the_document,
                                    (loc.line.unwrap_or(0), loc.col.unwrap_or(0)),
                                )
                            })
                            .collect(),
                    }
                })
                .collect();
            into.insert(id.clone(), block_positions);
        }
    }
    Some(positions)
}

/// The SCE elements the reader of executable content takes as actions, beside
/// every element of the SCXML namespace.
const SCE_EXECUTABLE_CONTENT: [&str; 16] = [
    "action",
    "append",
    "breadth-first",
    "call",
    "clear",
    "handle-end",
    "lift",
    "link-close",
    "print",
    "prune",
    "put",
    "reach",
    "remove",
    "render",
    "shortest-paths",
    "topological-order",
];

/// A statement over a graph, `node`, read as the statement `search`
/// (docs/adr/0165, D3): its `graph`, its `roots`, and each result of the
/// statement it names ([`crate::forge::graph::read_statement`]), under
/// `datamodel="sce-static"` alone.
fn read_graph_statement(
    search: crate::forge::graph::Search,
    node: &roxmltree::Node,
    model: &SCXMLModel,
    source_name: &str,
) -> Result<
    crate::model::GraphStatement,
    crate::forge::error::Located<crate::forge::error::ForgeError>,
> {
    if model.datamodel != Datamodel::SceStatic {
        return Err(crate::forge::parser::located(
            node,
            source_name,
            ScxmlSemanticError::StaticDatamodelRule {
                construct: search.written().to_string(),
                datamodel: model.datamodel.as_str().to_string(),
                rule: "a graph is a relation over two map or set variables, and so the \
                       statements that read one exist only under datamodel=\"sce-static\""
                    .to_string(),
                state: owning_state(node),
                observed: Some(search.element().to_string()),
            },
        ));
    }
    crate::forge::graph::read_statement(search, node, source_name)
}

/// The statements of docs/SCE_TEST_PROFILE.md §4.4 a test component's
/// executable content takes beside [`SCE_EXECUTABLE_CONTENT`], and no other
/// statechart's does.
const TEST_COMPONENT_STATEMENTS: [&str; 3] = ["setverdict", "start-timer", "stop-timer"];

/// The refusal of `node`, an element where executable content stands that is
/// none of it. `written` is its name as the document writes it, with the
/// `sce:` prefix for an SCE element, and the candidates are the closed set
/// `parse_executable_content_single` takes under `model`: the SCXML
/// elements, SCE's actions, and a test component's statements where it is one.
fn not_executable_content(
    node: &roxmltree::Node,
    written: String,
    model: &SCXMLModel,
    source_name: &str,
) -> crate::forge::error::Located<crate::forge::error::ForgeError> {
    let test_statements: &[&str] = if model.test_component.is_some() {
        &TEST_COMPONENT_STATEMENTS
    } else {
        &[]
    };
    // The SCXML elements that are executable content, in the order the
    // specification lists them. `<elseif>` and `<else>` are not among them:
    // only an `<if>` takes them, and `parse_if_action` reads them there. The
    // list is the content model's (`crate::scxml_content_model`), whose sweep
    // refuses such an element before any block is read, so this refusal names
    // the same set.
    let allowed = crate::scxml_content_model::executable_content()
        .iter()
        .cloned()
        .chain(
            SCE_EXECUTABLE_CONTENT
                .iter()
                .chain(test_statements)
                .map(|name| format!("sce:{name}")),
        )
        .collect();
    crate::forge::parser::located(
        node,
        source_name,
        crate::forge::error::ValidationError::UnexpectedChildElement {
            parent: node
                .parent_element()
                .map(|parent| format!("<{}>", parent.tag_name().name()))
                .unwrap_or_else(|| "<scxml>".to_string()),
            child: written,
            allowed,
        },
    )
}

/// Whether `node` is one of the actions of the executable content it sits in:
/// an element `parse_executable_content_single` reads into an action (or
/// refuses), rather than skips. Held to that reader by
/// `the_actions_of_a_block_are_its_executable_content`.
fn is_executable_content(node: &roxmltree::Node) -> bool {
    node.is_element()
        && (is_scxml_ns(node)
            || (node.tag_name().namespace() == Some(crate::forge::model::SCE_NAMESPACE)
                && SCE_EXECUTABLE_CONTENT.contains(&node.tag_name().name())))
}

/// Find first SCXML-namespaced child with a given local name. See
/// [`scxml_children`] for the namespace-filter contract.
fn scxml_child<'a>(
    parent: &'a roxmltree::Node<'a, 'a>,
    tag: &str,
) -> Option<roxmltree::Node<'a, 'a>> {
    parent
        .children()
        .find(|c| c.is_element() && c.tag_name().name() == tag && is_scxml_ns(c))
}

/// SCE Protocol-Synthesis RFC §synth-5-E helper: collect all `<sce:on-sample>`
/// children of a `<state>` or `<parallel>` element into the supplied
/// vector, in document order. The namespace check (`SCE_NAMESPACE`)
/// distinguishes `<sce:on-sample>` from a hypothetical W3C-namespace
/// `<on-sample>` (the latter is not an SCXML element today, but
/// future spec work may collide).
///
/// Required attributes (`link`, `event`) are recorded as authored;
/// missing values land as empty strings and are caught by the
/// downstream structural validators (`validate_on_sample_*` in
/// [`crate::scxml_semantic`]). Document order is the per-state index
/// inside `on_sample_blocks`, used as a stable diagnostic key when
/// source line numbers aren't available.
fn collect_on_sample_blocks(parent: &roxmltree::Node, out: &mut Vec<crate::model::OnSampleNode>) {
    use crate::forge::model::SCE_NAMESPACE;
    for child in parent.children() {
        if !child.is_element() {
            continue;
        }
        if child.tag_name().namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        if child.tag_name().name() != "on-sample" {
            continue;
        }
        let link = child.attribute("link").unwrap_or("").to_string();
        let event = child.attribute("event").unwrap_or("").to_string();
        // The `callback` attribute is optional. When absent, codegen
        // synthesizes a default dispatch shim (backwards-compat with
        // the link/event-only `<sce:on-sample>` shape). When present,
        // [`validate_on_sample_callback_paths`] enforces the
        // language-prefixed Rust path subset before any downstream
        // consumer sees it.
        let callback = child.attribute("callback").map(|s| s.to_string());
        let document_order = out.len() as u32;
        out.push(crate::model::OnSampleNode {
            link,
            event,
            callback,
            document_order,
        });
    }
}

/// Listener-role migration-helper —
/// fires `scxml/accept-side-states-without-role-declaration` when an
/// SCXML carries any state-id matching the canonical session-FSM
/// accept-side prefix (`Accepting` or `Accepting.*` per the trailing-
/// dot guard of `accepting_substate_present`) but has no top-level
/// `<sce:session-role kind="accept-side"/>` declaration. Repurposes
/// the predicate behaviour that was previously consumed by
/// `resolve_listener_links`'s substate-walker join; the prefix-match
/// matrix is unchanged — only the consumer flipped.
///
/// The check is parser-internal (no deploy.yaml needed) so the
/// diagnostic surfaces on any SCXML the build sees, regardless of
/// whether the document participates in a deploy listener pair.
///
/// One record for all the offending states, since one declaration
/// repairs them all: it names the first in document order, on its row,
/// and every other rides `related` as `also-refused`. `offending_ids`
/// follow the same order. ⚠ They used to follow `SCXMLModel.states`'
/// `BTreeMap` iteration, which a comment here called document order and
/// which is alphabetical.
fn validate_axis3_accept_side_state_naming(
    root: &roxmltree::Node,
    model: &crate::model::SCXMLModel,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::{Located, RelatedRole, RelatedSite, SourceLocation, ValidationError};
    use crate::model::SessionRoleKind;
    if model
        .declared_session_roles
        .contains(&SessionRoleKind::AcceptSide)
    {
        // Author claimed the role — naming is sanctioned.
        return Ok(());
    }
    let mut offending: Vec<&crate::model::State> = model
        .states
        .values()
        .filter(|state| state.id == "Accepting" || state.id.starts_with("Accepting."))
        .collect();
    offending.sort_by_key(|state| state.document_order);
    let Some((first, others)) = offending.split_first() else {
        return Ok(());
    };
    // Each state stands where its id is written (SCE_ERROR_CONTRACT.md §2.2):
    // the record's `actual` and each `also-refused` site's is the id.
    let element_of = |state: &crate::model::State| {
        root.descendants().find(|node| {
            node.is_element()
                && node.tag_name().namespace() == Some(crate::model::SCXML_NAMESPACE)
                && matches!(node.tag_name().name(), "state" | "parallel" | "final")
                && node.attribute("id") == Some(state.id.as_str())
        })
    };
    let row = |state: &crate::model::State| {
        state
            .source_location
            .as_ref()
            .map_or((None, None), |at| (at.line, at.col))
    };
    let refused = ValidationError::ScxmlAcceptSideStatesWithoutRoleDeclaration {
        offending_ids: offending.iter().map(|state| state.id.clone()).collect(),
    };
    let refusal = match element_of(first) {
        Some(node) => crate::forge::parser::located(&node, diag_label, refused),
        None => {
            let (line, col) = row(first);
            Located::new(refused.into(), diag_label, line, col)
        }
    };
    Err(others.iter().fold(refusal, |refusal, state| {
        refusal.related_to(match element_of(state) {
            Some(node) => crate::forge::parser::related_at(
                &node,
                diag_label,
                RelatedRole::AlsoRefused,
                Some(state.id.clone()),
            ),
            None => {
                let (line, col) = row(state);
                RelatedSite {
                    role: RelatedRole::AlsoRefused,
                    location: SourceLocation {
                        file: diag_label.to_string(),
                        line,
                        col,
                    },
                    actual: Some(state.id.clone()),
                }
            }
        })
    }))
}

/// SCE Protocol-Synthesis RFC §synth-5-E `<sce:on-sample>` placement validator.
/// Walks the entire document looking for `<sce:on-sample>` elements
/// whose immediate parent is **not** `<state>` or `<parallel>`. Such
/// strays are silently ignored by [`collect_on_sample_blocks`] (it
/// only inspects children of the two valid parents); without this
/// validator they would land as unrecorded SCXML noise. The
/// diagnostic carries a descriptive XML path so authors see exactly
/// which boundary was crossed.
fn validate_on_sample_placement(
    root: &roxmltree::Node,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::{Located, ValidationError};
    use crate::forge::model::SCE_NAMESPACE;
    for desc in root.document().descendants() {
        if !desc.is_element() {
            continue;
        }
        if desc.tag_name().namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        if desc.tag_name().name() != "on-sample" {
            continue;
        }
        // The parent is the element directly enclosing this node;
        // root document nodes have no parent (this branch never fires
        // for the root, but guard explicitly so the helper is safe to
        // call on any subtree).
        let parent = match desc.parent_element() {
            Some(p) => p,
            None => continue,
        };
        let parent_name = parent.tag_name().name();
        if parent_name == "state" || parent_name == "parallel" {
            continue;
        }
        // Build a descriptive path by climbing parents — each step
        // emits the local tag name. The walk stops at the document
        // root so the path stays bounded even for deeply nested trees.
        let mut chain: Vec<&str> = Vec::new();
        let mut cursor = Some(parent);
        while let Some(node) = cursor {
            chain.push(node.tag_name().name());
            cursor = node.parent_element();
        }
        chain.reverse();
        let path = if chain.is_empty() {
            "<root>".to_string()
        } else {
            chain.join(" > ")
        };
        return Err(Located::new(
            ValidationError::OnSampleInvalidParent {
                path,
                actual_parent: parent_name.to_string(),
            }
            .into(),
            diag_label,
            None,
            None,
        ));
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-E `<sce:on-sample>` uniqueness validator.
/// Each `<sce:on-sample link="X">` block must appear at most once per
/// state — duplicate registrations on the same link compete for the
/// same RX callback slot at runtime, producing undefined dispatch
/// order. The check is per-state; the same link may appear in
/// multiple distinct states (different subscriptions per state is
/// the canonical fan-out pattern).
fn validate_on_sample_uniqueness(
    model: &crate::model::SCXMLModel,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::{Located, ValidationError};
    use std::collections::BTreeSet;
    // Iterate states in deterministic order so the diagnostic surface
    // for parallel duplicate-finding matches across runs.
    let mut state_ids: Vec<&String> = model.states.keys().collect();
    state_ids.sort();
    for state_id in state_ids {
        let state = &model.states[state_id];
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for block in &state.on_sample_blocks {
            if !seen.insert(block.link.as_str()) {
                return Err(Located::new(
                    ValidationError::OnSampleLinkDuplicateInState {
                        state_id: state_id.clone(),
                        link: block.link.clone(),
                    }
                    .into(),
                    diag_label,
                    None,
                    None,
                ));
            }
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-E `<sce:on-sample>` event-name conflict
/// validator. §scxml-5.10 reserves the `error.*` and `done.*`
/// event-name families for built-in lifecycle events; an author
/// dispatching a sample-arrival event into one of these families
/// would silently crosstalk the W3C-prescribed semantics. The check
/// is conservative — the prefix match (`event` either equals
/// `error`/`done` or starts with `error.`/`done.`) covers both
/// bare-name use ("error") and dotted descendants ("error.io.foo").
fn validate_on_sample_event_names(
    model: &crate::model::SCXMLModel,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::{Located, ValidationError};
    let mut state_ids: Vec<&String> = model.states.keys().collect();
    state_ids.sort();
    for state_id in state_ids {
        let state = &model.states[state_id];
        for block in &state.on_sample_blocks {
            let event = block.event.as_str();
            let reserved_prefix = if event == "error" || event.starts_with("error.") {
                Some("error.")
            } else if event == "done" || event.starts_with("done.") {
                Some("done.")
            } else {
                None
            };
            if let Some(reserved) = reserved_prefix {
                return Err(Located::new(
                    ValidationError::OnSampleEventNameConflict {
                        event: event.to_string(),
                        reserved_prefix: reserved.to_string(),
                    }
                    .into(),
                    diag_label,
                    None,
                    None,
                ));
            }
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-E callback path validator
/// (`pool/sample-callback-signature-non-borrow`, §synth-5-E).
/// When `<sce:on-sample callback="...">` is present (an extern
/// reference), enforce the language-prefixed Rust
/// path subset before any downstream consumer ever sees the value:
///
/// ```text
/// callback ::= "rust:" segment ("::" segment)*
/// segment  ::= NCName-equivalent ("crate" | "self" | "super" | identifier)
/// ```
///
/// SCE-side detection here is path syntax; the
/// signature-shape check (borrow vs owned) flows through rustc at
/// user-crate compile time. Both shapes raise the
/// same spec-verbatim diagnostic code; today only the path-syntax arm
/// is reachable. SCE does not inspect the signature itself because
/// rustc already rejects the mismatch when the user crate compiles —
/// a second implementation here could only duplicate or drift from
/// the compiler's answer.
///
/// `feedback_silently_broken_hooks.md` compliance: every variant of
/// the syntax check is reachable from authoring inputs (an unknown
/// `cpp:` prefix, a leading `::`, a malformed segment, an empty
/// path), so the diagnostic is real today. Forward-compat hook for
/// future signature inspection layers on top of A2's surface
/// without renaming the code.
fn validate_on_sample_callback_paths(
    model: &crate::model::SCXMLModel,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::{Located, ValidationError};
    let mut state_ids: Vec<&String> = model.states.keys().collect();
    state_ids.sort();
    for state_id in state_ids {
        let state = &model.states[state_id];
        for block in &state.on_sample_blocks {
            let Some(callback) = block.callback.as_deref() else {
                continue;
            };
            if let Some(reason) = classify_on_sample_callback_path(callback) {
                return Err(Located::new(
                    ValidationError::PoolSampleCallbackSignatureNonBorrow {
                        state_id: state_id.clone(),
                        link: block.link.clone(),
                        callback: callback.to_string(),
                        reason,
                    }
                    .into(),
                    diag_label,
                    None,
                    None,
                ));
            }
        }
    }
    Ok(())
}

/// Classify an `<sce:on-sample callback="...">` value against the
/// accepted path subset for its declared language. Returns `None` for
/// accepted inputs; returns `Some(reason)` keyed by the failure mode so
/// the diagnostic message can name the specific authoring mistake.
///
/// Two language axes are accepted, one per backend that has a lowering
/// for the callback:
///
/// ```text
/// callback ::= "rust:" rust_path | "c:" c_identifier
/// rust_path ::= segment ("::" segment)*
/// segment   ::= "crate" | "self" | "super" | identifier
/// ```
///
/// `c:` takes a bare identifier because C has no namespaces — a `::`
/// under `c:` is an author reaching for a Rust path on the wrong axis,
/// and reporting it as `MalformedPath` names that directly rather than
/// letting `app::on_scout` reach the C call site as a syntax error in
/// generated code.
///
/// Checks (first failure wins, in order):
/// 1. Empty value → `EmptyPath`.
/// 2. Missing language prefix or unknown prefix → `UnknownLanguagePrefix`.
///    The `prefix` field carries the parsed prefix (or `""` when the
///    colon is absent).
/// 3. Path body empty after the prefix → `EmptyPath`.
/// 4. Path body has a leading `::`, trailing `::`, or empty segment, or
///    carries any `::` at all under `c:` → `MalformedPath`.
/// 5. Any segment fails its language's identifier subset →
///    `MalformedSegment`.
fn classify_on_sample_callback_path(raw: &str) -> Option<crate::forge::error::CallbackPathReason> {
    use crate::forge::error::CallbackPathReason;
    if raw.is_empty() {
        return Some(CallbackPathReason::EmptyPath);
    }
    let (prefix, body) = match raw.split_once(':') {
        Some(t) => t,
        None => {
            return Some(CallbackPathReason::UnknownLanguagePrefix {
                prefix: String::new(),
            });
        }
    };
    if !matches!(prefix, "rust" | "c") {
        return Some(CallbackPathReason::UnknownLanguagePrefix {
            prefix: prefix.to_string(),
        });
    }
    if body.is_empty() {
        return Some(CallbackPathReason::EmptyPath);
    }
    if body.starts_with("::") || body.ends_with("::") {
        return Some(CallbackPathReason::MalformedPath);
    }
    if prefix == "c" && body.contains("::") {
        // A path separator on the C axis: C resolves one flat
        // identifier, so this is a Rust path declared under `c:`.
        return Some(CallbackPathReason::MalformedPath);
    }
    let segments: Vec<&str> = body.split("::").collect();
    for segment in &segments {
        if segment.is_empty() {
            // `a::::b` — split between two `::` produces an empty arm.
            return Some(CallbackPathReason::MalformedPath);
        }
        // `crate` / `self` / `super` are Rust path keywords, not C
        // identifiers; a code identifier is the plain-identifier subset
        // both languages share and nothing else.
        let accepted = match prefix {
            "c" => crate::scxml_identifier::is_code_identifier(segment),
            _ => is_rust_path_segment(segment),
        };
        if !accepted {
            return Some(CallbackPathReason::MalformedSegment {
                segment: (*segment).to_string(),
            });
        }
    }
    None
}

/// True iff `seg` is a valid Rust path segment per the accepted
/// subset: either one of the path keywords (`crate` / `self` /
/// `super`) or a code identifier. The Rust language admits `r#`-raw
/// identifiers and Unicode identifiers; the validator keeps the subset narrow
/// because `<sce:on-sample callback>` author input rarely needs them
/// and the wider grammar amplifies the validator's surface for no
/// observed authoring benefit.
fn is_rust_path_segment(seg: &str) -> bool {
    matches!(seg, "crate" | "self" | "super") || crate::scxml_identifier::is_code_identifier(seg)
}

/// SCE Protocol-Synthesis RFC §synth-5-E `<sce:on-sample>` cross-ref
/// validator. Walks every state's `on_sample_blocks` and looks each
/// `link=` reference up in the supplied [`crate::forge::cross_doc_registry::SceCrossDocRegistry`]
/// (built once per build by walking every parsed `.forge` file).
/// Two diagnostics emerge:
///
/// * `scxml/on-sample-link-not-declared` — name not present in any
///   `.forge` file in the build. The candidate list rides
///   `Fix::ReplaceOneOf` over the registry's declared link kind
///   names (sorted) so authors can pick a legal link or extend the
///   build with the missing forge file.
/// * `scxml/on-sample-link-wrong-kind` — name resolves to a forge
///   artifact whose kind is not `link` (today the only kind that
///   backs the on-sample subscriber contract). Wired
///   forward-compat: the single-variant `ScxmlDocKind` registry
///   only ever stores `Link`, so the validator's match never reaches
///   the `Some(non-Link)` arm in production until a future
///   cross-registry generalization grows the enum. Forward-compat
///   wiring mirrors the stage_pool `mesh/deploy-stage-pool-wrong-kind`
///   precedent.
///
/// Runs as a post-parse pass — `parse_string` produces the
/// `SCXMLModel` first, the build pipeline assembles the
/// [`crate::forge::cross_doc_registry::SceCrossDocRegistry`] from every
/// parsed `.forge` file, then this validator checks each declared
/// reference against the registry.
/// Structural validators
/// (`validate_on_sample_placement` / `_uniqueness` / `_event_names`)
/// already gated the reference set; any block that reaches this
/// validator has cleared the structural gates.
pub fn validate_on_sample_link_references(
    model: &crate::model::SCXMLModel,
    link_registry: &crate::forge::cross_doc_registry::SceCrossDocRegistry,
    pool_registry: &crate::forge::pool_registry::ForgePoolRegistry,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::cross_doc_registry::ScxmlDocKind;
    use crate::forge::error::{Located, ValidationError};
    use crate::forge::pool_registry::ForgePoolKind;
    let mut state_ids: Vec<&String> = model.states.keys().collect();
    state_ids.sort();
    for state_id in state_ids {
        let state = &model.states[state_id];
        for block in &state.on_sample_blocks {
            match link_registry.lookup(&block.link) {
                Some(ScxmlDocKind::Link) => {} // canonical case
                Some(other_kind) => {
                    // RFC §synth-5-E `scxml/on-sample-link-
                    // wrong-kind`. The name resolves but the resolved
                    // doc is not a link (today: statechart or worker
                    // per the worker-outbox registry extension).
                    // The original on-sample diagnostic was wired
                    // forward-compat for exactly this growth point —
                    // see error.rs `OnSampleLinkWrongKind` doc-comment.
                    let candidates = link_registry.names_of_kind(ScxmlDocKind::Link);
                    return Err(Located::new(
                        ValidationError::OnSampleLinkWrongKind {
                            state_id: state_id.clone(),
                            link: block.link.clone(),
                            actual_kind: other_kind.as_str().to_string(),
                            candidates,
                        }
                        .into(),
                        diag_label,
                        None,
                        None,
                    ));
                }
                None => {
                    let candidates = link_registry.names_of_kind(ScxmlDocKind::Link);
                    return Err(Located::new(
                        ValidationError::OnSampleLinkNotDeclared {
                            state_id: state_id.clone(),
                            link: block.link.clone(),
                            candidates,
                        }
                        .into(),
                        diag_label,
                        None,
                        None,
                    ));
                }
            }

            // RFC §synth-5-E stage-pool gate: `pool/sample-take-without-
            // stage-pool`. Every state that subscribes to a link
            // (`<sce:on-sample link="X">`) MUST be backed by a link
            // whose `<sce:stage-pool>` declares where `Sample::take()`
            // copies into. Absence is the canonical reason for the
            // sce-link-runtime `LinkConfig` to wire the
            // `PanicOnTakeHook` default — the diagnostic surfaces
            // that mismatch at codegen time so callbacks that ever
            // call `take()` aren't silently routed to a panic.
            // Borrow-only callbacks remain perfectly legal: they
            // just never trigger this check (they don't write
            // `<sce:on-sample>`-driven subscribers that escape the
            // borrow lifetime).
            if link_registry.lookup_stage_pool(&block.link).is_none() {
                let candidates = pool_registry.names_of_kind(ForgePoolKind::BufferPool);
                return Err(Located::new(
                    ValidationError::PoolSampleTakeWithoutStagePool {
                        state_id: state_id.clone(),
                        link: block.link.clone(),
                        candidates,
                    }
                    .into(),
                    diag_label,
                    None,
                    None,
                ));
            }
        }
    }
    Ok(())
}

/// `node` as XML text that reads back as the element its author wrote.
///
/// Every element is written with the name and the attributes its author
/// gave it — prefixes as written, values escaped — and with the namespace
/// declarations the author wrote on it. `node` itself also declares the
/// bindings its subtree uses but inherits from the document it is cut out
/// of ([`inherited_bindings`]). A reader that resolves namespaces
/// therefore reads the same names, and one that does not — the DOM readers
/// the backends ship, which mirror pugixml's default mode — sees the
/// author's own spellings. An element with no content closes itself.
fn serialize_node(node: &roxmltree::Node) -> String {
    // A value carried as written, not markup this parser interprets: an
    // `sce:` attribute inside it is the value's, and whoever reads the
    // value — a child session's own parse, a host — judges it.
    crate::read_ledger::delegated(node);
    serialize_node_inner(node, &inherited_bindings(node), false)
}

/// §scxml-5.4.1: the two constraints the attribute table puts on
/// `<assign>`, refused where the document is read so every backend refuses
/// alike.
///
/// - `location` is required. What is required is the ATTRIBUTE: a
///   `location` that is present and denotes nothing (`location=""`) is a
///   document the specification accepts and answers at run time with
///   `error.execution` (§scxml-5.4). The W3C suite relies on that —
///   test286 and its siblings write exactly `location=""` — so only an
///   absent attribute is refused here.
/// - `expr` "must not occur in an `<assign>` element that has children".
///   Children are what [`inline_data_value`] would read: an element child,
///   or character data that is not whitespace.
/// - One of the two is there. The table marks `expr` optional only because
///   children may stand for it; the paragraph after the table says a
///   conformant document "MUST specify either "expr" or children of
///   `<assign>`, but not both". An `<assign>` with neither specifies no value,
///   so it is not a document to run and raise at run time; it is refused as
///   the missing `expr`. That is the repair the wire can carry
///   (`add_attribute`; there is no fix variant that adds content), and
///   writing children instead satisfies the rule as well.
///
/// Until 2026-09-25 neither was checked: a document carrying both was read
/// with the attribute winning, in silence. Until 2026-11-06 a document
/// carrying neither was read too, and its `<assign>` evaluated an empty
/// expression at run time: `undefined` on one engine path, error.execution
/// on another.
fn check_assign_attributes(
    node: &roxmltree::Node,
    source_name: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::ValidationError;

    // Placed where the refusal's `actual` begins (SCE_ERROR_CONTRACT.md §2.2).
    let at = |err: ValidationError| crate::forge::parser::located(node, source_name, err);
    if node.attribute("location").is_none() {
        return Err(at(ValidationError::MissingAttribute {
            element: "<assign>".to_string(),
            attr: "location".to_string(),
        }));
    }
    let has_children =
        node.children().any(|c| c.is_element()) || !character_data(node).trim().is_empty();
    if node.attribute("expr").is_some() && has_children {
        return Err(at(ValidationError::IncompatibleAttributes {
            element: "<assign>".to_string(),
            detail: "'expr' must not occur in an <assign> element that has children; \
                     the value is specified by one or the other"
                .to_string(),
        }));
    }
    if node.attribute("expr").is_none() && !has_children {
        return Err(at(ValidationError::MissingAttribute {
            element: "<assign>".to_string(),
            attr: "expr".to_string(),
        }));
    }
    Ok(())
}

/// §scxml-5.7: "A conformant SCXML document MUST specify either the 'expr'
/// attribute of <param> or the 'location' attribute, but MUST NOT specify
/// both." Refused where the document is read, for every element that owns
/// a `<param>` (`<send>`, `<invoke>`, `<donedata>`), so no backend has to
/// pick a winner — as `validation/exactly-one-attribute`, the code for an
/// element that takes exactly one of several attributes, with `expr` and
/// `location` as its `expected` and the second one written as its `actual`.
///
/// Presence is what is judged, as in [`check_assign_attributes`]: a
/// `location=""` names no location, which §scxml-5.7 answers at run time
/// with error.execution and an ignored pair — the W3C suite relies on that
/// (test298) — so it is not refused here.
///
/// Until 2026-09-27 neither case was checked, and the backends had split
/// four ways on a `<param>` carrying both: the Interpreter dropped it
/// silently, C++ AOT and C11 let `location` win, Rust, Go and Python let
/// `expr` win when it was not empty, and Kotlin let `expr` win whenever it
/// was present.
fn check_param_attributes(
    node: &roxmltree::Node,
    source_name: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::ValidationError;

    // Document order: the attribute written beyond the first is the record's
    // `actual`, as `ExactlyOneAttribute` states for every element it names,
    // and the refusal stands where that attribute's name begins.
    let written: Vec<&str> = node
        .attributes()
        .map(|a| a.name())
        .filter(|name| *name == "expr" || *name == "location")
        .collect();
    if written.len() == 1 {
        return Ok(());
    }
    Err(crate::forge::parser::located(
        node,
        source_name,
        ValidationError::ExactlyOneAttribute {
            element: "<param>".to_string(),
            alternatives: vec!["expr".to_string(), "location".to_string()],
            extra: written.get(1).map(|name| name.to_string()),
        },
    ))
}

/// The in-line data value an element's children specify.
///
/// The Recommendation gives that reading to two elements and describes it
/// once: `<data>` takes its in-line content that way, and the children of
/// `<assign>` "provide an in-line specification of the legal data value …
/// to be inserted into the data model at the specified location". Same
/// clause, same value — so one function reads it, and the two elements
/// cannot come to disagree about what an author wrote between them.
///
/// They had. `<assign>` carried its own copy with the text branch missing:
/// it read children only `if child.children().any(|c| c.is_element())`, so
/// `<assign location="v">21</assign>` — the shape the ECMAScript data
/// model's ladder ends on, and the one an author reaches for — arrived at
/// codegen as the empty string. Every backend then assigned nothing, with
/// exit 0 and no diagnostic. Measured on a generated Python machine:
/// `<assign location="v">21</assign>` guarded by `cond="v == 21"` reached
/// `fail`, and so did `{ "k": 7 }` and `hello there`. Corpus exposure is
/// zero, which is why six green lanes never said so.
///
/// The XML branch serialises canonically (explicit close tags) for both.
/// `<data>` used to self-close and `<assign>` did not; nothing stated a
/// reason for the split, and canonical form is what the c14n the value is
/// compared against elsewhere already produces.
fn inline_data_value(node: &roxmltree::Node) -> String {
    // §scxml-5.4: children are an in-line specification of the same legal
    // data value (§scxml-5.9.3) the element's value-expression attribute
    // would carry, so element children serialise and everything else is
    // the text. A §2.10 annotation in element form is about the `<data>`,
    // not part of its value, and is read by `read_traceability` instead.
    let value_elements = || {
        node.children()
            .filter(|c| c.is_element() && !is_annotation_element(c))
    };
    if value_elements().next().is_some() {
        let mut xml = String::new();
        for child in value_elements() {
            xml.push_str(&serialize_node_c14n(&child));
        }
        xml
    } else {
        character_data(node).trim().to_string()
    }
}

/// The character data an element holds: every text child, in document
/// order — the reader folds a CDATA section into the text around it — and
/// no comment or processing instruction.
///
/// ⚠ Not `roxmltree::Node::text`, which answers the element's FIRST child,
/// and only when that child is text. A `<script>` whose body opened with a
/// comment read as empty, so a global one was "neither src nor content"
/// and the whole document was rejected under §scxml-5.8; a comment in the
/// middle of a body dropped everything after it (measured 2026-09-24).
fn character_data(node: &roxmltree::Node) -> String {
    node.children()
        .filter(|child| child.is_text())
        .filter_map(|child| child.text())
        .collect()
}

/// The body of an inline `<content>` (§scxml-5.6.1): its child markup,
/// serialized, when it holds elements, and its character data otherwise —
/// trimmed either way. ONE reading for `<send>` and for the `<invoke>` a
/// host runs, so the two hand a host the same text for the same element.
fn content_body(content: &roxmltree::Node) -> String {
    if content.children().any(|c| c.is_element()) {
        let mut xml = String::new();
        for c in content.children().filter(|c| c.is_element()) {
            xml.push_str(&serialize_node(&c));
        }
        xml.trim().to_string()
    } else {
        character_data(content).trim().to_string()
    }
}

/// [`serialize_node`], closing every element with an explicit end tag — the
/// canonical-XML convention, which `<data>` and `<assign>` both take.
fn serialize_node_c14n(node: &roxmltree::Node) -> String {
    // Carried as written, for the reason `serialize_node` gives.
    crate::read_ledger::delegated(node);
    serialize_node_inner(node, &inherited_bindings(node), true)
}

/// The text of the standard document `src` names (`sce:std/...`), from the
/// library this generator embeds; a name the library does not hold is refused
/// as a file that is not there, naming the library as where it looked, as an
/// import of one is. `label`, `row` and `col` place the refusal.
fn standard_document_text(
    src: &str,
    label: &str,
    row: Option<u32>,
    col: Option<u32>,
) -> Result<&'static str, crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::{ForgeError, Located, XmlError};
    crate::forge::stdlib::lookup(Path::new(src)).ok_or_else(|| {
        Located::new(
            ForgeError::Xml(XmlError::FileNotFound {
                path: format!("{src} (the SCE standard library built into this sce-codegen)"),
            }),
            label,
            row,
            col,
        )
    })
}

/// The machine name the document at `path` is parsed under: its file stem
/// written as an identifier ([`crate::model::statechart_machine_name`]), or
/// `unknown` for a path with no stem.
fn machine_name_of(path: &str) -> String {
    crate::model::statechart_machine_name(
        Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown"),
    )
}

/// The machine name of the child an `<invoke>` starts from a document it
/// carries — written in-line, or a standard statechart named by `src`: the
/// name of the machine that starts it joined to the invoke's id by
/// [`crate::inline_child::SYNTH_INVOKE_INFIX`] (SCE_MESH.md §9.6.6 rule 1).
/// The id is joined as its identifier, `field_suffix`
/// ([`crate::model::invoke_identifier`]), so a generated `_invoke_N` gives
/// `invoke_N` and every name of a document's children differs where their ids
/// do, in each case a backend writes the name in.
///
/// The child is parsed under this name, so a child it carries in turn is
/// named after it: `<parent>__sce_synth_invoke__<id>__sce_synth_invoke__<id>`.
/// Every machine of one document's tree is written into one directory under
/// its name, so two of them must not share one. An identifier never holds two
/// underscores together, so every `__` after `<parent>` opens an infix: a name
/// is read back into one path of identifiers, one per level, and children at
/// different depths cannot share it, whatever words their ids hold.
fn synthesised_child_name(parent: &str, field_suffix: &str) -> String {
    format!(
        "{parent}{}{field_suffix}",
        crate::inline_child::SYNTH_INVOKE_INFIX
    )
}

/// Every `<invoke id>` the author of the document `root` heads wrote, as
/// written. An `<invoke>` inside a `<content>` belongs to the document that
/// `<content>` holds, which numbers its own, so no `<content>` is entered.
fn authored_invoke_ids(root: &roxmltree::Node<'_, '_>) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let mut pending: Vec<roxmltree::Node<'_, '_>> = root.children().collect();
    while let Some(node) = pending.pop() {
        if !node.is_element() || (is_scxml_ns(&node) && node.tag_name().name() == "content") {
            continue;
        }
        if is_scxml_ns(&node) && node.tag_name().name() == "invoke" {
            if let Some(id) = node.attribute("id") {
                ids.insert(id.to_string());
            }
        }
        pending.extend(node.children());
    }
    ids
}

/// §scxml-6.4: an in-line child `<scxml>` under `<invoke><content>` as a
/// document of its own — an XML declaration, then the text its author wrote
/// with the bindings it inherits from the enclosing document
/// ([`inherited_bindings`]) declared on its root — and where each byte of
/// that text came from.
///
/// The declarations go in right after the root's name, so no line of the
/// child moves, and the child keeps its author's text, comments included —
/// the text the document written beside the parent for later build steps
/// carries.
///
/// ⚠ Until 2026-09-24 the child was the text alone, and the SCXML namespace
/// was added only when that text held no `xmlns=` anywhere. A child whose
/// data carried `<books xmlns="">` arrived in no namespace, and one using a
/// prefix its parent declared named an unbound prefix: both failed to parse,
/// though both documents are valid (measured 2026-09-24).
struct InlineDocument {
    text: String,
    /// `text`'s bytes → the enclosing document's. What the child's author
    /// wrote maps to where they wrote it; the declaration and the inserted
    /// bindings map to the root's start and the end of its name, where
    /// nothing an author wrote can be refused.
    map: crate::position_map::PositionMap,
    /// The child's root element in the enclosing document, as byte offsets.
    range: std::ops::Range<usize>,
}

/// The prologue an inline child's text is wrapped in
/// ([`ScxmlInvokeInfo::inline_child_xml`]), which is no part of the element it
/// was cut from.
pub const INLINE_CHILD_DECLARATION: &str = "<?xml version=\"1.0\"?>\n\n";

impl InlineDocument {
    const DECLARATION: &'static str = INLINE_CHILD_DECLARATION;

    /// `root`, cut out of the document `parent_label` names.
    fn of(root: &roxmltree::Node, parent_label: &str) -> Self {
        use crate::position_map::{Origin, PositionMap};

        let parent = root.document().input_text();
        let range = root.range();
        let name_end = range.start + 1 + written_element_name(root).len();
        // The root's start tag is kept as written, so a binding it declares
        // itself is declared already; inserting it again would write the
        // same attribute twice, which is not XML.
        let written = written_declarations(root);
        let declarations: String = inherited_bindings(root)
            .into_iter()
            .filter(|(prefix, _)| !written.contains(prefix))
            .map(namespace_declaration)
            .collect();
        let text = format!(
            "{}{}{declarations}{}",
            Self::DECLARATION,
            &parent[range.start..name_end],
            &parent[name_end..range.end]
        );

        let path = PathBuf::from(parent_label);
        let from = |source_offset| Origin::File {
            path: path.clone(),
            source_offset,
        };
        let head = Self::DECLARATION.len();
        let name = head + (name_end - range.start);
        let tail = name + declarations.len();
        let mut map = PositionMap::default();
        map.register_file(path.clone(), parent);
        map.push_entry(0, head, from(range.start));
        map.push_entry(head, name, from(range.start));
        if tail > name {
            map.push_entry(name, tail, from(name_end));
        }
        map.push_entry(tail, text.len(), from(name_end));
        Self { text, map, range }
    }

    /// The positions of this document parsed under `label`: what moves a
    /// refusal raised against it to where the child's author wrote what it
    /// names — in the enclosing document — and a refusal of the whole child
    /// to its root element, which starts where the declaration before it
    /// ends, at the first column.
    fn positions(&self, label: &str) -> crate::model::AuthoredPositions {
        let root_row = u32::try_from(Self::DECLARATION.matches('\n').count() + 1)
            .expect("the declaration holds a handful of rows");
        crate::model::AuthoredPositions::new(label, self.text.as_str(), self.map.clone())
            .cut_at(root_row, 1)
    }
}

/// A namespace binding as `(prefix, URI)`; the prefix `None` is the default
/// namespace, and the URI `""` names no namespace.
type Binding<'a> = (Option<&'a str>, &'a str);

/// The bindings `root`'s subtree uses and inherits from the document around
/// it — what a copy of the subtree has to declare on `root` to mean what it
/// meant in place.
///
/// A name uses the binding its prefix resolves to where it is written: an
/// element's name, which takes the default namespace when it has no prefix,
/// and a prefixed attribute's. The binding is inherited when no element
/// from the name's own up to `root` declares it, so every one resolves to
/// what `root` has in scope and none binds a prefix twice. The `xml` prefix
/// is bound everywhere without a declaration, and a default naming no
/// namespace is what a copy starts with, so neither is listed.
///
/// One rule for every place a fragment leaves its document, listed in the
/// order the names first use them. The C++ interpreter's serializer
/// declares the inherited default namespace on a fragment's root the same
/// way.
fn inherited_bindings<'a>(root: &roxmltree::Node<'a, '_>) -> Vec<Binding<'a>> {
    let mut inherited: Vec<Binding<'a>> = Vec::new();
    for element in root.descendants().filter(|node| node.is_element()) {
        for prefix in prefixes_used(&element) {
            if prefix == Some(XML_PREFIX) {
                continue;
            }
            let binding = (prefix, source_binding(&element, prefix));
            if binding == (None, "")
                || inherited.contains(&binding)
                || declared_between(&element, root, binding)
            {
                continue;
            }
            inherited.push(binding);
        }
    }
    inherited
}

/// The prefix of every name written on `element` that a binding resolves:
/// its own — `None` when it takes the default namespace — and each prefixed
/// attribute's.
fn prefixes_used<'i>(element: &roxmltree::Node<'_, 'i>) -> Vec<Option<&'i str>> {
    std::iter::once(prefix_of(written_element_name(element)))
        .chain(
            element
                .attributes()
                .filter_map(|attribute| prefix_of(written_attribute_name(element, &attribute)))
                .map(Some),
        )
        .collect()
}

/// Whether an element from `element` up to `root`, both included, declares
/// `binding`.
fn declared_between(
    element: &roxmltree::Node<'_, '_>,
    root: &roxmltree::Node<'_, '_>,
    binding: Binding<'_>,
) -> bool {
    for ancestor in element.ancestors() {
        if declared_on(&ancestor).contains(&binding) {
            return true;
        }
        if ancestor == *root {
            break;
        }
    }
    false
}

/// The namespace `prefix` names where `node` stands in the source — the
/// empty string where it names none.
fn source_binding<'a>(node: &roxmltree::Node<'a, '_>, prefix: Option<&str>) -> &'a str {
    node.namespaces()
        .find(|binding| binding.name() == prefix)
        .map_or("", |binding| binding.uri())
}

/// The bindings the author declared on `node` itself — `(None, "")` for an
/// `xmlns=""` — in the reader's order.
///
/// The reader does not keep declarations as attributes; it keeps the
/// bindings in scope at each element, so a declaration is a binding the
/// parent did not have. One that repeats its parent's binding exactly is
/// therefore not seen, and not written — it changes no name a
/// namespace-aware reader resolves.
fn declared_on<'a>(node: &roxmltree::Node<'a, '_>) -> Vec<Binding<'a>> {
    let parent = node.parent_element();
    node.namespaces()
        .filter(|binding| binding.name() != Some(XML_PREFIX))
        .filter(|binding| {
            !parent.is_some_and(|parent| {
                parent
                    .namespaces()
                    .any(|held| held.name() == binding.name() && held.uri() == binding.uri())
            })
        })
        .map(|binding| (binding.name(), binding.uri()))
        .collect()
}

/// The prefix of a qualified name as written, `None` for an unprefixed one.
fn prefix_of(qname: &str) -> Option<&str> {
    qname.split_once(':').map(|(prefix, _)| prefix)
}

/// The name `node` was written with, prefix included.
///
/// Read from the text rather than rebuilt from the namespace: where the
/// default namespace and a prefix are bound to the same URI, the namespace
/// cannot say which of the two the author wrote. The reader's ranges index
/// the input itself, markup an entity supplies included, and an element's
/// range opens at its `<`.
fn written_element_name<'i>(node: &roxmltree::Node<'_, 'i>) -> &'i str {
    let text = node.document().input_text();
    let start = &text[node.range().start + 1..];
    let end = start
        .find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
        .unwrap_or(start.len());
    let qname = &start[..end];
    debug_assert_eq!(
        qname.rsplit(':').next(),
        Some(node.tag_name().name()),
        "an element's range opens at its start tag"
    );
    qname
}

/// The prefix of each namespace declaration written in `node`'s start tag —
/// `None` for `xmlns=` — in the order they are written.
///
/// Read from the text because nothing the reader keeps can answer it: it
/// holds no declaration as an attribute, and [`declared_on`] cannot see one
/// that repeats its parent's binding. A caller that copies the start tag's
/// text needs to know what that text declares, not what it binds.
///
/// ⚠ Until 2026-09-24 an in-line child whose root re-declared the SCXML
/// namespace its parent bound — the usual way to write one — came out with
/// `xmlns` written twice on its root, which no conforming XML reader accepts
/// (`Attribute xmlns redefined`); only this crate's own reader let it pass.
fn written_declarations<'i>(node: &roxmltree::Node<'_, 'i>) -> Vec<Option<&'i str>> {
    let text = node.document().input_text();
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\r' | '\n');
    let mut rest = &text[node.range().start + 1 + written_element_name(node).len()..];
    let mut declared = Vec::new();
    // The document has been read, so the start tag is well-formed: names,
    // `=` and quoted values up to its `>` or `/>`.
    loop {
        rest = rest.trim_start_matches(is_space);
        if rest.is_empty() || rest.starts_with('>') || rest.starts_with("/>") {
            return declared;
        }
        let name_end = rest
            .find(|c: char| is_space(c) || c == '=')
            .unwrap_or(rest.len());
        let name = &rest[..name_end];
        let value = rest[name_end..]
            .trim_start_matches(is_space)
            .trim_start_matches('=')
            .trim_start_matches(is_space);
        let Some(quote) = value.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            debug_assert!(false, "an attribute value opens with a quote");
            return declared;
        };
        let Some(close) = value[1..].find(quote) else {
            debug_assert!(false, "an attribute value closes with its quote");
            return declared;
        };
        rest = &value[1 + close + 1..];
        if name == "xmlns" {
            declared.push(None);
        } else if let Some(prefix) = name.strip_prefix("xmlns:") {
            declared.push(Some(prefix));
        }
    }
}

/// The name `attribute` was written with, prefix included — for the reason
/// [`written_element_name`] gives.
fn written_attribute_name<'i>(
    node: &roxmltree::Node<'_, 'i>,
    attribute: &roxmltree::Attribute<'_, 'i>,
) -> &'i str {
    let qname = &node.document().input_text()[attribute.range_qname()];
    debug_assert_eq!(
        qname.rsplit(':').next(),
        Some(attribute.name()),
        "an attribute's name range covers its qualified name"
    );
    qname
}

/// The prefix bound to `http://www.w3.org/XML/1998/namespace` without a
/// declaration, and to nothing else (Namespaces in XML 1.0, §3).
const XML_PREFIX: &str = "xml";

/// `binding` written as the declaration that makes it, with its leading
/// space.
fn namespace_declaration((prefix, uri): Binding<'_>) -> String {
    let uri = escape_xml_attribute(uri);
    match prefix {
        Some(prefix) => format!(" xmlns:{prefix}=\"{uri}\""),
        None => format!(" xmlns=\"{uri}\""),
    }
}

/// ⚠ Until 2026-09-24 this wrote attribute values and text as the reader had
/// DECODED them, so `kind="x&quot;y"` came out `kind="x"y"` and `1 &lt; 2`
/// came out `1 < 2` — text no XML reader accepts, which the generated
/// machine handed to its DOM reader at run time. It wrote every name as its
/// local part, so `xml:lang` lost its namespace and `<ext:item>` became
/// `<item xmlns="…">` — another name to the backends' DOM readers, which do
/// not resolve prefixes — and it dropped the declarations an author wrote
/// inside the fragment. Outside canonical form it also closed an element
/// that held only whitespace on itself, and the whitespace was gone.
///
/// `inherited` is what the element declares beyond its author's own: the
/// fragment root's [`inherited_bindings`], and nothing below it.
fn serialize_node_inner(node: &roxmltree::Node, inherited: &[Binding<'_>], c14n: bool) -> String {
    if !node.is_element() {
        return escape_xml_text(node.text().unwrap_or(""));
    }
    let name = written_element_name(node);
    let mut result = format!("<{name}");
    for binding in declared_on(node)
        .into_iter()
        .chain(inherited.iter().copied())
    {
        result.push_str(&namespace_declaration(binding));
    }
    for attribute in node.attributes() {
        result.push_str(&format!(
            " {}=\"{}\"",
            written_attribute_name(node, &attribute),
            escape_xml_attribute(attribute.value())
        ));
    }

    let has_content = node.children().any(|c| c.is_element() || c.is_text());
    if !has_content && !c14n {
        result.push_str("/>");
    } else {
        result.push('>');
        for child in node.children() {
            if child.is_element() {
                result.push_str(&serialize_node_inner(&child, &[], c14n));
            } else if child.is_text() {
                result.push_str(&escape_xml_text(child.text().unwrap_or("")));
            }
        }
        result.push_str(&format!("</{name}>"));
    }
    result
}

/// Character data as canonical XML writes it: `&`, `<` and `>` escaped, and
/// a carriage return as a reference, since a literal one does not survive
/// being read back.
pub fn escape_xml_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#xD;"),
            ch => out.push(ch),
        }
    }
    out
}

/// An attribute value as canonical XML writes it between double quotes:
/// `&`, `<` and `"` escaped, and the whitespace a reader would otherwise
/// normalise to a space written as references.
pub fn escape_xml_attribute(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            ch => out.push(ch),
        }
    }
    out
}

/// §scxml-5.9.2: Check if expression is pure In() predicate
pub fn is_pure_in_predicate(cond: &str) -> bool {
    static RE_IN_CALL: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r#"In\(['"][^'"]+['"]\)"#).unwrap());

    let trimmed = cond.trim();
    if trimmed.is_empty() {
        return false;
    }
    if !trimmed.contains("In(") {
        return false;
    }
    // Check if expression consists only of In() calls, &&, ||, !, (, ), whitespace
    let cleaned = RE_IN_CALL.replace_all(trimmed, "TRUE");
    let cleaned = cleaned
        .replace("&&", " ")
        .replace("||", " ")
        .replace(['!', '(', ')'], " ");
    cleaned.split_whitespace().all(|w| w == "TRUE")
}

/// Shared regex for In() predicate with capture group
static RE_IN_PREDICATE: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r#"In\(['"]([^'"]+)['"]\)"#).unwrap());

/// Convert In() predicate to C++ isStateActive calls
fn convert_in_to_cpp(cond: &str) -> String {
    RE_IN_PREDICATE
        .replace_all(cond, r#"this->isStateActive("$1")"#)
        .to_string()
}

/// Convert In() predicate to Kotlin isStateActive calls
fn convert_in_to_kotlin(cond: &str) -> String {
    RE_IN_PREDICATE
        .replace_all(cond, r#"isStateActive("$1")"#)
        .to_string()
}

/// Whether a condition has to be evaluated by the data model, and
/// whether it uses the `In()` predicate.
///
/// The single classifier: [`crate::script_engine_analyzer`] replays it
/// on a fully-parsed model rather than reimplementing the boundary, and
/// every backend's guard arm is chosen by its answer.
///
/// Four conditions do not need the data model, and the list is closed
/// rather than sampled:
///
/// * a `cpp:` / `kt:` condition — the author wrote target-language
///   source, and only that backend lowers it;
/// * a pure `In(...)` predicate — the specification answers it from the
///   active configuration alone;
/// * a condition the frontend decides at build time, which
///   [`crate::ecmascript::constant_truthiness`] folds to a boolean the
///   emitters print as their own literal;
/// * a typed `_event.data` guard under an imported EventSchema, decided
///   by the analyzer after this because it needs the schema.
///
/// Everything else needs the data model. This used to be decided by
/// substring — a list of operators, quote characters and reserved words
/// — whose fallthrough was *native*, so a condition the list did not
/// recognise was emitted as target-language source. `cond="1"` became
/// Rust `if 1 {`, `cond="x"` became `if x {`, and `cond="Math.abs(1)"`
/// reached the backend without ever passing the frontend that owns the
/// name `Math`. All three generated cleanly and reported nothing.
pub fn check_expression_needs(cond: &str) -> (bool, bool) {
    if cond.trim().is_empty() {
        return (false, false);
    }
    if is_native_condition(cond) {
        return (false, false);
    }
    let has_in = cond.contains("In(");
    if is_pure_in_predicate(cond) {
        return (false, has_in);
    }
    // A mixed `In(...) && x` reads the configuration *and* the data
    // model, so the data model evaluates the whole of it.
    if has_in {
        return (true, true);
    }
    // §scxml-5.9: a `cond` is evaluated in the data model, and one the
    // Processor cannot evaluate raises `error.execution` and reads as
    // false. Both halves are the data model's to perform, so everything
    // this far down goes to it — unless SCE decided the value itself,
    // in which case there is nothing left to evaluate.
    (
        crate::ecmascript::constant_truthiness(cond).is_none(),
        false,
    )
}

/// §scxml-6.2: a static `delay`, read as the CSS2 time the clause names, in
/// microseconds — or `None` when it is not a time, a bare number included.
///
/// The grammar is ARCHITECTURE.md's "Durations (Single Source of Truth)",
/// the one every engine's run-time reader shares: surrounding ASCII
/// whitespace aside, a non-negative number (digits with an optional fraction
/// of at least one digit, or a leading `.` and digits; no sign, no exponent)
/// followed directly by `ms` or `s`, either case, computed in exact decimal.
/// A delay is held at the precision its text states, down to the
/// microsecond, and a digit past the microsecond that is not zero rounds it
/// up to the next one, since a delayed event is delivered no earlier than its
/// delay. This crate links no runtime, so the reader is its own; it is held
/// to `tests/durations/css2_time.json` like every other.
pub(crate) fn parse_delay_to_us(delay: &str) -> Option<i64> {
    let s = delay
        .trim_matches(|c: char| c.is_ascii_whitespace())
        .as_bytes();
    let strip = |suffix: &[u8]| {
        let split = s.len().checked_sub(suffix.len())?;
        s[split..].eq_ignore_ascii_case(suffix).then(|| &s[..split])
    };
    let (number, unit) = match (strip(b"ms"), strip(b"s")) {
        (Some(n), _) => (n, DelayUnit::Milliseconds),
        (None, Some(n)) => (n, DelayUnit::Seconds),
        (None, None) => return None,
    };
    let scale = unit.microseconds();
    let (whole, fraction) = match number.iter().position(|&b| b == b'.') {
        Some(dot) => (&number[..dot], Some(&number[dot + 1..])),
        None => (number, None),
    };
    let all_digits = |part: &[u8]| part.iter().all(u8::is_ascii_digit);
    if !all_digits(whole) || fraction.is_some_and(|f| f.is_empty() || !all_digits(f)) {
        return None;
    }
    if whole.is_empty() && fraction.is_none() {
        return None;
    }
    let mut us: i64 = 0;
    for &digit in whole {
        us = us.checked_mul(10)?.checked_add(i64::from(digit - b'0'))?;
    }
    us = us.checked_mul(scale)?;
    // The fraction digits that name whole microseconds count; any other that
    // is not zero leaves a part of one, which rounds the delay up.
    let mut place = scale / 10;
    let mut part = false;
    for &digit in fraction.unwrap_or(&[]) {
        if place == 0 {
            part |= digit != b'0';
        } else {
            us = us.checked_add(i64::from(digit - b'0') * place)?;
            place /= 10;
        }
    }
    if part {
        us = us.checked_add(1)?;
    }
    Some(us)
}

/// The text `expr` denotes when the whole expression is one ECMAScript string
/// literal, its escapes read by the one decoder the expression lexer applies
/// (`crate::forge::expr::tokenize_as`, ECMAScript mode): `'c\d'` is `cd`, as
/// the script engine reads it. `None` for anything else, a join of two
/// literals (`'a' + 'b'`) included: that is an expression, and the path that
/// evaluates expressions computes it, so the build does not fold it. A literal
/// the decoder refuses (a lone surrogate, a malformed `\x`) is `None` too, so
/// the evaluating path raises the error ECMAScript raises for it.
fn static_string_literal(expr: &str) -> Option<String> {
    use crate::forge::expr::{tokenize_as, LexMode, Token};
    match tokenize_as(expr.trim(), LexMode::EcmaScript)
        .ok()?
        .as_slice()
    {
        [Token::String { value }, Token::Eof] => Some(value.clone()),
        _ => None,
    }
}

/// Scan actions for `<send target="#_parent" event="xxx">` and collect event names.
fn collect_parent_send_events(actions: &[Action], events: &mut std::collections::BTreeSet<String>) {
    for action in actions {
        if action.action_type == "send" && action.target == "#_parent" && !action.event.is_empty() {
            events.insert(action.event.clone());
        }
        // Recurse into nested actions (if/then/else, foreach)
        collect_parent_send_events(&action.then_actions, events);
        collect_parent_send_events(&action.else_actions, events);
        collect_parent_send_events(&action.actions, events);
        for branch in &action.elseif_branches {
            collect_parent_send_events(&branch.actions, events);
        }
    }
}

/// §scxml-6.2 (test187/207): detect whether the child SCXML carries
/// any `<send delay="...">` / `<send delayexpr="...">`. The child's
/// codegen emits a scheduler queue + `_tick` entry point only when
/// this returns `true`; the parent's invoke driver mirrors the gate so
/// it knows whether to call the child's `_tick` from `_drive_active_children`.
fn child_has_delayed_send(child_model: &SCXMLModel) -> bool {
    fn walk(actions: &[Action]) -> bool {
        for action in actions {
            if action.action_type == "send"
                && (!action.delay.is_empty() || !action.delayexpr.is_empty())
            {
                return true;
            }
            if walk(&action.then_actions)
                || walk(&action.else_actions)
                || walk(&action.actions)
                || action.elseif_branches.iter().any(|b| walk(&b.actions))
            {
                return true;
            }
        }
        false
    }
    child_model
        .content_blocks()
        .iter()
        .any(|block| walk(block.actions()))
}

/// Parse a child SCXML file to extract metadata (needs_script_engine, static variables).
///
/// The fields written (`child_needs_script_engine`, `child_static_variables`)
/// are session-only — they live on [`InvokeSessionCommon`]. Both
/// `ScxmlInvokeInfo` and `HybridInvokeInfo` expose this via `&mut si.common`.
/// Populate child-side invoke metadata from an already-parsed
/// [`SCXMLModel`]. Shared by the in-memory inline-child path
/// (`parse_invoke` → `ScxmlInvokeInfo::inline_child`) and the on-disk
/// external path ([`SCXMLParser::parse_child_metadata`]), so both invoke flavours
/// derive the same `child_needs_script_engine` / `child_static_variables`
/// / `child_needs_event_scheduler` from the same walker. Which handed names a
/// child under a script-engine data model takes is the child's own answer
/// (docs/adr/0098), so no list of its names is carried to the parent.
/// `child_dir` is where the child's own imports are read from, `None` where
/// nothing is read from disk.
fn populate_child_metadata_from_model(
    child_model: &SCXMLModel,
    child_dir: Option<&Path>,
    common: &mut InvokeSessionCommon,
) {
    common.child_needs_script_engine = child_model.needs_script_engine;
    // §scxml-6.4: whether the child has done data for the parent to ask it
    // for when it ends; where the child holds it is the child's own answer.
    common.child_ends_with_done_data = child_model.ends_with_done_data();
    // §scxml-6.4.1: a static parent types each value it hands the child
    // against the variable it lands in, which only a static child declares.
    common.child_static_variables =
        (child_model.datamodel == Datamodel::SceStatic).then(|| child_model.variables.clone());
    common.child_is_static = child_model.datamodel == Datamodel::SceStatic;
    // ... and holds what it sends the child to the schema the child reads the
    // event by.
    common.child_receives = common
        .child_is_static
        .then(|| crate::model::ChildReceives::of(child_model));
    // docs/adr/0170, the amendment of order step 6, item 9: a child that imports a
    // seam calls it through its host as it performs an act.
    common.child_declares_host_acts = common.child_is_static
        && (crate::forge::native_action::document_has_native_actions(child_model)
            || !child_model.imported_seams.is_empty());
    common.child_declares_host_duties = common.child_declares_host_acts
        && crate::forge::native_action::document_has_duties(child_model);
    // docs/adr/0108, D8: whether the child takes the seed of its maps at its
    // start, read the way its own invokes already were.
    common.child_takes_map_seed =
        crate::forge::static_lowering::takes_map_seed(child_model, child_dir);
    common.child_judges_saved_maps = crate::forge::static_lowering::judges_saved_maps(child_model);
    // docs/adr/0153, D4: whether its state may hold a reference to a blob.
    common.child_keeps_blobs =
        crate::forge::static_lowering::blob_places::kept_in_tree(child_model);
    // §scxml-6.2 (test187/207): mirror the child's own scheduler
    // requirement. The child's codegen emits `_tick` only when
    // its scheduler queue is non-empty; the parent's invoke driver
    // must know whether that entry point exists at template time.
    // The model's `needs_event_scheduler` field is set by the
    // analyzer (post-parse), so we re-derive here by walking the
    // child's <send> actions for any `delay` / `delayexpr`.
    common.child_needs_event_scheduler = child_has_delayed_send(child_model);
    // What the child asks of Mesh, its own invokes' children included: the
    // child model was parsed by this same function, so its invokes already
    // carry what their children ask.
    common.child_mesh = crate::host_processor_analyzer::child_mesh(child_model);
    // Whether a saved state can hold the child's whole state (docs/adr/0045),
    // read the same way: its own invokes already say whether theirs can.
    common.child_saves = crate::forge::static_lowering::a_tree_can_hold(child_model);
    // And whether the Swift runtime saves it: the same rule, held to what that runtime holds.
    common.child_swift_saves = crate::forge::static_lowering::a_swift_tree_can_hold(child_model);
    // docs/adr/0114, D1: whether the child says facts into a journal, its own
    // invokes already saying whether theirs do.
    common.child_says_facts = crate::forge::journal::facts_said_in_tree(child_model);
    // docs/adr/0116, "Amendment of 2026-12-25": whether it reads the position its
    // session has taken in, asked the same way.
    common.child_reads_position = crate::forge::turn_sample::position_read_in_tree(child_model);
    // docs/adr/0238, step 8: whether it says that a person stands no more, asked the
    // same way.
    common.child_revokes = crate::forge::revocation::said_in_tree(child_model);
    // docs/adr/0086, section 16.12, item 4: what the child holds on its parent's
    // stack, its own children's holdings among it, since its invokes carry them.
    common.child_stands = Some(Box::new(crate::forge::stack_sum::Stands::of_child(
        child_model,
    )));
}

/// §scxml-6.4: the document a child an `<invoke>` names, by `src`
/// ([`crate::model::ScxmlInvokeInfo::child_document_path`]) or as a hybrid
/// invoke's candidate, read from where `written` names it: in each of `roots`
/// and then in `base_dir`, the directory of the document that names it, the
/// first that holds it. `None` when none does.
///
/// `roots` are the input roots of a run that reads a copy of its document
/// staged away from where its author wrote it (a build stages it into its
/// output directory), whose children are not beside the copy; a document read
/// where its author wrote it has none, and its children are read from beside
/// it, at every depth. The parse of a document reads its children's metadata
/// here and the run that generates it stages them from here
/// (`sce-codegen generate`), so each finds the document the other does.
pub fn locate_child_document(
    roots: &[PathBuf],
    base_dir: Option<&Path>,
    written: &Path,
) -> Option<PathBuf> {
    roots
        .iter()
        .map(PathBuf::as_path)
        .chain(base_dir)
        .map(|dir| dir.join(written))
        .find(|path| crate::confine::exists(path))
}

/// Where a statechart names a child document it starts — the `src` of an
/// `<invoke>`, or one entry of its `sce:candidates` — as a refusal raised in
/// that child carries it: a `reached-from` site (SCE_ERROR_CONTRACT §2.4).
struct ChildReference {
    location: crate::forge::error::SourceLocation,
    /// The reference as the document spells it, when it is written on the
    /// row `location` names (SCE_ERROR_CONTRACT §3.1.1).
    actual: Option<String>,
}

impl ChildReference {
    /// The reference `written`, a whitespace-separated token of the attribute
    /// value `spelling` holds (the whole of a `src`, one entry of
    /// `sce:candidates`), on the `<invoke>` `elem` of the document labelled
    /// `source_name`: placed where the token is written, or on the `<invoke>`
    /// itself, with no `actual`, when the value cannot be read back to the
    /// text it was written as.
    fn of(
        elem: &roxmltree::Node,
        spelling: Option<&AttributeSpelling>,
        written: &str,
        source_name: &str,
    ) -> Self {
        let token = spelling.and_then(|spelling| {
            let start = token_offset(&spelling.decoded()?, written)?;
            spelling.locate(start..start + written.len())
        });
        match token {
            Some(token) => Self {
                location: crate::forge::error::SourceLocation {
                    file: source_name.to_string(),
                    line: Some(token.row),
                    col: Some(token.col),
                },
                actual: token.on_one_row().map(str::to_string),
            },
            None => {
                let at = elem.document().place_at(elem.range().start);
                Self {
                    location: crate::forge::error::SourceLocation {
                        file: source_name.to_string(),
                        line: Some(at.row),
                        col: Some(at.col),
                    },
                    actual: None,
                }
            }
        }
    }
}

/// Where `token` stands in `value` as a whole whitespace-separated token: the
/// byte offset of the first occurrence that no other character but whitespace
/// touches, so `a.scxml` is not found inside `data.scxml`.
fn token_offset(value: &str, token: &str) -> Option<usize> {
    let separates = |next: Option<char>| next.filter(|c| !c.is_whitespace()).is_none();
    value
        .match_indices(token)
        .map(|(start, _)| start)
        .find(|&start| {
            separates(value[..start].chars().next_back())
                && separates(value[start + token.len()..].chars().next())
        })
}

impl SCXMLParser {
    /// The metadata of the child whose document is `child_path`, which the
    /// document being parsed names at `named_at`.
    ///
    /// A child with no document (`None`) or one that is not there is given an
    /// engine and declares nothing. A child that is there is read with the
    /// include directories this document is read with, as the run that stages
    /// it reads it (`sce-codegen generate`); one that is refused refuses this
    /// document too, with the child's own record — its code, its words, its
    /// row in its own file — carrying `named_at` as the site it was reached
    /// from. Turning that refusal into a child that needs an engine would tell
    /// the author of a parse error, an import that resolves nowhere or a
    /// construct the child may not hold that the child needs a script engine.
    fn parse_child_metadata(
        &self,
        child_path: Option<&Path>,
        named_at: &ChildReference,
        common: &mut InvokeSessionCommon,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        let Some(child_path) = child_path.filter(|path| crate::confine::exists(path)) else {
            common.child_needs_script_engine = true;
            return Ok(());
        };
        let child_model = Self::new()
            .with_include_dirs(self.include_dirs.clone())
            .parse_file(&child_path.to_string_lossy())
            .map_err(|refusal| {
                refusal.reached_through(named_at.location.clone(), named_at.actual.clone())
            })?;
        populate_child_metadata_from_model(&child_model, child_path.parent(), common);
        Ok(())
    }

    /// §scxml-6.4: a hybrid invoke's candidate is a child like any other, so
    /// it is described by the same derivation a static child is — one owner
    /// for "does this document need an engine" and "which names may it be
    /// given".
    ///
    /// A candidate the build does not find (`None`, or a file that is not
    /// there) is answered the way [`Self::parse_child_metadata`] answers a
    /// `src` that is not there: it is given an engine and declares nothing, so
    /// nothing is seeded into it. One that is there and is refused refuses
    /// the document that lists it, as a `src` child does.
    fn populate_candidate_metadata(
        &self,
        candidate_path: Option<&Path>,
        named_at: &ChildReference,
        candidate: &mut crate::model::InvokeCandidate,
    ) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
        let mut common = InvokeSessionCommon::default();
        self.parse_child_metadata(candidate_path, named_at, &mut common)?;
        candidate.child_needs_script_engine = common.child_needs_script_engine;
        candidate.child_static_variables = common.child_static_variables;
        candidate.child_is_static = common.child_is_static;
        candidate.child_declares_host_acts = common.child_declares_host_acts;
        candidate.child_declares_host_duties = common.child_declares_host_duties;
        candidate.child_takes_map_seed = common.child_takes_map_seed;
        candidate.child_judges_saved_maps = common.child_judges_saved_maps;
        candidate.child_keeps_blobs = common.child_keeps_blobs;
        candidate.child_has_send_to_parent = common.child_has_send_to_parent;
        candidate.child_ends_with_done_data = common.child_ends_with_done_data;
        candidate.child_needs_event_scheduler = common.child_needs_event_scheduler;
        candidate.child_mesh = common.child_mesh;
        candidate.child_saves = common.child_saves;
        candidate.child_swift_saves = common.child_swift_saves;
        candidate.child_says_facts = common.child_says_facts;
        candidate.child_reads_position = common.child_reads_position;
        candidate.child_revokes = common.child_revokes;
        candidate.child_receives = common.child_receives;
        candidate.child_stands = common.child_stands;
        Ok(())
    }
}

// ══════════════════════════════════════════════════════════════
// ── Unit tests ───────────────────────────────────────────────
// ══════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The ids the build script wrote into this generator are the ones the template
    /// of the checkout reserves. Turns red if the list loses or misspells one on its
    /// way in, and if the script read another template.
    #[test]
    fn the_reserved_context_ids_are_those_the_template_declares() {
        let templates = crate::template_tree::templates();
        let (_, policy) = templates
            .iter()
            .find(|(name, _)| *name == crate::template_names::CPP_POLICY_TEMPLATE)
            .expect("the template of the C++ policy");
        let read = crate::template_names::context_ids_reserved_by(policy);
        assert!(read.contains("policy"), "{read:?}");
        assert_eq!(
            RESERVED_CONTEXT_IDS,
            read.iter().map(String::as_str).collect::<Vec<_>>()
        );
    }

    /// A document outside the folder a caller confined the generator to is answered as one that is
    /// not there: `parse_file` reads the one named on the command line, a child an `invoke` names
    /// and a candidate, and the same refusal for a file that is there as for one that is not means
    /// that its being there is not said.
    #[test]
    fn a_document_outside_the_confined_folder_is_answered_as_one_that_is_not_there() {
        use crate::confine::{within_for_test, Root};
        let inside = tempfile::TempDir::new().unwrap();
        let outside = tempfile::TempDir::new().unwrap();
        let there = outside.path().join("child.scxml");
        let gone = outside.path().join("gone.scxml");
        std::fs::write(
            &there,
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="c"><final id="c"/></scxml>"#,
        )
        .unwrap();
        let read = |root: Root, path: &Path| {
            within_for_test(root, || {
                SCXMLParser::new().parse_file(&path.to_string_lossy())
            })
        };
        let confined = || Root::named(Some(inside.path().as_os_str()));
        let said = |path: &Path, result: Result<_, crate::forge::error::Located<_>>| -> String {
            format!("{:?}", result.map(|_: SCXMLModel| ()).unwrap_err())
                .replace(&path.display().to_string(), "<document>")
        };

        // The control: without a folder it is read, so this does reach the place.
        assert!(read(Root::Anywhere, &there).is_ok());
        let refused = said(&there, read(confined(), &there));
        let missing = said(&gone, read(confined(), &gone));

        assert_eq!(refused, missing, "the document's being there is said");
        assert!(refused.contains("FileNotFound"), "{refused}");
    }

    /// A child outside the folder is read as one that is not there, which is what an `invoke` of
    /// a child that is missing is told: nothing of the child's own is carried back.
    #[test]
    fn a_child_outside_the_confined_folder_is_read_as_one_that_is_not_there() {
        use crate::confine::{within_for_test, Root};
        let inside = tempfile::TempDir::new().unwrap();
        let outside = tempfile::TempDir::new().unwrap();
        let there = outside.path().join("child.scxml");
        let gone = outside.path().join("gone.scxml");
        std::fs::write(
            &there,
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="c"><final id="c"/></scxml>"#,
        )
        .unwrap();
        let named_at = ChildReference {
            location: crate::forge::error::SourceLocation {
                file: "parent.scxml".to_string(),
                line: Some(1),
                col: Some(1),
            },
            actual: None,
        };
        let read = |root: Root, path: &Path| {
            let mut common = InvokeSessionCommon::default();
            within_for_test(root, || {
                SCXMLParser::new().parse_child_metadata(Some(path), &named_at, &mut common)
            })
            .expect("a child that is read and one that is not there refuse nothing");
            // A child that is not there is given an engine; this one, read,
            // needs none.
            common.child_needs_script_engine
        };
        let confined = || Root::named(Some(inside.path().as_os_str()));

        let free = read(Root::Anywhere, &there);
        let refused = read(confined(), &there);
        let missing = read(confined(), &gone);

        // The control: a child that is read says what it is, and a missing one does not.
        assert_ne!(free, missing, "the child is read without a folder");
        assert_eq!(refused, missing, "the child's being there is said");
    }

    /// Where `needle` starts in `text`, as the 1-based row and column a
    /// record names.
    fn place_of(text: &str, needle: &str) -> (Option<u32>, Option<u32>) {
        let offset = text.find(needle).expect("the text holds the needle");
        let before = &text[..offset];
        let row = before.matches('\n').count() + 1;
        let col = offset - before.rfind('\n').map_or(0, |n| n + 1) + 1;
        (Some(row as u32), Some(col as u32))
    }

    /// One `reached-from` site as a test compares it: the file name, row,
    /// column and actual of the reference.
    type RouteStep = (String, Option<u32>, Option<u32>, Option<String>);

    /// The `reached-from` sites of `refusal`, in the order the refusal
    /// carries them.
    fn route_of(
        refusal: &crate::forge::error::Located<crate::forge::error::ForgeError>,
    ) -> Vec<RouteStep> {
        use crate::forge::error::RelatedRole;
        refusal
            .related()
            .iter()
            .filter(|site| site.role == RelatedRole::ReachedFrom)
            .map(|site| {
                let name = Path::new(&site.location.file)
                    .file_name()
                    .expect("a file name")
                    .to_string_lossy()
                    .into_owned();
                (
                    name,
                    site.location.line,
                    site.location.col,
                    site.actual.clone(),
                )
            })
            .collect()
    }

    /// A child whose `<cancel>` names neither `sendid` nor `sendidexpr`, which
    /// the parse of the child refuses on the `<cancel>`'s row.
    const REFUSED_CHILD: &str = "<?xml version=\"1.0\"?>
<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\" initial=\"c\">
  <state id=\"c\">
    <onentry><cancel/></onentry>
  </state>
</scxml>
";

    /// A child that is there and is refused refuses the statechart that names
    /// it by `src`, with the child's own refusal at the child's own row and
    /// the `src` as the site it was reached from — not a child that needs a
    /// script engine.
    #[test]
    fn a_src_child_that_is_refused_refuses_its_parent_in_its_own_words() {
        let dir = tempfile::TempDir::new().unwrap();
        let parent_text = "<?xml version=\"1.0\"?>
<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\" initial=\"s\">
  <state id=\"s\">
    <invoke id=\"kid\" type=\"http://www.w3.org/TR/scxml/\" src=\"child.scxml\"/>
  </state>
</scxml>
";
        std::fs::write(dir.path().join("child.scxml"), REFUSED_CHILD).unwrap();
        let parent = dir.path().join("parent.scxml");
        std::fs::write(&parent, parent_text).unwrap();

        let refusal = SCXMLParser::new()
            .parse_file(&parent.to_string_lossy())
            .expect_err("a child that is refused refuses its parent");

        assert!(
            refusal.location.file.ends_with("child.scxml"),
            "the refusal is placed in the child: {refusal:?}"
        );
        assert_eq!(
            (refusal.location.line, refusal.location.col),
            place_of(REFUSED_CHILD, "<cancel/>"),
            "at the child's own row: {refusal:?}"
        );
        assert!(
            matches!(
                &refusal.error,
                crate::forge::error::ForgeError::Validation(validation)
                    if matches!(**validation, crate::forge::error::ValidationError::RequireEither { .. })
            ),
            "the child's own refusal, not a stand-in for it: {refusal:?}"
        );
        let (row, col) = place_of(parent_text, "child.scxml");
        assert_eq!(
            route_of(&refusal),
            [(
                "parent.scxml".to_string(),
                row,
                col,
                Some("child.scxml".to_string())
            )],
            "reached from the parent's `src`: {refusal:?}"
        );
    }

    /// A candidate of a hybrid invoke that is there and is refused refuses the
    /// statechart that lists it, reached from its own entry of
    /// `sce:candidates`.
    #[test]
    fn a_candidate_that_is_refused_refuses_the_statechart_that_lists_it() {
        let dir = tempfile::TempDir::new().unwrap();
        let parent_text = "<?xml version=\"1.0\"?>
<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" version=\"1.0\" initial=\"s\" datamodel=\"ecmascript\">
  <datamodel><data id=\"which\" expr=\"'fine.scxml'\"/></datamodel>
  <state id=\"s\">
    <invoke type=\"http://www.w3.org/TR/scxml/\" srcexpr=\"which\"
            sce:candidates=\"fine.scxml child.scxml\"/>
  </state>
</scxml>
";
        std::fs::write(
            dir.path().join("fine.scxml"),
            "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\" initial=\"f\"><final id=\"f\"/></scxml>",
        )
        .unwrap();
        std::fs::write(dir.path().join("child.scxml"), REFUSED_CHILD).unwrap();
        let parent = dir.path().join("parent.scxml");
        std::fs::write(&parent, parent_text).unwrap();

        let refusal = SCXMLParser::new()
            .parse_file(&parent.to_string_lossy())
            .expect_err("a candidate that is refused refuses the statechart that lists it");

        assert!(
            refusal.location.file.ends_with("child.scxml"),
            "the refusal is placed in the candidate: {refusal:?}"
        );
        let (row, col) = place_of(parent_text, "child.scxml");
        assert_eq!(
            route_of(&refusal),
            [(
                "parent.scxml".to_string(),
                row,
                col,
                Some("child.scxml".to_string())
            )],
            "reached from the candidate's own entry, not the first one: {refusal:?}"
        );
    }

    /// A refusal two children down carries the whole route, the document the
    /// parse began with first.
    #[test]
    fn a_refusal_in_a_grandchild_carries_the_route_outermost_first() {
        let dir = tempfile::TempDir::new().unwrap();
        let invoking = |src: &str| {
            format!(
                "<?xml version=\"1.0\"?>
<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\" initial=\"s\">
  <state id=\"s\">
    <invoke type=\"http://www.w3.org/TR/scxml/\" src=\"{src}\"/>
  </state>
</scxml>
"
            )
        };
        let parent_text = invoking("child.scxml");
        let child_text = invoking("grandchild.scxml");
        std::fs::write(dir.path().join("grandchild.scxml"), REFUSED_CHILD).unwrap();
        std::fs::write(dir.path().join("child.scxml"), &child_text).unwrap();
        let parent = dir.path().join("parent.scxml");
        std::fs::write(&parent, &parent_text).unwrap();

        let refusal = SCXMLParser::new()
            .parse_file(&parent.to_string_lossy())
            .expect_err("a grandchild that is refused refuses its grandparent");

        assert!(
            refusal.location.file.ends_with("grandchild.scxml"),
            "{refusal:?}"
        );
        let (parent_row, parent_col) = place_of(&parent_text, "child.scxml");
        let (child_row, child_col) = place_of(&child_text, "grandchild.scxml");
        assert_eq!(
            route_of(&refusal),
            [
                (
                    "parent.scxml".to_string(),
                    parent_row,
                    parent_col,
                    Some("child.scxml".to_string())
                ),
                (
                    "child.scxml".to_string(),
                    child_row,
                    child_col,
                    Some("grandchild.scxml".to_string())
                ),
            ],
            "{refusal:?}"
        );
    }

    /// A child is read with the include directories its parent is read with,
    /// as the run that stages the child reads it: a fragment the child
    /// includes from one of them is found, and the child says what it is.
    #[test]
    fn a_child_is_read_with_its_parents_include_directories() {
        let documents = tempfile::TempDir::new().unwrap();
        let fragments = tempfile::TempDir::new().unwrap();
        std::fs::write(
            fragments.path().join("frag.xml"),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<fragment><transition event=\"tick\" target=\"b\" xmlns=\"http://www.w3.org/2005/07/scxml\"/></fragment>
",
        )
        .unwrap();
        std::fs::write(
            documents.path().join("child.scxml"),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:xi=\"http://www.w3.org/2001/XInclude\" version=\"1.0\" initial=\"a\">
  <state id=\"a\"><xi:include href=\"frag.xml\"/></state>
  <final id=\"b\"/>
</scxml>
",
        )
        .unwrap();
        let parent = documents.path().join("parent.scxml");
        std::fs::write(
            &parent,
            "<?xml version=\"1.0\"?>
<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\" initial=\"s\">
  <state id=\"s\">
    <invoke id=\"kid\" type=\"http://www.w3.org/TR/scxml/\" src=\"child.scxml\"/>
  </state>
</scxml>
",
        )
        .unwrap();

        let model = SCXMLParser::new()
            .with_include_dirs(vec![fragments.path().to_path_buf()])
            .parse_file(&parent.to_string_lossy())
            .unwrap_or_else(|refusal| panic!("the child's fragment is found: {refusal:?}"));
        let child = model
            .invokes
            .iter()
            .find_map(|invoke| match invoke {
                Invoke::Scxml(info) => Some(info),
                _ => None,
            })
            .expect("the parent invokes its child");
        assert!(
            !child.common.child_needs_script_engine,
            "a child read whole is no child that needs an engine"
        );
    }

    /// Every state the accept-side naming rule catches is reported, once:
    /// the record names the first in document order on its row, and the
    /// rest ride `related`, each on its own row — one declaration repairs
    /// them all, so one record, but a consumer still has to find each.
    #[test]
    fn accept_side_states_are_refused_once_with_the_rest_related() {
        use crate::forge::error::RelatedRole;
        let err = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="Accepting">
  <state id="Accepting" initial="Accepting.AwaitingInitSyn">
    <state id="Accepting.AwaitingInitSyn"/>
  </state>
</scxml>"#,
                "t.scxml",
            )
            .expect_err("accept-side state names without the role are refused");
        // Where each id begins (SCE_ERROR_CONTRACT.md §2.2): `  <state id="`
        // is thirteen columns, and the nested state's row is indented by two
        // more.
        assert_eq!(
            (err.location.line, err.location.col),
            (Some(2), Some(14)),
            "{err:?}"
        );
        type Site<'a> = (RelatedRole, Option<u32>, Option<u32>, Option<&'a str>);
        let related: Vec<Site> = err
            .related()
            .iter()
            .map(|site| {
                (
                    site.role,
                    site.location.line,
                    site.location.col,
                    site.actual.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            related,
            [(
                RelatedRole::AlsoRefused,
                Some(3),
                Some(16),
                Some("Accepting.AwaitingInitSyn")
            )]
        );
    }

    // ── the state a null data model refusal names ────────────

    /// The `state` a null data model refusal names, for a document whose
    /// root holds `body`. It is one of the record's key fragments, so it
    /// decides which refusals share an `id`.
    fn state_the_null_datamodel_refusal_names(body: &str) -> String {
        let err = SCXMLParser::new()
            .parse_string(
                &format!(
                    r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" initial="outer">
{body}
</scxml>"#
                ),
                "t.scxml",
            )
            .expect_err("the null data model refuses the construct");
        match &err.error {
            crate::forge::error::ForgeError::Scxml(refusal) => match refusal.as_ref() {
                ScxmlSemanticError::NullDatamodelForbidsConstruct { state, .. } => state.clone(),
                other => panic!("expected a null data model refusal, got {other:?}"),
            },
            other => panic!("expected an SCXML refusal, got {other:?}"),
        }
    }

    /// A `<final>` is a state, so what its `<onentry>` holds is its own.
    /// The refusal used to name the state around it, and so shared its
    /// `id` with the same construct in that state's own `<onentry>`.
    #[test]
    fn a_refusal_in_a_final_state_names_the_final_state() {
        assert_eq!(
            state_the_null_datamodel_refusal_names(
                r#"<state id="outer" initial="work">
  <state id="work"><transition event="go" target="f"/></state>
  <final id="f"><onentry><assign location="x" expr="1"/></onentry></final>
</state>"#
            ),
            "f"
        );
    }

    /// A top-level `<final>` has no state around it, and the refusal of
    /// its `<donedata>` named none at all.
    #[test]
    fn a_refusal_in_a_top_level_final_states_donedata_names_that_state() {
        assert_eq!(
            state_the_null_datamodel_refusal_names(
                r#"<state id="outer"><transition event="go" target="f"/></state>
<final id="f"><donedata><param name="code" expr="7"/></donedata></final>"#
            ),
            "f"
        );
    }

    #[test]
    fn a_refusal_names_the_nearest_state_holding_it() {
        assert_eq!(
            state_the_null_datamodel_refusal_names(
                r#"<state id="outer" initial="inner">
  <state id="inner"><onentry><assign location="x" expr="1"/></onentry></state>
</state>"#
            ),
            "inner"
        );
        assert_eq!(
            state_the_null_datamodel_refusal_names(
                r#"<parallel id="outer">
  <onentry><assign location="x" expr="1"/></onentry>
  <state id="a"/>
  <state id="b"/>
</parallel>"#
            ),
            "outer"
        );
    }

    #[test]
    fn a_refusal_at_document_scope_names_no_state() {
        assert_eq!(
            state_the_null_datamodel_refusal_names(
                r#"<datamodel><data id="x"/></datamodel>
<state id="outer"/>"#
            ),
            ""
        );
    }

    // ── <donedata><content> read as a value ──────────────────

    /// The `<content>` of the final state `done`, under `datamodel`.
    fn donedata_content(datamodel: &str, content: &str) -> crate::model::DoneDataContent {
        let model = SCXMLParser::new()
            .parse_string(
                &format!(
                    r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="{datamodel}" initial="done">
  <final id="done"><donedata><content>{content}</content></donedata></final>
</scxml>"#
                ),
                "t.scxml",
            )
            .expect("the document parses");
        model.states["done"]
            .donedata
            .clone()
            .expect("the final state has donedata")
            .content
    }

    /// Element children are the value, as they are for `<data>`: a
    /// `<content>` holding only XML used to read as no content at all. The
    /// fragment declares the default namespace it inherits from the
    /// document, as every inline XML value does.
    #[test]
    fn xml_content_is_the_done_events_value() {
        let content = r#"<result code="7">finished</result>"#;
        let xml = r#"<result xmlns="http://www.w3.org/2005/07/scxml" code="7">finished</result>"#;
        match donedata_content("ecmascript", content) {
            crate::model::DoneDataContent::InlineText(text) => assert_eq!(text, xml),
            other => panic!("expected the XML as inline text, got {other:?}"),
        }
        // The Null data model reads the same children by the same reading.
        match donedata_content("null", content) {
            crate::model::DoneDataContent::InlineText(text) => assert_eq!(text, xml),
            other => panic!("expected the XML as inline text, got {other:?}"),
        }
    }

    #[test]
    fn text_content_is_still_read_as_text() {
        match donedata_content("ecmascript", "  inline payload  ") {
            crate::model::DoneDataContent::InlineText(text) => assert_eq!(text, "inline payload"),
            other => panic!("expected inline text, got {other:?}"),
        }
    }

    // ── parse_delay_to_us ────────────────────────────────────

    /// tests/durations/css2_time.json: the cases every engine's delay reader
    /// is measured against. The build reads a static `delay` once for the
    /// channels that schedule from `delay_us`, so it is held to them too.
    #[test]
    fn a_static_delay_is_read_as_the_one_css2_time() {
        let path = format!("{}/../tests/durations/css2_time.json", crate::PACKAGE_DIR);
        let table: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(path).expect("the shared duration table"),
        )
        .expect("the table is JSON");
        let cases = table["cases"].as_array().expect("the table has cases");
        assert!(cases.len() >= 20, "the table lost cases: {}", cases.len());
        for case in cases {
            let name = case["name"].as_str().expect("a case's name is a string");
            let text = case["text"].as_str().expect("a case's text is a string");
            let want = case["us"].as_i64();
            assert_eq!(parse_delay_to_us(text), want, "{name}: {text:?}");
        }
    }

    // ── is_pure_in_predicate ─────────────────────────────────

    #[test]
    fn pure_in_single() {
        assert!(is_pure_in_predicate("In('s1')"));
    }

    #[test]
    fn pure_in_double_quotes() {
        assert!(is_pure_in_predicate("In(\"s1\")"));
    }

    #[test]
    fn pure_in_conjunction() {
        assert!(is_pure_in_predicate("In('s1') && In('s2')"));
    }

    #[test]
    fn pure_in_disjunction() {
        assert!(is_pure_in_predicate("In('s1') || In('s2')"));
    }

    #[test]
    fn pure_in_negation() {
        assert!(is_pure_in_predicate("!In('s1')"));
    }

    #[test]
    fn pure_in_complex_boolean() {
        assert!(is_pure_in_predicate("(In('s1') && !In('s2')) || In('s3')"));
    }

    #[test]
    fn not_pure_in_empty() {
        assert!(!is_pure_in_predicate(""));
    }

    #[test]
    fn not_pure_in_no_in_call() {
        assert!(!is_pure_in_predicate("x > 5"));
    }

    #[test]
    fn not_pure_in_mixed_with_ecmascript() {
        assert!(!is_pure_in_predicate("In('s1') && x > 5"));
    }

    #[test]
    fn not_pure_in_bare_variable() {
        assert!(!is_pure_in_predicate("In('s1') && someVar"));
    }

    // ── convert_in_to_cpp / convert_in_to_kotlin ─────────────

    #[test]
    fn convert_in_cpp_single() {
        assert_eq!(
            convert_in_to_cpp("In('active')"),
            "this->isStateActive(\"active\")"
        );
    }

    #[test]
    fn convert_in_cpp_conjunction() {
        assert_eq!(
            convert_in_to_cpp("In('s1') && In('s2')"),
            "this->isStateActive(\"s1\") && this->isStateActive(\"s2\")"
        );
    }

    #[test]
    fn convert_in_cpp_double_quotes() {
        assert_eq!(
            convert_in_to_cpp("In(\"running\")"),
            "this->isStateActive(\"running\")"
        );
    }

    #[test]
    fn convert_in_kotlin_single() {
        assert_eq!(
            convert_in_to_kotlin("In('active')"),
            "isStateActive(\"active\")"
        );
    }

    #[test]
    fn convert_in_kotlin_negation() {
        assert_eq!(
            convert_in_to_kotlin("!In('idle')"),
            "!isStateActive(\"idle\")"
        );
    }

    // ── check_expression_needs ───────────────────────────────

    #[test]
    fn expr_needs_empty() {
        assert_eq!(check_expression_needs(""), (false, false));
    }

    #[test]
    fn expr_needs_cpp_prefix_no_engine() {
        assert_eq!(check_expression_needs("cpp:someExpr"), (false, false));
    }

    #[test]
    fn expr_needs_kt_prefix_no_engine() {
        assert_eq!(check_expression_needs("kt:someExpr"), (false, false));
    }

    #[test]
    fn expr_needs_pure_in_no_engine() {
        let (needs_engine, has_in) = check_expression_needs("In('s1')");
        assert!(!needs_engine);
        assert!(has_in);
    }

    #[test]
    fn expr_needs_mixed_in_requires_engine() {
        let (needs_engine, has_in) = check_expression_needs("In('s1') && x > 5");
        assert!(needs_engine);
        assert!(has_in);
    }

    #[test]
    fn expr_needs_typeof_requires_engine() {
        let (needs_engine, _) = check_expression_needs("typeof x === 'number'");
        assert!(needs_engine);
    }

    #[test]
    fn expr_needs_event_dot_requires_engine() {
        let (needs_engine, _) = check_expression_needs("_event.data");
        assert!(needs_engine);
    }

    #[test]
    fn expr_needs_underscore_system_var() {
        let (needs_engine, _) = check_expression_needs("_sessionid");
        assert!(needs_engine);
    }

    #[test]
    fn expr_needs_comparison_operators() {
        assert!(check_expression_needs("x == 5").0);
        assert!(check_expression_needs("x != 5").0);
        assert!(check_expression_needs("x === 5").0);
        assert!(check_expression_needs("x !== 5").0);
        assert!(check_expression_needs("x < 5").0);
        assert!(check_expression_needs("x > 5").0);
        assert!(check_expression_needs("x <= 5").0);
        assert!(check_expression_needs("x >= 5").0);
    }

    #[test]
    fn expr_needs_logical_operators() {
        assert!(check_expression_needs("a && b").0);
        assert!(check_expression_needs("a || b").0);
    }

    /// A string literal is decided here, not by the data model.
    ///
    /// This asserted the opposite while the classifier looked for a
    /// quote character: a literal was sent to an engine because it
    /// *contained* something the list recognised. ECMA-262 9.2 gives it
    /// a value with nothing bound, so W3C test 449 — `cond="'foo'"`,
    /// "test that ecmascript objects are converted to booleans inside
    /// cond" — is a pure-static machine.
    #[test]
    fn expr_string_literal_is_decided_here() {
        assert!(!check_expression_needs("'hello'").0);
        assert!(!check_expression_needs("\"hello\"").0);
        assert!(!check_expression_needs("''").0);
    }

    #[test]
    fn expr_needs_reserved_keyword() {
        assert!(check_expression_needs("return").0);
        assert!(check_expression_needs("if(true)").0);
    }

    /// A name that merely begins with a reserved word is an identifier,
    /// and an identifier needs the data model like any other.
    ///
    /// The boundary this checks used to decide something else: a name
    /// that did *not* match the keyword list fell through to "native"
    /// and was emitted as target-language source. `ifelse` is a
    /// perfectly good `<data id>`, and the question a classifier can
    /// answer about it is not whether it looks like a keyword.
    #[test]
    fn expr_a_name_beginning_with_a_keyword_is_still_a_name() {
        assert!(check_expression_needs("ifelse").0);
        assert!(check_expression_needs("if_something").0);
    }

    /// A bare identifier needs the data model.
    ///
    /// This test asserted the defect in as many words — *"a bare
    /// identifier without operators/keywords should not need engine"* —
    /// and what that licensed was Rust `if myVariable {`, naming
    /// nothing, with `check` answering exit 0. A name is precisely what
    /// only the data model holds.
    #[test]
    fn expr_a_bare_identifier_needs_the_datamodel() {
        assert_eq!(check_expression_needs("myVariable"), (true, false));
    }

    // ── static_string_literal ───────────────────────────────────

    #[test]
    fn static_string_single_quotes() {
        assert_eq!(static_string_literal("'hello'").as_deref(), Some("hello"));
    }

    #[test]
    fn static_string_double_quotes() {
        assert_eq!(static_string_literal("\"hello\"").as_deref(), Some("hello"));
    }

    #[test]
    fn static_string_with_whitespace() {
        assert_eq!(
            static_string_literal("  'hello'  ").as_deref(),
            Some("hello")
        );
    }

    #[test]
    fn static_string_empty_quoted() {
        assert_eq!(static_string_literal("''").as_deref(), Some(""));
    }

    #[test]
    fn static_string_mismatched_quotes() {
        assert_eq!(static_string_literal("'hello\""), None);
        assert_eq!(static_string_literal("\"hello'"), None);
    }

    #[test]
    fn static_string_too_short() {
        assert_eq!(static_string_literal("x"), None);
        assert_eq!(static_string_literal(""), None);
    }

    #[test]
    fn static_string_no_quotes() {
        assert_eq!(static_string_literal("hello"), None);
    }

    // ── protect_context_strings / restore_context_strings ─────

    #[test]
    fn protect_restore_roundtrip() {
        let code = r#"hardware.powerOff("reason") && sensor.read('temp')"#;
        let (protected, literals) = protect_context_strings(code);
        assert!(!protected.contains("\"reason\""));
        assert!(!protected.contains("'temp'"));
        assert!(protected.contains("__STRING_PLACEHOLDER_0__"));
        assert!(protected.contains("__STRING_PLACEHOLDER_1__"));
        let restored = restore_context_strings(&protected, &literals);
        assert_eq!(restored, code);
    }

    #[test]
    fn protect_no_strings() {
        let code = "hardware.powerOff()";
        let (protected, literals) = protect_context_strings(code);
        assert_eq!(protected, code);
        assert!(literals.is_empty());
    }

    #[test]
    fn protect_escaped_quotes() {
        let code = r#"x.call("escaped \" quote")"#;
        let (protected, literals) = protect_context_strings(code);
        assert_eq!(literals.len(), 1);
        let restored = restore_context_strings(&protected, &literals);
        assert_eq!(restored, code);
    }

    // ── transform_cpp_code_with_named_contexts ───────────────

    #[test]
    fn cpp_transform_simple_context() {
        let mut ids = BTreeSet::new();
        ids.insert("hardware".to_string());
        let result = transform_cpp_code_with_named_contexts("hardware.powerOff()", &ids);
        assert_eq!(result, "this->hardware_->powerOff()");
    }

    #[test]
    fn cpp_transform_multiple_contexts() {
        let mut ids = BTreeSet::new();
        ids.insert("hw".to_string());
        ids.insert("sensor".to_string());
        let result = transform_cpp_code_with_named_contexts("hw.reset() && sensor.read()", &ids);
        assert_eq!(result, "this->hw_->reset() && this->sensor_->read()");
    }

    #[test]
    fn cpp_transform_preserves_string_literals() {
        let mut ids = BTreeSet::new();
        ids.insert("hw".to_string());
        let result = transform_cpp_code_with_named_contexts(r#"hw.log("hw.error")"#, &ids);
        // "hw.error" inside quotes must NOT be transformed
        assert_eq!(result, r#"this->hw_->log("hw.error")"#);
    }

    #[test]
    fn cpp_transform_empty_ids() {
        let ids = BTreeSet::new();
        let result = transform_cpp_code_with_named_contexts("hardware.powerOff()", &ids);
        assert_eq!(result, "hardware.powerOff()");
    }

    // ── transform_kt_code_with_named_contexts ────────────────

    #[test]
    fn kt_transform_snake_to_camel() {
        let mut ids = BTreeSet::new();
        ids.insert("my_hardware".to_string());
        let result = transform_kt_code_with_named_contexts("my_hardware.powerOff()", &ids);
        assert_eq!(result, "myHardware.powerOff()");
    }

    #[test]
    fn kt_transform_already_camel_no_change() {
        let mut ids = BTreeSet::new();
        ids.insert("hardware".to_string());
        // "hardware" → camelCase is still "hardware", no rename needed
        let result = transform_kt_code_with_named_contexts("hardware.powerOff()", &ids);
        assert_eq!(result, "hardware.powerOff()");
    }

    #[test]
    fn kt_transform_preserves_string_literals() {
        let mut ids = BTreeSet::new();
        ids.insert("my_obj".to_string());
        let result = transform_kt_code_with_named_contexts(r#"my_obj.call("my_obj")"#, &ids);
        // Inside quotes should not be transformed
        assert_eq!(result, r#"myObj.call("my_obj")"#);
    }

    // ── finalize_script ──────────────────────────────────────

    fn assign(location: &str, expr: &str) -> Action {
        Action {
            action_type: "assign".to_string(),
            location: location.to_string(),
            expr: expr.to_string(),
            ..Default::default()
        }
    }

    /// The script `finalize_script` writes, or the kind of the element it
    /// answers instead.
    fn script_of(actions: &[Action]) -> Result<String, String> {
        finalize_script(actions).map_err(|action| action.action_type.clone())
    }

    fn raise(event: &str) -> Action {
        Action {
            action_type: "raise".to_string(),
            event: event.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn finalize_script_of_no_content_is_empty() {
        assert_eq!(script_of(&[]), Ok(String::new()));
    }

    #[test]
    fn finalize_script_assign() {
        assert_eq!(script_of(&[assign("x", "5")]), Ok("x = 5;".to_string()));
    }

    #[test]
    fn finalize_script_script() {
        let action = Action {
            action_type: "script".to_string(),
            content: "doSomething();".to_string(),
            ..Default::default()
        };
        assert_eq!(script_of(&[action]), Ok("doSomething();".to_string()));
    }

    #[test]
    fn finalize_script_log_with_label() {
        let action = Action {
            action_type: "log".to_string(),
            label: "debug".to_string(),
            expr: "x".to_string(),
            ..Default::default()
        };
        assert_eq!(
            script_of(&[action]),
            Ok("console.log(\"debug: \" + x);".to_string())
        );
    }

    #[test]
    fn finalize_script_log_without_label() {
        let action = Action {
            action_type: "log".to_string(),
            expr: "x".to_string(),
            ..Default::default()
        };
        assert_eq!(script_of(&[action]), Ok("console.log(x);".to_string()));
    }

    /// A `<log>` of a label alone logs the label; the old lowering wrote
    /// nothing for it. Turns red if the label-only arm is dropped.
    #[test]
    fn finalize_script_log_of_a_label_alone_logs_it() {
        let action = Action {
            action_type: "log".to_string(),
            label: "seen".to_string(),
            ..Default::default()
        };
        assert_eq!(
            script_of(&[action]),
            Ok("console.log(\"seen\");".to_string())
        );
    }

    /// A quote in a label is text of the string literal, not its end. Turns
    /// red if the label is written between quotes unescaped.
    #[test]
    fn finalize_script_log_label_is_a_string_literal() {
        let action = Action {
            action_type: "log".to_string(),
            label: "say \"hi\"".to_string(),
            expr: "x".to_string(),
            ..Default::default()
        };
        assert_eq!(
            script_of(&[action]),
            Ok("console.log(\"say \\\"hi\\\": \" + x);".to_string())
        );
    }

    #[test]
    fn finalize_script_if_then_else() {
        let action = Action {
            action_type: "if".to_string(),
            cond: "x > 0".to_string(),
            then_actions: vec![assign("y", "1")],
            else_actions: vec![assign("y", "0")],
            ..Default::default()
        };
        assert_eq!(
            script_of(&[action]),
            Ok("if (x > 0) { y = 1; } else { y = 0; }".to_string())
        );
    }

    #[test]
    fn finalize_script_multiple_actions() {
        assert_eq!(
            script_of(&[assign("x", "1"), assign("y", "2")]),
            Ok("x = 1; y = 2;".to_string())
        );
    }

    /// The defect this replaces: a `<raise>` had no arm and was left out of
    /// the script, so the body ran without it. Turns red if an element with
    /// no statement is skipped rather than answered.
    #[test]
    fn finalize_script_answers_a_raise_instead_of_leaving_it_out() {
        let actions = [assign("x", "1"), raise("back"), assign("y", "2")];
        let refused = finalize_script(&actions).expect_err("a raise has no statement");
        assert_eq!(refused.action_type, "raise");
        assert_eq!(refused.event, "back");
    }

    /// An element nested in an `<if>` is answered as one written beside it.
    /// Turns red if a branch's script is taken without asking it.
    #[test]
    fn finalize_script_answers_an_element_nested_in_an_if() {
        let send = Action {
            action_type: "send".to_string(),
            event: "out".to_string(),
            ..Default::default()
        };
        let action = Action {
            action_type: "if".to_string(),
            cond: "x > 0".to_string(),
            then_actions: vec![assign("y", "1")],
            else_actions: vec![send],
            ..Default::default()
        };
        let refused =
            finalize_script(std::slice::from_ref(&action)).expect_err("a send has no statement");
        assert_eq!(refused.action_type, "send");
    }

    /// An `<assign>` of in-line content, a `<foreach>`, a `<cancel>` and a
    /// native `<script>` block each have no statement. Turns red if any of
    /// them is written as script or skipped.
    #[test]
    fn finalize_script_answers_every_element_it_has_no_statement_for() {
        let unscripted = [
            Action {
                action_type: "assign".to_string(),
                location: "x".to_string(),
                content: "21".to_string(),
                ..Default::default()
            },
            Action {
                action_type: "foreach".to_string(),
                array: "items".to_string(),
                item: "item".to_string(),
                ..Default::default()
            },
            Action {
                action_type: "cancel".to_string(),
                sendid: "s1".to_string(),
                ..Default::default()
            },
            Action {
                action_type: "script".to_string(),
                content: "host();".to_string(),
                is_cpp_function: true,
                ..Default::default()
            },
        ];
        for action in &unscripted {
            let refused = finalize_script(std::slice::from_ref(action))
                .expect_err("the element has no statement");
            assert_eq!(refused.action_type, action.action_type);
        }
    }

    // ── actions_contain_event_metadata ────────────────────────

    #[test]
    fn event_metadata_empty_actions() {
        assert!(!actions_contain_event_metadata(&[]));
    }

    #[test]
    fn event_metadata_in_if_cond() {
        let action = Action {
            action_type: "if".to_string(),
            cond: "_event.data > 0".to_string(),
            ..Default::default()
        };
        assert!(actions_contain_event_metadata(&[action]));
    }

    #[test]
    fn event_metadata_in_nested_then() {
        let inner = Action {
            action_type: "if".to_string(),
            cond: "_event.type == 'error'".to_string(),
            ..Default::default()
        };
        let outer = Action {
            action_type: "if".to_string(),
            cond: "x > 0".to_string(),
            then_actions: vec![inner],
            ..Default::default()
        };
        assert!(actions_contain_event_metadata(&[outer]));
    }

    #[test]
    fn event_metadata_in_elseif_branch() {
        let action = Action {
            action_type: "if".to_string(),
            cond: "x > 0".to_string(),
            elseif_branches: vec![ElseIfBranch {
                cond: "_event.name".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(actions_contain_event_metadata(&[action]));
    }

    #[test]
    fn event_metadata_in_foreach() {
        let inner = Action {
            action_type: "if".to_string(),
            cond: "_event.data".to_string(),
            ..Default::default()
        };
        let foreach = Action {
            action_type: "foreach".to_string(),
            actions: vec![inner],
            ..Default::default()
        };
        assert!(actions_contain_event_metadata(&[foreach]));
    }

    #[test]
    fn event_metadata_no_match() {
        let action = Action {
            action_type: "if".to_string(),
            cond: "x > 0".to_string(),
            then_actions: vec![Action {
                action_type: "assign".to_string(),
                location: "y".to_string(),
                expr: "1".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(!actions_contain_event_metadata(&[action]));
    }

    // ── collect_parent_send_events ───────────────────────────

    #[test]
    fn collect_parent_events_basic() {
        let action = Action {
            action_type: "send".to_string(),
            target: "#_parent".to_string(),
            event: "done".to_string(),
            ..Default::default()
        };
        let mut events = BTreeSet::new();
        collect_parent_send_events(&[action], &mut events);
        assert_eq!(events.len(), 1);
        assert!(events.contains("done"));
    }

    #[test]
    fn collect_parent_events_ignores_non_parent() {
        let action = Action {
            action_type: "send".to_string(),
            target: "#other".to_string(),
            event: "done".to_string(),
            ..Default::default()
        };
        let mut events = BTreeSet::new();
        collect_parent_send_events(&[action], &mut events);
        assert!(events.is_empty());
    }

    #[test]
    fn collect_parent_events_ignores_empty_event() {
        let action = Action {
            action_type: "send".to_string(),
            target: "#_parent".to_string(),
            event: "".to_string(),
            ..Default::default()
        };
        let mut events = BTreeSet::new();
        collect_parent_send_events(&[action], &mut events);
        assert!(events.is_empty());
    }

    #[test]
    fn collect_parent_events_nested_in_if() {
        let send = Action {
            action_type: "send".to_string(),
            target: "#_parent".to_string(),
            event: "child.done".to_string(),
            ..Default::default()
        };
        let if_action = Action {
            action_type: "if".to_string(),
            cond: "true".to_string(),
            then_actions: vec![send],
            ..Default::default()
        };
        let mut events = BTreeSet::new();
        collect_parent_send_events(&[if_action], &mut events);
        assert!(events.contains("child.done"));
    }

    #[test]
    fn collect_parent_events_deduplicates() {
        let a1 = Action {
            action_type: "send".to_string(),
            target: "#_parent".to_string(),
            event: "same".to_string(),
            ..Default::default()
        };
        let a2 = a1.clone();
        let mut events = BTreeSet::new();
        collect_parent_send_events(&[a1, a2], &mut events);
        assert_eq!(events.len(), 1);
    }

    // ── parse_string (integration-level) ─────────────────────

    #[test]
    fn parse_minimal_scxml() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert_eq!(model.initial, "s1");
        assert!(model.states.contains_key("s1"));
    }

    #[test]
    fn parse_with_datamodel() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" datamodel="ecmascript">
            <datamodel>
                <data id="x" expr="0"/>
                <data id="y" expr="'hello'"/>
            </datamodel>
            <state id="s1"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert_eq!(model.variables.len(), 2);
        assert_eq!(model.variables[0].id, "x");
        assert_eq!(model.variables[1].id, "y");
    }

    /// A `<param>` whose `expr` is one string literal is pasted at build time
    /// as the literal's VALUE, its escapes read as ECMAScript reads them: the
    /// identity escape `\d` is `d`, and `\\` is one backslash. A join of two
    /// literals is an expression, evaluated where every expression is, and is
    /// not pasted; nor is a literal the decoder refuses.
    #[test]
    fn a_static_param_is_the_value_of_its_literal() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="ecmascript">
            <state id="s">
                <onentry>
                    <send event="e" target="#_internal">
                        <param name="identity" expr="'c\d'"/>
                        <param name="backslash" expr="'c\\d'"/>
                        <param name="quoted" expr="&quot;it's&quot;"/>
                        <param name="joined" expr="'a' + 'b'"/>
                        <param name="lone" expr="'\uD800'"/>
                    </send>
                </onentry>
            </state>
        </scxml>"##;
        let model = SCXMLParser::new().parse_string(scxml, "test").unwrap();
        let send = &model.states["s"].on_entry_blocks[0][0];
        let read: Vec<(&str, bool, &str)> = send
            .params
            .iter()
            .map(|p| {
                (
                    p.name.as_str(),
                    p.is_static_literal,
                    p.static_value.as_str(),
                )
            })
            .collect();
        assert_eq!(
            read,
            [
                ("identity", true, "cd"),
                ("backslash", true, "c\\d"),
                ("quoted", true, "it's"),
                ("joined", false, ""),
                ("lone", false, ""),
            ]
        );
    }

    #[test]
    fn the_actions_of_a_block_are_its_executable_content() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                              xmlns:other="urn:other" version="1.0" initial="s1" datamodel="sce-static">
            <state id="s1">
                <onentry>
                    <!-- a comment -->
                    <raise event="e"/>
                    <other:thing/>
                    <sce:action name="greet" effect="notice"/>
                    <raise event="e"/>
                </onentry>
                <transition event="e" target="s2"/>
            </state>
            <final id="s2"/>
        </scxml>"#;
        let model = SCXMLParser::new().parse_string(scxml, "test").unwrap();
        let doc = crate::nesting::document(scxml).unwrap();
        let block = doc
            .descendants()
            .find(|node| node.tag_name().name() == "onentry")
            .unwrap();
        let ours: Vec<(u32, u32)> = block
            .children()
            .filter(is_executable_content)
            .map(|child| {
                let pos = doc.text_pos_at(child.range().start);
                (pos.row, pos.col)
            })
            .collect();
        let read: Vec<(u32, u32)> = model.states["s1"].on_entry_blocks[0]
            .iter()
            .map(|action| {
                let loc = action.source_location.as_ref().unwrap();
                (loc.line.unwrap(), loc.col.unwrap())
            })
            .collect();
        assert_eq!(
            ours, read,
            "the predicate and the reader take the same children"
        );
        assert_eq!(read.len(), 3);
    }

    #[test]
    fn parse_transitions() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <transition event="go" target="s2"/>
            </state>
            <final id="s2"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let s1 = &model.states["s1"];
        assert_eq!(s1.transitions.len(), 1);
        assert_eq!(s1.transitions[0].event, "go");
        assert_eq!(s1.transitions[0].target, "s2");
    }

    #[test]
    fn parse_parallel_states() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
            <parallel id="p">
                <state id="r1"><state id="r1a"/></state>
                <state id="r2"><state id="r2a"/></state>
            </parallel>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert!(model.states["p"].is_parallel);
        assert!(model.has_parallel_states);
    }

    /// §scxml-3.14: a state element that names no id is given one, and is parsed and descended
    /// into like any other. It used to be skipped with everything inside it, so a `<parallel>`
    /// written without an id lost every region and nothing said so.
    #[test]
    fn a_parallel_without_an_id_keeps_its_regions() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="outer">
            <state id="outer">
                <parallel>
                    <state id="r1" initial="r1a">
                        <state id="r1a"><transition event="go" target="r1b"/></state>
                        <state id="r1b"/>
                    </state>
                    <state id="r2"><state id="r2a"/></state>
                </parallel>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        for id in ["outer", "r1", "r1a", "r1b", "r2", "r2a"] {
            assert!(model.states.contains_key(id), "state {id} was dropped");
        }
        let parallels: Vec<_> = model.states.values().filter(|s| s.is_parallel).collect();
        assert_eq!(1, parallels.len(), "the parallel itself was dropped");
        assert_eq!(Some("outer"), parallels[0].parent.as_deref());
        assert_eq!(
            Some(parallels[0].id.as_str()),
            model.states["r1"].parent.as_deref()
        );
        assert_eq!(
            Some(parallels[0].id.as_str()),
            model.states["r2"].parent.as_deref()
        );
        assert!(
            model.states["r1a"]
                .transitions
                .iter()
                .any(|t| t.event == "go"),
            "a transition inside the region was dropped"
        );
    }

    /// Every kind of state element is covered, not only `<parallel>`: the four parse sites each
    /// had their own skip.
    #[test]
    fn a_state_final_and_history_without_an_id_are_given_one() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="top">
            <state id="top">
                <state initial="inner"><state id="inner"/></state>
                <history type="shallow"><transition target="inner"/></history>
                <final/>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let children: Vec<_> = model
            .states
            .values()
            .filter(|s| s.parent.as_deref() == Some("top"))
            .collect();
        // A `<history>` is stored beside the states, not among them.
        assert_eq!(
            2,
            children.len(),
            "the id-less children of `top` were not all kept"
        );
        assert_eq!(
            1,
            model.history_states.len(),
            "the id-less <history> was dropped"
        );
        assert!(
            children.iter().any(|s| s.is_final),
            "the id-less <final> was dropped"
        );
        assert!(
            model.states.contains_key("inner"),
            "a state under an id-less state was dropped"
        );
        assert!(
            children.iter().all(|s| !s.id.is_empty()),
            "a state kept an empty id"
        );
    }

    /// The given id is deterministic and never one the document wrote itself, so a document
    /// that already uses the spelling cannot be captured by it.
    #[test]
    fn a_given_id_never_collides_with_one_the_document_wrote() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <parallel id="s">
                <state id="sce_anon_state_1"/>
                <state/>
            </parallel>
        </scxml>"#;
        let ids = |text: &str| -> Vec<String> {
            let mut parser = SCXMLParser::new();
            let model = parser.parse_string(text, "test").unwrap();
            let mut ids: Vec<String> = model.states.keys().cloned().collect();
            ids.sort();
            ids
        };
        let first = ids(scxml);
        assert_eq!(first, ids(scxml), "the given id changed between two parses");
        assert_eq!(
            3,
            first.len(),
            "a state was lost or two shared an id: {first:?}"
        );
    }

    /// An SCXML element that is not executable content, where executable content
    /// stands, is refused and named. It was skipped with everything inside it, so a document
    /// that wrote `<onentry>` inside a `<transition>` to "send again every round" ran without
    /// the send and said nothing (measured 2026-10-16: 12 of them in one document).
    fn refusal_of(body: &str) -> String {
        let scxml = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
                <state id="s">{body}</state>
            </scxml>"#
        );
        let mut parser = SCXMLParser::new();
        match parser.parse_string(&scxml, "test") {
            Ok(_) => String::new(),
            Err(located) => located.error.to_string(),
        }
    }

    #[test]
    fn an_onentry_inside_a_transition_is_refused_and_named() {
        let said =
            refusal_of(r#"<transition event="e"><onentry><log expr="1"/></onentry></transition>"#);
        assert!(
            said.contains("<transition>") && said.contains("<onentry>"),
            "the refusal names neither the parent nor the stray child: {said:?}"
        );
        assert!(
            said.contains("send"),
            "the legal set is not listed: {said:?}"
        );
    }

    #[test]
    fn a_stray_state_a_misspelling_and_an_elseif_outside_an_if_are_refused() {
        for (body, stray) in [
            (r#"<onexit><state id="x"/></onexit>"#, "<state>"),
            (
                r#"<onentry><asign location="a" expr="1"/></onentry>"#,
                "<asign>",
            ),
            (r#"<onentry><elseif cond="true"/></onentry>"#, "<elseif>"),
            (
                r#"<onentry><if cond="true"><transition event="e"/></if></onentry>"#,
                "<transition>",
            ),
        ] {
            let said = refusal_of(body);
            assert!(
                said.contains(stray),
                "{body} was not refused for {stray}: {said:?}"
            );
        }
    }

    #[test]
    fn executable_content_and_foreign_elements_are_still_accepted() {
        for body in [
            r#"<onentry><log expr="1"/><raise event="e"/><if cond="true"><log expr="2"/><elseif cond="false"/><else/></if></onentry>"#,
            r#"<transition event="e"><send event="x"/><cancel sendid="y"/></transition>"#,
            r#"<onentry><foreign xmlns="urn:other"><state/></foreign></onentry>"#,
        ] {
            assert_eq!("", refusal_of(body), "{body} was refused");
        }
    }

    /// An SCE element where executable content stands that the reader does not
    /// take is refused and named, as an SCXML one is. It was skipped as a foreign
    /// element: the algorithm kind's `<sce:foreach item in>` in a transition of a
    /// `sce-static` statechart built with exit 0, and the generated machine ran
    /// the transition without the loop (reported 2026-11-26). An annotation in
    /// element form is still read as one, about the block it sits in.
    #[test]
    fn an_sce_element_that_is_not_executable_content_is_refused_and_named() {
        let document = |body: &str| {
            format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                          version="1.0" initial="s" datamodel="sce-static">
                    <datamodel>
                        <data id="xs" sce:type="list&lt;uint32&gt;[8]"/>
                        <data id="ys" sce:type="list&lt;uint32&gt;[8]"/>
                    </datamodel>
                    <state id="s">{body}</state>
                </scxml>"#
            )
        };
        let refused = SCXMLParser::new()
            .parse_string(
                &document(
                    r#"<transition event="e"><sce:foreach item="f" in="xs"><sce:append target="ys" expr="f"/></sce:foreach></transition>"#,
                ),
                "test",
            )
            .expect_err("an <sce:foreach> in a transition was taken");
        let crate::forge::error::ForgeError::Validation(validation) = &refused.error else {
            panic!("refused for another reason: {:?}", refused.error);
        };
        match validation.as_ref() {
            crate::forge::error::ValidationError::UnexpectedChildElement {
                parent,
                child,
                allowed,
            } => {
                assert_eq!(
                    ("<transition>", "sce:foreach"),
                    (parent.as_str(), child.as_str())
                );
                for candidate in ["foreach", "sce:append"] {
                    assert!(
                        allowed.iter().any(|name| name == candidate),
                        "{candidate} is not among the candidates: {allowed:?}"
                    );
                }
            }
            other => panic!("refused for another reason: {other:?}"),
        }
        SCXMLParser::new()
            .parse_string(
                &document(
                    r#"<onentry><sce:provenance doc-id="spec"/><sce:append target="ys" expr="1"/></onentry>"#,
                ),
                "test",
            )
            .expect("an annotation in element form was refused");
    }

    #[test]
    fn parse_entry_exit_actions() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <onentry><log expr="'entering'"/></onentry>
                <onexit><log expr="'exiting'"/></onexit>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let s1 = &model.states["s1"];
        assert!(!s1.on_entry_blocks.is_empty());
        assert!(!s1.on_exit_blocks.is_empty());
    }

    #[test]
    fn parse_history_state() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <history id="h1" type="deep">
                    <transition target="s1a"/>
                </history>
                <state id="s1a"/>
                <state id="s1b"/>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert!(model.has_history_states);
        assert!(model.history_states.contains_key("h1"));
        assert_eq!(model.history_states["h1"].history_type, "deep");
    }

    #[test]
    fn parse_send_action_attributes() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <onentry>
                    <send event="timer" delay="500ms"/>
                </onentry>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let entry = &model.states["s1"].on_entry_blocks[0];
        assert_eq!(entry[0].event, "timer");
        assert_eq!(entry[0].delay_us, 500_000);
    }

    #[test]
    fn parse_if_elseif_else() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" datamodel="ecmascript">
            <state id="s1">
                <onentry>
                    <if cond="x > 0">
                        <log expr="'positive'"/>
                    <elseif cond="x == 0"/>
                        <log expr="'zero'"/>
                    <else/>
                        <log expr="'negative'"/>
                    </if>
                </onentry>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let entry = &model.states["s1"].on_entry_blocks[0];
        let if_action = &entry[0];
        assert_eq!(if_action.action_type, "if");
        assert_eq!(if_action.elseif_branches.len(), 1);
        assert!(!if_action.else_actions.is_empty());
    }

    // ── Error path tests ─────────────────────────────────────

    #[test]
    fn error_invalid_xml() {
        let mut parser = SCXMLParser::new();
        let result = parser.parse_string("<not valid xml", "test");
        assert!(result.is_err());
        // May fail at XSD validation or XML parse — either error path is valid
    }

    #[test]
    fn error_empty_input() {
        let mut parser = SCXMLParser::new();
        let result = parser.parse_string("", "test");
        assert!(result.is_err());
    }

    #[test]
    fn error_non_scxml_root() {
        let mut parser = SCXMLParser::new();
        let result = parser.parse_string("<html><body/></html>", "test");
        // XSD validation rejects non-SCXML root — should not panic
        assert!(result.is_err());
    }

    #[test]
    fn graceful_state_without_id() {
        // §scxml-3.14: a state without an id is given one, not skipped. It was skipped, with
        // everything inside it, and the document looked fine to every check that read the same
        // model (`a_parallel_without_an_id_keeps_its_regions`).
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1"/>
            <state/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert!(model.states.contains_key("s1"));
        assert_eq!(
            model.states.len(),
            2,
            "the id-less state was dropped, got: {:?}",
            model.states.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn graceful_transition_empty_target() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <transition event="go"/>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let s1 = &model.states["s1"];
        assert_eq!(s1.transitions.len(), 1);
        assert_eq!(s1.transitions[0].target, "");
    }

    #[test]
    fn graceful_transition_nonexistent_target() {
        // Target references a state that doesn't exist
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <transition event="go" target="nonexistent"/>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        // Should not panic — just stores the target string
        let model = parser.parse_string(scxml, "test").unwrap();
        assert_eq!(model.states["s1"].transitions[0].target, "nonexistent");
    }

    #[test]
    fn graceful_empty_datamodel() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <datamodel/>
            <state id="s1"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert!(model.variables.is_empty());
    }

    #[test]
    fn graceful_data_without_id() {
        // <data> without id — should be skipped gracefully
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <datamodel>
                <data expr="5"/>
                <data id="x" expr="10"/>
            </datamodel>
            <state id="s1"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        // Only the data element with id="x" should be parsed
        assert!(
            model.variables.iter().any(|v| v.id == "x"),
            "variable x should exist"
        );
    }

    #[test]
    fn graceful_deeply_nested_states() {
        // 5 levels of state nesting — should parse correctly
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a">
            <state id="a">
                <state id="b">
                    <state id="c">
                        <state id="d">
                            <state id="e"/>
                        </state>
                    </state>
                </state>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert_eq!(model.states.len(), 5);
        assert_eq!(model.states["e"].parent, Some("d".to_string()));
        assert_eq!(model.states["d"].parent, Some("c".to_string()));
        assert!(model.has_hierarchy);
    }

    #[test]
    fn graceful_send_with_missing_event() {
        // <send> without event attribute — should not panic
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <onentry>
                    <send target="#_parent"/>
                </onentry>
            </state>
        </scxml>"##;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let entry = &model.states["s1"].on_entry_blocks[0];
        assert_eq!(entry[0].action_type, "send");
        assert_eq!(entry[0].event, "");
    }

    #[test]
    fn graceful_foreach_action() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" datamodel="ecmascript">
            <state id="s1">
                <onentry>
                    <foreach array="items" item="x" index="i">
                        <log expr="x"/>
                    </foreach>
                </onentry>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let entry = &model.states["s1"].on_entry_blocks[0];
        assert_eq!(entry[0].action_type, "foreach");
        assert_eq!(entry[0].array, "items");
        assert_eq!(entry[0].item, "x");
        assert_eq!(entry[0].index, "i");
    }

    #[test]
    fn graceful_cancel_action() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <onentry>
                    <cancel sendid="timer1"/>
                </onentry>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let entry = &model.states["s1"].on_entry_blocks[0];
        assert_eq!(entry[0].action_type, "cancel");
        assert_eq!(entry[0].sendid, "timer1");
    }

    /// §scxml-6.3 enforcement — `<cancel>` MUST carry sendid or
    /// sendidexpr. The both-empty shape is a parse-time hard error,
    /// emitted as `ValidationError::RequireEither` (wire code
    /// `validation/require-either` per W4 D4 fold). 5-backend cancel
    /// templates rely on this guarantee.
    #[test]
    fn cancel_without_sendid_or_sendidexpr_rejected() {
        use crate::forge::error::{ForgeError, ValidationError};
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <onentry>
                    <cancel/>
                </onentry>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let err = parser.parse_string(scxml, "test").unwrap_err();
        match err.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::RequireEither {
                    element,
                    alternatives,
                } => {
                    assert_eq!(element, "<cancel>");
                    assert_eq!(
                        alternatives,
                        vec!["sendid".to_string(), "sendidexpr".to_string()]
                    );
                }
                other => {
                    panic!("expected ValidationError::RequireEither for <cancel/>, got: {other:?}")
                }
            },
            other => {
                panic!("expected ValidationError::RequireEither for <cancel/>, got: {other:?}")
            }
        }
    }

    #[test]
    fn graceful_raise_action() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <onentry>
                    <raise event="internal.event"/>
                </onentry>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let entry = &model.states["s1"].on_entry_blocks[0];
        assert_eq!(entry[0].action_type, "raise");
        assert_eq!(entry[0].event, "internal.event");
    }

    /// `internal_queue_events` is the authoritative internal-signal capture: every
    /// `<raise>` — including one nested in a `<finalize>` block, which is
    /// stringified to JS at parse time and thereafter invisible to an
    /// action-tree walk — is recorded so the trust-boundary surface can
    /// exclude it. Regression for the finalize-completeness gap: without
    /// the parse-time capture, `fin_ev` would leak into the externally-
    /// drivable set (an internal signal wrongly forgeable).
    #[test]
    fn internal_queue_events_capture_finalize_and_onentry_raises() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <onentry><raise event="entry_ev"/></onentry>
                <invoke type="http://www.w3.org/TR/scxml/" id="c" src="child.scxml">
                    <finalize><raise event="fin_ev"/></finalize>
                </invoke>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert!(
            model.internal_queue_events.contains("entry_ev"),
            "onentry raise must be captured; got {:?}",
            model.internal_queue_events
        );
        assert!(
            model.internal_queue_events.contains("fin_ev"),
            "finalize-nested raise must be captured (stringified to JS, so \
             only the parse-time capture sees it); got {:?}",
            model.internal_queue_events
        );
    }

    /// §scxml-6.2.4: a `<send>` reaches the internal queue only through
    /// `#_internal`, and that is the queue a `<raise>` uses, so only that send
    /// is an owned internal signal. A send with no `target` (a delayed timer
    /// included) reaches the EXTERNAL queue, the one an outside party
    /// delivers to, and stays out; so does one whose queue is computed or
    /// handed to another processor, which no parse-time reading can place.
    /// A send inside `<finalize>` is captured like a raise there, since the
    /// block is stringified. Each case is a different event, so a set that
    /// took a send it should not, or missed one it should, is named.
    #[test]
    fn internal_queue_events_are_the_sends_to_hash_internal_and_no_others() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <onentry>
                    <send event="to_internal" target="#_internal"/>
                    <send event="to_external"/>
                    <send event="to_external_delayed" delay="200ms"/>
                    <send event="to_computed" targetexpr="'#_internal'"/>
                    <send event="to_other_processor" target="#_internal" type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor"/>
                    <send event="to_typed_at_run" target="#_internal" typeexpr="'x'"/>
                    <send eventexpr="'named_at_run'" target="#_internal"/>
                </onentry>
                <invoke type="http://www.w3.org/TR/scxml/" id="c" src="child.scxml">
                    <finalize><send event="to_internal_in_finalize" target="#_internal"/></finalize>
                </invoke>
            </state>
        </scxml>"##;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let queued: Vec<&str> = model
            .internal_queue_events
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(
            queued,
            ["to_internal", "to_internal_in_finalize"],
            "only a literal send to #_internal reaches the internal queue"
        );
    }

    /// The `<finalize>` body is kept as executable content beside its script
    /// text (`ScxmlInvokeInfo::finalize_actions`): what the element holds,
    /// and for an empty element the `<assign>` the automatic update stands for.
    /// Turns red if the parse leaves the actions empty, or
    /// `automatic_finalize_actions` adds no assignment for a `namelist` name.
    #[test]
    fn a_finalize_body_is_kept_as_executable_content() {
        let actions = |finalize: &str| {
            let scxml = format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <invoke type="http://www.w3.org/TR/scxml/" id="c" src="child.scxml" namelist="a">
                    {finalize}
                </invoke>
            </state>
        </scxml>"#
            );
            let mut parser = SCXMLParser::new();
            let model = parser.parse_string(&scxml, "test").unwrap();
            match model.states["s1"].invokes.first() {
                Some(Invoke::Scxml(info)) => info.finalize_actions.clone(),
                other => panic!("a local child session is invoked, got {other:?}"),
            }
        };
        let written = actions(r#"<finalize><raise event="fin"/></finalize>"#);
        assert_eq!(written[0].action_type, "raise");
        assert_eq!(written[0].event, "fin");

        let automatic = actions("<finalize/>");
        assert_eq!(automatic.len(), 1, "{automatic:?}");
        assert_eq!(automatic[0].action_type, "assign");
        assert_eq!(automatic[0].location, "a");
        assert_eq!(automatic[0].expr, "_event.data.a");

        assert!(actions("").is_empty());
    }

    #[test]
    fn default_initial_follows_document_order_not_element_name() {
        // §scxml-3.3: the default initial state is the first child state in
        // document order. `parse_states` visits one element name at a time, so
        // before `assign_document_order` ranked elements by position the
        // <state> child won regardless of where it was written — this document
        // resolved to `cs` instead of `cf`.
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="c">
            <state id="c">
                <final id="cf"/>
                <state id="cs"/>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert_eq!(
            model.states["c"].initial, "cf",
            "<final> written first is the first child state in document order"
        );
        assert!(
            model.states["cf"].document_order < model.states["cs"].document_order,
            "document_order must follow document position: cf={} cs={}",
            model.states["cf"].document_order,
            model.states["cs"].document_order
        );
    }

    /// The rank is emitted into generated code as each state's
    /// document-order index, so a mixed sibling set must come out in
    /// written order across all three state element names.
    #[test]
    fn document_order_ranks_mixed_siblings_in_written_order() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="c">
            <state id="c">
                <final id="f1"/>
                <parallel id="p1">
                    <state id="pa"/>
                    <state id="pb"/>
                </parallel>
                <state id="s2"/>
            </state>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();

        let mut ranked: Vec<(&str, u32)> = ["c", "f1", "p1", "pa", "pb", "s2"]
            .iter()
            .map(|id| (*id, model.states[*id].document_order))
            .collect();
        ranked.sort_by_key(|(_, order)| *order);

        // Pre-order: the parallel's own children precede the sibling
        // written after it, which is what document order means for a tree.
        let ids: Vec<&str> = ranked.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, vec!["c", "f1", "p1", "pa", "pb", "s2"]);
    }

    #[test]
    fn graceful_multiple_transitions() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <transition event="a" target="s2"/>
                <transition event="b" target="s3"/>
                <transition event="c" target="s1"/>
            </state>
            <state id="s2"/>
            <state id="s3"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert_eq!(model.states["s1"].transitions.len(), 3);
        assert_eq!(model.states["s1"].transitions[0].event, "a");
        assert_eq!(model.states["s1"].transitions[1].event, "b");
        assert_eq!(model.states["s1"].transitions[2].event, "c");
    }

    #[test]
    fn graceful_final_state_with_donedata() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1">
            <state id="s1">
                <transition event="done" target="final"/>
            </state>
            <final id="final">
                <donedata>
                    <param name="result" expr="42"/>
                </donedata>
            </final>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert!(model.states["final"].is_final);
    }

    #[test]
    fn error_duplicate_context_id() {
        use crate::forge::error::{ForgeError, ValidationError};
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                        xmlns:sce="http://sce.dev/ext"
                        version="1.0" initial="s1">
            <sce:context id="hw"/>
            <sce:context id="hw"/>
            <state id="s1"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let err = parser
            .parse_string(scxml, "test")
            .expect_err("duplicate <sce:context id=\"hw\"> must fail validation");
        assert!(
            matches!(
                err.error,
                ForgeError::Validation(ref boxed)
                    if matches!(**boxed, ValidationError::DuplicateContextObject { ref id } if id == "hw"),
            ),
            "expected ValidationError::DuplicateContextObject(id=\"hw\"), got: {:?}",
            err.error,
        );
    }

    #[test]
    fn error_reserved_context_id_lowercase() {
        use crate::forge::error::{ForgeError, ValidationError};
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                        xmlns:sce="http://sce.dev/ext"
                        version="1.0" initial="s1">
            <sce:context id="policy"/>
            <state id="s1"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let err = parser
            .parse_string(scxml, "test")
            .expect_err("reserved <sce:context id=\"policy\"> must fail validation");
        assert!(
            matches!(
                err.error,
                ForgeError::Validation(ref boxed)
                    if matches!(**boxed, ValidationError::ReservedContextId { ref id, .. } if id == "policy"),
            ),
            "expected ValidationError::ReservedContextId(id=\"policy\"), got: {:?}",
            err.error,
        );
    }

    #[test]
    fn error_reserved_context_id_case_insensitive() {
        // Jinja2 `capitalize` lowercases every char after the first,
        // so `Policy` and `POLICY` both generate `PolicyType` — the
        // guard must catch every case variant.
        use crate::forge::error::{ForgeError, ValidationError};
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                        xmlns:sce="http://sce.dev/ext"
                        version="1.0" initial="s1">
            <sce:context id="POLICY"/>
            <state id="s1"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let err = parser
            .parse_string(scxml, "test")
            .expect_err("case-variant reserved id must fail validation");
        assert!(
            matches!(
                err.error,
                ForgeError::Validation(ref boxed)
                    if matches!(**boxed, ValidationError::ReservedContextId { ref id, .. } if id == "POLICY"),
            ),
            "expected ValidationError::ReservedContextId(id=\"POLICY\"), got: {:?}",
            err.error,
        );
    }

    #[test]
    fn error_inline_kind_missing_id_is_fatal() {
        // Malformed inline kind (`sce:kind="lookup"` without `id`) must
        // fail the whole parse. Silently demoting it to a JS variable
        // would mask the author's declared intent and hand the
        // generator a data type it was never told about
        // (feedback_silently_broken_hooks).
        use crate::forge::error::{ForgeError, ValidationError};
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                        xmlns:sce="http://sce.dev/ext"
                        version="1.0" initial="s1">
            <datamodel>
                <data sce:kind="lookup">
                    <sce:entry key="1" value="one"/>
                </data>
            </datamodel>
            <state id="s1"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let err = parser
            .parse_string(scxml, "test")
            .expect_err("malformed inline lookup must fail hard");
        assert!(
            matches!(
                err.error,
                ForgeError::Validation(ref boxed)
                    if matches!(**boxed, ValidationError::MissingAttribute { ref attr, .. } if attr == "id"),
            ),
            "expected ValidationError::MissingAttribute(attr=\"id\"), got: {:?}",
            err.error,
        );
        assert_eq!(
            err.location.file, "test",
            "located error must carry source name"
        );
        assert!(
            err.location.line.is_some() && err.location.col.is_some(),
            "inline-kind leaf errors must carry roxmltree row/col, got: {:?}",
            err.location,
        );
    }

    #[test]
    fn error_missing_context_on_cpp_condition() {
        // cpp: condition references `hw.ready` but no <sce:context id="hw">
        // is declared — parse must fail with MissingContext, not the
        // semantically wrong IncompatibleAttributes.
        use crate::forge::error::{ForgeError, ValidationError};
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                        xmlns:sce="http://sce.dev/ext"
                        version="1.0" initial="s1">
            <state id="s1">
                <transition cond="cpp:hw.ready()" target="s2"/>
            </state>
            <state id="s2"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let err = parser
            .parse_string(scxml, "test")
            .expect_err("cpp: condition without <sce:context> must fail validation");
        assert!(
            matches!(
                err.error,
                ForgeError::Validation(ref boxed)
                    if matches!(**boxed, ValidationError::MissingContext { ref site, .. } if site == "cpp: condition"),
            ),
            "expected ValidationError::MissingContext(site=\"cpp: condition\"), got: {:?}",
            err.error,
        );
    }

    /// Native code is held to a declaration wherever the document runs it: an object it names under
    /// an `<if>` or in a `<foreach>`, or in the condition of an `<if>` or an `<elseif>`, is refused
    /// with no `<sce:context>` as one a transition holds directly is, and taken with one. Red while
    /// only what a block holds directly is read, or only a transition's condition: the generated
    /// source names an object nothing declares.
    #[test]
    fn native_code_under_control_needs_its_context_declared() {
        use crate::forge::error::{ForgeError, ValidationError};
        let parsed = |declared: &str, content: &str| {
            SCXMLParser::new().parse_string(
                &format!(
                    r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                        xmlns:sce="http://sce.dev/ext" datamodel="ecmascript"
                        version="1.0" initial="s1">
            {declared}
            <datamodel><data id="on" expr="true"/><data id="xs" expr="[1]"/><data id="x"/></datamodel>
            <state id="s1"><transition event="go">{content}</transition></state>
        </scxml>"#
                ),
                "test",
            )
        };
        let cpp = "<script><cpp>hw.reset();</cpp></script>";
        let kt = "<script><kt>hw.reset()</kt></script>";
        let log = r#"<log expr="on"/>"#;
        for (site, content) in [
            ("<cpp>", cpp.to_string()),
            ("<cpp>", format!(r#"<if cond="on">{cpp}</if>"#)),
            ("<kt>", format!(r#"<if cond="on">{kt}</if>"#)),
            (
                "<cpp>",
                format!(r#"<if cond="on">{log}<elseif cond="!on"/>{cpp}</if>"#),
            ),
            ("<kt>", format!(r#"<if cond="on">{log}<else/>{kt}</if>"#)),
            (
                "<cpp>",
                format!(r#"<foreach array="xs" item="x">{cpp}</foreach>"#),
            ),
            (
                "<kt>",
                format!(r#"<foreach array="xs" item="x"><if cond="on">{kt}</if></foreach>"#),
            ),
            (
                "cpp: condition",
                format!(r#"<if cond="cpp:hw.ready()">{log}</if>"#),
            ),
            (
                "kt: condition",
                format!(r#"<if cond="kt:hw.ready()">{log}</if>"#),
            ),
            (
                "cpp: condition",
                format!(r#"<if cond="on">{log}<elseif cond="cpp:hw.ready()"/>{log}</if>"#),
            ),
        ] {
            let refused = parsed("", &content)
                .map(|_| ())
                .expect_err("an object nothing declares");
            assert!(
                matches!(
                    refused.error,
                    ForgeError::Validation(ref boxed)
                        if matches!(**boxed, ValidationError::MissingContext { site: ref at, .. } if at == site),
                ),
                "{content}: {:?}",
                refused.error,
            );
            if let Err(e) = parsed(r#"<sce:context id="hw"/>"#, &content) {
                panic!(
                    "{content}: refused with its context declared: {:?}",
                    e.error
                );
            }
        }
        let free = r#"<if cond="cpp:ready()"><script><cpp>reset();</cpp></script></if>"#;
        if let Err(e) = parsed("", free) {
            panic!("{free}: names no object: {:?}", e.error);
        }
    }

    #[test]
    fn graceful_default_initial_from_first_state() {
        // No initial attribute — default to first child state
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0">
            <state id="first"/>
            <state id="second"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert_eq!(model.initial, "first");
    }

    #[test]
    fn graceful_whitespace_in_initial() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="  s1  ">
            <state id="s1"/>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        // Parser may trim or not — should not panic
        let _model = parser.parse_string(scxml, "test").unwrap();
    }

    // ── InvokeBase.field_suffix derivation ───────────────────────────

    /// Helper: parse an SCXML fragment with a single `<invoke>` and return its
    /// (invoke_id, field_suffix) pair.
    fn first_invoke_ids(scxml: &str) -> (String, String) {
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let invoke = model
            .states
            .values()
            .find_map(|s| s.invokes.first())
            .expect("expected at least one invoke");
        let base = match invoke {
            Invoke::Scxml(info) => &info.common.base,
            Invoke::Hybrid(info) => &info.common.base,
            Invoke::MeshRpc(info) => &info.base,
            Invoke::Unsupported(info) => &info.base,
        };
        (base.invoke_id.clone(), base.field_suffix.clone())
    }

    #[test]
    fn invoke_field_suffix_strips_auto_id_leading_underscore() {
        // No `id` attribute → parser auto-generates `_invoke_0` per §scxml-6.4.1.
        // field_suffix drops the leading underscore so `child_` + suffix is
        // `child_invoke_0`, not `child__invoke_0`.
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="scxml" src="child.scxml"/>
            </state>
        </scxml>"#;
        let (invoke_id, field_suffix) = first_invoke_ids(scxml);
        assert_eq!(invoke_id, "_invoke_0");
        assert_eq!(field_suffix, "invoke_0");
    }

    #[test]
    fn invoke_field_suffix_preserves_user_supplied_id() {
        // A user-supplied id in lower snake case is its own identifier; the id
        // itself is kept as written either way.
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke id="invoked_child" type="scxml" src="child.scxml"/>
            </state>
        </scxml>"#;
        let (invoke_id, field_suffix) = first_invoke_ids(scxml);
        assert_eq!(invoke_id, "invoked_child");
        assert_eq!(field_suffix, "invoked_child");
    }

    #[test]
    fn invoke_field_suffix_escapes_a_user_supplied_id_in_another_case() {
        // `invokedChild` is not lower snake case: its identifier is escaped
        // (`crate::model::invoke_identifier`), so that `invoked_child` beside
        // it, which a case filter would spell the same, keeps a name of its own.
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke id="invokedChild" type="scxml" src="child.scxml"/>
            </state>
        </scxml>"#;
        let (invoke_id, field_suffix) = first_invoke_ids(scxml);
        assert_eq!(invoke_id, "invokedChild");
        assert_eq!(field_suffix, "0zinvokedzuchild");
    }

    // ── §scxml-3.14 invoke-id uniqueness ─────────────────────────

    #[test]
    fn invoke_id_duplicate_author_rejected() {
        // Two parallel regions with the same author-supplied <invoke id>.
        // §scxml-3.14 forbids duplicate ids; the parser must surface this as
        // ValidationError::DuplicateId rather than let the collision reach
        // AOT event matching or the mesh active_invokes_ map.
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
            <parallel id="p">
                <state id="a">
                    <invoke id="motor_call" type="scxml" src="child.scxml"/>
                </state>
                <state id="b">
                    <invoke id="motor_call" type="scxml" src="child.scxml"/>
                </state>
            </parallel>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let err = parser
            .parse_string(scxml, "test")
            .expect_err("duplicate <invoke id> must reject");
        use crate::forge::error::{ForgeError, ValidationError};
        match err.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::DuplicateId { what, id, .. } => {
                    assert_eq!(what, "<invoke id>");
                    assert_eq!(id, "motor_call");
                }
                other => panic!("expected DuplicateId for <invoke id>, got: {other:?}"),
            },
            other => panic!("expected DuplicateId for <invoke id>, got: {other:?}"),
        }
    }

    /// The refusal of `document`, parsed under `test.scxml`: the id, its row
    /// and the row of the state that has the id already.
    fn repeated_state_id(document: &str) -> Option<(String, Option<u32>, Option<u32>)> {
        use crate::forge::error::{ForgeError, RelatedRole, ValidationError};

        let refusal = SCXMLParser::new()
            .parse_string(document, "test.scxml")
            .err()?;
        let ForgeError::Validation(why) = &refusal.error else {
            panic!("another refusal: {refusal:?}");
        };
        let ValidationError::DuplicateId { what, id, .. } = why.as_ref() else {
            panic!("another refusal: {refusal:?}");
        };
        assert_eq!(what, "state id");
        let mut earlier = refusal
            .related()
            .iter()
            .filter(|site| site.role == RelatedRole::ConflictingUse);
        let (Some(first), None) = (earlier.next(), earlier.next()) else {
            panic!("one earlier state: {refusal:?}");
        };
        assert_eq!(first.actual.as_deref(), Some(id.as_str()));
        Some((id.clone(), refusal.location.line, first.location.line))
    }

    /// §scxml-3.14: an id is one element's in a document. A state element of
    /// any kind with the id of an earlier one, of any kind and at any depth, is
    /// refused where it stands, with the earlier one named; the second took the
    /// place of the first in the model until this was refused.
    #[test]
    fn a_state_with_the_id_of_an_earlier_one_is_refused() {
        let kinds = [
            r#"<state id="twice"/>"#,
            r#"<parallel id="twice"><state id="r"/></parallel>"#,
            r#"<final id="twice"/>"#,
            r#"<history id="twice"><transition target="deep"/></history>"#,
        ];
        for first in kinds {
            for second in kinds {
                // Two elements of one id in one document, not of one id each.
                let second = second.replace(r#""r""#, r#""q""#);
                let document = format!(
                    "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\">\n\
                     <state id=\"outer\">\n<state id=\"deep\"/>\n{first}\n</state>\n\
                     <state id=\"other\">{second}</state>\n</scxml>"
                );
                assert_eq!(
                    repeated_state_id(&document),
                    Some(("twice".to_string(), Some(6), Some(4))),
                    "{document}"
                );
            }
        }
    }

    /// A child written in-line is a document of its own: a state of it may have
    /// the id of one of its parent's, and two of its own may not.
    #[test]
    fn an_in_line_childs_state_ids_are_its_own() {
        let document = |child: &str| {
            format!(
                "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\">\n\
                 <state id=\"a\">\n<invoke id=\"i\" type=\"scxml\"><content>\n\
                 <scxml version=\"1.0\">\n<state id=\"a\"/>\n{child}\n</scxml>\n\
                 </content></invoke>\n</state>\n</scxml>"
            )
        };
        assert_eq!(repeated_state_id(&document(r#"<state id="b"/>"#)), None);
        assert_eq!(
            repeated_state_id(&document(r#"<state id="a"/>"#)),
            Some(("a".to_string(), Some(6), Some(5)))
        );
    }

    /// A file included twice writes its states twice. Both sites are the row
    /// of that file, which is where they are written.
    #[test]
    fn a_file_of_states_included_twice_is_refused_in_that_file() {
        let dir = tempfile::tempdir().expect("a scratch directory");
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, text).expect("the document is written");
            path
        };
        write(
            "part.xml",
            "<fragment xmlns=\"http://www.w3.org/2005/07/scxml\">\n\n<state id=\"shared\"/>\n</fragment>",
        );
        let main = write(
            "main.scxml",
            "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" \
             xmlns:xi=\"http://www.w3.org/2001/XInclude\" version=\"1.0\">\n\
             <xi:include href=\"part.xml\"/>\n<state id=\"own\"/>\n\
             <xi:include href=\"part.xml\"/>\n</scxml>",
        );
        let refusal = SCXMLParser::new()
            .parse_file(main.to_str().expect("a path"))
            .expect_err("the state is written twice");
        assert!(refusal.to_string().contains("duplicate state id: 'shared'"));
        assert!(
            refusal.location.file.ends_with("part.xml"),
            "{:?}",
            refusal.location
        );
        assert_eq!(refusal.location.line, Some(3));
        let [first] = refusal.related() else {
            panic!("one earlier state: {refusal:?}");
        };
        assert!(first.location.file.ends_with("part.xml"), "{first:?}");
        assert_eq!(first.location.line, Some(3));
    }

    #[test]
    fn invoke_id_auto_counter_parallel_regions_unique() {
        // Two parallel regions, both with idless <invoke>. Auto-counter
        // yields `_invoke_0` and `_invoke_1` — no collision, parses clean.
        // Guards against over-rejection once duplicate detection landed.
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
            <parallel id="p">
                <state id="a">
                    <invoke type="scxml" src="child.scxml"/>
                </state>
                <state id="b">
                    <invoke type="scxml" src="child.scxml"/>
                </state>
            </parallel>
        </scxml>"#;
        let mut parser = SCXMLParser::new();
        let model = parser
            .parse_string(scxml, "test")
            .expect("auto-id parallel invokes must parse clean");
        // Two distinct invoke ids collected across the parallel's children.
        let ids: Vec<String> = model
            .states
            .values()
            .flat_map(|s| s.invokes.iter())
            .map(|i| match i {
                Invoke::Scxml(info) => info.common.base.invoke_id.clone(),
                Invoke::Hybrid(info) => info.common.base.invoke_id.clone(),
                Invoke::MeshRpc(info) => info.base.invoke_id.clone(),
                Invoke::Unsupported(info) => info.base.invoke_id.clone(),
            })
            .collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1], "auto-counter must yield distinct ids");
    }

    /// Each static invoke of `model`'s states, as (invoke id, child name), in
    /// document order.
    fn scxml_invoke_ids_and_children(model: &SCXMLModel) -> Vec<(String, String)> {
        model
            .iter_scxml_invokes()
            .map(|info| (info.common.base.invoke_id.clone(), info.child_name.clone()))
            .collect()
    }

    /// §scxml-6.4.1: an idless `<invoke>` is given an id that is no id its
    /// author wrote — one written after it included — and whose names are no
    /// author id's names. The idless invoke here stands first, so the counter
    /// reaches 0 and 1 before the parse reads the author's `_invoke_0` (the
    /// same id) and `invoke1` (the identifier whose Pascal spelling,
    /// `Invoke1`, is the generated `_invoke_1`'s); it is numbered past both.
    /// The id it was given before (`_invoke_0`) made the author's `_invoke_0`
    /// a duplicate the author never wrote, and refused the document.
    #[test]
    fn a_generated_invoke_id_is_numbered_past_every_id_its_author_wrote() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="scxml" src="a.scxml"/>
                <invoke id="_invoke_0" type="scxml" src="b.scxml"/>
                <invoke id="invoke1" type="scxml" src="c.scxml"/>
            </state>
        </scxml>"#;
        let model = SCXMLParser::new()
            .parse_string(scxml, "test")
            .expect("a document whose author wrote each id once parses");
        let ids: Vec<String> = scxml_invoke_ids_and_children(&model)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(ids, ["_invoke_2", "_invoke_0", "invoke1"]);
    }

    /// Every carried child of one document has a machine name of its own: each
    /// id is joined to the infix as its identifier
    /// ([`crate::model::invoke_identifier`]). Trimming every id's leading
    /// underscores gave `_x` and `x` one name, and a generated `_invoke_0` and
    /// an author's `invoke_0` another.
    #[test]
    fn the_carried_children_of_one_document_have_distinct_names() {
        let child = r#"<content><scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            initial="f"><final id="f"/></scxml></content>"#;
        let scxml = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="scxml">{child}</invoke>
                <invoke id="invoke_0" type="scxml">{child}</invoke>
                <invoke id="_x" type="scxml">{child}</invoke>
                <invoke id="x" type="scxml">{child}</invoke>
            </state>
        </scxml>"#
        );
        let model = SCXMLParser::new()
            .parse_string(&scxml, "doc")
            .expect("a document with four in-line children parses");
        let children: Vec<String> = scxml_invoke_ids_and_children(&model)
            .into_iter()
            .map(|(_, child)| child)
            .collect();
        assert_eq!(
            children,
            [
                "doc__sce_synth_invoke__invoke_0",
                "doc__sce_synth_invoke__0zinvokez5fz0",
                "doc__sce_synth_invoke__0zz5fzx",
                "doc__sce_synth_invoke__x",
            ]
        );
    }

    // ── <invoke type="sce:mesh-rpc"> reserved-param rules (§9.5) ────

    /// docs/adr/0113, D2 (amended): the origin of an instance of an open machine is a target the
    /// SCXML Event I/O Processor addresses, a computed target may be held to the one route over
    /// every instance of a machine, and a Mesh request names an instance by its origin. Red if the
    /// parser takes any of them for a target it cannot address.
    #[test]
    fn an_instance_origin_is_a_target_a_route_and_a_request_src() {
        let model = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                          version="1.0" initial="s">
                     <state id="s">
                       <onentry>
                         <send target="mesh://phone/a1" event="pong"/>
                         <send targetexpr="route" sce:targets="mesh://phone/{instance} #_parent"
                               event="pong"/>
                       </onentry>
                       <invoke id="ask" type="sce:mesh-rpc" src="mesh://phone/a1">
                         <param name="_mesh_event" expr="'service.request.force'"/>
                       </invoke>
                     </state>
                   </scxml>"#,
                "instance_origin",
            )
            .expect("parse");
        let sends: Vec<&Action> = model.sends().into_iter().map(|(_, send)| send).collect();
        assert_eq!(sends.len(), 2);
        assert!(!sends[0].target_unsupported, "the origin is addressed");
        assert_eq!(sends[1].targets, ["mesh://phone/{instance}", "#_parent"]);
        let request = first_mesh_rpc_invoke(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
                 <state id="s">
                   <invoke type="sce:mesh-rpc" src="mesh://phone/a1">
                     <param name="_mesh_event" expr="'service.request.force'"/>
                   </invoke>
                 </state>
               </scxml>"#,
        );
        assert_eq!(request.target.src_literal(), Some("mesh://phone/a1"));
        assert!(model.has_mesh_rpc_invoke());
    }

    /// Helper: parse a fragment and pull the first [`Invoke::MeshRpc`].
    fn first_mesh_rpc_invoke(scxml: &str) -> MeshRpcInvokeInfo {
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        let invoke = model
            .states
            .values()
            .find_map(|s| s.invokes.first())
            .expect("expected at least one invoke");
        match invoke {
            Invoke::MeshRpc(info) => info.clone(),
            other => panic!("expected MeshRpc invoke, got {other:?}"),
        }
    }

    /// Helper: parse a fragment, expect `MeshRpcReservedParam`, return the
    /// `(param, detail)` pair. Any other outcome is a test failure.
    fn first_mesh_rpc_violation(scxml: &str) -> (String, String) {
        use crate::forge::error::{ForgeError, ValidationError};
        let mut parser = SCXMLParser::new();
        let err = parser.parse_string(scxml, "test").unwrap_err();
        match err.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::MeshRpcReservedParam { param, detail } => (param, detail),
                other => panic!("expected MeshRpcReservedParam, got {other:?}"),
            },
            other => panic!("expected MeshRpcReservedParam, got {other:?}"),
        }
    }

    #[test]
    fn mesh_rpc_invoke_happy_path_populates_envelope_fields() {
        // Extra `#` on the raw-string delimiter because `src="#motor"`
        // literally contains a `"#` byte sequence that would otherwise
        // terminate the standard `r#"..."#` form early.
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" src="#motor">
                    <param name="_mesh_event" expr="'service.request.compute_force'"/>
                    <param name="_mesh_deadline_ms" expr="'250'"/>
                    <param name="torque" expr="'42'"/>
                </invoke>
            </state>
        </scxml>"##;
        let info = first_mesh_rpc_invoke(scxml);
        assert_eq!(info.target.src_literal(), Some("#motor"));
        assert_eq!(info.mesh_event, "service.request.compute_force");
        assert_eq!(info.deadline_ms, Some(250));
        // Reserved names are stripped from the payload; author params
        // pass through unchanged.
        assert_eq!(info.base.params.len(), 1);
        assert_eq!(info.base.params[0].name, "torque");
    }

    #[test]
    fn mesh_rpc_invoke_reads_the_host_invoke_deadline_name_as_its_own() {
        // `_sce_deadline_ms` is the deadline name a host-run `<invoke>` uses,
        // so a document spells a deadline one way whichever invoke type it
        // names. It is stripped from the payload like the mesh spelling.
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" src="#motor">
                    <param name="_mesh_event" expr="'service.request.compute_force'"/>
                    <param name="_sce_deadline_ms" expr="250"/>
                    <param name="torque" expr="'42'"/>
                </invoke>
            </state>
        </scxml>"##;
        let info = first_mesh_rpc_invoke(scxml);
        assert_eq!(info.deadline_ms, Some(250));
        assert_eq!(info.base.params.len(), 1);
        assert_eq!(info.base.params[0].name, "torque");
    }

    #[test]
    fn mesh_rpc_invoke_refuses_a_deadline_under_both_names() {
        // Two spellings of one deadline are two answers to one question.
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" src="#motor">
                    <param name="_mesh_event" expr="'service.request.compute_force'"/>
                    <param name="_mesh_deadline_ms" expr="250"/>
                    <param name="_sce_deadline_ms" expr="100"/>
                </invoke>
            </state>
        </scxml>"##;
        let (param, detail) = first_mesh_rpc_violation(scxml);
        assert_eq!(param, "_sce_deadline_ms");
        assert!(detail.contains("may be given once"), "{detail}");
    }

    #[test]
    fn mesh_rpc_srcexpr_promotes_needs_script_engine() {
        // SCE Mesh §9.5: the srcexpr entry block calls
        // `evaluateExpression` unconditionally, so `parse_invoke` must
        // flip `needs_script_engine` on every document that carries a
        // `MeshRpcTarget::SrcExpr`. Without the flag the generated code
        // references a missing `assertScriptSession()` helper.
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" srcexpr="'#motor'">
                    <param name="_mesh_event" expr="'service.request.ping'"/>
                </invoke>
            </state>
        </scxml>"##;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert!(
            model.needs_script_engine,
            "srcexpr invoke must promote needs_script_engine",
        );
    }

    #[test]
    fn mesh_rpc_static_src_does_not_promote_needs_script_engine() {
        // Static `src="#motor"` carries no expression evaluation — the
        // target is a build-time literal resolved through the topology.
        // This document has no other script-engine trigger (no datamodel
        // block, no content, no donedata), so the flag must stay off.
        // Pairs with the previous test to pin both sides of the branch.
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" src="#motor">
                    <param name="_mesh_event" expr="'service.request.ping'"/>
                </invoke>
            </state>
        </scxml>"##;
        let mut parser = SCXMLParser::new();
        let model = parser.parse_string(scxml, "test").unwrap();
        assert!(
            !model.needs_script_engine,
            "static src invoke without other triggers must not promote needs_script_engine",
        );
    }

    #[test]
    fn mesh_rpc_invoke_rejects_missing_mesh_event() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" src="#motor">
                    <param name="torque" expr="'42'"/>
                </invoke>
            </state>
        </scxml>"##;
        let (param, detail) = first_mesh_rpc_violation(scxml);
        assert_eq!(param, "_mesh_event");
        assert!(
            detail.contains("required") && detail.contains("_mesh_event"),
            "expected 'required _mesh_event' phrasing, got: {detail}",
        );
    }

    #[test]
    fn mesh_rpc_invoke_rejects_duplicate_mesh_event() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" src="#motor">
                    <param name="_mesh_event" expr="'x'"/>
                    <param name="_mesh_event" expr="'y'"/>
                </invoke>
            </state>
        </scxml>"##;
        let (param, detail) = first_mesh_rpc_violation(scxml);
        assert_eq!(param, "_mesh_event");
        assert!(
            detail.contains("exactly once"),
            "expected 'exactly once' phrasing, got: {detail}",
        );
    }

    #[test]
    fn mesh_rpc_invoke_rejects_unknown_reserved_prefix() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" src="#motor">
                    <param name="_mesh_event" expr="'x'"/>
                    <param name="_mesh_oracle" expr="'42'"/>
                </invoke>
            </state>
        </scxml>"##;
        let (param, detail) = first_mesh_rpc_violation(scxml);
        assert_eq!(param, "_mesh_oracle");
        assert!(
            detail.contains("reserved"),
            "expected 'reserved' phrasing, got: {detail}",
        );
    }

    #[test]
    fn mesh_rpc_invoke_rejects_non_integer_deadline() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" src="#motor">
                    <param name="_mesh_event" expr="'x'"/>
                    <param name="_mesh_deadline_ms" expr="'abc'"/>
                </invoke>
            </state>
        </scxml>"##;
        let (param, detail) = first_mesh_rpc_violation(scxml);
        assert_eq!(param, "_mesh_deadline_ms");
        assert!(
            detail.contains("whole number of milliseconds"),
            "expected 'whole number of milliseconds' phrasing, got: {detail}",
        );
    }

    #[test]
    fn mesh_rpc_invoke_accepts_bare_deadline_literal() {
        // Bare numeric literal (`expr="50"` not `expr="'50'"`) is the
        // idiomatic shape for integer-typed params and should parse
        // through the same path as the quoted form.
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" src="#motor">
                    <param name="_mesh_event" expr="'x'"/>
                    <param name="_mesh_deadline_ms" expr="50"/>
                </invoke>
            </state>
        </scxml>"##;
        let info = first_mesh_rpc_invoke(scxml);
        assert_eq!(info.deadline_ms, Some(50));
    }

    // ── §9.5 srcexpr exactly-one rule ───────────────────────────

    #[test]
    fn mesh_rpc_invoke_accepts_srcexpr_alone() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" srcexpr="'#motor_' + id">
                    <param name="_mesh_event" expr="'x'"/>
                </invoke>
            </state>
        </scxml>"##;
        let info = first_mesh_rpc_invoke(scxml);
        assert!(
            info.target.src_literal().is_none(),
            "SrcExpr variant has no build-time literal"
        );
        match &info.target {
            MeshRpcTarget::SrcExpr { srcexpr } => {
                assert_eq!(srcexpr, "'#motor_' + id");
            }
            other => panic!("expected SrcExpr variant, got {other:?}"),
        }
    }

    #[test]
    fn mesh_rpc_invoke_rejects_missing_target() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc">
                    <param name="_mesh_event" expr="'x'"/>
                </invoke>
            </state>
        </scxml>"##;
        use crate::forge::error::{ForgeError, ValidationError};
        let mut parser = SCXMLParser::new();
        let err = parser.parse_string(scxml, "test").unwrap_err();
        match err.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::MeshRpcMissingTarget => {}
                other => panic!("expected MeshRpcMissingTarget, got {other:?}"),
            },
            other => panic!("expected MeshRpcMissingTarget, got {other:?}"),
        }
    }

    #[test]
    fn mesh_rpc_invoke_rejects_both_src_and_srcexpr() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke type="sce:mesh-rpc" src="#motor" srcexpr="'#motor'">
                    <param name="_mesh_event" expr="'x'"/>
                </invoke>
            </state>
        </scxml>"##;
        use crate::forge::error::{ForgeError, ValidationError};
        let mut parser = SCXMLParser::new();
        let err = parser.parse_string(scxml, "test").unwrap_err();
        match err.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::MeshRpcDuplicateTarget => {}
                other => panic!("expected MeshRpcDuplicateTarget, got {other:?}"),
            },
            other => panic!("expected MeshRpcDuplicateTarget, got {other:?}"),
        }
    }

    // ── Session C/D attribute deprecation → Stage 2 hard error ─────

    /// Helper: parse a document and return the first RemovedAttribute
    /// diagnostic payload. Panics with an explanatory message if the
    /// parser succeeded (meaning Stage 2 enforcement is broken).
    fn first_removed_attribute(scxml: &str) -> (String, Option<String>) {
        use crate::forge::error::{ForgeError, ValidationError};
        let mut p = SCXMLParser::new();
        let res = p.parse_string(scxml, "test");
        let err = match res {
            Ok(_) => panic!(
                "parser should reject deprecated sce:* attributes \
                 as hard errors (got Ok)"
            ),
            Err(e) => e,
        };
        match err.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::RemovedAttribute { attribute, event } => (attribute, event),
                other => panic!("expected RemovedAttribute, got: {other:?}"),
            },
            other => panic!("expected RemovedAttribute, got: {other:?}"),
        }
    }

    #[test]
    fn send_with_sce_qos_is_hard_error() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                              xmlns:sce="http://sce.dev/ext"
                              version="1.0" initial="s">
            <state id="s">
                <onentry>
                    <send event="brake.activate" target="#motor" sce:qos="reliable"/>
                </onentry>
            </state>
        </scxml>"##;
        let (attr, event) = first_removed_attribute(scxml);
        assert_eq!(attr, "sce:qos");
        assert_eq!(event.as_deref(), Some("brake.activate"));
    }

    #[test]
    fn send_with_sce_pattern_is_hard_error() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                              xmlns:sce="http://sce.dev/ext"
                              version="1.0" initial="s">
            <state id="s">
                <onentry>
                    <send event="svc.call" target="#motor" sce:pattern="request"/>
                </onentry>
            </state>
        </scxml>"##;
        let (attr, _) = first_removed_attribute(scxml);
        assert_eq!(attr, "sce:pattern");
    }

    #[test]
    fn send_with_sce_reply_timeout_is_hard_error() {
        // reply-timeout was missing from the Stage 1 watch list — Stage 2
        // picks it up alongside qos/pattern/reply-event/deadline/priority.
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                              xmlns:sce="http://sce.dev/ext"
                              version="1.0" initial="s">
            <state id="s">
                <onentry>
                    <send event="svc.call" target="#motor" sce:reply-timeout="500"/>
                </onentry>
            </state>
        </scxml>"##;
        let (attr, _) = first_removed_attribute(scxml);
        assert_eq!(attr, "sce:reply-timeout");
    }

    // ── AuthoredPositions::authored ─────────────────────────

    /// A hand-built splice: `outer.xml` rows 1 and 3 around one row of
    /// `frag.xml`, as `<xi:include>` produces it.
    ///   expanded[0..4)  = "AAA\n"    from outer.xml[0..4)
    ///   expanded[4..11) = "BBBBBB\n" from frag.xml[0..7)
    ///   expanded[11..14)= "CCC"      from outer.xml[4..7)
    fn spliced_positions(document: &str) -> crate::model::AuthoredPositions {
        use crate::position_map::{Origin, PositionMap};
        use std::path::PathBuf;

        let expanded = "AAA\nBBBBBB\nCCC";
        let mut map = PositionMap::default();
        map.register_file(PathBuf::from("outer.xml"), "AAA\nCCC");
        map.register_file(PathBuf::from("frag.xml"), "BBBBBB\n");
        map.push_entry(
            0,
            4,
            Origin::File {
                path: PathBuf::from("outer.xml"),
                source_offset: 0,
            },
        );
        map.push_entry(
            4,
            11,
            Origin::File {
                path: PathBuf::from("frag.xml"),
                source_offset: 0,
            },
        );
        map.push_entry(
            11,
            14,
            Origin::File {
                path: PathBuf::from("outer.xml"),
                source_offset: 4,
            },
        );
        crate::model::AuthoredPositions::new(document, expanded, map)
    }

    fn synthetic_refusal(
        file: &str,
        line: Option<u32>,
        col: Option<u32>,
    ) -> crate::forge::error::Located<crate::forge::error::ForgeError> {
        use crate::forge::error::{ForgeError, Located, XmlError};
        Located::new(
            ForgeError::Xml(XmlError::Parse("synthetic".to_string())),
            file,
            line,
            col,
        )
    }

    #[test]
    fn authored_moves_an_outer_row_into_the_included_file() {
        // Expanded (row 2, col 3) — byte offset 4 + 2 = 6 on the
        // BBBBBB line, which maps to frag.xml (row 1, col 3).
        let positions = spliced_positions("expanded.scxml");
        let moved = positions.authored(synthetic_refusal("expanded.scxml", Some(2), Some(3)));
        assert_eq!(moved.location.file, "frag.xml");
        assert_eq!(moved.location.line, Some(1));
        assert_eq!(moved.location.col, Some(3));
    }

    /// A row with no column is moved all the same, and gains no column.
    /// Refusals raised after parsing carry the row the model recorded and
    /// nothing finer; this used to require both and left such a row in
    /// expanded coordinates under the authored file's name.
    #[test]
    fn authored_moves_a_row_that_has_no_column() {
        let positions = spliced_positions("expanded.scxml");
        let moved = positions.authored(synthetic_refusal("expanded.scxml", Some(3), None));
        assert_eq!(moved.location.file, "outer.xml");
        assert_eq!(
            moved.location.line,
            Some(2),
            "expanded row 3 is outer.xml row 2"
        );
        assert_eq!(moved.location.col, None, "no column is invented");
    }

    /// A document cut from the text `expanded.scxml` names, as an in-line
    /// child is cut from its parent's: `Q\nZZ`, whose row 1 is the start of
    /// that text and whose row 2 stands at byte 6 of it (expanded row 2,
    /// column 3), read in `enclosing` when one is given.
    fn cut_positions(
        enclosing: Option<crate::model::AuthoredPositions>,
    ) -> crate::model::AuthoredPositions {
        use crate::position_map::{Origin, PositionMap};
        use std::path::PathBuf;

        let mut map = PositionMap::default();
        map.register_file(PathBuf::from("expanded.scxml"), "AAA\nBBBBBB\nCCC");
        map.push_entry(
            0,
            2,
            Origin::File {
                path: PathBuf::from("expanded.scxml"),
                source_offset: 0,
            },
        );
        map.push_entry(
            2,
            4,
            Origin::File {
                path: PathBuf::from("expanded.scxml"),
                source_offset: 6,
            },
        );
        crate::model::AuthoredPositions::new("child.scxml", "Q\nZZ", map).within(enclosing)
    }

    /// A position of a cut document is moved on through the document it was
    /// cut from, to where that document's author wrote it; with nothing to
    /// move on through, it stays in the text it was cut from.
    #[test]
    fn a_cut_documents_position_resolves_through_the_text_it_was_cut_from() {
        let alone = cut_positions(None);
        assert_eq!(
            alone.resolve(Some(2), Some(1)),
            Some(("expanded.scxml".to_string(), 2, 3)),
            "without an enclosing document the row stays in the text it was cut from"
        );
        let within = cut_positions(Some(spliced_positions("expanded.scxml")));
        assert_eq!(
            within.resolve(Some(2), Some(1)),
            Some(("frag.xml".to_string(), 1, 3)),
            "expanded row 2 is frag.xml row 1"
        );
        let moved = within.authored(synthetic_refusal("child.scxml", Some(2), Some(1)));
        assert_eq!(moved.location.file, "frag.xml");
        assert_eq!(moved.location.line, Some(1));
        assert_eq!(moved.location.col, Some(3));
    }

    /// An element is named by the file and the row its start tag is written
    /// on, and a position no tag starts at names none, where a resolution of
    /// it answers the nearest row it has.
    ///   expanded = "<a><b/><c/>\n</a>": `<b/>` is row 2 of frag.xml, and
    ///   the rest is outer.xml, whose include stood before `<c/>` on row 2.
    #[test]
    fn an_element_is_written_where_its_start_tag_leads_and_nowhere_else() {
        use crate::position_map::{Origin, PositionMap};
        use std::path::PathBuf;

        let origin = |path: &str, source_offset| Origin::File {
            path: PathBuf::from(path),
            source_offset,
        };
        let mut map = PositionMap::default();
        map.register_file(PathBuf::from("outer.xml"), "<a>\n<i/><c/>\n</a>");
        map.register_file(PathBuf::from("frag.xml"), "<f>\n<b/></f>");
        map.push_entry(0, 3, origin("outer.xml", 0));
        map.push_entry(3, 7, origin("frag.xml", 4));
        map.push_entry(7, 16, origin("outer.xml", 8));
        let positions = crate::model::AuthoredPositions::new("outer.xml", "<a><b/><c/>\n</a>", map);

        let at = |file: &str, row| Some((file.to_string(), row));
        assert_eq!(positions.written_at(1, Some(1)), at("outer.xml", 1));
        assert_eq!(positions.written_at(1, Some(4)), at("frag.xml", 2));
        assert_eq!(positions.written_at(1, Some(8)), at("outer.xml", 2));

        for (line, col) in [
            (1, None),
            (1, Some(0)),
            (1, Some(5)),
            (1, Some(99)),
            (0, Some(1)),
            (9, Some(1)),
        ] {
            assert_eq!(positions.written_at(line, col), None, "{line}:{col:?}");
        }
        assert!(
            positions.resolve(Some(1), None).is_some(),
            "a diagnostic is moved to the row it has"
        );
        assert!(positions.resolve(Some(9), Some(1)).is_some());

        let whole = "<a>\n<b/></a>";
        let plain = crate::model::AuthoredPositions::new(
            "plain.xml",
            whole,
            PositionMap::identity("plain.xml", whole),
        );
        assert_eq!(
            plain.written_at(2, None),
            at("plain.xml", 2),
            "a text nothing was spliced into is the document's own"
        );
    }

    /// An enclosing document that is not the one the cut leads into is not
    /// asked: its rows are another text's.
    #[test]
    fn a_cut_documents_position_is_not_moved_through_another_document() {
        let within = cut_positions(Some(spliced_positions("other.scxml")));
        assert_eq!(
            within.resolve(Some(2), Some(1)),
            Some(("expanded.scxml".to_string(), 2, 3))
        );
    }

    /// A row of a cut document whose own map holds no call site is asked of
    /// the document it was cut from, at the row it stands on there.
    #[test]
    fn a_cut_documents_call_site_is_the_enclosing_documents() {
        use crate::position_map::{Origin, PositionMap};
        use std::path::PathBuf;

        let mut map = PositionMap::default();
        map.register_file(PathBuf::from("outer.xml"), "AAA\nCCC");
        map.push_entry(
            0,
            4,
            Origin::File {
                path: PathBuf::from("outer.xml"),
                source_offset: 0,
            },
        );
        map.push_entry(
            4,
            11,
            Origin::CallSite {
                path: PathBuf::from("uses.xml"),
                row: 7,
                col: 5,
            },
        );
        map.push_entry(
            11,
            14,
            Origin::File {
                path: PathBuf::from("outer.xml"),
                source_offset: 4,
            },
        );
        let enclosing =
            crate::model::AuthoredPositions::new("expanded.scxml", "AAA\nBBBBBB\nCCC", map);
        assert_eq!(
            cut_positions(Some(enclosing)).call_site_on(Some(2)),
            Some(("uses.xml".to_string(), 7, 5))
        );
        assert_eq!(
            cut_positions(None).call_site_on(Some(2)),
            None,
            "a cut document standing in no other has only its own call sites"
        );
    }

    /// Every site a record names is moved, not only its own location.
    #[test]
    fn authored_moves_each_related_site_in_the_document() {
        use crate::forge::error::{RelatedRole, RelatedSite, SourceLocation};
        let positions = spliced_positions("expanded.scxml");
        let refusal = synthetic_refusal("expanded.scxml", Some(3), None).related_to(RelatedSite {
            role: RelatedRole::ConflictingUse,
            location: SourceLocation {
                file: "expanded.scxml".into(),
                line: Some(2),
                col: None,
            },
            actual: None,
        });
        let moved = positions.authored(refusal);
        let site = &moved.related()[0];
        assert_eq!(site.location.file, "frag.xml");
        assert_eq!(site.location.line, Some(1));
        assert_eq!(site.location.col, None);
    }

    /// A position in another document was raised against that document's
    /// own text; moving it through this map would place it in a file it
    /// does not describe.
    #[test]
    fn authored_leaves_another_documents_positions_alone() {
        use crate::forge::error::{RelatedRole, RelatedSite, SourceLocation};
        let positions = spliced_positions("expanded.scxml");
        let refusal =
            synthetic_refusal("imported.scxml", Some(2), Some(3)).related_to(RelatedSite {
                role: RelatedRole::ConflictingUse,
                location: SourceLocation {
                    file: "sibling.scxml".into(),
                    line: Some(3),
                    col: None,
                },
                actual: None,
            });
        let kept = positions.authored(refusal);
        assert_eq!(kept.location.file, "imported.scxml");
        assert_eq!(kept.location.line, Some(2));
        assert_eq!(kept.location.col, Some(3));
        assert_eq!(kept.related()[0].location.file, "sibling.scxml");
        assert_eq!(kept.related()[0].location.line, Some(3));
    }

    #[test]
    fn authored_identity_map_is_noop() {
        // Identity map (no xinclude): the error stays byte-identical, so
        // documents without preprocessor expansion pay no behavioural cost.
        use crate::position_map::PositionMap;

        let text = "<root/>";
        let positions = crate::model::AuthoredPositions::new(
            "some-diag-label",
            text,
            PositionMap::identity("main.scxml", text),
        );
        let kept = positions.authored(synthetic_refusal("some-diag-label", Some(42), Some(17)));
        assert_eq!(kept.location.file, "some-diag-label");
        assert_eq!(kept.location.line, Some(42));
        assert_eq!(kept.location.col, Some(17));
    }

    #[test]
    fn parse_file_remaps_post_expansion_error_into_included_fragment() {
        // End-to-end load-bearing test for the remap wiring: if
        // `parse_file`'s `.map_err(|err| positions.authored(err))` line
        // ever gets deleted, this test fails. Without it, the
        // unit tests above still pass — proving `authored`
        // works in isolation — but the pipeline would silently
        // emit expanded coordinates, which is exactly the bug this
        // commit closes.
        //
        // Shape: main.scxml has an outer <state> with a single
        // <xi:include> pointing at frag.xml. frag.xml declares two
        // <invoke id="dup"/> — §scxml-3.14 duplicate-id catches
        // this during parse_impl's invoke parse, producing a
        // Located<ValidationError::DuplicateId> whose raw row/col
        // lie in the expanded document. After remap, the location
        // must resolve to frag.xml at the second invoke's real
        // (row, col) inside frag.xml — not at an expanded offset
        // the operator cannot navigate.
        use crate::forge::error::{ForgeError, ValidationError};
        use std::fs;
        use tempfile::TempDir;

        let tmp = TempDir::new().expect("tempdir");
        let frag_path = tmp.path().join("frag.xml");
        let main_path = tmp.path().join("main.scxml");

        let frag = r#"<fragment>
<invoke id="dup" type="http://www.w3.org/TR/scxml/"/>
<invoke id="dup" type="http://www.w3.org/TR/scxml/"/>
</fragment>"#;
        fs::write(&frag_path, frag).unwrap();

        // Outer file also has boilerplate lines before the include
        // so any confusion between outer row and fragment row
        // produces a visibly wrong answer.
        let main = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
        xmlns:xi="http://www.w3.org/2001/XInclude"
        version="1.0" initial="s">
    <state id="s">
        <xi:include href="frag.xml"/>
    </state>
</scxml>"#;
        fs::write(&main_path, main).unwrap();

        let mut parser = SCXMLParser::new();
        let err = parser
            .parse_file(main_path.to_str().unwrap())
            .expect_err("duplicate <invoke id> must fail");

        // Error kind: DuplicateId for <invoke id>.
        match &err.error {
            ForgeError::Validation(boxed) => match boxed.as_ref() {
                ValidationError::DuplicateId { what, id, .. } => {
                    assert_eq!(what, "<invoke id>");
                    assert_eq!(id, "dup");
                }
                other => panic!("expected DuplicateId, got: {other:?}"),
            },
            other => panic!("expected DuplicateId, got: {other:?}"),
        }

        // Location must be remapped to frag.xml, not to main.scxml
        // or an expanded label.
        assert!(
            err.location.file.ends_with("frag.xml"),
            "expected location.file to end with 'frag.xml' (got {:?})",
            err.location.file,
        );

        // The second <invoke id="dup"/> lives on line 3 of frag.xml
        // (line 1 is <fragment>, line 2 is the first invoke).
        // Without remap, this would report the expanded document's
        // line, which depends on the splice offset and is ≠ 3.
        assert_eq!(err.location.line, Some(3), "expected frag.xml line 3");
    }

    #[test]
    fn parse_file_remaps_post_expansion_error_into_template_body() {
        // End-to-end load-bearing test for the template half of
        // preprocessor coordinate mapping: if `parse_file` ever
        // stops threading `template::expand`'s `PositionMap` into
        // `AuthoredPositions::authored`, this test fails while the unit
        // tests still pass (proving the pipeline wiring — not just
        // the map-building — is exercised).
        //
        // Shape: main.scxml hosts a single `<sce:use>` pointing at
        // t.xml. t.xml declares two `<invoke id="{$id}">` in a
        // row — parameterised over `{$id}` so the same value is
        // spliced twice, producing duplicate invoke ids after
        // expansion. parse_impl's §scxml-3.14 duplicate-id
        // check stands where its actual, the duplicated id, begins
        // (SCE_ERROR_CONTRACT.md §2.2): on the second `<invoke>`, at
        // the `dup` the call site spliced in, so Origin::CallSite
        // routes the diagnostic back to the `<sce:use>` row of
        // main.scxml that wrote it, not to the expanded document's
        // row. If `parse_file` were to drop template's map and keep
        // feeding `xinclude_map` into `AuthoredPositions::authored`,
        // the lookup would resolve the expanded offset against the
        // post-xinclude document (identity over main.scxml here) and
        // point at the expanded row of the second `<invoke>`, past
        // the `<sce:use>` row — the assertion below would then fail.
        //
        // This is the template-half analogue of
        // `parse_file_remaps_post_expansion_error_into_included_fragment`;
        // together they cover the two preprocessor stages sharing
        // the single `AuthoredPositions::authored` boundary at
        // `parse_file`'s `.map_err(...)` line.
        use crate::forge::error::{ForgeError, ValidationError};
        use std::fs;
        use tempfile::TempDir;

        let tmp = TempDir::new().expect("tempdir");
        let t_path = tmp.path().join("t.xml");
        let main_path = tmp.path().join("main.scxml");

        // Template file — two `<invoke>` declarations share the
        // same `{$id}` param so one call-site binding produces a
        // duplicate. The second `<invoke>` is the element refused;
        // its id is the value the call site supplied.
        //
        // Lines:
        //   1: <sce:template ...>
        //   2:   <sce:param name="id" required="true"/>
        //   3:   <invoke id="{$id}" type="..."/>
        //   4:   <invoke id="{$id}" type="..."/>
        //   5: </sce:template>
        let template_raw = r#"<sce:template xmlns:sce="http://sce.dev/ext" name="t">
  <sce:param name="id" required="true"/>
  <invoke id="{$id}" type="http://www.w3.org/TR/scxml/"/>
  <invoke id="{$id}" type="http://www.w3.org/TR/scxml/"/>
</sce:template>"#;
        fs::write(&t_path, template_raw).unwrap();

        // Main file — `<sce:use>` lives inside a `<state>` so
        // both invokes parent the same state and the duplicate-id
        // check runs against the state's invoke set.
        let main = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s">
    <state id="s">
        <sce:use template="t.xml" id="dup"/>
    </state>
</scxml>"#;
        fs::write(&main_path, main).unwrap();

        let mut parser = SCXMLParser::new();
        let err = parser
            .parse_file(main_path.to_str().unwrap())
            .expect_err("duplicate <invoke id> must fail");

        match &err.error {
            ForgeError::Validation(boxed) => match boxed.as_ref() {
                ValidationError::DuplicateId { what, id, .. } => {
                    assert_eq!(what, "<invoke id>");
                    assert_eq!(id, "dup");
                }
                other => panic!("expected DuplicateId, got: {other:?}"),
            },
            other => panic!("expected DuplicateId, got: {other:?}"),
        }

        // Location must be remapped to the call site — the
        // duplicated id's bytes were substituted from the
        // `<sce:use id="dup">` binding in main.scxml, not copied
        // from t.xml.
        assert!(
            err.location.file.ends_with("main.scxml"),
            "expected location.file to end with 'main.scxml' (got {:?})",
            err.location.file,
        );
        // The `<sce:use>` that binds `id` lives on line 5 of
        // main.scxml. Without the template-map thread, the reported
        // line would be the row the second `<invoke>` lands at in
        // the in-memory post-template document — which is past 5,
        // because the spliced body puts a line break before it.
        assert_eq!(
            err.location.line,
            Some(5),
            "expected main.scxml line 5, the <sce:use> that wrote the id",
        );
    }

    #[test]
    fn parse_file_remaps_post_expansion_error_into_callsite() {
        // End-to-end load-bearing test for the `Origin::CallSite`
        // branch of preprocessor coordinate mapping. The sibling
        // `parse_file_remaps_post_expansion_error_into_template_body`
        // exercises template-body bytes (`Origin::File`); this test
        // exercises the bytes synthesised by `{$param}` substitution.
        // Together they pin both arms of the composition chain
        //   parse_file → template::expand
        //   → substitute_into_template_with_map
        //   → apply_substitution_with_tracking (CallSite emission)
        //   → append_mapped_substring
        //   → outer map → lookup → SourcePos
        // staying wired end-to-end. Without this test, every layer
        // has unit coverage but no consumer depends on the chain
        // keeping CallSite entries intact — exactly the
        // `feedback_built_but_unconsumed.md` hazard.
        //
        // Shape: a unique substring is bound to a required `<sce:use
        // id="...">` param; the template body splices it via
        // `{$id}`. After expansion we locate the marker in the
        // returned text and assert every byte in its range resolves
        // through `PositionMap::lookup` to the *caller's*
        // `<sce:use>` element row/col, not to the template file.
        // Drives `template::expand` directly rather than `parse_file`
        // — most validators report at element-open offsets (which
        // are template-body bytes), so coercing one to fire inside a
        // substituted attribute value is fragile across libxml2 /
        // roxmltree versions. The narrower entry point still walks
        // the same composition primitives.
        //
        // Load-bearing verification (manual, in-session): swap the
        // `Origin::CallSite { ... }` emission inside
        // `template::apply_substitution_with_tracking` for
        // `Origin::File { path: template_path.to_path_buf(), ... }`
        // and re-run; the marker bytes then resolve to `t.xml` and
        // the assertions below fail. Restore to confirm green.
        use crate::position_map::PositionMap;
        use crate::template;
        use std::fs;
        use tempfile::TempDir;

        let tmp = TempDir::new().expect("tempdir");
        let t_path = tmp.path().join("t.xml");
        let main_path = tmp.path().join("main.scxml");

        let template_raw = r#"<sce:template xmlns:sce="http://sce.dev/ext" name="t">
  <sce:param name="id" required="true"/>
  <marker value="{$id}"/>
</sce:template>"#;
        fs::write(&t_path, template_raw).unwrap();

        // Distinctive marker that a) the user's `find` can locate
        // unambiguously in the expanded output, and b) cannot
        // collide with template-file bytes since the template never
        // contains it literally.
        const MARKER: &str = "ZZZ_UNIQUE_MARKER_ZZZ";
        let main_src = format!(
            "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\"\n\
             \x20\x20\x20\x20xmlns:sce=\"http://sce.dev/ext\"\n\
             \x20\x20\x20\x20version=\"1.0\" initial=\"s\">\n\
             \x20\x20\x20\x20<sce:use template=\"t.xml\" id=\"{MARKER}\"/>\n\
             </scxml>"
        );
        fs::write(&main_path, &main_src).unwrap();

        let input_map = PositionMap::identity(main_path.to_str().unwrap(), &main_src);
        let (expanded, map, _deps) = template::expand(
            &main_src,
            main_path.to_str().unwrap(),
            Some(tmp.path()),
            &[],
            &input_map,
        )
        .expect("template expansion succeeds");

        // The marker must appear exactly once in the expanded
        // output — the `id="..."` value spliced into `{$id}`. Both
        // checks (presence + uniqueness) guard against an expander
        // change that drops or duplicates substitutions.
        let marker_offset = expanded.find(MARKER).expect(
            "marker substring must be present in expanded document — \
             splice path produced no output",
        );
        assert!(
            expanded[marker_offset + MARKER.len()..]
                .find(MARKER)
                .is_none(),
            "marker must be unique in expanded output",
        );

        // The `<sce:use>` element in `main.scxml` lives on row 4
        // (lines 1-3 are the `<scxml>` open spread across three
        // lines), col 5 (4-space indent before `<`). roxmltree's
        // `range().start` points at `<`, and
        // `apply_substitution_with_tracking` records the call-site
        // (row, col) supplied by `expand_impl`'s `doc_loc` — i.e.
        // exactly that position.
        let use_row = 4u32;
        let use_col = 5u32;

        // Sweep the entire marker range, not just the first byte.
        // CallSite collapse means *every* byte in the substituted
        // run must point at the same call-site (row, col); a future
        // refactor that emits per-byte File entries would slip past
        // a single-byte spot-check.
        for byte_in_marker in 0..MARKER.len() {
            let pos = map.lookup(marker_offset + byte_in_marker);
            assert!(
                pos.file.ends_with("main.scxml"),
                "marker byte {byte_in_marker} must remap to caller \
                 (main.scxml), got {:?}",
                pos.file,
            );
            assert_eq!(
                (pos.row, pos.col),
                (use_row, use_col),
                "marker byte {byte_in_marker} must point at <sce:use> \
                 (row={use_row}, col={use_col}); CallSite collapse \
                 violated",
            );
        }
    }

    #[test]
    fn authored_walks_xsd_multi_record_container() {
        // XSD validation is a multi-record container — the outer
        // Located has no (line, col) of its own, but each XsdDiag
        // carries its own line. The mapping descends into the container
        // so per-record lines resolve to source — and a violation inside
        // the spliced fragment names the fragment's file, since the
        // container's label is the outer document's.
        use crate::forge::error::{ForgeError, Located, XmlError};
        use crate::forge::xsd_validator::{XsdDiag, XsdErrors};

        // The expander registers the outer document under the label it
        // was handed, so the label and the map's outer file are one name.
        let positions = spliced_positions("outer.xml");
        let xsd_errs = XsdErrors {
            source_label: "outer.xml".to_string(),
            diagnostics: vec![
                XsdDiag {
                    line: Some(2),
                    col: Some(3),
                    message: "violation on frag line".to_string(),
                    file: None,
                },
                XsdDiag {
                    line: Some(3),
                    col: None,
                    message: "violation on tail line".to_string(),
                    file: None,
                },
            ],
        };
        let err = Located::new(
            ForgeError::Xml(XmlError::SchemaValidation(xsd_errs)),
            "outer.xml",
            None,
            None,
        );
        let moved = positions.authored(err);

        let ForgeError::Xml(XmlError::SchemaValidation(ref xsd)) = moved.error else {
            panic!("expected SchemaValidation variant");
        };
        // Record 0: expanded (2, 3) → frag.xml (1, 3), and it says so.
        assert_eq!(xsd.diagnostics[0].line, Some(1));
        assert_eq!(xsd.diagnostics[0].col, Some(3));
        assert_eq!(xsd.diagnostics[0].file.as_deref(), Some("frag.xml"));
        // Record 1: expanded (3, ?) → outer.xml (2, ?), the container's
        // own document. Col was None on input and stays None.
        assert_eq!(xsd.diagnostics[1].line, Some(2));
        assert_eq!(xsd.diagnostics[1].col, None);
        assert_eq!(xsd.diagnostics[1].file, None);
    }

    // ── §wire-W4 Stage D: ParseError cross-side drift tests ────────
    //
    // Sister tests to W3's `cpp_xinclude_subtypes_match_rust_diagnostic_codes`
    // and `cpp_xinclude_subtype_code_returns_rust_wire_string` in
    // `sce-build/src/xinclude.rs`. α-strict scope: 2 NEW wire codes
    // (`xml/file-not-found`, `xml/wrong-root-element`) have full Rust
    // producers in this module's `parse_file` / `parse_impl`; the
    // other 3 C++ ParseError leaves (ParseXmlFailed, ParseException,
    // ParseNoRootElement) reuse the existing `xml/parse` wire code
    // because the Rust error model has no distinct producer for those
    // scenarios — Result-based, no exceptions, roxmltree always-has-
    // root.

    /// Pin the 1:1 mapping between Rust `XmlError::FileNotFound` /
    /// `WrongRootElement` variants, the `xml/*` `DiagnosticCode`s
    /// they emit, and the C++ `SCE::parsing::Parse<Variant>` subtypes
    /// declared in `sce/include/parsing/ParseError.h`. Also asserts
    /// the 3 reused-code leaves exist (they share `xml/parse` so they
    /// don't need a Rust XmlError variant — the wire-share is α-strict
    /// design per §wire-W4 D2).
    ///
    /// A commit on any one side that fails to update the other two is
    /// the drift this test catches.
    #[test]
    fn cpp_parse_subtypes_match_rust_diagnostic_codes() {
        // The 2 NEW W4 wire codes paired with their C++ class names.
        let rust_to_cpp_new: &[(&str, &str)] = &[
            ("xml/file-not-found", "ParseFileNotFound"),
            ("xml/wrong-root-element", "ParseWrongRootElement"),
        ];
        assert_eq!(
            rust_to_cpp_new.len(),
            2,
            "Expected 2 NEW α-strict wire codes; update if scope grew"
        );

        // The 3 reused-code leaves (no Rust XmlError variant by α-strict
        // design — see ParseError.h per-leaf comments). They still must
        // exist as ParseError subclasses to compile.
        let reused_code_cpp: &[&str] = &["ParseXmlFailed", "ParseException", "ParseNoRootElement"];

        let expected_cpp: BTreeSet<&str> = rust_to_cpp_new
            .iter()
            .map(|(_, cpp)| *cpp)
            .chain(reused_code_cpp.iter().copied())
            .collect();
        assert_eq!(
            expected_cpp.len(),
            5,
            "Expected 5 distinct ParseError subtypes (α-strict)"
        );

        let hdr = include_str!("../../sce/include/parsing/ParseError.h");
        let re = regex::Regex::new(r"class\s+(Parse\w+)\s*:\s*public\s+ParseError\b").unwrap();
        let mut found: BTreeSet<String> = BTreeSet::new();
        for captures in re.captures_iter(hdr) {
            found.insert(captures[1].to_string());
        }

        assert!(
            !found.is_empty(),
            "sce/include/parsing/ParseError.h must declare at least \
             one `class Parse<Variant> : public ParseError` — if the \
             declaration shape changed, update this drift test in the \
             same commit"
        );

        let found_refs: BTreeSet<&str> = found.iter().map(|s| s.as_str()).collect();
        assert_eq!(
            found_refs, expected_cpp,
            "ParseError subtype drift: C++ header = {:?}, expected \
             (5 leaves: 2 NEW-code + 3 reused-code) = {:?}. \
             Change both sides in the same commit (§wire-W4).",
            found_refs, expected_cpp
        );

        // Cross-check: every NEW Rust `DiagnosticCode` slash-path
        // MUST be spelled as the `serde(rename = \"...\")` literal in
        // `sce-build/src/forge/diagnostic.rs`. Catches a future
        // rename of the wire string on the Rust side without a C++
        // counter-edit.
        let diag = include_str!("forge/diagnostic.rs");
        for (rust_code, cpp_name) in rust_to_cpp_new {
            let needle = format!("\"{}\"", rust_code);
            assert!(
                diag.contains(&needle),
                "DiagnosticCode `{}` (paired with C++ `{}`) is not \
                 declared as a `serde(rename)` literal in \
                 sce-build/src/forge/diagnostic.rs. Keep the wire \
                 name, the Rust variant, and the C++ subtype in \
                 sync — see §wire-W4.",
                rust_code,
                cpp_name
            );
        }
    }

    /// Pin the wire-string return literal inside each C++
    /// `Parse<Variant>` subtype's `code()` body. §wire-W4 makes the
    /// 2 NEW-code leaves return their distinct `xml/*` strings while
    /// the 3 reused-code leaves all return `\"xml/parse\"` — both
    /// halves are pinned so a future rename on either side cannot
    /// drift the JSON wire contract silently.
    ///
    /// The bite: changing `return \"xml/file-not-found\"` to
    /// `return \"xml/file-not-foundXXX\"` in `ParseError.h` reds here
    /// with a pointed `does not contain` diff naming the exact class
    /// and exact missing literal.
    #[test]
    fn cpp_parse_subtype_code_returns_rust_wire_string() {
        // Pair every C++ class with its expected wire string. 2 leaves
        // get NEW codes; 3 share `xml/parse`.
        let class_to_code: &[(&str, &str)] = &[
            ("ParseFileNotFound", "xml/file-not-found"),
            ("ParseWrongRootElement", "xml/wrong-root-element"),
            ("ParseXmlFailed", "xml/parse"),
            ("ParseException", "xml/parse"),
            ("ParseNoRootElement", "xml/parse"),
        ];
        assert_eq!(class_to_code.len(), 5, "α-strict 5-leaf inventory");

        let hdr = include_str!("../../sce/include/parsing/ParseError.h");

        for (cpp_class, expected_code) in class_to_code {
            // Locate the class block. The header's shape (one class
            // per subtype, each terminated with `};`) keeps a forward
            // `find(\"};\")` accurate enough for a drift guard; if a
            // future rewrite nests braces inside a subtype we update
            // this scanner in the same commit.
            let class_marker = format!("class {} : public ParseError", cpp_class);
            let class_start = hdr.find(&class_marker).unwrap_or_else(|| {
                panic!(
                    "class `{}` not found in sce/include/parsing/\
                     ParseError.h — drift in subtype naming, see \
                     `cpp_parse_subtypes_match_rust_diagnostic_codes`",
                    cpp_class
                )
            });
            let body_start = hdr[class_start..].find('{').unwrap() + class_start + 1;
            let body_end_rel = hdr[body_start..].find("};").unwrap();
            let body = &hdr[body_start..body_start + body_end_rel];

            let needle = format!("return \"{}\";", expected_code);
            assert!(
                body.contains(&needle),
                "Class `{}` body does not contain `{}` — the C++ \
                 subtype's `code()` override must return the expected \
                 wire literal exactly so the JSON wire emitted by \
                 `to_json()` agrees with `--error-format=json`. RFC \
                 §W4 / SCE_ERROR_CONTRACT.md §3.",
                cpp_class,
                needle
            );
        }

        // Sanity-count: the header should declare exactly 5 `code()`
        // overrides on leaves + 1 pure-virtual on the base = 6
        // occurrences. A 6th leaf (or a missing one) reds with a
        // count diff rather than silently passing.
        let override_count = hdr
            .matches("std::string_view code() const noexcept override")
            .count();
        assert_eq!(
            override_count, 6,
            "expected 6 `code() const noexcept override` lines in \
             ParseError.h (1 pure-virtual on ParseError + 5 subtype \
             overrides); found {}",
            override_count
        );
    }

    // ── SCE Protocol-Synthesis RFC §synth-5-E — `<sce:on-sample>` structural tests ──
    //
    // These cover the SCXML extension's parser-AST + 3 structural
    // validator surfaces. Cross-ref behaviour (link-not-declared,
    // link-wrong-kind) is gated on the `SceCrossDocRegistry` and
    // is not exercised here.

    fn on_sample_test_doc(states_body: &str) -> String {
        format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0"
       initial="running"
       datamodel="ecmascript"
       sce:kind="statechart">
{states_body}
</scxml>"##
        )
    }

    #[test]
    fn on_sample_basic_parses() {
        // The AST node is collected from a valid
        // <state> parent, with link/event recorded verbatim.
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <sce:on-sample link="scout_link" event="scout.tick"/>
    <transition event="scout.tick" target="running"/>
  </state>"##,
        );
        let model = SCXMLParser::new()
            .parse_string(&xml, "on_sample_basic")
            .expect("parse");
        let running = &model.states["running"];
        assert_eq!(running.on_sample_blocks.len(), 1);
        let block = &running.on_sample_blocks[0];
        assert_eq!(block.link, "scout_link");
        assert_eq!(block.event, "scout.tick");
        assert_eq!(block.document_order, 0);
    }

    #[test]
    fn on_sample_multi_link_per_state_parses() {
        // Multiple distinct links allowed in one
        // state. Document-order indices are 0-based.
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <sce:on-sample link="scout_link"  event="scout.tick"/>
    <sce:on-sample link="status_link" event="status.tick"/>
    <transition event="scout.tick"  target="running"/>
    <transition event="status.tick" target="running"/>
  </state>"##,
        );
        let model = SCXMLParser::new()
            .parse_string(&xml, "on_sample_multi_link")
            .expect("parse");
        let running = &model.states["running"];
        assert_eq!(running.on_sample_blocks.len(), 2);
        assert_eq!(running.on_sample_blocks[0].link, "scout_link");
        assert_eq!(running.on_sample_blocks[1].link, "status_link");
        assert_eq!(running.on_sample_blocks[0].document_order, 0);
        assert_eq!(running.on_sample_blocks[1].document_order, 1);
    }

    #[test]
    fn on_sample_invalid_parent_at_root_rejected() {
        // The placement rule rejects on-sample blocks
        // outside <state>/<parallel>. Root-level placement is the
        // canonical author-mistake — the diagnostic surfaces the
        // crossing parent name verbatim.
        let xml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0"
       initial="running"
       datamodel="ecmascript"
       sce:kind="statechart">
  <sce:on-sample link="scout_link" event="scout.tick"/>
  <state id="running">
    <transition event="scout.tick" target="running"/>
  </state>
</scxml>"##;
        let err = SCXMLParser::new()
            .parse_string(xml, "on_sample_root_reject")
            .expect_err("root-level <sce:on-sample> must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("OnSampleInvalidParent"),
            "expected OnSampleInvalidParent, got: {err_str}"
        );
        assert!(
            err_str.contains("scxml"),
            "diagnostic should name the crossing parent: {err_str}"
        );
    }

    #[test]
    fn on_sample_invalid_parent_inside_onentry_rejected() {
        // <onentry> inside <state> looks plausible but is not one of
        // the two valid parents — the placement rule is parent-tag
        // exact, not ancestor-loose.
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <onentry>
      <sce:on-sample link="scout_link" event="scout.tick"/>
    </onentry>
    <transition event="scout.tick" target="running"/>
  </state>"##,
        );
        let err = SCXMLParser::new()
            .parse_string(&xml, "on_sample_onentry_reject")
            .expect_err("<sce:on-sample> inside <onentry> must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("OnSampleInvalidParent"),
            "expected OnSampleInvalidParent, got: {err_str}"
        );
        assert!(
            err_str.contains("onentry"),
            "diagnostic should name <onentry> as the crossing parent: {err_str}"
        );
    }

    #[test]
    fn on_sample_duplicate_link_rejected() {
        // Uniqueness: same link declared twice in
        // one state is rejected even though multi-link fan-in is
        // allowed.
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <sce:on-sample link="scout_link" event="scout.tick"/>
    <sce:on-sample link="scout_link" event="scout.refresh"/>
    <transition event="scout.tick" target="running"/>
  </state>"##,
        );
        let err = SCXMLParser::new()
            .parse_string(&xml, "on_sample_dup_reject")
            .expect_err("duplicate link must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("OnSampleLinkDuplicateInState"),
            "expected OnSampleLinkDuplicateInState, got: {err_str}"
        );
        assert!(
            err_str.contains("scout_link"),
            "diagnostic should name the duplicated link: {err_str}"
        );
    }

    #[test]
    fn on_sample_event_name_conflict_with_error_prefix_rejected() {
        // Event names colliding with the W3C SCXML
        // §5.10 internal-event prefix family (error.*, done.*) are
        // rejected. `error.io` is the canonical regression case.
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <sce:on-sample link="scout_link" event="error.io"/>
    <transition event="error.io" target="running"/>
  </state>"##,
        );
        let err = SCXMLParser::new()
            .parse_string(&xml, "on_sample_event_conflict")
            .expect_err("event name colliding with error.* must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("OnSampleEventNameConflict"),
            "expected OnSampleEventNameConflict, got: {err_str}"
        );
        assert!(
            err_str.contains("error."),
            "diagnostic should quote the reserved prefix: {err_str}"
        );
    }

    #[test]
    fn on_sample_event_name_done_prefix_rejected() {
        // Symmetric coverage for the done.* prefix — both halves of
        // the W3C internal-event family must reject.
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <sce:on-sample link="scout_link" event="done.state.foo"/>
    <transition event="done.state.foo" target="running"/>
  </state>"##,
        );
        let err = SCXMLParser::new()
            .parse_string(&xml, "on_sample_done_conflict")
            .expect_err("event name colliding with done.* must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("OnSampleEventNameConflict"),
            "expected OnSampleEventNameConflict, got: {err_str}"
        );
    }

    // ── SCE Protocol-Synthesis RFC §synth-5-E — `<sce:on-sample>` cross-ref ───────
    //
    // Cross-ref validator integrates with the build's
    // SceCrossDocRegistry (populated by walking every parsed `.forge`
    // file). Tests below construct a synthetic SCXMLModel via
    // `parse_string` (so all of the structural validators
    // fire) and then invoke `validate_on_sample_link_references`
    // with various registry shapes.

    fn parse_running_with_link(link: &str) -> crate::model::SCXMLModel {
        let xml = on_sample_test_doc(&format!(
            r##"  <state id="running">
    <sce:on-sample link="{link}" event="scout.tick"/>
    <transition event="scout.tick" target="running"/>
  </state>"##
        ));
        SCXMLParser::new()
            .parse_string(&xml, "cross_ref_test")
            .expect("parse + structural validation")
    }

    /// Build a synthetic forge link document for cross-ref tests. Any
    /// stage-pool reference passed via `stage_pool` lands on the
    /// `LinkModel.stage_pool` field, which `record_document` then
    /// captures into the registry's sparse `stage_pools` map.
    fn make_link_doc(name: &str, stage_pool: Option<&str>) -> crate::forge::model::ForgeDocument {
        use crate::forge::model::{BackpressurePolicy, ForgeDocument, LinkClass, LinkModel};
        ForgeDocument::Link(LinkModel {
            name: name.to_string(),
            class: LinkClass::Udp,
            framer: "scout_frame_codec".to_string(),
            framer_length: None,
            backpressure: BackpressurePolicy::Drop,
            inbound: vec![],
            outbound: vec![],
            rx_pool: None,
            tx_pool: None,
            stage_pool: stage_pool.map(String::from),
            accept_stage_copy_rate: false,
            tx: Default::default(),
            instances: Default::default(),
            // Synthetic test helper — not built from a real
            // `<scxml>` element, so §synth-5-O Atomic 0c populates the
            // post-emit walker with the same fixture stub the rest
            // of these tests use.
            source_location: None,
        })
    }

    #[test]
    fn cross_ref_link_resolves_when_registered() {
        // Happy path: the registry knows the link by name AND records
        // a `<sce:stage-pool>` for it (RFC §synth-5-E stage-pool gate) →
        // both checks pass, no diagnostic.
        use crate::forge::cross_doc_registry::SceCrossDocRegistry;
        use crate::forge::pool_registry::ForgePoolRegistry;
        let model = parse_running_with_link("scout_link");
        let mut registry = SceCrossDocRegistry::new();
        registry.record_document(&make_link_doc("scout_link", Some("scout_stage_pool")));
        let pool_registry = ForgePoolRegistry::new();
        validate_on_sample_link_references(&model, &registry, &pool_registry, "cross_ref_test")
            .expect("registered link with stage_pool resolves cleanly");
    }

    #[test]
    fn cross_ref_link_not_declared_emits_candidates() {
        // Sad path: the registry holds a different name → the
        // unresolved reference surfaces as
        // `OnSampleLinkNotDeclared` with the registry's actual
        // link names (sorted) as `Fix::ReplaceOneOf` candidates.
        use crate::forge::cross_doc_registry::{SceCrossDocRegistry, ScxmlDocKind};
        use crate::forge::pool_registry::ForgePoolRegistry;
        let model = parse_running_with_link("scout_link");
        let mut registry = SceCrossDocRegistry::new();
        registry.record("status_link", ScxmlDocKind::Link);
        let pool_registry = ForgePoolRegistry::new();
        let err =
            validate_on_sample_link_references(&model, &registry, &pool_registry, "cross_ref_test")
                .expect_err("unregistered link must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("OnSampleLinkNotDeclared"),
            "expected OnSampleLinkNotDeclared, got: {err_str}"
        );
        assert!(
            err_str.contains("scout_link"),
            "diagnostic should name the unresolved link: {err_str}"
        );
        assert!(
            err_str.contains("status_link"),
            "diagnostic should carry candidates: {err_str}"
        );
    }

    #[test]
    fn cross_ref_empty_registry_yields_empty_candidates() {
        // Edge case: no link kinds registered anywhere in the
        // build → diagnostic still fires (NotDeclared) with an
        // empty candidate list, signalling "likely missing
        // .forge file" to the author.
        use crate::forge::cross_doc_registry::SceCrossDocRegistry;
        use crate::forge::pool_registry::ForgePoolRegistry;
        let model = parse_running_with_link("scout_link");
        let registry = SceCrossDocRegistry::new();
        let pool_registry = ForgePoolRegistry::new();
        let err =
            validate_on_sample_link_references(&model, &registry, &pool_registry, "cross_ref_test")
                .expect_err("empty registry → reference must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("OnSampleLinkNotDeclared"),
            "expected OnSampleLinkNotDeclared, got: {err_str}"
        );
        // Candidates vec should be empty in the printed Debug form.
        assert!(
            err_str.contains("candidates: []"),
            "empty registry should yield empty candidates list: {err_str}"
        );
    }

    #[test]
    fn cross_ref_no_on_sample_blocks_is_noop() {
        // States without `<sce:on-sample>` produce no validator
        // surface — empty registry is fine.
        use crate::forge::cross_doc_registry::SceCrossDocRegistry;
        use crate::forge::pool_registry::ForgePoolRegistry;
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <transition event="external" target="running"/>
  </state>"##,
        );
        let model = SCXMLParser::new()
            .parse_string(&xml, "cross_ref_noop")
            .expect("parse");
        let registry = SceCrossDocRegistry::new();
        let pool_registry = ForgePoolRegistry::new();
        validate_on_sample_link_references(&model, &registry, &pool_registry, "cross_ref_noop")
            .expect("states without on-sample blocks need no registry entries");
    }

    // ── SCE Protocol-Synthesis RFC §synth-5-E — stage-pool gate ──
    //
    // The stage-pool gate is a third validator gate after the kind-resolution gates:
    // a registered link without `<sce:stage-pool>` cannot back an
    // `<sce:on-sample>` subscriber that ever reaches `Sample::take()`.
    // Tests below pin both arms (resolves on stage_pool present,
    // rejects on stage_pool absent) plus the candidate list shape.

    #[test]
    fn cross_ref_link_without_stage_pool_emits_take_diagnostic() {
        use crate::forge::cross_doc_registry::SceCrossDocRegistry;
        use crate::forge::pool_registry::{ForgePoolKind, ForgePoolRegistry};
        let model = parse_running_with_link("scout_link");
        let mut registry = SceCrossDocRegistry::new();
        // Link is registered (kind matches) BUT has no `<sce:stage-pool>`
        // — the η' gate fires `pool/sample-take-without-stage-pool`.
        registry.record_document(&make_link_doc("scout_link", None));
        let mut pool_registry = ForgePoolRegistry::new();
        pool_registry.record("scout_stage_pool", ForgePoolKind::BufferPool);
        pool_registry.record("alt_stage_pool", ForgePoolKind::BufferPool);
        let err =
            validate_on_sample_link_references(&model, &registry, &pool_registry, "cross_ref_test")
                .expect_err("on-sample on link without stage_pool must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("PoolSampleTakeWithoutStagePool"),
            "expected PoolSampleTakeWithoutStagePool, got: {err_str}"
        );
        assert!(
            err_str.contains("scout_link"),
            "diagnostic should name the link: {err_str}"
        );
        // Candidate list pulls from the pool registry's buffer-pool kind
        // names so authors see a concrete `<sce:stage-pool>` `ref` target.
        assert!(
            err_str.contains("alt_stage_pool"),
            "diagnostic should carry pool-registry candidates: {err_str}"
        );
        assert!(
            err_str.contains("scout_stage_pool"),
            "diagnostic should carry pool-registry candidates: {err_str}"
        );
    }

    #[test]
    fn cross_ref_link_with_stage_pool_no_pool_registry_still_passes() {
        // A1 only inspects the link's stage_pool *presence* — it does
        // not cross-resolve the named pool against the build's pool
        // registry (that's the rx_pool / tx_pool slot-size validator's
        // territory; for stage_pool the pool kind validation defers to
        // the deploy-side `mesh/deploy-stage-pool-*` family). So a
        // link that declares `<sce:stage-pool>` resolves cleanly even
        // when the pool registry is empty.
        use crate::forge::cross_doc_registry::SceCrossDocRegistry;
        use crate::forge::pool_registry::ForgePoolRegistry;
        let model = parse_running_with_link("scout_link");
        let mut registry = SceCrossDocRegistry::new();
        registry.record_document(&make_link_doc("scout_link", Some("scout_stage_pool")));
        let pool_registry = ForgePoolRegistry::new();
        validate_on_sample_link_references(&model, &registry, &pool_registry, "cross_ref_test")
            .expect("link with stage_pool resolves regardless of pool registry contents");
    }

    // ── SCE Protocol-Synthesis RFC §synth-5-E — `callback="rust:..."` ──
    //
    // The optional `<sce:on-sample callback="rust:crate::path::fn">`
    // attribute pairs with the `validate_on_sample_callback_paths`
    // structural validator that enforces the accepted Rust path subset.
    // Tests below pin: AST round-trip, happy path, four reachable failure
    // arms (empty, unknown prefix, malformed `::`, malformed segment).

    fn parse_running_with_callback(callback: Option<&str>) -> crate::model::SCXMLModel {
        let inner = match callback {
            Some(cb) => format!(
                r##"  <state id="running">
    <sce:on-sample link="scout_link" event="scout.tick" callback="{cb}"/>
    <transition event="scout.tick" target="running"/>
  </state>"##
            ),
            None => r##"  <state id="running">
    <sce:on-sample link="scout_link" event="scout.tick"/>
    <transition event="scout.tick" target="running"/>
  </state>"##
                .to_string(),
        };
        let xml = on_sample_test_doc(&inner);
        SCXMLParser::new()
            .parse_string(&xml, "callback_test")
            .expect("parse + structural validation")
    }

    #[test]
    fn callback_attr_absent_round_trips_as_none() {
        // Absence of `callback=` is a backwards-compat
        // shape with the link/event-only `<sce:on-sample link/event>`
        // — the AST field carries `None` and downstream codegen
        // synthesizes a default dispatch shim.
        let model = parse_running_with_callback(None);
        let state = &model.states["running"];
        assert_eq!(state.on_sample_blocks.len(), 1);
        assert!(state.on_sample_blocks[0].callback.is_none());
    }

    #[test]
    fn callback_attr_present_round_trips_to_ast_field() {
        // Well-formed `rust:crate::module::fn`
        // path lands on the AST field verbatim and clears the
        // structural validator.
        let model = parse_running_with_callback(Some("rust:my_app::on_scout_sample"));
        let state = &model.states["running"];
        assert_eq!(
            state.on_sample_blocks[0].callback.as_deref(),
            Some("rust:my_app::on_scout_sample"),
        );
    }

    #[test]
    fn callback_unknown_language_prefix_rejects() {
        // Today only `rust:` is accepted. `cpp:` raises
        // `pool/sample-callback-signature-non-borrow` with the
        // UnknownLanguagePrefix arm.
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <sce:on-sample link="scout_link" event="scout.tick" callback="cpp:my_app::on_scout"/>
    <transition event="scout.tick" target="running"/>
  </state>"##,
        );
        let err = SCXMLParser::new()
            .parse_string(&xml, "callback_test")
            .expect_err("non-rust prefix must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("PoolSampleCallbackSignatureNonBorrow"),
            "expected PoolSampleCallbackSignatureNonBorrow, got: {err_str}",
        );
        assert!(
            err_str.contains("UnknownLanguagePrefix") && err_str.contains("\"cpp\""),
            "diagnostic should carry the unknown-prefix reason: {err_str}",
        );
    }

    #[test]
    fn callback_missing_colon_rejects_as_unknown_prefix() {
        // No `:` separator at all — the parser surfaces this through
        // the same UnknownLanguagePrefix arm with an empty `prefix`
        // field. Authors typically arrive here by writing the path
        // without the language prefix, which today is required.
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <sce:on-sample link="scout_link" event="scout.tick" callback="my_app::on_scout"/>
    <transition event="scout.tick" target="running"/>
  </state>"##,
        );
        let err = SCXMLParser::new()
            .parse_string(&xml, "callback_test")
            .expect_err("missing language prefix must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("UnknownLanguagePrefix"),
            "expected UnknownLanguagePrefix arm: {err_str}",
        );
    }

    #[test]
    fn callback_leading_double_colon_rejects_as_malformed_path() {
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <sce:on-sample link="scout_link" event="scout.tick" callback="rust:::on_scout"/>
    <transition event="scout.tick" target="running"/>
  </state>"##,
        );
        let err = SCXMLParser::new()
            .parse_string(&xml, "callback_test")
            .expect_err("leading `::` must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("MalformedPath"),
            "expected MalformedPath arm: {err_str}",
        );
    }

    #[test]
    fn callback_invalid_segment_rejects_as_malformed_segment() {
        // Segment with shell metacharacter — caught by the
        // `is_rust_path_segment` ASCII identifier subset.
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <sce:on-sample link="scout_link" event="scout.tick" callback="rust:my_app::on-scout"/>
    <transition event="scout.tick" target="running"/>
  </state>"##,
        );
        let err = SCXMLParser::new()
            .parse_string(&xml, "callback_test")
            .expect_err("non-identifier segment must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("MalformedSegment"),
            "expected MalformedSegment arm: {err_str}",
        );
        assert!(
            err_str.contains("on-scout"),
            "diagnostic should name the offending segment: {err_str}",
        );
    }

    #[test]
    fn callback_empty_value_rejects_as_empty_path() {
        let xml = on_sample_test_doc(
            r##"  <state id="running">
    <sce:on-sample link="scout_link" event="scout.tick" callback=""/>
    <transition event="scout.tick" target="running"/>
  </state>"##,
        );
        let err = SCXMLParser::new()
            .parse_string(&xml, "callback_test")
            .expect_err("empty callback must be rejected");
        let err_str = format!("{:?}", err);
        assert!(
            err_str.contains("EmptyPath"),
            "expected EmptyPath arm: {err_str}",
        );
    }

    #[test]
    fn callback_path_keyword_segments_accepted() {
        // `crate::`, `self::`, `super::` are valid Rust path keywords
        // — the validator must accept them as legal
        // segment shapes (not rejected as non-identifiers).
        for callback in &[
            "rust:crate::on_scout",
            "rust:self::callbacks::on_scout",
            "rust:super::on_scout",
        ] {
            let xml = on_sample_test_doc(&format!(
                r##"  <state id="running">
    <sce:on-sample link="scout_link" event="scout.tick" callback="{callback}"/>
    <transition event="scout.tick" target="running"/>
  </state>"##
            ));
            SCXMLParser::new()
                .parse_string(&xml, "callback_test")
                .unwrap_or_else(|e| {
                    panic!("path keyword `{callback}` should parse cleanly; got: {e:?}")
                });
        }
    }

    // ── `sce:req` requirement-annotation attribute ──────

    #[test]
    fn sce_req_collected_on_state_transition_and_invoke() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                              xmlns:sce="http://sce.dev/ext"
                              version="1.0" initial="armed" datamodel="null">
            <state id="armed" sce:req="REQ_AB_12345 REQ_CD_67890">
                <transition event="go" target="firing" sce:req="REQ_AB_12346"/>
                <invoke type="scxml" src="child.scxml" sce:req="REQ_AB_12347"/>
            </state>
            <state id="firing"/>
        </scxml>"#;
        let model = SCXMLParser::new()
            .parse_string(scxml, "sce_req_basic")
            .expect("parse");
        let armed = &model.states["armed"];
        let req_strings: Vec<&str> = armed.req.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(req_strings, vec!["REQ_AB_12345", "REQ_CD_67890"]);
        let transition = &armed.transitions[0];
        let trans_req: Vec<&str> = transition.req.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(trans_req, vec!["REQ_AB_12346"]);
        let invoke = &armed.invokes[0];
        let base = match invoke {
            crate::model::Invoke::Scxml(info) => &info.common.base,
            _ => panic!("expected Scxml invoke variant"),
        };
        let invoke_req: Vec<&str> = base.req.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(invoke_req, vec!["REQ_AB_12347"]);
    }

    #[test]
    fn sce_req_on_onentry_inherits_to_block_actions() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                              xmlns:sce="http://sce.dev/ext"
                              version="1.0" initial="armed" datamodel="null">
            <state id="armed">
                <onentry sce:req="REQ_AB_12350">
                    <raise event="ev1"/>
                    <raise event="ev2"/>
                </onentry>
            </state>
        </scxml>"#;
        let model = SCXMLParser::new()
            .parse_string(scxml, "sce_req_inherit")
            .expect("parse");
        let armed = &model.states["armed"];
        let block = &armed.on_entry_blocks[0];
        assert_eq!(block.len(), 2);
        for action in block {
            let action_req: Vec<&str> = action.req.iter().map(|r| r.0.as_str()).collect();
            assert_eq!(action_req, vec!["REQ_AB_12350"]);
        }
    }

    #[test]
    fn sce_req_on_action_overrides_inherits_union() {
        // Block-level req inherits onto every action; inner req
        // appears first, then any non-overlapping inherited token.
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                              xmlns:sce="http://sce.dev/ext"
                              version="1.0" initial="armed" datamodel="null">
            <state id="armed">
                <onentry sce:req="BLOCK_REQ">
                    <raise event="ev1" sce:req="INNER_REQ"/>
                </onentry>
            </state>
        </scxml>"#;
        let model = SCXMLParser::new()
            .parse_string(scxml, "sce_req_union")
            .expect("parse");
        let action = &model.states["armed"].on_entry_blocks[0][0];
        let action_req: Vec<&str> = action.req.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(action_req, vec!["INNER_REQ", "BLOCK_REQ"]);
    }

    #[test]
    fn sce_req_duplicate_token_rejected() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                              xmlns:sce="http://sce.dev/ext"
                              version="1.0" initial="armed" datamodel="null">
            <state id="armed" sce:req="REQ_001 REQ_001"/>
        </scxml>"#;
        let err = SCXMLParser::new()
            .parse_string(scxml, "sce_req_dup")
            .expect_err("duplicate sce:req should reject");
        let rendered = format!("{err:?}");
        assert!(
            rendered.contains("DuplicateRequirementId"),
            "expected ValidationError::DuplicateRequirementId in: {rendered}"
        );
        assert!(
            rendered.contains("REQ_001"),
            "expected duplicate id 'REQ_001' in: {rendered}"
        );
    }

    #[test]
    fn sce_req_absent_attribute_leaves_vec_empty() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                              version="1.0" initial="armed" datamodel="null">
            <state id="armed">
                <transition event="go" target="armed"/>
                <onentry><raise event="ev"/></onentry>
            </state>
        </scxml>"#;
        let model = SCXMLParser::new()
            .parse_string(scxml, "sce_req_absent")
            .expect("parse");
        let armed = &model.states["armed"];
        assert!(armed.req.is_empty());
        assert!(armed.transitions[0].req.is_empty());
        assert!(armed.on_entry_blocks[0][0].req.is_empty());
    }

    // ── Target sets are kept as written ─────────────────────────────────
    //
    // The Appendix D entry procedures read a document's target sets — the
    // initial transitions and every transition's `target` — and three passes
    // rewrite the single-string fields next to them: `resolve_deep_initial`
    // and `apply_parallel_initial_overrides` rewrite `initial`, and
    // `resolve_history_targets` replaces a history id by its default. A
    // rewrite reaching a set would change what is entered.

    const TARGET_SETS: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a1 b2" datamodel="null">
  <parallel id="p">
    <state id="ra" initial="a0">
      <state id="a0"/>
      <state id="a1"/>
    </state>
    <state id="rb">
      <initial><transition target="hb"/></initial>
      <history id="hb" type="deep"><transition target="b1"/></history>
      <state id="b1"/>
      <state id="b2">
        <transition event="back" target="hb"/>
      </state>
    </state>
  </parallel>
</scxml>"#;

    #[test]
    fn a_multi_target_initial_is_kept_whole_and_does_not_leak_into_its_ancestors() {
        let model = SCXMLParser::new()
            .parse_string(TARGET_SETS, "target_sets")
            .expect("parse");
        assert_eq!(model.initial_targets, ["a1", "b2"]);
        // `apply_parallel_initial_overrides` points `ra`'s `initial` at `a1`
        // for the document's own initial entry; the state's initial
        // transition is still the one it wrote.
        assert_eq!(model.states["ra"].initial_targets, ["a0"]);
        assert!(
            model.states["p"].initial_targets.is_empty(),
            "a <parallel> has no initial transition"
        );
        assert!(
            model.states["a0"].initial_targets.is_empty(),
            "an atomic state has none"
        );
    }

    #[test]
    fn a_history_token_stays_a_history_in_every_target_set() {
        let model = SCXMLParser::new()
            .parse_string(TARGET_SETS, "target_sets")
            .expect("parse");
        assert_eq!(model.states["rb"].initial_targets, ["hb"]);
        let back = &model.states["b2"].transitions[0];
        assert_eq!(back.targets, ["hb"]);
        // The single-string field is the rewritten one.
        assert_eq!(back.history_target.as_deref(), Some("hb"));
        assert_eq!(model.history_states["hb"].default_targets, ["b1"]);
    }

    #[test]
    fn a_compound_state_without_an_initial_takes_its_first_child_in_document_order() {
        // A `<final>` written first is the first child, although `<state>`
        // children are parsed before `<final>` ones.
        let model = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null">
  <state id="c">
    <final id="cz"/>
    <state id="ca"/>
  </state>
</scxml>"#,
                "first_child",
            )
            .expect("parse");
        assert_eq!(model.initial_targets, ["c"]);
        assert_eq!(model.states["c"].initial_targets, ["cz"]);
        assert_eq!(model.states["c"].children, ["cz", "ca"]);
    }

    /// A `<parallel>`'s regions are its children in DOCUMENT order, which is
    /// the order they are entered in. The ids here sort the other way round,
    /// and a nested `<parallel>` sits between two `<state>` regions.
    #[test]
    fn parallel_regions_are_listed_in_document_order_not_id_order() {
        let model = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null">
  <parallel id="p">
    <state id="zr"><state id="z1"/></state>
    <parallel id="np">
      <state id="n2"/>
      <state id="n1"/>
    </parallel>
    <state id="ar"><state id="a1"/></state>
  </parallel>
</scxml>"#,
                "region_order",
            )
            .expect("parse");
        assert_eq!(model.states["p"].children, ["zr", "np", "ar"]);
        assert_eq!(model.parallel_regions["p"], ["zr", "np", "ar"]);
        assert_eq!(model.parallel_regions["np"], ["n2", "n1"]);
        assert!(model.states["z1"].children.is_empty());
    }

    /// `sce:transition-function` has one value, and its absence is the other
    /// answer: `emit` declares the function, nothing declares none, and any
    /// other spelling is refused with the attribute's name rather than read
    /// as a way of saying no.
    #[test]
    fn a_transition_function_is_declared_by_emit_alone() {
        use crate::forge::diagnostic::ToDiagnostics;
        let document = |root: &str| {
            format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="null"{root}>
  <state id="a"><transition event="go" target="b"/></state>
  <final id="b"/>
</scxml>"#
            )
        };
        let parse = |root: &str| SCXMLParser::new().parse_string(&document(root), "tf_declared");

        let declared = parse(r#" sce:transition-function="emit""#).expect("emit is the value");
        assert!(declared.transition_function_declared);
        let undeclared = parse("").expect("absence is the other answer");
        assert!(!undeclared.transition_function_declared);

        for refused in ["yes", "", "Emit"] {
            let err = parse(&format!(r#" sce:transition-function="{refused}""#))
                .expect_err("only emit declares the function");
            let records = err.error.to_diagnostics();
            assert_eq!(
                records[0].code.as_str(),
                "validation/attribute-rule-violated",
                "{refused:?}"
            );
            assert!(
                records[0].message.contains("sce:transition-function"),
                "the refusal names the attribute: {}",
                records[0].message
            );
        }
    }

    /// A written target that names a session by its id may name
    /// the parent and may miss, as the same value computed does (docs/adr/0214,
    /// the amendment of 2026-12-09): the document may address its parent and
    /// declares error.communication. The bare `#_scxml_` names the sender alone.
    /// Red if a written location or `#_scxml_<id>` leaves either out.
    #[test]
    fn a_written_session_target_may_name_the_parent_and_may_miss() {
        let document = |target: &str| {
            format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s"><state id="s"><onentry><send event="e" target="{target}"/></onentry></state></scxml>"#
            )
        };
        for target in ["#_scxml_other", "sce://scxml/other", "sce://scxml/"] {
            let model = SCXMLParser::new()
                .parse_string(&document(target), "test")
                .unwrap();
            assert!(model.may_address_parent, "{target}");
            assert!(model.events.contains("error.communication"), "{target}");
        }
        let model = SCXMLParser::new()
            .parse_string(&document("#_scxml_"), "test")
            .unwrap();
        assert!(!model.may_address_parent);
        assert!(!model.events.contains("error.communication"));
    }
}
