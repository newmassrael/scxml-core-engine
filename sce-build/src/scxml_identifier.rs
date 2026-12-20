// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! §scxml-3.3.1 — the grammar W3C gives an identifier-bearing attribute,
//! checked on the attribute itself.
//!
//! # What was wrong
//!
//! W3C types a state's `id` as an XML Schema `ID` (§3.3.1, §3.4.1, §3.7.1 —
//! *"A valid id as defined in [XML Schema]"*) and an event name as
//! dot-separated tokens (§3.12.1). SCE enforced neither.
//! `schemas/sce-forge.xsd` is `xs:any processContents="lax"` for W3C
//! structural elements, so the schema calls every spelling valid, and no
//! parse-time check stood in for it. Measured 2026-09-13, a document with
//! `<state id="s0*/X">` generated without a diagnostic and the id became a
//! code identifier — `…_STATE_S0*/X` in C, `S0*/X = 1` in Python — so the
//! emitted source did not compile. The author learned this from a C compiler
//! pointing at generated code they had never seen.
//!
//! # Why a document sweep rather than a check at each read
//!
//! `parser.rs` reads these attributes at roughly twenty sites, and a guard
//! per site is a guard the twenty-first forgets. The check is one pass over
//! the parsed tree instead, driven by [`IDENTIFIER_ATTRIBUTES`]: it is
//! exhaustive over the DOCUMENT rather than over the parser's call graph, so
//! an attribute a future parser reads somewhere new is already covered, and
//! extending it to a new attribute is a row rather than a call.
//!
//! It runs at parse — `parser::SCXMLParser::parse_impl`, immediately after
//! `reject_unexpanded_directives` — and not in a later analysis pass, for
//! two reasons. The tree is still in hand, so a rejection can name the
//! attribute's own line and column; and every later stage is downstream of
//! the model, where the offending text has already become a field.
//!
//! ⚠ Position matters for a second reason: the sweep must see the document
//! AFTER `<xi:include>` and `<sce:use>` expansion. Four values in
//! `tests/w3c_template_parity/fixtures/` are pre-expansion placeholders —
//! `s_{$id}`, `tick_{$n}` — and are the only values in this tree that any of
//! these grammars refuses. They are placeholders precisely because expansion
//! replaces them, so running after it is what makes them legal.
//!
//! # The grammars, and where they part company
//!
//! Two, not one, because W3C gives two.
//!
//! * [`Grammar::Id`] and [`Grammar::IdRefs`] — an XML Name, which
//!   [`is_ncname`] spells: a token starts with a letter or `_`, continues
//!   with alphanumerics, `_` or `-`, and `.` separates tokens.
//! * [`Grammar::EventDescriptors`] and [`Grammar::EventName`] — §3.12.1's
//!   token grammar, owned by [`crate::event_descriptor`] because that module
//!   is already the one definition of what a descriptor means.
//!
//! The two differ at the first character: an XML Name may not begin with a
//! digit and an event token may. That is not a tidy-up, it is what the two
//! specifications say, and both halves were measured rather than recalled:
//! reading §3.12.1's "alphanumeric" literally rejects W3C's own conformance
//! documents 364 and 576 (`In-s11p112`), and reading it as an XML Name
//! rejects §3.12.1's own calculator example (`<transition event="DIGIT.0">`).
//!
//! # What SCE narrows, stated rather than hidden
//!
//! Both grammars here are ASCII, and the event grammar refuses `:`. W3C is
//! wider on both counts — an XML Name admits most of Unicode's letters, and
//! §3.12.1 shows `<transition event="ccxml:connection.alerting"/>` under the
//! words *"This markup is legal"*.
//!
//! SCE is narrower because these values do not stay in the document: an id
//! becomes a code identifier in C, C++, Kotlin, Rust, Go and Python, and an
//! event name becomes one too. A value this sweep admits is one all six can
//! carry. A value it refuses is refused at the author's own line rather than
//! by a compiler reading generated source.
//!
//! Measured 2026-09-14 over the 735 SCXML documents this repository COMMITS
//! — the tracked-file enumeration `scxml_documents` performs in
//! `tests/an_identifier_is_checked_against_the_grammar_w3c_gives_it.rs`,
//! which is the file that spells the command — across
//! every row of [`IDENTIFIER_ATTRIBUTES`]: the narrowing costs nothing here —
//! zero documents use a Unicode or `:`-bearing identifier — but it is a
//! boundary SCE draws and not one W3C drew, which is why it is written down
//! here and registered in `docs/SCE_ACCEPTED_SUBSET.md` §1 rather than left
//! for a rejected author to discover.
//!
//! ⚠ The enumeration is named because the number alone rotted once. This
//! paragraph read "794 documents" until 2026-09-14, a count taken by walking
//! the filesystem past a hand-written skip list — which counted generated
//! build output as source, and which the corpus test dropped for exactly that
//! reason. A bare total invites the reader to re-take it with whatever walk
//! comes to hand, and the two walks do not agree — a `find` over this tree
//! answers a different number on every machine, because it counts whatever
//! the last build wrote.
//!
//! ⚠ The enumeration is NAMED here and spelled only in that test. A library
//! source that spells a tree-wide read signature in its code must hold it
//! inside a function, so that a test calling into it inherits the input set
//! by that function's name:
//! `workflow_trigger_coverage::every_tree_wide_read_in_a_linked_library_sits_inside_a_named_function`.
//! Until 2026-12-03 that gate read raw text, and writing the command back
//! into this paragraph reddened it (measured 2026-09-14, by doing it); it now
//! reads code, so a comment no longer trips it.
//!
//! # A third grammar: the names the generated code spells
//!
//! W3C's table covers W3C's elements. An `sce:` element names things too —
//! a codec field, an import alias, an enum variant, an algorithm variable —
//! and those names reach generated source verbatim, in all six languages,
//! and are read by name in forge expressions, whose lexer is ASCII. So is a
//! forge document's `<data id>` ([`Dialect`] says why a statechart's is
//! not). They are held to [`Grammar::CodeIdentifier`] — no `-`, no `.`,
//! since both are operators in every target — and a reference through a
//! record to [`Grammar::CodePath`], listed in [`SCE_IDENTIFIER_ATTRIBUTES`].
//!
//! ⚠ The forge pipeline ran no sweep at all until 2026-09-22, measured
//! twice: a transform whose `<data id>` was two Hangul letters passed the
//! parse and was refused by the expression lexer with no line, and one
//! whose `<data id>` was `raw-value` passed `check` in all six languages
//! and generated C++ that does not compile. Both parsers now run the same
//! sweep, each under its own [`Dialect`], and the refusal is
//! `validation/malformed-code-identifier` on the attribute's own line —
//! the ASCII boundary W3C's table already draws, drawn for the names SCE
//! owns.
//!
//! One step further, for the same reason: a code identifier of the right
//! shape can still be a word one target language reserves — `override` in
//! Rust, `pass` in Python, `auto` in C++ — and then that backend cannot
//! declare it. Such a name is refused for every backend at once
//! (`validation/reserved-code-identifier`, naming the language and the
//! spelling), from the one keyword list `crate::reader_names::reserved_in`
//! keeps. Refusing rather than escaping, because the forge generator spells
//! these names at many sites per kind, and an escape applied at some of them
//! is a mismatch at the rest. A statechart's `<data id>` is W3C's name, not
//! SCE's, and is escaped where it becomes a reader instead.
//!
//! ⚠ "Reserved" is asked of the name AS EACH BACKEND SPELLS IT, which
//! [`spellings_of`] records per attribute: a const is `UPPER_SNAKE`
//! everywhere, a variant is `Pascal` in Rust and C++, a codec field is
//! `Pascal` in Go and `camelCase` in Kotlin. The first version folded every
//! name to snake_case and refused a const `DEFAULT` as C++'s `default` —
//! measured by CI, 2026-09-26.
//!
//! # A fourth grammar: a variable of a static statechart
//!
//! A statechart under `datamodel="sce-static"` declares its variables by
//! `<data id>`, and a variable's id is the code identifier with one narrowing
//! more, [`Grammar::VariableIdentifier`]: it does not begin with `_`. SCXML
//! keeps every name of that shape for the system variables of a session
//! (`_event`, `_sessionid`, `_name`, `_ioprocessors`, `_x`) and says that a
//! `<data>` declares none. A static document's expressions read `_event`
//! and `_x` by those names on every backend, and the script engine the
//! Interpreter runs the document on binds them, and what it keeps beside
//! them, in the scope the variables are held in (docs/adr/0213, D11). So the
//! narrowing is the document language's, asked where the document is read
//! and answered alike for every backend. What a `<foreach>` of such a
//! document binds is held to it too (`forge::static_datamodel`).

use crate::forge::error::{ForgeError, Located, ValidationError};

/// The grammar one attribute is held to — W3C's, or SCE's for a name the
/// generated code spells verbatim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grammar {
    /// An XML Schema `ID`: exactly one XML Name, declaring it.
    Id,
    /// An XML Schema `IDREFS`: whitespace-separated XML Names, referencing.
    IdRefs,
    /// §3.12.1 event descriptors, whitespace-separated. Wildcards legal.
    EventDescriptors,
    /// §3.12.1 event name — one event, so no wildcard spelling is legal.
    EventName,
    /// A name the generated code spells as it is written — a forge field,
    /// an import alias, a codec member: [`is_code_identifier`].
    CodeIdentifier,
    /// A reference to such a name through the records that hold it —
    /// `header.S`, `telemetry.reset`: code identifiers joined by `.`.
    CodePath,
    /// A place a statechart's statement writes through a map
    /// (docs/adr/0108, D12 rule 1): a code identifier followed by `.field`
    /// steps, each a code identifier, and `[key]` steps, each an expression
    /// the statement's judge reads as one: `slots[k]`, `rows[peer].tags`.
    /// Only the names are this grammar's; a key is held to the expression
    /// grammar where the statement is judged.
    CodePlace,
    /// The id of a variable of a statechart under `datamodel="sce-static"`:
    /// a code identifier that does not begin with `_`, the names SCXML keeps
    /// for the system variables of a session ([`is_variable_identifier`]).
    VariableIdentifier,
}

/// Which pipeline reads the document, and so which grammar its `<data id>`
/// is held to.
///
/// The two share every row but that one. A statechart's `<data id>` names
/// a data-model location, and W3C types it `xs:ID`. A forge document's
/// names a value its own expressions read by that name and its generated
/// code declares under it, so it is a [`Grammar::CodeIdentifier`]: an XML
/// Name admits `raw-value`, and measured 2026-09-22 a transform declaring
/// it passed `check` in all six languages and generated the C++ parameter
/// `int32_t raw - value`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Statechart,
    Forge,
}

impl Dialect {
    /// The dialect of the document `root` is the root element of: a forge
    /// document names its kind on the root, a statechart names none or
    /// names `statechart`.
    pub fn of(root: &roxmltree::Node) -> Self {
        match root.attribute((crate::forge::model::SCE_NAMESPACE, "kind")) {
            Some(kind) if kind != "statechart" => Dialect::Forge,
            _ => Dialect::Statechart,
        }
    }
}

