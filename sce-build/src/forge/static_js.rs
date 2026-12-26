// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A `datamodel="sce-static"` document, lowered to the ECMAScript document the
//! Interpreter runs (docs/SCE_ACCEPTED_SUBSET.md §2.15).
//!
//! The generated backends hold the document's variables to their types and
//! check its integer operations. The Interpreter hands every expression to a
//! script engine that does neither, so it refuses a `sce-static` document
//! (`scxml/unsupported-datamodel`) rather than run it with a meaning the
//! document did not give it. This module is the way to run one anyway: it
//! rewrites the document into an ordinary `datamodel="ecmascript"` one whose
//! every expression is what [`ExprTarget::Js`] lowers it to, calling a small
//! library ([`runtime_expression`]) for the operations the document checks.
//!
//! # The document is edited, not re-rendered
//!
//! There is no model-to-SCXML serialiser, and one would have to cover every
//! element the Interpreter runs — `<send>`, `<invoke>`, `<parallel>`,
//! `<history>`, `<donedata>` — and drop, in silence, whatever it forgot. What
//! changes between the two documents is only their expressions, and the model
//! already keeps the exact place of each expression attribute for its
//! diagnostics ([`crate::attribute_spelling`]). So the rewrite replaces those
//! places in the text the document was parsed from, and every other byte —
//! comments, extension elements, formatting — is the author's.
//!
//! The walk is the one the Kotlin and Rust backends use
//! ([`crate::forge::static_lowering::lower`]): what a `sce-static` document
//! means, and what it is refused for, is decided once. This target only says
//! how the Interpreter's language spells it, and reads the expressions the
//! walk lowered from [`StaticLowering::sites`].
//!
//! # What it does not lower yet
//!
//! An algorithm with a construct
//! [`crate::forge::static_js_algorithm`] does not spell (a `<sce:foreach>` over
//! a bounded-collection import), an `<invoke type="scxml">` whose `src` names a
//! Mesh peer rather than a document, a model's generation
//! (`sce-host-model-generate`, docs/adr/0087, section 7.1), a variable of a
//! record that holds a composition (the row of this lowering in
//! [`crate::forge::event_schema_check::ComposedLowering::ECMASCRIPT`]), and the executable
//! content the walk does not lower are refused with
//! `generate/unsupported-feature` naming the construct, never passed through:
//! an expression left as the author wrote it would be run by the script engine
//! as ECMAScript, which is the mis-execution the refusal exists to prevent.
//!
//! # Child sessions
//!
//! An inline child is a `sce-static` document of its own, with variables of its
//! own that the values an `<invoke>` hands it land in, so it is lowered as one
//! and put back where it stands in its parent's text. The values are expressions
//! of the parent: each `<param>` is lowered where it is written, and a string the
//! child bounds carries that bound (`$SceStatic.bounded`), so that a value past it
//! fails as it does on the generated backends and is left out. A `namelist` name
//! cannot carry one, and a child that bounds a string it hands is refused by
//! name.
//!
//! A child named by `src` — a file, or a statechart of the standard library
//! (`sce:std/...`) — has no place in its parent's text, and the Interpreter loads
//! it at run time from beside the invoking document. So it is lowered as a
//! document of its own and written beside the invoking one under its stem
//! ([`lower_file_set`]), and the parent's `src` is rewritten to that name where
//! it says another (`src_edits`). The file is the one the parse read the child
//! from, `<child_name>.scxml` beside the parent — the document the `<param>`s
//! were typed against and the generated backends start — and a library child is
//! read from the library, its own imports resolving inside it. Its arguments are
//! lowered as an inline child's are, held to the same rules.
//!
//! # Hybrid invokes
//!
//! A hybrid `<invoke>` names the document it starts by a value (`srcexpr`)
//! among the documents it declares (`sce:candidates`), each a `sce-static`
//! document beside the invoking one. The Interpreter loads that document at run
//! time, so every candidate is lowered as a document of its own and written
//! beside the invoking one under its stem ([`lower_file_set`]), and the
//! `srcexpr` becomes the library's `candidate` call, which reduces the value to
//! its stem by the rule every engine reads from one table and answers that
//! file's name. A value that names none throws: the attribute cannot be
//! evaluated, `error.execution` is raised and nothing starts. The `<param>`s
//! and the `namelist` go to every candidate, each keeping the names it declares;
//! the Interpreter carries one expression in an attribute, so an argument the
//! candidates take as variables of different types or bounds is refused by
//! name (`site_edits`), as is a `namelist` name that lands in a string a
//! candidate bounds.
//!
//! # Host-run invokes and Mesh requests
//!
//! The Interpreter serves an `<invoke>` a host runs, and a Mesh request
//! (`type="sce:mesh-rpc"`), through the invoker its host registered on the
//! machine, as the generated engines do (docs/adr/0084, D4, D6 and D7). Its own
//! `<invoke>` evaluates the request, so the element stays as written and only
//! its expressions are lowered: each `<param>` and each `namelist` name as a
//! `<send>`'s are, and the `srcexpr` and `<content expr>` to the string each
//! computes. The envelope of a Mesh request (`_mesh_event`, the deadline) is
//! literal and travels as written. A model's generation is the one host-run
//! type refused: the build writes its request's `answer_schema` and the
//! machine's table of answer schemas, and the lowered document carries neither.
//!
//! # Algorithms
//!
//! An imported algorithm is read from beside the document and lowered to a
//! function installed by the `<data>` that installs the library, as
//! `$SceStatic.algorithms.<name>`; a call of it is a call of that. A failure —
//! a checked operation, a `<sce:require>` — is a throw, so the expression that
//! called it fails as an overflow of its own does.
//!
//! # Lists and records
//!
//! A list is an array and a record a plain object, and neither is changed in
//! place: a statement that changes one is an `<assign>` of the whole value,
//! written again (`$SceStatic.append`, `$SceStatic.set`). So a copy of the
//! machine's state taken earlier keeps what it saw, as the generated backends'
//! does, and a full list fails the way any assignment does. The `<data>` of a
//! list or a record, and the `<sce:append>` and `<sce:clear>` elements, are
//! replaced whole ([`StaticLowering::elements`]).
//!
//! # Maps and sets
//!
//! A map or a set (docs/adr/0108) is the array of its entries in its order,
//! the order their keys were first put or, where its type names the comparison
//! its keys are walked in (docs/adr/0207, D1), the order of that comparison,
//! each `[key, value]` of a map and the key itself of
//! a set: the form its saved state writes (D8), which the Interpreter's data
//! model carries whole as it carries a list. An object of any other kind, a
//! JavaScript `Map` among them, crosses into the data model as plain data, its
//! own members only, and an `<assign>` or a `<data>` would leave it empty. Two
//! keys are one key when their canonical texts are one text (the library's
//! `keyText`, handed the key's type by [`map_descriptor`]), and the library
//! finds a key through a JavaScript `Map` from that text to the entry's
//! position, kept beside the array and never in it. Like a list, the array is
//! never changed in place: `<sce:put>` and `<sce:remove>` are an `<assign>` of
//! the whole map, or a `<script>` that writes the map and the outcome together
//! ([`JsTarget::map_write`]), and a map taken whole into another is the array
//! itself. A `<foreach>` over one is the Interpreter's own over the array, its
//! item each entry, read in the body as the entry's value and key
//! ([`JsTarget::map_entry`]), and its `sce:key` taken off ([`map_loop_edits`]).
//! A put into a map whose type names its order hands the library the function
//! its comparison is installed as ([`put_descriptor`]), and the library puts
//! an absent key at the place a binary search under it finds (docs/adr/0207,
//! D5); the array is then in the order whatever reads it, so the walk, a
//! remove and a map taken whole are what they are for every map.
//!
//! An imported algorithm is lent a map whole (docs/adr/0108, D6): the array
//! itself where it only reads it, and, where it writes it in place, a holder
//! `{map, capacity}` the algorithm reads the array out of and leaves the one it
//! wrote in. A `<sce:call>` is a `<script>` that builds the holders, makes the
//! call, and then writes each variable from its holder and the answer into the
//! location, all once the call has returned ([`JsTarget::in_place_call`]).
//!
//! # An event's data
//!
//! An event's data reaches the Interpreter as untyped JSON, and a generated
//! machine reads it through the event's schema. So a read of a schema field is
//! a call of the library's `field`, which refuses what the generated lift of a
//! payload refuses — no data, a bare value, a missing field, a value of another
//! type or beyond its width — by throwing. Before any of that, the event's door
//! reads the whole delivery when the event is taken, as a generated machine
//! lifts it ([`door_records`]): a malformed delivery is refused whole and
//! `error.execution` taken once in its place (docs/adr/0086, section 4.2), so no
//! expression reads one.
//!
//! # A composed payload
//!
//! The data of an event whose schema holds a list, a record or an optional
//! value of either (docs/adr/0086) is read whole, by the library's `payload`
//! handed the descriptor of the schema's record, every bound at every depth in
//! it ([`JsTarget::reading_composed_payloads`], spelled by
//! [`crate::forge::composed_lowering::JsComposed`]), and a read at any depth is
//! that value and the fields, elements and lengths after it. A `<foreach>` over
//! a list the data or an enclosing loop's item holds walks that list, a list
//! taken whole into a list variable is the value itself, which nothing changes
//! in place, and a `<send>` carries a composed value by its name as the value
//! its `<param>` writes, a 64-bit integer as the text of its digits. The whole
//! data is read once, by the event's door when the event is taken
//! ([`composed_read_events`]): a delivery outside its type is refused whole and
//! `error.execution` taken in its place, as on the generated backends
//! (docs/adr/0086, section 4.2), and the value the door read is the one every
//! expression of the content reads, through the library's `taken`.
//!
//! # A union
//!
//! A value of `union:U` (docs/adr/0092) is the wire's own object, the tag's
//! key holding the declared name of the case's variant beside the case's
//! fields ([`JsComposed`]): a variable of one is built where it is declared, a
//! payload that holds one is read by the descriptor of its type, a member is
//! read by its own name where the narrowing admits it, a field of a case is
//! written by an `<assign>` of the whole variable with that field changed, a
//! `<sce:lift>` reads a text into one whole, and a statechart hands an
//! algorithm the very object the algorithm reads, with no adapter between.
//!
//! # A turn's sample
//!
//! An input the host provides and the turn's instant, `_x.now_ms` (docs/adr/0172,
//! D1 to D4), are read from the sample the Interpreter takes as each turn opens:
//! the global `$SceTurn` (`turn_sample!`), `{now_ms, inputs}`, which the machine
//! writes before anything of the turn runs, holding the reading of the clock every
//! delay of the turn is counted from and what its native action host answered for
//! each input, asked by the input's name. A document says it takes one by the names of its
//! inputs, [`TURN_INPUTS`], which the `<data>` that installs the library writes,
//! an empty list for a document that reads the instant alone; the Interpreter takes
//! no sample of a document that writes none. `_x.now_ms` reads the sample's
//! `now_ms`, and an input is read through the library's `input`, which holds what
//! the host answered to the input's type and fails for an input it answered no
//! value of. An input is no variable of the data model, so its `<data>` is taken
//! out of the lowered document ([`JsTarget::input_element`]).
//!
//! [`StaticLowering::sites`]: crate::forge::static_lowering::StaticLowering::sites
//! [`StaticLowering::elements`]: crate::forge::static_lowering::StaticLowering::elements

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::composed_lowering::JsComposed;
use crate::forge::error::{ForgeError, GenerateError, Located};
use crate::forge::expr::ExprTarget;
use crate::forge::model::{
    EntryField, EntryType, EnumModel, ForgeDocument, ForgeImport, ForgeKind, ParsedForge, SceType,
};
use crate::forge::static_js_algorithm;
use crate::forge::static_lowering::{
    lower, AppendedList, Callee, CalleeImport, InPlaceCall, LiftStatement, Lifted, LoweredElement,
    LoweredSite, MapEntry, MapOp, MapPathStep, MapWrite, NestedWalk, NestedWrite, PolicyAppend,
    RenderCall, ReturnedMap, StaticTarget, TurnSamplePlaces, WalkOpening,
};
use crate::forge::type_ctx::{StateArg, StaticCallee, StaticScope};
use crate::forge::types::InferredType;
use crate::model::{Action, Datamodel, SCXMLModel, Variable};
use crate::model::{DoneDataContent, HybridInvokeInfo, Invoke, ScxmlInvokeInfo};

/// The global of the script engine the library is bound to, so every lowered
/// expression reads `$SceStatic.<member>`.
///
/// ⚠ A global, not a `<data>` value: the Interpreter carries a data value
/// between its script engine and the machine as plain data, and an object
/// whose members are functions comes out of that with none of them
/// (`$SceStatic.U8.add` was "not a function", measured 2026-09-30). The
/// library is installed by the expression of a `<data>` instead, which writes
/// the global as it runs and leaves the `<data>` holding a flag.
pub(crate) const RUNTIME_GLOBAL: &str = "$SceStatic";

/// The objects of the language, and the predicate of the SCXML processor,
/// that the lowered text reads, each as the member of the library that holds
/// it as it stood when the library was installed.
///
/// A variable is a global of the script's scope under its id, and `Math`,
/// `String` or `Number` is an id a document may give: the generated backends
/// hold such a variable like any other. Read by its own name, the object
/// would be whatever the variable holds once it is initialised. The library
/// takes each object before any variable is (the `<data>` that installs it is
/// the document's first; `static_js/sce_static.js` takes them as the
/// parameters of the function it is), and the lowered text reads no object of
/// the language by another name than these (docs/adr/0213, D11).
pub(crate) const HELD_BIGINT: &str = "$SceStatic.BigInt";
pub(crate) const HELD_ERROR: &str = "$SceStatic.Error";
pub(crate) const HELD_IN: &str = "$SceStatic.In";
pub(crate) const HELD_MATH: &str = "$SceStatic.Math";
pub(crate) const HELD_NUMBER: &str = "$SceStatic.Number";
pub(crate) const HELD_STRING: &str = "$SceStatic.String";

/// The id of the `<data>` that installs the library — the document's first, so
/// it runs before any other `<data>` and before every expression. An id is an
/// XML name, which holds no `$`, so this one is of the shape a variable's id
/// is, and a document takes it as [`installer_id`] spells it.
pub(crate) const RUNTIME_DATA_ID: &str = "SceStaticInstalled";

/// The id the `<data>` that installs the library takes in `text`, a document:
/// [`RUNTIME_DATA_ID`], and `_` after it until `text` writes it nowhere. So it
/// is the id of no `<data>` the document declares and no name a statement of
/// the document binds, and a variable may be named as the installer is
/// (docs/adr/0213, D11).
fn installer_id(text: &str) -> String {
    let mut id = RUNTIME_DATA_ID.to_string();
    while text.contains(id.as_str()) {
        id.push('_');
    }
    id
}

/// The global the Interpreter writes a turn's sample into as each turn opens
/// (docs/adr/0172, D2 and D3): `{now_ms, inputs}`, the instant the turn opened at
/// and what the native action host answered for each input, by the input's name.
/// The engine spells it the same (`ActionExecutorImpl::openTurn`).
///
/// A literal of its own, so the two reads of its members below are spelled from it
/// where they are compiled, and nothing else in the generator spells the global.
macro_rules! turn_sample {
    () => {
        "$SceTurn"
    };
}

/// The global the `<data>` that installs the library writes the names of the
/// document's inputs into, which says that the document takes a turn's sample: an
/// empty list for a document that reads the instant alone. The Interpreter reads it
/// once, when the data model has been initialised
/// (`ActionExecutorImpl::readTurnSampleDeclaration`), and takes no sample of a
/// document that writes none.
pub(crate) const TURN_INPUTS: &str = "$SceTurnInputs";

/// What `_x.now_ms` reads ([`TurnSamplePlaces::instant`]): the instant of
/// `turn_sample!`.
const TURN_INSTANT_READ: &str = concat!(turn_sample!(), ".now_ms");

/// Where an input is read from ([`TurnSamplePlaces::inputs`]): what the host
/// answered, in `turn_sample!`, each input under its name.
const TURN_INPUTS_READ: &str = concat!(turn_sample!(), ".inputs");

/// What `_event.data` is read through: the Interpreter's own name for the data
/// of the event being processed. The expression lowerer spells a field of it
/// as a call of the library's `field` (`ExprTarget::Js`).
pub(crate) const PAYLOAD_ACCESSOR: &str = "_event.data";

/// The integer widths the library implements, and so the only ones an
/// operation may be checked at. A width outside this list has no
/// `$SceStatic.<I|U><bits>` to call — the lowering refuses it rather than write
/// a call that fails at run time.
pub(crate) const INTEGER_WIDTHS: [u8; 4] = [8, 16, 32, 64];

/// The data model the lowered document declares, and the name its lowering
/// refuses what it does not lower yet by.
pub(crate) const LOWERED_DATAMODEL: &str = "ecmascript";

/// The names the `<script>` a `<sce:call>` lowers to binds
/// ([`JsTarget::in_place_call`]): the object that holds each map the call
/// lends to be written, by the placeholder its argument took, and what the
/// call answered. `$` is no character of an XML name, which a variable's id
/// is, so neither hides a variable the call's arguments read or the statement
/// writes.
const LENT_MAPS: &str = "$sceLent";
const CALLED_VALUE: &str = "$sceCalled";

/// The library's source as it is kept in the tree, formatted to be read.
const RUNTIME_SOURCE: &str = include_str!("static_js/sce_static.js");

/// `source` without its `/* … */` comments.
fn without_block_comments(source: &str) -> String {
    let mut code = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(open) = rest.find("/*") {
        code.push_str(&rest[..open]);
        let close = rest[open..]
            .find("*/")
            .expect("sce_static.js holds an unterminated comment");
        rest = &rest[open + close + 2..];
    }
    code.push_str(rest);
    code
}

/// The expression of the `<data>` that installs the library: its comments
/// dropped — they explain the source, and would ship inside every lowered
/// document — and then every line trimmed and the lines joined by a single
/// space, so the attribute that carries it reads the same to every XML parser
/// however it normalises a line break. It binds the library to
/// [`RUNTIME_GLOBAL`] and gives the `<data>` a value that survives the
/// Interpreter's script boundary.
///
/// A line comment would swallow the rest of that one line, so the source holds
/// none (`the_library_survives_being_put_on_one_line` holds it to that).
///
/// The algorithms the document calls are installed beside the library, each as
/// `$SceStatic.algorithms.<symbol>`: they are written in the same attribute, so
/// the function a guard calls exists before the first guard is evaluated.
pub(crate) fn runtime_expression(algorithms: &[LoweredAlgorithm]) -> String {
    installation_expression(algorithms, &[], None)
}

/// [`runtime_expression`] with the door of each event in `doors` installed
/// after the algorithms: `$SceStatic.door(<event>, <record>)`, which the
/// Interpreter asks when it takes an event, before it selects a transition, and
/// on whose refusal it takes an `error.execution` in the delivery's place
/// (docs/adr/0086, sections 4.2 and 4.4). A document that takes a turn's sample
/// declares the names of its inputs last, `turn_inputs`, as [`TURN_INPUTS`]
/// (docs/adr/0172, D2 and D3).
fn installation_expression(
    algorithms: &[LoweredAlgorithm],
    doors: &[DoorRecord],
    turn_inputs: Option<&[String]>,
) -> String {
    let library = without_block_comments(RUNTIME_SOURCE)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let installed: String = algorithms
        .iter()
        .map(|a| {
            format!(
                " {RUNTIME_GLOBAL}.algorithms.{} = {};",
                a.symbol, a.function
            )
        })
        .collect();
    let doors: String = doors
        .iter()
        .map(|door| {
            format!(
                " {RUNTIME_GLOBAL}.door({}, {}{});",
                serde_json::Value::String(door.event.clone()),
                door.record,
                if door.composed { ", true" } else { "" }
            )
        })
        .collect();
    let turn = turn_inputs
        .map(|inputs| {
            let names: Vec<String> = inputs
                .iter()
                .map(|name| serde_json::Value::String(name.clone()).to_string())
                .collect();
            format!(" globalThis.{TURN_INPUTS} = [{}];", names.join(", "))
        })
        .unwrap_or_default();
    format!(
        "(function () {{ globalThis.{RUNTIME_GLOBAL} = {library};{installed}{doors}{turn} return true; }})()"
    )
}

/// The door of one event whose payload the document reads (docs/adr/0086,
/// section 4.4): the event, and the record its schema declares as the library's
/// `field` takes a type, `{record: {...}}` with the defaults of the fields a
/// later revision added beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DoorRecord {
    event: String,
    record: String,
    /// Whether the schema holds a composed value: the door then reads the data
    /// whole and keeps the value it read for the content
    /// ([`JsTarget::reading_composed_payloads`]).
    composed: bool,
}

/// The door of each event of `payload_events`, the events whose payload an
/// expression of `model` reads: what a generated machine lifts when it takes
/// the event. `composed` holds the descriptor of each event whose schema holds
/// a composed value ([`JsTarget::reading_composed_payloads`]); every other
/// event's record is spelled from its schema of entries.
fn door_records(
    model: &SCXMLModel,
    payload_events: &std::collections::BTreeSet<String>,
    composed: &BTreeMap<String, String>,
) -> Result<Vec<DoorRecord>, GenerateError> {
    let schemas = model.entry_event_schemas();
    let enums = model.held_enums();
    let mut doors = Vec::new();
    for event in payload_events {
        if let Some(descriptor) = composed.get(event) {
            doors.push(DoorRecord {
                event: event.clone(),
                record: descriptor.clone(),
                composed: true,
            });
            continue;
        }
        let Some(schema) = schemas.get(event) else {
            continue;
        };
        let mut fields = Vec::with_capacity(schema.fields.len());
        for field in &schema.fields {
            let present = field.sce_type.present_type();
            let variants: Vec<&str> = match present {
                SceType::Enum(reference) => enums
                    .get(&reference.alias)
                    .ok_or_else(|| {
                        GenerateError::unsupported(format!(
                            "the payload of `{event}` names the enum `{}`, which the statechart \
                             holds no document of",
                            reference.alias
                        ))
                    })?
                    .variants
                    .iter()
                    .map(|v| v.name.as_str())
                    .collect(),
                _ => Vec::new(),
            };
            let kind = bounded_field_kind(present, field.max_size, &variants).ok_or_else(|| {
                GenerateError::unsupported(format!(
                    "the payload field `{}` of `{event}` is of a type the library has no reader for",
                    field.id
                ))
            })?;
            let declared = match &field.sce_type {
                EntryType::Scalar(_) => kind,
                EntryType::Optional { .. } => format!("{{optional: {kind}}}"),
            };
            fields.push(format!("'{}': {declared}", field.id));
        }
        let defaults = crate::forge::schema_revision::defaults_wire(schema)
            .map(|json| format!(", defaults: {json}"))
            .unwrap_or_default();
        doors.push(DoorRecord {
            event: event.clone(),
            record: format!("{{record: {{{}}}{defaults}}}", fields.join(", ")),
            composed: false,
        });
    }
    Ok(doors)
}

/// An algorithm the document calls, as the function it becomes
/// ([`crate::forge::static_js_algorithm`]) and the name it is installed under.
#[derive(Debug, Clone)]
pub(crate) struct LoweredAlgorithm {
    pub(crate) symbol: String,
    pub(crate) function: String,
}

/// The Interpreter's script engine, as a target of the `sce-static` walk.
///
/// A variable is a global of the script engine under its own id, and `In` is
/// the Interpreter's own predicate, so both are spelled as the author wrote
/// them. It has no statements of its own: executable content stays the
/// document's, and only the expressions in it are replaced
/// ([`StaticLowering::sites`]). So the methods that spell a statement answer
/// nothing, and the ones for a construct [`Self::unsupported`] refuses are
/// never asked.
///
/// It is built with the algorithms the document calls, already lowered: a call
/// of one it has none for is refused by the walk, where the document is read,
/// and never left as a name the script engine does not define.
///
/// [`StaticLowering::sites`]: crate::forge::static_lowering::StaticLowering::sites
pub struct JsTarget {
    /// Each imported algorithm's document name, and the symbol it is installed
    /// under.
    algorithms: BTreeMap<String, String>,
    /// Each imported algorithm's alias, and the symbol it is installed under:
    /// what the order of a map's type names its comparison by (docs/adr/0207,
    /// D1), which a put into the map hands the library ([`Self::comparison`]).
    comparisons: BTreeMap<String, String>,
    /// Each event whose schema holds a composed value, and the descriptor of
    /// its schema's record, `{record: {...}}` with its defaults, which its door
    /// reads the whole data by ([`Self::reading_composed_payloads`]).
    payloads: BTreeMap<String, String>,
    /// How the document names an element of the SCXML namespace, which every
    /// element this target writes is named by ([`ScxmlElements`]).
    elements: ScxmlElements,
}

/// How a document names an element of the SCXML namespace: under the prefix
/// its root element binds to the namespace, or with no prefix where the
/// namespace is the default one. Every element the lowering writes into the
/// document (a `<data>`, an `<assign>`, a `<script>`) takes its name from here,
/// so it stands in the SCXML namespace whatever prefix the author chose, and an
/// engine reads it as the executable content it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ScxmlElements {
    /// The prefix, `None` where the namespace is the default one.
    prefix: Option<String>,
}

impl ScxmlElements {
    /// How `document` names an element of the SCXML namespace, read from the
    /// namespaces its root element declares.
    fn of(document: &roxmltree::Document<'_>) -> Self {
        let root = document.root_element();
        let prefix = if root.default_namespace() == Some(SCXML_NAMESPACE) {
            None
        } else {
            root.lookup_prefix(SCXML_NAMESPACE).map(str::to_string)
        };
        Self { prefix }
    }

    /// The name the element `local` of the SCXML namespace is written by.
    fn name(&self, local: &str) -> String {
        match &self.prefix {
            Some(prefix) => format!("{prefix}:{local}"),
            None => local.to_string(),
        }
    }
}

impl JsTarget {
    fn new(algorithms: BTreeMap<String, String>) -> Self {
        Self {
            algorithms,
            comparisons: BTreeMap::new(),
            payloads: BTreeMap::new(),
            elements: ScxmlElements::default(),
        }
    }

    /// This target, naming the comparison of a map's order by the symbol
    /// `comparisons` gives its alias (docs/adr/0207, D1).
    fn ordering_by(mut self, comparisons: BTreeMap<String, String>) -> Self {
        self.comparisons = comparisons;
        self
    }

    /// The function the algorithm imported as `alias` is installed as, which
    /// a put into a map whose order names it hands the library; `None` for an
    /// alias no installed algorithm goes by.
    fn comparison(&self, alias: &str) -> Option<String> {
        self.comparisons
            .get(alias)
            .map(|symbol| format!("{RUNTIME_GLOBAL}.algorithms.{symbol}"))
    }

    /// This target, writing each element it writes by the name `elements`
    /// gives it.
    fn writing_elements(mut self, elements: ScxmlElements) -> Self {
        self.elements = elements;
        self
    }

    /// This target, reading the data of each event of `model` whose schema
    /// holds a composed value (docs/adr/0086, section 6) whole, by the
    /// descriptor of the schema's record that the walk of its type spells
    /// ([`JsComposed`]): every field read at once, each bound held at every
    /// depth. The door of the event reads it so when the event is taken, before
    /// any transition is selected, refuses a delivery outside its type whole
    /// (docs/adr/0086, section 4.2), and keeps the value it read, which every
    /// expression reads through the library's `taken` ([`Self::payload_accessor`]):
    /// one walk for each delivery, as a generated machine lifts its payload
    /// once. A read is then that value and the fields, elements and lengths
    /// after it.
    ///
    /// An event whose read the walk cannot spell (its record no import of the
    /// statechart's) is left out, so its data is `_event.data` as the engine
    /// holds it, and the walk refuses a read of it by name where it declares
    /// what the payload holds, as it refuses one on every backend.
    fn reading_composed_payloads(mut self, model: &SCXMLModel) -> Self {
        use crate::forge::composed_lowering as composed;
        let entries = model.entry_event_schemas();
        let records = composed::StatechartRecords::of(model);
        // An enum is held by the names its variants declare, which is what its
        // reader reads.
        let enums: BTreeMap<String, composed::MachineEnum> = model
            .held_enums()
            .iter()
            .filter_map(|(alias, held)| {
                Some((
                    alias.clone(),
                    composed::MachineEnum {
                        alias: alias.clone(),
                        ty: self.enum_type("", alias)?,
                        variants: held
                            .variants
                            .iter()
                            .map(|v| (v.name.clone(), v.name.clone()))
                            .collect(),
                    },
                ))
            })
            .collect();
        for (event, schema) in &model.imported_event_schemas {
            if entries.contains_key(event) {
                continue;
            }
            let Some(alias) = model
                .imported_records
                .iter()
                .find(|(_, held)| held.name == schema.name)
                .map(|(alias, _)| alias.clone())
            else {
                continue;
            };
            let read = composed::reader(
                &crate::forge::value_type::ValueType::Record { alias },
                None,
                &records,
                &enums,
                &JsComposed,
                PAYLOAD_ACCESSOR,
            );
            if let Ok(descriptor) = read {
                self.payloads.insert(event.clone(), descriptor);
            }
        }
        self
    }

    /// The `<assign>` of `location` to the expression `expr`, as the element.
    fn assign_element(&self, location: &str, expr: &str) -> String {
        format!(
            "<{} location=\"{}\" expr=\"{}\"/>",
            self.elements.name("assign"),
            xml_attribute_value(location),
            xml_attribute_value(expr)
        )
    }

    /// The `<script>` that runs `code`, as the element.
    fn script_element(&self, code: &str) -> String {
        let script = self.elements.name("script");
        format!("<{script}>{}</{script}>", xml_attribute_value(code))
    }