/// Every identifier-bearing attribute of W3C SCXML, with the grammar its
/// clause gives it.
///
/// The table is what makes this rule extensible: a new attribute is a row.
///
/// ⚠ It is deliberately not "every attribute that looks like a name".
/// `<param name>` and `<scxml name>` are `NMTOKEN`, a different XML Schema
/// type with a different grammar — a leading digit is legal in an NMTOKEN —
/// and `<invoke idlocation>` names a data-model location rather than an id.
/// Putting any of the three here under [`Grammar::Id`] would refuse
/// documents W3C accepts, so the table's membership rule is the W3C
/// TYPE of the attribute, not the spelling of its name.
pub const IDENTIFIER_ATTRIBUTES: &[(&str, &str, Grammar)] = &[
    // ── Declarations: W3C types each of these `ID`. ──────────────
    ("state", "id", Grammar::Id),    // §3.3.1
    ("parallel", "id", Grammar::Id), // §3.4.1
    ("final", "id", Grammar::Id),    // §3.7.1
    ("history", "id", Grammar::Id),  // §3.10.1
    ("data", "id", Grammar::Id),     // §5.2.1
    ("invoke", "id", Grammar::Id),   // §6.4.1
    ("send", "id", Grammar::Id),     // §6.2.1
    // ── References: `IDREFS`, so a list. ─────────────────────────
    ("transition", "target", Grammar::IdRefs), // §3.13
    ("scxml", "initial", Grammar::IdRefs),     // §3.2.1
    ("state", "initial", Grammar::IdRefs),     // §3.3.1
    // ⚠ No `("parallel", "initial", …)` row. §3.4.1 gives `<parallel>` one
    // attribute, `id`, and a row for an attribute W3C does not define is a
    // row no document can reach — dead weight that reads as coverage.
    // ── Event names and descriptors, §3.12.1. ────────────────────
    ("transition", "event", Grammar::EventDescriptors), // §3.13
    ("raise", "event", Grammar::EventName),             // §4.5
    ("send", "event", Grammar::EventName),              // §6.2.1
];

/// Every `sce:` element attribute whose value is a name the generated code
/// spells, with the grammar it is held to — in a statechart's `sce:`
/// elements and a forge document's alike.
///
/// ⚠ The membership rule is what the VALUE becomes, as it is for W3C's
/// table: a name this document declares, or refers to, that reaches
/// generated source as an identifier. A name of ANOTHER document — a
/// pool's, a framer's, a machine's `ref` — is that document's name, whose
/// grammar is the document's, and is not here. Neither is a key or a value
/// (`<sce:entry key>`), which the code holds as data.
///
/// Measured 2026-09-22 over every tracked `.scxml` document: each row's
/// values already satisfy its grammar, including the four dotted
/// references (`header.S`, `telemetry.reset`) that are why the reference
/// rows are paths.
pub const SCE_IDENTIFIER_ATTRIBUTES: &[(&str, &str, Grammar)] = &[
    // ── Declarations: the name the generated code declares. ──────
    ("import", "as", Grammar::CodeIdentifier),
    ("context", "id", Grammar::CodeIdentifier),
    ("field", "id", Grammar::CodeIdentifier),
    ("peek-byte", "id", Grammar::CodeIdentifier),
    ("flags", "id", Grammar::CodeIdentifier),
    ("flag", "name", Grammar::CodeIdentifier),
    ("flag-input", "name", Grammar::CodeIdentifier),
    ("repeat", "id", Grammar::CodeIdentifier),
    ("tlv-chain", "id", Grammar::CodeIdentifier),
    ("embed", "id", Grammar::CodeIdentifier),
    ("variant", "name", Grammar::CodeIdentifier),
    ("cycle", "id", Grammar::CodeIdentifier),
    ("var", "name", Grammar::CodeIdentifier),
    ("const", "name", Grammar::CodeIdentifier),
    ("fold", "as", Grammar::CodeIdentifier),
    ("helper", "name", Grammar::CodeIdentifier),
    ("extern", "name", Grammar::CodeIdentifier),
    // A host action. In a statechart that imports a seam an action names an
    // operation through the import, a path (`grammar_of`).
    ("action", "name", Grammar::CodeIdentifier),
    ("arg", "name", Grammar::CodeIdentifier),
    // An algorithm's parameter: a name in the same function as its variables,
    // spelled by the same rule, and held to the same grammar and reserved words.
    ("param", "name", Grammar::CodeIdentifier),
    // What an algorithm's loop binds: the item, and over a map the key, are
    // locals of the same function, declared and read by the rule its variables
    // are (`forge_local_id`), so held to the same grammar and reserved words
    // where the document is read, and not by each backend where it generates
    // (docs/adr/0213, step 5d). Measured 2026-12-09 over every tracked file:
    // 249 such attributes and 81 names, each a code identifier, and none a word
    // a language of the rule reserves outside a test that writes one to be
    // refused.
    ("foreach", "item", Grammar::CodeIdentifier),
    ("foreach", "key", Grammar::CodeIdentifier),
    // ── References to one name of this document or its imports. ──
    ("flag-bind", "input", Grammar::CodeIdentifier),
    ("entry-flag-bind", "input", Grammar::CodeIdentifier),
    ("decoded", "field", Grammar::CodeIdentifier),
    ("cycle", "of", Grammar::CodeIdentifier),
    ("step", "name", Grammar::CodeIdentifier),
    // ── References through a record: dotted paths. ────────────────
    ("flag-bind", "source", Grammar::CodePath),
    ("assign", "target", Grammar::CodePath),
    ("append", "target", Grammar::CodePath),
    ("call", "target", Grammar::CodePath),
    // `<sce:lift>` (docs/adr/0087, section 2.1) names only what is declared
    // elsewhere, so a path's rule holds each, with no keyword refused here: the
    // text it reads (a variable, a field of a record variable or of the payload,
    // `_event.data.text`), the alias of the schema or of the text codec
    // (docs/adr/0163, D12), and the two variables it writes, each one segment.
    ("lift", "text", Grammar::CodePath),
    ("lift", "schema", Grammar::CodePath),
    ("lift", "codec", Grammar::CodePath),
    ("lift", "location", Grammar::CodePath),
    ("lift", "refusal", Grammar::CodePath),
    // `<sce:print>` (docs/adr/0185, D1) names only what is declared elsewhere
    // too: the place it prints (a variable, a field of one, a loop's item,
    // `_event.data`), the alias of the schema, and the place and the variable
    // it writes.
    ("print", "expr", Grammar::CodePath),
    ("print", "schema", Grammar::CodePath),
    ("print", "location", Grammar::CodePath),
    ("print", "refusal", Grammar::CodePath),
    // `<sce:render>` (docs/adr/0087, section 3.1, item 6) names the alias of
    // the template it renders and the variable it writes, each declared
    // elsewhere, so a path's rule holds each, with no keyword refused here.
    ("render", "template", Grammar::CodePath),
    ("render", "location", Grammar::CodePath),
];

/// Whether `name` is an XML Name in the ASCII form SCE accepts — the
/// grammar W3C's `ID` and `IDREF` defer to XML Schema for.
///
/// A token starts with a letter or `_`, continues with alphanumerics, `_` or
/// `-`, and `.` separates tokens.
///
/// ⚠ `.` is written as a SEPARATOR, and that is a third narrowing beside the
/// two the module header states. XML makes `.` an ordinary Name character, so
/// a true NCName admits `a.2b` — first character a letter, everything after
/// it a NameChar — and this refuses it, because the token after the dot
/// begins with a digit. The shape is deliberate: it is how §3.12.1 segments
/// an event name, and one shape for both is what lets the two grammars be
/// compared at the only place they differ. Measured 2026-09-14, no document
/// in this tree writes a dotted identifier whose later token starts with a
/// digit, so the narrowing costs nothing here — but it is a narrowing, and a
/// reader who finds `a.2b` refused should find the reason here rather than
/// conclude the check is broken.
pub fn is_ncname(name: &str) -> bool {
    !name.is_empty() && name.split('.').all(is_ncname_token)
}

/// One token of an XML Name: the unit `.` separates.
fn is_ncname_token(token: &str) -> bool {
    let mut chars = token.chars();
    match chars.next() {
        None => false,
        Some(first) if !(first.is_ascii_alphabetic() || first == '_') => false,
        Some(_) => chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'),
    }
}

/// Whether `name` is a code identifier: an ASCII letter or `_`, then ASCII
/// letters, digits or `_` — the spelling C, C++, Kotlin, Rust, Go and
/// Python all accept as an unquoted identifier, and the one the forge
/// expression language lexes.
///
/// Deliberately narrower than any one of those languages, which admit `$`
/// or Unicode letters in some form: the value is emitted verbatim into all
/// six, so the grammar is their intersection, not what one compiler takes.
/// The narrowing is registered in `docs/SCE_ACCEPTED_SUBSET.md` §2.14.
pub fn is_code_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {
            chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        _ => false,
    }
}

/// Whether `name` is the id a variable of a `datamodel="sce-static"`
/// statechart may take: a code identifier that does not begin with `_`.
///
/// SCXML keeps a name that begins with `_` for the system variables of a
/// session, and a `<data>` declares none of them. The narrowing is asked of
/// the document, whichever backend is generated: an expression of the same
/// document reads `_event` and `_x` by those names on every one, and the
/// Interpreter's script engine holds a variable beside them, under its id.
pub fn is_variable_identifier(name: &str) -> bool {
    is_code_identifier(name) && !name.starts_with('_')
}

/// What a refusal under [`Grammar::VariableIdentifier`] reports in
/// `expected`, and what the message of
/// `validation/malformed-code-identifier` reads to say the rule it broke.
pub const VARIABLE_IDENTIFIER: &str = "variable identifier";

/// The production name a rejection reports in `expected`.
///
/// A grammar production, not a repair candidate: `SCE_ERROR_CONTRACT.md` §3.2
/// keeps the two fields disjoint, and there is no closed set of legal
/// replacements for a name, so these records carry `expected` and no `fix` —
/// the shape `expression/parse-mismatch` already uses.
/// Named for the TOKEN rather than the whole attribute: `target="a b*c"`
/// fails on one of its two names, and telling the author their attribute is
/// not an `xs:IDREFS` when one word in it is the problem is the less useful
/// half of what the parser knows.
fn production(grammar: Grammar) -> &'static str {
    match grammar {
        Grammar::Id => "xs:ID",
        Grammar::IdRefs => "xs:IDREF",
        Grammar::EventDescriptors => "event descriptor",
        Grammar::EventName => "event name",
        Grammar::CodeIdentifier => "code identifier",
        Grammar::CodePath => "code identifier path",
        Grammar::CodePlace => "code identifier place",
        Grammar::VariableIdentifier => VARIABLE_IDENTIFIER,
    }
}