    /// The value the variable `root` takes when the place at the end of
    /// `path` takes what `change` makes of it (docs/adr/0108, D12 rule 2):
    /// each key a call of the library's `mapUpdate`, which fails a key that is
    /// absent (rule 3), and each field the record written again with that field
    /// changed (`set`). No array is changed in place, so the path is copied to
    /// the root, and a level that fails leaves every level as it was. `change`
    /// is handed the place as the step before reaches it. `None` for a key whose
    /// map the scope does not resolve.
    fn written_through(
        root: &str,
        path: &[MapPathStep<'_>],
        types: Option<&crate::forge::value_type::TypeScope>,
        change: &dyn Fn(&str) -> String,
    ) -> Option<String> {
        fn step(
            at: &str,
            path: &[MapPathStep<'_>],
            depth: usize,
            types: Option<&crate::forge::value_type::TypeScope>,
            change: &dyn Fn(&str) -> String,
        ) -> Option<String> {
            match path.split_first() {
                None => Some(change(at)),
                Some((MapPathStep::Key { map, key, .. }, rest)) => {
                    let descriptor = map_descriptor(map, types)?;
                    let inner = format!("$sceAt{depth}");
                    let body = step(&inner, rest, depth + 1, types, change)?;
                    Some(format!(
                        "{RUNTIME_GLOBAL}.mapUpdate({at}, {descriptor}, {key}, function ({inner}) \
                         {{ return {body}; }})"
                    ))
                }
                Some((MapPathStep::Field(field), rest)) => {
                    let body = step(&format!("{at}.{field}"), rest, depth, types, change)?;
                    Some(format!("{RUNTIME_GLOBAL}.set({at}, '{field}', {body})"))
                }
            }
        }
        step(root, path, 0, types, change)
    }
}

/// The type the library's `field` holds an enum field to: the array of the
/// names its variants declare. An enum a composed value holds at any depth is
/// read by the same array ([`JsComposed`]).
pub(crate) fn variant_list(variants: &[&str]) -> String {
    let names: Vec<String> = variants.iter().map(|name| format!("'{name}'")).collect();
    format!("[{}]", names.join(", "))
}

/// The type the library reads a map or a set of by (docs/adr/0108, D10):
/// `{key: K}` for a map and `{key: K, set: true}` for a set, `K` the key's
/// type as [`key_descriptor`] writes it. `map` is the place of the map, read
/// where the expression or the statement stands
/// ([`crate::forge::types::TypeCtx::value_of`]), and `base` the scope the
/// statechart names its types in, in which a record key's fields are read.
/// `None` for a place that holds no map or set, and for a key the scope does
/// not resolve.
///
/// It names no order: a read, a replace and a remove find their key by its
/// text and call no comparison (docs/adr/0207, D4). A put is handed
/// [`put_descriptor`].
pub(crate) fn map_descriptor(
    map: &crate::forge::value_path::Place,
    base: Option<&crate::forge::value_type::TypeScope>,
) -> Option<String> {
    keyed_descriptor(map, base, None)
}

/// [`map_descriptor`] as a `<sce:put>` hands it to the library
/// (docs/adr/0207, D5): for a map or a set whose type names the comparison
/// its keys are walked in, the descriptor names the function of that
/// comparison after the key, `order: <function>`, under which the library
/// finds the place of an absent key by a binary search; for every other map
/// it is [`map_descriptor`]'s. `comparison` answers the function the alias an
/// order names is installed as. `None` where [`map_descriptor`] answers none,
/// and for an order whose alias `comparison` does not resolve.
pub(crate) fn put_descriptor(
    map: &crate::forge::value_path::Place,
    base: Option<&crate::forge::value_type::TypeScope>,
    comparison: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let order = map
        .ty
        .map_order()
        .and_then(crate::forge::value_type::MapOrder::comparison);
    let function = match order {
        Some(alias) => Some(comparison(alias)?),
        None => None,
    };
    keyed_descriptor(map, base, function.as_deref())
}

/// The descriptor of the map or the set at `map`: its key, `set: true` for a
/// set, and `order`, the function of its comparison, where one is handed.
fn keyed_descriptor(
    map: &crate::forge::value_path::Place,
    base: Option<&crate::forge::value_type::TypeScope>,
    order: Option<&str>,
) -> Option<String> {
    let key = map.map_key()?;
    let scope = match base {
        Some(base) => Some(crate::forge::value_path::scope_at(base, &key.scope)?),
        None => None,
    };
    let key = key_descriptor(&key.ty, scope)?;
    let set = if map.is_set() { ", set: true" } else { "" };
    let order = order
        .map(|function| format!(", order: {function}"))
        .unwrap_or_default();
    Some(format!("{{key: {key}{set}{order}}}"))
}

/// The type of a key as the library's `keyText` reads it (docs/adr/0108, D1):
/// the kind of the key wherever the kind decides its canonical text, so every
/// fixed-width integer is `'integer'` (its text is its decimal digits, whatever
/// its width), and `'bool'`, `'enum'`, `'string'` and `'bytes'` the others; a
/// record key is `{record: [[field, K], ...]}`, its fields in the order its
/// schema declares them, each read in the scope of the record's own document.
/// `None` for a type that is no key, and for a record `scope` does not hold.
pub(crate) fn key_descriptor(
    key: &crate::forge::value_type::ValueType,
    scope: Option<&crate::forge::value_type::TypeScope>,
) -> Option<String> {
    use crate::forge::value_type::ValueType;
    match key {
        ValueType::Scalar(scalar) => match scalar {
            SceType::Uint8
            | SceType::Uint16
            | SceType::Uint32
            | SceType::Uint64
            | SceType::Int8
            | SceType::Int16
            | SceType::Int32
            | SceType::Int64 => Some("'integer'".to_string()),
            SceType::Bool => Some("'bool'".to_string()),
            SceType::Enum(_) => Some("'enum'".to_string()),
            SceType::Float32 | SceType::Float64 | SceType::String | SceType::Bytes => None,
        },
        ValueType::Text { .. } | ValueType::Regexp { .. } => Some("'string'".to_string()),
        ValueType::Bytes { .. } => Some("'bytes'".to_string()),
        ValueType::Record { alias } => {
            let record = scope?.records.get(alias)?;
            let fields = record
                .fields
                .iter()
                .map(|(id, ty)| {
                    key_descriptor(ty, Some(&record.scope)).map(|field| {
                        format!(
                            "[{}, {field}]",
                            crate::filters::ecmascript_string_literal(id)
                        )
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(format!("{{record: [{}]}}", fields.join(", ")))
        }
        ValueType::Optional { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => None,
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// The type the library's `field` holds a field whose present value is of `ty`
/// to: the names of its variants for an enum, `variants`, and the type's own
/// name otherwise. `None` for a type `field` has no reader for.
fn field_kind(ty: &SceType, variants: &[&str]) -> Option<String> {
    Some(match ty {
        SceType::Enum(_) => variant_list(variants),
        ty => format!("'{}'", InferredType::from_sce_type(ty).declared_spelling()?),
    })
}

/// The type the library's `input` holds the input `var` to ([`field_kind`]): an
/// enum's by the names its variants declare in `scope`, the scope the statechart
/// names its types in, and every other type by its name. An input is of a
/// fixed-width integer, `bool` or an enum (`validation/input-type`, docs/adr/0172,
/// D1), each of which the library reads; an enum `scope` does not hold is held to
/// no variant, so every answer of the host is refused rather than taken unread.
fn input_kind(var: &Variable, scope: &crate::forge::value_type::TypeScope) -> String {
    let ty = var
        .value_type
        .as_ref()
        .and_then(crate::forge::model::AlgorithmValueType::scalar)
        .expect("an input is of a scalar type (validation/input-type)");
    let variants: Vec<&str> = match ty {
        SceType::Enum(reference) => scope
            .enums
            .get(&reference.alias)
            .map(|declared| {
                declared
                    .variants
                    .iter()
                    .map(|variant| variant.name.as_str())
                    .collect()
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    field_kind(ty, &variants)
        .expect("an input is of a type the library reads (validation/input-type)")
}

/// [`field_kind`] of a field of an event schema whose present value is of `ty`
/// and whose bound, for a text or a byte string, is `max`: the text and the byte
/// string written with their bound (`{string: 8}`, `{bytes: 4}`), which the
/// library holds wherever the field is read, the top level of a payload included
/// (docs/adr/0086, section 4.4). A text or byte string with no bound, which no
/// event schema declares, is named by its type alone.
fn bounded_field_kind(ty: &SceType, max: Option<u32>, variants: &[&str]) -> Option<String> {
    Some(match (ty, max) {
        (SceType::String, Some(bound)) => format!("{{string: {bound}}}"),
        (SceType::Bytes, Some(bound)) => format!("{{bytes: {bound}}}"),
        (ty, _) => field_kind(ty, variants)?,
    })
}

/// The name the function handed to the library's `mapPresent` binds a present
/// value to. `$` is no character of a variable's id ([`LENT_MAPS`]), so it
/// hides no variable the function reads, as every name this lowering binds in
/// the script's scope hides none (docs/adr/0213, D11).
const PRESENT_NAME: &str = "$scePresent";

/// `value`, an optional value, with `map` applied to its present value and
/// `null` kept (docs/adr/0055): the library's `mapPresent`, or `value` itself
/// where `map` changes nothing.
pub(crate) fn map_present(value: &str, map: &dyn Fn(&str) -> String) -> String {
    let mapped = map(PRESENT_NAME);
    if mapped == PRESENT_NAME {
        return value.to_string();
    }
    format!(
        "{RUNTIME_GLOBAL}.mapPresent({value}, function ({PRESENT_NAME}) {{ return {mapped}; }})"
    )
}

/// `value` without the library's `out` the expression lowering wrapped it in
/// ([`crate::forge::expr`]): `out` refuses a BigInt the data model cannot hold,
/// and a value that leaves for the wire leaves as the text of its digits, which
/// it can.
fn without_out(value: &str) -> &str {
    value
        .strip_prefix(RUNTIME_GLOBAL)
        .and_then(|rest| rest.strip_prefix(".out("))
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(value)
}

/// The functions the Interpreter lowers `<alias>.toNumber` and `<alias>.fromNumber`
/// to, as `(to_number, from_number)`, for the enum whose `variants` are each a
/// declared name and the number it declares: the library's `number` and
/// `variant`, bound to the enum's table. A value of an enum is its declared name
/// here, so the two read the table one way and the other, and `variant` throws
/// `out-of-range` for a number no variant declares, which the Interpreter answers
/// as any failed operation. A number beyond what a Number holds exactly is a
/// BigInt, which a variable of the machine refuses as `unrepresentable`.
pub(crate) fn enum_number_symbols(variants: &[(String, i128)]) -> (String, String) {
    const SAFE: i128 = 9_007_199_254_740_991;
    let number = |value: i128| {
        if (-SAFE..=SAFE).contains(&value) {
            value.to_string()
        } else {
            format!("{value}n")
        }
    };
    let numbers: Vec<String> = variants
        .iter()
        .map(|(name, value)| format!("'{name}': {}", number(*value)))
        .collect();
    let names: Vec<String> = variants
        .iter()
        .map(|(name, value)| format!("'{value}': '{name}'"))
        .collect();
    (
        format!(
            "{RUNTIME_GLOBAL}.number.bind(null, {{{}}})",
            numbers.join(", ")
        ),
        format!(
            "{RUNTIME_GLOBAL}.variant.bind(null, {{{}}})",
            names.join(", ")
        ),
    )
}

impl StaticTarget for JsTarget {
    fn name(&self) -> &'static str {
        LOWERED_DATAMODEL
    }
    // docs/adr/0172, D2 and D3: the Interpreter writes the turn's sample as each turn
    // opens, the instant and what the host answered for each input
    // (`turn_sample!`).
    fn turn_sample(&self) -> TurnSamplePlaces {
        TurnSamplePlaces {
            instant: TURN_INSTANT_READ,
            inputs: TURN_INPUTS_READ,
        }
    }
    // The script engine holds what the host answered and no type, so a read of an
    // input holds the answer to the input's type through the library's `input`,
    // which fails for an input the host answered no value of (docs/adr/0172, D4).
    fn input_read(
        &self,
        inputs: &str,
        var: &Variable,
        scope: &crate::forge::value_type::TypeScope,
    ) -> String {
        format!(
            "{RUNTIME_GLOBAL}.input({inputs}, '{}', {})",
            var.id,
            input_kind(var, scope)
        )
    }
    // An input is no variable of the data model: its `<data>` goes, and the
    // `<data>` that installs the library declares it to the Interpreter instead
    // ([`TURN_INPUTS`]).
    fn input_element(&self, _id: &str) -> Option<String> {
        Some(String::new())
    }
    // The Interpreter performs `<sce:action>` through the host installed on the
    // machine (`INativeActionHost`), with the arguments its engine computes.
    fn lowers_host_action_arguments(&self) -> bool {
        true
    }
    // The payload is the engine's `_event.data`, read as the JSON it arrived
    // as, and an enum value is the variant's declared name there as it is in
    // the data model: the field needs no type of its own.
    fn payload_enum_fields(&self) -> bool {
        true
    }
    fn payload_enum_read(&self, accessor: &str, field: &str, variants: &[&str]) -> Option<String> {
        Some(format!(
            "{RUNTIME_GLOBAL}.field({accessor}, '{field}', {})",
            variant_list(variants)
        ))
    }
    // The script engine reads the payload a field at a time, so the default a
    // delivery that lacks a field takes is handed to the read of that field:
    // the library's `field` reads it where the data names no such field, and
    // holds it to the type as a delivered value, as the generated lifts do.
    fn payload_revised_read(
        &self,
        accessor: &str,
        field: &EntryField,
        variants: &[&str],
        default: &str,
    ) -> Option<String> {
        // An optional field is read by `payload_optional_read`, its default
        // included (docs/adr/0055), so the field here holds a present value.
        let kind = bounded_field_kind(field.sce_type.present_type(), field.max_size, variants)?;
        Some(format!(
            "{RUNTIME_GLOBAL}.field({accessor}, '{}', {kind}, {default})",
            field.id
        ))
    }
    // The payload is read where an expression reads a field of it, so a text or
    // a byte string is held to its bound there, by the library's `field` with the
    // type written with its bound (docs/adr/0086, section 4.4).
    fn payload_bounded_read(&self, accessor: &str, field: &EntryField) -> Option<String> {
        let ty = field.sce_type.scalar()?;
        if !matches!(ty, SceType::String | SceType::Bytes) {
            return None;
        }
        let kind = bounded_field_kind(ty, Some(field.max_size?), &[])?;
        Some(format!(
            "{RUNTIME_GLOBAL}.field({accessor}, '{}', {kind})",
            field.id
        ))
    }
    // An optional field is read through `field` with its type written
    // `{optional: T}` (docs/adr/0055, section 4): a delivered `null` is absent, a
    // delivered value is held to `T`, and a delivery that lacks the key is
    // refused, since every field of the first revision is carried. A field a
    // later revision added is handed its default as the fourth argument, `null`
    // when it declares none, which the library reads absent where the data
    // names no such field.
    fn payload_optional_read(
        &self,
        accessor: &str,
        field: &EntryField,
        variants: &[&str],
    ) -> Option<String> {
        let kind = bounded_field_kind(field.sce_type.optional_elem()?, field.max_size, variants)?;
        let default = field
            .since
            .and_then(|_| crate::forge::schema_revision::default_wire(field))
            .map(|default| format!(", {default}"))
            .unwrap_or_default();
        Some(format!(
            "{RUNTIME_GLOBAL}.field({accessor}, '{}', {{optional: {kind}}}{default})",
            field.id
        ))
    }
    // An optional value is `null` where it is absent and the value itself where
    // it is present (docs/adr/0055, section 5): the data model holds no types,
    // so the type is named only where a refusal or a declaration reads it, and a
    // present value is lifted as it is.
    fn optional_type(&self, present: &str) -> Option<String> {
        Some(format!("optional<{present}>"))
    }
    fn optional_none(&self, _present: &str) -> Option<String> {
        Some("null".to_string())
    }
    fn optional_some(&self, _present: &str, value: &str) -> Option<String> {
        Some(value.to_string())
    }
    // The present value is handed to a function the library calls only where it
    // is present; what that function throws is the statement's failure.
    fn optional_map(
        &self,
        value: &str,
        _present: &str,
        map: &dyn Fn(&str) -> crate::forge::expr::Receiving,
    ) -> Option<String> {
        Some(map_present(value, &|v| map(v).text))
    }
    // `null` crosses as JSON `null`, and a present value as its own wire value
    // (a 64-bit integer as the text of its digits): the value leaves the
    // expressions as that, so the `out` that refuses a BigInt the data model
    // cannot hold is not asked, as for a present 64-bit integer.
    fn wire_optional(
        &self,
        value: &str,
        _present: &str,
        wire: &dyn Fn(&str) -> crate::forge::expr::Receiving,
    ) -> Option<String> {
        Some(map_present(without_out(value), &|v| wire(v).text))
    }
    // A template has no unit here: the library's one `render` is handed the
    // template's parts where the statement stands (docs/adr/0087, section 3.1,
    // item 7), so there is nothing to bring into scope.
    fn text_template(&self, _document: &str) -> Option<Callee> {
        Some(Callee {
            call: String::new(),
            import: CalleeImport::InScope,
        })
    }
    // The template's text as the library's parts, in order: a literal part as
    // the string it is, a trusted text and an enum's name (which a variant
    // lowers to here) as the value, an integer as its decimal digits, and an
    // untrusted text as `{fenced: value}`, which the library puts between the
    // markers with every marker removed.
    fn render_call(&self, render: &RenderCall<'_>) -> Option<String> {
        use crate::forge::model::{HoleKind, HoleTrust, TemplatePart};
        let mut parts = Vec::with_capacity(render.template.parts.len());
        for part in &render.template.parts {
            parts.push(match part {
                TemplatePart::Literal(text) => crate::filters::ecmascript_string_literal(text),
                TemplatePart::Put(id) => {
                    let at = render.template.holes.iter().position(|h| h.id == *id)?;
                    let value = &render.args.get(at)?.value;
                    match render.template.holes[at].kind {
                        HoleKind::Text {
                            trust: HoleTrust::Untrusted,
                            ..
                        } => format!("{{fenced: {value}}}"),
                        HoleKind::Integer(_) => format!("{HELD_STRING}({value})"),
                        HoleKind::Text { .. } | HoleKind::Enum(_) => value.clone(),
                    }
                }
            });
        }
        let (open, close) = render.template.fence.as_ref().map_or_else(
            || ("''".to_string(), "''".to_string()),
            |f| {
                (
                    crate::filters::ecmascript_string_literal(&f.open),
                    crate::filters::ecmascript_string_literal(&f.close),
                )
            },
        );
        Some(format!(
            "{RUNTIME_GLOBAL}.render([{}], {open}, {close})",
            parts.join(", ")
        ))
    }
    // The element that replaces the `<sce:render>`: an `<assign>` of the
    // variable to the rendering, held to its bound as any string is. A hole that
    // throws is answered as any assignment that fails is: nothing is written,
    // `error.execution` is raised, and the block ends (§scxml-4.9).
    fn render_element(&self, location: &str, value: &str) -> Option<String> {
        Some(self.assign_element(location, value))
    }
    // Only an algorithm is lowered to a function the document carries; a call of
    // another kind is refused by name before the walk ([`lowered_algorithms`]).
    fn callee(&self, callee: &StaticCallee) -> Option<Callee> {
        if !callee.kind.is_algorithm() {
            return None;
        }
        let symbol = self.algorithms.get(&callee.document_name)?;
        Some(Callee {
            call: format!("{RUNTIME_GLOBAL}.algorithms.{symbol}"),
            // The function travels in the document, so there is nothing to
            // import.
            import: CalleeImport::InScope,
        })
    }
    // The Interpreter's records are plain objects of their schema's fields and its
    // lists arrays, which is what the algorithm lowered to ecmascript takes and
    // returns: a call hands it the value the datamodel holds, and needs no adapter.
    // An algorithm only reads what it is handed, so nothing of the machine's state is
    // reached except through what the call returns.
    fn lowers_state_calls(&self) -> bool {
        true
    }
    fn has_state_adapters(&self) -> bool {
        false
    }
    // A map or a set is the array of its entries, never changed in place, so a
    // map lent to be read is that array, as a list is (docs/adr/0108, D6 item
    // 1). One lent to be written in place is the holder `JsTarget::in_place_call`
    // builds for it, under the placeholder its argument took: the algorithm
    // reads the array out of it and leaves the one it wrote there
    // ([`crate::forge::static_js_algorithm`]), which the statement writes back
    // into the variable once the call has returned.
    fn state_argument(&self, _machine: &str, arg: &StateArg, held: &str) -> String {
        if arg.slot.written_in_place() {
            format!("{LENT_MAPS}.{}", arg.placeholder)
        } else {
            held.to_string()
        }
    }
    // The Interpreter lends a map to an algorithm it lowers, the array or its
    // holder (docs/adr/0108, D10).
    fn lends_maps(&self) -> bool {
        true
    }
    // ... and one walked in the order of a comparison, the array in that
    // order, which the algorithm's own puts keep by the function its own
    // import of the comparison is installed as (docs/adr/0207, D6).
    fn lends_ordered_maps(&self) -> bool {
        true
    }
    // The element that replaces the `<sce:call>` (docs/adr/0108, D6 item 2): a
    // `<script>` that builds the holder of each map the call writes in place,
    // `{map, capacity}` under its placeholder, makes the call, and then writes
    // each variable from its holder and the answer into the location, in that
    // order and only once the call has returned. A call that throws (an
    // argument that cannot be computed) leaves the script before it writes
    // anything, which the Interpreter answers as it does any script that
    // fails: `error.execution` is raised and the block ends (§scxml-4.9).
    fn in_place_call(&self, call: &InPlaceCall<'_>) -> Option<String> {
        let holders: Vec<String> = call
            .lent
            .iter()
            .map(|lent| {
                format!(
                    "{}: {{map: {}, capacity: {}}}",
                    lent.placeholder, lent.map, lent.capacity
                )
            })
            .collect();
        let mut writes: Vec<String> = call
            .lent
            .iter()
            .map(|lent| format!("{} = {LENT_MAPS}.{}.map;", lent.map, lent.placeholder))
            .collect();
        if let Some(store) = &call.store {
            writes.push(format!("{} = {CALLED_VALUE};", store.location));
        }
        Some(self.script_element(&format!(
            "(function ({LENT_MAPS}) {{ var {CALLED_VALUE} = {}; {} }})({{{}}});",
            call.call,
            writes.join(" "),
            holders.join(", ")
        )))
    }
    fn state_adapter_name(&self, _machine: &str, callee: &StaticCallee, _coded: &str) -> String {
        self.callee(callee)
            .expect("an algorithm the document imports travels in it")
            .call
    }
    fn state_list_within(&self, _adapter: &str, value: &str, capacity: u32) -> String {
        format!("{RUNTIME_GLOBAL}.within({value}, {capacity})")
    }
    fn unsupported(&self, model: &SCXMLModel, _scope: &StaticScope) -> Option<String> {
        if !model.global_scripts.is_empty() {
            return Some("a top-level <script>".to_string());
        }
        // docs/adr/0111, D3: the Interpreter's engine keeps no door, so no
        // table a host could take a handle of, and posts no end.
        if let Some(kind) = model.host_handles.first() {
            return Some(format!(
                "a <sce:host-handle kind=\"{}\">, whose table the Interpreter keeps none of",
                kind.kind
            ));
        }
        // docs/adr/0111, D1: nor a table of a link's instances, which a dial's
        // completion mints a handle in.
        if let Some(kind) = model.link_kinds.first() {
            return Some(format!(
                "an <sce:import kind=\"link\" as=\"{}\">, whose table of instances the \
                 Interpreter keeps none of",
                kind.alias
            ));
        }
        let blocks = model.content_blocks();
        for state in model.states.values() {
            for invoke in &state.invokes {
                if let Some(construct) = unsupported_invoke(invoke, &state.id) {
                    return Some(construct);
                }
            }
            // The pairs of a `<donedata>` are expressions the walk lowers, in
            // the attribute each is written in, and its inline text is finished
            // to the string it spells, at the place it is written. A
            // `<content expr>` the model let through names a record, which the
            // walk rewrites to the object of the pairs the generated backends
            // carry, or one value (a `<send>`'s), which the engine reads as the
            // data it is; a `<content>` that holds an element has
            // no text to finish and is read by the engine as a document, where
            // the generated backends carry it as a string.
            if let Some(done) = &state.donedata {
                match &done.content {
                    DoneDataContent::InlineText(_) if done.content_text_spelling.is_none() => {
                        return Some(format!(
                            "the <donedata> <content> holding an element, of state `{}`",
                            state.id
                        ));
                    }
                    _ => {}
                }
            }
            // Every block of the state's content, a `<history>`'s default
            // transition at the history's parent.
            for block in blocks.iter().filter(|block| block.state == state.id) {
                if let Some(construct) = first_unsupported_action(block.actions()) {
                    return Some(construct);
                }
            }
        }
        None
    }
    // A composed value is read by the descriptor of its type, copied as it is
    // and written for a `<send>` as the value its `<param>` carries
    // (docs/adr/0086, [`JsComposed`]): one spelling serves both, since the
    // Interpreter has no typed seam a host writes a value into.
    fn composed_spelling<'a>(
        &self,
        _machine: &'a str,
    ) -> Option<Box<dyn crate::forge::composed_lowering::ComposedSpelling + 'a>> {
        Some(Box::new(JsComposed))
    }
    fn composed_send_spelling<'a>(
        &self,
        _machine: &'a str,
    ) -> Option<Box<dyn crate::forge::composed_lowering::ComposedSpelling + 'a>> {
        Some(Box::new(JsComposed))
    }
    fn expr_target(&self) -> ExprTarget {
        ExprTarget::Js
    }
    fn field_name(&self, id: &str) -> String {
        id.to_string()
    }
    fn field_ref(&self, name: &str) -> String {
        name.to_string()
    }
    fn in_function(&self) -> &'static str {
        HELD_IN
    }
    fn scalar_type(&self, ty: &SceType) -> String {
        ty.as_attr().to_string()
    }
    fn scalar_view(&self, _ty: &SceType) -> Option<String> {
        None
    }
    // A record is a plain object of its schema's fields, written again with a
    // field changed rather than changed in place: a saved or published copy of
    // the machine's state keeps what it saw, as the generated backends' does.
    fn record_type(&self, machine: &str, alias: &str) -> String {
        format!("{machine}{alias}Record")
    }
    // Nothing is declared: the Interpreter's data model holds no types.
    fn record_def(
        &self,
        _ty: &str,
        _alias: &str,
        _schema: &crate::forge::model::EntrySchema,
        _enum_types: &std::collections::BTreeMap<String, String>,
    ) -> String {
        String::new()
    }
    fn record_field(&self, id: &str) -> String {
        id.to_string()
    }
    // Parenthesised: `{a: 1}` alone reads as a block.
    fn record_value(&self, _ty: &str, fields: &[(String, String)]) -> String {
        let members: Vec<String> = fields
            .iter()
            .map(|(field, value)| format!("'{field}': {value}"))
            .collect();
        format!("({{{}}})", members.join(", "))
    }
    // The data model holds no types, so an enum value is the variant's
    // declared name: a string, which is also what a saved state holds, and
    // which `Alias.variant` lowers to ([`crate::forge::expr`]). Nothing is
    // declared.
    fn enum_type(&self, _machine: &str, alias: &str) -> Option<String> {
        Some(format!("enum:{alias}"))
    }
    // The library's two readings of the enum's table ([`enum_number_symbols`]):
    // nothing is declared, since a value is its declared name.
    fn enum_number_symbols(&self, _ty: &str, model: &EnumModel) -> (String, String) {
        let variants: Vec<(String, i128)> = model
            .variants
            .iter()
            .map(|v| (v.name.clone(), v.value))
            .collect();
        enum_number_symbols(&variants)
    }
    fn list_type(&self, elem: &SceType) -> String {
        format!("list<{}>", elem.as_attr())
    }
    fn list_view(&self, _elem: &SceType, _capacity: Option<u32>) -> Option<String> {
        None
    }
    fn record_list_type(&self, record: &str) -> String {
        format!("list<{record}>")
    }
    fn record_list_view(&self, _record: &str, _capacity: Option<u32>) -> Option<String> {
        None
    }
    fn list_empty(&self) -> String {
        "[]".to_string()
    }
    // The library throws past the bound, which the Interpreter answers as it
    // does any assignment that fails: nothing is written, `error.execution` is
    // raised, and the block ends (§scxml-4.9).
    fn bounded_string(&self, value: &str, capacity: u32) -> String {
        format!("{RUNTIME_GLOBAL}.bounded({value}, {capacity})")
    }
    // A byte string is the text of its bytes, one character to a byte, so the
    // library counts its length; it throws past the bound as it does for a string.
    // A record's byte-string field is the same text in the object that holds it,
    // which `field_assignment` writes again with the field changed, held to the
    // bound its schema declares as a variable's is. A payload is the engine's
    // `_event.data`, read as the JSON it arrived as, and a byte-string field of it
    // is the text of its bytes: one character to a byte, as the wire spells it. It is
    // held to the bound of the place it is written to by the library call every byte
    // string takes, which refuses a character past U+00FF.
    fn bounded_bytes(&self, value: &str, capacity: u32) -> String {
        format!("{RUNTIME_GLOBAL}.boundedBytes({value}, {capacity})")
    }
    // The list an algorithm returned is the array the variable holds, which the
    // library holds to the variable's bound and throws past it, as it does a string.
    fn list_within(
        &self,
        value: &str,
        capacity: u32,
        _symbol: &str,
        _elem: &crate::forge::model::SceType,
    ) -> String {
        format!("{RUNTIME_GLOBAL}.within({value}, {capacity})")
    }
    fn assign(&self, _target: &str, _value: &str) -> String {
        String::new()
    }
    // The Interpreter's own `<send>` generates the id and writes it to the
    // location the attribute names, which is kept as it is written: there is no
    // statement of the lowering's to emit.
    fn fresh_send_id(&self) -> String {
        String::new()
    }
    fn assign_field(&self, _target: &str, _field: &str, _value: &str) -> String {
        String::new()
    }
    // A field of the present value of an optional record is the object the variable
    // holds, written again with that field changed (`field_assignment`) where a test
    // proved it present: like any field, there is no statement of the lowering's to
    // emit (docs/adr/0055, step 9).
    fn assign_present_field(&self, _target: &str, _field: &str, _value: &str) -> Option<String> {
        Some(String::new())
    }
    // A list is the array its variable holds, and a record in it is the plain object it
    // is everywhere else, which a `set` writes again rather than changes: the element
    // the library reads — it throws for an index outside the array — is the value.
    fn record_at(&self, list: &str, index: &str) -> Option<String> {
        Some(format!("{RUNTIME_GLOBAL}.at({list}, {index})"))
    }
    // The document's `<assign location="rec.field">` becomes an `<assign>` of
    // the whole record, written again with that field changed.
    fn field_assignment(&self, record: &str, field: &str, value: &str) -> Option<(String, String)> {
        Some((
            record.to_string(),
            format!("{RUNTIME_GLOBAL}.set({record}, '{field}', {value})"),
        ))
    }
    // A list or a record is given its initial value by the `<data>` that
    // declares it: the list is empty, and a record is built from its fields.
    fn data_element(&self, id: &str, init: &str) -> Option<String> {
        Some(format!(
            "<{} id=\"{}\" expr=\"{}\"/>",
            self.elements.name("data"),
            xml_attribute_value(id),
            xml_attribute_value(init)
        ))
    }
    fn log(&self, _label: &str, _value: &str, _ty: InferredType) -> String {
        String::new()
    }
    // The element that replaces the `<sce:append>`: an `<assign>` of the list,
    // written again with the value at its end. A full list makes the library
    // throw, which the Interpreter answers as it does any assignment that
    // fails: nothing is written, `error.execution` is raised, and the block
    // ends (§scxml-4.9) — the outcome the generated backends give.
    fn append(
        &self,
        target: &str,
        capacity: u32,
        value: &str,
        _value_can_fail: bool,
        _overflow: &str,
        _failed: &str,
    ) -> String {
        self.assign_element(
            target,
            &format!("{RUNTIME_GLOBAL}.append({target}, {capacity}, {value})"),
        )
    }
    // A list, a map and a set are each emptied to the empty array: a map's
    // entries are an array as a list's elements are (docs/adr/0108, D3).
    fn clear(&self, target: &str) -> String {
        self.assign_element(target, "[]")
    }
    // A map or a set starts as the array of no entries (docs/adr/0108, D3).
    fn map_empty(&self) -> Option<String> {
        Some("[]".to_string())
    }
    // The array of entries is never changed in place, so the value taken whole is
    // its own copy (docs/adr/0108, D2).
    fn map_copy(
        &self,
        value: &str,
        _from: &crate::forge::model::AlgorithmValueType,
        _to: &crate::forge::model::AlgorithmValueType,
    ) -> Option<String> {
        Some(value.to_string())
    }
    // A map an algorithm returns is the array it built, a value never changed
    // in place, which the document's own `<assign>` writes into the variable
    // once the call has returned (docs/adr/0108, D5): the walk writes the call
    // into its expression. A call that throws writes nothing, which the
    // Interpreter answers as it does any assignment that fails (§scxml-4.9).
    fn returned_map_assign(&self, returned: &ReturnedMap<'_>) -> Option<(String, bool)> {
        Some((
            self.assign(returned.location, &returned.call.text),
            returned.call.can_fail,
        ))
    }
    // The element that replaces the `<sce:put>` or the `<sce:remove>`
    // (docs/adr/0108, D3 and D4). One that names no outcome is an `<assign>` of
    // the map written again: a put that finds the map full throws, which the
    // Interpreter answers as it does any assignment that fails, nothing written,
    // `error.execution` raised and the block ended (§scxml-4.9), as a full list's
    // append does; a remove of a key that is absent writes the map as it was. One
    // that names an outcome is a `<script>` that writes the map and the outcome
    // together, from the one call that computed both: a key or a value that
    // throws writes neither, and the script's failure is the block's.
    //
    // A put or a remove through a map held at a key of another (docs/adr/0108,
    // D12) is a `<script>` that writes the variable again, the path to the
    // inner map copied ([`JsTarget::written_through`]): a key that is absent
    // fails before anything is written, and so does a full inner map's put that
    // names no outcome. One that names an outcome writes what the inner map did
    // beside the variable, once every level is written.
    //
    // A put into a map whose type names the comparison its keys are walked in
    // hands the library that comparison in the descriptor ([`put_descriptor`],
    // docs/adr/0207, D5), which a remove, calling none, does not.
    fn map_write(&self, write: &MapWrite<'_>) -> Option<String> {
        let descriptor = if matches!(write.op, MapOp::Put { .. }) {
            put_descriptor(write.place, write.types, &|alias| self.comparison(alias))?
        } else {
            map_descriptor(write.place, write.types)?
        };
        let (map, key) = (write.map, write.key);
        let call_on = |map: &str| match write.op {
            MapOp::Put { value } => {
                let helper = if write.outcome.is_some() {
                    "mapPut"
                } else {
                    "mapPutOrFail"
                };
                let value = value.map(|v| format!(", {v}")).unwrap_or_default();
                format!(
                    "{RUNTIME_GLOBAL}.{helper}({map}, {descriptor}, {}, {key}{value})",
                    write.capacity
                )
            }
            MapOp::Remove => format!("{RUNTIME_GLOBAL}.mapRemove({map}, {descriptor}, {key})"),
        };
        if !write.path.is_empty() {
            let script = match write.outcome {
                Some(outcome) => {
                    let changed = Self::written_through(map, write.path, write.types, &|at| {
                        format!(
                            "(function ($sceWrote) {{ $sceOutcome = $sceWrote.outcome; return \
                             $sceWrote.map; }})({})",
                            call_on(at)
                        )
                    })?;
                    format!(
                        "(function () {{ var $sceOutcome; {map} = {changed}; {outcome} = \
                         $sceOutcome; }})();"
                    )
                }
                None => {
                    let changed =
                        Self::written_through(
                            map,
                            write.path,
                            write.types,
                            &|at| match write.op {
                                MapOp::Put { .. } => call_on(at),
                                MapOp::Remove => format!("{}.map", call_on(at)),
                            },
                        )?;
                    format!("{map} = {changed};")
                }
            };
            return Some(self.script_element(&script));
        }
        let call = call_on(map);
        Some(match (write.outcome, &write.op) {
            (Some(outcome), _) => self.script_element(&format!(
                "(function ($sceWrote) {{ {map} = $sceWrote.map; {outcome} = $sceWrote.outcome; \
                 }})({call});"
            )),
            (None, MapOp::Put { .. }) => self.assign_element(map, &call),
            (None, MapOp::Remove) => self.assign_element(map, &format!("{call}.map")),
        })
    }
    // A list held at a key of a map, or in a field of a record held there, and
    // a list, a map or a set held at a key, are written by a `<script>` that
    // writes the variable again, the path to them copied
    // ([`JsTarget::written_through`], docs/adr/0108, D12): the library's
    // `append` fails a full list as it fails a list variable's, and a key that
    // is absent fails before anything is written.
    fn nested_append(&self, at: &NestedWrite<'_>, capacity: u32, value: &str) -> Option<String> {
        let changed = Self::written_through(at.root, at.path, at.types, &|list| {
            format!("{RUNTIME_GLOBAL}.append({list}, {capacity}, {value})")
        })?;
        Some(self.script_element(&format!("{} = {changed};", at.root)))
    }
    fn nested_clear(&self, at: &NestedWrite<'_>) -> Option<String> {
        let changed = Self::written_through(at.root, at.path, at.types, &|_| "[]".to_string())?;
        Some(self.script_element(&format!("{} = {changed};", at.root)))
    }
    // The Interpreter is the reference for what an append that declares its
    // full policy, a limit or an outcome does (docs/adr/0157, D4), and writes
    // the list again on every append, as its plain append does.
    fn lowers_append_policy(&self) -> bool {
        true
    }
    // The element that replaces the `<sce:append>`: the library's
    // `appendUnder`, handed the list, its bound, the limit read once (`null`
    // for none), the policy's word and the value as a function, called only
    // where the value is appended, so a value that cannot be computed fails
    // only an append that would have taken it. One that names no outcome is an
    // `<assign>` of the list written again by `appendUnderOrFail`, which fails
    // a full list under `refuse` as a plain append does; one that names an
    // outcome is a `<script>` that writes the list and the outcome together,
    // from the one call that computed both. A limit outside one to the bound
    // throws before anything is written, whatever the outcome, which the
    // Interpreter answers as it does any assignment that fails: nothing is
    // written, `error.execution` is raised and the block ends.
    //
    // A list held at a key of a map, or in a field of a record held there
    // (docs/adr/0108, D12), is written by a `<script>` that writes the variable
    // again, the path to it copied ([`JsTarget::written_through`]), and the
    // outcome beside it once every level is written.
    fn policy_append(&self, append: &PolicyAppend<'_>) -> Option<String> {
        let call_on = |list: &str, helper: &str| {
            format!(
                "{RUNTIME_GLOBAL}.{helper}({list}, {}, {}, '{}', function () {{ return {}; }})",
                append.capacity,
                append.limit.unwrap_or("null"),
                append.on_full.word(),
                append.value
            )
        };
        let script = match (append.list, append.outcome) {
            (AppendedList::Variable(list), None) => {
                return Some(self.assign_element(list, &call_on(list, "appendUnderOrFail")));
            }
            (AppendedList::Variable(list), Some(outcome)) => format!(
                "(function ($sceWrote) {{ {list} = $sceWrote.list; {outcome} = $sceWrote.outcome; \
                 }})({});",
                call_on(list, "appendUnder")
            ),
            (AppendedList::Held(at), None) => {
                let changed = Self::written_through(at.root, at.path, at.types, &|list| {
                    call_on(list, "appendUnderOrFail")
                })?;
                format!("{} = {changed};", at.root)
            }
            (AppendedList::Held(at), Some(outcome)) => {
                let changed = Self::written_through(at.root, at.path, at.types, &|list| {
                    format!(
                        "(function ($sceWrote) {{ $sceOutcome = $sceWrote.outcome; return \
                         $sceWrote.list; }})({})",
                        call_on(list, "appendUnder")
                    )
                })?;
                format!(
                    "(function () {{ var $sceOutcome; {} = {changed}; {outcome} = $sceOutcome; \
                     }})();",
                    at.root
                )
            }
        };
        Some(self.script_element(&script))
    }
    // The document's own `<foreach>` walks the array the place read gives,
    // which fails for a key that is absent as the read does.
    fn nested_walk(
        &self,
        read: &str,
        _lent: bool,
        _failed: &str,
        _depth: usize,
    ) -> Option<NestedWalk> {
        Some(NestedWalk {
            walked: read.to_string(),
            opening: WalkOpening::InHead,
        })
    }
    // A map, a set and a list are each the array of their entries or
    // elements, and a record the plain object it is everywhere: never changed
    // in place, so the value named is its own copy, and the empty value is the
    // empty array.
    fn nested_value(&self, named: Option<&str>) -> Option<String> {
        Some(named.map_or_else(|| "[]".to_string(), str::to_string))
    }
    // The loop binds each entry of the array: a map's `[key, value]`, read in the
    // body as its value and its key, and a set's key, read as it is
    // (docs/adr/0108, D5).
    fn map_entry(&self, item: &str, set: bool) -> Option<MapEntry> {
        Some(if set {
            MapEntry {
                value: item.to_string(),
                key: item.to_string(),
            }
        } else {
            MapEntry {
                value: format!("{item}[1]"),
                key: format!("{item}[0]"),
            }
        })
    }
    // The element that replaces the `<sce:lift>`: a `<script>` that hands the text
    // to the library's `lift` with the type the value is read as, written as the
    // library's `field` takes a type (`{record: …, defaults: …}`, or a union's
    // `{union: …}`), and writes the value or the refusal into the two variables.
    // The library answers rather
    // than throws, so the script raises nothing, as the generated backends' lift
    // does not: a 64-bit integer past what the data model holds exactly is
    // refused as past its width here (`outOfRange`), where a backend whose int64
    // holds it reads it.
    fn lift(&self, lift: &LiftStatement<'_>) -> Option<String> {
        let kind = |ty: &SceType, max: Option<u32>| -> Option<String> {
            Some(match ty {
                SceType::String => format!("{{string: {}}}", max?),
                SceType::Bytes => format!("{{bytes: {}}}", max?),
                SceType::Enum(reference) => {
                    let model = lift.enums.get(&reference.alias)?;
                    let names: Vec<&str> = model.variants.iter().map(|v| v.name.as_str()).collect();
                    variant_list(&names)
                }
                other => field_kind(other, &[])?,
            })
        };
        // The type the text is read as: a record field by field, its defaults
        // beside it as a JSON object, which is an object literal here; or a
        // value read whole, a union (docs/adr/0092, section 6.1 item 5), by the
        // descriptor the composed walk spells ([`JsComposed`]), which a field of
        // a delivery of that type is read by too.
        let read = match &lift.lifted {
            Lifted::Record(schema) => {
                let mut fields = Vec::with_capacity(schema.fields.len());
                for field in &schema.fields {
                    let declared = match &field.sce_type {
                        EntryType::Scalar(ty) => kind(ty, field.max_size)?,
                        EntryType::Optional { elem } => {
                            format!("{{optional: {}}}", kind(elem, field.max_size)?)
                        }
                    };
                    fields.push(format!("'{}': {declared}", field.id));
                }
                let defaults = lift
                    .defaults
                    .as_ref()
                    .map(|json| format!(", defaults: {json}"))
                    .unwrap_or_default();
                format!("{{record: {{{}}}{defaults}}}", fields.join(", "))
            }
            Lifted::Whole { reader, .. } => reader.clone(),
        };
        let path_bound = lift.path_bound()?;
        let refusal = self.record_value(
            "",
            &lift.refusal_members(
                self,
                "$sceLift.refusal.code",
                "$sceLift.refusal.pointer",
                "$sceLift.refusal.bound",
            )?,
        );
        let script = format!(
            "(function ($sceLift) {{ if ($sceLift.refusal === null) {{ {location} = $sceLift.value; \
             {absent} = null; }} else {{ {absent} = {refusal}; }} }})({RUNTIME_GLOBAL}.lift({text}, \
             {read}, {depth}, {path_bound}));",
            location = lift.location,
            absent = lift.refusal,
            text = lift.text,
            depth = lift.depth,
        );
        Some(self.script_element(&script))
    }
    fn raise_execution_error(&self, _machine: &str, _reason: &str, _message: &str) -> String {
        String::new()
    }
    // The script engine's own channel: a library call that throws stops the
    // statement before it writes, a condition that throws is false, and
    // `error.execution` is raised either way (§scxml-5.9.1, 3.12.2) — and
    // §scxml-4.9 ends the block, which the Interpreter does for any
    // element that raised. Nothing here is spelled: the document's own
    // executable content is what runs.
    fn receiving_statement(&self, statement: &str, _failed: &str) -> String {
        statement.to_string()
    }
    fn receiving_call(&self, statement: &str, _failed: &str) -> String {
        statement.to_string()
    }
    fn receiving_condition(&self, value: &str, _failed: &str, _flag: &str) -> String {
        value.to_string()
    }
    fn condition_failed_flag(&self, _if_ordinal: u32) -> String {
        String::new()
    }
    // The engine's own `_event.data`, a field of which the expression lowering
    // reads through the library's `field`; the data of an event whose schema
    // holds a composed value is the value its door read whole, and a part of it
    // is read from that value ([`JsTarget::reading_composed_payloads`]).
    fn payload_accessor(&self, event: &str) -> String {
        // An event name is a token of the descriptor grammar, which holds no
        // quote, so it stands in a single-quoted string as written.
        if self.payloads.contains_key(event) {
            format!("{RUNTIME_GLOBAL}.taken('{event}', {PAYLOAD_ACCESSOR})")
        } else {
            PAYLOAD_ACCESSOR.to_string()
        }
    }
    // There is no channel to check before the guard: a delivery of the event
    // whose data does not fit is refused whole at the Interpreter's door, before
    // any guard runs (docs/adr/0086, section 4.2), and the payload an event of
    // another name the descriptor matches does not carry makes the read throw,
    // so the guard is false and says so.
    fn payload_guard(&self, _machine: &str, _event: &str, lowered: &str) -> String {
        lowered.to_string()
    }
    // The Interpreter's own data model reads the lowered expression where the
    // document wrote it, so a `<param>` has no typed value to build. A 64-bit
    // integer is a `BigInt` there, which the engine's data cannot carry as a
    // number: it crosses as the text of its digits.
    fn wire_value(&self, ty: InferredType, value: &str) -> String {
        if ty.is_wide() {
            format!("{HELD_STRING}({})", without_out(value))
        } else {
            value.to_string()
        }
    }
    // A byte string is already the text of its bytes there, one character to a
    // byte, which is what crosses.
    fn wire_bytes(&self, value: &str) -> Option<String> {
        Some(value.to_string())
    }
    // A text is a string of UTF-16 units there, so the library writes the text
    // of its UTF-8 bytes, one character to a byte, which is what crosses, as a
    // field of bytes written from a text holds it.
    fn wire_text_bytes(&self, value: &str) -> Option<String> {
        let function = crate::forge::expr::text_bytes_function(ExprTarget::Js)?;
        self.wire_bytes(&format!("{function}({value})"))
    }
    // An enum value is already the name its enum declares: a variant lowers to
    // that string, and a variable holds it.
    fn enum_wire_name(&self, _alias: &str, value: &str) -> Option<String> {
        Some(value.to_string())
    }
    // The Interpreter's own `<send>` evaluates its `delayexpr` and reads the
    // string as a time, so the expression is lowered in the attribute it is
    // written in.
    fn lowers_delay_expr(&self) -> bool {
        true
    }
    // Nor does it need the name of the event it delivers to be known before it
    // runs: its own `<send>` evaluates the `eventexpr` and delivers that name.
    fn lowers_event_expr(&self) -> bool {
        true
    }
    // Its own `<cancel>` evaluates the `sendidexpr` and removes the send that
    // holds the id it computes.
    fn lowers_cancel_expr(&self) -> bool {
        true
    }
    // Its own `<send>` evaluates the `<content expr>` and carries the value as
    // the event's data.
    fn lowers_scalar_content(&self) -> bool {
        true
    }
    // Its own `<invoke>` evaluates the `srcexpr` and loads the document it
    // names, so the attribute becomes the call that reduces the value to its
    // stem and answers the lowered candidate that stem names, written beside the
    // invoking document ([`lower_file_set`]). A value naming no declared document
    // throws: the attribute cannot be evaluated, `error.execution` is raised and
    // nothing starts, as on the generated backends.
    fn lowers_hybrid_invoke(&self) -> bool {
        true
    }
    // Its own `<invoke>` evaluates the `srcexpr` and the `<content expr>` of an
    // invocation a host runs and hands the host what each computes, so each is
    // lowered in the attribute it is written in, to the string it computes
    // (docs/adr/0084, D7). One that cannot be evaluated starts nothing, as on the
    // generated backends.
    fn lowers_host_src_expr(&self) -> bool {
        true
    }
    // Its own `<send>` evaluates the `targetexpr` and routes the value as it
    // routes a written target. The attribute becomes the call that holds the value
    // to the routes the document declares as `sce:targets`: a value that is none
    // of them is the empty target, which the engine answers as it answers any
    // address nobody is at — `error.communication`, nothing sent
    // (docs/adr/0005, decision 3).
    fn target_expr_site(&self, native_target: &str, entries: &[String]) -> Option<String> {
        let names: Vec<String> = entries
            .iter()
            .map(|entry| serde_json::to_string(entry).expect("a string is JSON"))
            .collect();
        Some(format!(
            "{RUNTIME_GLOBAL}.route({native_target}, [{}])",
            names.join(", ")
        ))
    }
    // Its own `<send>` evaluates the `typeexpr` and delivers by the processor the
    // value names, so the attribute becomes the call that holds the value to the
    // types the document declares as `sce:types`: one that is none of them throws,
    // the attribute cannot be evaluated, and `error.execution` is raised with
    // nothing sent (docs/adr/0005, decision 3).
    fn type_expr_site(&self, native_type: &str, entries: &[String]) -> Option<String> {
        let names: Vec<String> = entries
            .iter()
            .map(|entry| serde_json::to_string(entry).expect("a string is JSON"))
            .collect();
        Some(format!(
            "{RUNTIME_GLOBAL}.processor({native_type}, [{}])",
            names.join(", ")
        ))
    }
    fn hybrid_src_site(&self, native_src: &str, stems: &[&str]) -> Option<String> {
        let names: Vec<String> = stems
            .iter()
            .map(|stem| serde_json::to_string(stem).expect("a string is JSON"))
            .collect();
        Some(format!(
            "{RUNTIME_GLOBAL}.candidate({native_src}, [{}])",
            names.join(", ")
        ))
    }
}

/// What of an `<invoke>` has no lowering for the Interpreter, described for a
/// refusal. A child session is lowered when it is written inline — its own
/// document is lowered where it stands ([`child_edits`]) — or named by `src` —
/// its document is lowered as one of its own and written beside the invoking one
/// ([`lower_file_set`]) — and a hybrid one is lowered with its candidates.
///
/// An invocation a host runs and a Mesh request are lowered by the walk, their
/// `<param>`s and `namelist` as a `<send>`'s are: the Interpreter serves each
/// through the invoker its host registered, a Mesh router included, and
/// raises `error.execution` for a type nothing serves (docs/adr/0084, D4, D6
/// and D7). Their requests hand no child a variable it bounds, so the bounded
/// `namelist` refusal below is a child session's alone.
///
/// A standard host type the Interpreter's host does not serve is refused before
/// this walk, by the table of standard types ([`lower_parsed`]). Of the types it
/// serves, the one refused here is a model's generation
/// (`sce-host-model-generate`, docs/adr/0087, section 7.1): its request's
/// `answer_schema` is written by the build from `sce:answer`, and the schema it
/// names is resolved in the machine's table of answer schemas, and the lowered
/// document carries neither, so its host would be asked for a text under no
/// schema the machine names.
///
/// An allowlist, as [`unsupported_action`] is.
fn unsupported_invoke(invoke: &Invoke, state: &str) -> Option<String> {
    let info = match invoke {
        Invoke::Scxml(info) => info,
        Invoke::Hybrid(info) => return unsupported_hybrid_invoke(info, state),
        Invoke::Unsupported(info)
            if info.invoke_type == crate::forge::model_answer::MODEL_GENERATE =>
        {
            return Some(format!(
                "a model's generation (the <invoke type=\"{}\"> in state `{state}`, whose \
                 answer schema the build writes from the machine's table of answer schemas)",
                info.invoke_type
            ));
        }
        Invoke::MeshRpc(_) | Invoke::Unsupported(_) => return None,
    };
    // A `src` that names no document — a Mesh peer (`#<name>`) — has nothing to
    // be lowered and written beside the invoking document.
    if info.inline_child_range.is_none() && src_child(info).is_none() {
        return Some(format!(
            "the <invoke> in state `{state}` whose `src` (`{}`) names no document to \
             lower beside it",
            info.src
        ));
    }
    let declared = info.common.child_static_variables.as_deref().unwrap_or(&[]);
    bounded_namelist_name(&info.namelist, declared).map(|name| {
        format!(
            "the `namelist` name `{name}` of the <invoke> in state `{state}`, which hands \
             a child a string it bounds"
        )
    })
}

/// What of a hybrid `<invoke>` has no lowering for the Interpreter. The
/// candidates it may start are documents of their own, lowered beside the
/// invoking one ([`lower_file_set`]), so what is left is what the `<invoke>`
/// hands them: a `namelist` name is carried by the Interpreter as it holds the
/// value, with no expression to carry a bound, so one that lands in a string
/// any candidate bounds is refused.
fn unsupported_hybrid_invoke(info: &HybridInvokeInfo, state: &str) -> Option<String> {
    info.candidates.iter().find_map(|candidate| {
        let declared = candidate.child_static_variables.as_deref().unwrap_or(&[]);
        bounded_namelist_name(&info.namelist, declared).map(|name| {
            format!(
                "the `namelist` name `{name}` of the hybrid <invoke> in state `{state}`, which \
                 hands the candidate `{}` a string it bounds",
                candidate.stem
            )
        })
    })
}

/// The first name of `namelist` that lands in a string `declared` bounds, or in
/// an optional string it bounds (docs/adr/0055, step 10). A `namelist` name is
/// handed to a child by the Interpreter as it holds it, with no expression to
/// carry the bound the child declared for a string.
fn bounded_namelist_name<'a>(namelist: &'a str, declared: &[Variable]) -> Option<&'a str> {
    namelist.split_whitespace().find(|name| {
        declared.iter().find(|v| v.id == *name).is_some_and(|v| {
            let held = v.value_type.as_ref().and_then(|t| {
                t.scalar()
                    .or_else(|| t.optional_elem().and_then(|elem| elem.scalar()))
            });
            v.capacity().is_some() && matches!(held, Some(SceType::String))
        })
    })
}

/// The first action of `actions`, or of anything nested in one, that is not
/// executable content the walk lowers — described for a refusal.
///
/// An allowlist: a kind of executable content added to the model is refused
/// here until it is admitted, and never left as the author wrote it.
fn first_unsupported_action(actions: &[Action]) -> Option<String> {
    let mut found = None;
    for action in actions {
        action.walk(&mut |a| {
            if found.is_none() {
                found = unsupported_action(a);
            }
        });
    }
    found
}

fn unsupported_action(action: &Action) -> Option<String> {
    match action.action_type.as_str() {
        "assign" if action.expr.trim().is_empty() => {
            Some("an <assign> that holds its value as content".to_string())
        }
        // ECMAScript's own `<foreach>` walks the array a list variable is, and
        // declares the item and the index; only its body's expressions are
        // lowered, typed by what the loop variables are.
        "assign" | "if" | "log" | "raise" | "cancel" | "foreach" => None,
        // An inline text is finished to the string it spells at the place it is
        // written; one that holds an element has no text to finish, and an
        // engine reads it as a document where the generated backends carry it
        // as a string.
        "send" if !action.content.trim().is_empty() && action.content_text_spelling.is_none() => {
            Some("a <send> whose <content> holds an element".to_string())
        }
        // The pairs of its `<param>`s are expressions the walk lowers, in the
        // attribute each is written in, and the Interpreter's own `<send>` reads
        // them once, when it runs. A `<content expr>` the judge let through names
        // a record, which the walk rewrites to the object of the pairs the
        // generated backends carry (`note_content_record`); or one value, which
        // that `<send>` reads as the event's data, as the generated backends
        // carry it whole.
        "send" => None,
        "sce_append" | "sce_clear" => None,
        // A put and a remove are replaced by the `<assign>` or the `<script>` that
        // writes the map (docs/adr/0108, D3 and D4): `JsTarget::map_write`.
        "sce_put" | "sce_remove" => None,
        // A call of an algorithm that writes a map in place (docs/adr/0108, D6
        // item 2) is replaced by the `<script>` that makes it and writes back
        // what it wrote: `JsTarget::in_place_call`.
        "sce_call" => None,
        // A lift is lowered to a `<script>` that calls the library's reader of a
        // text (docs/adr/0087, section 2.1).
        "sce_lift" => None,
        // A render is replaced by an `<assign>` of the library's `render`, handed
        // the template's parts (docs/adr/0087, section 3.1, item 7):
        // `JsTarget::render_call` and `JsTarget::render_element`.
        "sce_render" => None,
        // A host operation: the Interpreter performs it through its host, and
        // the arguments are expressions the walk lowers.
        "native_action" => None,
        // docs/adr/0111, D3: a document that declares a kind of host handle is
        // refused whole (`JsTarget::unsupported`); one that ends a handle it
        // declares no kind of names no variable of a handle's type, which the
        // parser refuses before this.
        "sce_handle_end" => Some("a <sce:handle-end>".to_string()),
        // docs/adr/0111, D3: a document that imports a link is refused whole
        // (`JsTarget::unsupported`); a send over one in a document that imports
        // none names no handle of a link, which the parser refuses before this.
        "sce_link_send" => Some(format!(
            "a <send type=\"{}\">",
            crate::forge::link_send::SEND_TYPE
        )),
        // docs/adr/0111, D3, as amended 2026-12-14: so is a close of a link,
        // which names a link the document imports or a handle of one.
        "sce_link_close" => Some(format!("a {}", crate::forge::link_close::ELEMENT)),
        // docs/adr/0165, D7: a document that holds a statement over a graph is
        // refused whole, by the statement's name, before this walk
        // (`crate::forge::graph::unlowered`).
        other => Some(match crate::forge::graph::Search::of_action_type(other) {
            Some(search) => format!("a {}", search.written()),
            None => format!("a <{other}> action"),
        }),
    }
}

/// One replacement in the text a document was parsed from.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Edit {
    range: Range<usize>,
    text: String,
}

/// `text` as it is written inside an XML attribute value, whichever quote the
/// attribute uses, and so that reading it back gives `text` exactly.
fn xml_attribute_value(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            '\t' => escaped.push_str("&#9;"),
            '\n' => escaped.push_str("&#10;"),
            '\r' => escaped.push_str("&#13;"),
            other => escaped.push(other),
        }
    }
    escaped
}

/// `text` with every edit applied. The edits are disjoint by construction —
/// each is one attribute — and a pair that is not is a defect in the walk that
/// produced them, so it is refused rather than applied in some order.
fn apply(text: &str, mut edits: Vec<Edit>) -> Result<String, GenerateError> {
    // An insertion sorts before an edit that starts where it does: the library
    // goes in front of the first `<data>`, which may itself be replaced.
    edits.sort_by_key(|e| (e.range.start, e.range.end));
    if let Some(pair) = edits.windows(2).find(|w| w[0].range.end > w[1].range.start) {
        return Err(GenerateError::unsupported(format!(
            "two lowered expressions claim the same place in the document ({:?} and {:?})",
            pair[0].range, pair[1].range
        )));
    }
    let mut lowered = String::with_capacity(text.len());
    let mut at = 0;
    for edit in &edits {
        lowered.push_str(&text[at..edit.range.start]);
        lowered.push_str(&edit.text);
        at = edit.range.end;
    }
    lowered.push_str(&text[at..]);
    Ok(lowered)
}

/// The replacement each lowered expression asks for. An expression that
/// lowered to what the author wrote is left alone.
fn site_edits(sites: &[LoweredSite]) -> Result<Vec<Edit>, GenerateError> {
    let mut edits: Vec<Edit> = Vec::new();
    // The places already lowered, and to what. A hybrid `<invoke>` hands every
    // candidate the arguments it writes once, so the walk lowers each of them
    // once per candidate: the same place, and the same text when the candidates
    // take the value alike. The Interpreter carries one expression in an
    // attribute, so a place the walk lowered two ways has no lowering here.
    let mut lowered: Vec<(Range<usize>, &str)> = Vec::new();
    for site in sites {
        let place = site
            .spelling
            .as_ref()
            .and_then(|s| s.value())
            .map(|written| written.range());
        if let Some(range) = &place {
            if let Some((_, text)) = lowered.iter().find(|(held, _)| held == range) {
                if *text == site.text {
                    continue;
                }
                return Err(GenerateError::unsupported(format!(
                    "`{}` is written once and lowered two ways: the candidates of a hybrid \
                     <invoke> take the value as variables of different types or bounds, and \
                     the Interpreter carries one expression in an attribute",
                    site.source.trim()
                )));
            }
            lowered.push((range.clone(), site.text.as_str()));
        }
        if site.text.trim() == site.source.trim() {
            continue;
        }
        let Some(range) = place else {
            return Err(GenerateError::unsupported(format!(
                "`{}` has no place in the document to be rewritten at: the model holds it \
                 as something the document does not spell",
                site.source.trim()
            )));
        };
        edits.push(Edit {
            range,
            text: xml_attribute_value(&site.text),
        });
    }
    Ok(edits)
}

/// The replacement each lowered element asks for: the element that carries the
/// attribute the walk named, in full, becomes the element it lowered to.
///
/// The element is found by the attribute because that is what the model keeps
/// of where an element was written; the attribute's range lies inside exactly
/// one element, and that element's range is what is replaced.
fn element_edits(text: &str, elements: &[LoweredElement]) -> Result<Vec<Edit>, GenerateError> {
    if elements.is_empty() {
        return Ok(Vec::new());
    }
    let document = crate::nesting::document(text).map_err(|e| {
        GenerateError::unsupported(format!(
            "the document cannot be read again to be rewritten: {e}"
        ))
    })?;
    let mut edits = Vec::new();
    for element in elements {
        let Some(written) = element.anchor.as_ref().and_then(|a| a.value()) else {
            return Err(GenerateError::unsupported(
                "an element has no place in the document to be rewritten at: the model holds it \
                 as something the document does not spell"
                    .to_string(),
            ));
        };
        let range = written.range();
        let owner = document.descendants().find(|node| {
            node.is_element()
                && node.attributes().any(|attribute| {
                    let value = attribute.range_value();
                    value.start <= range.start && range.end <= value.end
                })
        });
        let Some(owner) = owner else {
            return Err(GenerateError::unsupported(format!(
                "no element of the document carries the attribute written at {range:?}, so \
                 there is no element to rewrite"
            )));
        };
        edits.push(Edit {
            range: owner.range(),
            text: element.text.clone(),
        });
    }
    Ok(edits)
}

/// The edit that takes `sce:key` off each `<foreach>` over a map that names one
/// (docs/adr/0108, D5), each found by its `array` attribute as the walk wrote it
/// down ([`StaticLowering::keyed_loops`]). The loop of the lowered document is
/// the Interpreter's own over the array of entries, and its body reads the key
/// out of the entry the item is bound to ([`JsTarget::map_entry`]), so the
/// attribute says nothing there, and the document it would be left in is an
/// `ecmascript` one, where no `<foreach>` names a key.
///
/// [`StaticLowering::keyed_loops`]: crate::forge::static_lowering::StaticLowering::keyed_loops
fn map_loop_edits(text: &str, loops: &[AttributeSpelling]) -> Result<Vec<Edit>, GenerateError> {
    if loops.is_empty() {
        return Ok(Vec::new());
    }
    let document = crate::nesting::document(text).map_err(|e| {
        GenerateError::unsupported(format!(
            "the document cannot be read again to be rewritten: {e}"
        ))
    })?;
    let mut edits: Vec<Edit> = Vec::with_capacity(loops.len());
    for anchor in loops {
        let key = anchor
            .value()
            .map(|written| written.range())
            .and_then(|range| {
                document
                    .descendants()
                    .filter(|node| is_scxml_element(node, "foreach"))
                    .find(|node| {
                        node.attributes().any(|attribute| {
                            attribute.name() == "array"
                                && attribute.namespace().is_none()
                                && attribute.range_value().start <= range.start
                                && range.end <= attribute.range_value().end
                        })
                    })
            })
            .and_then(|node| node.attribute_node((crate::forge::model::SCE_NAMESPACE, "key")));
        let Some(key) = key else {
            return Err(GenerateError::unsupported(
                "a <foreach> over a map names its key where the document does not spell it, so \
                 its `sce:key` cannot be taken off the loop the Interpreter runs"
                    .to_string(),
            ));
        };
        // A loop the model reaches twice is one element of the document.
        if edits.iter().all(|edit| edit.range != key.range()) {
            edits.push(Edit {
                range: key.range(),
                text: String::new(),
            });
        }
    }
    Ok(edits)
}

/// The edit that makes each `<send>` of `lowered` whose message a `<param>` can
/// refuse name its event through `eventexpr`, one of the send's own arguments:
/// a list held to the lower count of the field it is sent as
/// (`Param::native_send_least`, docs/adr/0086, section 15.6), through the
/// library's `sentWhole` over the event and each such list, and a value that
/// can fail (`Param::native_fails`), through its `sentComputed` over the name
/// and each such value.
///
/// A list short of its count, and under `sce-static` a value that cannot be
/// computed (docs/adr/0167, D1), refuse the event whole on every generated
/// backend: one `error.execution`, nothing delivered, and the block ends. The
/// Interpreter reads a `<param>` that cannot be read as the standard has it,
/// the pair left out and the rest of the message sent, which the event's door
/// would then refuse a second time. The event's name is one of the send's own
/// arguments, which the Interpreter evaluates before any `<param>`: a name that
/// evaluates to nothing raises `error.execution` with the send id and discards
/// the message (`ActionExecutorImpl::executeSendAction`, the empty
/// `eventexpr`), and one whose evaluation throws raises `error.execution` and
/// discards it too, so the count and the values are held there and the
/// refusal is the one the other backends make. Each value is computed again
/// as its `<param>` once the name was read, which reads the same data the
/// name did: a lowered expression writes nothing. The `<param>` keeps its own
/// check, which a value that held passes.
///
/// `text` is the document the walk lowered; the attribute `event` the author
/// wrote is replaced, name and value, by the `eventexpr`.
fn whole_send_edits(text: &str, lowered: &SCXMLModel) -> Result<Vec<Edit>, GenerateError> {
    let mut sends: Vec<(Option<Range<usize>>, String)> = Vec::new();
    crate::host_processor_analyzer::walk_model_actions(lowered, &mut |_, action: &Action| {
        if action.action_type != "send" {
            return;
        }
        let counted: Vec<String> = action
            .params
            .iter()
            .filter_map(|param| {
                let least = param.native_send_least?;
                let held = param.native_send_held.as_deref()?;
                Some(format!("[{held}, {least}]"))
            })
            .collect();
        let computed: Vec<&str> = action
            .params
            .iter()
            .filter(|param| {
                param.native_fails
                    && param.native_send_least.is_none()
                    && !param.native_value.is_empty()
            })
            .map(|param| param.native_value.as_str())
            .collect();
        if counted.is_empty() && computed.is_empty() {
            return;
        }
        let place = action
            .spellings
            .get("event")
            .and_then(|spelling| spelling.value())
            .map(|written| written.range());
        // A send the model reaches twice is one element of the document.
        if place.is_some() && sends.iter().any(|(held, _)| *held == place) {
            return;
        }
        let event = crate::filters::ecmascript_string_literal(&action.event);
        let name = if counted.is_empty() {
            event
        } else {
            format!(
                "{RUNTIME_GLOBAL}.sentWhole({event}, [{}])",
                counted.join(", ")
            )
        };
        let expression = if computed.is_empty() {
            name
        } else {
            format!(
                "{RUNTIME_GLOBAL}.sentComputed({name}, [{}])",
                computed.join(", ")
            )
        };
        sends.push((place, expression));
    });
    if sends.is_empty() {
        return Ok(Vec::new());
    }
    let document = crate::nesting::document(text).map_err(|e| {
        GenerateError::unsupported(format!(
            "the document cannot be read again to be rewritten: {e}"
        ))
    })?;
    let mut edits = Vec::with_capacity(sends.len());
    for (place, expression) in sends {
        let attribute = place.and_then(|range| {
            document
                .descendants()
                .filter(|node| is_scxml_element(node, "send"))
                .flat_map(|node| node.attributes())
                .find(|attribute| {
                    attribute.name() == "event"
                        && attribute.namespace().is_none()
                        && attribute.range_value().start <= range.start
                        && range.end <= attribute.range_value().end
                })
        });
        let Some(attribute) = attribute else {
            return Err(GenerateError::unsupported(
                "a <send> whose <param> can refuse its message (a list held to its field's \
                 lower count, a value that can fail) names its event where the document does \
                 not spell it, so its `event` cannot be rewritten as the `eventexpr` that \
                 holds the refusal"
                    .to_string(),
            ));
        };
        edits.push(Edit {
            range: attribute.range(),
            text: format!("eventexpr=\"{}\"", xml_attribute_value(&expression)),
        });
    }
    Ok(edits)
}

const SCXML_NAMESPACE: &str = "http://www.w3.org/2005/07/scxml";

fn is_scxml_element(node: &roxmltree::Node<'_, '_>, name: &str) -> bool {
    node.is_element()
        && node.tag_name().name() == name
        && node.tag_name().namespace() == Some(SCXML_NAMESPACE)
}

/// The events whose composed payload the machine reads (docs/adr/0086, section
/// 4.2), each of which is given a door that reads the whole data when the event
/// is taken ([`JsTarget::reading_composed_payloads`]): a delivery outside its
/// type is refused whole, before any transition is selected, as a generated
/// machine refuses it.
///
/// An event is read where `lowered`, the model the walk lowered, has a
/// transition on it whose condition or content reads `_event.data`, which is
/// where a generated machine lifts its payload; a machine that only takes the
/// event reads nothing of it and refuses nothing. The event of a transition is
/// the one the walk reads its `_event.data` as ([`crate::model::Transition::payload_event`]):
/// the event it names, or, for a receive branch of a test component, the event
/// of the record its template is of, which the transition does not name.
fn composed_read_events(
    lowered: &SCXMLModel,
    target: &JsTarget,
) -> std::collections::BTreeSet<String> {
    let received = lowered.received_events();
    lowered
        .states
        .values()
        .flat_map(|state| &state.transitions)
        .filter(|t| {
            t.content_reads_payload || crate::forge::expr::references_event_data_lexically(&t.cond)
        })
        .map(|t| t.payload_event(&received))
        .filter(|event| target.payloads.contains_key(*event))
        .map(str::to_string)
        .collect()
}

/// The edits that turn the document into an ECMAScript one: its data model,
/// and — when an expression calls the library — the `<data>` that installs it,
/// placed first so every other `<data>` and every later expression finds it
/// ([`installer_edit`]).
/// `turn_inputs` are the inputs of a document that takes a turn's sample, which
/// the same `<data>` declares ([`installation_expression`]).
fn document_edits(
    text: &str,
    needs_library: bool,
    algorithms: &[LoweredAlgorithm],
    doors: &[DoorRecord],
    turn_inputs: Option<&[String]>,
) -> Result<Vec<Edit>, GenerateError> {
    let document = crate::nesting::document(text).map_err(|e| {
        GenerateError::unsupported(format!(
            "the document cannot be read again to be rewritten: {e}"
        ))
    })?;
    let root = document.root_element();
    let mut edits = Vec::new();
    let declared = root
        .attributes()
        .find(|a| a.name() == "datamodel" && a.namespace().is_none())
        .ok_or_else(|| {
            GenerateError::unsupported("the <scxml> root declares no datamodel".to_string())
        })?;
    edits.push(Edit {
        range: declared.range_value(),
        text: LOWERED_DATAMODEL.to_string(),
    });
    if needs_library {
        let install = format!(
            "<{} id=\"{}\" expr=\"{}\"/>",
            ScxmlElements::of(&document).name("data"),
            installer_id(text),
            xml_attribute_value(&installation_expression(algorithms, doors, turn_inputs))
        );
        edits.push(installer_edit(&document, &install)?);
    }
    Ok(edits)
}

/// The edit that writes `install`, the `<data>` that installs the library, as
/// the first `<data>` of `document`: before the first one of the root's
/// `<datamodel>`, and in a `<datamodel>` written for it where the root
/// declares no `<data>`.
///
/// The first, because the Interpreter initialises the root's `<data>` in
/// document order and before any state's: the library is there before the
/// first guard is evaluated, and it takes the objects of the language it and
/// the lowered text read before a variable of the document is initialised,
/// which may be named as one of them ([`HELD_MATH`], docs/adr/0213, D11).
fn installer_edit(
    document: &roxmltree::Document<'_>,
    install: &str,
) -> Result<Edit, GenerateError> {
    let root = document.root_element();
    // Each element written takes its name from how the document names the
    // SCXML namespace ([`ScxmlElements`]).
    let datamodel_element = ScxmlElements::of(document).name("datamodel");
    let datamodel = root.children().find(|n| is_scxml_element(n, "datamodel"));
    Ok(match datamodel {
        Some(datamodel) => match datamodel.children().find(|n| is_scxml_element(n, "data")) {
            Some(data) => Edit {
                range: data.range().start..data.range().start,
                text: format!("{install}\n    "),
            },
            None => Edit {
                range: datamodel.range(),
                text: format!("<{datamodel_element}>{install}</{datamodel_element}>"),
            },
        },
        None => {
            let at = root
                .children()
                .find(|n| n.is_element())
                .map(|n| n.range().start)
                .ok_or_else(|| {
                    GenerateError::unsupported(
                        "the <scxml> root holds no element to install the library before"
                            .to_string(),
                    )
                })?;
            Edit {
                range: at..at,
                text: format!("<{datamodel_element}>{install}</{datamodel_element}>\n  "),
            }
        }
    })
}

/// The events whose payload a document under a data model with a script engine
/// reads through a schema: those of its typed guards and those an
/// `<sce:action>` reads through its arguments, which every generated lane's
/// typed channel lifts (docs/adr/0086, section 4.4).
fn schema_read_events(model: &SCXMLModel) -> std::collections::BTreeSet<String> {
    let mut events: std::collections::BTreeSet<String> =
        crate::forge::event_schema_check::select_native_typed_guards(model)
            .into_iter()
            .map(|guard| guard.event)
            .collect();
    events.extend(crate::forge::native_action::argument_payload_events(model));
    events
}

/// `text`, a document under another data model than `sce-static`, with the door
/// of each event it reads through a schema installed (docs/adr/0086, sections
/// 4.2 and 4.4). The rule is the type's, not the data model's: a delivery of
/// such an event that does not fit its type is refused whole by every generated
/// machine, and so by the Interpreter, which asks the door the library installs.
/// Nothing else of the document changes, and a document that reads no payload
/// through a schema is returned as it is.
fn install_doors(text: &str, model: &SCXMLModel) -> Result<String, GenerateError> {
    let doors = door_records(model, &schema_read_events(model), &BTreeMap::new())?;
    let Some(first) = doors.first() else {
        return Ok(text.to_string());
    };
    if model.datamodel != Datamodel::EcmaScript {
        return Err(GenerateError::unsupported(format!(
            "the payload of `{}` is read through its schema, and the `{}` data model has no \
             script engine to hold its door",
            first.event,
            model.datamodel.as_str()
        )));
    }
    let document = crate::nesting::document(text).map_err(|e| {
        GenerateError::unsupported(format!(
            "the document cannot be read again to be rewritten: {e}"
        ))
    })?;
    let root = document.root_element();
    let installation = installation_expression(&[], &doors, None);
    // A document that holds these doors already is returned as it is, so
    // lowering what was lowered changes nothing. The `<data>` that installs
    // them is told by what it installs: its id is the document's own
    // ([`installer_id`]), and no name is kept for it.
    if root
        .descendants()
        .any(|n| is_scxml_element(&n, "data") && n.attribute("expr") == Some(installation.as_str()))
    {
        return Ok(text.to_string());
    }
    // The library is installed by the first `<data>` of the document; a
    // document that declares none is given a `<datamodel>` that holds it
    // ([`installer_edit`]).
    let install = format!(
        "<{} id=\"{}\" expr=\"{}\"/>",
        ScxmlElements::of(&document).name("data"),
        installer_id(text),
        xml_attribute_value(&installation)
    );
    apply(text, vec![installer_edit(&document, &install)?])
}

/// `text`, a `sce-static` document, as the ECMAScript document that means the
/// same to the Interpreter. `model` is `text` parsed — the places its
/// expressions were written are places in `text` — and judged.
///
/// A document under any other data model keeps its expressions as they are,
/// and is given the door of each event it reads through a schema
/// ([`install_doors`]).
fn lower_parsed(
    text: &str,
    model: &SCXMLModel,
    label: &str,
    base_dir: Option<&Path>,
) -> Result<String, Located<ForgeError>> {
    let refuse = |error: GenerateError| Located::in_file(ForgeError::from(error), label);
    // docs/adr/0107, D8: the Interpreter is a lane of the table of standard host
    // types, and a lowering is its build, so a machine that runs a type its
    // reference host does not serve is refused here, on the `<invoke>` that runs
    // it, under any data model, as a backend's build refuses it where its machine
    // is written. Asked of every document of a set and of each child lowered where
    // it stands, since each is lowered through here.
    crate::forge::standard_host::refuse_unserved(
        model,
        crate::forge::standard_host::HostLane::Interpreter,
    )
    .map_err(|refused| crate::locate_codegen_error(refused, label, model))?;
    // docs/adr/0109, D17: a build whose record bounds break a relation of the
    // table is refused whatever its lane, the Interpreter's among them.
    crate::forge::standard_host::refuse_broken_bound_relations(model)
        .map_err(|refused| crate::locate_codegen_error(refused, label, model))?;
    // docs/adr/0109, D0: the Interpreter is no lane that reads an enum field of
    // a typed host-run request, and a lowering is its build.
    crate::forge::standard_host::refuse_enum_request_fields(
        model,
        crate::forge::standard_host::HostLane::Interpreter,
    )
    .map_err(|refused| crate::locate_codegen_error(refused, label, model))?;
    // docs/adr/0109, D0 and D9: the Interpreter holds no record codec, so a
    // record signed or sealed by name is refused by name here too.
    crate::forge::payload_record::refuse_unread(
        model,
        crate::forge::standard_host::HostLane::Interpreter,
    )
    .map_err(|refused| crate::locate_codegen_error(refused, label, model))?;
    // docs/adr/0114, Scope: the Interpreter keeps no event journal, so a fact
    // said into one is refused by name here too.
    crate::forge::journal::refuse_unkept(model, crate::forge::standard_host::HostLane::Interpreter)
        .map_err(|refused| crate::locate_codegen_error(refused, label, model))?;
    // docs/adr/0238, step 8: nor the members of an open machine, so a person said to
    // stand no more is refused by name here too.
    crate::forge::revocation::refuse_unserved(
        model,
        crate::forge::standard_host::HostLane::Interpreter,
    )
    .map_err(|refused| crate::locate_codegen_error(refused, label, model))?;
    // docs/adr/0151, D10: what leaves a machine is certified on the Interpreter's
    // lane too, before its views are refused.
    crate::forge::view::flows::certify(model, label)
        .map_err(|refused| model.with_enclosing_anchor(refused))?;
    // docs/adr/0151, D11: the Interpreter prints no view's circuit, so a view a
    // machine holds is refused by name here too.
    crate::forge::view::held::refuse_unkept(
        model,
        crate::forge::standard_host::HostLane::Interpreter,
    )
    .map_err(|refused| crate::locate_codegen_error(refused, label, model))?;
    crate::forge::journal::refuse_facts_of_children(model)
        .map_err(|refused| crate::locate_codegen_error(refused, label, model))?;
    // docs/adr/0185, D8 and docs/adr/0163, D12: the Interpreter holds no
    // printer of a type's JSON binding and no reader of a text by the plan of
    // its grammar, so a print and a lift by a codec are refused by name here
    // too.
    crate::forge::print::refuse_unserved(model, crate::forge::standard_host::HostLane::Interpreter)
        .map_err(|refused| crate::locate_codegen_error(refused, label, model))?;
    // docs/adr/0170, the amendment of order step 6, item 11: the Interpreter has
    // no compiled body to call, so a statechart that imports a seam is refused
    // by name here too.
    crate::forge::seam_call::refuse_unserved(
        model,
        crate::forge::standard_host::HostLane::Interpreter,
    )
    .map_err(|refused| crate::locate_codegen_error(refused, label, model))?;
    if model.datamodel != Datamodel::SceStatic {
        return install_doors(text, model).map_err(refuse);
    }
    // A call that lends an imported algorithm a map is lowered here
    // (docs/adr/0108, D10, [`JsTarget::lends_maps`]): the algorithm it calls
    // takes the array, or the holder of the one it writes in place
    // ([`static_js_algorithm`]), so nothing is refused for it before the walk.
    // A composed value this lowering does not hold yet is refused by name, by
    // the one place that decides it, before this lowering reads the model, as
    // every other backend's is (docs/adr/0086, section 7.3).
    crate::forge::event_schema_check::check_composed_uses(
        model,
        label,
        crate::forge::event_schema_check::ComposedLowering::ECMASCRIPT,
    )?;
    // A call that takes a text or a byte string back from an imported
    // algorithm, or lends it a byte string, has no lowering here yet
    // ([`JsTarget`] lowers no text call): it is refused by name before the
    // algorithms the document calls are read, by the words every lane that
    // lowers none refuses it with.
    if let Some(scope) = StaticScope::of(model) {
        crate::forge::static_lowering::text_call_unlowered(
            &scope,
            LOWERED_DATAMODEL,
            crate::forge::static_lowering::TextCalls::Unlowered,
        )
        .map_err(refuse)?;
    }
    let LoweredCallees {
        called,
        aliases,
        installed,
    } = lowered_algorithms(model, base_dir, label)?;
    let elements = crate::nesting::document(text)
        .map(|document| ScxmlElements::of(&document))
        .map_err(|e| {
            refuse(GenerateError::unsupported(format!(
                "the document cannot be read again to be rewritten: {e}"
            )))
        })?;
    let target = JsTarget::new(called)
        .ordering_by(aliases)
        .writing_elements(elements)
        .reading_composed_payloads(model);
    let mut lowered = model.clone();
    let machine = crate::filters::to_pascal_case(model.name.clone());
    let lowering = lower(&mut lowered, &machine, &target).map_err(refuse)?;
    let mut edits = site_edits(&lowering.sites).map_err(refuse)?;
    edits.extend(element_edits(text, &lowering.elements).map_err(refuse)?);
    edits.extend(map_loop_edits(text, &lowering.keyed_loops).map_err(refuse)?);
    let whole_sends = whole_send_edits(text, &lowered).map_err(refuse)?;
    // The door of every event whose payload the machine reads: a schema of
    // entries' and a composed one's alike (docs/adr/0086, section 4.2).
    let mut read = lowering.payload_events.clone();
    read.extend(composed_read_events(&lowered, &target));
    let doors = door_records(&lowered, &read, &target.payloads).map_err(refuse)?;
    let library_call = format!("{RUNTIME_GLOBAL}.");
    // docs/adr/0172, D2 and D3: the inputs of a document that takes a turn's sample,
    // which the `<data>` that installs the library declares, so the library is
    // installed for a document that reads the instant alone too.
    let turn_inputs: Option<Vec<String>> = lowering
        .turn_sample
        .as_ref()
        .map(|sample| sample.inputs.iter().map(|input| input.id.clone()).collect());
    let needs_library = !doors.is_empty()
        || turn_inputs.is_some()
        || lowering
            .sites
            .iter()
            .map(|site| site.text.as_str())
            .chain(lowering.elements.iter().map(|e| e.text.as_str()))
            .chain(whole_sends.iter().map(|e| e.text.as_str()))
            .any(|text| text.contains(&library_call));
    edits.extend(whole_sends);
    edits.extend(
        document_edits(
            text,
            needs_library,
            &installed,
            &doors,
            turn_inputs.as_deref(),
        )
        .map_err(refuse)?,
    );
    edits.extend(child_edits(model, label, base_dir)?);
    edits.extend(src_edits(model).map_err(refuse)?);
    apply(text, edits).map_err(refuse)
}

/// The edits that make each `<invoke>` of `model` that names its child by `src`
/// name it by the file the child is written as in the set ([`lower_file_set`]):
/// `<stem>.scxml`, beside the invoking document. A `src` that says that already
/// is left as the author wrote it; any other — a path into another directory, a
/// `file:` one, a library name (`sce:std/...`) — is rewritten, so the lowered
/// parent starts the lowered child, and not the document the author named,
/// which the Interpreter would run untyped or not find.
///
/// The stem is kept, so the host that answers for the child
/// (`INativeActionHost::hostForChild`) is asked by the name it was asked by.
fn src_edits(model: &SCXMLModel) -> Result<Vec<Edit>, GenerateError> {
    let mut edits = Vec::new();
    for state in model.states.values() {
        for invoke in &state.invokes {
            let Invoke::Scxml(info) = invoke else {
                continue;
            };
            let Some(child) = src_child(info) else {
                continue;
            };
            let file_name = child.file_name();
            if child.written == file_name {
                continue;
            }
            let Some(written) = child.spelling.value() else {
                return Err(GenerateError::unsupported(format!(
                    "the `src` of the <invoke> in state `{}` has no place in the document to be \
                     rewritten at",
                    state.id
                )));
            };
            edits.push(Edit {
                range: written.range(),
                text: xml_attribute_value(&file_name),
            });
        }
    }
    Ok(edits)
}

/// The child an `<invoke>` names by `src`, as the set it is lowered in holds it
/// ([`lower_file_set`]).
struct SrcChild<'a> {
    /// Where the `src` was written, which [`src_edits`] rewrites.
    spelling: &'a AttributeSpelling,
    /// The `src` as the author wrote it, decoded.
    written: String,
    /// Where the child is read from, against the directory of the document that
    /// invokes it: a library name, read from the library, or the file the parse
    /// read the child from ([`ScxmlInvokeInfo::child_file_name`]) — the document
    /// the invoke's arguments were typed against and the generated backends start.
    source: String,
    /// The stem the child is written under, as `<stem>.scxml`: a file's
    /// `child_name`, or the library document's own stem.
    stem: String,
}

impl SrcChild<'_> {
    /// The name the child is written under in the set, and that the lowered
    /// `<invoke>` names it by.
    fn file_name(&self) -> String {
        format!("{}.scxml", self.stem)
    }
}

/// The child `info` names by `src`, or `None` for one that stands in the text of
/// the document that invokes it (written in `<content>`, lowered where it stands
/// by [`child_edits`]) and for a `src` that names no document — a Mesh peer
/// (`#<name>`), which [`unsupported_invoke`] refuses.
fn src_child(info: &ScxmlInvokeInfo) -> Option<SrcChild<'_>> {
    if info.inline_child_range.is_some() {
        return None;
    }
    let spelling = info.src_spelling.as_ref()?;
    let written = spelling.decoded()?.trim().to_string();
    if written.starts_with('#') {
        return None;
    }
    let (source, stem) = if crate::forge::stdlib::names_standard(Path::new(&written)) {
        let stem = Path::new(&written).file_stem()?.to_str()?.to_string();
        (written.clone(), stem)
    } else {
        (info.child_file_name()?, info.common.child_name.clone())
    };
    Some(SrcChild {
        spelling,
        written,
        source,
        stem,
    })
}

/// The edits that put each inline child session back where it stands in its
/// parent's text, lowered by the same walk as any document: the child is a
/// `sce-static` document of its own, with variables of its own that the values
/// an `<invoke>` hands it land in, and what the Interpreter runs for it is its
/// lowered text. A child under another data model is left as it was written.
///
/// The text the parser wrapped the child in begins with a prologue, which no
/// element has, so it is dropped before the child takes its place.
fn child_edits(
    model: &SCXMLModel,
    label: &str,
    base_dir: Option<&Path>,
) -> Result<Vec<Edit>, Located<ForgeError>> {
    let mut edits = Vec::new();
    for state in model.states.values() {
        for invoke in &state.invokes {
            let Invoke::Scxml(info) = invoke else {
                continue;
            };
            let (Some(child), Some(xml), Some(range)) = (
                info.inline_child.as_deref(),
                info.inline_child_xml.as_deref(),
                info.inline_child_range.clone(),
            ) else {
                continue;
            };
            let child_label = format!("{label}, <invoke id=\"{}\">", info.common.base.invoke_id);
            let lowered = lower_parsed(xml, child, &child_label, base_dir)?;
            if lowered == xml {
                continue;
            }
            let element = lowered
                .strip_prefix(crate::parser::INLINE_CHILD_DECLARATION)
                .unwrap_or(&lowered);
            edits.push(Edit {
                range,
                text: element.to_string(),
            });
        }
    }
    Ok(edits)
}