/// The first token of `value` that `grammar` refuses, or `None`.
///
/// Public so a caller holding a value without a document — a generator
/// synthesising an event name, say — can ask the same question the sweep
/// asks, rather than writing a second answer to it.
pub fn offending_token(grammar: Grammar, value: &str) -> Option<&str> {
    match grammar {
        // A single value. Present-and-empty is refused: `id=""` declares a
        // name that is not one, and no document in this tree writes it.
        Grammar::Id => (!is_ncname(value)).then_some(value),
        Grammar::EventName => (!crate::event_descriptor::is_event_name(value)).then_some(value),
        // A list. An attribute holding no tokens at all is a different rule
        // (`validation/empty-value`) and not this one's to raise, so an
        // empty list has nothing to refuse.
        Grammar::IdRefs => value.split_whitespace().find(|token| !is_ncname(token)),
        Grammar::EventDescriptors => value
            .split_whitespace()
            .find_map(crate::event_descriptor::malformed_token),
        Grammar::CodeIdentifier => (!is_code_identifier(value)).then_some(value),
        // The segment that offends, as a list reports its token: in
        // `header.S-1` it is `S-1`, and an empty segment (`a..b`) is
        // reported as the empty name it is.
        Grammar::CodePath => value
            .split('.')
            .find(|segment| !is_code_identifier(segment)),
        Grammar::CodePlace => offending_place_token(value),
        Grammar::VariableIdentifier => (!is_variable_identifier(value)).then_some(value),
    }
}

/// The first part of the place `value` ([`Grammar::CodePlace`]) that is not
/// one: a name, at the start or after a `.`, that is no code identifier (an
/// empty one among them), a `[` whose key is empty or whose `]` never comes,
/// or anything else where a step should begin. A key is read up to the `]`
/// that closes it, past the brackets it holds and past a `]` inside a quoted
/// text, and is left whole to the expression grammar.
fn offending_place_token(value: &str) -> Option<&str> {
    let name_end = |from: usize| {
        value[from..]
            .find(['.', '['])
            .map_or(value.len(), |at| from + at)
    };
    let end = name_end(0);
    if !is_code_identifier(&value[..end]) {
        return Some(&value[..end]);
    }
    let mut at = end;
    while at < value.len() {
        let rest = &value[at..];
        if let Some(after) = rest.strip_prefix('.') {
            let from = value.len() - after.len();
            let end = name_end(from);
            if !is_code_identifier(&value[from..end]) {
                return Some(&value[from..end]);
            }
            at = end;
        } else if rest.starts_with('[') {
            let Some(close) = closing_bracket(rest) else {
                return Some(rest);
            };
            if rest[1..close].trim().is_empty() {
                return Some(&rest[..=close]);
            }
            at += close + 1;
        } else {
            return Some(rest);
        }
    }
    None
}