/// The algorithms a statechart calls, and the functions that have to be
/// installed for those calls to run.
struct LoweredCallees {
    /// Each imported algorithm's document name, and the symbol it is installed
    /// under.
    called: BTreeMap<String, String>,
    /// Each imported algorithm's alias, and the symbol it is installed under:
    /// the comparison a map's order names is named by its alias
    /// (docs/adr/0207, D1).
    aliases: BTreeMap<String, String>,
    /// Every function installed: the algorithms the statechart calls and, once
    /// each, every algorithm those call. A function looks its callee up by name
    /// when it runs, so the order they are installed in does not matter.
    installed: Vec<LoweredAlgorithm>,
}

/// Every algorithm `model` imports, read from beside the document and lowered,
/// with the algorithms those import in turn. The walk asks the target for each
/// call, so one that is not here is refused there.
///
/// Refused here, by name: an import with no directory to be read from, one that
/// cannot be read, one that is not an algorithm, one that calls itself, and
/// every construct of a body that has no lowering yet, each located in the
/// statechart, `label`; and, with the judge's own diagnostic located in the
/// algorithm's document, a body the judges every backend's route runs refuse
/// ([`static_js_algorithm::judge`]).
fn lowered_algorithms(
    model: &SCXMLModel,
    base_dir: Option<&Path>,
    label: &str,
) -> Result<LoweredCallees, Located<ForgeError>> {
    let refuse = |error: GenerateError| Located::in_file(ForgeError::from(error), label);
    let mut lowered = LoweredCallees {
        called: BTreeMap::new(),
        aliases: BTreeMap::new(),
        installed: Vec::new(),
    };
    let Some(scope) = StaticScope::of(model) else {
        return Ok(lowered);
    };
    for callee in &scope.callees {
        // A transform, condition, lookup, interpolation or validator a statechart
        // calls (docs/adr/0048) has no function in the Interpreter's library yet,
        // and is refused by its name rather than read as an algorithm.
        if !callee.kind.is_algorithm() {
            return Err(refuse(GenerateError::unsupported(format!(
                "`{}(…)`: a call of an imported {} has no ecmascript lowering yet",
                callee.alias,
                callee.kind.forge_kind()
            ))));
        }
        let what = |reason: &str| {
            GenerateError::unsupported(format!(
                "`{}(…)`: the algorithm it imports {reason}",
                callee.alias
            ))
        };
        let import = model
            .forge_imports
            .iter()
            .find(|i| i.alias == callee.alias && i.kind == ForgeKind::Algorithm)
            .ok_or_else(|| refuse(what("has no <sce:import> this lowering can read")))?;
        let dir = base_dir.ok_or_else(|| {
            refuse(what(
                "cannot be read: the document was given with no directory",
            ))
        })?;
        let read = read_algorithm(dir, import).ok_or_else(|| refuse(what("cannot be read")))?;
        let functions = algorithm_functions(read, label, &what, &mut Vec::new())?;
        lowered
            .called
            .insert(callee.document_name.clone(), functions[0].symbol.clone());
        lowered
            .aliases
            .insert(callee.alias.clone(), functions[0].symbol.clone());
        install(&mut lowered.installed, functions);
    }
    Ok(lowered)
}

/// An algorithm document, read to be lowered: its model, the directory the
/// imports it makes are resolved from, and the label a refusal of the document
/// itself is located in, the path it was read from. The model of a document
/// reads an algorithm it calls the same way (`sce_gen_formal::formal`).
pub struct ReadAlgorithm {
    pub parsed: ParsedForge,
    pub dir: PathBuf,
    pub(crate) label: String,
}

/// The document `import` names, read from `base_dir`. `None` for one that
/// cannot be read, which the caller words in its own name for the document.
pub fn read_algorithm(base_dir: &Path, import: &ForgeImport) -> Option<ReadAlgorithm> {
    let crate::forge::import_source::Imported { source, parsed } =
        crate::forge::import_source::imported(base_dir, import).ok()?;
    let parsed = parsed?;
    let dir = source
        .path
        .parent()
        .map_or_else(|| base_dir.to_path_buf(), Path::to_path_buf);
    let label = source.label().diagnostic_label.to_string();
    Some(ReadAlgorithm { parsed, dir, label })
}

/// `more` added to `into`, a symbol installed once.
fn install(into: &mut Vec<LoweredAlgorithm>, more: Vec<LoweredAlgorithm>) {
    for function in more {
        if !into.iter().any(|held| held.symbol == function.symbol) {
            into.push(function);
        }
    }
}

/// The algorithm `read` is, as the function it becomes, followed by the
/// functions of every algorithm it imports, and theirs. The first is the
/// document's own. `what` words a refusal in the caller's own name for the
/// document, and a refusal of this lowering is located where the caller is,
/// `caller`; what the judge refuses of a body ([`static_js_algorithm::judge`])
/// is the document's own fault, and is located in the document.
///
/// `visiting` holds the symbols being lowered above this one, so an algorithm
/// that imports itself, however far round, is refused rather than followed
/// forever (v1 forbids recursion, SCE_FORGE.md §4.12).
fn algorithm_functions(
    read: ReadAlgorithm,
    caller: &str,
    what: &dyn Fn(&str) -> GenerateError,
    visiting: &mut Vec<String>,
) -> Result<Vec<LoweredAlgorithm>, Located<ForgeError>> {
    let refuse = |error: ForgeError| Located::in_file(error, caller);
    let ReadAlgorithm { parsed, dir, label } = read;
    let ForgeDocument::Algorithm(algorithm) = parsed.document else {
        return Err(refuse(what("is not an algorithm").into()));
    };
    let symbol = static_js_algorithm::symbol(&algorithm.name);
    if visiting.contains(&symbol) {
        return Err(refuse(
            what("imports itself, which an algorithm may not").into(),
        ));
    }
    visiting.push(symbol.clone());
    let imports = static_js_algorithm::Imports::resolve(&algorithm.name, &parsed.imports, &dir)
        .map_err(|error| refuse(error.into()))?;
    static_js_algorithm::judge(&algorithm, &imports)
        .map_err(|error| Located::in_file(error, label.as_str()))?;
    let mut functions = vec![LoweredAlgorithm {
        symbol,
        function: static_js_algorithm::lower(&algorithm, &imports).map_err(refuse)?,
    }];
    for import in parsed
        .imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Algorithm)
    {
        let callee = read_algorithm(&dir, import).ok_or_else(|| {
            refuse(what(&format!("imports `{}`, which cannot be read", import.alias)).into())
        })?;
        install(
            &mut functions,
            algorithm_functions(callee, caller, what, visiting)?,
        );
    }
    visiting.pop();
    Ok(functions)
}

/// An algorithm document lowered on its own, for a caller that runs it in a
/// script engine and not from a statechart: the differential check that holds
/// the Interpreter to the numerical conformance cases (E11) is one.
#[derive(Debug, Clone)]
pub struct LoweredAlgorithmDocument {
    /// The name it is installed under: `$SceStatic.algorithms.<symbol>`.
    pub symbol: String,
    /// The expression that installs the runtime library and the algorithm —
    /// the one a lowered statechart holds in its first `<data>`.
    pub install: String,
}

/// The algorithm document `document` names — an `sce:std/...` document, or a
/// path — lowered as a statechart's import of it would be, and refused for the
/// same reasons: an import it cannot read, or a construct with no lowering yet.
/// A refusal names the construct. The algorithms it imports are installed
/// beside it.
pub fn lower_algorithm_document(
    document: &str,
) -> Result<LoweredAlgorithmDocument, Located<ForgeError>> {
    let refuse = |error: GenerateError| Located::in_file(ForgeError::from(error), document);
    let path = crate::forge::stdlib::resolve(Path::new("."), document);
    let content = if crate::forge::stdlib::names_standard(&path) {
        crate::forge::stdlib::lookup(&path)
            .map(str::to_string)
            .ok_or_else(|| {
                refuse(GenerateError::unsupported(format!(
                    "`{document}` names no document of the standard library"
                )))
            })?
    } else {
        std::fs::read_to_string(&path).map_err(|error| {
            refuse(GenerateError::unsupported(format!(
                "`{document}` cannot be read: {error}"
            )))
        })?
    };
    let identifier = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("unknown");
    let parsed = crate::forge::parser::parse_forge_with_imports(
        &content,
        crate::DocumentLabel {
            identifier,
            diagnostic_label: document,
        },
    )?
    .ok_or_else(|| {
        refuse(GenerateError::unsupported(format!(
            "`{document}` is a statechart, not an algorithm"
        )))
    })?;
    let dir = path
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    // docs/adr/0166, D6: the root document held to the arguments the command
    // line gives it. A generic with a parameter given none lowers nothing; a
    // generic given every argument is lowered as the instance they make, read
    // from the generic's directory, as each lane generates it; a written
    // document is lowered as it is.
    let parsed = match crate::forge::type_param::hold_root(&parsed, &content, document, &dir)? {
        Some(instance) => instance.parsed,
        None => parsed,
    };
    let what =
        |reason: &str| GenerateError::unsupported(format!("`{document}`: the document {reason}"));
    let read = ReadAlgorithm {
        parsed,
        dir,
        label: document.to_string(),
    };
    let functions = algorithm_functions(read, document, &what, &mut Vec::new())?;
    Ok(LoweredAlgorithmDocument {
        symbol: functions[0].symbol.clone(),
        install: runtime_expression(&functions),
    })
}

/// The document `path` names, lowered for the Interpreter — through the same
/// reading `generate` gives it, so `<xi:include>` and `<sce:use>` are expanded
/// and the imports beside it are resolved. The lowered document is the
/// expanded one, and stands alone.
///
/// A document with an `<invoke>` that starts a document of its own — a child
/// named by `src`, or a candidate of a hybrid one — is refused: the lowered
/// children are other files, which [`lower_file_set`] returns.
pub fn lower_file(path: &str, include_dirs: Vec<PathBuf>) -> Result<String, Located<ForgeError>> {
    let mut set = lower_file_set(path, include_dirs)?;
    if set.len() > 1 {
        return Err(Located::in_file(
            ForgeError::from(GenerateError::unsupported(format!(
                "an <invoke> starts a document of its own (a child named by `src`, or a \
                 candidate of a hybrid <invoke>), so the lowering is {} documents that stand \
                 in one directory; ask for the set (`--out-dir`)",
                set.len()
            ))),
            path,
        ));
    }
    Ok(set.remove(0).text)
}

/// A document lowered for the Interpreter, under the name it is read by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoweredDocument {
    /// The file name the document is written as, in the directory the set it is
    /// part of stands in.
    pub file_name: String,
    /// The lowered document.
    pub text: String,
}

/// The document `path` names, lowered as [`lower_file`] lowers it, with every
/// document it may start that does not stand in its text (`Started`) — each
/// lowered the same way, and so the ones those start. The first is the
/// document asked for, under the name it has; `path` may name a statechart of
/// the standard library (`sce:std/...`), which is read from the library.
///
/// The Interpreter loads a child of its own document at run time, from beside
/// the invoking one, so each is written under `<stem>.scxml` and the directory
/// the set stands in together is what a run needs. A hybrid `<invoke>`'s lowered
/// `srcexpr` answers that name for the candidate the value names
/// ([`JsTarget::hybrid_src_site`]), and the `src` of a child named by it is
/// rewritten to that name where it says another (`src_edits`). A document
/// reached twice, by two invokes or two documents of the set, is lowered once.
///
/// Refused by name: two documents, however far apart in the set, with one stem
/// — the name a lowered one is written under, and what it is started by.
pub fn lower_file_set(
    path: &str,
    include_dirs: Vec<PathBuf>,
) -> Result<Vec<LoweredDocument>, Located<ForgeError>> {
    let root = PathBuf::from(path);
    let root_name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
        .to_string();
    let mut claimed: BTreeMap<String, PathBuf> = BTreeMap::new();
    claimed.insert(root_name.clone(), root.clone());
    let mut pending = std::collections::VecDeque::from([(root, root_name)]);
    let mut documents = Vec::new();
    while let Some((source, file_name)) = pending.pop_front() {
        let label = source.to_string_lossy().into_owned();
        let (text, started) = lower_one(&label, include_dirs.clone())?;
        documents.push(LoweredDocument { file_name, text });
        for Started { source: next, stem } in started {
            let name = format!("{stem}.scxml");
            match claimed.get(&name) {
                Some(held) if same_document(held, &next) => {}
                Some(held) => {
                    return Err(Located::in_file(
                        ForgeError::from(GenerateError::unsupported(format!(
                            "`{}` and `{}` have the one stem `{stem}`: a document a lowered one \
                             starts — a child named by `src`, or a candidate of a hybrid \
                             <invoke> — is written under its stem and started by that name, \
                             so the two cannot stand in one directory",
                            held.display(),
                            next.display(),
                        ))),
                        &label,
                    ));
                }
                None => {
                    claimed.insert(name.clone(), next.clone());
                    pending.push_back((next, name));
                }
            }
        }
    }
    Ok(documents)
}

/// A document a lowered one may start that does not stand in its text: a child
/// named by `src` ([`src_child`]), or a candidate of a hybrid `<invoke>`
/// (`sce:candidates`).
struct Started {
    /// Where it is read from: a file, or a library name (`sce:std/...`).
    source: PathBuf,
    /// The stem it is written under, as `<stem>.scxml`.
    stem: String,
}

/// The document `path` names, lowered, and every document it may start that
/// does not stand in its text ([`started_documents`]).
fn lower_one(
    path: &str,
    include_dirs: Vec<PathBuf>,
) -> Result<(String, Vec<Started>), Located<ForgeError>> {
    let mut parser = crate::parser::SCXMLParser::new().with_include_dirs(include_dirs);
    let model = parser.parse_file(path)?;
    let expanded = model
        .authored_positions
        .as_ref()
        .map(|positions| positions.expanded.clone())
        .ok_or_else(|| {
            Located::in_file(
                ForgeError::from(GenerateError::unsupported(
                    "the parse kept no text of the document to be rewritten".to_string(),
                )),
                path,
            )
        })?;
    let text = lower_parsed(&expanded, &model, path, Path::new(path).parent())?;
    let mut started = Vec::new();
    let dir = Path::new(path).parent().unwrap_or_else(|| Path::new("."));
    started_documents(&model, dir, &mut started);
    Ok((text, started))
}

/// Every document an `<invoke>` of `model` may start that does not stand in its
/// text — a child named by `src` and each candidate of a hybrid `<invoke>` —
/// in a child session written inline in it too, which is read from the same
/// directory. `base_dir` is the directory of the document `model` was read
/// from; a library name resolves inside the library, wherever that is
/// (`crate::forge::stdlib::resolve`). A document under another data model is
/// not lowered, so what its invokes start is not either.
fn started_documents(model: &SCXMLModel, base_dir: &Path, into: &mut Vec<Started>) {
    if model.datamodel != Datamodel::SceStatic {
        return;
    }
    for state in model.states.values() {
        for invoke in &state.invokes {
            match invoke {
                Invoke::Hybrid(info) => {
                    into.extend(info.candidates.iter().map(|candidate| Started {
                        source: base_dir.join(&candidate.path),
                        stem: candidate.stem.clone(),
                    }));
                }
                Invoke::Scxml(info) => {
                    match (info.inline_child.as_deref(), &info.inline_child_range) {
                        (Some(child), Some(_)) => started_documents(child, base_dir, into),
                        _ => into.extend(src_child(info).map(|child| Started {
                            source: crate::forge::stdlib::resolve(base_dir, &child.source),
                            stem: child.stem,
                        })),
                    }
                }
                _ => {}
            }
        }
    }
}

/// Whether `a` and `b` name one document: the same path, one the file system
/// resolves to the same place, or one statechart of the standard library
/// however its name is spelled (`crate::forge::stdlib::identity`).
fn same_document(a: &Path, b: &Path) -> bool {
    a == b || crate::forge::stdlib::identity(a) == crate::forge::stdlib::identity(b)
}

/// `text`, a document read from memory, lowered for the Interpreter. Nothing
/// beside it is resolved: no include, no import, and no document an `<invoke>`
/// of it starts, so one that starts a document of its own is refused by name —
/// [`lower_documents`] lowers it with the documents it starts.
pub fn lower_source(text: &str, name: &str) -> Result<String, Located<ForgeError>> {
    let model = crate::parser::SCXMLParser::new().parse_string(text, name)?;
    let mut started = Vec::new();
    started_documents(&model, Path::new("."), &mut started);
    if let Some(Started { stem, .. }) = started.first() {
        return Err(Located::in_file(
            ForgeError::from(GenerateError::unsupported(format!(
                "an <invoke> starts the document `{stem}` of its own, which a document lowered \
                 from memory alone has nothing beside it to lower from; lower the documents it \
                 starts with it"
            ))),
            name,
        ));
    }
    lower_parsed(text, &model, name, None)
}

/// The directory a set of documents held in memory stands in for the lowering
/// that reads them as files. It is a name and no place: nothing is opened there.
const MEMORY_DIR: &str = "/sce-memory";