/// The position in `text`, which begins with `[`, of the `]` that closes
/// it, counting the brackets nested inside and passing over a quoted text
/// (`'…'` or `"…"`, a backslash escaping the character after it); `None`
/// where none closes it.
fn closing_bracket(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, c) in text.char_indices() {
        if let Some(open) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == open {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// The grammar `dialect` holds `node`'s unqualified attribute `attr` to, or
/// `None` when that attribute carries no name.
///
/// A `<data id>` is a code identifier wherever it names a field of generated
/// code: in a forge document, and in a statechart whose data model is
/// `sce-static` (docs/SCE_ACCEPTED_SUBSET.md §2.15) — judged by the nearest
/// `<scxml>`, since an inline `<invoke>` document declares its own. There it
/// is a variable, and held to [`Grammar::VariableIdentifier`].
fn grammar_of(dialect: Dialect, node: &roxmltree::Node, attr: &str) -> Option<Grammar> {
    let element = node.tag_name().name();
    let table = match node.tag_name().namespace() {
        Some(crate::model::SCXML_NAMESPACE) => {
            if element == "data" && attr == "id" {
                if dialect == Dialect::Forge {
                    return Some(Grammar::CodeIdentifier);
                }
                if declares_static_datamodel(node) {
                    return Some(Grammar::VariableIdentifier);
                }
            }
            IDENTIFIER_ATTRIBUTES
        }
        Some(crate::forge::model::SCE_NAMESPACE) => {
            // A statechart's statement of a list, a map or a set writes a
            // place, which may be held at a key of a map (docs/adr/0108, D12
            // rule 1): its names are code identifiers and its keys are
            // expressions. An algorithm's statement names its own local.
            if dialect == Dialect::Statechart
                && attr == "target"
                && matches!(element, "append" | "put" | "remove" | "clear")
            {
                return Some(Grammar::CodePlace);
            }
            // A statechart that imports a seam calls every `<sce:action>`
            // through one, by `<alias>.<operation>` (docs/adr/0170, the
            // amendment of order step 6, item 8): a reference through the
            // import to an operation the seam declares, so each part is a code
            // identifier, and each is refused a reserved word where it is
            // declared, the alias by its import and the operation by its seam.
            // That the name is one alias and one operation of it is the judge
            // of seam calls' (`validation/seam-call`), which names what the
            // call cannot be.
            if dialect == Dialect::Statechart
                && element == "action"
                && attr == "name"
                && imports_a_seam(node)
            {
                return Some(Grammar::CodePath);
            }
            SCE_IDENTIFIER_ATTRIBUTES
        }
        _ => return None,
    };
    table
        .iter()
        .find(|(tag, name, _)| *tag == element && *name == attr)
        .map(|&(_, _, grammar)| grammar)
}

/// What the generated Python makes of the name `node`'s attribute `attr`
/// declares, when it is a name of the class or call the codec generates:
/// a field, flag, chain, repeat or embed is the dataclass attribute or its
/// accessor, and so is a positional codec's field written as a `<data>`
/// ([`positional_data_field`]) and an entry of a CBOR map or of a
/// content-line component (a `<data>` of its datamodel that is not the input
/// frame, a parameter of a line too), a flag-input is a parameter of `decode`
/// and `encode`; and a
/// procedure's input or helper is given a public setter `set_<name>`, which the
/// base class already has for the service handler. `None` for a name that is
/// only ever a local of a function body, which the generator keeps apart from
/// an author's names itself, and for one that is not declared in a codec or a
/// procedure.
fn python_declaration(
    node: &roxmltree::Node,
    attr: &str,
) -> Option<crate::reader_names::PythonDeclaration> {
    use crate::reader_names::PythonDeclaration::{CallParameter, ClassAttribute, ProcedureSetter};
    let root = node.document().root_element();
    let kind = root.attribute((crate::forge::model::SCE_NAMESPACE, "kind"));
    let in_a_procedure = kind == Some("procedure");
    if node.tag_name().namespace() == Some(crate::model::SCXML_NAMESPACE) {
        if node.tag_name().name() != "data" || attr != "id" {
            return None;
        }
        let an_input =
            node.attribute((crate::forge::model::SCE_NAMESPACE, "direction")) == Some("in");
        // A procedure's `<data>` is an input, and has a setter, when it
        // declares `sce:direction="in"`; an internal has none.
        if in_a_procedure {
            return an_input.then_some(ProcedureSetter);
        }
        // A CBOR map's or a content-line component's entries are `<data>`, and
        // each is an attribute of the value's dataclass and a member of the
        // `Protocol` its source satisfies, as a positional codec's field is;
        // the input frame names no field. A positional codec's `<data>` that
        // carries `sce:byte` is one of its fields, read as a `<sce:field>` is
        // and held under its id as one is (`version` in
        // `tests/forge/expected/codec_variant_session_open.py`).
        let map_or_line = kind == Some("codec")
            && matches!(
                root.attribute((crate::forge::model::SCE_NAMESPACE, "encoding")),
                Some("cbor" | "content-line")
            );
        return ((map_or_line && !an_input) || positional_data_field(node))
            .then_some(ClassAttribute);
    }
    if node.tag_name().namespace() != Some(crate::forge::model::SCE_NAMESPACE) {
        return None;
    }
    match (node.tag_name().name(), attr) {
        ("helper", "name") if in_a_procedure => Some(ProcedureSetter),
        ("field" | "flags" | "repeat" | "tlv-chain" | "embed", "id") => Some(ClassAttribute),
        // Inside `<sce:peek-byte>` a flag is only a mask lookup.
        ("flag", "name")
            if !node
                .parent_element()
                .is_some_and(|p| p.tag_name().name() == "peek-byte") =>
        {
            Some(ClassAttribute)
        }
        ("flag-input", "name") => Some(CallParameter),
        _ => None,
    }
}

/// Whether `node` is a field of a positional codec written as a `<data>`: one
/// that carries `sce:byte` and is not the input frame (`sce:direction="in"`),
/// which `parse_codec` reads into the codec's fields by the same
/// `parse_codec_field_from_node` a `<sce:field>` is read by, so every backend
/// declares it where it declares a `<sce:field>`. A `<data>` with neither is
/// read into nothing, and declares no member.
fn positional_data_field(node: &roxmltree::Node) -> bool {
    use crate::forge::model::SCE_NAMESPACE;
    let root = node.document().root_element();
    node.tag_name().namespace() == Some(crate::model::SCXML_NAMESPACE)
        && node.tag_name().name() == "data"
        && root.attribute((SCE_NAMESPACE, "kind")) == Some("codec")
        && matches!(
            root.attribute((SCE_NAMESPACE, "encoding")),
            None | Some("positional")
        )
        && node.attribute((SCE_NAMESPACE, "direction")) != Some("in")
        && node.attribute((SCE_NAMESPACE, "byte")).is_some()
}

/// Why a parameter [`line_record_member`] finds is refused, as the clause
/// `validation/reserved-code-identifier` gives after the name.
const LINE_RECORD_MEMBER: &str = "a member the record of one line of a repeated property \
                                  declares for the line's value, beside the line's parameters";

/// Why a parameter [`host_operation_parameter`] finds is refused, as the clause
/// `validation/reserved-code-identifier` gives after the name.
const HOST_OPERATION_PARAMETER: &str = "a name the generator gives, or a name of the runtime it \
                                        reads, beside the parameters of a host operation";

/// The first backend, in [`crate::generator::Language::ALL`] order, whose host
/// operation could not take the parameter an `<sce:arg name>` of a host's act
/// names, with the parameter's identifier there; `None` for any other
/// attribute, and for an argument of a call of a seam, every action of a
/// statechart that imports one ([`imports_a_seam`]), whose name is the
/// parameter its seam declares.
///
/// A parameter of a host operation shares its scope with names the generator
/// gives: the first parameter of a C11 act, which is handed the table's
/// `user_data` back, the locals of the host a traced machine calls in place of
/// its own, and the members a recorder writes. A parameter named as one of them
/// declared it twice, or hid it from the body that reads it: an act of C11 that
/// took a `user_data` was a prototype with two parameters of that name. The
/// generator holds its own names in a space of its own
/// ([`crate::forge::native_action::host_parameter_taken`]), so the parameter
/// is refused only when it is in that space too, or is a name of the runtime a
/// body reads, for every backend at once, as a reserved word is.
fn host_operation_parameter(
    node: &roxmltree::Node,
    attr: &str,
) -> Option<(crate::generator::Language, String)> {
    use crate::forge::model::SCE_NAMESPACE;
    if node.tag_name().namespace() != Some(SCE_NAMESPACE)
        || node.tag_name().name() != "arg"
        || attr != "name"
    {
        return None;
    }
    let action = node.parent_element()?;
    if action.tag_name().namespace() != Some(SCE_NAMESPACE)
        || action.tag_name().name() != "action"
        || imports_a_seam(&action)
    {
        return None;
    }
    crate::forge::native_action::host_parameter_taken(node.attribute(attr)?)
}

/// How every backend spells a member of a codec's value or of a content-line
/// line record, an author's and the generator's own alike
/// (`LangCtx::codec_field_id`), in [`crate::generator::Language::ALL`] order:
/// Rust, Python and C11 snake_case, Go Pascal, C++, Kotlin and Swift as
/// written.
const CODEC_MEMBER_SPELLING: [crate::reader_names::Case; 7] = [
    crate::reader_names::Case::Snake,
    crate::reader_names::Case::Verbatim,
    crate::reader_names::Case::Verbatim,
    crate::reader_names::Case::Pascal,
    crate::reader_names::Case::Snake,
    crate::reader_names::Case::Snake,
    crate::reader_names::Case::Verbatim,
];

/// The first backend, in [`crate::generator::Language::ALL`] order, that
/// spells the parameter `node`'s attribute `attr` declares as a member the
/// record of its line already declares for the line's value, with that
/// spelling; `None` for any other name.
///
/// A parameter of a repeated property is a member of the record each line of
/// the property is read into (docs/adr/0014), and every backend names the
/// line's value in that record `value`, or `values` where `sce:separator`
/// makes it a list (`content_line_codec::entries_context`, `value_member`).
/// C11 holds a text beside its length and a list beside its length and count
/// (`codec_content_line.h.jinja2`), so it also declares `value_len` for a
/// text, and `values_len` and `values_count` for a list. A parameter spelled
/// as one of them declared that member twice: a duplicate member in Rust, C11,
/// C++ and Go, two properties of one name in Kotlin and Swift, and in Python
/// one dataclass field whose second annotation replaced the first, so the
/// parameter was read into the value's place. No name of the member is out of
/// an author's reach, since an author may write any code identifier, so the
/// member is not renamed: the parameter is refused, for every backend at once,
/// as a reserved word is.
fn line_record_member(
    node: &roxmltree::Node,
    attr: &str,
) -> Option<(crate::generator::Language, String)> {
    use crate::forge::model::SCE_NAMESPACE;
    if node.tag_name().namespace() != Some(crate::model::SCXML_NAMESPACE)
        || node.tag_name().name() != "data"
        || attr != "id"
    {
        return None;
    }
    let root = node.document().root_element();
    if root.attribute((SCE_NAMESPACE, "kind")) != Some("codec")
        || root.attribute((SCE_NAMESPACE, "encoding")) != Some("content-line")
    {
        return None;
    }
    node.attribute((SCE_NAMESPACE, "param"))?;
    let property = node.attribute((SCE_NAMESPACE, "property"))?;
    // The property's own entry, which its parameters follow
    // (`parse_content_line_entry`); without one the parser refuses the
    // parameter for that.
    let owner = node.prev_siblings().skip(1).find(|sibling| {
        sibling.is_element()
            && sibling.tag_name().name() == "data"
            && sibling.attribute((SCE_NAMESPACE, "param")).is_none()
            && sibling
                .attribute((SCE_NAMESPACE, "property"))
                .is_some_and(|p| p.eq_ignore_ascii_case(property))
    })?;
    // A parameter of a property that occurs once is a member of the codec's
    // value, beside the property's own entry, and is no record's.
    if owner.attribute((SCE_NAMESPACE, "repeated")) != Some("true") {
        return None;
    }
    let text = !owner
        .attribute((SCE_NAMESPACE, "type"))
        .is_some_and(|ty| ty.contains("enum:"));
    let (member, c11_beside): (&str, &[&str]) =
        if owner.attribute((SCE_NAMESPACE, "separator")).is_some() {
            ("values", &["values_len", "values_count"])
        } else if text {
            ("value", &["value_len"])
        } else {
            ("value", &[])
        };
    let id = node.attribute(attr)?;
    crate::generator::Language::ALL
        .iter()
        .copied()
        .zip(CODEC_MEMBER_SPELLING)
        .find_map(|(language, case)| {
            let spelled = case.spell(id);
            let beside: &[&str] = if language == crate::generator::Language::C11 {
                c11_beside
            } else {
                &[]
            };
            std::iter::once(member)
                .chain(beside.iter().copied())
                .any(|declared| case.spell(declared) == spelled)
                .then_some((language, spelled))
        })
}

/// The member every backend holds the arm of a codec's `<sce:variant>` in:
/// a field of the value in Rust, Python, C11 and Swift, a property in Kotlin, a
/// member and its accessor in C++, and an unexported field behind the method
/// `Body` in Go. Each backend's constant for it is this one.
pub const VARIANT_MEMBER: &str = "body";

/// The member the value of a codec whose `<sce:variant>` takes its tag from
/// the caller (no `tag` attribute) answers that tag by: the method `tag` in
/// Python and C++, `Tag` in Go, and a property in Kotlin and Swift. Rust
/// answers it on the arm's enum and C11 by a function of the module, neither a
/// member of the value.
pub const CALLER_TAG_MEMBER: &str = "tag";

/// How every backend spells a flag's accessor, a method of the codec's value
/// (`flag_getter_name`), in [`crate::generator::Language::ALL`] order. C11's
/// is a function of the module and never meets a member; its column is unused.
const FLAG_ACCESSOR_SPELLING: [crate::reader_names::Case; 7] = [
    crate::reader_names::Case::Snake,
    crate::reader_names::Case::Snake,
    crate::reader_names::Case::Camel,
    crate::reader_names::Case::Pascal,
    crate::reader_names::Case::Snake,
    crate::reader_names::Case::Snake,
    crate::reader_names::Case::Camel,
];

/// A member the generator gives the value of a codec that declares a
/// `<sce:variant>`, beside the author's own.
struct VariantValueMember {
    name: &'static str,
    /// Whether only a variant whose caller supplies its tag declares it.
    caller_tag: bool,
    /// The backends, in [`crate::generator::Language::ALL`] order, whose
    /// value holds it in the namespace a codec member is declared in.
    beside_a_member: [bool; 7],
    /// The backends whose value holds it in the namespace a flag's accessor is
    /// declared in: C++, Go and Python, where a member and a method of one
    /// name are one name (`forge::declared_names`, scope `codec-class`).
    beside_a_flag: [bool; 7],
    /// The clause `validation/reserved-code-identifier` gives after the name.
    reason: &'static str,
}

/// See [`VariantValueMember`].
const VARIANT_VALUE_MEMBERS: &[VariantValueMember] = &[
    VariantValueMember {
        name: VARIANT_MEMBER,
        caller_tag: false,
        beside_a_member: [true; 7],
        beside_a_flag: [false, true, false, true, true, false, false],
        reason: "the member the value of a codec with a <sce:variant> holds the variant's \
                 arm in",
    },
    VariantValueMember {
        name: CALLER_TAG_MEMBER,
        caller_tag: true,
        beside_a_member: [false, true, true, true, true, false, true],
        beside_a_flag: [false, true, false, true, true, false, false],
        reason: "the member the value of a codec whose <sce:variant> takes its tag from the \
                 caller answers that tag by",
    },
];

/// The first backend, in [`crate::generator::Language::ALL`] order, whose
/// value of the codec `node` is declared in holds a member of the variant
/// ([`VARIANT_MEMBER`], and [`CALLER_TAG_MEMBER`] where the caller supplies
/// the tag) spelled as the name `node`'s attribute `attr` declares, with that
/// spelling and why; `None` for any other name.
///
/// A codec's field, flags carrier, list, chain, embed or positional `<data>`
/// is a member of the value, and a flag's accessor a method of it, in the
/// namespace the variant's own members are declared in, so one spelled as
/// either declared it twice: a duplicate field or property in Rust, C++,
/// Kotlin, Go, C11 and Swift, and in Python a dataclass field whose default
/// was the method `tag` or whose annotation `body` replaced the arm's. Swift
/// and C11 refused the document by name when they printed it, and the rest
/// generated it. The members are the generator's, so the name is refused, for
/// every backend at once, as a reserved word is.
fn variant_member(
    node: &roxmltree::Node,
    attr: &str,
) -> Option<(crate::generator::Language, String, &'static str)> {
    use crate::forge::model::SCE_NAMESPACE;
    let in_sce = node.tag_name().namespace() == Some(SCE_NAMESPACE);
    let flag = match (node.tag_name().name(), attr) {
        ("field" | "flags" | "repeat" | "tlv-chain" | "embed", "id") if in_sce => false,
        // Inside `<sce:peek-byte>` a flag is only a mask lookup.
        ("flag", "name")
            if in_sce
                && !node
                    .parent_element()
                    .is_some_and(|p| p.tag_name().name() == "peek-byte") =>
        {
            true
        }
        // A positional codec's `<data>` that is one of its fields.
        ("data", "id") if positional_data_field(node) => false,
        _ => return None,
    };
    let root = node.document().root_element();
    if root.attribute((SCE_NAMESPACE, "kind")) != Some("codec") {
        return None;
    }
    let variant = root.descendants().find(|n| {
        n.tag_name().namespace() == Some(SCE_NAMESPACE) && n.tag_name().name() == "variant"
    })?;
    let caller_tag = variant.attribute("tag").is_none();
    let id = node.attribute(attr)?;
    let spelling = if flag {
        FLAG_ACCESSOR_SPELLING
    } else {
        CODEC_MEMBER_SPELLING
    };
    VARIANT_VALUE_MEMBERS
        .iter()
        .filter(|member| caller_tag || !member.caller_tag)
        .find_map(|member| {
            let held = if flag {
                member.beside_a_flag
            } else {
                member.beside_a_member
            };
            crate::generator::Language::ALL
                .iter()
                .copied()
                .zip(spelling)
                .zip(held)
                .find_map(|((language, case), holds)| {
                    let spelled = case.spell(id);
                    (holds && spelled == case.spell(member.name)).then_some((
                        language,
                        spelled,
                        member.reason,
                    ))
                })
        })
}

/// How each backend spells the name a statechart's `<data id>` declares where
/// a keyword could equal it, in [`crate::generator::Language::ALL`] order
/// (docs/adr/0213). Rust writes a `datamodel="sce-static"` variable's name in
/// snake_case where a host reads it (its reader, and a field of the snapshot's
/// data, of the values a parent hands and of the deployment's), and Kotlin in
/// camelCase (its reader, and a property of the snapshot's data and of the
/// values a parent hands). Every other
/// spelling of the name carries a prefix no keyword has: the member that holds
/// the variable on every backend, and Go's field of the values a parent hands.
/// A backend whose reader is the author's spelling gives a reserved word no
/// reader (`crate::reader_names::reader_is_taken`) and refuses nothing here.
/// The Interpreter holds the variable under its id as written, a global of
/// the script's scope (docs/adr/0213, D11), so its column is the id itself.
pub const STATIC_DATA: crate::reader_names::Spellings = [
    &[crate::reader_names::Case::Snake],
    &[],
    &[crate::reader_names::Case::Camel],
    &[],
    &[],
    &[],
    &[],
    &[crate::reader_names::Case::Verbatim],
];

/// How each backend spells the name `node`'s attribute `attr` declares, for
/// the reserved-word check — the folds a keyword could equal, in
/// [`crate::generator::Language::ALL`] order (Rust, C++, Kotlin, Go,
/// Python, C11, Swift), and last the ECMAScript document the Interpreter
/// runs, which writes an identifier from a variable of a static statechart
/// ([`STATIC_DATA`]) and from a parameter, a local, a constant and what a
/// loop binds of an algorithm (`forge::static_js_algorithm`, each as written)
/// and from nothing else a document names. Swift has no emitter yet, so its column states the
/// spelling its templates will give each declaration (the API Design
/// Guidelines: lowerCamelCase for values and cases), which is what a name is
/// refused against now so that a document accepted today is not refused the
/// day Swift generates.
///
/// Measured from the forge generator and its templates, 2026-09-26, one row
/// per declaration; a form that adds to the name (`alias_`, `set_<name>`,
/// `TYPE_<NAME>`, `<struct>_<name>`) is left out because no keyword has that
/// shape. A reference names something declared elsewhere, and is refused
/// there; a name that never reaches source (`peek-byte`'s id is a fixed
/// local, a `cycle` is expanded away, a `fold` binding is build-time only)
/// declares nothing.
fn spellings_of(
    dialect: Dialect,
    node: &roxmltree::Node,
    attr: &str,
) -> &'static crate::reader_names::Spellings {
    use crate::reader_names::{Case::*, Spellings, NOT_DECLARED};
    // A forge `<data id>` is a parameter, a local, an output field, a payload
    // field and a Lookup's Pascal type name across its kinds.
    const FORGE_DATA: Spellings = [
        &[Verbatim, Snake, Pascal],
        &[Verbatim, Pascal],
        &[Verbatim, Camel, Pascal],
        &[Verbatim, Pascal],
        &[Verbatim, Snake, Pascal],
        &[Verbatim, Snake, Pascal],
        &[Verbatim, Camel, Pascal],
        &[],
    ];
    const IMPORT_AS: Spellings = [
        &[Verbatim],
        &[],
        &[Verbatim],
        &[Pascal],
        &[Verbatim],
        &[],
        &[Verbatim],
        &[],
    ];
    const CONTEXT_ID: Spellings = [&[], &[Verbatim], &[Camel], &[], &[], &[], &[Camel], &[]];
    // Go names a codec member's method Pascal and, where the value is printed
    // from its plan, holds the member in an unexported field of the Pascal
    // name with its first letter lowered (`go_source::member`), where a
    // keyword is no field name: `map`, `Map` and `map_` are all `map` there.
    const CODEC_FIELD: Spellings = [
        &[Snake],
        &[Verbatim],
        &[Verbatim, Camel],
        &[Pascal, LowerPascal],
        &[Snake],
        &[Snake],
        &[Verbatim, Camel],
        &[],
    ];
    const FLAG: Spellings = [
        &[Snake],
        &[Snake],
        &[Camel],
        &[Pascal],
        &[Snake],
        &[],
        &[Camel],
        &[],
    ];
    const FLAG_INPUT: Spellings = [
        &[Snake],
        &[Snake],
        &[Camel],
        &[Camel],
        &[Snake],
        &[Snake],
        &[Camel],
        &[],
    ];
    // Swift names an enum case in lowerCamelCase, so `internal` and `init` are
    // refused where they are declared (the reserved-word rule, not an escape).
    const VARIANT: Spellings = [
        &[Pascal],
        &[Pascal],
        &[UpperSnake],
        &[],
        &[UpperSnake],
        &[],
        &[Camel],
        &[],
    ];
    const VAR: Spellings = [
        &[Snake],
        &[Verbatim],
        &[Verbatim],
        &[Verbatim],
        &[Snake],
        &[Snake],
        &[Verbatim],
        &[],
    ];
    // An algorithm is the one forge kind the Interpreter runs: a statechart
    // that imports it calls the function `forge::static_js_algorithm` lowers
    // it to, whose parameters and locals are the document's names as written.
    // The item and the key a `<sce:foreach>` binds are locals of it too.
    const ALGORITHM_VAR: Spellings = [
        &[Snake],
        &[Verbatim],
        &[Verbatim],
        &[Verbatim],
        &[Snake],
        &[Snake],
        &[Verbatim],
        &[Verbatim],
    ];
    // Swift writes a constant in lowerCamelCase, not in capitals.
    const CONST: Spellings = [
        &[UpperSnake],
        &[UpperSnake],
        &[UpperSnake],
        &[UpperSnake],
        &[UpperSnake],
        &[UpperSnake],
        &[Camel],
        &[],
    ];
    // The lowered function declares an algorithm's constant as written.
    const ALGORITHM_CONST: Spellings = [
        &[UpperSnake],
        &[UpperSnake],
        &[UpperSnake],
        &[UpperSnake],
        &[UpperSnake],
        &[UpperSnake],
        &[Camel],
        &[Verbatim],
    ];
    // Python writes a helper where it is called (`compute_key(seed)`), so the
    // name reaches source there as it does in the rest, even though a procedure
    // stores it as `self._<name>`: a helper called `def` was `def(seed)`.
    const HELPER: Spellings = [
        &[Snake],
        &[Verbatim],
        &[Verbatim],
        &[Verbatim],
        &[Snake],
        &[Snake],
        &[Verbatim],
        &[],
    ];
    // A procedure's states are the members of one enum, spelled Pascal in Rust,
    // C++, Kotlin and Python (`procedure-state` in `forge::declared_names`); Go
    // and C11 write one under a prefix, so no keyword can be one there. A state
    // called `false` is the member `False` in Python, which cannot be assigned.
    // Swift's members are lowerCamelCase like every Swift enum case, so a state
    // called `init` is the case `init`, which Swift reads as the initializer.
    const STATE: Spellings = [
        &[Pascal],
        &[Pascal],
        &[Pascal],
        &[],
        &[Pascal],
        &[],
        &[Camel],
        &[],
    ];
    // Go, Kotlin, Python and Swift refuse `<sce:extern>`.
    const EXTERN: Spellings = [
        &[Verbatim],
        &[Verbatim],
        &[],
        &[],
        &[],
        &[Verbatim],
        &[],
        &[],
    ];
    const ACTION: Spellings = [
        &[Snake],
        &[Camel],
        &[Camel],
        &[Pascal],
        &[Snake],
        &[Snake],
        &[Camel],
        &[],
    ];
    const ARG: Spellings = [
        &[Snake],
        &[Camel],
        &[Camel],
        &[Camel],
        &[Snake],
        &[Snake],
        &[Camel],
        &[],
    ];

    let element = node.tag_name().name();
    match node.tag_name().namespace() {
        Some(crate::model::SCXML_NAMESPACE) if element == "data" && attr == "id" => {
            if dialect == Dialect::Forge {
                &FORGE_DATA
            } else {
                &STATIC_DATA
            }
        }
        // A forge procedure's `<state>` and `<final>`. A statechart's are the
        // reader's (`reader_names`), spelled and escaped there.
        Some(crate::model::SCXML_NAMESPACE)
            if matches!(element, "state" | "final")
                && attr == "id"
                && dialect == Dialect::Forge =>
        {
            &STATE
        }
        Some(crate::forge::model::SCE_NAMESPACE) => match (element, attr) {
            ("import", "as") => &IMPORT_AS,
            ("context", "id") => &CONTEXT_ID,
            ("field" | "flags" | "repeat" | "tlv-chain" | "embed", "id") => &CODEC_FIELD,
            // Inside `<sce:peek-byte>` a flag is only a mask lookup.
            ("flag", "name")
                if node
                    .parent_element()
                    .is_some_and(|p| p.tag_name().name() == "peek-byte") =>
            {
                &NOT_DECLARED
            }
            ("flag", "name") => &FLAG,
            ("flag-input", "name") => &FLAG_INPUT,
            ("variant", "name") => &VARIANT,
            // A seam's parameter is written by the seam's interface alone, in the
            // lanes that generate it, and judged there, lane by lane, against what
            // each reserves and what its scope of the interface holds
            // (docs/adr/0170, the amendment of order step 2, item 12).
            ("param", "name") if in_a_seam(node) => &NOT_DECLARED,
            // A parameter and a variable are names of one function, spelled by
            // one rule in every backend (`LangCtx::place_param`, `forge_local_id`).
            ("var" | "param", "name") if in_an_algorithm(node) => &ALGORITHM_VAR,
            ("var" | "param", "name") => &VAR,
            // Only an algorithm's body holds a loop (`parse_algorithm_stmt`).
            ("foreach", "item" | "key") if in_an_algorithm(node) => &ALGORITHM_VAR,
            ("const", "name") if in_an_algorithm(node) => &ALGORITHM_CONST,
            ("const", "name") => &CONST,
            ("helper", "name") => &HELPER,
            ("extern", "name") => &EXTERN,
            ("action", "name") => &ACTION,
            ("arg", "name") => &ARG,
            _ => &NOT_DECLARED,
        },
        _ => &NOT_DECLARED,
    }
}

/// Whether `node` is in an algorithm document, the one forge kind the
/// Interpreter runs (`forge::static_js_algorithm`).
fn in_an_algorithm(node: &roxmltree::Node) -> bool {
    node.document()
        .root_element()
        .attribute((crate::forge::model::SCE_NAMESPACE, "kind"))
        == Some(crate::forge::model::ForgeKind::Algorithm.as_attr())
}

/// Whether `node` is in a seam document (docs/adr/0170), whose names its
/// interface spells and judges in each lane that generates it.
fn in_a_seam(node: &roxmltree::Node) -> bool {
    node.document()
        .root_element()
        .attribute((crate::forge::model::SCE_NAMESPACE, "kind"))
        == Some(crate::forge::model::ForgeKind::Seam.as_attr())
}

/// Whether the `<scxml>` that owns `node` imports a seam: a child
/// `<sce:import kind="seam">` of it (docs/adr/0170, the amendment of order
/// step 6, item 1), judged by the nearest `<scxml>` as its data model is.
pub(crate) fn imports_a_seam(node: &roxmltree::Node) -> bool {
    node.ancestors()
        .find(|a| {
            a.tag_name().name() == "scxml"
                && a.tag_name().namespace() == Some(crate::model::SCXML_NAMESPACE)
        })
        .is_some_and(|scxml| {
            scxml.children().any(|child| {
                child.tag_name().name() == "import"
                    && child.tag_name().namespace() == Some(crate::forge::model::SCE_NAMESPACE)
                    && child.attribute("kind")
                        == Some(crate::forge::model::ForgeKind::Seam.as_attr())
            })
        })
}

/// Whether the `<scxml>` that owns `node` declares `datamodel="sce-static"`.
pub(crate) fn declares_static_datamodel(node: &roxmltree::Node) -> bool {
    node.ancestors()
        .find(|a| {
            a.tag_name().name() == "scxml"
                && a.tag_name().namespace() == Some(crate::model::SCXML_NAMESPACE)
        })
        .and_then(|scxml| scxml.attribute("datamodel"))
        == Some(crate::model::Datamodel::SceStatic.as_str())
}

/// `node`'s tag as the document spells it — `sce:field`, `state` — so a
/// refusal names the element the author wrote.
pub(crate) fn spelled_tag(node: &roxmltree::Node) -> String {
    let local = node.tag_name().name();
    match node
        .tag_name()
        .namespace()
        .and_then(|namespace| node.lookup_prefix(namespace))
    {
        Some(prefix) if !prefix.is_empty() => format!("{prefix}:{local}"),
        _ => local.to_string(),
    }
}

/// Refuse a document whose identifier-bearing attributes do not satisfy the
/// grammar W3C gives them — or, for an `sce:` element's name and a forge
/// document's `<data id>`, the code identifier grammar SCE gives them.
///
/// The first violation in document order, with the attribute value's own
/// line and column — `SCE_ERROR_CONTRACT.md` §3.1.1 requires the value in
/// `actual` to occur on the reported line, and an attribute is not always on
/// its element's line.
///
/// `root` must be the post-expansion tree; see the module header.
pub fn reject_malformed(
    root: &roxmltree::Node,
    doc_name: &str,
    dialect: Dialect,
) -> Result<(), Located<ForgeError>> {
    for node in root.descendants() {
        if !node.is_element() {
            continue;
        }
        for attribute in node.attributes() {
            // Unprefixed only. `conf:id` and `sce:*` attributes share a
            // local name with a row here and are governed by whoever owns
            // that namespace, not by these grammars.
            if attribute.namespace().is_some() {
                continue;
            }
            let Some(grammar) = grammar_of(dialect, &node, attribute.name()) else {
                continue;
            };
            let document = node.document();
            let pos = document.text_pos_at(attribute.range_value().start);
            let element = spelled_tag(&node);
            let attr = attribute.name().to_string();
            // As the document spells it, which is what a consumer finds on
            // the row: `a&amp;b` there, where the reader decoded `a&b`.
            let value = document.input_text()[attribute.range_value()].to_string();

            let Some(token) = offending_token(grammar, attribute.value()) else {
                // A code identifier of the right shape can still be a word a
                // target language reserves, and then that backend cannot
                // declare it. A path only references names declared
                // elsewhere, and those are refused where they are declared. A
                // forge procedure's state and final ids are `xs:ID` and still
                // become the members of an enum (`spellings_of`), so a keyword
                // is as much a name they cannot be.
                let declares_code_name = matches!(
                    grammar,
                    Grammar::CodeIdentifier | Grammar::VariableIdentifier
                ) || (grammar == Grammar::Id
                    && dialect == Dialect::Forge
                    && matches!(node.tag_name().name(), "state" | "final"));
                if declares_code_name {
                    // A keyword is not the only thing Python cannot take: a
                    // field is the generated class's attribute, a flag its
                    // accessor, a flag-input a parameter of its calls, and the
                    // class already uses a few names for itself.
                    // A parameter of a repeated content-line property cannot
                    // be the member its line record holds the line's value by,
                    // nor a member of a codec's value the member its variant's
                    // arm or tag is held by.
                    let reserved = crate::reader_names::reserved_in(
                        attribute.value(),
                        spellings_of(dialect, &node, attribute.name()),
                    )
                    .map(|(language, spelled)| (language, spelled, None::<&'static str>))
                    .or_else(|| {
                        let kind = python_declaration(&node, attribute.name())?;
                        let spelled = crate::reader_names::Case::Snake.spell(attribute.value());
                        crate::reader_names::python_name_clash(kind, &spelled)?;
                        Some((
                            crate::generator::Language::Python.canonical_name(),
                            spelled,
                            None,
                        ))
                    })
                    .or_else(|| {
                        let (language, spelled) = line_record_member(&node, attribute.name())?;
                        Some((language.canonical_name(), spelled, Some(LINE_RECORD_MEMBER)))
                    })
                    .or_else(|| {
                        let (language, spelled, reason) = variant_member(&node, attribute.name())?;
                        Some((language.canonical_name(), spelled, Some(reason)))
                    })
                    .or_else(|| {
                        let (language, spelled) =
                            host_operation_parameter(&node, attribute.name())?;
                        Some((
                            language.canonical_name(),
                            spelled,
                            Some(HOST_OPERATION_PARAMETER),
                        ))
                    });
                    if let Some((language, spelled, reason)) = reserved {
                        return Err(Located::new(
                            ValidationError::ReservedCodeIdentifier {
                                element,
                                attr,
                                value,
                                spelled,
                                language,
                                reason,
                            }
                            .into(),
                            doc_name,
                            Some(pos.row),
                            Some(pos.col),
                        ));
                    }
                }
                continue;
            };
            let token = token.to_string();
            let expected = production(grammar);
            let error: ValidationError = match grammar {
                Grammar::EventDescriptors | Grammar::EventName => {
                    ValidationError::EventNameGrammar {
                        element,
                        attr,
                        value,
                        token,
                        expected,
                    }
                }
                Grammar::Id | Grammar::IdRefs => ValidationError::MalformedIdentifier {
                    element,
                    attr,
                    value,
                    token,
                    expected,
                },
                Grammar::CodeIdentifier
                | Grammar::CodePath
                | Grammar::CodePlace
                | Grammar::VariableIdentifier => ValidationError::MalformedCodeIdentifier {
                    element,
                    attr,
                    value,
                    token,
                    expected,
                },
            };
            return Err(Located::new(
                error.into(),
                doc_name,
                Some(pos.row),
                Some(pos.col),
            ));
        }
    }
    // Every name is well formed and none is reserved; what is left is two
    // that a backend spells as one. After the per-attribute pass, so that a
    // malformed or reserved name keeps its own refusal.
    crate::forge::declared_names::reject_colliding(root, doc_name, dialect)?;
    // And two names of one kind that a fold spells as one, whichever backend
    // is generated (docs/adr/0213, D9): the kinds no table of spellings holds.
    crate::name_folds::reject_folded(root, doc_name, dialect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_grammars_differ_only_where_the_two_clauses_do() {
        // A leading digit: legal in §3.12.1's own `DIGIT.0`, illegal in an
        // XML Name. This one case is the whole reason there are two.
        assert!(crate::event_descriptor::is_event_token("0"));
        assert!(!is_ncname_token("0"));
        // Everywhere else they agree, including on the hyphen W3C's own
        // conformance documents 364 and 576 need.
        for token in ["In-s11p112", "s0", "_private", "a-b-c", "x9"] {
            assert!(is_ncname_token(token), "{token}");
            assert!(crate::event_descriptor::is_event_token(token), "{token}");
        }
    }

    #[test]
    fn a_hostile_value_is_refused_by_every_grammar_that_can_hold_one() {
        // The shapes that reach generated code as syntax: the comment
        // terminator, a path separator, a line break, a trailing escape,
        // a quote. Each is refused before it can become an identifier.
        for hostile in ["s0*/X", "a/b", "a\nb", "a\\", "a\"b", "a b", "a'b", ""] {
            assert!(
                offending_token(Grammar::Id, hostile).is_some(),
                "id accepted {hostile:?}"
            );
            assert!(
                offending_token(Grammar::EventName, hostile).is_some(),
                "event name accepted {hostile:?}"
            );
        }
    }

    /// docs/adr/0108, D12 rule 1: a statement's place holds its names to the
    /// code identifier, and leaves each key, up to the bracket that closes it,
    /// to the expression grammar, brackets and quoted brackets inside it
    /// included; the part that is no name or no step is the one reported.
    #[test]
    fn a_place_holds_its_names_to_the_code_identifier_and_leaves_its_keys_to_expressions() {
        for place in [
            "m",
            "m[k]",
            "m[k][j]",
            "rows[peer].tags",
            "m[len(xs) + 1]",
            "m[xs[0]]",
            "m['a]b']",
            "m[_event.data.keyexpr]",
        ] {
            assert_eq!(offending_token(Grammar::CodePlace, place), None, "{place}");
        }
        for (place, token) in [
            ("a-b[1]", "a-b"),
            ("m[1].ta-gs", "ta-gs"),
            ("m[1].", ""),
            ("m[]", "[]"),
            ("m[1", "[1"),
            ("m[1]x", "x"),
            ("", ""),
        ] {
            assert_eq!(
                offending_token(Grammar::CodePlace, place),
                Some(token),
                "{place}"
            );
        }
    }

    #[test]
    fn a_list_is_refused_for_the_token_that_offends_and_not_the_whole() {
        assert_eq!(offending_token(Grammar::IdRefs, "good also_good"), None);
        assert_eq!(
            offending_token(Grammar::IdRefs, "good bad*one"),
            Some("bad*one")
        );
        assert_eq!(
            offending_token(Grammar::EventDescriptors, "error.* fine. *"),
            None
        );
        assert_eq!(
            offending_token(Grammar::EventDescriptors, "ok go*/Y"),
            Some("go*/Y")
        );
    }

    /// docs/adr/0213, D11: a variable of a static statechart is refused an id
    /// that begins with `_`, the names SCXML keeps for the system variables,
    /// on the row of its `<data>` and by the variable's own rule. A script
    /// data model's `<data id>` and a forge document's are not this rule's,
    /// and a child written in `<content>` is judged by the data model it
    /// declares. Turns red where a static `<data id>` is held to the code
    /// identifier alone, or where the narrowing is asked of every `<data id>`.
    #[test]
    fn a_static_variables_id_does_not_begin_with_an_underscore() {
        for id in [
            "_",
            "__x",
            "_x",
            "_Count",
            "_event",
            "_sessionid",
            "_name",
            "_ioprocessors",
        ] {
            assert!(is_code_identifier(id), "{id}");
            assert_eq!(
                offending_token(Grammar::VariableIdentifier, id),
                Some(id),
                "{id}"
            );
        }
        for id in ["x", "x_", "event", "count_max", "x1"] {
            assert_eq!(
                offending_token(Grammar::VariableIdentifier, id),
                None,
                "{id}"
            );
        }
        assert_eq!(
            offending_token(Grammar::VariableIdentifier, "raw-value"),
            Some("raw-value")
        );

        const ROOT: &str = r#"xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0""#;
        let refusal = |document: &str| -> Option<(String, Option<u32>)> {
            let parsed = roxmltree::Document::parse(document).expect("a well-formed document");
            let root = parsed.root_element();
            reject_malformed(&root, "t", Dialect::of(&root))
                .err()
                .map(|refused| (refused.error.to_string(), refused.location.line))
        };
        let machine = |datamodel: &str, id: &str| {
            format!(
                "<scxml {ROOT} initial=\"s\" datamodel=\"{datamodel}\">\n<datamodel>\n\
                 <data id=\"{id}\" sce:type=\"uint32\" expr=\"0\"/>\n</datamodel>\n\
                 <state id=\"s\"/>\n</scxml>"
            )
        };
        assert_eq!(
            refusal(&machine("sce-static", "_event")),
            Some((
                "<data id=\"_event\">: '_event' is not a valid variable identifier — a variable \
                 of a datamodel=\"sce-static\" document starts with an ASCII letter and continues \
                 with ASCII letters, digits or '_': SCXML keeps a name that starts with '_' for \
                 the system variables of a session"
                    .to_string(),
                Some(3)
            ))
        );
        assert_eq!(refusal(&machine("sce-static", "event_")), None);
        assert_eq!(refusal(&machine("ecmascript", "_private")), None);
        let forge = format!(
            "<scxml {ROOT} sce:kind=\"transform\">\n<datamodel>\n\
             <data id=\"_raw\" sce:type=\"uint8\" sce:direction=\"in\"/>\n</datamodel>\n</scxml>"
        );
        assert_eq!(refusal(&forge), None);
        let child = |datamodel: &str| {
            format!(
                "<scxml {ROOT} initial=\"s\" datamodel=\"ecmascript\">\n\
                 <state id=\"s\"><invoke type=\"scxml\" id=\"kid\"><content>\n\
                 <scxml {ROOT} initial=\"c\" datamodel=\"{datamodel}\">\n<datamodel>\n\
                 <data id=\"_held\" sce:type=\"uint32\" expr=\"0\"/>\n</datamodel>\n\
                 <state id=\"c\"/>\n</scxml>\n</content></invoke></state>\n</scxml>"
            )
        };
        assert_eq!(
            refusal(&child("sce-static")).map(|(_, line)| line),
            Some(Some(5))
        );
        assert_eq!(refusal(&child("ecmascript")), None);
    }

    /// The Interpreter is the eighth lane `validation/reserved-code-identifier`
    /// asks (docs/adr/0213, D11): the ECMAScript document it runs holds a
    /// variable of a static statechart, and a parameter, a local, a constant and
    /// what a loop binds of an algorithm (the last in the test below), under
    /// the name written. No other kind of name reaches
    /// that document as an identifier, and a script data model's id is its
    /// engine's matter. Turns red where a table's eighth column is not read, and
    /// where an algorithm's names are asked as every forge kind's are.
    #[test]
    fn a_name_the_interpreter_holds_as_written_is_no_word_ecmascript_reserves() {
        const ROOT: &str = r#"xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0""#;
        let refusal = |document: &str| -> Option<(String, Option<u32>)> {
            let parsed = roxmltree::Document::parse(document).expect("a well-formed document");
            let root = parsed.root_element();
            reject_malformed(&root, "t", Dialect::of(&root))
                .err()
                .map(|refused| (refused.error.to_string(), refused.location.line))
        };
        let machine = |datamodel: &str, id: &str| {
            format!(
                "<scxml {ROOT} initial=\"s\" datamodel=\"{datamodel}\">\n<datamodel>\n\
                 <data id=\"{id}\" sce:type=\"uint32\" expr=\"0\"/>\n</datamodel>\n\
                 <state id=\"s\"/>\n</scxml>"
            )
        };
        assert_eq!(
            refusal(&machine("sce-static", "function")),
            Some((
                "<data id=\"function\">: 'function' is a reserved word in ecmascript, so the \
                 document the Interpreter runs cannot declare it — rename it"
                    .to_string(),
                Some(3)
            ))
        );
        for id in ["instanceof", "new", "eval", "arguments", "undefined", "NaN"] {
            let (message, _) = refusal(&machine("sce-static", id)).expect("a reserved word");
            assert!(
                message.contains(&format!("'{id}' is a reserved word in ecmascript")),
                "{message}"
            );
        }
        // A backend that reserves the word is asked first, and named.
        let (message, _) = refusal(&machine("sce-static", "let")).expect("a reserved word");
        assert!(
            message.contains("'let' is a reserved word in rust"),
            "{message}"
        );
        for id in ["Math", "String", "functions", "New"] {
            assert_eq!(refusal(&machine("sce-static", id)), None, "{id}");
        }
        assert_eq!(refusal(&machine("ecmascript", "function")), None);

        let forge = |kind: &str, declared: &str| {
            format!("<scxml {ROOT} sce:kind=\"{kind}\" name=\"t\">\n{declared}\n</scxml>")
        };
        for (declared, word) in [
            (r#"<sce:param name="debugger" type="uint8"/>"#, "debugger"),
            (
                r#"<sce:var name="function" type="uint8" init="0"/>"#,
                "function",
            ),
            (
                r#"<sce:const name="arguments" type="uint8" init="0"/>"#,
                "arguments",
            ),
        ] {
            let (message, line) = refusal(&forge("algorithm", declared)).expect("a reserved word");
            assert!(
                message.contains(&format!(
                    "'{word}' is a reserved word in ecmascript, so the document the \
                     Interpreter runs cannot declare it"
                )),
                "{message}"
            );
            assert_eq!(line, Some(2));
            // The Interpreter runs no other forge kind.
            assert_eq!(refusal(&forge("procedure", declared)), None, "{declared}");
        }
    }

    /// What an algorithm's `<sce:foreach>` binds, its item and over a map its
    /// key, is a local of the function its variables are, so it is held where
    /// the document is read to the code identifier and to the words each
    /// language of the rule reserves, as a variable of the algorithm is
    /// (docs/adr/0213, step 5d): `debugger` for the Interpreter, `match` as
    /// Rust spells it. Turns red where the two `foreach` rows of
    /// `SCE_IDENTIFIER_ATTRIBUTES` are dropped (nothing is refused), or where
    /// `spellings_of` gives them no columns (only `a-b` is).
    #[test]
    fn what_a_loop_of_an_algorithm_binds_is_held_as_its_variables_are() {
        let refusal = |head: &str| -> Option<(String, Option<u32>)> {
            let document = format!(
                "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" \
                 sce:kind=\"algorithm\" name=\"t\" version=\"1.0\">\n<sce:body>\n{head}\n\
                 <sce:return expr=\"0\"/>\n</sce:foreach>\n</sce:body>\n</scxml>"
            );
            let parsed = roxmltree::Document::parse(&document).expect("a well-formed document");
            let root = parsed.root_element();
            reject_malformed(&root, "t", Dialect::of(&root))
                .err()
                .map(|refused| (refused.error.to_string(), refused.location.line))
        };
        for (head, said) in [
            (
                r#"<sce:foreach item="debugger" in="xs">"#,
                "<sce:foreach item=\"debugger\">: 'debugger' is a reserved word in ecmascript, \
                 so the document the Interpreter runs cannot declare it",
            ),
            (
                r#"<sce:foreach item="v" in="m" key="function">"#,
                "<sce:foreach key=\"function\">: 'function' is a reserved word in ecmascript",
            ),
            (
                r#"<sce:foreach item="match" in="xs">"#,
                "<sce:foreach item=\"match\">: 'match' is a reserved word in rust",
            ),
            (
                r#"<sce:foreach item="v" in="m" key="a-b">"#,
                "<sce:foreach key=\"a-b\">: ",
            ),
        ] {
            let (message, line) = refusal(head).unwrap_or_else(|| panic!("{head} is taken"));
            assert!(message.starts_with(said), "{head}: {message}");
            assert_eq!(line, Some(3), "{head}: {message}");
        }
        let (message, _) =
            refusal(r#"<sce:foreach item="a-b" in="xs">"#).expect("a name with a hyphen");
        assert!(message.contains("is not a valid"), "{message}");
        for head in [
            r#"<sce:foreach item="x" in="xs">"#,
            r#"<sce:foreach item="Math" in="xs">"#,
            r#"<sce:foreach item="v" in="m" key="at">"#,
            r#"<sce:foreach item="total" in="m" key="k">"#,
        ] {
            assert_eq!(refusal(head), None, "{head}");
        }
    }

    /// A forge procedure's `<state id>` is `xs:ID` and still the member of an enum
    /// the backends spell Pascal, so a name that is a keyword there is refused
    /// where the id is written (`false` is the Python member `False`, which cannot
    /// be assigned). A statechart's state is the reader's, escaped and spelled
    /// there, and is not refused here.
    #[test]
    fn a_forge_procedures_state_id_is_as_much_a_name_as_a_data_id() {
        let refuse = |kind: &str, id: &str| -> bool {
            let text = format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                          xmlns:sce="http://sce.dev/ext"
                          {kind} version="1.0" initial="{id}">
                     <state id="{id}"/>
                   </scxml>"#
            );
            let parsed = roxmltree::Document::parse(&text).expect("a well-formed document");
            let root = parsed.root_element();
            let dialect = Dialect::of(&root);
            reject_malformed(&root, "t", dialect).is_err()
        };
        let procedure = r#"sce:kind="procedure""#;
        assert!(refuse(procedure, "false"), "a state named `false`");
        assert!(refuse(procedure, "none"), "a state named `none`");
        assert!(!refuse(procedure, "running"), "an ordinary state name");
        assert!(
            !refuse("", "false"),
            "a statechart's state is not this rule's"
        );
    }

    /// An entry of a CBOR map or of a content-line component is an attribute of
    /// the generated Python dataclass, as a positional codec's field is, so it is
    /// refused a name that class already uses (`python_name_clash`): a method
    /// every codec class defines, or a name its body evaluates while it is built.
    /// The input frame is no attribute, and a positional codec's `<data>` is
    /// not this rule's.
    #[test]
    fn an_entry_of_a_map_or_of_a_line_is_a_python_class_attribute() {
        let refuse = |encoding: &str, entry: &str| -> bool {
            let text = format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                          xmlns:sce="http://sce.dev/ext"
                          sce:kind="codec" {encoding} version="1.0">
                     <datamodel>
                       {entry}
                     </datamodel>
                   </scxml>"#
            );
            let parsed = roxmltree::Document::parse(&text).expect("a well-formed document");
            let root = parsed.root_element();
            let dialect = Dialect::of(&root);
            reject_malformed(&root, "t", dialect).is_err()
        };
        let cbor = r#"sce:encoding="cbor""#;
        let line = r#"sce:encoding="content-line""#;
        let entry = |id: &str| format!(r#"<data id="{id}" sce:type="uint8"/>"#);
        for encoding in [cbor, line] {
            for name in [
                "decode",
                "encodeToBytes",
                "_decode_at",
                "classmethod",
                "property",
                "staticmethod",
            ] {
                assert!(
                    refuse(encoding, &entry(name)),
                    "an entry named `{name}` ({encoding})"
                );
            }
            for name in ["list", "uid"] {
                assert!(
                    !refuse(encoding, &entry(name)),
                    "an entry named `{name}` ({encoding}) is no name the class uses"
                );
            }
            assert!(
                !refuse(
                    encoding,
                    r#"<data id="decode" sce:type="bytes" sce:direction="in"/>"#
                ),
                "the input frame ({encoding}) is no attribute of the class"
            );
        }
        assert!(
            !refuse(
                r#"sce:default-endian="big""#,
                r#"<data id="decode" sce:type="bytes" sce:direction="in"/>"#
            ),
            "a positional codec's input is not this rule's"
        );
        // A positional codec's `<data>` that carries `sce:byte` is one of its
        // fields, an attribute of the class as a `<sce:field>` is; one with no
        // byte is read into nothing.
        let positional = r#"sce:default-endian="big""#;
        let placed = |id: &str| {
            format!(r#"<data id="{id}" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#)
        };
        for name in [
            "decode",
            "encode_to_bytes",
            "_decode_at",
            "field",
            "property",
            "staticmethod",
        ] {
            assert!(
                refuse(positional, &placed(name)),
                "a positional field `<data id=\"{name}\">`"
            );
        }
        for name in ["list", "uid"] {
            assert!(
                !refuse(positional, &placed(name)),
                "a positional field `<data id=\"{name}\">` is no name the class uses"
            );
        }
        assert!(
            !refuse(positional, r#"<data id="decode" sce:type="uint8"/>"#),
            "a positional `<data>` with no byte is no field"
        );
    }

    /// A parameter of a repeated content-line property is a member of the
    /// record each of its lines is read into, beside the member every backend
    /// names the line's value by (`line_record_member`): `value`, or `values`
    /// for a list cut at a separator, and in C11 the length and count held
    /// beside it. A parameter spelled as one, in any backend's spelling, is
    /// refused; one of a property that occurs once is a member of the codec's
    /// value instead, and is not.
    #[test]
    fn a_parameter_of_a_repeated_property_is_no_member_its_line_record_declares() {
        let check = |owner: &str, param: &str| -> Result<(), String> {
            let text = format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                          xmlns:sce="http://sce.dev/ext"
                          sce:kind="codec" sce:encoding="content-line" version="1.0">
                     <datamodel>
                       <data id="raw" sce:type="bytes" sce:direction="in"/>
                       {owner}
                       <data id="{param}" sce:type="optional&lt;string&gt;" sce:property="ATTENDEE"
                             sce:param="ROLE" sce:max-size="8"/>
                     </datamodel>
                   </scxml>"#
            );
            let parsed = roxmltree::Document::parse(&text).expect("a well-formed document");
            let root = parsed.root_element();
            let dialect = Dialect::of(&root);
            reject_malformed(&root, "t", dialect).map_err(|e| e.error.to_string())
        };
        let text = r#"<data id="who" sce:type="string" sce:property="ATTENDEE"
                            sce:repeated="true" sce:max-count="4" sce:max-size="8"/>"#;
        let listed = r#"<data id="who" sce:type="string" sce:property="ATTENDEE"
                              sce:repeated="true" sce:max-count="4" sce:max-size="8"
                              sce:separator=","/>"#;
        let named = r#"<data id="who" sce:type="enum:role" sce:property="ATTENDEE"
                             sce:repeated="true" sce:max-count="4"/>"#;
        let once = r#"<data id="who" sce:type="string" sce:property="ATTENDEE"
                            sce:max-size="8"/>"#;

        // `Value` and `VALUE` are `value` in Rust's snake_case, `_value` is `Value` in
        // Go's Pascal, and `value_len` is the length C11 holds a text beside.
        for param in ["value", "Value", "VALUE", "_value", "value_len", "valueLen"] {
            let refused = check(text, param)
                .err()
                .unwrap_or_else(|| panic!("a parameter `{param}` of a line of text"));
            assert!(
                refused.contains("declares for the line's value"),
                "the refusal of `{param}` says why: {refused}"
            );
        }
        for param in ["values", "values_len", "values_count", "valuesCount"] {
            assert!(
                check(listed, param).is_err(),
                "a parameter `{param}` of a line of a list of values"
            );
        }
        assert!(
            check(named, "value").is_err(),
            "a parameter `value` of a line of an enum"
        );
        // C11 holds an enum without a length, a list without a single value, and
        // a property that occurs once in the codec's value.
        for (owner, param) in [
            (named, "value_len"),
            (listed, "value"),
            (listed, "value_len"),
            (text, "values"),
            (text, "values_count"),
            (once, "value"),
            (once, "values"),
            (text, "role"),
        ] {
            assert_eq!(
                check(owner, param),
                Ok(()),
                "a parameter `{param}` beside {owner} is no member its line record declares"
            );
        }
    }

    /// The value of a codec that declares a `<sce:variant>` holds the arm in
    /// `VARIANT_MEMBER`, and where the caller supplies the tag answers it by
    /// `CALLER_TAG_MEMBER` (`variant_member`). A codec member or a flag spelled as
    /// one, in any backend that holds it beside that kind of name, is refused; a
    /// codec without a variant, and a variant with a tag of its own, leave the
    /// names that are not theirs alone.
    #[test]
    fn a_member_of_a_variants_value_is_no_name_an_author_declares_beside_it() {
        let check = |variant: &str, members: &str| -> Result<(), String> {
            let text = format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                          xmlns:sce="http://sce.dev/ext"
                          sce:kind="codec" sce:default-endian="big" version="1.0">
                     <datamodel>
                       {members}
                       {variant}
                     </datamodel>
                   </scxml>"#
            );
            let parsed = roxmltree::Document::parse(&text).expect("a well-formed document");
            let root = parsed.root_element();
            let dialect = Dialect::of(&root);
            reject_malformed(&root, "t", dialect).map_err(|e| e.error.to_string())
        };
        let caller = r#"<sce:variant><sce:arm value="0" type="a"/></sce:variant>"#;
        let tagged = r#"<sce:variant tag="kind"><sce:arm value="0" type="a"/></sce:variant>"#;
        let kind = r#"<sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#;
        let field = |id: &str| {
            format!(
                r#"{kind}<sce:field id="{id}" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>"#
            )
        };
        let data = |id: &str| {
            format!(r#"{kind}<data id="{id}" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>"#)
        };
        let flag = |name: &str| {
            format!(
                r#"{kind}<sce:flags id="bits" sce:type="uint8" sce:byte="1" sce:bit-size="8">
                     <sce:flag name="{name}" bit="0"/>
                   </sce:flags>"#
            )
        };

        // `Tag` is `tag` in Python's snake_case and Go's `Tag` as written.
        for (variant, members) in [
            (caller, field("tag")),
            (caller, field("Tag")),
            (caller, data("tag")),
            (caller, flag("tag")),
            (caller, field("body")),
            (caller, data("body")),
            (tagged, field("body")),
            (tagged, field("Body")),
            (tagged, flag("body")),
        ] {
            let refused = check(variant, &members)
                .err()
                .unwrap_or_else(|| panic!("{members} beside {variant}"));
            assert!(
                refused.contains("the member the value of a codec"),
                "the refusal of {members} says why: {refused}"
            );
        }
        let input = format!(r#"{kind}<data id="body" sce:type="bytes" sce:direction="in"/>"#);
        for (variant, members) in [
            (tagged, field("tag")),
            (tagged, data("tag")),
            (tagged, flag("tag")),
            ("", field("body")),
            ("", field("tag")),
            ("", flag("body")),
            (caller, field("tags")),
            (caller, input),
        ] {
            assert_eq!(
                check(variant, &members),
                Ok(()),
                "{members} beside {variant:?} is no member of the variant's value"
            );
        }
    }

    /// A parameter of a host's act is refused where the generator could not hold
    /// it apart from the names it gives beside it (`host_operation_parameter`):
    /// a name in the generator's own space, in any backend's spelling, or a name
    /// of the runtime one lane's body reads unqualified, each with its reason. A
    /// name the generator gave there before it held its own apart, `user_data`
    /// among them, is taken, and so is an argument of a call of a seam, which
    /// names the parameter its seam declares.
    #[test]
    fn a_host_acts_parameter_is_no_name_the_generator_gives_beside_it() {
        let check = |imports: &str, action: &str, arg: &str| -> Result<(), String> {
            let text = format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                          xmlns:sce="http://sce.dev/ext"
                          version="1.0" datamodel="sce-static" initial="s">
                     {imports}
                     <state id="s">
                       <onentry>
                         <sce:action name="{action}" effect="duty">
                           <sce:arg name="{arg}" expr="1"/>
                         </sce:action>
                       </onentry>
                     </state>
                   </scxml>"#
            );
            let parsed = roxmltree::Document::parse(&text).expect("a well-formed document");
            let root = parsed.root_element();
            let dialect = Dialect::of(&root);
            reject_malformed(&root, "t", dialect).map_err(|e| e.error.to_string())
        };
        for (arg, language) in [
            ("sce_host", "rust"),
            ("_sce_tell", "rust"),
            ("sceArguments", "rust"),
            ("optional", "go"),
            ("Json", "kotlin"),
            ("Call", "kotlin"),
            ("writeJSON", "swift"),
        ] {
            let refused = check("", "forward", arg)
                .err()
                .unwrap_or_else(|| panic!("a parameter `{arg}` of a host's act"));
            assert!(
                refused.contains("beside the parameters of a host operation")
                    && refused.contains(&format!("the generated {language} code")),
                "the refusal of `{arg}` says why, and for {language}: {refused}"
            );
        }
        for arg in ["user_data", "sm", "arguments", "tell", "calls", "scene"] {
            assert_eq!(
                check("", "forward", arg),
                Ok(()),
                "a parameter `{arg}` is no name the generator gives beside it"
            );
        }
        assert_eq!(
            check(
                r#"<sce:import kind="seam" src="stock.scxml" as="stock"/>"#,
                "stock.reserve",
                "sce_host"
            ),
            Ok(()),
            "an argument of a call of a seam names its seam's parameter"
        );
    }

    /// docs/adr/0213, D14: a name of the document that a C11 or C++ backend
    /// spells as a type its generated code writes (`reader_names::c_type_names`)
    /// is refused where it is declared, an argument of a host's act and a field
    /// of a codec alike, and the refusal says it is a type. A name that is no
    /// type it writes is taken. Turns red if `is_reserved_word` stops asking
    /// the type names, or the message calls one a keyword.
    #[test]
    fn a_name_a_c_backend_writes_as_a_type_is_refused() {
        let check = |text: &str| -> Result<(), String> {
            let parsed = roxmltree::Document::parse(text).expect("a well-formed document");
            let root = parsed.root_element();
            let dialect = Dialect::of(&root);
            reject_malformed(&root, "t", dialect).map_err(|e| e.error.to_string())
        };
        let argument = |name: &str| {
            format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                          xmlns:sce="http://sce.dev/ext"
                          version="1.0" datamodel="sce-static" initial="s">
                     <state id="s">
                       <onentry>
                         <sce:action name="forward" effect="duty">
                           <sce:arg name="{name}" expr="1"/>
                         </sce:action>
                       </onentry>
                     </state>
                   </scxml>"#
            )
        };
        let field = |id: &str| {
            format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                          xmlns:sce="http://sce.dev/ext"
                          sce:kind="codec" sce:default-endian="big" version="1.0">
                     <datamodel>
                       <sce:field id="{id}" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
                     </datamodel>
                   </scxml>"#
            )
        };
        for name in ["size_t", "uint8_t", "int32_t", "uintptr_t"] {
            for (what, text) in [("argument", argument(name)), ("field", field(name))] {
                let refused = check(&text)
                    .err()
                    .unwrap_or_else(|| panic!("{what} `{name}` is refused"));
                assert!(
                    refused.contains("the name of a type") && !refused.contains("reserved word"),
                    "the refusal of the {what} `{name}` says it is a type: {refused}"
                );
            }
        }
        for name in ["size", "uint8", "count_of_t"] {
            assert_eq!(check(&argument(name)), Ok(()), "an argument `{name}`");
        }
    }

    #[test]
    fn the_table_carries_no_attribute_twice() {
        let mut seen: Vec<(&str, &str)> = IDENTIFIER_ATTRIBUTES
            .iter()
            .map(|(tag, attr, _)| (*tag, *attr))
            .collect();
        let before = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(before, seen.len(), "a duplicated row would be dead");
    }
}