/// The document `root` names, lowered as [`lower_file_set`] lowers a file, from
/// `documents` held in memory: each is named by its path beside the others, and
/// `root` is one of them. Everything the lowering reads beside the document — an
/// imported algorithm, an include, a child named by `src`, a candidate of a
/// hybrid `<invoke>` — is read
/// from the set, so a caller with no file system (the codegen WASM) gets what a
/// caller with one does. A name the set lacks is a file that is not there.
///
/// The standard library (`sce:std/...`) is built in and needs no entry.
pub fn lower_documents(
    root: &str,
    documents: &BTreeMap<String, String>,
) -> Result<Vec<LoweredDocument>, Located<ForgeError>> {
    let base = Path::new(MEMORY_DIR);
    let held = documents
        .iter()
        .map(|(name, text)| (base.join(name), text.clone()));
    crate::confine::with_documents(held, || {
        lower_file_set(&base.join(root).to_string_lossy(), Vec::new())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::expr::CheckedOp;

    /// Whether the library implements `op` as a method of each integer type.
    /// Exhaustive on purpose: a new [`CheckedOp`] breaks this match, and the
    /// author is pointed at the library that has to gain the method.
    fn is_integer_method(op: CheckedOp) -> bool {
        match op {
            CheckedOp::Add
            | CheckedOp::Sub
            | CheckedOp::Mul
            | CheckedOp::Div
            | CheckedOp::Rem
            | CheckedOp::Neg
            | CheckedOp::Narrow
            | CheckedOp::Shl
            | CheckedOp::Shr
            | CheckedOp::UShr => true,
            // A read of a collection, not of an integer type.
            CheckedOp::Index => false,
        }
    }

    const EVERY_OP: [CheckedOp; 11] = [
        CheckedOp::Add,
        CheckedOp::Sub,
        CheckedOp::Mul,
        CheckedOp::Div,
        CheckedOp::Rem,
        CheckedOp::Neg,
        CheckedOp::Narrow,
        CheckedOp::Index,
        CheckedOp::Shl,
        CheckedOp::Shr,
        CheckedOp::UShr,
    ];

    /// The emitter and the library are two halves of one contract: every name
    /// the emitter can write is one the library defines.
    #[test]
    fn the_library_defines_every_name_the_emitter_writes() {
        let text = runtime_expression(&[]);
        for op in EVERY_OP {
            let method = format!("{}: function", op.helper());
            if is_integer_method(op) {
                assert!(text.contains(&method), "no `{method}` in the library");
            }
        }
        for member in [
            "at: function",
            "round: function",
            "field: field",
            // The whole data of an event whose schema holds a composed value
            // (`JsTarget::reading_composed_payloads`).
            "payload: payload",
            "out: function",
            "extend: function",
            "candidate: function",
            // An optional value (docs/adr/0055): `x ?? d`, and a present value
            // held to a bound or written for the wire, absence kept.
            "otherwise: function",
            "mapPresent: function",
            // A map or a set (docs/adr/0108): the text of a key, the reads the
            // expression lowering writes and the statements `map_write` writes.
            "keyText: keyText",
            // An input the host provides (docs/adr/0172, D4), read from the turn's
            // sample (`JsTarget::input_read`).
            "input: input",
            "mapHas: function",
            "mapGet: function",
            "mapPut: mapPut",
            "mapPutOrFail: function",
            "mapRemove: mapRemove",
            // A text buffer (docs/adr/0184, D3): a text appended whole, and a
            // code point as its character, checked in a may-fail body.
            "appendText: appendText",
            "appendCodePoint: function",
            "appendScalar: function",
            // Two texts ordered by their code points (docs/adr/0151, D2), which
            // `emit_js` writes for `<`, `<=`, `>` and `>=` between texts.
            "textOrder: textOrder",
            // A text made a regular expression by `regexp(t)` (docs/adr/0149, D3).
            "regexp: function",
        ] {
            assert!(text.contains(member), "no `{member}` in the library");
        }
        // The bitwise operators are written as the library's, at the width of
        // the operation.
        for method in ["and", "or", "xor", "not", "shl", "shr", "ushr"] {
            let declared = format!("{method}: function");
            assert!(text.contains(&declared), "no `{declared}` in the library");
        }
        // A composed type is written as the descriptor docs/adr/0086 section
        // 4.3 names, an object whose one key is its constructor: `field` knows
        // each, among them the union that reads a tag and then its case's record,
        // and reads the part of the type each names. The emitter writes
        // an optional payload field's type `{optional: T}`
        // (`payload_optional_read`), read as absent for a delivered `null` and
        // as `T` at the same path otherwise.
        assert!(
            text.contains(
                "var keys = ['optional', 'list', 'record', 'union', 'string', 'bytes', 'regexp'];"
            ),
            "`field` knows no constructor of a type descriptor"
        );
        assert!(
            text.contains(
                "return value === null ? null : readValue(value, type.optional, path, pointer);"
            ),
            "`field` reads no type written {{optional: T}}"
        );
        for part in [
            "type.list",
            "type.max",
            // A list's lower count (docs/adr/0086, section 15).
            "type.min",
            "type.record",
            "type.defaults",
            "type.string",
            "type.bytes",
            // A regular expression's length and the states its automaton may
            // hold (docs/adr/0149, D3).
            "type.regexp",
            "type.states",
        ] {
            assert!(
                text.contains(part),
                "`field` reads no `{part}` of a type descriptor"
            );
        }
        // Every type a payload field is read at is one `field` knows: the
        // integer types by their range, the rest by name.
        for kind in ["float32", "float64", "bool", "string", "bytes"] {
            assert!(
                text.contains(&format!("'{kind}'")),
                "`field` has no reader for `{kind}`"
            );
        }
        for signed in [false, true] {
            for bits in INTEGER_WIDTHS {
                let prefix = if signed { 'I' } else { 'U' };
                let declared = format!("{prefix}{bits}: integer({signed}, {bits})");
                assert!(text.contains(&declared), "no `{declared}` in the library");
            }
        }
    }

    /// The library is one expression that binds [`RUNTIME_GLOBAL`] and puts
    /// nothing else in the script engine's global scope, and whose value — the
    /// one the `<data>` holds — is a flag: a value with function members does
    /// not survive the Interpreter's script boundary.
    #[test]
    fn the_library_is_one_self_contained_expression() {
        let text = runtime_expression(&[]);
        assert!(
            text.starts_with(&format!(
                "(function () {{ globalThis.{RUNTIME_GLOBAL} = (function ("
            )),
            "{text}"
        );
        assert!(text.ends_with("); return true; })()"), "{text}");
        assert!(!text.contains('\n'));
        assert!(
            !text.contains("/*"),
            "the comments explain the source and do not ship in every document"
        );
    }

    /// The library sits in an XML attribute whose line breaks a parser
    /// normalises, and is joined onto one line above: a `//` comment would
    /// take the rest of the library with it.
    #[test]
    fn the_library_survives_being_put_on_one_line() {
        assert!(
            !RUNTIME_SOURCE.contains("//"),
            "a line comment in sce_static.js comments out everything after it once the \
             lines are joined"
        );
        // No line break is doing the work of a semicolon: a line that ends a
        // statement without one would run into the next once they are joined.
        let code = without_block_comments(RUNTIME_SOURCE);
        let closing = format!("}})({})", library_parameters().join(", "));
        for line in code.lines().map(str::trim).filter(|line| !line.is_empty()) {
            assert!(
                line == closing || line.ends_with(['{', '}', ';', ',']),
                "`{line}` ends in neither a brace, a comma nor a semicolon"
            );
        }
    }

    /// The parameters of the function the library is: the objects of the
    /// language it reads, each handed in as it stands when the library is
    /// installed.
    fn library_parameters() -> Vec<&'static str> {
        let code = without_block_comments(RUNTIME_SOURCE);
        let opening = RUNTIME_SOURCE
            .lines()
            .next()
            .expect("the library has a first line");
        assert!(
            code.trim_start().starts_with(opening),
            "the library opens with the function it is: {opening}"
        );
        opening
            .strip_prefix("(function (")
            .and_then(|rest| rest.strip_suffix(") {"))
            .unwrap_or_else(|| panic!("`{opening}` opens no function"))
            .split(", ")
            .collect()
    }

    /// docs/adr/0213, D11: the library is handed each object of the language
    /// it reads, in the order it names them, and the last line of its source
    /// is the call that hands them; each object the lowered text reads is one
    /// of them and a member of the library under its own name. Turns red where
    /// the library is called with other objects than it names, and where a
    /// member the lowered text reads is not the object the library was handed.
    #[test]
    fn the_library_is_handed_the_objects_of_the_language_and_holds_those_the_lowered_text_reads() {
        let parameters = library_parameters();
        let closing = format!("}})({})", parameters.join(", "));
        assert_eq!(
            RUNTIME_SOURCE.lines().next_back(),
            Some(closing.as_str()),
            "the library is called with the objects it names"
        );
        let mut sorted = parameters.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), parameters.len(), "{parameters:?}");
        let text = runtime_expression(&[]);
        for held in [
            HELD_BIGINT,
            HELD_ERROR,
            HELD_IN,
            HELD_MATH,
            HELD_NUMBER,
            HELD_STRING,
        ] {
            let object = held
                .strip_prefix(RUNTIME_GLOBAL)
                .and_then(|member| member.strip_prefix('.'))
                .unwrap_or_else(|| panic!("{held} is no member of the library"));
            assert!(
                parameters.contains(&object),
                "{object} is not handed to the library: {parameters:?}"
            );
            assert!(
                text.contains(&format!(" {object}: {object}")),
                "the library holds no `{object}`"
            );
            assert!(
                !crate::scxml_identifier::is_code_identifier(held),
                "{held} is a name a document can give"
            );
        }
    }

    /// docs/adr/0213, D11: a variable may be named as an object of the language.
    /// The document lowers, the `<data>` that installs the library is its
    /// first, so the library takes the object before the variable is
    /// initialised, and the lowered text reads the object as the library
    /// holds it and the variable by its own name. Turns red where the lowered
    /// text reads the object by the name the variable has, and where the
    /// lowering refuses such a variable.
    #[test]
    fn a_variable_may_be_named_as_an_object_of_the_language() {
        for name in ["Math", "String", "Number", "BigInt", "Error"] {
            let named = COUNTER
                .replace("refusals", name)
                .replace("level + 3", &format!("{name} / 2"));
            let out = lowered(&named);
            assert!(
                out.contains(&format!(
                    r#"<assign location="level" expr="{HELD_MATH}.trunc({name} / 2)"/>"#
                )),
                "{name}: the division reads the object as the library holds it: {out}"
            );
            assert!(
                out.contains(&format!(
                    r#"<assign location="{name}" expr="{RUNTIME_GLOBAL}.U8.add({name}, 1)"/>"#
                )),
                "{name}: {out}"
            );
            // A rewritten attribute is written with its quotes escaped
            // ([`xml_attribute_value`]).
            assert!(
                out.contains(&format!(r#"cond="{HELD_IN}(&apos;idle&apos;)""#)),
                "{name}: the predicate is read as the library holds it: {out}"
            );
            let document = crate::nesting::document(&out).expect("well-formed");
            // However the division is lowered, a member or a call of the object
            // is written as the library's: outside the installer the name alone
            // is the variable.
            let object = format!("{RUNTIME_GLOBAL}.{name}");
            for element in document.descendants().filter(|n| n.is_element()) {
                if element.attribute("id") == Some(RUNTIME_DATA_ID) {
                    continue;
                }
                for attribute in element.attributes() {
                    let beside = attribute.value().replace(&object, "");
                    assert!(
                        !beside.contains(&format!("{name}."))
                            && !beside.contains(&format!("{name}(")),
                        "{name}: `{}` reads the object by the variable's name",
                        attribute.value()
                    );
                }
            }
            let ids: Vec<&str> = document
                .descendants()
                .filter(|n| is_scxml_element(n, "data"))
                .filter_map(|n| n.attribute("id"))
                .collect();
            assert_eq!(ids, [RUNTIME_DATA_ID, "level", name], "{out}");
        }
    }

    /// A document that reads the library and declares no `<data>` is given a
    /// `<datamodel>` that holds the installer, before its first element: a
    /// guard that asks `In()` reads the predicate as the library holds it.
    /// Turns red where such a document is refused, or left to read `In` by
    /// its name.
    #[test]
    fn a_document_that_declares_no_data_is_given_the_installer() {
        const BARE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="bare">
  <state id="idle">
    <transition event="stop" cond="In('idle')" target="done"/>
  </state>
  <final id="done"/>
</scxml>"#;
        let out = lower_source(BARE, "bare").unwrap_or_else(|e| panic!("does not lower: {e:?}"));
        let installer = format!(
            "<datamodel><data id=\"{RUNTIME_DATA_ID}\" expr=\"{}\"/></datamodel>\n  <state id=\"idle\">",
            xml_attribute_value(&runtime_expression(&[]))
        );
        assert!(out.contains(&installer), "{out}");
        assert!(
            out.contains(&format!(r#"cond="{HELD_IN}(&apos;idle&apos;)""#)),
            "{out}"
        );
    }

    /// The library reads a JSON text to the depth every runtime reads one to
    /// (docs/adr/0087, "Amendment (2026-12-25)"), which it spells as a number
    /// of its own: red where either of the two is changed without the other.
    #[test]
    fn the_library_reads_a_text_to_the_depth_every_runtime_does() {
        let code = without_block_comments(RUNTIME_SOURCE);
        let bound = format!(
            "var JSON_MAX_DEPTH = {};",
            crate::forge::json_depth::MAX_DEPTH
        );
        assert!(code.contains(&bound), "no `{bound}` in sce_static.js");
    }

    /// `max` and `min` (SCE_FORGE.md §3.4.2) are members of every width the
    /// library builds, which the lowering names (`$SceStatic.U32.max`), and each
    /// reads its operands exactly, so a 64-bit BigInt is compared as one.
    #[test]
    fn the_library_holds_max_and_min_at_every_width() {
        let code = without_block_comments(RUNTIME_SOURCE);
        for member in [
            "max: function (a, b) { return greater(a, b); },",
            "min: function (a, b) { return lesser(a, b); },",
        ] {
            assert!(code.contains(member), "no `{member}` in sce_static.js");
        }
        // Each reads its operands through `exact`, a BigInt, so a 64-bit
        // value past the safe integers is compared as the integer it is.
        for helper in [
            "function greater(a, b) {\n      var x = exact(a);\n      var y = exact(b);",
            "function lesser(a, b) {\n      var x = exact(a);\n      var y = exact(b);",
        ] {
            assert!(code.contains(helper), "no `{helper}` in sce_static.js");
        }
    }

    /// Two texts are ordered by their code points, a prefix first (docs/adr/0151,
    /// D2), as every generated backend orders their UTF-8 bytes. The language's
    /// `<` compares UTF-16 units, which order a code point past U+FFFF before
    /// one from U+E000 to U+FFFF, so `textOrder` takes the first units that
    /// differ as their code points are ordered: as they are, unless exactly one
    /// is half of a pair, which is then the greater. Turns red where the pair's
    /// arm is taken out and the units are compared as they are.
    #[test]
    fn the_library_orders_two_texts_by_their_code_points() {
        let code = without_block_comments(RUNTIME_SOURCE);
        for part in [
            "function textOrder(a, b) {",
            "var xPaired = x >= 0xD800 && x <= 0xDFFF;",
            "var yPaired = y >= 0xD800 && y <= 0xDFFF;",
            "if (xPaired === yPaired) {\n          return x < y ? -1 : 1;\n        }\n        return xPaired ? 1 : -1;",
            "if (a.length === b.length) {\n      return 0;\n    }\n    return a.length < b.length ? -1 : 1;",
            "textOrder: textOrder,",
        ] {
            assert!(code.contains(part), "no `{part}` in sce_static.js");
        }
    }

    /// A caller that compares this engine with a generated backend reads the
    /// failure's name, so each name a backend reports (SCE_FORGE.md 3.4.1) has
    /// a place in the library that throws it, and the one the Interpreter adds
    /// — an integer a Number cannot hold — is named too.
    #[test]
    fn every_failure_of_the_library_names_itself() {
        let code = without_block_comments(RUNTIME_SOURCE);
        for name in [
            "overflow",
            "divide-by-zero",
            "precondition",
            "out-of-range",
            "capacity-exceeded",
            "invalid-regexp",
            "regexp-too-large",
            "unrepresentable",
        ] {
            assert!(
                code.contains(&format!(", '{name}');")),
                "no `fail(…, '{name}')` in sce_static.js"
            );
        }
    }

    /// An algorithm document on its own is lowered as a statechart's import of
    /// it would be, under the name it is installed by.
    #[test]
    fn an_algorithm_document_is_lowered_on_its_own() {
        let lowered = lower_algorithm_document("sce:std/time/second_of_day.scxml").expect("lowers");
        assert_eq!(lowered.symbol, "second_of_day");
        assert!(
            lowered
                .install
                .contains("$SceStatic.algorithms.second_of_day = function"),
            "{}",
            lowered.install
        );
        assert!(!lowered.install.contains('\n'));
    }

    /// An algorithm that calls another is lowered with it, and with what that
    /// one calls: every function is installed beside the one the document names,
    /// once, under its own symbol.
    #[test]
    fn the_algorithms_an_algorithm_calls_are_installed_beside_it() {
        let lowered =
            lower_algorithm_document("sce:std/time/days_from_civil.scxml").expect("lowers");
        assert_eq!(lowered.symbol, "days_from_civil");
        for symbol in ["days_from_civil", "days_in_month", "is_leap_year"] {
            let installed = format!("$SceStatic.algorithms.{symbol} = function");
            assert_eq!(
                lowered.install.matches(&installed).count(),
                1,
                "`{symbol}` is installed once: {}",
                lowered.install
            );
        }
    }

    /// The reasons an import of the document is refused are the reasons the
    /// document is: what is not there is named.
    #[test]
    fn an_algorithm_document_that_is_not_there_is_refused_by_name() {
        let absent = lower_algorithm_document("sce:std/time/no_such_document.scxml")
            .expect_err("no such document");
        assert!(
            format!("{absent:?}").contains("names no document of the standard library"),
            "{absent:?}"
        );
    }

    const COUNTER: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="counter">
  <!-- kept as written -->
  <datamodel>
    <data id="level" sce:type="uint8" expr="250"/>
    <data id="refusals" sce:type="uint8" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="bump" cond="level &lt; 255" target="idle">
      <assign location="level" expr="level + 3"/>
      <if cond="level === 253">
        <log label="at" expr="'253'"/>
      <elseif cond="level > 250"/>
        <assign location="refusals" expr="refusals + 1"/>
      </if>
    </transition>
    <transition event="stop" cond="In('idle')" target="done"/>
  </state>
  <final id="done"/>
</scxml>"#;

    fn lowered(document: &str) -> String {
        lower_source(document, "counter").unwrap_or_else(|e| panic!("does not lower: {e:?}"))
    }

    fn refusal(document: &str) -> String {
        format!(
            "{:?}",
            lower_source(document, "counter").expect_err("must be refused")
        )
    }

    /// The lowered document is the author's, expression by expression: the
    /// data model, the library, and each checked operation differ, and
    /// nothing else does.
    #[test]
    fn only_the_expressions_and_the_data_model_differ() {
        let out = lowered(COUNTER);
        assert!(out.contains(r#"datamodel="ecmascript""#), "{out}");
        assert!(!out.contains(r#"datamodel="sce-static""#), "{out}");
        assert!(
            out.contains(r#"expr="$SceStatic.U8.add(level, 3)""#),
            "the assignment is checked at its width: {out}"
        );
        assert!(out.contains("<!-- kept as written -->"), "{out}");
        assert!(
            out.contains(r#"sce:type="uint8" expr="250""#),
            "an initial value that lowered to itself is untouched: {out}"
        );
        // Undoing the three kinds of edit gives the input back byte for byte:
        // the data model, each checked operation, and the predicate, which is
        // read as the library holds it ([`HELD_IN`]).
        let undone = out
            .replace(r#"datamodel="ecmascript""#, r#"datamodel="sce-static""#)
            .replace(
                r#"cond="$SceStatic.In(&apos;idle&apos;)""#,
                r#"cond="In('idle')""#,
            )
            .replace(
                r#"expr="$SceStatic.U8.add(level, 3)""#,
                r#"expr="level + 3""#,
            )
            .replace(
                r#"expr="$SceStatic.U8.add(refusals, 1)""#,
                r#"expr="refusals + 1""#,
            );
        let library = format!(
            "<data id=\"{RUNTIME_DATA_ID}\" expr=\"{}\"/>\n    ",
            xml_attribute_value(&runtime_expression(&[]))
        );
        assert_eq!(undone.replacen(&library, "", 1), COUNTER);
    }

    /// The lowered document is well-formed and its data model is the one the
    /// Interpreter runs: reading it back is what the Interpreter does.
    #[test]
    fn the_lowered_document_reads_back_as_an_ecmascript_document() {
        let out = lowered(COUNTER);
        let document = crate::nesting::document(&out).expect("well-formed");
        let root = document.root_element();
        assert_eq!(root.attribute("datamodel"), Some("ecmascript"));
        let first = root
            .children()
            .find(|n| is_scxml_element(n, "datamodel"))
            .and_then(|d| d.children().find(|n| is_scxml_element(n, "data")))
            .expect("a first <data>");
        assert_eq!(
            first.attribute("id"),
            Some(RUNTIME_DATA_ID),
            "the library is installed before every other <data>"
        );
        assert_eq!(
            first.attribute("expr"),
            Some(runtime_expression(&[]).as_str())
        );
        let condition = root
            .descendants()
            .find(|n| is_scxml_element(n, "transition") && n.attribute("event") == Some("bump"))
            .and_then(|t| t.attribute("cond"))
            .expect("the guard");
        assert_eq!(condition, "level < 255", "a guard the walk left as written");
    }

    /// A document under another data model keeps its expressions, and one that
    /// reads no payload through a schema has no door to install either.
    #[test]
    fn a_document_under_another_data_model_is_returned_as_it_is() {
        let ecmascript = COUNTER
            .replace(r#"datamodel="sce-static""#, r#"datamodel="ecmascript""#)
            .replace(r#" sce:type="uint8""#, "");
        assert_eq!(lowered(&ecmascript), ecmascript);
    }

    #[test]
    fn a_value_inside_a_single_quoted_attribute_is_escaped_for_it() {
        assert_eq!(
            xml_attribute_value("a < 'b' && \"c\""),
            "a &lt; &apos;b&apos; &amp;&amp; &quot;c&quot;"
        );
        let single = COUNTER.replace(r#"expr="level + 3""#, "expr='level + 3'");
        let out = lowered(&single);
        assert!(out.contains("expr='$SceStatic.U8.add(level, 3)'"), "{out}");
        crate::nesting::document(&out).expect("well-formed");
    }

    /// Each construct the lowering does not have is named in its refusal, and
    /// the document is not passed through.
    #[test]
    fn what_it_cannot_lower_yet_is_refused_by_name() {
        let with_script = COUNTER.replace(
            r#"<log label="at" expr="'253'"/>"#,
            r#"<script>level = 0;</script>"#,
        );
        assert!(refusal(&with_script).contains("<script>"));
    }

    /// docs/adr/0172, D2 and D3: `_x.now_ms` and an input are read from the one
    /// global the Interpreter writes a turn's sample into, and the `<data>` that
    /// installs the library declares the document's inputs last, by their names, an
    /// empty list for a document that reads the instant alone; a document that takes
    /// no sample declares none.
    #[test]
    fn the_turns_sample_is_one_global_and_its_inputs_are_declared_with_the_library() {
        for read in [TURN_INSTANT_READ, TURN_INPUTS_READ] {
            assert!(read.starts_with(concat!(turn_sample!(), ".")), "{read}");
        }
        let inputs = ["heard_ms".to_string(), "seen".to_string()];
        let declared = installation_expression(&[], &[], Some(&inputs));
        assert!(
            declared.ends_with(&format!(
                " globalThis.{TURN_INPUTS} = [\"heard_ms\", \"seen\"]; return true; }})()"
            )),
            "{declared}"
        );
        let instant_alone = installation_expression(&[], &[], Some(&[]));
        assert!(
            instant_alone.ends_with(&format!(
                " globalThis.{TURN_INPUTS} = []; return true; }})()"
            )),
            "{instant_alone}"
        );
        assert!(!runtime_expression(&[]).contains(TURN_INPUTS));
    }

    /// The names this lowering, the library and the engine wrote in the
    /// script's scope before each was given a `$` (docs/adr/0213, D11), every
    /// one of the shape a variable's id is. The door the library answers
    /// through was `__sceDequeued`, which is no variable's id: a name that
    /// begins with `_` is SCXML's.
    const NAMES_ONCE_KEPT: [&str; 12] = [
        "SceStatic",
        "SceStaticInstalled",
        "SceTurn",
        "SceTurnInputs",
        "sceAt0",
        "scePresent",
        "sceWrote",
        "sceOutcome",
        "sceLift",
        "sceElement",
        "sceCopied",
        "scePart",
    ];

    /// docs/adr/0213, D11: every name written into the script's scope beside
    /// the variables holds a `$`, which no id does, so none is a name a
    /// document can give.
    #[test]
    fn every_name_written_into_the_scripts_scope_holds_a_dollar() {
        for name in [
            RUNTIME_GLOBAL,
            turn_sample!(),
            TURN_INPUTS,
            LENT_MAPS,
            CALLED_VALUE,
            PRESENT_NAME,
        ] {
            assert!(name.starts_with('$'), "{name}");
            assert!(
                !crate::scxml_identifier::is_code_identifier(name),
                "{name} is a name a document can give"
            );
        }
        for kept in NAMES_ONCE_KEPT {
            assert!(
                crate::scxml_identifier::is_variable_identifier(kept),
                "{kept} is no id a document could have declared"
            );
        }
    }

    /// A variable may take each name once kept: the document lowers, its
    /// checked write calls the library by the library's name and reads the
    /// variable by its own, and the `<data>` that installs the library is
    /// the first, under an id that is no variable's. Turns red where the
    /// lowering refuses a variable for its name, or gives the installer a
    /// variable's id.
    #[test]
    fn a_variable_may_take_a_name_the_lowering_once_kept() {
        for name in NAMES_ONCE_KEPT {
            let named = COUNTER.replace("refusals", name);
            let out = lowered(&named);
            assert!(
                out.contains(&format!(
                    r#"<assign location="{name}" expr="{RUNTIME_GLOBAL}.U8.add({name}, 1)"/>"#
                )),
                "{name}: {out}"
            );
            let document = crate::nesting::document(&out).expect("well-formed");
            let ids: Vec<&str> = document
                .descendants()
                .filter(|n| is_scxml_element(n, "data"))
                .filter_map(|n| n.attribute("id"))
                .collect();
            let installer = installer_id(&named);
            assert_eq!(ids, [installer.as_str(), "level", name], "{out}");
            assert_ne!(installer, name);
        }
    }

    /// The id of the installing `<data>` is the kept one where the document
    /// does not write it, and is lengthened until the document writes it
    /// nowhere: as an id, as part of one, or in any other place.
    #[test]
    fn the_installer_takes_an_id_the_document_writes_nowhere() {
        assert_eq!(installer_id(COUNTER), RUNTIME_DATA_ID);
        let named = COUNTER.replace("refusals", RUNTIME_DATA_ID);
        assert_eq!(installer_id(&named), format!("{RUNTIME_DATA_ID}_"));
        let twice = named.replace("level", &format!("{RUNTIME_DATA_ID}_"));
        assert_eq!(installer_id(&twice), format!("{RUNTIME_DATA_ID}__"));
        let remarked = COUNTER.replace("kept as written", RUNTIME_DATA_ID);
        assert_eq!(installer_id(&remarked), format!("{RUNTIME_DATA_ID}_"));
    }

    #[test]
    fn edits_that_overlap_are_refused_not_ordered() {
        let edits = vec![
            Edit {
                range: 0..4,
                text: "a".to_string(),
            },
            Edit {
                range: 2..6,
                text: "b".to_string(),
            },
        ];
        assert!(apply("0123456789", edits).is_err());
        let disjoint = vec![
            Edit {
                range: 4..6,
                text: "B".to_string(),
            },
            Edit {
                range: 0..2,
                text: "A".to_string(),
            },
        ];
        assert_eq!(apply("0123456789", disjoint).unwrap(), "A23B6789");
    }

    /// An insertion goes in front of an edit that starts where it does — the
    /// library is placed before the first `<data>`, which may be replaced too.
    #[test]
    fn an_insertion_goes_before_an_edit_that_starts_at_the_same_place() {
        let edits = vec![
            Edit {
                range: 3..6,
                text: "[replaced]".to_string(),
            },
            Edit {
                range: 3..3,
                text: "[inserted]".to_string(),
            },
        ];
        assert_eq!(
            apply("0123456789", edits).unwrap(),
            "012[inserted][replaced]6789"
        );
    }

    const LISTS_AND_RECORDS: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="shelf">
  <datamodel>
    <data id="picked" sce:type="list&lt;uint8&gt;" sce:capacity="2"/>
    <data id="n" sce:type="uint8" expr="0"/>
  </datamodel>
  <state id="s">
    <transition event="add" type="internal">
      <sce:append target="picked" expr="n + 1"/>
    </transition>
    <transition event="wipe" type="internal">
      <sce:clear target="picked"/>
    </transition>
  </state>
</scxml>"#;

    /// A list is declared by the `<data>` that holds its initial value, and the
    /// element that fills it becomes the `<assign>` that does — the list,
    /// written again with the value at its end, through the library, which
    /// refuses a full one.
    #[test]
    fn a_list_is_declared_empty_and_its_statements_become_assignments() {
        let out = lowered(LISTS_AND_RECORDS);
        assert!(
            out.contains(r#"<data id="picked" expr="[]"/>"#),
            "the list's <data> holds its initial value: {out}"
        );
        assert!(
            out.contains(
                r#"<assign location="picked" expr="$SceStatic.append(picked, 2, $SceStatic.U8.add(n, 1))"/>"#
            ),
            "{out}"
        );
        assert!(
            out.contains(r#"<assign location="picked" expr="[]"/>"#),
            "{out}"
        );
        assert!(
            !out.contains("<sce:append") && !out.contains("<sce:clear"),
            "{out}"
        );
        // The library is installed before the `<data>` it precedes, which was
        // itself replaced.
        let installed = out.find(RUNTIME_DATA_ID).expect("the library is installed");
        let list = out.find(r#"<data id="picked""#).expect("the list");
        assert!(installed < list, "{out}");
        crate::nesting::document(&out).expect("well-formed");
    }

    const OPTIONALS: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="optionals">
  <datamodel>
    <data id="due" sce:type="optional&lt;int64&gt;" expr="null"/>
    <data id="other" sce:type="optional&lt;int64&gt;" expr="7"/>
    <data id="title" sce:type="optional&lt;string&gt;" sce:capacity="4" expr="null"/>
    <data id="wider" sce:type="optional&lt;string&gt;" sce:capacity="8" expr="'longer'"/>
    <data id="days" sce:type="int64" expr="0"/>
  </datamodel>
  <state id="s">
    <transition event="write" type="internal">
      <assign location="due" expr="null"/>
      <assign location="title" expr="'abc'"/>
      <assign location="other" expr="due"/>
      <assign location="title" expr="wider"/>
    </transition>
    <transition event="read" type="internal">
      <if cond="due !== null">
        <assign location="days" expr="due.value"/>
      </if>
      <assign location="days" expr="due ?? 0"/>
    </transition>
    <transition event="finish" target="done"/>
  </state>
  <final id="done">
    <donedata>
      <param name="due" expr="due"/>
      <param name="title" expr="title"/>
    </donedata>
  </final>
</scxml>"#;

    /// The `expr` of each element named `name` whose attribute `key` is `value`,
    /// in document order, in the lowered document `out`.
    fn exprs_of(out: &str, name: &str, key: &str, value: &str) -> Vec<String> {
        let document = crate::nesting::document(out).expect("well-formed");
        document
            .descendants()
            .filter(|n| is_scxml_element(n, name) && n.attribute(key) == Some(value))
            .map(|n| n.attribute("expr").unwrap_or_default().to_string())
            .collect()
    }

    /// An optional value is `null` where it is absent and the value itself where
    /// it is present (docs/adr/0055): `null` is left as written, a present
    /// initial value as a value of `T` is, a present text is held to the bound of the place it is
    /// written to, an optional text through `mapPresent`, which keeps `null`, an
    /// optional 64-bit integer leaves the expressions through `out`, a proven
    /// read is the value, and `??` is the library's `otherwise`.
    #[test]
    fn an_optional_value_is_null_or_the_value_itself() {
        let out = lowered(OPTIONALS);
        assert_eq!(exprs_of(&out, "data", "id", "due"), ["null"], "{out}");
        // A literal landing as the present value of an optional 64-bit integer
        // leaves through `out`, as one landing in an `int64` place does.
        assert_eq!(
            exprs_of(&out, "data", "id", "other"),
            ["$SceStatic.out(7)"],
            "{out}"
        );
        assert_eq!(
            exprs_of(&out, "assign", "location", "due"),
            ["null"],
            "{out}"
        );
        assert_eq!(
            exprs_of(&out, "assign", "location", "title"),
            [
                "$SceStatic.bounded('abc', 4)",
                "$SceStatic.mapPresent(wider, function ($scePresent) { return \
                 $SceStatic.bounded($scePresent, 4); })"
            ],
            "{out}"
        );
        assert_eq!(
            exprs_of(&out, "assign", "location", "other"),
            ["$SceStatic.out(due)"],
            "{out}"
        );
        assert_eq!(
            exprs_of(&out, "assign", "location", "days"),
            [
                "$SceStatic.out(due)",
                "$SceStatic.out($SceStatic.otherwise(due, function () { return 0; }))"
            ],
            "{out}"
        );
        let document = crate::nesting::document(&out).expect("well-formed");
        let guard = document
            .descendants()
            .find(|n| is_scxml_element(n, "if"))
            .and_then(|n| n.attribute("cond"))
            .expect("the <if>");
        assert_eq!(guard, "due !== null", "{out}");
    }

    /// An optional value crosses a `<donedata>`'s `<param>` as JSON `null` where
    /// it is absent and as its wire value where it is present: a 64-bit integer
    /// as the text of its digits, through `mapPresent`, and a text as it is.
    #[test]
    fn an_optional_value_crosses_the_wire_as_null_or_its_wire_value() {
        let out = lowered(OPTIONALS);
        assert_eq!(
            exprs_of(&out, "param", "name", "due"),
            ["$SceStatic.mapPresent(due, function ($scePresent) { return $SceStatic.String($scePresent); })"],
            "{out}"
        );
        assert_eq!(exprs_of(&out, "param", "name", "title"), ["title"], "{out}");
    }

    /// The Interpreter's row of the one table of what is lowered of a composed
    /// value says what its target spells, no more and no less, as each
    /// backend's row is held to its static target
    /// (`each_backend_lowers_the_composed_positions_its_spelling_spells`): it
    /// reads a composed payload and takes a list whole exactly where the target
    /// spells the walks for a read, sends one exactly where it spells them for a
    /// send (docs/adr/0086, sections 5 and 6), and holds a union exactly where
    /// that spelling names a read of a union's tag (docs/adr/0092, section 7).
    /// A row flipped without the spelling, or a spelling landed without the
    /// row, is a lowering the gate hands what it cannot write, or refuses what
    /// it writes.
    #[test]
    fn the_interpreter_row_lowers_the_composed_positions_its_target_spells() {
        use crate::forge::event_schema_check::ComposedLowering;
        let lowering = ComposedLowering::ECMASCRIPT;
        let target = JsTarget::new(BTreeMap::new());
        let read = target.composed_spelling("M");
        let sent = target.composed_send_spelling("M");
        let holds_unions = read
            .as_ref()
            .is_some_and(|spelling| spelling.union_tag_read("kind").is_some());
        assert_eq!(lowering.reads, read.is_some());
        assert_eq!(lowering.copies, read.is_some());
        assert_eq!(lowering.sends, sent.is_some());
        assert_eq!(lowering.unions, holds_unions);
        // A map or a set variable is held where the target spells the map it
        // starts as, and every statement and loop of one (docs/adr/0108, D10).
        assert_eq!(lowering.maps, target.map_empty().is_some());
        let set = crate::forge::model::AlgorithmValueType::read("set<uint8>[2]").expect("a type");
        assert_eq!(lowering.maps, target.map_copy("m", &set, &set).is_some());
        assert_eq!(lowering.maps, target.map_entry("e", false).is_some());
        // A host action's argument that reads a composed payload is an
        // expression of the transition, lowered where the target's walk
        // lowers a host action's arguments.
        assert_eq!(
            lowering.host_arguments,
            target.lowers_host_action_arguments()
        );
        assert_eq!(lowering.name, target.name());
    }

    /// A value of `text`, a type of the grammar with every bound stated.
    fn value_type(text: &str) -> crate::forge::value_type::ValueType {
        crate::forge::model::AlgorithmValueType::read(text)
            .expect("a type")
            .bounded()
            .expect("every bound stated")
    }

    /// A variable of the statechart that holds a value of `text`.
    fn place_of(text: &str) -> crate::forge::value_path::Place {
        crate::forge::value_path::Place::of(value_type(text))
    }

    /// The scope of a statechart that imports a key of two 64-bit halves,
    /// `high` declared before `low`, as `Peer`, and a record that holds a text
    /// and that key, as `Tagged`, which its own document imports as `Id`.
    fn key_scope() -> crate::forge::value_type::TypeScope {
        use crate::forge::value_type::{ScopedRecord, TypeScope};
        let peer = ScopedRecord {
            identity: "peer".into(),
            name: "peer".into(),
            fields: vec![
                ("high".into(), value_type("uint64")),
                ("low".into(), value_type("uint64")),
            ],
            scope: TypeScope::default(),
            added: Default::default(),
            lineage: Default::default(),
        };
        let mut tagged_scope = TypeScope::default();
        tagged_scope.records.insert("Id".into(), peer.clone());
        let tagged = ScopedRecord {
            identity: "tagged".into(),
            name: "tagged".into(),
            fields: vec![
                ("name".into(), value_type("string[8]")),
                ("id".into(), value_type("record:Id")),
            ],
            scope: tagged_scope,
            added: Default::default(),
            lineage: Default::default(),
        };
        let mut scope = TypeScope::default();
        scope.records.insert("Peer".into(), peer);
        scope.records.insert("Tagged".into(), tagged);
        scope
    }

    /// docs/adr/0108, D1 and D10: the library reads a key by its kind, every
    /// fixed-width integer alike, so a key's text is the same whatever the width
    /// of the map that holds it, and a record key by its fields in the order its
    /// schema declares them, each read in its own document's scope; a set is
    /// told from a map.
    #[test]
    fn a_key_is_read_by_its_kind_and_a_record_key_by_its_fields_in_order() {
        let scope = key_scope();
        let of = |text: &str| map_descriptor(&place_of(text), Some(&scope));
        for integer in [
            "uint8", "uint16", "uint32", "uint64", "int8", "int16", "int32", "int64",
        ] {
            assert_eq!(
                of(&format!("map<{integer}, bool>[2]")).as_deref(),
                Some("{key: 'integer'}"),
                "{integer}"
            );
        }
        assert_eq!(
            of("set<bool>[2]").as_deref(),
            Some("{key: 'bool', set: true}")
        );
        assert_eq!(
            of("map<enum:Color, uint8>[2]").as_deref(),
            Some("{key: 'enum'}")
        );
        assert_eq!(
            of("map<string[8], uint8>[2]").as_deref(),
            Some("{key: 'string'}")
        );
        assert_eq!(
            of("set<bytes[16]>[2]").as_deref(),
            Some("{key: 'bytes', set: true}")
        );
        assert_eq!(
            of("map<record:Peer, uint32>[4]").as_deref(),
            Some("{key: {record: [['high', 'integer'], ['low', 'integer']]}}")
        );
        assert_eq!(
            of("set<record:Tagged>[4]").as_deref(),
            Some(
                "{key: {record: [['name', 'string'], ['id', {record: [['high', 'integer'], \
                 ['low', 'integer']]}]]}, set: true}"
            )
        );
        // A record the scope does not hold, or no scope at all, names no key.
        assert_eq!(of("map<record:Nope, uint8>[2]"), None);
        assert_eq!(
            map_descriptor(&place_of("map<record:Peer, uint8>[2]"), None),
            None
        );
        // A place that holds no map holds no key, and a type that is no key
        // has no kind.
        assert_eq!(of("list<uint8>[2]"), None);
        assert_eq!(key_descriptor(&value_type("float64"), None), None);
        assert_eq!(key_descriptor(&value_type("optional<uint8>"), None), None);
    }

    /// docs/adr/0108, D3 and D4: a put or a remove that names no outcome is an
    /// `<assign>` of the map written again, the put the one that fails on a full
    /// map; one that names an outcome is a `<script>` that writes the map and the
    /// outcome from the one call that computed both.
    #[test]
    fn a_put_and_a_remove_write_the_map_and_their_outcome_together() {
        let target = JsTarget::new(BTreeMap::new());
        let counts = place_of("map<uint32, uint64>[8]");
        let seen = place_of("set<uint32>[4]");
        let written = |place: &crate::forge::value_path::Place,
                       map: &str,
                       capacity: u32,
                       op: MapOp<'_>,
                       outcome: Option<&str>| {
            target
                .map_write(&MapWrite {
                    map,
                    path: &[],
                    ty: "",
                    place,
                    types: None,
                    capacity,
                    key: "k",
                    op,
                    empty: false,
                    outcome,
                    outcome_enum: None,
                    full: "",
                    failed: "",
                    absent: "",
                    in_place: false,
                    value_ty: "",
                    feeds: &[],
                })
                .expect("the Interpreter holds a map")
        };
        assert_eq!(
            written(&counts, "counts", 8, MapOp::Put { value: Some("v") }, None),
            "<assign location=\"counts\" expr=\"$SceStatic.mapPutOrFail(counts, \
             {key: &apos;integer&apos;}, 8, k, v)\"/>"
        );
        assert_eq!(
            written(
                &counts,
                "counts",
                8,
                MapOp::Put { value: Some("v") },
                Some("putResult")
            ),
            "<script>(function ($sceWrote) { counts = $sceWrote.map; putResult = \
             $sceWrote.outcome; })($SceStatic.mapPut(counts, {key: &apos;integer&apos;}, 8, k, \
             v));</script>"
        );
        assert_eq!(
            written(&seen, "seen", 4, MapOp::Put { value: None }, None),
            "<assign location=\"seen\" expr=\"$SceStatic.mapPutOrFail(seen, \
             {key: &apos;integer&apos;, set: true}, 4, k)\"/>"
        );
        assert_eq!(
            written(&seen, "seen", 4, MapOp::Remove, None),
            "<assign location=\"seen\" expr=\"$SceStatic.mapRemove(seen, \
             {key: &apos;integer&apos;, set: true}, k).map\"/>"
        );
        assert_eq!(
            written(&counts, "counts", 8, MapOp::Remove, Some("removeResult")),
            "<script>(function ($sceWrote) { counts = $sceWrote.map; removeResult = \
             $sceWrote.outcome; })($SceStatic.mapRemove(counts, {key: &apos;integer&apos;}, \
             k));</script>"
        );
        // A map whose key the scope does not resolve is no map the target spells.
        assert!(target
            .map_write(&MapWrite {
                map: "faces",
                path: &[],
                ty: "",
                place: &place_of("map<record:Peer, uint8>[2]"),
                types: None,
                capacity: 2,
                key: "k",
                op: MapOp::Remove,
                empty: false,
                outcome: None,
                outcome_enum: None,
                full: "",
                failed: "",
                absent: "",
                in_place: false,
                value_ty: "",
                feeds: &[],
            })
            .is_none());
    }

    /// docs/adr/0207, D4 and D5: a put into a map or a set whose type names
    /// the comparison its keys are walked in hands the library the function
    /// that comparison is installed as, after the key and the set's mark; a
    /// remove and a read name none, calling none; and an order whose alias no
    /// installed algorithm goes by is no put the target spells.
    #[test]
    fn a_put_into_an_ordered_map_names_its_comparison_and_a_remove_names_none() {
        let target = JsTarget::new(BTreeMap::new()).ordering_by(BTreeMap::from([(
            "ProtocolBefore".to_string(),
            "protocol_before".to_string(),
        )]));
        let offered = place_of("set<uint16, order:ProtocolBefore>[16]");
        let replies = place_of("map<uint16, bool, order:ProtocolBefore>[4]");
        let write = |place: &crate::forge::value_path::Place, op: MapOp<'_>| {
            target.map_write(&MapWrite {
                map: "held",
                path: &[],
                ty: "",
                place,
                types: None,
                capacity: 4,
                key: "k",
                op,
                empty: false,
                outcome: None,
                outcome_enum: None,
                full: "",
                failed: "",
                absent: "",
                in_place: false,
                value_ty: "",
                feeds: &[],
            })
        };
        assert_eq!(
            write(&offered, MapOp::Put { value: None }).as_deref(),
            Some(
                "<assign location=\"held\" expr=\"$SceStatic.mapPutOrFail(held, \
                 {key: &apos;integer&apos;, set: true, order: \
                 $SceStatic.algorithms.protocol_before}, 4, k)\"/>"
            )
        );
        assert_eq!(
            write(&replies, MapOp::Put { value: Some("v") }).as_deref(),
            Some(
                "<assign location=\"held\" expr=\"$SceStatic.mapPutOrFail(held, \
                 {key: &apos;integer&apos;, order: $SceStatic.algorithms.protocol_before}, 4, k, \
                 v)\"/>"
            )
        );
        assert_eq!(
            write(&offered, MapOp::Remove).as_deref(),
            Some(
                "<assign location=\"held\" expr=\"$SceStatic.mapRemove(held, \
                 {key: &apos;integer&apos;, set: true}, k).map\"/>"
            )
        );
        assert_eq!(
            map_descriptor(&replies, None).as_deref(),
            Some("{key: 'integer'}"),
            "a read names no comparison"
        );
        // The put order names none in a put either.
        assert_eq!(
            put_descriptor(&place_of("set<uint16>[16]"), None, &|_| None).as_deref(),
            Some("{key: 'integer', set: true}")
        );
        // An order no installed algorithm goes by is no put the target spells.
        let unnamed = JsTarget::new(BTreeMap::new());
        assert!(unnamed
            .map_write(&MapWrite {
                map: "held",
                path: &[],
                ty: "",
                place: &offered,
                types: None,
                capacity: 4,
                key: "k",
                op: MapOp::Put { value: None },
                empty: false,
                outcome: None,
                outcome_enum: None,
                full: "",
                failed: "",
                absent: "",
                in_place: false,
                value_ty: "",
                feeds: &[],
            })
            .is_none());
    }

    /// docs/adr/0207, D5: the library puts an absent key of a map whose type
    /// names its order at the place a binary search under the comparison
    /// finds, the entries before it left where they stand and those after it
    /// moved up by one in the index kept beside the array; a map of the put
    /// order is put last as before.
    #[test]
    fn the_library_puts_an_absent_key_at_the_place_its_comparison_finds() {
        let code = without_block_comments(RUNTIME_SOURCE);
        for part in [
            "function placeIn(map, type, key) {",
            "if (type.order(key, entryKey(type, map[middle])) === true) {",
            "if (type.order === undefined) {",
            "var place = placeIn(map, type, key);",
            "var placed = map.slice(0, place).concat([entry], map.slice(place));",
            "moved.set(held, position < place ? position : position + 1);",
        ] {
            assert!(code.contains(part), "no `{part}` in sce_static.js");
        }
    }

    /// docs/adr/0108, D12 rules 1 to 5: a put, a remove, an append and a clear
    /// through a map held at a key of another are each a `<script>` that writes
    /// the variable again, the path to the place copied by the library's
    /// `mapUpdate` (which fails a key that is absent before anything is written)
    /// and a record's field by `set`, a deeper key bound to a name of its own;
    /// a nested put or remove that names an outcome writes what the inner map
    /// did once every level is written. A container value is put as the array
    /// it is named by, or the empty one, and a walk of a nested place walks the
    /// place as it is read.
    #[test]
    fn a_write_through_a_nested_place_copies_the_path_to_the_variable() {
        let target = JsTarget::new(BTreeMap::new());
        let outer = place_of("map<uint32, map<uint32, uint64>[2]>[3]");
        let inner = place_of("map<uint32, uint64>[2]");
        let path = [MapPathStep::Key {
            map: &outer,
            key: "k",
            held: "",
        }];
        let written = |op: MapOp<'_>, outcome: Option<&str>| {
            target
                .map_write(&MapWrite {
                    map: "m",
                    path: &path,
                    ty: "",
                    place: &inner,
                    types: None,
                    capacity: 2,
                    key: "j",
                    op,
                    empty: false,
                    outcome,
                    outcome_enum: None,
                    full: "",
                    failed: "",
                    absent: "",
                    in_place: false,
                    value_ty: "",
                    feeds: &[],
                })
                .expect("the Interpreter writes through a nested place")
        };
        assert_eq!(
            written(MapOp::Put { value: Some("v") }, None),
            "<script>m = $SceStatic.mapUpdate(m, {key: &apos;integer&apos;}, k, function ($sceAt0) \
             { return $SceStatic.mapPutOrFail($sceAt0, {key: &apos;integer&apos;}, 2, j, v); });\
             </script>"
        );
        assert_eq!(
            written(MapOp::Remove, None),
            "<script>m = $SceStatic.mapUpdate(m, {key: &apos;integer&apos;}, k, function ($sceAt0) \
             { return $SceStatic.mapRemove($sceAt0, {key: &apos;integer&apos;}, j).map; });</script>"
        );
        assert_eq!(
            written(MapOp::Put { value: Some("v") }, Some("putResult")),
            "<script>(function () { var $sceOutcome; m = $SceStatic.mapUpdate(m, \
             {key: &apos;integer&apos;}, k, function ($sceAt0) { return (function ($sceWrote) { \
             $sceOutcome = $sceWrote.outcome; return $sceWrote.map; })($SceStatic.mapPut($sceAt0, \
             {key: &apos;integer&apos;}, 2, j, v)); }); putResult = $sceOutcome; })();</script>"
        );

        // A list in a field of a record held at a key, appended to.
        let rows = place_of("map<uint32, record:Row>[2]");
        let row_path = [
            MapPathStep::Key {
                map: &rows,
                key: "k",
                held: "",
            },
            MapPathStep::Field("tags"),
        ];
        let tags = place_of("list<uint16>[3]");
        let at = NestedWrite {
            root: "rows",
            path: &row_path,
            place: &tags,
            types: None,
            absent: "",
            failed: "",
            full: "",
        };
        assert_eq!(
            target.nested_append(&at, 3, "e").as_deref(),
            Some(
                "<script>rows = $SceStatic.mapUpdate(rows, {key: &apos;integer&apos;}, k, function \
                 ($sceAt0) { return $SceStatic.set($sceAt0, &apos;tags&apos;, \
                 $SceStatic.append($sceAt0.tags, 3, e)); });</script>"
            )
        );
        // A set two keys deep, emptied: each key binds a name of its own.
        let deep = place_of("map<uint8, map<uint8, set<uint8>[2]>[2]>[2]");
        let mid = place_of("map<uint8, set<uint8>[2]>[2]");
        let deep_path = [
            MapPathStep::Key {
                map: &deep,
                key: "a",
                held: "",
            },
            MapPathStep::Key {
                map: &mid,
                key: "b",
                held: "",
            },
        ];
        assert_eq!(
            target
                .nested_clear(&NestedWrite {
                    root: "d",
                    path: &deep_path,
                    place: &place_of("set<uint8>[2]"),
                    types: None,
                    absent: "",
                    failed: "",
                    full: "",
                })
                .as_deref(),
            Some(
                "<script>d = $SceStatic.mapUpdate(d, {key: &apos;integer&apos;}, a, function \
                 ($sceAt0) { return $SceStatic.mapUpdate($sceAt0, {key: &apos;integer&apos;}, b, \
                 function ($sceAt1) { return []; }); });</script>"
            )
        );
        assert_eq!(target.nested_value(None).as_deref(), Some("[]"));
        assert_eq!(target.nested_value(Some("peers")).as_deref(), Some("peers"));
        assert_eq!(
            target.nested_walk(
                "$SceStatic.mapGet(m, {key: 'integer'}, k)",
                true,
                "FAILED();",
                0
            ),
            Some(NestedWalk {
                walked: "$SceStatic.mapGet(m, {key: 'integer'}, k)".to_string(),
                opening: WalkOpening::InHead,
            })
        );
    }

    /// docs/adr/0108, D5: a loop over a map binds its item to each entry, the
    /// pair of its key and its value, which the body reads apart; a loop over a
    /// set binds its item to each key, read as it is.
    #[test]
    fn a_loop_over_a_map_reads_the_entry_its_item_is_bound_to() {
        let target = JsTarget::new(BTreeMap::new());
        assert_eq!(
            target.map_entry("f", false),
            Some(MapEntry {
                value: "f[1]".to_string(),
                key: "f[0]".to_string(),
            })
        );
        assert_eq!(
            target.map_entry("s", true),
            Some(MapEntry {
                value: "s".to_string(),
                key: "s".to_string(),
            })
        );
        assert_eq!(target.map_empty().as_deref(), Some("[]"));
        let small = crate::forge::model::AlgorithmValueType::read("set<uint8>[2]").expect("a type");
        let large = crate::forge::model::AlgorithmValueType::read("set<uint8>[4]").expect("a type");
        assert_eq!(
            target.map_copy("spare", &small, &large).as_deref(),
            Some("spare")
        );
    }

    /// A statechart that holds a map of numbers by number and a set of
    /// numbers, and reads, writes, copies and walks them once each.
    const COUNTS: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="counts">
  <sce:import kind="enum" src="sce:std/collection/put_outcome.scxml" as="PutOutcome"/>
  <datamodel>
    <data id="counts" sce:type="map&lt;uint32, uint32&gt;[4]"/>
    <data id="spare" sce:type="map&lt;uint32, uint32&gt;[4]"/>
    <data id="seen" sce:type="set&lt;uint32&gt;[2]"/>
    <data id="total" sce:type="uint32" expr="0"/>
    <data id="found" sce:type="bool" expr="false"/>
    <data id="putResult" sce:type="enum:PutOutcome" expr="PutOutcome.inserted"/>
  </datamodel>
  <state id="s">
    <onentry>
      <sce:put target="counts" key="7" expr="1" outcome="putResult"/>
      <sce:put target="seen" key="7"/>
      <assign location="found" expr="has(seen, 7)"/>
      <assign location="total" expr="counts[7] + len(counts)"/>
      <assign location="spare" expr="counts"/>
      <foreach array="counts" item="count" sce:key="at" index="i">
        <assign location="total" expr="total + count + at"/>
        <sce:remove target="counts" key="at"/>
      </foreach>
      <sce:clear target="seen"/>
    </onentry>
  </state>
</scxml>"#;

    /// docs/adr/0108, D3 to D5 and D10: a map lowers to the array of its
    /// entries, which starts empty, is read through the library by the type of
    /// its key, is written by the element that replaces each statement, is
    /// taken whole as it is, and is walked by the Interpreter's own loop, whose
    /// body reads the key and the value out of the entry and which names no key
    /// itself. What it lowers to is a document of the data model it runs under,
    /// which lowering again leaves as it is.
    ///
    /// Lowered as a set held in memory ([`lower_documents`]), which resolves the
    /// standard library's outcome enum the document imports; a text parsed on
    /// its own ([`lower_source`]) resolves no import at all.
    #[test]
    fn a_map_is_held_as_the_array_of_its_entries_and_read_through_the_library() {
        let lowered = |text: &str| {
            let held = BTreeMap::from([("counts.scxml".to_string(), text.to_string())]);
            let documents = lower_documents("counts.scxml", &held)
                .unwrap_or_else(|e| panic!("does not lower: {e:?}"));
            assert_eq!(documents.len(), 1, "the document starts no other");
            documents
                .into_iter()
                .next()
                .map(|document| document.text)
                .unwrap_or_default()
        };
        let out = lowered(COUNTS);
        for held in [
            r#"<data id="counts" expr="[]"/>"#,
            r#"<data id="seen" expr="[]"/>"#,
            "$SceStatic.mapPut(counts, {key: &apos;integer&apos;}, 4, 7, 1)",
            "putResult = $sceWrote.outcome;",
            r#"<assign location="seen" expr="$SceStatic.mapPutOrFail(seen, {key: &apos;integer&apos;, set: true}, 2, 7)"/>"#,
            r#"expr="$SceStatic.mapHas(seen, {key: &apos;integer&apos;, set: true}, 7)""#,
            "$SceStatic.mapGet(counts, {key: &apos;integer&apos;}, 7)",
            "counts.length",
            r#"<assign location="spare" expr="counts"/>"#,
            "count[1]",
            "count[0]",
            r#"<assign location="counts" expr="$SceStatic.mapRemove(counts, {key: &apos;integer&apos;}, count[0]).map"/>"#,
            r#"<assign location="seen" expr="[]"/>"#,
        ] {
            assert!(out.contains(held), "no `{held}` in:\n{out}");
        }
        assert!(
            !out.contains("sce:key"),
            "the loop the Interpreter runs names no key:\n{out}"
        );
        assert!(
            !out.contains("<sce:put") && !out.contains("<sce:remove"),
            "a statement of a map is left as written:\n{out}"
        );
        assert_eq!(
            lowered(&out),
            out,
            "a lowered document is lowered again as it is"
        );
    }

    /// An element the lowering writes is named as the document names the SCXML
    /// namespace: under the prefix its root binds to it, with none where it is
    /// the default namespace, whatever else the root binds.
    #[test]
    fn an_element_the_lowering_writes_is_in_the_scxml_namespace() {
        let elements =
            |text: &str| ScxmlElements::of(&crate::nesting::document(text).expect("well-formed"));
        let prefixed = elements(r#"<s:scxml xmlns:s="http://www.w3.org/2005/07/scxml"/>"#);
        assert_eq!(prefixed.name("script"), "s:script");
        let default = elements(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:s="http://www.w3.org/2005/07/scxml"/>"#,
        );
        assert_eq!(default.name("script"), "script");
        let other_default =
            elements(r#"<w:scxml xmlns="urn:other" xmlns:w="http://www.w3.org/2005/07/scxml"/>"#);
        assert_eq!(other_default.name("data"), "w:data");
        let target = JsTarget::new(BTreeMap::new()).writing_elements(prefixed);
        assert_eq!(
            target.script_element("a < b;"),
            "<s:script>a &lt; b;</s:script>"
        );
        assert_eq!(
            target.assign_element("n", "1"),
            r#"<s:assign location="n" expr="1"/>"#
        );
        assert_eq!(
            target.data_element("n", "[]").as_deref(),
            Some(r#"<s:data id="n" expr="[]"/>"#)
        );
    }

    /// A receive branch of a test component reads as `_event.data` the message
    /// its template names, an event the transition does not name
    /// (`Transition::payload_event`), and the door of that message's event reads
    /// its whole data, as for a transition that names the event. The model is
    /// the composed fixture's with its transition on `batch.sent` made such a
    /// branch.
    #[test]
    fn a_receive_branch_opens_the_door_of_the_message_its_template_names() {
        let path = format!(
            "{}/tests/fixtures/static_datamodel/static_composed_payload.scxml",
            crate::PACKAGE_DIR
        );
        let mut model = crate::parser::SCXMLParser::new()
            .parse_file(&path)
            .expect("the fixture parses");
        let target = JsTarget::new(BTreeMap::new()).reading_composed_payloads(&model);
        assert!(
            target.payloads.contains_key("batch.sent"),
            "batch.sent is read whole"
        );
        model
            .received_records
            .insert("BatchOf".to_string(), "Batch".to_string());
        let branch = &mut model
            .states
            .get_mut("idle")
            .expect("the state idle")
            .transitions[0];
        assert_eq!(branch.event, "batch.sent");
        branch.event = "peer.reply".to_string();
        branch.test_branch = Some(crate::test_component::TestBranch {
            receive: Some("peer".to_string()),
            template: crate::test_component::TemplateUse {
                template: Some("BatchOf".to_string()),
                args: Vec::new(),
            },
            ..Default::default()
        });
        branch.content_reads_payload = true;
        assert_eq!(
            composed_read_events(&model, &target),
            std::collections::BTreeSet::from(["batch.sent".to_string()]),
            "the branch reads the message of batch.sent, whose door reads it whole"
        );
    }

    /// The data of an event whose schema holds no composed value is the
    /// engine's own `_event.data`, a field of which the library's `field`
    /// reads; that of one whose schema holds one is the value its door read
    /// whole when the event was taken, which the library's `taken` answers.
    #[test]
    fn only_a_composed_payload_is_read_whole() {
        let mut target = JsTarget::new(BTreeMap::new());
        assert_eq!(target.payload_accessor("tick"), PAYLOAD_ACCESSOR);
        target
            .payloads
            .insert("batch.sent".to_string(), "{record: {}}".to_string());
        assert_eq!(
            target.payload_accessor("batch.sent"),
            "$SceStatic.taken('batch.sent', _event.data)"
        );
        assert_eq!(target.payload_accessor("tick"), PAYLOAD_ACCESSOR);
    }

    /// A `<send>` that sends a list held to the lower count of its field
    /// (docs/adr/0086, section 15.6) names its event through the library's
    /// `sentWhole` ([`whole_send_edits`]), an argument the Interpreter
    /// evaluates before any `<param>` and whose empty answer discards the
    /// message with one error carrying the send id; a send whose lists prove
    /// their counts keeps the `event` the author wrote. `static_composed_send`
    /// sends `held` (a `list<uint8>[2]` filled by appends) to `counted.sent`,
    /// whose `kept` asks at least one element, twice, and forwards a delivery's
    /// `kept`, which holds its count, once.
    #[test]
    fn a_send_of_a_list_held_to_a_count_names_its_event_through_sent_whole() {
        let path = format!(
            "{}/tests/fixtures/static_datamodel/static_composed_send.scxml",
            crate::PACKAGE_DIR
        );
        let out = lower_file(&path, Vec::new()).unwrap_or_else(|e| panic!("does not lower: {e:?}"));
        let document = crate::nesting::document(&out).expect("well-formed");
        let sends: Vec<roxmltree::Node<'_, '_>> = document
            .descendants()
            .filter(|n| is_scxml_element(n, "send"))
            .collect();
        let counted: Vec<&str> = sends
            .iter()
            .filter_map(|n| n.attribute("eventexpr"))
            .collect();
        assert_eq!(
            counted,
            [
                "$SceStatic.sentWhole('counted.sent', [[held, 1]])",
                "$SceStatic.sentWhole('counted.sent', [[held, 1]])"
            ],
            "{out}"
        );
        for send in sends.iter().filter(|n| n.attribute("eventexpr").is_some()) {
            assert_eq!(
                send.attribute("event"),
                None,
                "the `event` is replaced, not kept beside it: {out}"
            );
        }
        let named: Vec<&str> = sends.iter().filter_map(|n| n.attribute("event")).collect();
        assert_eq!(
            named,
            ["batch.sent", "counted.sent"],
            "the sends whose lists prove their counts keep the event as written: {out}"
        );
        assert!(
            out.contains("sentWhole: function (name, counted)"),
            "the library that answers the name is installed: {out}"
        );
    }

    /// A `<send>` whose `<param>` value can fail names its event through the
    /// library's `sentComputed` over the name and each such value
    /// ([`whole_send_edits`]): an argument the Interpreter evaluates before any
    /// `<param>`, whose failure discards the message with one error, as every
    /// generated backend refuses it (docs/adr/0167, D1). `static_send_params`
    /// sends `partial` with `part` = `small + small` over a `uint8`, which
    /// can overflow. Red when the Interpreter sends the message without the pair.
    #[test]
    fn a_send_whose_param_can_fail_names_its_event_through_sent_computed() {
        let path = format!(
            "{}/tests/fixtures/static_datamodel/static_send_params.scxml",
            crate::PACKAGE_DIR
        );
        let out = lower_file(&path, Vec::new()).unwrap_or_else(|e| panic!("does not lower: {e:?}"));
        let document = crate::nesting::document(&out).expect("well-formed");
        let partial: Vec<roxmltree::Node<'_, '_>> = document
            .descendants()
            .filter(|n| is_scxml_element(n, "send"))
            .filter(|n| {
                n.attribute("eventexpr")
                    .is_some_and(|expr| expr.starts_with("$SceStatic.sentComputed('partial', ["))
            })
            .collect();
        assert_eq!(partial.len(), 1, "{out}");
        assert_eq!(
            partial[0].attribute("event"),
            None,
            "the `event` is replaced, not kept beside it: {out}"
        );
        assert!(
            out.contains("sentComputed: function (name, computed)"),
            "the library that answers the name is installed: {out}"
        );
    }

    /// The door of an event whose schema holds a composed value is installed
    /// with its descriptor and marked composed, so the library reads the data
    /// whole and keeps it; one of a schema of entries is installed as before.
    #[test]
    fn a_composed_door_is_installed_with_its_descriptor() {
        let doors = [
            DoorRecord {
                event: "tick".to_string(),
                record: "{record: {'n': 'uint8'}}".to_string(),
                composed: false,
            },
            DoorRecord {
                event: "batch.sent".to_string(),
                record: "{record: {}}".to_string(),
                composed: true,
            },
        ];
        let installed = installation_expression(&[], &doors, None);
        assert!(
            installed.contains(" $SceStatic.door(\"tick\", {record: {'n': 'uint8'}});"),
            "{installed}"
        );
        assert!(
            installed.contains(" $SceStatic.door(\"batch.sent\", {record: {}}, true);"),
            "{installed}"
        );
    }

    /// An optional payload field is read through the library's `field` with its
    /// type written `{optional: T}`, an enum's as the names of its variants.
    #[test]
    fn an_optional_payload_field_is_read_as_an_optional_value() {
        let target = JsTarget::new(BTreeMap::new());
        let field = |id: &str, elem: SceType| EntryField {
            id: id.to_string(),
            sce_type: crate::forge::model::EntryType::Optional { elem },
            direction: crate::forge::model::Direction::In,
            expr: None,
            expr_spelling: None,
            expr_splices: None,
            quantity: None,
            max_size: None,
            limit: None,
            default_covers: Vec::new(),
            retain: None,
            initial: None,
            initial_spelling: None,
            since: None,
            optional_since: None,
            default: None,
            default_spelling: None,
            sensitivity: None,
            valid_time: false,
            link: None,
            lent: false,
            line: None,
        };
        assert_eq!(
            target
                .payload_optional_read("_event.data", &field("due", SceType::Int64), &[])
                .as_deref(),
            Some("$SceStatic.field(_event.data, 'due', {optional: 'int64'})")
        );
        assert_eq!(
            target
                .payload_optional_read("_event.data", &field("title", SceType::String), &[])
                .as_deref(),
            Some("$SceStatic.field(_event.data, 'title', {optional: 'string'})")
        );
        // A present text is held to the bound its type declares wherever it is
        // read (docs/adr/0086, section 4.4), and so is a byte string.
        let mut bounded = field("title", SceType::String);
        bounded.max_size = Some(16);
        assert_eq!(
            target
                .payload_optional_read("_event.data", &bounded, &[])
                .as_deref(),
            Some("$SceStatic.field(_event.data, 'title', {optional: {string: 16}})")
        );
        let mut blob = field("blob", SceType::Bytes);
        blob.max_size = Some(4);
        assert_eq!(
            target
                .payload_optional_read("_event.data", &blob, &[])
                .as_deref(),
            Some("$SceStatic.field(_event.data, 'blob', {optional: {bytes: 4}})")
        );
        let status = SceType::from_attr("enum:Status").expect("an enum type");
        assert_eq!(
            target
                .payload_optional_read("_event.data", &field("status", status), &["open", "done"])
                .as_deref(),
            Some("$SceStatic.field(_event.data, 'status', {optional: ['open', 'done']})")
        );
        // A field a later revision added is handed its default, `null` when it
        // declares none, which reads absent (docs/adr/0055, section 4).
        let mut remind = field("remind", SceType::Int64);
        remind.since = Some(2);
        assert_eq!(
            target
                .payload_optional_read("_event.data", &remind, &[])
                .as_deref(),
            Some("$SceStatic.field(_event.data, 'remind', {optional: 'int64'}, null)")
        );
        remind.default = Some("5".to_string());
        assert_eq!(
            target
                .payload_optional_read("_event.data", &remind, &[])
                .as_deref(),
            Some("$SceStatic.field(_event.data, 'remind', {optional: 'int64'}, \"5\")")
        );
        // A field that is never absent is no optional read.
        let mut plain = field("id", SceType::Uint32);
        plain.sce_type = crate::forge::model::EntryType::Scalar(SceType::Uint32);
        assert_eq!(
            target.payload_optional_read("_event.data", &plain, &[]),
            None
        );
    }

    /// A payload's text and byte-string fields are read through the library's
    /// `field` with the bound their type declares, so a value past it is refused
    /// wherever an expression reads it, the top level of a payload included
    /// (docs/adr/0086, section 4.4); a number has no bound to hold, and is read
    /// as the expression lowering reads it.
    #[test]
    fn a_payload_text_or_byte_string_is_read_held_to_its_bound() {
        let target = JsTarget::new(BTreeMap::new());
        let field = |id: &str, ty: SceType, max_size: Option<u32>| EntryField {
            id: id.to_string(),
            sce_type: crate::forge::model::EntryType::Scalar(ty),
            direction: crate::forge::model::Direction::In,
            expr: None,
            expr_spelling: None,
            expr_splices: None,
            quantity: None,
            max_size,
            limit: None,
            default_covers: Vec::new(),
            retain: None,
            initial: None,
            initial_spelling: None,
            since: None,
            optional_since: None,
            default: None,
            default_spelling: None,
            sensitivity: None,
            valid_time: false,
            link: None,
            lent: false,
            line: None,
        };
        assert_eq!(
            target
                .payload_bounded_read("_event.data", &field("label", SceType::String, Some(8)))
                .as_deref(),
            Some("$SceStatic.field(_event.data, 'label', {string: 8})")
        );
        assert_eq!(
            target
                .payload_bounded_read("_event.data", &field("frame", SceType::Bytes, Some(8)))
                .as_deref(),
            Some("$SceStatic.field(_event.data, 'frame', {bytes: 8})")
        );
        assert_eq!(
            target.payload_bounded_read("_event.data", &field("sensor", SceType::Uint8, None)),
            None
        );
        assert_eq!(
            target.payload_bounded_read("_event.data", &field("label", SceType::String, None)),
            None,
            "a text with no bound has none to hold"
        );
    }
}
