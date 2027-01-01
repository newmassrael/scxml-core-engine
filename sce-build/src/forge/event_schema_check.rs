// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// EventSchema receive-side + send-side typecheck + per-statechart
// schema visibility resolver.
//
// Resolves `_event.data.<field>` member-access expressions in transition
// `cond` attributes against the [`EntrySchema`] declared for the
// transition's `event`. Unknown fields surface as
// `validation/cross-kind-field-not-found` (with did-you-mean candidates
// drawn from the schema's declared field names). Type mismatches in
// comparisons surface as `validation/cross-kind-type-mismatch` (reused — no new wire code).
//
// Send-side: walks every `<send event="X">` / `<raise event="X">`
// executable-content action and verifies each `<param name="F"/>`
// against the schema's declared field surface. Unknown field surfaces
// `validation/event-payload-field-unknown` (FixCarriesCandidates over
// the schema's declared field set); literal-type mismatch surfaces
// `validation/cross-kind-type-mismatch` (reused — no new wire code).
//
// Receive-side + send-side check scope:
//   * Receive-side field-not-found rejection on every
//     `_event.data.<unknown>` read.
//   * Receive-side type-mismatch rejection on the immediate parent of
//     an `_event.data.<field>` member access when that parent is a
//     typed comparison against a primitive literal whose type does
//     not unify with the field's declared `sce_type`.
//   * Send-side field-unknown + literal-type-mismatch on `<param>` of
//     `<send>` / `<raise>` (transitions, on_entry/on_exit, initial-
//     transition + history-default, nested <if>/<foreach>).
//
// Width-narrowing scope:
//   * Cross-doc Enum underlying-type width narrowing — integer
//     literals compared against (receive-side) or assigned to
//     (send-side) an enum-typed field are now narrowed against the
//     enum's declared `underlying_type`. Overflows surface as
//     `validation/cross-kind-type-mismatch` (reused — no new
//     wire code).
//
// Strict-variant-membership scope:
//   * After width narrowing accepts a literal, the membership layer
//     verifies the value is one of the enum's declared
//     `<sce:variant value="…"/>` set. Closed-set vocabularies (the
//     default) reject `_event.data.status === 7` against an enum
//     declaring `{ok=0, error=1, timeout=2}`; open-set vocabularies
//     (`sce:strict-variants="false"` on the enum's `<scxml>` root —
//     e.g. UDS NRC, OEM-extensible response codes) silent-skip the
//     membership check while still enforcing width narrowing.
//   * Same `validation/cross-kind-type-mismatch` reuse (no new
//     wire code).

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::path::Path;

use crate::attribute_spelling::Written;
use crate::forge::error::{ForgeError, Located, SourceLocation, ValidationError};
use crate::forge::expr::{
    decode_bytes_literal, parse_to_ast, references_event_data_lexically, transpile_typed, BinOp,
    ExprKind, ExprTarget, TypedExpr, UnaryOp,
};
use crate::forge::expression_site::ExpressionSite;
use crate::forge::model::{
    EntryField, EntrySchema, EntryType, EnumModel, EventSchemaModel, ForgeKind, SceType,
};
use crate::forge::types::{InferredType, TypeCtx};
use crate::model::{Action, Datamodel, Param, SCXMLModel, Transition};

/// The W3C SCXML reserved system-variable path a typed guard reads its
/// payload through (§scxml-5.10) — the object [`lower_typed_guard`]
/// renames onto the generated payload binding, and the alias the
/// receive-side diagnostics name back to the author.
///
/// Whether a given `cond` *reaches for* that path is decided
/// structurally, never by matching this string against raw source: on the
/// AST by [`cond_references_event_data`], and on the token stream — for
/// expressions that do not parse — by
/// [`crate::forge::expr::references_event_data_lexically`].
pub const EVENT_DATA_PATH: &str = "_event.data";

/// Per-statechart schema-visibility resolution — resolve
/// a statechart's `<sce:import>` declarations into the per-statechart
/// `event_name → EntrySchema` map consumed by the receive-side
/// and send-side validators.
///
/// `event_schemas_by_doc_name` is the orchestrator's build-wide
/// EventSchema registry keyed by file stem (the unique doc name).
/// `scxml.forge_imports` is filtered to entries whose `kind` is
/// `ForgeKind::EventSchema`; each surviving import's `src` is resolved
/// to its file stem and matched against the registry, then keyed in
/// the returned map by the schema's declared `sce:event-name` so the
/// validators can look up by `<transition event="X">` or
/// `<send event="X">` directly.
///
/// Two pre-build-time rejections happen here:
///
///   * An `<sce:import kind="event-schema" src="X.scxml">` whose
///     `X.scxml` does not appear in the build-wide registry —
///     surfaces as the existing `validation/cross-kind-circular-
///     dependency`-style import resolution failure earlier in the
///     pipeline (`validate_and_enrich_imports`); the resolver here
///     treats unresolvable srcs as silent skips since the pipeline
///     has already rejected.
///   * Two distinct EventSchema imports on the *same* statechart
///     that declare the *same* event name — receive-side validator
///     could not decide which field set to enforce on `_event.data`
///     for that event name. The orchestrator surfaces this via
///     `validation/incompatible-attributes` at the statechart
///     boundary; the resolver here records the first occurrence
///     and silently skips the second (the pipeline-level rejection
///     is the load-bearing diagnostic).
///
/// Returns the per-statechart `event_name → EntrySchema` view.
/// Empty when the statechart declares no event-schema imports (the
/// schemaless-fallback path keeps cost at zero).
/// Each `<sce:import kind="event-schema">` of `scxml` whose document was
/// read, with the alias it is imported as — the one walk both resolvers
/// below take, so the event-keyed and the alias-keyed maps cannot disagree
/// about which schemas a statechart imports.
fn imported_schemas<'a>(
    scxml: &'a SCXMLModel,
    event_schemas_by_doc_name: &'a BTreeMap<String, EventSchemaModel>,
) -> impl Iterator<Item = (&'a str, &'a EventSchemaModel)> {
    scxml
        .forge_imports
        .iter()
        .filter(|import| matches!(import.kind, ForgeKind::EventSchema))
        .filter_map(move |import| {
            let stem = Path::new(&import.src).file_stem()?.to_str()?;
            event_schemas_by_doc_name
                .get(stem)
                .map(|schema| (import.alias.as_str(), schema))
        })
}

/// The imported event-schemas keyed by the alias a `record:<alias>` names
/// them by (SCE_FORGE.md §4.12) — a `sce-static` statechart's record
/// variables are typed by these (SCE Accepted Subset §2.15).
pub fn resolve_imported_records(
    scxml: &SCXMLModel,
    event_schemas_by_doc_name: &BTreeMap<String, EventSchemaModel>,
) -> BTreeMap<String, EventSchemaModel> {
    let mut resolved = BTreeMap::new();
    for (alias, schema) in imported_schemas(scxml, event_schemas_by_doc_name) {
        resolved
            .entry(alias.to_string())
            .or_insert_with(|| schema.clone());
    }
    resolved
}

/// Refuse a `record:<alias>` variable whose schema declares no field.
///
/// A schema with no field is a contract about an event that carries no data
/// (or nothing settled), and no backend emits a payload struct for it
/// ([`EntrySchema::carries_payload`]) — so there is no record type for
/// the variable to have. Judged at the import seam, next to the resolution
/// that finds the schema, and not in the static data model's own pass: the
/// same alias reaches a host-run request and an algorithm's local by other
/// routes, each refusing in its own words, and this is the statechart's.
pub fn check_records_carry_payload(
    scxml: &SCXMLModel,
    records: &BTreeMap<String, EventSchemaModel>,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    let variables = scxml.variables.iter().chain(
        scxml
            .states
            .values()
            .flat_map(|state| state.datamodel.iter()),
    );
    for var in variables {
        // A variable of a record, or of an optional record (docs/adr/0055,
        // step 9), holds the record the schema describes.
        let Some(alias) = var.value_type.as_ref().and_then(|ty| {
            ty.record_alias().or_else(|| {
                ty.optional_elem()
                    .and_then(crate::forge::model::AlgorithmValueType::record_alias)
            })
        }) else {
            continue;
        };
        let Some(schema) = records.get(alias) else {
            continue;
        };
        if schema.carries_payload() {
            continue;
        }
        let at = var
            .value_type_spelling
            .as_ref()
            .map(|spelling| (spelling.row(), spelling.col()));
        return Err(Located::new(
            ValidationError::AttributeRuleViolated {
                element: format!("<data id=\"{}\">", var.id),
                attr: "sce:type".into(),
                value: var.value_type.as_ref().map_or_else(
                    || format!("record:{alias}"),
                    crate::forge::model::AlgorithmValueType::as_attr,
                ),
                rule: format!(
                    "a schema that declares a field — `{alias}` declares none, so the event it \
                     names carries no payload and no record type is generated for it"
                ),
            }
            .into(),
            diag_label,
            at.map(|(row, _)| row),
            at.map(|(_, col)| col),
        ));
    }
    Ok(())
}

/// What one lowering of a `sce-static` statechart lowers of a composed value
/// (docs/adr/0086, section 7.3): the name a refusal of what it does not lower
/// gives it, and the positions it lowers. The one key [`check_composed_uses`]
/// decides by, so what a backend lowers is said once, here, for every route
/// that asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComposedLowering {
    /// The lowering, as its refusal names it: a backend's canonical name,
    /// `ecmascript` for the Interpreter's, `backend` for the gate every backend
    /// passes.
    pub name: &'static str,
    /// Whether it lowers a statechart's reads of the payload of an event whose
    /// schema holds a composition, at any depth (section 6.1): `len`, an index,
    /// a field of a record element, a `<foreach>` over a list the payload or an
    /// item of an enclosing loop holds, and the lift that reads the payload
    /// (section 4).
    pub reads: bool,
    /// Whether it lowers a list taken whole into a list variable from a place
    /// that holds one (section 6.1), copied into the variable's type, which the
    /// value's fits (section 5.1).
    pub copies: bool,
    /// Whether it holds a statechart's variable of `union:U` or
    /// `optional<union:U>` (docs/adr/0092, section 6.1 item 5 and its
    /// amendment of 2026-11-07): the machine's own sum of the union's
    /// records, built at the declaration or starting absent. A lowering that
    /// holds none reads no payload that holds a union at any depth either,
    /// whatever it reads of any other composed value.
    pub unions: bool,
    /// Whether it holds a statechart's variable of `optional<record:R>` or
    /// `record:R` whose record `R` holds a composition at any depth, the one
    /// starting absent and the other built where it is declared by definite
    /// assignment (docs/adr/0087, "Decided while landing item 8", decision 10:
    /// each field of one entry from its `<sce:set>`, an optional field absent
    /// and a list of no lower count empty, the record spelled whole by the
    /// composed walk), and lowers the `<sce:lift>` that writes a value of `R`
    /// into it whole (docs/adr/0087, section 2.1 and "Landing order" item 8):
    /// the machine's own record, read out of the text by the composed walk of
    /// its type and kept in a saved state by its type. A lowering that holds
    /// none refuses such a variable by name, and with it every lift of such a
    /// record, which writes one.
    pub records: bool,
    /// Whether it lowers a `<send>` of the event of a schema that holds a
    /// composition (section 5.2): each composed field given by a `<param>`
    /// that names a place whose type fits the field's, written by walking the
    /// place's type (section 5.3). A `<raise>` carries no data, so none of
    /// those events is raised by any lowering.
    pub sends: bool,
    /// Whether it holds a statechart's variable of `map<K, T>[B]` or
    /// `set<K>[B]` (docs/adr/0108, D10): the machine's own bounded map, its
    /// reads, its statements and its loop. A lowering that holds none refuses
    /// such a variable by name, naming that record, and so every read and
    /// statement of it. The checker judges a map before any lowering holds one
    /// (docs/adr/0108, "Order of work", step 3), so the gate every route asks
    /// lets one through ([`Self::ANY_BACKEND`]), and each lowering's own row
    /// decides whether it generates one.
    pub maps: bool,
    /// Whether it holds a map whose value is a map, a set, a list or a record
    /// that holds a composition, and lowers the statements that write through
    /// a nested place, `m[k]` and `m[k].field` (docs/adr/0108, D12): the
    /// nested value held in the map, and each write through it whole or doing
    /// nothing. A lowering that holds a map but none of these refuses such a map
    /// by name, naming that section, until its own step lifts it. As with
    /// [`Self::maps`], the checker judges one before every lowering holds one,
    /// so the gate every route asks lets one through ([`Self::ANY_BACKEND`]).
    pub map_values: bool,
    /// Whether it walks a map or a set whose type names the comparison its
    /// keys are walked in, `order:<alias>` (docs/adr/0207, D1 and D5): the walk
    /// kept in a sorted array of the entries' positions, a put of an absent
    /// key inserting at its place, and the saved form and the snapshot in that
    /// order. A lowering that holds a map but walks none in such an order
    /// refuses one by name, naming that record (D8), at any depth of a map held
    /// at a key. As with [`Self::maps`], the checker judges one before any
    /// lowering walks one, so the gate every route asks lets one through
    /// ([`Self::ANY_BACKEND`]).
    pub map_orders: bool,
    /// Whether it keeps a map or a set whose type names the sorted lookup,
    /// `lookup:sorted` (docs/adr/0263, D1 and D4): a binary search of its keys in
    /// order, whose worst case its cost is declared by. A lowering that keeps
    /// none refuses one by name (D6). As with [`Self::maps`], the checker judges
    /// one before any lowering keeps one ([`Self::ANY_BACKEND`]).
    pub map_lookups: bool,
    /// Whether it holds a statechart's variable of `list<string[N]>[M]`
    /// (docs/adr/0086, section 7.3): a list of texts, each element held to the
    /// bound its element type states as a `string[N]` variable is, read by
    /// `len`, an index and a `<foreach>` as a list of numbers is, appended to,
    /// emptied and saved as one is. A lowering that holds none refuses such a
    /// variable by name, by its element, as every slot refuses a list of texts
    /// ([`crate::forge::value_type::WrittenType::variable_view`]).
    pub text_lists: bool,
    /// Whether it holds a statechart's variable of `list<record:R>[N]` whose
    /// record `R` holds a list or a record at any depth (docs/adr/0108, D13
    /// item 1): each element the machine's own record, as a map holds one at a
    /// key (D12 rule 9), appended to as a copy of the record named, read
    /// through an index and a `<foreach>`, and saved as the array of its
    /// records. A lowering that holds a record of that kind but no list of
    /// them refuses such a variable by name, naming that section.
    pub record_lists: bool,
    /// Whether it holds a record whose field is a map or a set (docs/adr/0108,
    /// D13 item 2) in the two places such a record stands in, each the
    /// machine's own record: a `record:R` variable, each map and set of it
    /// starting empty, and the value of a map, put whole and written through
    /// its place (`m[k].field`). Such a record has no wire form, so no other
    /// position holds one whatever the lowering. A lowering that holds a
    /// record and a map but no map inside a record refuses such a variable by
    /// name, naming that section.
    pub record_maps: bool,
    /// Whether it lowers a host action's argument that reads the payload of
    /// an event whose schema holds a composition (`<sce:arg expr>` of a
    /// `<sce:action>`): a field of an EventSchema that holds a list or a
    /// record beside it, and a field of the record a row of a link carries,
    /// which holds the row's `link` and the framer's value (docs/adr/0111,
    /// D1). The judge types such an argument for every lowering, by the one
    /// answer of what `_event.data` is on a transition
    /// ([`crate::forge::type_ctx::StaticScope::event_data`]). The Interpreter's
    /// walk lowers each argument as it lowers any expression of the
    /// transition. A generated backend renders the call ahead of its walk
    /// (`crate::forge::native_action`), reading the record its typed channel
    /// binds for the call, and a text or a byte string of it lent as the
    /// method takes it (docs/adr/0124, amendment of 2026-12-08, "a host
    /// action's argument reads the record its event carries"); a backend
    /// whose row holds none of it refuses the argument by name.
    pub host_arguments: bool,
}

impl ComposedLowering {
    /// The Interpreter's ecmascript lowering, the row of a lowering that is no
    /// generated backend and so has no line of [`Self::of`]: it reads a composed
    /// payload at any depth, takes a list whole and sends a composed value, as
    /// its target spells the walks
    /// ([`crate::forge::composed_lowering::JsComposed`]), holds a union as the
    /// wire's own object (docs/adr/0092, section 7, the Interpreter row), and
    /// holds a variable of a record that holds a composition as the plain
    /// object a lift reads whole by the same walk (`Lifted::Whole`), which no
    /// saved state of the Interpreter keeps (docs/adr/0087, Landing order item
    /// 8), and holds a map or a set variable as the array of its entries, read
    /// and written through the canonical text of each key (docs/adr/0108, D10
    /// and "Order of work", step 4), and a map of a nested value as the nested
    /// array, each write through a nested place copying the path to the root
    /// (D12), and a list of texts as an array of strings, each appended held to
    /// its element's bound by the library's `bounded`, and a list of records
    /// that hold a list as the array of their plain objects (D13 item 1), and
    /// a record that holds a map as the plain object whose field is the array
    /// of the map's entries, written through its place as a nested map is
    /// (D13 item 2). A map whose type names the comparison its keys are walked
    /// in is the same array kept in that order, a put of an absent key placed
    /// by the library's binary search under the comparison's function
    /// (docs/adr/0207, D5 and "Order of work", step 3). A host action's
    /// argument that reads a composed payload is the expression it is, which
    /// its walk lowers where the action stands. Pinned beside that
    /// spelling (`composed_lowering/ecmascript.rs`).
    pub const ECMASCRIPT: Self = Self {
        name: "ecmascript",
        reads: true,
        copies: true,
        unions: true,
        records: true,
        sends: true,
        maps: true,
        map_values: true,
        map_orders: true,
        map_lookups: true,
        text_lists: true,
        record_lists: true,
        record_maps: true,
        host_arguments: true,
    };

    /// What some generated backend lowers: the gate every route asks before a
    /// backend is chosen (`analyzer::can_generate_static`) refuses only
    /// what none lowers, and each backend asks its own ([`Self::of`]) where it is
    /// generated. Each position is the union of [`Self::of`] over every backend,
    /// but a map: the checker judges one before any lowering holds one
    /// (docs/adr/0108, "Order of work", step 3), so `check` accepts a well-formed
    /// map and every lowering that holds none refuses it by name ([`Self::maps`]),
    /// and so a map of a nested value ([`Self::map_values`]) and a record that
    /// holds a map ([`Self::record_maps`]).
    pub const ANY_BACKEND: Self = Self {
        name: "backend",
        reads: true,
        copies: true,
        unions: true,
        records: true,
        sends: true,
        maps: true,
        map_values: true,
        map_orders: true,
        map_lookups: true,
        text_lists: true,
        record_lists: true,
        record_maps: true,
        host_arguments: true,
    };

    /// What the backend `language` lowers: the one table of what each
    /// backend lowers of a composed value, a row per backend. A backend whose
    /// machine spells the walks over a composed value
    /// ([`crate::forge::static_lowering::StaticTarget::composed_spelling`],
    /// [`crate::forge::static_lowering::StaticTarget::composed_send_spelling`])
    /// reads a composed payload at any depth, takes a list whole and sends a
    /// composed value; one whose spelling holds a union reads a payload that
    /// holds one too; one whose lift reads a value whole by the walk and whose
    /// saved state keeps a record by its type holds a variable of a record that
    /// holds a composition ([`Self::records`]); every other backend lowers no
    /// composed value yet.
    ///
    /// A backend's step flips its own row and nothing else: the rows stand a
    /// line apart, so two steps landed side by side touch no line in common,
    /// and every test that asks which backends lower a position asks this
    /// table rather than listing them (ARCHITECTURE.md, "Composed Values: One
    /// Walk, One Module per Backend").
    pub fn of(language: crate::language::Language) -> Self {
        use crate::language::Language;
        let none = Self {
            name: language.canonical_name(),
            reads: false,
            copies: false,
            unions: false,
            records: false,
            sends: false,
            maps: false,
            map_values: false,
            map_orders: false,
            map_lookups: false,
            text_lists: false,
            record_lists: false,
            record_maps: false,
            host_arguments: false,
        };
        let walks = Self {
            reads: true,
            copies: true,
            sends: true,
            ..none
        };
        match language {
            // A map or a set variable is held in the runtime's `BoundedMap` and
            // `BoundedSet` (docs/adr/0108, "Order of work", step 5), and a map
            // whose value is a map, a set, a list or a record that holds a list,
            // each written in place where its map holds it (D12); a map
            // walked in the order of the comparison its type names is the
            // runtime's map of that order, a unit type of the machine's whose
            // comparison calls the generated algorithm (docs/adr/0207, "Order
            // of work", step 4); a list of texts in
            // `BoundedList<SceString<N>, M>` (docs/adr/0086, section 7.3); a
            // list of records that hold a list in the `BoundedList` of the
            // machine's own record (D13 item 1); a record that holds a map in
            // the machine's own record, the field a `BoundedMap` declared as
            // a map variable's is and seeded where the machine is built (D13
            // item 2). A host action's argument reads a composed payload through
            // the parts the hook is handed it in, a text and a byte string
            // borrowed for the call (docs/adr/0124, as amended 2026-12-07).
            Language::Rust => Self {
                unions: true,
                records: true,
                maps: true,
                map_values: true,
                map_orders: true,
                map_lookups: true,
                text_lists: true,
                record_lists: true,
                record_maps: true,
                host_arguments: true,
                ..walks
            },

            Language::Kotlin => Self {
                unions: true,
                records: true,
                ..walks
            },

            Language::Go => Self {
                unions: true,
                records: true,
                ..walks
            },

            Language::Python => Self {
                unions: true,
                records: true,
                ..walks
            },

            // A host action's argument reads a composed payload, a link's row
            // among them, through the struct the typed channel binds for the
            // call, each field as the type a C++ machine holds it in, and a byte
            // string lent on as the view the struct holds (docs/adr/0233, D9
            // step 2).
            Language::Cpp => Self {
                unions: true,
                records: true,
                host_arguments: true,
                ..walks
            },

            // ... and in the type `sce/c/forge/map.h` declares for its parts and
            // its bound, reserved in the machine (step 6), a map of a map, a
            // list or a record that holds a composition among them, each
            // written in place (docs/adr/0108, D12); a map walked in the order
            // of the comparison its type names in the type the header's
            // ordered macros declare over a function of the machine's that
            // calls the generated algorithm (docs/adr/0207, "Order of work",
            // step 5); a list of texts in the machine's list layout over the
            // buffer of its element's bound (docs/adr/0086, section 7.3); a
            // list of records that hold a list in the machine's list layout
            // over its own record (D13 item 1); a record that holds a map in
            // the machine's own record, the field the type a map variable of
            // its type is held in, started where the record stands (D13 item
            // 2). A host action's argument reads a composed payload through the
            // struct the event's data points at, a byte string as the view of
            // it (docs/adr/0124, as amended 2026-12-08).
            Language::C11 => Self {
                unions: true,
                records: true,
                maps: true,
                map_values: true,
                map_orders: true,
                text_lists: true,
                record_lists: true,
                record_maps: true,
                host_arguments: true,
                ..walks
            },

            Language::Swift => Self {
                unions: true,
                records: true,
                ..walks
            },
        }
    }
}

/// Refuse by name each composed value (docs/adr/0086) a statechart's
/// expressions are typed over and `lowering` does not lower yet (section 7.3):
/// a variable whose type is a composition no slot's lowering holds
/// ([`crate::forge::value_type::WrittenType::slot_view`]), a variable whose
/// type names, at any depth, a record of a schema whose field is a list, a
/// record or an optional over either (but `record:R` and `optional<record:R>`
/// themselves where `lowering` holds one, [`ComposedLowering::records`]), a read of
/// `_event.data` on a transition taken on such a schema's event (unless
/// `lowering` reads one,
/// [`ComposedLowering::reads`]), a host action's argument that reads it there
/// (unless `lowering` lowers one, [`ComposedLowering::host_arguments`]), a
/// `<send>` of that event (unless `lowering`
/// sends one, [`ComposedLowering::sends`]) and a `<raise>` of it, a read of a
/// payload that holds a union at any depth where `lowering` holds none
/// ([`ComposedLowering::unions`]), and a list taken whole into a list variable
/// from a place. A record that holds a map or a set (docs/adr/0108, D13 item 2)
/// is refused in every place but the two it stands in, a `record:R` variable
/// and the value of a map, whatever `lowering` is, and in those two, and where
/// the statechart imports one at all, by a lowering whose records hold no map
/// ([`ComposedLowering::record_maps`]).
///
/// Each refusal names the construct and the lowering that asks and has none of
/// it, as every backend's refusal of what it does not lower yet names the
/// backend: `ecmascript` where the Interpreter's lowering asks, `backend` where
/// the gate every generated backend passes asks, and a backend's own name where
/// that backend is generated ([`composed_uses_unlowered`]).
///
/// The one place that decides what is lowered, keyed by the lowering: it runs
/// in the gate every route asks before it generates or judges a machine
/// (`analyzer::can_generate_static`, with
/// [`ComposedLowering::ANY_BACKEND`]), where each backend is generated, and
/// where the Interpreter's lowering reads the model, after the document's
/// expressions were judged at any depth where it was parsed
/// ([`crate::forge::static_datamodel::check`]), so no lowering meets a
/// composed value it does not lower. A lowering that does not read a composed
/// payload takes the entry views ([`SCXMLModel::entry_event_schemas`],
/// [`SCXMLModel::entry_records`]), which leave such a schema out, and none of
/// them meets the schema's event as an event that carries no schema. A
/// host-run invocation's request and result are refused where the invoke is
/// judged ([`crate::forge::typed_invoke::validate`]).
pub fn check_composed_uses(
    scxml: &SCXMLModel,
    diag_label: &str,
    lowering: ComposedLowering,
) -> Result<(), Located<ForgeError>> {
    match first_unlowered_composed_use(scxml, lowering) {
        None => Ok(()),
        Some((detail, at)) => Err(Located::new(
            crate::forge::error::GenerateError::unsupported(detail).into(),
            diag_label,
            at.as_ref().and_then(|at| at.line),
            at.and_then(|at| at.col),
        )),
    }
}

/// [`check_composed_uses`] where a backend is generated: the same decision,
/// keyed by the backend ([`ComposedLowering::of`]), as the refusal its
/// generator returns. A Rust machine lowers the same on every profile: the
/// types it holds a composed value in are inline where there is no allocator
/// (docs/adr/0086, section 7.4).
/// Asked before the backend reads anything of the model, so the backend that
/// does not lower a composed value refuses it by name rather than meet it.
pub fn composed_uses_unlowered(
    scxml: &SCXMLModel,
    lowering: ComposedLowering,
) -> Result<(), crate::forge::error::GenerateError> {
    match first_unlowered_composed_use(scxml, lowering) {
        None => Ok(()),
        Some((detail, at)) => Err(crate::forge::error::GenerateError::unsupported_at(
            detail, at,
        )),
    }
}

/// The first use of a composed value in `scxml` that `lowering` does not
/// lower, as the sentence that refuses it and where it is written.
fn first_unlowered_composed_use(
    scxml: &SCXMLModel,
    lowering: ComposedLowering,
) -> Option<(String, Option<SourceLocation>)> {
    let ComposedLowering {
        name: lowering,
        reads: lowers_reads,
        copies: lowers_copies,
        unions: lowers_unions,
        records: lowers_records,
        sends: lowers_sends,
        maps: lowers_maps,
        map_values: lowers_map_values,
        map_orders: lowers_map_orders,
        map_lookups: lowers_map_lookups,
        text_lists: lowers_text_lists,
        record_lists: lowers_record_lists,
        record_maps: lowers_record_maps,
        host_arguments: lowers_host_arguments,
    } = lowering;
    // Each refusal names the construct and the lowering that has none of it,
    // as every backend's refusal of what it does not lower yet does.
    let not_lowered = |detail: String, at: Option<SourceLocation>| Some((detail, at));
    let refused = |schema: &EventSchemaModel,
                   composed: crate::forge::model::ComposedField,
                   position: &str,
                   at: Option<SourceLocation>| {
        not_lowered(
            format!(
                "{}: the field `{}` holds `{}`, a type of the language, and {position} has no \
                 {lowering} lowering of its {} yet (docs/adr/0086, section 7.3)",
                schema.name,
                composed.field,
                composed.composition.place,
                composed.composition.constructor
            ),
            at,
        )
    };
    // Where a variable's type is written, in the document's own file.
    let file = scxml
        .source_location
        .as_ref()
        .map(|at| at.file.clone())
        .unwrap_or_default();
    let variables = scxml.variables.iter().chain(
        scxml
            .states
            .values()
            .flat_map(|state| state.datamodel.iter()),
    );
    let mut lists = std::collections::BTreeSet::new();
    // The scope the statechart names its types in, read once and only where a
    // variable names a record.
    let mut type_scope: Option<crate::forge::value_type::TypeScope> = None;
    for var in variables {
        let Some(ty) = var.value_type.as_ref() else {
            continue;
        };
        let at = var
            .value_type_spelling
            .as_ref()
            .map(|spelling| SourceLocation {
                file: file.clone(),
                line: Some(spelling.row()),
                col: Some(spelling.col()),
            });
        // docs/adr/0108, D13 item 2: a record that holds a map or a set has no
        // wire form, and stands in two places, each the machine's own record:
        // a `record:R` variable, and the value of a map at any depth of a map
        // held at a key, which a statement puts whole. Every other place that
        // names one is refused by name whatever the lowering, and those two by
        // a lowering whose records hold no map yet.
        for alias in ty.record_aliases() {
            let scope: &crate::forge::value_type::TypeScope =
                type_scope.get_or_insert_with(|| crate::forge::value_path::statechart_scope(scxml));
            let Some(found) = crate::forge::value_type::record_held_map(alias, scope) else {
                continue;
            };
            let whole = ty.record_alias() == Some(alias);
            let names = format!(
                "<data id=\"{}\">: `{ty}` in a statechart's variable names record:{alias}, \
                 whose field `{}` holds `{}`",
                var.id, found.field, found.place
            );
            let stands = !var.from_deployment && found.held && ty.holds_whole_or_at_a_key(alias);
            if !stands {
                return not_lowered(
                    format!(
                        "{names}, and a record that holds a map or a set is held by a \
                         `record:{alias}` variable and as the value of a map, which a statement \
                         puts whole, and nowhere else: in no list, no optional value, no key and \
                         no value a deployment supplies ({})",
                        crate::forge::value_type::HELD_RECORD_LANDING
                    ),
                    at,
                );
            }
            let lowered = lowers_records
                && lowers_record_maps
                && (whole || (lowers_maps && lowers_map_values));
            if !lowered {
                return not_lowered(
                    format!(
                        "{names}, and has no {lowering} lowering of a record that holds a map or \
                         a set yet ({})",
                        crate::forge::value_type::HELD_RECORD_LANDING
                    ),
                    at,
                );
            }
        }
        // ... and no union holds one: a union whose case does is refused where
        // a variable names it, whatever the lowering.
        for alias in ty.union_aliases() {
            let scope: &crate::forge::value_type::TypeScope =
                type_scope.get_or_insert_with(|| crate::forge::value_path::statechart_scope(scxml));
            if let Some(found) = crate::forge::value_type::union_held_map(alias, scope) {
                return not_lowered(
                    format!(
                        "<data id=\"{}\">: `{ty}` in a statechart's variable names union:{alias}, \
                         a case of which holds `{}` in `{}`, and a record that holds a map or a \
                         set is held in no union ({})",
                        var.id,
                        found.place,
                        found.field,
                        crate::forge::value_type::HELD_RECORD_LANDING
                    ),
                    at,
                );
            }
        }
        // A value the deployment supplies (docs/adr/0109, D12) is no slot of
        // the machine's: it is held in the type the walks over a composed value
        // give it, read out of the configuration by their reader, and only read
        // by the machine, never written, saved or published, as a delivery's
        // field is. A lowering that reads a composed value at any depth, a
        // union among them, holds it whatever it holds of a variable; one that
        // does not is held to a variable's rule below, and every lowering
        // that reads no deployment value refuses it by name where it is
        // generated.
        if var.from_deployment && lowers_reads && lowers_unions {
            continue;
        }
        // A variable that is itself a map or a set is held where the lowering
        // holds one (docs/adr/0108, D10); the checker refuses one held inside
        // another type, and one of a value it does not read
        // ([`crate::forge::static_datamodel::check`]).
        // So is a JSON object of no schema, which every lane that serves none
        // refuses by name before it is asked this
        // ([`crate::forge::json_object_lanes`]).
        // So is a decimal and one that may be absent (docs/adr/0162, D12), which
        // every lane that serves none refuses by name too
        // ([`crate::forge::decimal_lanes`]); one inside another type is a
        // composition no slot holds yet, refused below.
        let decimal = ty.present_decimal().is_some();
        let view =
            if (lowers_maps && ty.map_key().is_some()) || ty.json_object().is_some() || decimal {
                Ok(ty)
            } else {
                ty.variable_view(lowers_unions, lowers_text_lists)
            };
        if let Err(composition) = view {
            // A map's or a set's lowering lands lane by lane (docs/adr/0108,
            // D10), and its refusal names that record.
            let basis = composition
                .landing()
                .unwrap_or("docs/adr/0086, section 7.3");
            return not_lowered(
                format!(
                    "<data id=\"{}\">: `{}` in a statechart's variable is a type of the \
                     language, and has no {lowering} lowering of its {} yet ({basis})",
                    var.id, composition.place, composition.constructor
                ),
                at,
            );
        }
        // A map whose value is a map, a set, a list, or a record that holds a
        // composition, is held where the lowering holds a nested value
        // (docs/adr/0108, D12), and refused by name, naming that section, by a
        // lowering that holds a map but no nested value yet.
        if lowers_maps && !lowers_map_values {
            if let Some(nested) = nested_map_value(ty, scxml) {
                return not_lowered(
                    format!(
                        "<data id=\"{}\">: `{nested}` as the value of `{ty}` in a statechart's \
                         variable is a type of the language, and has no {lowering} lowering of a \
                         map whose value is a map, a set, a list or a record that holds one yet \
                         ({})",
                        var.id,
                        crate::forge::value_type::MAP_VALUE_LANDING
                    ),
                    at,
                );
            }
        }
        // A map or a set walked in the order of the comparison its type names,
        // at any depth of a map held at a key, is held where the lowering keeps
        // its walk in that order (docs/adr/0207, D5), and refused by name,
        // naming that record, by a lowering that holds a map but walks none so
        // yet (D8).
        if lowers_maps && !lowers_map_orders {
            if let Some(ordered) = ty.ordered_map() {
                return not_lowered(
                    format!(
                        "<data id=\"{}\">: `{ordered}` in a statechart's variable is a map or a \
                         set walked in the order of the comparison its type names, a type of the \
                         language, and has no {lowering} lowering of one yet ({})",
                        var.id,
                        crate::forge::value_type::MAP_ORDER_LANDING
                    ),
                    at,
                );
            }
        }
        // A map or a set of the sorted lookup is kept where the lowering keeps
        // its keys in order beside it (docs/adr/0263, D4), and refused by name
        // by a lowering that holds a map but none such (D6): it would not
        // meet the cost its type declares.
        if lowers_maps && !lowers_map_lookups {
            if let Some(sorted) = ty.sorted_map() {
                return not_lowered(
                    format!(
                        "<data id=\"{}\">: `{sorted}` in a statechart's variable is a map or a \
                         set of the sorted lookup, a type of the language, and has no {lowering} \
                         lowering of one yet ({})",
                        var.id,
                        crate::forge::value_type::MAP_LOOKUP_LANDING
                    ),
                    at,
                );
            }
        }
        // A variable of `record:R` or `optional<record:R>` whose `R` holds a
        // composition is the machine's own record where the lowering holds one
        // ([`ComposedLowering::records`]): built where it is declared by
        // definite assignment, which the judge holds it to
        // ([`crate::forge::static_datamodel::check`]), or starting absent until
        // a lift writes it whole; the records `R` holds are declared with it.
        // Every other variable that names such a record, inside a list, is
        // refused by name.
        let mut held_whole: Vec<&str> = Vec::new();
        if lowers_records {
            held_whole.extend(
                ty.record_alias()
                    .or_else(|| ty.optional_elem().and_then(|elem| elem.record_alias())),
            );
            // ... and so is the record a map holds at a key, at every depth of
            // a map held at a key, where the lowering holds a nested value
            // (docs/adr/0108, D12 rule 9).
            if lowers_maps && lowers_map_values {
                let mut value = ty.map_value();
                while let Some(at) = value {
                    held_whole.extend(at.record_alias());
                    value = at.map_value();
                }
            }
            // ... and so is the record a list holds as its element, where the
            // lowering holds a list of them (docs/adr/0108, D13 item 1).
            if lowers_record_lists {
                held_whole.extend(ty.list_elem().and_then(|elem| elem.record_alias()));
            }
        }
        let listed = ty.list_elem().and_then(|elem| elem.record_alias());
        for alias in ty.record_aliases() {
            if held_whole.contains(&alias) {
                continue;
            }
            let Some(schema) = scxml.imported_records.get(alias) else {
                continue;
            };
            if let Err(composed) = schema.entry_schema() {
                // A lowering that holds such a record but no list of them names
                // the section that lands one (docs/adr/0108, D13 item 1).
                if lowers_records && listed == Some(alias) {
                    return not_lowered(
                        format!(
                            "<data id=\"{}\">: `{ty}` in a statechart's variable is a list of \
                             records of {}, whose field `{}` holds `{}`, and has no {lowering} \
                             lowering of a list of such records yet ({})",
                            var.id,
                            schema.name,
                            composed.field,
                            composed.composition.place,
                            crate::forge::value_type::HELD_RECORD_LANDING
                        ),
                        at,
                    );
                }
                return refused(schema, composed, "a statechart's variable", at);
            }
        }
        if ty.list_elem().is_some() {
            lists.insert(var.id.as_str());
        }
    }
    // ... and a lowering whose records hold no map reads no record that holds
    // one, whatever names it: the statechart's import of it is refused by name
    // where no variable was (docs/adr/0108, D13 item 2), so no walk of that
    // lowering meets a type it spells nothing for.
    if !lowers_record_maps && !scxml.imported_records.is_empty() {
        let scope: &crate::forge::value_type::TypeScope =
            type_scope.get_or_insert_with(|| crate::forge::value_path::statechart_scope(scxml));
        for (alias, schema) in &scxml.imported_records {
            if let Some(found) = crate::forge::value_type::record_held_map(alias, scope) {
                return not_lowered(
                    format!(
                        "{}: the field `{}` holds `{}`, and a statechart that imports it as \
                         record:{alias} has no {lowering} lowering of a record that holds a map \
                         or a set yet ({})",
                        schema.name,
                        found.field,
                        found.place,
                        crate::forge::value_type::HELD_RECORD_LANDING
                    ),
                    None,
                );
            }
        }
    }
    let composed_schema = |event: &str| {
        let schema = scxml.imported_event_schemas.get(event)?;
        schema
            .entry_schema()
            .err()
            .map(|composed| (schema, composed))
    };
    // A place that names no row is no place to point at.
    let at_location = |location: &Option<SourceLocation>| {
        location.clone().filter(|location| location.line.is_some())
    };
    // A lowering that holds no union reads no payload that holds one at any
    // depth (docs/adr/0092, section 7), whatever else it reads of a composed
    // value: the field that holds it, and the union as it is written. A place
    // that holds a union is a payload's or a variable's, each refused here
    // first, so no `<send>` that such a lowering writes meets one. The records
    // are read only where that is asked.
    let union_records = (!lowers_unions && lowers_reads)
        .then(|| crate::forge::composed_lowering::StatechartRecords::of(scxml));
    let unlowered_union = |schema: &EventSchemaModel| {
        let records = union_records.as_ref()?;
        let within = scxml
            .imported_records
            .iter()
            .find(|(_, held)| held.name == schema.name)
            .map(|(alias, _)| alias.as_str());
        schema.fields.iter().find_map(|field| {
            crate::forge::composed_lowering::union_reached(&field.sce_type, within, records).map(
                |union| crate::forge::model::ComposedField {
                    field: field.id.clone(),
                    composition: crate::forge::value_type::Composition::of(&union),
                },
            )
        })
    };
    let mut states: Vec<_> = scxml.states.values().collect();
    states.sort_by_key(|s| s.document_order);
    for state in states {
        for trans in &state.transitions {
            let Some((schema, composed)) = composed_schema(trans.event.as_str()) else {
                continue;
            };
            // A host action's argument that reads a composed payload is lowered
            // where the lowering renders the call by the record its typed
            // channel binds ([`ComposedLowering::host_arguments`]); any other
            // lowering that reads the payload refuses the argument by name,
            // where the action is written.
            if lowers_reads && !lowers_host_arguments {
                if let Some(action) = trans
                    .actions
                    .iter()
                    .find_map(crate::forge::native_action::first_reading_event_data)
                {
                    return refused(
                        schema,
                        composed,
                        "a host action's argument that reads `_event.data`",
                        at_location(&action.source_location)
                            .or_else(|| at_location(&trans.source_location)),
                    );
                }
            }
            // A lowering that reads a composed payload takes every read of one
            // but of a union it does not hold.
            let composed = if lowers_reads {
                match unlowered_union(schema) {
                    Some(union) => union,
                    None => continue,
                }
            } else {
                composed
            };
            let mut reads = references_event_data_lexically(&trans.cond);
            for action in &trans.actions {
                action.walk(&mut |a| reads |= action_reads_event_data(a));
            }
            if reads {
                return refused(
                    schema,
                    composed,
                    "a statechart's read of `_event.data`",
                    at_location(&trans.source_location),
                );
            }
        }
    }
    // Every block of executable content, a `<history>`'s default transition
    // included at the history's parent, in the order the states are written.
    let blocks = scxml.content_blocks_in_document_order();
    let mut sent = None;
    let mut copied = None;
    for action in blocks.iter().flat_map(|block| block.actions()) {
        action.walk(&mut |a| {
            // A `<send>` carries the event's data in its pairs, which a
            // lowering that sends a composed value writes; that it leaves out
            // no field was judged where the document was read
            // ([`check_send_side`]). A `<raise>` carries no data, so none
            // writes a composed value of its event.
            let unlowered = match a.action_type.as_str() {
                "send" => !lowers_sends,
                "raise" => true,
                _ => false,
            };
            if sent.is_none() && unlowered {
                sent = composed_schema(a.event.as_str())
                    .map(|(schema, composed)| (schema, composed, a));
            }
            if copied.is_none()
                && !lowers_copies
                && a.action_type == "assign"
                && lists.contains(a.location.trim())
                && reads_a_place(&a.expr)
            {
                copied = Some(a);
            }
        });
    }
    if let Some((schema, composed, action)) = sent {
        return refused(
            schema,
            composed,
            &format!("a statechart's <{}> of its event", action.action_type),
            at_location(&action.source_location),
        );
    }
    if let Some(action) = copied {
        return not_lowered(
            format!(
                "<assign location=\"{}\" expr=\"{}\">: a list taken whole from `{}` is a value \
                 of the language, and has no {lowering} lowering of a whole copy of a list \
                 yet (docs/adr/0086, section 7.3)",
                action.location.trim(),
                action.expr.trim(),
                action.expr.trim()
            ),
            at_location(&action.source_location),
        );
    }
    None
}

/// The value of the map or set `ty`, at any depth of a map held at a key, that
/// only a lowering of a nested value holds (docs/adr/0108, D12): a map, a set,
/// a list, or a record whose schema holds a composition. `None` for a map of
/// values of one entry each, and for a type that is no map.
fn nested_map_value<'t>(
    ty: &'t crate::forge::model::AlgorithmValueType,
    scxml: &SCXMLModel,
) -> Option<&'t crate::forge::model::AlgorithmValueType> {
    let value = ty.map_value()?;
    let composed_record = value
        .record_alias()
        .and_then(|alias| scxml.imported_records.get(alias))
        .is_some_and(|schema| schema.entry_schema().is_err());
    (value.is_container() || composed_record).then_some(value)
}

/// Whether `expr` is a place a value is held at, a name and the fields,
/// elements and present values read after it
/// ([`crate::forge::expr::written_place`]), rather than a call or an operation.
fn reads_a_place(expr: &str) -> bool {
    crate::forge::expr::written_place(expr).is_some()
}

/// Whether an expression `action` itself carries, not one of an action nested
/// inside it, reads `_event.data`: the attributes a statement, a condition, a
/// loop, a send and its params are written in.
pub(crate) fn action_reads_event_data(action: &Action) -> bool {
    [
        &action.expr,
        &action.location,
        &action.cond,
        &action.array,
        &action.targetexpr,
        &action.delayexpr,
        &action.eventexpr,
        &action.typeexpr,
        &action.contentexpr,
        &action.sendidexpr,
        &action.answers,
        &action.observed_origin,
        &action.observed_version,
    ]
    .into_iter()
    .map(String::as_str)
    .chain(
        action
            .nested_blocks()
            .into_iter()
            .filter_map(|block| block.cond),
    )
    .chain(
        action
            .params
            .iter()
            .flat_map(|param| [param.expr.as_str(), param.location.as_str()]),
    )
    .any(references_event_data_lexically)
}

pub fn resolve_imported_event_schemas(
    scxml: &SCXMLModel,
    event_schemas_by_doc_name: &BTreeMap<String, EventSchemaModel>,
) -> BTreeMap<String, EventSchemaModel> {
    let mut resolved: BTreeMap<String, EventSchemaModel> = BTreeMap::new();
    for (_, schema) in imported_schemas(scxml, event_schemas_by_doc_name) {
        // First occurrence wins; the per-statechart duplicate-event-
        // name case is rejected upstream as `validation/incompatible-
        // attributes` so the resolver's silent skip here is the
        // conservative-defensive path (no diagnostic double-emit).
        // Owned clones (rather than references) keep the resolver's
        // output shape compatible with the existing `check` /
        // `check_send_side` signatures — schemas are author-bounded
        // small structs and the per-statechart resolution runs once
        // per statechart per build.
        resolved
            .entry(schema.event_name.clone())
            .or_insert_with(|| schema.clone());
    }
    resolved
}

/// Width-narrowing support — resolve the statechart's
/// `<sce:import kind="enum">` declarations into the per-statechart
/// `alias → EnumModel` map consumed by the literal-width narrowing
/// inside [`check_comparison_type`] and [`check_send_param`].
///
/// Shape mirrors [`resolve_imported_event_schemas`]: `enums_by_doc_name`
/// is the orchestrator's build-wide Enum registry keyed by file stem;
/// `scxml.forge_imports` is filtered to entries whose `kind` is
/// `ForgeKind::Enum`, each surviving import's `src` is resolved to its
/// file stem and matched against the registry, then keyed in the
/// returned map by the import's authored `alias` so the validators can
/// look up by `SceType::Enum(EnumRef { alias }).alias` directly.
///
/// These are the names the statechart's own text writes. A field of an
/// imported schema names its enum by the alias the schema imports it
/// under, which is the schema's and not the statechart's: the field is
/// renamed to the statechart's name for the same enum document where the
/// schema is imported ([`name_schema_enums`], docs/adr/0054), and the
/// validators read it through [`held_enums`], which adds the enums a
/// schema holds that the statechart does not import.
///
/// Returns empty when the statechart declares no Enum imports — the
/// non-narrowing baseline path remains zero-cost.
pub fn resolve_imported_enums(
    scxml: &SCXMLModel,
    enums_by_doc_name: &BTreeMap<String, EnumModel>,
) -> BTreeMap<String, EnumModel> {
    let mut resolved: BTreeMap<String, EnumModel> = BTreeMap::new();
    for import in &scxml.forge_imports {
        if !matches!(import.kind, ForgeKind::Enum) {
            continue;
        }
        let Some(stem) = Path::new(&import.src).file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(em) = enums_by_doc_name.get(stem) else {
            continue;
        };
        // First occurrence wins; per-statechart duplicate-alias is
        // already rejected upstream by `validate_and_enrich_imports`
        // as `validation/duplicate-alias` so the silent-skip here is
        // the conservative-defensive path (no diagnostic double-emit).
        resolved
            .entry(import.alias.clone())
            .or_insert_with(|| em.clone());
    }
    resolved
}

/// Every enum a statechart holds a value of, by the name its variables and the
/// fields of its schemas name it by: the enums it imports (`imported`, by alias)
/// and the enums a field of one of its schemas holds that it does not
/// (`schema_enums`, [`name_schema_enums`]). The two never share a name.
pub fn held_enums(
    imported: &BTreeMap<String, EnumModel>,
    schema_enums: &BTreeMap<String, EnumModel>,
) -> BTreeMap<String, EnumModel> {
    imported
        .iter()
        .chain(schema_enums)
        .map(|(name, model)| (name.clone(), model.clone()))
        .collect()
}

/// A record a statechart holds through a schema it imports and does not import
/// itself (docs/adr/0086, section 1.8, amended 2026-12-03): its schema, as every
/// reader of a record's fields reads it, and the record with the scope its own
/// document names types in, as a place that holds it is typed.
#[derive(Debug, Clone)]
pub struct ReachedRecord {
    pub schema: EventSchemaModel,
    pub scoped: crate::forge::value_type::ScopedRecord,
}

/// Name each record a schema `model` imports holds, at any depth, whose document
/// `model` does not import, and keep it in [`SCXMLModel::schema_records`] with
/// its schema read from `schemas` (the event schemas the walk of the imports
/// read, by identity, [`crate::forge::import_source::ImportedTypes`]).
///
/// A type is resolved in the scope of the document that declares it (docs/adr/0086,
/// section 1.8, amended 2026-12-03): a schema's `record:Terms` names the
/// document the schema's own import resolves to, and the statechart that imports
/// the schema holds a value of it whatever the statechart imports, as a module
/// sees the types of a type it imports through that type's own module. A record
/// the statechart imports under any alias is held under that alias, which every
/// reader finds by the record's identity ([`crate::forge::composed_lowering::StatechartRecords`]);
/// a record it does not import is held under a name made from the record
/// document's own name, as an enum a schema's field holds is (docs/adr/0054,
/// [`name_schema_enums`]). The name is never the spelling of one of the
/// statechart's own aliases (a suffix `_2`, `_3`... is added where it would be),
/// and the statechart's text cannot write it: its expressions and its variables
/// name the records it imports and no other, so a `record:<alias>` it writes
/// itself is refused without its import as before. A record whose document
/// could not be read is left out: the import pass reports the document.
///
/// A record held already, by a call for the schemas of another set of imports,
/// keeps its name: the records the message types of a test component hold are
/// named once their views are bound
/// ([`crate::forge::record_view::bind_messages`]), after the schemas' own.
///
/// Requires [`SCXMLModel::imported_type_scope`] to have been read.
pub fn name_schema_records(model: &mut SCXMLModel, schemas: &BTreeMap<String, EventSchemaModel>) {
    use crate::forge::value_type::{ScopedRecord, TypeScope};
    use std::collections::BTreeSet;
    /// Each record `scope` names at any depth, through its records' and its
    /// unions' own scopes, each document once, in the order the walk meets
    /// them: depth first, by alias at each depth.
    fn reach(scope: &TypeScope, seen: &mut BTreeSet<String>, reached: &mut Vec<ScopedRecord>) {
        for record in scope.records.values() {
            if seen.insert(record.identity.clone()) {
                reached.push(record.clone());
                reach(&record.scope, seen, reached);
            }
        }
        for union in scope.unions.values() {
            if seen.insert(union.identity.clone()) {
                reach(&union.scope, seen, reached);
            }
        }
    }
    let own: BTreeSet<&str> = model
        .imported_type_scope
        .records
        .values()
        .chain(model.schema_records.values().map(|held| &held.scoped))
        .map(|record| record.identity.as_str())
        .collect();
    let mut reached = Vec::new();
    reach(
        &model.imported_type_scope,
        &mut BTreeSet::new(),
        &mut reached,
    );
    // The spelling a name is declared under in every backend's machine: two
    // names of one spelling would be two records in one type.
    let spelled = |name: &str| crate::letter_case::to_pascal_case(name.to_string());
    let mut taken: Vec<String> = model
        .imported_records
        .keys()
        .chain(model.imported_type_scope.records.keys())
        .chain(model.schema_records.keys())
        .map(|alias| spelled(alias.as_str()))
        .collect();
    let mut held = BTreeMap::new();
    for record in reached {
        if own.contains(record.identity.as_str()) {
            continue;
        }
        let Some(schema) = schemas.get(&record.identity) else {
            continue;
        };
        let base = record.name.as_str();
        let name = std::iter::once(base.to_string())
            .chain((2u32..).map(|n| format!("{base}_{n}")))
            .find(|candidate| !taken.contains(&spelled(candidate.as_str())))
            .expect("an endless run of names holds one a finite set does not take");
        taken.push(spelled(name.as_str()));
        held.insert(
            name,
            ReachedRecord {
                schema: schema.clone(),
                scoped: record,
            },
        );
    }
    model.schema_records.extend(held);
}

/// Name each enum field of the schemas `model` imports by `model`'s own name for
/// the enum document the field holds (docs/adr/0054), in
/// [`SCXMLModel::imported_event_schemas`], [`SCXMLModel::imported_records`] and
/// the records it holds through them ([`SCXMLModel::schema_records`]) alike.
///
/// An alias is local to the document that declares it: a schema's
/// `enum:Command` names the enum document the schema's own
/// `<sce:import kind="enum" as="Command">` resolves to, and says nothing about
/// what `Command` names in a statechart that imports the schema. The document
/// is what the field holds ([`crate::forge::schema_revision::EnumDocuments::by_field`],
/// read from the schema's own imports), so the field is renamed to:
///
/// - the alias the statechart imports that document under, the schema's own
///   alias first when the statechart imports the document under it too, so a
///   field and a variable of one enum are one type, and a statechart that names
///   the enum in its text names the same value the field holds;
/// - or, where the statechart does not import the document, a name made from
///   the enum document's own name, kept in [`SCXMLModel::schema_enums`] with the
///   enum. The statechart's text cannot write it: its expressions name the
///   enums it imports, and this is none of them. Its spelling in each backend
///   cannot be the spelling of an import's alias either, so it never stands for
///   a type another enum is held in.
///
/// A field whose enum document could not be read keeps the schema's alias: the
/// import pass reports the document.
///
/// Requires [`SCXMLModel::enum_documents`] to have been read.
pub fn name_schema_enums(model: &mut SCXMLModel) {
    let documents = &model.enum_documents;
    // The spelling a name is declared under in every backend's machine
    // (`<Machine><Name>Enum`): two names one spelling would be two enums in
    // one type.
    let spelled = |name: &str| crate::letter_case::to_pascal_case(name.to_string());
    let imported: Vec<String> = model
        .imported_enums
        .keys()
        .chain(documents.by_alias.keys())
        .map(|name| spelled(name.as_str()))
        .collect();
    // The name made for each enum document the statechart does not import, by
    // the document's key.
    let mut made: BTreeMap<String, String> = BTreeMap::new();
    let mut schema_enums: BTreeMap<String, EnumModel> = BTreeMap::new();
    let schemas = model
        .imported_event_schemas
        .values_mut()
        .chain(model.imported_records.values_mut())
        .chain(
            model
                .schema_records
                .values_mut()
                .map(|record| &mut record.schema),
        );
    for schema in schemas {
        let Some(held_by_field) = documents.by_field.get(&schema.event_name) else {
            continue;
        };
        for field in &mut schema.fields {
            // An optional enum field holds a value of the same document when
            // present (docs/adr/0055), and a list of one holds values of it at
            // any depth (docs/adr/0086), so each is named alike: a field's type
            // has one leaf. An enum a record of the field holds is that record
            // schema's, named where the statechart holds the record, imported or
            // reached through a schema it imports (docs/adr/0086, section 1.8).
            let Some(reference) = field.sce_type.enum_leaf_mut() else {
                continue;
            };
            let Some(held) = held_by_field.get(&field.id) else {
                continue;
            };
            let own = |alias: &str| {
                documents
                    .by_alias
                    .get(alias)
                    .is_some_and(|document| document.key == held.key)
            };
            let name = if own(reference.alias.as_str()) {
                reference.alias.clone()
            } else if let Some(alias) = documents.by_alias.keys().find(|alias| own(alias.as_str()))
            {
                alias.clone()
            } else if let Some(name) = made.get(&held.key) {
                name.clone()
            } else {
                let taken = |candidate: &str| {
                    let candidate = spelled(candidate);
                    imported.contains(&candidate)
                        || made
                            .values()
                            .any(|name| spelled(name.as_str()) == candidate)
                };
                let base = held.model.name.as_str();
                let name = std::iter::once(base.to_string())
                    .chain((2u32..).map(|n| format!("{base}_{n}")))
                    .find(|candidate| !taken(candidate.as_str()))
                    .expect("an endless run of names holds one a finite set does not take");
                made.insert(held.key.clone(), name.clone());
                schema_enums.insert(name.clone(), held.model.clone());
                name
            };
            reference.alias = name;
        }
    }
    model.schema_enums = schema_enums;
}

/// EventSchema MCU native lowering — the
/// single source of truth for "is this transition guard expressible
/// without a runtime script engine".
///
/// Lower a guard `cond` that reads `_event.data.<field>` (whose
/// triggering event carries `schema`) into a native `target` expression,
/// renaming the `_event.data` access object to `accessor` (the generated
/// state machine's bound typed-payload variable, e.g. the `if let`
/// binding of the payload-enum variant). Each schema field is registered
/// in the type context under its `_event.data.<field>` access path so the
/// generalized member-path inference in [`crate::forge::expr`] resolves
/// each leaf to its declared concrete type.
///
/// Returns the emitted native expression on success. `Err` means the
/// guard cannot be lowered for `target`: there is deliberately NO
/// allow-list of permitted AST nodes — "native-conforming" is defined
/// purely as "the typed-expression pipeline emits it". The engine-need
/// analyzer ([`crate::script_engine_analyzer`]) treats `Err` as "keep the
/// script engine", and codegen emits `Ok(s)` as the native guard.
///
/// `Err` on its own is therefore NOT a rejection — falling back to the
/// script engine is a supported outcome (`static_hybrid`), not a failure.
/// What is not supported is falling back *silently*, so the two ways a
/// typed guard can fail to lower are separated at their source:
///
///   * it does not parse as a Forge expression — rejected up front by
///     [`check`], which is the only place that failure can be seen (this
///     function has already discarded it by the time it returns `Err`);
///   * it parses but has no native form (a datamodel identifier or call
///     with no binding inside the payload `matches!`) — a legal document
///     that keeps the script engine, and reports the fact through the
///     engine-need analyzer's [`crate::script_engine_analyzer::NeedsScriptEngineCause`]
///     list, which the stdout manifest carries so the degradation is
///     visible without being fatal.
pub fn lower_typed_guard(
    cond: &str,
    schema: &EntrySchema,
    accessor: &str,
    target: ExprTarget,
) -> Result<String, crate::forge::expr::Refusal> {
    // The dotted access-path keys must outlive `ctx` (whose `vars` map
    // borrows its keys), so they are owned here and borrowed in.
    let paths = event_payload_paths(schema);
    let mut ctx = TypeCtx::new();
    for (key, ty) in &paths {
        ctx.insert_var(key.as_str(), *ty);
    }
    let mut renames: HashMap<&str, &str> = HashMap::new();
    renames.insert(EVENT_DATA_PATH, accessor);
    transpile_typed(cond, target, &ctx, &renames, InferredType::Unknown)
}

/// Each field of `schema` under the access path an expression reads it by,
/// `_event.data.<field>`, with its declared type — owned, because a
/// [`TypeCtx`] borrows its keys: what [`lower_typed_guard`] types a guard of a
/// statechart under another data model by. A `sce-static` statechart's payload
/// is typed by walking its record's type instead, at any depth
/// ([`crate::forge::type_ctx::StaticScope::paths`]).
pub(crate) fn event_payload_paths(schema: &EntrySchema) -> Vec<(String, InferredType)> {
    schema
        .fields
        .iter()
        .map(|f| {
            (
                format!("{EVENT_DATA_PATH}.{}", f.id),
                InferredType::of_field(&f.sce_type),
            )
        })
        .collect()
}

/// `true` iff `schema` can back a native typed-payload channel. The
/// generated payload struct emits every declared field, so the channel
/// is only eligible when all fields resolve to a self-contained native
/// type. One field type is excluded:
///
///   * Enum-typed fields (`SceType::Enum`) carry their concrete width
///     in a *separate* imported Enum document whose `use`/`include`
///     would have to be threaded into the state-machine unit — until
///     that wiring exists, an enum-typed schema keeps the dynamic
///     `_event.data` baseline (the cond stays on the script engine)
///     rather than emit a payload struct that names an out-of-scope
///     type.
///
/// `bytes` fields ARE eligible: every backend carries the payload field
/// natively (C11 as a no-alloc bounded buffer `uint8_t[CAP]; size_t
/// _len`, the hosted backends as their owned byte-sequence type) and a
/// `bytes` guard lowers to a byte-identical equality on all six.
/// Forms that have no
/// representable native lowering — an ordering operator or a
/// non-printable-ASCII literal on a `bytes` operand — are kept off the
/// native path by [`guard_is_native_lowerable`]'s per-guard
/// representability check, not by excluding the schema:
/// a schema's other guards stay native.
///
/// This is the single eligibility rule shared by the engine-need
/// analyzer and the codegen path so the two never disagree.
pub fn schema_is_native_payload_eligible(schema: &EntrySchema) -> bool {
    // An optional field (docs/adr/0055) has no native payload type yet either:
    // the struct would need a carrier for absence, which is each backend's step
    // to declare, so a schema that holds one keeps the dynamic baseline.
    schema.fields.iter().all(|f| match &f.sce_type {
        EntryType::Scalar(SceType::Enum(_)) | EntryType::Optional { .. } => false,
        EntryType::Scalar(_) => true,
    })
}

/// `true` iff `cond` lowers natively on every backend SCE generates —
/// i.e. the document needs no runtime script engine to evaluate this
/// guard. The native form is a self-contained `matches!` over the
/// payload-enum variant, so all of the following must hold:
///
/// (a) the schema is payload-eligible
///     ([`schema_is_native_payload_eligible`]);
/// (b) the cond reads at least one typed `_event.data.<field>` (a guard
///     that touches no payload field is not a typed guard — it keeps the
///     normal native/script-engine path);
/// (c) the cond references *nothing else* —
///     [`cond_is_pure_typed_payload`]. A datamodel identifier, function
///     call, or `In()` predicate has no binding inside the payload
///     `matches!` guard; emitting it would produce a bare undefined
///     identifier (e.g. `retry_count` instead of `self.retry_count`).
///     Such mixed conds are legal — they keep the script-engine path, and
///     the engine-need analyzer records the fallback as a
///     [`crate::script_engine_analyzer::ScriptEngineCauseKind::TransitionGuard`]
///     that the stdout manifest carries, so the machine never loses its
///     native lowering without saying so;
/// (d) the expression lowers on *every* backend SCE generates —
///     [`ExprTarget::ALL`]. The verdict feeds the language-neutral
///     `native_typed_inject_events` switchboard SSOT, which is
///     all-or-nothing across backends: a guard one backend can emit but
///     another cannot must not be classed native, or the SSOT splits
///     ([`select_native_typed_guards`] doc, RFC §bytesguard-1.3). Earlier this
///     proxied all six by checking only Rust + Go on the documented
///     assumption that the other emitters never fail. Iterating
///     [`ExprTarget::ALL`] removes the proxy structurally — the verdict
///     can never again silently diverge from a backend it did not
///     consult, and a future fallible emitter path is covered the day it
///     lands. The accessor is irrelevant to lowerability (any valid
///     identifier renames cleanly), so a fixed placeholder is used.
///
/// (e) every comparison touching a `bytes` field is a
///     natively-representable form —
///     [`bytes_comparisons_are_native_representable`]. A `bytes` operand
///     under an ordering operator, or compared against a
///     non-printable-ASCII literal, has no byte-identical native
///     lowering (RFC §bytesguard-3 B2/B3); the hosted emitters would mangle it
///     silently (Go emits an illegal slice `<`; Python a `False`-always
///     `bytes < str`) rather than fail, so the verdict cannot rely on
///     the per-target lowering in (d) to reject it. This explicit
///     pre-check makes the verdict self-sufficient: the analyzer
///     (`compute_typed_inject_events`) runs it with no validation
///     barrier ahead of it, so a malformed `bytes` guard must be classed
///     non-native here, independent of the receive-side validator that
///     separately rejects the same forms in the forge codegen path.
pub fn guard_is_native_lowerable(cond: &str, schema: &EntrySchema) -> bool {
    if !schema_is_native_payload_eligible(schema) {
        return false;
    }
    let Ok(ast) = parse_to_ast(cond) else {
        return false;
    };
    if !cond_references_event_data(&ast) || !cond_is_pure_typed_payload(&ast) {
        return false;
    }
    if !bytes_comparisons_are_native_representable(&ast, schema) {
        return false;
    }
    ExprTarget::ALL
        .iter()
        .all(|&target| lower_typed_guard(cond, schema, "ev", target).is_ok())
}

/// `true` iff every comparison touching a `bytes`-typed `_event.data`
/// field in `ast` is a form with a byte-identical native lowering on all
/// six backends: an equality (`===` / `!==`) against a printable-ASCII
/// string literal. Ordering operators (`<`, `>`, `<=`, `>=`) on a
/// `bytes` operand and equality against a non-decodable literal have no
/// such lowering (RFC §bytesguard-3 B2/B3) and make the cond non-native. Each
/// comparison is classified by [`classify_bytes_comparison`] — the SAME
/// SSOT rule the receive-side validator renders as a diagnostic — so the
/// verdict and the diagnostic can never disagree about which forms are
/// representable. Non-comparison nodes and comparisons that touch no
/// `bytes` field are transparently recursed/accepted — the
/// pure-typed-payload check (c) has already excluded everything but typed
/// fields, literals, and operators.
fn bytes_comparisons_are_native_representable(ast: &TypedExpr, schema: &EntrySchema) -> bool {
    if let ExprKind::Binary { op, left, right } = &ast.kind {
        for (field_side, other) in [(left, right), (right, left)] {
            let Some(field) = extract_event_data_field(field_side, schema) else {
                continue;
            };
            // The same SSOT rule the validator uses: a bytes field
            // touched by a non-representable comparison (B2/B3) is not
            // natively lowerable.
            if matches!(field.sce_type.present_type(), SceType::Bytes)
                && classify_bytes_comparison(*op, other) != BytesComparisonForm::Representable
            {
                return false;
            }
        }
    }
    ast.children()
        .into_iter()
        .all(|child| bytes_comparisons_are_native_representable(child, schema))
}

/// One transition whose typed `_event.data` guard lowers to a native
/// payload comparison: its owning `state_id` plus per-source-state
/// `transition_index` (the two together are the machine-unique transition
/// identity — `transition_index` alone is NOT unique across states), the
/// schema-carrying event it matches, and the raw `cond`. The per-language
/// payload builders (`forge::generator::build_rust_event_payload`
/// and its C11/Go/C++/Kotlin/Python twins) format the guard expression and
/// the payload type definitions from this shared selection, then attach the
/// rendered guard to the transition located by `(state_id, transition_index)`.
pub struct NativeTypedGuard {
    pub state_id: String,
    pub transition_index: usize,
    pub event: String,
    pub cond: String,
}

/// Select every transition whose typed `_event.data` guard lowers
/// natively (event carries an imported, payload-eligible schema + the
/// cond passes [`guard_is_native_lowerable`]).
///
/// This is the single SSOT every backend payload builder shares so the
/// six never disagree about which guards are native — gating on a
/// per-backend local predicate would let one backend emit a native guard
/// the other (and the engine-need analyzer) treated as script-engine.
/// Returns an empty vec for the schemaless baseline (no imported schema,
/// or no guard lowers). Lives here next to the eligibility predicate
/// rather than in the codegen module so the language-neutral analyzer can
/// derive [`native_typed_inject_events`] from the identical selection.
pub fn select_native_typed_guards(model: &crate::model::SCXMLModel) -> Vec<NativeTypedGuard> {
    let mut guarded = Vec::new();
    if model.imported_event_schemas.is_empty() {
        return guarded;
    }
    for (state_id, state) in &model.states {
        for trans in &state.transitions {
            if trans.cond.trim().is_empty() {
                continue;
            }
            // A schema that holds a composition has no guard of this kind: a
            // `sce-static` machine reads its data through the walks over its
            // type on a backend that lowers them, and every other refuses the
            // read by name ([`check_composed_uses`]).
            let Some(Ok(schema)) = model
                .imported_event_schemas
                .get(&trans.event)
                .map(|schema| schema.entry_schema())
            else {
                continue;
            };
            if !guard_is_native_lowerable(&trans.cond, &schema) {
                continue;
            }
            guarded.push(NativeTypedGuard {
                state_id: state_id.clone(),
                transition_index: trans.transition_index,
                event: trans.event.clone(),
                cond: trans.cond.clone(),
            });
        }
    }
    guarded
}

/// The set of event descriptors for which a per-event typed-inject seam
/// (`<Machine>Inject::raise_<event>`) is generated — i.e. the events whose
/// transition guard lowers to a native typed-payload comparison
/// ([`select_native_typed_guards`]). Language-neutral SSOT a transport
/// switchboard keys off to decide, per value binding, whether an event has
/// a typed value path (the generated `raise_<event>` inject seam) or only
/// the schemaless signal path (`Engine::raise_external_by_name`), without
/// re-deriving the native-lowering eligibility rule. Surfaced on the
/// statechart AST arm as [`crate::model::SCXMLModel::typed_inject_events`].
pub(crate) fn native_typed_inject_events(
    model: &crate::model::SCXMLModel,
) -> std::collections::BTreeSet<String> {
    select_native_typed_guards(model)
        .into_iter()
        .map(|g| g.event)
        // A host-run completion has a typed payload and no inject seam:
        // the engine takes one only through `complete_host_invoke`.
        .filter(|event| !crate::forge::typed_invoke::is_completion_binding(event))
        .collect()
}

/// `true` iff `expr` reads at least one `_event.data.<field>` member
/// access anywhere in the tree.
fn cond_references_event_data(expr: &TypedExpr) -> bool {
    match &expr.kind {
        ExprKind::Member { object, .. } if is_event_data_object(object) => true,
        ExprKind::Member { object, .. } => cond_references_event_data(object),
        ExprKind::Binary { left, right, .. } => {
            cond_references_event_data(left) || cond_references_event_data(right)
        }
        ExprKind::Unary { operand, .. } => cond_references_event_data(operand),
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            cond_references_event_data(condition)
                || cond_references_event_data(consequent)
                || cond_references_event_data(alternate)
        }
        ExprKind::Index { object, index } => {
            cond_references_event_data(object) || cond_references_event_data(index)
        }
        ExprKind::Call { callee, args, .. } => {
            cond_references_event_data(callee) || args.iter().any(cond_references_event_data)
        }
        // RFC c7-wildcard W-project: a `BytesView` projection is produced
        // only by the algorithm-kind transpile; it cannot reach an
        // EventSchema typed-guard AST. The transparent recursion keeps the
        // predicate exhaustive without asserting unreachability.
        ExprKind::BytesView { source, .. } => cond_references_event_data(source),
        // Written just before emission, for a `may-fail` algorithm only;
        // recursed transparently for the same reason.
        ExprKind::Checked { left, right, .. } => {
            cond_references_event_data(left)
                || right.as_deref().is_some_and(cond_references_event_data)
        }
        // A wrapping or saturating operation reads what its operands read.
        ExprKind::Total { left, right, .. } => {
            cond_references_event_data(left)
                || right.as_deref().is_some_and(cond_references_event_data)
        }
        ExprKind::Decimal { operands, .. } => operands.iter().any(cond_references_event_data),
        ExprKind::Ident(_)
        | ExprKind::Raw(_)
        | ExprKind::NumberLit(_)
        | ExprKind::StringLit { .. }
        | ExprKind::BytesLit { .. }
        | ExprKind::BoolLit(_)
        | ExprKind::NullLit => false,
    }
}

/// `true` iff every reference in `expr` is a `_event.data.<field>` access
/// — i.e. the cond is built only from typed payload fields, literals, and
/// operators. A bare identifier (datamodel variable), function call,
/// `In()` predicate, index, or nested member (`_event.data.a.b`) makes it
/// `false`: those cannot be expressed inside the payload-variant
/// `matches!` guard, which binds only the flat payload fields.
fn cond_is_pure_typed_payload(expr: &TypedExpr) -> bool {
    match &expr.kind {
        // `_event.data.<field>` — the only permitted leaf reference. The
        // object is the validated `_event.data` access; do not recurse.
        ExprKind::Member { object, .. } if is_event_data_object(object) => true,
        ExprKind::Binary { left, right, .. } => {
            cond_is_pure_typed_payload(left) && cond_is_pure_typed_payload(right)
        }
        ExprKind::Unary { operand, .. } => cond_is_pure_typed_payload(operand),
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            cond_is_pure_typed_payload(condition)
                && cond_is_pure_typed_payload(consequent)
                && cond_is_pure_typed_payload(alternate)
        }
        ExprKind::NumberLit(_)
        | ExprKind::StringLit { .. }
        | ExprKind::BytesLit { .. }
        | ExprKind::BoolLit(_)
        | ExprKind::NullLit => true,
        // RFC c7-wildcard W-project: a `BytesView` is algorithm-kind only
        // and cannot reach this statechart-side predicate; recurse
        // transparently to stay exhaustive.
        ExprKind::BytesView { source, .. } => cond_is_pure_typed_payload(source),
        ExprKind::Checked { left, right, .. } | ExprKind::Total { left, right, .. } => {
            cond_is_pure_typed_payload(left)
                && right.as_deref().is_none_or(cond_is_pure_typed_payload)
        }
        ExprKind::Decimal { operands, .. } => operands.iter().all(cond_is_pure_typed_payload),
        // Any other Member shape (`frame.x`, `_event.data.a.b`), bare
        // Ident (datamodel var), Call, Index, or Raw fragment references
        // something the payload `matches!` cannot bind.
        ExprKind::Member { .. }
        | ExprKind::Ident(_)
        | ExprKind::Call { .. }
        | ExprKind::Index { .. }
        | ExprKind::Raw(_) => false,
    }
}

/// Per-statechart receive-side typecheck.
///
/// `imported_schemas` maps SCXML event names (e.g. `"job.completed"`) to
/// their parsed [`EntrySchema`]. The orchestrator builds this map
/// via [`resolve_imported_event_schemas`] from the per-statechart
/// `<sce:import>` declarations.
///
/// Returns `Ok(())` when every `_event.data.<field>` reference in every
/// transition `cond` resolves to a declared field whose type is
/// compatible with the comparison context. Returns the first failing
/// diagnostic at the offending transition.
///
/// A `cond` that reads `_event.data` on a schema-carrying event but does
/// not parse as a Forge expression is rejected here with the `ExprError`
/// the expression pipeline raised — `==` on a typed guard is
/// `expression/strict-equality`, the build-time error SCE Forge §3.4
/// mandates. This is the only stage that can report it: every other
/// consumer of the parse (`guard_is_native_lowerable`, and through it the
/// engine-need analyzer) reduces the same failure to "not natively
/// lowerable", which is indistinguishable from a guard that legitimately
/// keeps the script engine.
///
/// `diag_label` is the statechart's diagnostic-label string (typically
/// the basename of the `.scxml` file) — threaded through every emitted
/// `Located<ForgeError>` so consumers can route the rejection back to
/// the offending file.
pub fn check(
    scxml: &SCXMLModel,
    imported_schemas: &BTreeMap<String, EntrySchema>,
    imported_enums: &BTreeMap<String, EnumModel>,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    if imported_schemas.is_empty() {
        // Schemaless fallback: no imported schemas means every
        // event keeps the dynamic `_event.data` baseline. Skip the
        // walk entirely so a statechart that opts not to declare
        // schemas pays no validator cost.
        return Ok(());
    }
    for state in scxml.states.values() {
        for transition in &state.transitions {
            check_transition(
                transition,
                imported_schemas,
                imported_enums,
                &scxml.name,
                diag_label,
            )?;
        }
    }
    Ok(())
}

fn check_transition(
    transition: &Transition,
    imported_schemas: &BTreeMap<String, EntrySchema>,
    imported_enums: &BTreeMap<String, EnumModel>,
    statechart_name: &str,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    // Schemaless fallback: if the transition's event name
    // does not match any imported schema, leave the cond unvalidated.
    // The dynamic-payload baseline behavior of `_event.data` predates
    // EventSchema and remains the contract for un-schema'd events.
    let Some(schema) = imported_schemas.get(&transition.event) else {
        return Ok(());
    };

    let cond = guard_text(transition);
    if cond.is_empty() {
        return Ok(());
    }

    // Does this `cond` reach for typed event data? The answer decides
    // whether a Forge parse failure is a rejection or none of Forge's
    // business, so it must be answered *before* parsing — and therefore on
    // the token stream, which survives a parse the expression fails
    // ([`references_event_data_lexically`]).
    //
    //   * No `_event.data` → plain ECMAScript bound for the script engine,
    //     even though this transition's event carries a schema. The Forge
    //     expression language is a strict subset of ECMAScript, so
    //     rejecting every cond it cannot parse would reject W3C-legal
    //     documents that never asked for the typed path (`retry == 1` is
    //     legal there and stays legal). Left unvalidated, as it always was.
    //
    //   * `_event.data` present → the typed path, so the cond IS an
    //     Extended SCXML expression and must parse as one. Nothing
    //     downstream will ever say so: `guard_is_native_lowerable` reduces
    //     the identical `Err` to a bare `false`, meaning "keep the script
    //     engine", which is indistinguishable from a guard that legitimately
    //     has no native form. This is the sole stage that can report it.
    if !references_event_data_lexically(cond) {
        return Ok(());
    }
    let ast =
        parse_to_ast(cond).map_err(|e| located_expr_on_transition(transition, diag_label, e))?;

    walk_for_event_data_refs(
        &ast,
        schema,
        imported_enums,
        transition,
        statechart_name,
        diag_label,
    )?;
    Ok(())
}

/// Recursive AST walk. For every `_event.data.<field>` member access we
/// encounter, verify that `<field>` exists on the schema. For every
/// comparison node whose immediate left/right operand is such a member
/// access, additionally verify primitive-literal type compatibility.
fn walk_for_event_data_refs(
    expr: &TypedExpr,
    schema: &EntrySchema,
    imported_enums: &BTreeMap<String, EnumModel>,
    transition: &Transition,
    statechart_name: &str,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    match &expr.kind {
        ExprKind::Member { object, property } => {
            if is_event_data_object(object) {
                // `_event.data.<property>` — resolve `<property>` against
                // the schema. Field-not-found is the primary
                // receive-side diagnostic.
                resolve_field(
                    schema,
                    property,
                    guard_piece(transition, expr.span.as_ref()),
                    transition,
                    statechart_name,
                    diag_label,
                )?;
            }
            // Recurse into the object (covers nested patterns such as
            // `_event.data.foo.bar` — the check treats the outer
            // `_event.data.foo` as a field reference; deeper paths are
            // currently unverified because schema fields are flat
            // typed primitives, not nested records).
            walk_for_event_data_refs(
                object,
                schema,
                imported_enums,
                transition,
                statechart_name,
                diag_label,
            )?;
        }
        ExprKind::Binary { op, left, right } => {
            // Order: field-not-found checks first via recursive walk,
            // then comparison-type-mismatch layered on top.
            walk_for_event_data_refs(
                left,
                schema,
                imported_enums,
                transition,
                statechart_name,
                diag_label,
            )?;
            walk_for_event_data_refs(
                right,
                schema,
                imported_enums,
                transition,
                statechart_name,
                diag_label,
            )?;
            if is_comparison(*op) {
                // The operator as the guard spells it — `&lt;`, where the
                // parse saw `<` — for the refusal that names it.
                let operator = guard_piece(
                    transition,
                    operator_range(guard_text(transition), left, right).as_ref(),
                );
                // Each operand is checked against the schema with the
                // OTHER operand as its comparison partner. RFC §bytesguard-3 B2/B3
                // (non-representable bytes form) surfaces before the
                // primitive-literal type check: it is a structural
                // rejection the SSOT classifier decides, independent of
                // the partner's type.
                for (field_side, other) in [(left, right), (right, left)] {
                    if let Some(field) = extract_event_data_field(field_side, schema) {
                        reject_non_representable_bytes(
                            field,
                            *op,
                            operator,
                            other,
                            transition,
                            statechart_name,
                            diag_label,
                        )?;
                        check_comparison_type(
                            field,
                            other,
                            imported_enums,
                            transition,
                            statechart_name,
                            diag_label,
                        )?;
                    }
                }
            }
        }
        ExprKind::Unary { operand, .. } => {
            walk_for_event_data_refs(
                operand,
                schema,
                imported_enums,
                transition,
                statechart_name,
                diag_label,
            )?;
        }
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            walk_for_event_data_refs(
                condition,
                schema,
                imported_enums,
                transition,
                statechart_name,
                diag_label,
            )?;
            walk_for_event_data_refs(
                consequent,
                schema,
                imported_enums,
                transition,
                statechart_name,
                diag_label,
            )?;
            walk_for_event_data_refs(
                alternate,
                schema,
                imported_enums,
                transition,
                statechart_name,
                diag_label,
            )?;
        }
        ExprKind::Call { callee, args, .. } => {
            walk_for_event_data_refs(
                callee,
                schema,
                imported_enums,
                transition,
                statechart_name,
                diag_label,
            )?;
            for arg in args {
                walk_for_event_data_refs(
                    arg,
                    schema,
                    imported_enums,
                    transition,
                    statechart_name,
                    diag_label,
                )?;
            }
        }
        ExprKind::Index { object, index } => {
            walk_for_event_data_refs(
                object,
                schema,
                imported_enums,
                transition,
                statechart_name,
                diag_label,
            )?;
            walk_for_event_data_refs(
                index,
                schema,
                imported_enums,
                transition,
                statechart_name,
                diag_label,
            )?;
        }
        // RFC c7-wildcard W-project: algorithm-kind-only node; recurse
        // transparently to stay exhaustive (unreachable on this path).
        ExprKind::BytesView { source, .. } => {
            walk_for_event_data_refs(
                source,
                schema,
                imported_enums,
                transition,
                statechart_name,
                diag_label,
            )?;
        }
        // A `may-fail` algorithm's checked operation, or a wrapping or
        // saturating one; recurse transparently.
        ExprKind::Checked { left, right, .. } | ExprKind::Total { left, right, .. } => {
            for operand in std::iter::once(&**left).chain(right.as_deref()) {
                walk_for_event_data_refs(
                    operand,
                    schema,
                    imported_enums,
                    transition,
                    statechart_name,
                    diag_label,
                )?;
            }
        }
        ExprKind::Decimal { operands, .. } => {
            for operand in operands {
                walk_for_event_data_refs(
                    operand,
                    schema,
                    imported_enums,
                    transition,
                    statechart_name,
                    diag_label,
                )?;
            }
        }
        // Leaf nodes — nothing to walk.
        ExprKind::NumberLit(_)
        | ExprKind::StringLit { .. }
        | ExprKind::BytesLit { .. }
        | ExprKind::BoolLit(_)
        | ExprKind::NullLit
        | ExprKind::Ident(_)
        | ExprKind::Raw(_) => {}
    }
    Ok(())
}

/// Test whether `expr` is the `_event.data` member access (the canonical
/// receiver-side payload accessor). Recognised shape:
/// `Member { object: Ident("_event"), property: "data" }`.
fn is_event_data_object(expr: &TypedExpr) -> bool {
    let ExprKind::Member { object, property } = &expr.kind else {
        return false;
    };
    if property != "data" {
        return false;
    }
    let ExprKind::Ident(name) = &object.kind else {
        return false;
    };
    name == "_event"
}

/// If `expr` is `_event.data.<field>` and `<field>` resolves on `schema`,
/// return a reference to the resolved field. Returns `None` for
/// non-`_event.data.<field>` shapes and for `_event.data.<unknown>`
/// (the field-not-found case is raised separately by the recursive
/// walker — this helper is purely for downstream typecheck dispatch).
fn extract_event_data_field<'s>(
    expr: &TypedExpr,
    schema: &'s EntrySchema,
) -> Option<&'s EntryField> {
    let ExprKind::Member { object, property } = &expr.kind else {
        return None;
    };
    if !is_event_data_object(object) {
        return None;
    }
    schema.fields.iter().find(|f| f.id == *property)
}

/// Field-not-found check. Emits `validation/cross-kind-field-not-found`
/// (existing variant, reused per Item 4 precedent) with did-you-mean
/// candidates drawn from the schema's declared field names. `reference`
/// is the `_event.data.<field>` access as the guard spells it.
fn resolve_field(
    schema: &EntrySchema,
    field_name: &str,
    reference: Option<Written<'_>>,
    transition: &Transition,
    statechart_name: &str,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    if schema.fields.iter().any(|f| f.id == field_name) {
        return Ok(());
    }
    let mut candidates: Vec<String> = schema.fields.iter().map(|f| f.id.clone()).collect();
    candidates.sort();
    candidates.dedup();
    Err(located_on_transition(
        transition,
        reference,
        diag_label,
        ValidationError::CrossKindFieldNotFound {
            // The importing surface is the SCXML statechart consuming
            // the schema. The receive-side wiring routes the
            // statechart's name as the importing-name; the alias
            // surfaces the authored token `_event.data` verbatim so
            // the user sees the exact site they wrote.
            importing_kind: ForgeKind::Statechart,
            importing_name: statechart_name.to_string(),
            alias: EVENT_DATA_PATH.to_string(),
            field: field_name.to_string(),
            imported_kind: ForgeKind::EventSchema,
            imported_name: schema.name.clone(),
            candidates,
        },
    ))
}

/// Comparison type-mismatch check. Layered atop
/// `walk_for_event_data_refs` — for an expression shape
/// `_event.data.<field> === <literal>` (or reversed), compare
/// `<literal>`'s lexically determinable type against `<field>`'s
/// declared `sce_type`. Mismatches raise
/// `validation/cross-kind-type-mismatch` (reused — no new wire code).
///
/// Scope: literal vs primitive type. The other operand may
/// also be an arbitrary expression (e.g. a variable reference), in
/// which case the inferred type is not statically determinable from
/// the local view; the check is skipped in that case (the
/// existing typed-expression pipeline catches deeper mismatches at
/// codegen).
fn check_comparison_type(
    field: &EntryField,
    other_operand: &TypedExpr,
    imported_enums: &BTreeMap<String, EnumModel>,
    transition: &Transition,
    statechart_name: &str,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    let other_kind = match operand_literal_kind(other_operand) {
        Some(kind) => kind,
        None => return Ok(()),
    };
    let literal = guard_piece(transition, other_operand.span.as_ref());
    let observed = literal
        .and_then(|literal| literal.on_one_row())
        .map(str::to_string);
    // An optional field compared with a value of `T` is compared with the
    // value it holds when present (docs/adr/0055), so a literal is judged
    // against that type.
    let present = field.sce_type.present_type();
    if !literal_is_compatible_with(present, other_kind) {
        return Err(located_on_transition(
            transition,
            literal,
            diag_label,
            ValidationError::CrossKindTypeMismatch {
                importing_kind: ForgeKind::Statechart,
                importing_name: statechart_name.to_string(),
                alias: EVENT_DATA_PATH.to_string(),
                field: field.id.clone(),
                found: literal_kind_phrase(other_kind),
                expected: field.sce_type.as_attr(),
                observed,
            },
        ));
    }
    // Note: the `bytes`-specific representability rules (RFC §bytesguard-3 B2/B3 —
    // non-ASCII literal, ordering operator) are NOT decided here. They
    // live in the SSOT [`classify_bytes_comparison`] and are surfaced as
    // diagnostics by [`reject_non_representable_bytes`], which the walk
    // runs alongside this category check. Keeping the bytes rule out of
    // this primitive-category helper is what lets the native-lowerability
    // verdict consult the identical rule without duplicating it.
    if let Some(overflow) = enum_underlying_overflow(present, other_operand, imported_enums) {
        return Err(located_on_transition(
            transition,
            literal,
            diag_label,
            ValidationError::CrossKindTypeMismatch {
                importing_kind: ForgeKind::Statechart,
                importing_name: statechart_name.to_string(),
                alias: EVENT_DATA_PATH.to_string(),
                field: field.id.clone(),
                found: overflow.found,
                expected: overflow.expected,
                observed,
            },
        ));
    }
    // Strict variant membership — ordering invariant: it runs
    // only after the width narrowing layer above returned
    // `None`. A literal that overflows the underlying carrier is the
    // more fundamental violation and must surface first; once the
    // value is known to fit, the membership check asks the orthogonal
    // question of whether the value was actually declared.
    if let Some(not_declared) = enum_variant_not_declared(present, other_operand, imported_enums) {
        return Err(located_on_transition(
            transition,
            literal,
            diag_label,
            not_declared.refusal(
                statechart_name,
                EVENT_DATA_PATH.to_string(),
                &field.id,
                observed,
            ),
        ));
    }
    Ok(())
}

/// The native-lowering admissibility of ONE comparison that touches a
/// `bytes` payload field — the single rule shared by the receive-side
/// validator (which renders a violation as a diagnostic) and the
/// native-lowerability verdict (which renders it as a non-native
/// classification). Defining it once keeps "which `bytes` comparison
/// forms lower natively" in exactly one place (RFC §bytesguard-3 B2/B3): a third
/// forbidden form is added here and both consumers inherit it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BytesComparisonForm {
    /// `===` / `!==` against a printable-ASCII string literal (or a
    /// non-literal operand) — the one shape with a byte-identical native
    /// lowering on all six backends.
    Representable,
    /// B3 — an ordering operator (`<`, `>`, `<=`, `>=`) on the `bytes`
    /// operand. Lexicographic ordering of an opaque payload byte-blob is
    /// not a meaningful author intent.
    OrderingOperator,
    /// B2 — equality against a string literal carrying a backslash
    /// escape or a non-ASCII byte: no unambiguous cross-backend byte
    /// constant.
    NonAsciiLiteral,
}

/// Classify a comparison `op` between a `bytes`-typed `_event.data`
/// field and its partner operand `other`. The caller has established
/// that one operand is the `bytes` field. Built on the shared primitives
/// [`is_ordering_comparison`] and [`decode_bytes_literal`] (the latter
/// the same printable-ASCII rule the codegen string→bytes
/// reinterpretation consults), so validator, verdict, and emitter can
/// never disagree about which forms are representable.
fn classify_bytes_comparison(op: BinOp, other: &TypedExpr) -> BytesComparisonForm {
    if is_ordering_comparison(op) {
        return BytesComparisonForm::OrderingOperator;
    }
    if matches!(op, BinOp::StrictEq | BinOp::StrictNeq) {
        if let ExprKind::StringLit { value, .. } = &other.kind {
            if decode_bytes_literal(value).is_none() {
                return BytesComparisonForm::NonAsciiLiteral;
            }
        }
    }
    BytesComparisonForm::Representable
}

/// Render a non-representable `bytes` comparison as its receive-side
/// diagnostic (RFC §bytesguard-3 B2/B3). A no-op for a non-`bytes` field or a
/// representable form — [`classify_bytes_comparison`] is the SSOT that
/// decides; this only maps the verdict to a diagnostic. `op` and `other`
/// are the comparison operator and the partner operand of `field`, and
/// `operator` is that operator as the guard spells it.
fn reject_non_representable_bytes(
    field: &EntryField,
    op: BinOp,
    operator: Option<Written<'_>>,
    other: &TypedExpr,
    transition: &Transition,
    statechart_name: &str,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    if !matches!(field.sce_type.present_type(), SceType::Bytes) {
        return Ok(());
    }
    match classify_bytes_comparison(op, other) {
        BytesComparisonForm::Representable => Ok(()),
        BytesComparisonForm::OrderingOperator => Err(located_on_transition(
            transition,
            operator,
            diag_label,
            ValidationError::BytesComparisonNotEquality {
                importing_kind: ForgeKind::Statechart,
                importing_name: statechart_name.to_string(),
                field: field.id.clone(),
                op: ordering_op_token(op).to_string(),
                observed: operator
                    .and_then(|operator| operator.on_one_row())
                    .map(str::to_string),
            },
        )),
        BytesComparisonForm::NonAsciiLiteral => {
            // The classifier returns this variant only for a StringLit
            // partner, so the literal's value is there for the message.
            let ExprKind::StringLit { value, .. } = &other.kind else {
                unreachable!("NonAsciiLiteral is produced only for a StringLit operand");
            };
            let literal = guard_piece(transition, other.span.as_ref());
            Err(located_on_transition(
                transition,
                literal,
                diag_label,
                ValidationError::CrossKindTypeMismatch {
                    importing_kind: ForgeKind::Statechart,
                    importing_name: statechart_name.to_string(),
                    alias: EVENT_DATA_PATH.to_string(),
                    field: field.id.clone(),
                    // The value, its escapes read, spelled again as a literal so
                    // a control character in it is visible in the message.
                    found: format!(
                        "non-printable-ASCII bytes literal {}",
                        crate::literal_escape::ecmascript_string_literal(value)
                    ),
                    expected: field.sce_type.as_attr(),
                    observed: literal
                        .and_then(|literal| literal.on_one_row())
                        .map(str::to_string),
                },
            ))
        }
    }
}

/// The ordering subset of the comparison operators — the operators
/// `reject_bytes_ordering` forbids on a `bytes` operand. Distinct from
/// [`is_comparison`], which also admits the equality operators that
/// `bytes` permits.
fn is_ordering_comparison(op: BinOp) -> bool {
    matches!(op, BinOp::Lt | BinOp::Gt | BinOp::LtEq | BinOp::GtEq)
}

/// Source-token rendering for the ordering operators, for the B3
/// diagnostic's `op` slot. Only ordering operators reach this helper
/// (callers gate on [`is_ordering_comparison`]); the catch-all is
/// unreachable in practice and returns an empty token rather than
/// panicking.
fn ordering_op_token(op: BinOp) -> &'static str {
    match op {
        BinOp::Lt => "<",
        BinOp::Gt => ">",
        BinOp::LtEq => "<=",
        BinOp::GtEq => ">=",
        _ => "",
    }
}

/// The rough type of a comparison's non-`_event.data` operand. Restricted
/// to literal shapes whose category can be decided syntactically — the
/// receive-side validator declines to type-check operands that depend on
/// deeper inference (variables, nested computations, calls), leaving
/// those to the existing typed-expression pipeline at codegen time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LiteralKind {
    Int,
    Float,
    Bool,
    String,
}

fn operand_literal_kind(expr: &TypedExpr) -> Option<LiteralKind> {
    match &expr.kind {
        // ExprKind::NumberLit holds the verbatim source text; the
        // syntactic int-vs-float distinction matches the rule used by
        // the per-language literal emitters: a number lit is an integer
        // iff it has no `.`, `e`, or `E`.
        ExprKind::NumberLit(text) => {
            if number_text_looks_like_int(text) {
                Some(LiteralKind::Int)
            } else {
                Some(LiteralKind::Float)
            }
        }
        ExprKind::BoolLit(_) => Some(LiteralKind::Bool),
        ExprKind::StringLit { .. } => Some(LiteralKind::String),
        // Unary minus on an integer literal is still an int comparison;
        // common on signed comparisons (`_event.data.delta === -1`).
        // Other unary operators (`!`, `~`) flip the category and are
        // not handled here — the existing typed pipeline catches those
        // at codegen.
        ExprKind::Unary { operand, .. } => operand_literal_kind(operand),
        _ => None,
    }
}

/// Mirror of `value_spelling::looks_like_int` for `NumberLit`'s
/// verbatim text. Re-implemented here rather than imported to keep
/// `event_schema_check` free of generator-internal helpers.
fn number_text_looks_like_int(n: &str) -> bool {
    !n.contains('.') && !n.contains('e') && !n.contains('E')
}

/// Decide whether a literal of `literal_kind` is a permissible operand
/// for a comparison against a value of `field_type`. The lattice rule:
///
///   * Unsigned-int / signed-int field types accept `Int` literals.
///   * Float field types accept `Int` and `Float` literals (decimal
///     promotion).
///   * Bool field types accept `Bool` literals.
///   * String / Bytes field types accept `String` literals (Bytes
///     compares against string literals through the existing
///     equality-as-bytes coercion at codegen).
///   * `SceType::Enum(EnumRef)` accepts `Int` literals (per the lattice
///     rule `Enum(E) ⊑ E.underlying_type` — the underlying type is a
///     fixed-width integer, signed or unsigned). Width narrowing
///     against the resolved `underlying_type` runs as a second layer in
///     [`enum_underlying_overflow`] — this helper decides category only.
fn literal_is_compatible_with(field_type: &SceType, literal_kind: LiteralKind) -> bool {
    match field_type {
        SceType::Uint8
        | SceType::Uint16
        | SceType::Uint32
        | SceType::Uint64
        | SceType::Int8
        | SceType::Int16
        | SceType::Int32
        | SceType::Int64 => matches!(literal_kind, LiteralKind::Int),
        SceType::Float32 | SceType::Float64 => {
            matches!(literal_kind, LiteralKind::Int | LiteralKind::Float)
        }
        SceType::Bool => matches!(literal_kind, LiteralKind::Bool),
        SceType::String | SceType::Bytes => matches!(literal_kind, LiteralKind::String),
        SceType::Enum(_) => matches!(literal_kind, LiteralKind::Int),
    }
}

/// Width-narrowing diagnostic payload returned by
/// [`enum_underlying_overflow`]. `expected` carries the canonical name
/// of the enum's declared `underlying_type` (e.g. `"uint8"`), `found`
/// describes the offending integer literal with its parsed value (e.g.
/// `"integer literal 131071, which overflows the uint8 underlying type of enum 'Result'"`).
/// Keeping both halves text-only lets the existing
/// `CrossKindTypeMismatch` variant carry the narrowing diagnostic
/// without new wire codes.
struct EnumUnderlyingOverflow {
    found: String,
    expected: String,
}

/// Cross-doc Enum width narrowing — layered
/// atop the category check in [`literal_is_compatible_with`]. Returns
/// `Some` when:
///
///   * `field_type` is `SceType::Enum(EnumRef { alias })`,
///   * the statechart declared an `<sce:import kind="enum" as="alias">`
///     resolvable via `imported_enums` (silent-skip otherwise — the
///     alias is opaque from the statechart's view and the
///     conservative-accept default applies),
///   * `operand` is an integer literal whose value falls outside the
///     enum's declared `underlying_type` range, in either direction.
///
/// Returns `None` when any of the above does not hold — the in-range
/// case + the silent-skip case both return `None` and let the caller
/// continue.
///
/// Hex / binary / octal literal forms (`0x`, `0b`, `0o` prefixes) are
/// parsed alongside decimal so authors can write `_event.data.code ===
/// 0xFF` against a `uint8` underlying without false rejections. A
/// leading unary minus is unwrapped by [`integer_literal_value`] rather
/// than skipped: enum carriers may be signed, so `=== -1` is an
/// ordinary comparison that must be narrowed like any other, and `-1`
/// against an unsigned carrier has to report here instead of falling
/// through to the typed-expression pipeline at codegen time.
fn enum_underlying_overflow(
    field_type: &SceType,
    operand: &TypedExpr,
    imported_enums: &BTreeMap<String, EnumModel>,
) -> Option<EnumUnderlyingOverflow> {
    let SceType::Enum(enum_ref) = field_type else {
        return None;
    };
    let enum_model = imported_enums.get(&enum_ref.alias)?;
    let value = integer_literal_value(operand)?;
    if value_fits_underlying(value, &enum_model.underlying_type) {
        return None;
    }
    Some(EnumUnderlyingOverflow {
        found: format!(
            "integer literal {value}, which overflows the {underlying} underlying type of enum '{alias}'",
            underlying = enum_model.underlying_type.as_attr(),
            alias = enum_ref.alias,
        ),
        expected: enum_model.underlying_type.as_attr(),
    })
}

/// Parse an integer-literal `TypedExpr` (decimal, hex, binary, or
/// octal — matches the lexer's [`crate::forge::expr`] numeric forms)
/// into its value. Returns `None` for non-integer literals and for
/// magnitudes that do not fit in `u64`.
///
/// A leading unary minus is unwrapped here rather than rejected: enum
/// carriers may be signed, so `_event.data.status === -1` is a
/// well-formed comparison whose width and membership must be checked
/// like any other. `i128` holds every legal carrier value plus the
/// negation of every `u64` magnitude, so the unwrap cannot itself
/// overflow.
fn integer_literal_value(operand: &TypedExpr) -> Option<i128> {
    match &operand.kind {
        ExprKind::NumberLit(text) => parse_int_literal_text(text).map(i128::from),
        // The lexer models `-1` as a unary minus over a NumberLit; the
        // sign never reaches the literal's own text.
        ExprKind::Unary { op, operand: inner } if *op == UnaryOp::Neg => {
            let ExprKind::NumberLit(text) = &inner.kind else {
                return None;
            };
            parse_int_literal_text(text).map(|v| -i128::from(v))
        }
        _ => None,
    }
}

/// Membership diagnostic payload returned by [`enum_variant_not_declared`].
/// Shape mirrors [`EnumUnderlyingOverflow`] so the membership check
/// can flow through the same `CrossKindTypeMismatch` reuse precedent
/// without a new wire code.
struct EnumVariantNotDeclared {
    /// The `<sce:import kind="enum" as="…">` alias the field's type names.
    enum_alias: String,
    /// The literal's value.
    value: i128,
    /// The enum's variants, name and value, in declaration order.
    variants: Vec<(String, i128)>,
}

impl EnumVariantNotDeclared {
    /// The refusal of the literal at a field of `alias` (`_event.data`, or the
    /// `<send>` the param belongs to) in the statechart `importing_name`.
    fn refusal(
        self,
        importing_name: &str,
        alias: String,
        field: &str,
        observed: Option<String>,
    ) -> ValidationError {
        ValidationError::EnumValueNotDeclared {
            importing_kind: ForgeKind::Statechart,
            importing_name: importing_name.to_string(),
            alias,
            field: field.to_string(),
            enum_alias: self.enum_alias,
            value: self.value,
            variants: self.variants,
            observed,
        }
    }
}

/// Strict variant membership — check layered atop [`enum_underlying_overflow`]. Returns `Some`
/// when:
///
///   * `field_type` is `SceType::Enum(EnumRef { alias })`,
///   * the statechart declared an `<sce:import kind="enum" as="alias">`
///     resolvable via `imported_enums` (silent-skip otherwise — same
///     conservative-accept default as the width narrowing layer),
///   * the imported enum's `strict_variants` flag is `true` (opt-out
///     is owned by the declaring vocabulary),
///   * `operand` is an integer literal whose value is not one of the
///     values declared on the enum's `variants`.
///
/// Ordering invariant (design lock #3): callers MUST invoke this
/// helper *after* [`enum_underlying_overflow`] returns `None` —
/// width overflow is the more fundamental violation (the literal is
/// not even representable in the carrier) and its diagnostic must
/// win when both conditions hold. The membership check assumes the
/// value already fits the underlying type.
///
/// The opt-out (`sce:strict-variants="false"` on the enum's `<scxml>`
/// root) is the escape hatch for open-set status vocabularies — UDS
/// negative-response codes, OEM-extensible status enums — where wire-
/// side values outside the declared set are legal. Width narrowing
/// (design lock #4) still runs on opt-out enums; only this membership
/// layer silent-skips.
fn enum_variant_not_declared(
    field_type: &SceType,
    operand: &TypedExpr,
    imported_enums: &BTreeMap<String, EnumModel>,
) -> Option<EnumVariantNotDeclared> {
    let SceType::Enum(enum_ref) = field_type else {
        return None;
    };
    let enum_model = imported_enums.get(&enum_ref.alias)?;
    if !enum_model.strict_variants {
        return None;
    }
    let value = integer_literal_value(operand)?;
    if enum_model.variants.iter().any(|v| v.value == value) {
        return None;
    }
    // The declared variants in declaration order — the IR preserves
    // `<sce:variant>` ordering and authors typically scan for the value
    // they meant by recalling the document's natural order, not by
    // sorting alphabetically.
    Some(EnumVariantNotDeclared {
        enum_alias: enum_ref.alias.clone(),
        value,
        variants: enum_model
            .variants
            .iter()
            .map(|v| (v.name.clone(), v.value))
            .collect(),
    })
}

/// Parse a numeric literal's verbatim text. Supports the lexer's hex
/// (`0x` / `0X`), binary (`0b` / `0B`), and octal (`0o` / `0O`)
/// prefixes plus plain decimal. Returns `None` on parse failure or
/// when the text encodes a non-integer (decimal point / exponent —
/// callers already gate on `number_text_looks_like_int` upstream, so
/// this is a defensive secondary check).
fn parse_int_literal_text(text: &str) -> Option<u64> {
    if !number_text_looks_like_int(text) {
        return None;
    }
    if let Some(rest) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u64::from_str_radix(rest, 16).ok()
    } else if let Some(rest) = text.strip_prefix("0b").or_else(|| text.strip_prefix("0B")) {
        u64::from_str_radix(rest, 2).ok()
    } else if let Some(rest) = text.strip_prefix("0o").or_else(|| text.strip_prefix("0O")) {
        u64::from_str_radix(rest, 8).ok()
    } else {
        text.parse::<u64>().ok()
    }
}

/// Compare a literal `value` against an enum's declared
/// `underlying_type`. Returns `true` iff `value` fits without overflow
/// in either direction.
///
/// The range comes from [`SceType::int_value_range`], which is also what
/// `parser::parse_enum` admits variants against, so this layer cannot
/// call a value out of range that the parser already accepted. A
/// non-integer carrier is structurally unreachable for an enum
/// underlying (the parser rejects it with
/// `validation/enum-unsupported-underlying-type`), and the permissive
/// `true` keeps the narrowing layer silent there rather than producing
/// a contradictory diagnostic if the parser-side rule ever relaxes.
fn value_fits_underlying(value: i128, underlying: &SceType) -> bool {
    let Some((min, max)) = underlying.int_value_range() else {
        return true;
    };
    (min..=max).contains(&value)
}

/// A literal's kind as the message names what a field was given.
fn literal_kind_phrase(kind: LiteralKind) -> String {
    match kind {
        LiteralKind::Int => "an integer literal".to_string(),
        LiteralKind::Float => "a float literal".to_string(),
        LiteralKind::Bool => "a bool literal".to_string(),
        LiteralKind::String => "a string literal".to_string(),
    }
}

/// The text a transition's guard is parsed from — the one string
/// [`parse_to_ast`] reads here, so the spans of the tree it returns slice
/// it.
fn guard_text(transition: &Transition) -> &str {
    transition.cond.trim()
}

fn is_comparison(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::StrictEq | BinOp::StrictNeq | BinOp::Lt | BinOp::Gt | BinOp::LtEq | BinOp::GtEq
    )
}

/// Where the piece of `transition`'s guard that a parsed node spans was
/// written — `None` when the transition was not read from a document or
/// the piece cannot be placed exactly. `span` indexes [`guard_text`].
fn guard_piece<'t>(transition: &'t Transition, span: Option<&Range<usize>>) -> Option<Written<'t>> {
    transition
        .cond_spelling
        .as_ref()?
        .locate_trimmed(span?.clone())
}

/// The operator of a binary node, as a range of the `text` its operands'
/// spans index: what lies between the two operands, less the whitespace
/// around it.
fn operator_range(text: &str, left: &TypedExpr, right: &TypedExpr) -> Option<Range<usize>> {
    let (from, to) = (left.span.as_ref()?.end, right.span.as_ref()?.start);
    let between = text.get(from..to)?;
    let start = from + (between.len() - between.trim_start().len());
    let end = from + between.trim_end().len();
    (start < end).then_some(start..end)
}

/// Anchor a [`ValidationError`] on the piece of a transition's guard it
/// names, where that piece was written — a guard continued over several
/// rows does not share the `<transition>` row — else on the transition's
/// recorded source location, else on the statechart's `diag_label` alone
/// (legacy fixture paths that predate the `<transition>` source-position
/// capture).
fn located_on_transition(
    transition: &Transition,
    piece: Option<Written<'_>>,
    diag_label: &str,
    err: ValidationError,
) -> Located<ForgeError> {
    let (line, col) = match (piece, transition.source_location.as_ref()) {
        (Some(piece), _) => (Some(piece.row), Some(piece.col)),
        (None, Some(loc)) => (loc.line, loc.col),
        (None, None) => (None, None),
    };
    Located::new(ForgeError::Validation(Box::new(err)), diag_label, line, col)
}

/// Anchor an expression-stage rejection on the guard whose parse raised
/// it. Sibling of [`located_on_transition`] for the `expression/*` half
/// of the code catalog: a typed guard that does not parse as a Forge
/// expression is rejected as the `ExprError` the lexer or parser actually
/// raised, so the author gets the real cause (`expression/strict-equality`
/// for `==`, carrying its `replace_with: "==="` fix) rather than a generic
/// "unlowerable guard".
///
/// ⚠ This used to place every such refusal where the guard STARTS, because
/// the parser said nothing about where in the guard it refused — the
/// offending token's own row for a guard written on one row, and not for a
/// guard continued past its first. The refusal now carries the token's
/// range, and the guard's spelling reads it back to the row and column the
/// token is written on.
fn located_expr_on_transition(
    transition: &Transition,
    diag_label: &str,
    err: crate::forge::expr::Refusal,
) -> Located<ForgeError> {
    // At the token the parser refused, read back off the guard as written.
    // ⚠ Not at the `<transition>`'s own coordinate when the guard has no
    // spelling: that is the row the start tag BEGINS on, and a guard
    // written on a later row of it is not there — a row the token is not
    // on is worse than none (`expression_site`). Every transition a
    // document produced records the spelling, so this is only the
    // synthesised kind.
    let site = ExpressionSite::new(guard_text(transition), transition.cond_spelling.as_ref());
    Located::in_file(site.place(err), diag_label)
}

/// Per-statechart send-side typecheck.
///
/// Walks every `<send event="X">` / `<raise event="X">` executable-
/// content action reachable from the SCXML's state graph and verifies
/// each `<param name="F" expr="..."/>` against the imported
/// [`EntrySchema`] for `X`, then that a `<send>` leaves out no field every
/// delivery of `X` carries ([`check_every_field_is_sent`]):
///
/// * `<param name="F">` whose `F` is not a declared field on the
///   schema → [`ValidationError::EventPayloadFieldUnknown`] with the
///   schema's field surface as a closed `Fix::ReplaceOneOf` candidate
///   set. Mirrors the receive-side
///   [`ValidationError::CrossKindFieldNotFound`] shape.
/// * `<param expr="…">` whose expression is a primitive literal whose
///   type does not unify with the field's declared `sce_type` →
///   [`ValidationError::CrossKindTypeMismatch`] (reused per Item 4
///   precedent — see [`check_comparison_type`] for the receive-side
///   mirror).
/// * a field of the schema's first revision, of any type, that a `<send>`
///   gives no value → [`ValidationError::EventPayloadFieldMissing`].
///
/// Non-literal `<param expr="…">` expressions (variable references,
/// nested computations, function calls) are deferred to the existing
/// typed-expression pipeline at codegen time, matching the receive-
/// side opportunistic-typecheck contract: the validator declines
/// operands whose category is not syntactically determinable.
///
/// Schemaless events (no imported schema for the send's event name)
/// are skipped per the schemaless fallback. Dynamic event names
/// (`<send eventexpr="…">` with no `event=` attribute) are also
/// skipped — the validator cannot resolve a schema without a stable
/// event name.
///
/// Returns `Ok(())` when every `<send>` / `<raise>` payload validates,
/// or the first failing diagnostic.
pub fn check_send_side(
    scxml: &SCXMLModel,
    imported_schemas: &BTreeMap<String, EntrySchema>,
    imported_enums: &BTreeMap<String, EnumModel>,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    if scxml.imported_event_schemas.is_empty() {
        // Schemaless fallback — no imported schemas means every event keeps
        // the dynamic-payload baseline. Skip the walk entirely so
        // statecharts that opt not to declare schemas pay no
        // validator cost.
        return Ok(());
    }
    // Every block of executable content: transition bodies, the primary site
    // authors target, `<onentry>` / `<onexit>` handlers (§scxml-3.8, §3.9),
    // and the content of an `<initial>` and of each `<history>`'s default
    // transition, which carry the same shape.
    for block in scxml.content_blocks() {
        walk_actions(
            block.actions(),
            scxml,
            imported_schemas,
            imported_enums,
            diag_label,
        )?;
    }
    Ok(())
}

/// Recursive descent over a sequence of executable-content actions.
/// Drives into the `<if>` / `<elseif>` / `<else>` / `<foreach>`
/// composite shapes so a `<send>` nested two-or-more levels deep
/// still surfaces for typecheck.
fn walk_actions(
    actions: &[Action],
    scxml: &SCXMLModel,
    imported_schemas: &BTreeMap<String, EntrySchema>,
    imported_enums: &BTreeMap<String, EnumModel>,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    for action in actions {
        check_send_action(action, scxml, imported_schemas, imported_enums, diag_label)?;
        // Composite-action bodies, as `Action::nested_blocks` defines
        // them. It lists every block unconditionally — the shapes are
        // mutually exclusive by `action_type`, and an empty vec costs
        // nothing, while a list keyed on the type would be a second
        // place to forget one.
        for block in action.nested_blocks() {
            walk_actions(
                block.actions,
                scxml,
                imported_schemas,
                imported_enums,
                diag_label,
            )?;
        }
    }
    Ok(())
}

/// Per-`<send>` / `<raise>` validator. Returns `Ok(())` for any
/// action that is not a send/raise, has no statically-resolvable
/// event name, or whose event name does not resolve to an imported
/// schema (schemaless fallback).
fn check_send_action(
    action: &Action,
    scxml: &SCXMLModel,
    imported_schemas: &BTreeMap<String, EntrySchema>,
    imported_enums: &BTreeMap<String, EnumModel>,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    if action.action_type != "send" && action.action_type != "raise" {
        return Ok(());
    }
    // Dynamic event name (`<send eventexpr="…">`) — the event the
    // payload will carry is not statically resolvable. Validator
    // cannot pick a schema; skip per the schemaless-fallback shape.
    if action.event.is_empty() {
        return Ok(());
    }
    // The pairs the send carries, its `namelist`'s names among them: a name
    // the schema does not declare is a field no reader reads. A `<content
    // expr>` that names a record is judged whole against the schema where the
    // static data model types it (docs/adr/0086, section 5.2, amended
    // 2026-12-03); this check has no types to read a record's fields by.
    if let Some(schema) = imported_schemas.get(&action.event) {
        for pair in action.payload_pairs(None) {
            check_send_param(
                &pair,
                action,
                schema,
                imported_enums,
                &scxml.name,
                diag_label,
            )?;
        }
    }
    match scxml.imported_event_schemas.get(&action.event) {
        Some(schema) => check_every_field_is_sent(action, schema, scxml, diag_label),
        None => Ok(()),
    }
}

/// Hold a `<send>` to the fields every delivery of its event carries, those of
/// the first revision of its schema, whatever each holds (docs/adr/0086,
/// section 10.1): a receiver refuses a delivery that lacks one, so a send that
/// leaves one out would be refused by each peer it reaches, every time it runs.
/// A field a later revision added reads its default where a delivery lacks it,
/// so it may be left out.
///
/// Held here is what the text says: the send's pairs, and an inline `<content>`,
/// which is one value under a data model that reads no object in a text. What a
/// `<content expr>` holds is typed by the static data model alone, whose judge
/// asks the same of it by [`fields_left_out`]; under the ECMAScript one either
/// content may be an object, known when the send runs.
///
/// Three hand their pairs to no peer. A `<raise>` carries no data. An entry of
/// the journal and a revocation are carried out by the write that keeps the run,
/// and each is held to its record where it is resolved
/// ([`crate::forge::journal`], [`crate::forge::revocation`]). A test
/// component's send names its template and no event here: the template's value
/// holds every field.
fn check_every_field_is_sent(
    action: &Action,
    schema: &EventSchemaModel,
    scxml: &SCXMLModel,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    if action.action_type != "send"
        || crate::forge::journal::is_journal_send(action)
        || crate::forge::revocation::is_revocation(action)
        || !action.contentexpr.trim().is_empty()
    {
        return Ok(());
    }
    let inline = !action.content.trim().is_empty();
    match scxml.datamodel {
        Datamodel::EcmaScript if inline => return Ok(()),
        Datamodel::EcmaScript | Datamodel::Null | Datamodel::SceStatic => {}
    }
    let text = action
        .content_text_spelling
        .as_ref()
        .filter(|_| inline)
        .and_then(crate::attribute_spelling::AttributeSpelling::value)
        .filter(|text| text.on_one_row().is_some());
    let observed = text
        .as_ref()
        .and_then(|text| text.on_one_row())
        .map(str::to_string);
    let pairs = action.payload_pairs(None);
    let Some(refusal) = fields_left_out(
        &scxml.name,
        &action.event,
        schema,
        |field| pairs.iter().any(|pair| pair.name == field),
        inline.then_some("<content>"),
        observed,
    ) else {
        return Ok(());
    };
    Err(match text {
        Some(text) => Located::new(
            ForgeError::Validation(Box::new(refusal)),
            diag_label,
            Some(text.row),
            Some(text.col),
        ),
        None => located_at(action.source_location.as_ref(), diag_label, refusal),
    })
}

/// What a `<send>` of `event` in the statechart `document` is refused as for the
/// fields of `schema` every delivery carries that it gives no value, those
/// `gives` answers no for; `None` where it gives each. The one answer for every
/// way a send carries its data: its pairs, or a `<content>`, named by `content`
/// and `observed` as written.
pub(crate) fn fields_left_out(
    document: &str,
    event: &str,
    schema: &EventSchemaModel,
    gives: impl Fn(&str) -> bool,
    content: Option<&str>,
    observed: Option<String>,
) -> Option<ValidationError> {
    let fields: Vec<String> = schema
        .fields
        .iter()
        .filter(|field| field.since.is_none() && !gives(&field.id))
        .map(|field| field.id.clone())
        .collect();
    (!fields.is_empty()).then(|| ValidationError::EventPayloadFieldMissing {
        importing_kind: ForgeKind::Statechart,
        importing_name: document.to_string(),
        event_name: event.to_string(),
        fields,
        imported_kind: ForgeKind::EventSchema,
        imported_name: schema.name.clone(),
        content: content.map(str::to_string),
        observed,
    })
}

/// Per-`<param>` validator. Two failure modes:
///
/// * `<param name="F">` with `F` not on the schema —
///   [`ValidationError::EventPayloadFieldUnknown`] with the schema's
///   sorted, deduplicated field surface as the closed candidate set.
/// * `<param expr="…">` whose expression is a primitive literal
///   incompatible with the field's declared type —
///   [`ValidationError::CrossKindTypeMismatch`] (reused per Item 4
///   precedent).
///
/// §scxml-6.2.4 mandates exactly one of `expr` / `location` on
/// every `<param>`; the location form (`<param name="X" location="Y"/>`,
/// data-model variable assignment) is not statically typeable
/// without the typed datamodel pipeline and is left for the existing
/// typed-expression machinery at codegen time.
fn check_send_param(
    param: &Param,
    action: &Action,
    schema: &EntrySchema,
    imported_enums: &BTreeMap<String, EnumModel>,
    statechart_name: &str,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    let Some(field) = schema.fields.iter().find(|f| f.id == param.name) else {
        let mut candidates: Vec<String> = schema.fields.iter().map(|f| f.id.clone()).collect();
        candidates.sort();
        candidates.dedup();
        // The name stands where it is written (SCE_ERROR_CONTRACT.md §2.2):
        // the record's `actual` is the name, which the `<param>`'s own column
        // does not begin.
        return Err(located_on_param(
            param,
            param
                .name_spelling
                .as_ref()
                .and_then(crate::attribute_spelling::AttributeSpelling::value),
            action,
            diag_label,
            ValidationError::EventPayloadFieldUnknown {
                importing_kind: ForgeKind::Statechart,
                importing_name: statechart_name.to_string(),
                event_name: action.event.clone(),
                field: param.name.clone(),
                imported_kind: ForgeKind::EventSchema,
                imported_name: schema.name.clone(),
                candidates,
            },
        ));
    };
    // Literal-shape typecheck: only `<param expr="…">` whose `expr`
    // is a primitive literal participates here. `<param location="…">`
    // and non-literal expressions defer to the typed-expression
    // pipeline.
    let expr_text = param.expr.trim();
    if expr_text.is_empty() {
        return Ok(());
    }
    let Ok(expr_ast) = parse_to_ast(expr_text) else {
        return Ok(());
    };
    let Some(literal_kind) = operand_literal_kind(&expr_ast) else {
        return Ok(());
    };
    let literal = param
        .expr_spelling
        .as_ref()
        .zip(expr_ast.span.clone())
        .and_then(|(spelling, span)| spelling.locate_trimmed(span));
    let observed = literal
        .and_then(|literal| literal.on_one_row())
        .map(str::to_string);
    // A value of `T` sent to a field of `optional<T>` is present (docs/adr/0055),
    // so a literal is judged against the type a present value is.
    let present = field.sce_type.present_type();
    if !literal_is_compatible_with(present, literal_kind) {
        return Err(located_on_param(
            param,
            literal,
            action,
            diag_label,
            ValidationError::CrossKindTypeMismatch {
                importing_kind: ForgeKind::Statechart,
                importing_name: statechart_name.to_string(),
                alias: format!("<send event=\"{}\">", action.event),
                field: field.id.clone(),
                found: literal_kind_phrase(literal_kind),
                expected: field.sce_type.as_attr(),
                observed,
            },
        ));
    }
    if let Some(overflow) = enum_underlying_overflow(present, &expr_ast, imported_enums) {
        return Err(located_on_param(
            param,
            literal,
            action,
            diag_label,
            ValidationError::CrossKindTypeMismatch {
                importing_kind: ForgeKind::Statechart,
                importing_name: statechart_name.to_string(),
                alias: format!("<send event=\"{}\">", action.event),
                field: field.id.clone(),
                found: overflow.found,
                expected: overflow.expected,
                observed,
            },
        ));
    }
    // Strict variant membership (send-side mirror of the receive-
    // side check in `check_comparison_type`). Same ordering invariant:
    // runs after width narrowing so a value that overflows the
    // underlying carrier surfaces the overflow diagnostic rather than
    // a membership one.
    if let Some(not_declared) = enum_variant_not_declared(present, &expr_ast, imported_enums) {
        return Err(located_on_param(
            param,
            literal,
            action,
            diag_label,
            not_declared.refusal(
                statechart_name,
                format!("<send event=\"{}\">", action.event),
                &field.id,
                observed,
            ),
        ));
    }
    Ok(())
}

/// Anchor a [`ValidationError`] on the `<param>` that carries the
/// rejected value, not on the `<send>` that encloses it.
///
/// SCE_ERROR_CONTRACT.md §2.2 has the consumer open `location.file`
/// and edit at `location.line`; §3.1 calls the substitution variants
/// applicable "without further judgment". A param-level rejection
/// anchored on its `<send>` breaks both promises at once — the value
/// in `actual` is not on the line the record names, so the consumer
/// either edits the wrong token or finds nothing to edit.
///
/// When the rejection names a piece of the param's `expr`, `piece` is
/// where that piece was written — an `expr` may sit on a row of its own —
/// and the record goes there.
///
/// The action location remains the fallback for models built outside
/// the parser (unit tests, in-memory construction), where the param
/// never passed a node to record.
fn located_on_param(
    param: &Param,
    piece: Option<Written<'_>>,
    action: &Action,
    diag_label: &str,
    err: ValidationError,
) -> Located<ForgeError> {
    if let Some(piece) = piece {
        return Located::new(
            ForgeError::Validation(Box::new(err)),
            diag_label,
            Some(piece.row),
            Some(piece.col),
        );
    }
    located_at(
        param
            .source_location
            .as_ref()
            .or(action.source_location.as_ref()),
        diag_label,
        err,
    )
}

/// Shared line/col extraction. The `file` half never comes from the
/// recorded [`SourceLocation`]: that field carries the *artifact*
/// spelling (a basename, so a generated marker does not bake one
/// machine's checkout into the tree), while a diagnostic must name
/// the document the way the caller named it — `diag_label`. Same
/// document, two spellings, chosen by who reads them (§2.2).
fn located_at(
    at: Option<&SourceLocation>,
    diag_label: &str,
    err: ValidationError,
) -> Located<ForgeError> {
    let (line, col) = match at {
        Some(SourceLocation {
            line: Some(l),
            col: Some(c),
            ..
        }) => (Some(*l), Some(*c)),
        Some(SourceLocation { line, col, .. }) => (*line, *col),
        None => (None, None),
    };
    Located::new(ForgeError::Validation(Box::new(err)), diag_label, line, col)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::error::ExprError;
    use crate::forge::model::{Direction, EnumModel, EnumRef, EnumVariant, SceType};

    /// The gate every route asks before a backend is chosen lets a position
    /// through exactly when some backend lowers it: a gate that lowered less
    /// would refuse what a backend lowers, and one that lowered more would hand
    /// a backend what none lowers.
    #[test]
    fn the_gate_lowers_what_some_backend_lowers() {
        let some_backend = |position: fn(ComposedLowering) -> bool| {
            crate::language::Language::ALL
                .iter()
                .any(|language| position(ComposedLowering::of(*language)))
        };
        assert_eq!(
            ComposedLowering::ANY_BACKEND.reads,
            some_backend(|lowering| lowering.reads)
        );
        assert_eq!(
            ComposedLowering::ANY_BACKEND.copies,
            some_backend(|lowering| lowering.copies)
        );
        assert_eq!(
            ComposedLowering::ANY_BACKEND.unions,
            some_backend(|lowering| lowering.unions)
        );
        assert_eq!(
            ComposedLowering::ANY_BACKEND.records,
            some_backend(|lowering| lowering.records)
        );
        assert_eq!(
            ComposedLowering::ANY_BACKEND.sends,
            some_backend(|lowering| lowering.sends)
        );
        assert_eq!(
            ComposedLowering::ANY_BACKEND.text_lists,
            some_backend(|lowering| lowering.text_lists)
        );
        assert_eq!(
            ComposedLowering::ANY_BACKEND.record_lists,
            some_backend(|lowering| lowering.record_lists)
        );
        assert_eq!(
            ComposedLowering::ANY_BACKEND.host_arguments,
            some_backend(|lowering| lowering.host_arguments)
        );
        // A map is the checker's before it is any lowering's (docs/adr/0108,
        // "Order of work", step 3): the gate lets a map variable through
        // whatever the rows say, which the gate's own walk is held to
        // (`a_map_variable_passes_the_gate_and_is_refused_by_each_lowering_that_holds_none`),
        // and so a map walked in the order its type names (docs/adr/0207, D8,
        // `an_ordered_map_passes_the_gate_and_is_refused_by_each_lowering_that_walks_none`),
        // and so a record that holds a map (D13 item 2,
        // `a_record_that_holds_a_map_stands_in_two_places_where_the_row_holds_one`).
        const { assert!(ComposedLowering::ANY_BACKEND.record_maps) };
    }

    /// A record whose field is a map, as the reader reads its document
    /// (docs/adr/0108, D13 item 2).
    fn hat() -> EventSchemaModel {
        const HAT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="hat" sce:event-name="hat.worn">
  <datamodel>
    <data id="id" sce:type="uint32" sce:direction="in"/>
    <data id="subs" sce:type="map&lt;uint8, uint16&gt;[2]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;
        match crate::forge::parser::parse_forge_with_imports(
            HAT,
            crate::document_source::DocumentLabel::symmetric("hat"),
        )
        .expect("the schema parses")
        .expect("a forge document")
        .document
        {
            crate::forge::model::ForgeDocument::EventSchema(schema) => schema,
            _ => panic!("an event schema"),
        }
    }

    /// A `sce-static` statechart that imports [`hat`] as `Hat` and declares
    /// one variable of each type of `held`.
    fn holding_hats(held: &[&str]) -> SCXMLModel {
        let mut model = SCXMLModel {
            datamodel: crate::model::Datamodel::SceStatic,
            ..SCXMLModel::default()
        };
        model.imported_records.insert("Hat".to_string(), hat());
        for (at, ty) in held.iter().enumerate() {
            model.variables.push(crate::model::Variable {
                id: format!("held{at}"),
                value_type: crate::forge::model::AlgorithmValueType::read(ty).ok(),
                ..crate::model::Variable::default()
            });
        }
        model
    }

    /// docs/adr/0108, D13 item 2: a record that holds a map stands in a
    /// `record:R` variable and as the value of a map at any depth of a map held
    /// at a key. Both pass the gate every route asks, the Interpreter's
    /// lowering and each generated lowering whose row holds one, and each
    /// whose row holds none refuses them by name, naming the section, as it
    /// refuses the import alone.
    #[test]
    fn a_record_that_holds_a_map_stands_in_two_places_where_the_row_holds_one() {
        use crate::language::Language;
        let rows = |holds: bool| {
            Language::ALL
                .iter()
                .map(|language| ComposedLowering::of(*language))
                .filter(move |lowering| lowering.record_maps == holds)
        };
        let unheld = || rows(false);
        let holding = || {
            [ComposedLowering::ANY_BACKEND, ComposedLowering::ECMASCRIPT]
                .into_iter()
                .chain(rows(true))
        };
        for name in ["rust", "c11"] {
            assert!(
                rows(true).any(|lowering| lowering.name == name),
                "the {name} row holds a record that holds a map"
            );
        }
        for held in [
            "record:Hat",
            "map<uint32, record:Hat>[2]",
            "map<uint8, map<uint32, record:Hat>[2]>[2]",
        ] {
            let model = holding_hats(&[held]);
            for lowering in holding() {
                assert!(
                    first_unlowered_composed_use(&model, lowering).is_none(),
                    "{held} on {}",
                    lowering.name
                );
            }
            for lowering in unheld() {
                let (refusal, _) = first_unlowered_composed_use(&model, lowering)
                    .unwrap_or_else(|| panic!("{} holds no {held}", lowering.name));
                assert!(
                    refusal.contains(&format!("`{held}` in a statechart's variable"))
                        && refusal.contains(
                            "names record:Hat, whose field `subs` holds `map<uint8, uint16>[2]`"
                        )
                        && refusal.contains(&format!(
                            "has no {} lowering of a record that holds a map or a set yet \
                             (docs/adr/0108, D13)",
                            lowering.name
                        )),
                    "{}: {refusal}",
                    lowering.name
                );
            }
        }
        // The import alone, which no variable names.
        let model = holding_hats(&[]);
        for lowering in holding() {
            assert!(
                first_unlowered_composed_use(&model, lowering).is_none(),
                "{}",
                lowering.name
            );
        }
        for lowering in unheld() {
            let (refusal, at) = first_unlowered_composed_use(&model, lowering)
                .unwrap_or_else(|| panic!("{} reads no such record", lowering.name));
            assert!(
                refusal.starts_with("hat: the field `subs` holds `map<uint8, uint16>[2]`")
                    && refusal.contains(&format!(
                        "a statechart that imports it as record:Hat has no {} lowering",
                        lowering.name
                    ))
                    && refusal.ends_with("(docs/adr/0108, D13)"),
                "{}: {refusal}",
                lowering.name
            );
            assert!(at.is_none(), "{}", lowering.name);
        }
    }

    /// ... and in no other place, whatever the lowering: a list, an optional
    /// value and a value the deployment supplies that name one are each
    /// refused by name, naming the section, by the gate every route asks, by
    /// the Interpreter's lowering and by every generated one.
    #[test]
    fn a_record_that_holds_a_map_is_refused_in_every_other_place_by_every_lowering() {
        use crate::language::Language;
        let every = || {
            Language::ALL
                .iter()
                .map(|language| ComposedLowering::of(*language))
                .chain([ComposedLowering::ECMASCRIPT, ComposedLowering::ANY_BACKEND])
        };
        let refused = |model: &SCXMLModel, written: &str| {
            for lowering in every() {
                let (refusal, _) = first_unlowered_composed_use(model, lowering)
                    .unwrap_or_else(|| panic!("{} holds {written}", lowering.name));
                assert!(
                    refusal.contains(&format!("`{written}` in a statechart's variable"))
                        && refusal.contains(
                            "names record:Hat, whose field `subs` holds `map<uint8, uint16>[2]`"
                        )
                        && refusal.contains("and nowhere else")
                        && refusal.ends_with("(docs/adr/0108, D13)"),
                    "{}: {refusal}",
                    lowering.name
                );
            }
        };
        for misplaced in ["optional<record:Hat>", "list<record:Hat>[2]"] {
            refused(&holding_hats(&[misplaced]), misplaced);
        }
        let mut supplied = holding_hats(&["record:Hat"]);
        supplied.variables[0].from_deployment = true;
        refused(&supplied, "record:Hat");
    }

    /// ... and in no union: a variable that names a union one of whose cases
    /// holds such a record, the record read in the union's own scope, is
    /// refused by name, naming the section, by the gate every route asks and
    /// by every lowering.
    #[test]
    fn a_union_whose_case_holds_a_map_is_refused_where_a_variable_names_it() {
        use crate::forge::value_type::{
            ScopedCase, ScopedRecord, ScopedUnion, ScopedVariant, TypeScope,
        };
        use crate::language::Language;
        let mut within = TypeScope::default();
        within.records.insert(
            "Hat".to_string(),
            ScopedRecord {
                fields: hat()
                    .fields
                    .iter()
                    .map(|field| (field.id.clone(), field.sce_type.clone()))
                    .collect(),
                ..ScopedRecord::default()
            },
        );
        let mut model = SCXMLModel {
            datamodel: crate::model::Datamodel::SceStatic,
            ..SCXMLModel::default()
        };
        model.imported_type_scope.unions.insert(
            "Wear".to_string(),
            ScopedUnion {
                cases: vec![ScopedCase {
                    variant: ScopedVariant {
                        name: "hat".to_string(),
                        value: 0,
                    },
                    record: Some("Hat".to_string()),
                }],
                scope: within,
                ..ScopedUnion::default()
            },
        );
        for written in ["union:Wear", "list<union:Wear>[2]"] {
            model.variables = vec![crate::model::Variable {
                id: "worn".to_string(),
                value_type: crate::forge::model::AlgorithmValueType::read(written).ok(),
                ..crate::model::Variable::default()
            }];
            let every = Language::ALL
                .iter()
                .map(|language| ComposedLowering::of(*language))
                .chain([ComposedLowering::ECMASCRIPT, ComposedLowering::ANY_BACKEND]);
            for lowering in every {
                let (refusal, _) = first_unlowered_composed_use(&model, lowering)
                    .unwrap_or_else(|| panic!("{} holds {written}", lowering.name));
                assert_eq!(
                    refusal,
                    format!(
                        "<data id=\"worn\">: `{written}` in a statechart's variable names \
                         union:Wear, a case of which holds `map<uint8, uint16>[2]` in `subs`, and \
                         a record that holds a map or a set is held in no union \
                         (docs/adr/0108, D13)"
                    ),
                    "{}",
                    lowering.name
                );
            }
        }
    }

    /// docs/adr/0108, D10: a statechart's map or set variable passes the gate
    /// every route asks, the Interpreter's lowering, the first to hold one
    /// ("Order of work", step 4), Rust's, the second (step 5), and C11's, the
    /// third (step 6), and is refused by name, naming the record, by every
    /// other generated backend, none of whose rows holds one yet.
    #[test]
    fn a_map_variable_passes_the_gate_and_is_refused_by_each_lowering_that_holds_none() {
        use crate::language::Language;
        let mut model = SCXMLModel {
            datamodel: crate::model::Datamodel::SceStatic,
            ..SCXMLModel::default()
        };
        model.variables.push(crate::model::Variable {
            id: "faces".into(),
            value_type: crate::forge::model::AlgorithmValueType::read("map<uint32, bool>[4]").ok(),
            ..crate::model::Variable::default()
        });
        assert!(first_unlowered_composed_use(&model, ComposedLowering::ANY_BACKEND).is_none());
        assert!(first_unlowered_composed_use(&model, ComposedLowering::ECMASCRIPT).is_none());
        let holding = [Language::Rust, Language::C11];
        for language in holding {
            assert!(
                first_unlowered_composed_use(&model, ComposedLowering::of(language)).is_none(),
                "{language:?} holds a map"
            );
        }
        for language in Language::ALL.iter().filter(|l| !holding.contains(l)) {
            let lowering = ComposedLowering::of(*language);
            assert!(
                !lowering.maps,
                "{} holds a map before its step",
                lowering.name
            );
            let (refusal, _) = first_unlowered_composed_use(&model, lowering)
                .unwrap_or_else(|| panic!("{} holds no map", lowering.name));
            assert!(
                refusal.contains("`map<uint32, bool>[4]` in a statechart's variable")
                    && refusal.contains(&format!("has no {} lowering of its map", lowering.name))
                    && refusal.contains("(docs/adr/0108, D10)"),
                "{}: {refusal}",
                lowering.name
            );
        }
        // A map held inside another type is no variable a lowering holds yet.
        model.variables[0].value_type =
            crate::forge::model::AlgorithmValueType::read("list<set<uint8>[2]>[3]").ok();
        assert!(first_unlowered_composed_use(&model, ComposedLowering::ANY_BACKEND).is_some());
        assert!(first_unlowered_composed_use(&model, ComposedLowering::ECMASCRIPT).is_some());
        for language in holding {
            assert!(
                first_unlowered_composed_use(&model, ComposedLowering::of(language)).is_some(),
                "{language:?} holds a map inside a list"
            );
        }
    }

    /// docs/adr/0207, D8: a map or a set walked in the order of the
    /// comparison its type names, itself or held at a key of a map, passes
    /// the gate every route asks, the checker's before any lowering's, is
    /// held by each lowering whose row walks one, the Interpreter's the first
    /// ("Order of work", step 3), Rust's the next (step 4) and C11's after it
    /// (step 5), and is refused by name, naming that record, by a lowering
    /// that holds a map and walks none in such an order.
    #[test]
    fn an_ordered_map_passes_the_gate_and_is_refused_by_each_lowering_that_walks_none() {
        use crate::language::Language;
        let mut model = SCXMLModel {
            datamodel: crate::model::Datamodel::SceStatic,
            ..SCXMLModel::default()
        };
        for written in [
            "set<uint16, order:ProtocolBefore>[16]",
            "map<uint32, set<uint16, order:ProtocolBefore>[2]>[4]",
        ] {
            model.variables = vec![crate::model::Variable {
                id: "offered".into(),
                value_type: crate::forge::model::AlgorithmValueType::read(written).ok(),
                ..crate::model::Variable::default()
            }];
            assert!(
                first_unlowered_composed_use(&model, ComposedLowering::ANY_BACKEND).is_none(),
                "{written}"
            );
            // Every lowering that holds a map walks one in its order now, so
            // the refusal is held of a row that holds a map and walks none:
            // what each such row was before its step, and what the row of a
            // lowering that comes to hold a map is until its own.
            let unwalked = ComposedLowering {
                name: "unwalked",
                map_orders: false,
                ..ComposedLowering::of(Language::C11)
            };
            let lowerings = [ComposedLowering::ECMASCRIPT, unwalked]
                .into_iter()
                .chain(Language::ALL.iter().map(|l| ComposedLowering::of(*l)));
            for lowering in lowerings.filter(|lowering| lowering.maps) {
                if lowering.map_orders {
                    assert!(
                        first_unlowered_composed_use(&model, lowering).is_none(),
                        "{} walks {written} in its order",
                        lowering.name
                    );
                    continue;
                }
                let (refusal, _) = first_unlowered_composed_use(&model, lowering)
                    .unwrap_or_else(|| panic!("{} walks no {written} in its order", lowering.name));
                assert!(
                    refusal.contains("<data id=\"offered\">")
                        && refusal.contains("order:ProtocolBefore")
                        && refusal
                            .contains(&format!("has no {} lowering of one yet", lowering.name))
                        && refusal.contains("(docs/adr/0207, D8)"),
                    "{}: {refusal}",
                    lowering.name
                );
            }
        }
        // The Interpreter, Rust and C11 walk one, and a lowering that holds no
        // map refuses the map before its order.
        for walks in [
            ComposedLowering::ECMASCRIPT,
            ComposedLowering::of(Language::Rust),
            ComposedLowering::of(Language::C11),
        ] {
            assert!(walks.map_orders, "{} walks a map in its order", walks.name);
        }
        assert!(
            Language::ALL
                .iter()
                .map(|language| ComposedLowering::of(*language))
                .all(|lowering| lowering.maps || !lowering.map_orders),
            "a lowering that holds no map walks none in an order"
        );
        // The same map in put order is held by each lowering that holds a map.
        model.variables[0].value_type =
            crate::forge::model::AlgorithmValueType::read("set<uint16>[16]").ok();
        assert!(first_unlowered_composed_use(&model, ComposedLowering::ECMASCRIPT).is_none());
        assert!(
            first_unlowered_composed_use(&model, ComposedLowering::of(Language::Rust)).is_none()
        );
    }

    /// docs/adr/0109, D12: a list of texts the deployment supplies is held and
    /// read as a delivery's field is, so a lowering that reads a composed value
    /// and holds a union holds it, Rust and C++ among them; the same list
    /// declared as a variable of the machine's own is a slot no lowering holds
    /// yet, refused by name as before.
    #[test]
    fn a_list_of_texts_the_deployment_supplies_passes_where_composed_values_are_read() {
        use crate::language::Language;
        let mut model = SCXMLModel {
            datamodel: crate::model::Datamodel::SceStatic,
            ..SCXMLModel::default()
        };
        model.variables.push(crate::model::Variable {
            id: "hosts".into(),
            value_type: crate::forge::model::AlgorithmValueType::read("list<string[32]>[4]").ok(),
            from_deployment: true,
            ..crate::model::Variable::default()
        });
        assert!(first_unlowered_composed_use(&model, ComposedLowering::ANY_BACKEND).is_none());
        for language in [Language::Rust, Language::Cpp] {
            let lowering = ComposedLowering::of(language);
            assert!(
                first_unlowered_composed_use(&model, lowering).is_none(),
                "{} reads the list its deployment supplies",
                lowering.name
            );
        }
        // A backend that reads no composed value, or holds no union, is held to a
        // variable's rule, which holds no list of texts.
        for language in Language::ALL {
            let lowering = ComposedLowering::of(*language);
            if lowering.reads && lowering.unions {
                continue;
            }
            assert!(
                first_unlowered_composed_use(&model, lowering).is_some(),
                "{} holds no list of texts",
                lowering.name
            );
        }
        // The machine's own variable of the same type is held where the
        // lowering holds a list of texts (docs/adr/0086, section 7.3), and
        // refused by name, by its element, everywhere else.
        model.variables[0].from_deployment = false;
        assert!(first_unlowered_composed_use(&model, ComposedLowering::ANY_BACKEND).is_none());
        assert!(first_unlowered_composed_use(&model, ComposedLowering::ECMASCRIPT).is_none());
        for language in Language::ALL {
            let lowering = ComposedLowering::of(*language);
            let refusal = first_unlowered_composed_use(&model, lowering);
            if lowering.text_lists {
                assert!(
                    refusal.is_none(),
                    "{} holds a list of texts: {refusal:?}",
                    lowering.name
                );
                continue;
            }
            let (refusal, _) =
                refusal.unwrap_or_else(|| panic!("{} holds no list of texts", lowering.name));
            assert!(
                refusal.contains("<data id=\"hosts\">")
                    && refusal.contains("`string[32]`")
                    && refusal.contains(lowering.name),
                "{refusal}"
            );
        }
    }

    /// docs/adr/0086, section 7.3: a list of texts is held by the lowerings
    /// whose row says so, Rust's, C11's and the Interpreter's, and by no other
    /// generated backend yet; the gate every route asks lets it through, as
    /// some backend holds one.
    #[test]
    fn a_list_of_texts_is_held_where_the_row_says_and_nowhere_else() {
        use crate::language::Language;
        let holding: Vec<&str> = Language::ALL
            .iter()
            .map(|language| ComposedLowering::of(*language))
            .chain([ComposedLowering::ECMASCRIPT, ComposedLowering::ANY_BACKEND])
            .filter(|lowering| lowering.text_lists)
            .map(|lowering| lowering.name)
            .collect();
        assert_eq!(holding, ["rust", "c11", "ecmascript", "backend"]);
    }

    /// docs/adr/0124, amendment of 2026-12-08, "a host action's argument
    /// reads the record its event carries": such an argument, of a payload
    /// that holds a composition, is lowered by the lowerings whose row says
    /// so, Rust's, C++'s and C11's, which render the call by the record their
    /// typed channel binds, and the Interpreter's, whose walk lowers the argument
    /// as an expression; the gate every route asks lets it through, as some
    /// backend lowers one.
    #[test]
    fn a_host_argument_of_a_composed_payload_is_lowered_where_the_row_says_and_nowhere_else() {
        use crate::language::Language;
        let lowering: Vec<&str> = Language::ALL
            .iter()
            .map(|language| ComposedLowering::of(*language))
            .chain([ComposedLowering::ECMASCRIPT, ComposedLowering::ANY_BACKEND])
            .filter(|lowering| lowering.host_arguments)
            .map(|lowering| lowering.name)
            .collect();
        assert_eq!(lowering, ["rust", "cpp", "c11", "ecmascript", "backend"]);
    }

    /// Each backend's row says what its machine spells, no more and no less:
    /// a backend reads a composed payload, takes a list whole and sends a
    /// composed value exactly where its static target spells the walks for a
    /// read and for a send (docs/adr/0086, sections 5 and 6), and holds a
    /// union exactly where that spelling names a read of a union's tag
    /// (docs/adr/0092, section 7). A row flipped without the spelling, or a
    /// spelling landed without its row, is a backend the gate would hand what
    /// it cannot write, or refuse what it writes. Each backend's own row is
    /// pinned beside its spelling (`composed_lowering/<backend>.rs`).
    #[test]
    fn each_backend_lowers_the_composed_positions_its_spelling_spells() {
        use crate::language::Language;
        for language in Language::ALL {
            let lowering = ComposedLowering::of(*language);
            let target = crate::forge::static_lowering::target_for(*language)
                .unwrap_or_else(|| panic!("{language:?} lowers sce-static"));
            let read = target.composed_spelling("M");
            let sent = target.composed_send_spelling("M");
            let holds_unions = read
                .as_ref()
                .is_some_and(|spelling| spelling.union_tag_read("kind").is_some());
            assert_eq!(lowering.reads, read.is_some(), "{language:?}");
            assert_eq!(lowering.copies, read.is_some(), "{language:?}");
            assert_eq!(lowering.sends, sent.is_some(), "{language:?}");
            assert_eq!(lowering.unions, holds_unions, "{language:?}");
            // A record that holds a composition is read out of a lift's text by
            // the walks, so a backend holds one only where it spells them.
            assert!(!lowering.records || read.is_some(), "{language:?}");
            // A map is held exactly where the target spells the map a variable
            // starts as (docs/adr/0108, D10).
            assert_eq!(lowering.maps, target.map_empty().is_some(), "{language:?}");
            // ... and a map of a nested value exactly where it spells the empty
            // value a put that names none puts at a key (docs/adr/0108, D12).
            assert_eq!(
                lowering.map_values,
                target.nested_value(None).is_some(),
                "{language:?}"
            );
            // ... and a list of records that hold a list exactly where it holds
            // such a record and spells the copy an append of one takes
            // (docs/adr/0108, D13 item 1).
            assert_eq!(
                lowering.record_lists,
                lowering.records
                    && target
                        .nested_value(Some((
                            "row",
                            crate::forge::static_lowering::CopiedKind::Other,
                        )))
                        .is_some(),
                "{language:?}"
            );
            // ... and a record that holds a map exactly where it holds a record
            // and a nested value and its spelling names the type a record holds
            // a map in (docs/adr/0108, D13 item 2).
            assert_eq!(
                lowering.record_maps,
                lowering.records
                    && lowering.map_values
                    && read
                        .as_ref()
                        .is_some_and(|spelling| spelling.map_type("K", Some("V"), 1).is_some()),
                "{language:?}"
            );
            assert_eq!(lowering.name, language.canonical_name());
        }
    }

    fn field(id: &str, ty: SceType) -> EntryField {
        EntryField {
            id: id.to_string(),
            sce_type: EntryType::Scalar(ty),
            direction: Direction::In,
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
        }
    }

    fn schema(event: &str, fields: Vec<EntryField>) -> EntrySchema {
        EntrySchema {
            name: format!("{event}_schema"),
            event_name: event.to_string(),
            fields,
            payload_none: false,
            datamodel_markers: Vec::new(),
            revision: None,
            source_location: None,
        }
    }

    /// Width-axis test helper — produces a single-variant enum with
    /// `strict_variants = false` so the membership layer
    /// silent-skips. Name is explicit (`_open` suffix) so axis intent
    /// is visible at every call site: tests using this helper care
    /// about width narrowing only, not membership. The earlier
    /// unsuffixed `enum_model` name silently diverged from
    /// production's `strict_variants = true` default, creating a
    /// drift vector for any newly-authored test that read the helper
    /// as "production-default enum"; the `_open` suffix forces an
    /// explicit choice at the call site.
    ///
    /// Membership tests build their own models via
    /// `enum_model_strict_with_variants` /
    /// `enum_model_open_with_variants` (declared below) when they
    /// need a richer variant set.
    fn enum_model_open(name: &str, underlying: SceType) -> EnumModel {
        EnumModel {
            name: name.to_string(),
            underlying_type: underlying,
            variants: vec![EnumVariant {
                name: "ok".to_string(),
                value: 0,
                // Built here, not read from a document, so there is no
                // authored spelling to keep.
                value_text: String::new(),
                text: None,
                since: None,
                source_line: None,
            }],
            strict_variants: false,
            revision: None,
            source_location: None,
        }
    }

    fn run(schema: EntrySchema, cond: &str) -> Result<(), Located<ForgeError>> {
        run_with_enums(schema, cond, BTreeMap::new())
    }

    fn run_with_enums(
        schema: EntrySchema,
        cond: &str,
        enums: BTreeMap<String, EnumModel>,
    ) -> Result<(), Located<ForgeError>> {
        let ast = parse_to_ast(cond).expect("valid cond");
        let transition = Transition {
            event: schema.event_name.clone(),
            cond: cond.to_string(),
            ..Default::default()
        };
        walk_for_event_data_refs(
            &ast,
            &schema,
            &enums,
            &transition,
            "test_statechart",
            "test_diag_label",
        )
    }

    /// Drive [`check_transition`] itself, rather than the AST walk beneath
    /// it. [`run`] hands in an already-parsed AST, so it cannot see how
    /// the validator treats a `cond` that does not parse — which is
    /// exactly where the typed path used to lose its diagnostic.
    fn run_check_transition(schema: EntrySchema, cond: &str) -> Result<(), Located<ForgeError>> {
        let transition = Transition {
            event: schema.event_name.clone(),
            cond: cond.to_string(),
            ..Default::default()
        };
        let mut schemas = BTreeMap::new();
        schemas.insert(schema.event_name.clone(), schema);
        check_transition(
            &transition,
            &schemas,
            &BTreeMap::new(),
            "test_statechart",
            "test_diag_label",
        )
    }

    /// Loose `==` on a typed guard is the build-time error SCE Forge §3.4
    /// mandates. The validator is the only stage that can raise it: the
    /// engine-need analyzer reduces the same parse failure to "not
    /// natively lowerable", which is indistinguishable from a guard that
    /// legitimately keeps the script engine.
    #[test]
    fn loose_equality_on_typed_guard_is_rejected() {
        let s = schema("job.completed", vec![field("status", SceType::Uint8)]);
        let err = run_check_transition(s, "_event.data.status == 0")
            .expect_err("loose == on a typed guard must be rejected");
        assert!(
            matches!(
                err.error,
                ForgeError::Expression(ExprError::StrictEquality { .. })
            ),
            "must surface the real cause (with its replace_with fix), not a \
             generic unlowerable-guard error: {:?}",
            err.error
        );
    }

    /// The rejection is scoped to the typed path. A `cond` that touches no
    /// `_event.data` is plain ECMAScript bound for the script engine, even
    /// when its transition's event carries a schema. The Forge expression
    /// language is a strict subset of ECMAScript, so rejecting every cond
    /// it cannot parse would reject W3C-legal documents that never asked
    /// for the typed path.
    #[test]
    fn unparseable_cond_off_the_typed_path_is_not_rejected() {
        let s = schema("job.completed", vec![field("status", SceType::Uint8)]);
        assert!(run_check_transition(s, "retryCount == 3").is_ok());
    }

    /// A guard that is unlowerable-but-legal (a datamodel identifier has
    /// no binding inside the payload `matches!`) is NOT a rejection — it
    /// keeps the script engine, and the engine-need cause list reports it.
    #[test]
    fn mixed_typed_guard_is_legal_and_not_rejected() {
        let s = schema("job.completed", vec![field("status", SceType::Uint8)]);
        assert!(run_check_transition(s, "_event.data.status === 0 && retryCount > 3").is_ok());
    }

    #[test]
    fn known_field_passes() {
        let s = schema("job.completed", vec![field("status", SceType::Uint8)]);
        assert!(run(s, "_event.data.status === 0").is_ok());
    }

    // EventSchema MCU native lowering —
    // the shared SSOT lowering helper emits a native typed-payload
    // comparison (rename `_event.data` → bound payload var, `===` → `==`,
    // leaf field type adopted) and the engine-need verdict agrees.
    #[test]
    fn primitive_guard_lowers_native_and_is_engine_free() {
        let s = schema("job.completed", vec![field("elapsed_ms", SceType::Uint32)]);
        assert_eq!(
            lower_typed_guard("_event.data.elapsed_ms === 0", &s, "ev", ExprTarget::Rust).unwrap(),
            "ev.elapsed_ms == 0"
        );
        assert!(schema_is_native_payload_eligible(&s));
        assert!(guard_is_native_lowerable(
            "_event.data.elapsed_ms === 0",
            &s
        ));
    }

    // RFC §bytesguard-3 B6 — the native-lowerability verdict is the conjunction over
    // every backend SCE generates (`ExprTarget::ALL`), not a Rust + Go
    // proxy. A guard the verdict classes native must lower on each target.
    #[test]
    fn native_verdict_requires_all_six_targets_lower() {
        let s = schema("job.completed", vec![field("elapsed_ms", SceType::Uint32)]);
        assert!(guard_is_native_lowerable(
            "_event.data.elapsed_ms === 0",
            &s
        ));
        for target in ExprTarget::ALL {
            assert!(
                lower_typed_guard("_event.data.elapsed_ms === 0", &s, "ev", target).is_ok(),
                "{target:?} must lower the native guard the verdict accepted"
            );
        }
    }

    // A guard that mixes a typed `_event.data` field with a datamodel
    // identifier (or any non-payload reference) is NOT natively lowerable:
    // the bare identifier has no binding inside the payload `matches!`
    // guard. Must report false so codegen keeps it off the native path —
    // emitting it would produce a reference to an undefined local. The
    // document stays legal (the script engine evaluates it) and the
    // fallback is reported through the engine-need cause list, not as a
    // rejection.
    #[test]
    fn mixed_typed_and_datamodel_guard_is_not_lowerable() {
        let s = schema("job.completed", vec![field("elapsed_ms", SceType::Uint32)]);
        assert!(!guard_is_native_lowerable(
            "_event.data.elapsed_ms === 0 && retryCount > 3",
            &s
        ));
        // A function call over a typed field is likewise non-pure.
        assert!(!guard_is_native_lowerable(
            "compute(_event.data.elapsed_ms) > 0",
            &s
        ));
        // Sanity: the pure single-field comparison still lowers.
        assert!(guard_is_native_lowerable(
            "_event.data.elapsed_ms === 0",
            &s
        ));
    }

    // An enum-typed field carries its width in a separate imported Enum
    // document not yet threaded into the state-machine unit, so the
    // schema is payload-ineligible and the guard keeps the script-engine
    // baseline — 2b and 2c agree via this single eligibility rule.
    #[test]
    fn enum_typed_schema_is_payload_ineligible() {
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        assert!(!schema_is_native_payload_eligible(&s));
        assert!(!guard_is_native_lowerable("_event.data.status === 0", &s));
    }

    // Bytes-guard contract — the gate is
    // flipped: a bytes field is payload-eligible (it carries natively as
    // a bounded buffer on C11 / owned byte sequence on the hosted
    // backends) and an equality guard against a printable-ASCII literal
    // lowers natively on all six.
    #[test]
    fn bytes_typed_schema_is_payload_eligible() {
        let s = schema("temp.update", vec![field("raw", SceType::Bytes)]);
        assert!(schema_is_native_payload_eligible(&s));
        assert!(guard_is_native_lowerable("_event.data.raw === 'ack'", &s));
        assert!(guard_is_native_lowerable("_event.data.raw !== 'ack'", &s));
    }

    // A schema mixing a numeric field and a bytes field is eligible as a
    // whole, and the numeric guard stays native (the payload struct
    // carries both fields).
    #[test]
    fn schema_with_bytes_and_numeric_fields_is_eligible() {
        let s = schema(
            "temp.update",
            vec![
                field("count", SceType::Uint32),
                field("raw", SceType::Bytes),
            ],
        );
        assert!(schema_is_native_payload_eligible(&s));
        assert!(guard_is_native_lowerable("_event.data.count === 0", &s));
        assert!(guard_is_native_lowerable("_event.data.raw === 'ack'", &s));
    }

    // RFC §bytesguard-3 B2/B3 — the per-guard representability pre-check keeps a
    // non-lowerable bytes form off the native path even though the schema
    // is eligible: an ordering operator (B3) or a non-printable-ASCII
    // literal (B2) on a bytes operand is classed non-native (the
    // receive-side validator separately rejects the same forms).
    #[test]
    fn non_representable_bytes_guard_is_not_native() {
        let s = schema("temp.update", vec![field("raw", SceType::Bytes)]);
        // B3: ordering on a bytes operand.
        for op in ["<", ">", "<=", ">="] {
            assert!(
                !guard_is_native_lowerable(&format!("_event.data.raw {op} 'ack'"), &s),
                "ordering '{op}' on bytes must be non-native"
            );
        }
        // B2: non-printable-ASCII literal.
        assert!(!guard_is_native_lowerable("_event.data.raw === 'café'", &s));
        // Control: the representable equality form stays native.
        assert!(guard_is_native_lowerable("_event.data.raw === 'ack'", &s));
    }

    // The pre-check reads what every node holds: a comparison inside an
    // operation that is no operator (`max`) is judged as one outside it is.
    #[test]
    fn a_bytes_comparison_inside_a_total_operation_is_judged_as_one_outside_it() {
        let s = schema(
            "temp.update",
            vec![
                field("count", SceType::Uint32),
                field("raw", SceType::Bytes),
            ],
        );
        let guard = |compared: &str| format!("max({compared} ? 1 : 0, _event.data.count) === 1");
        for refused in ["_event.data.raw < 'ack'", "_event.data.raw === 'café'"] {
            let guard = guard(refused);
            let ast = parse_to_ast(&guard).expect("the guard parses");
            assert!(
                !bytes_comparisons_are_native_representable(&ast, &s),
                "{guard}"
            );
            assert!(!guard_is_native_lowerable(&guard, &s), "{guard}");
        }
        let guard = guard("_event.data.raw === 'ack'");
        assert!(guard_is_native_lowerable(&guard, &s), "{guard}");
    }

    #[test]
    fn unknown_field_rejects() {
        let s = schema("job.completed", vec![field("status", SceType::Uint8)]);
        let err = run(s, "_event.data.missing === 0").expect_err("should reject");
        let msg = format!("{err}");
        assert!(msg.contains("missing"), "{msg}");
        assert!(msg.contains("status"), "{msg}");
    }

    #[test]
    fn int_literal_against_uint32_passes() {
        let s = schema("job.completed", vec![field("count", SceType::Uint32)]);
        assert!(run(s, "_event.data.count === 42").is_ok());
    }

    #[test]
    fn string_literal_against_uint32_rejects() {
        let s = schema("job.completed", vec![field("count", SceType::Uint32)]);
        let err = run(s, "_event.data.count === 'forty-two'").expect_err("should reject");
        let msg = format!("{err}");
        assert!(msg.contains("string"), "{msg}");
        assert!(msg.contains("uint32"), "{msg}");
    }

    #[test]
    fn int_literal_against_enum_passes() {
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        assert!(run(s, "_event.data.status === 0").is_ok());
    }

    #[test]
    fn string_literal_against_enum_rejects() {
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        let err = run(s, "_event.data.status === 'ok'").expect_err("should reject");
        let msg = format!("{err}");
        assert!(msg.contains("string"), "{msg}");
        assert!(msg.contains("enum:Result"), "{msg}");
    }

    // ─── Bytes guards (representability) ──

    // B3 baseline: equality against a printable-ASCII literal is the
    // one comparison shape a bytes payload permits.
    #[test]
    fn bytes_equality_with_ascii_literal_passes() {
        let s = schema("job.completed", vec![field("raw", SceType::Bytes)]);
        assert!(run(s.clone(), "_event.data.raw === 'ack'").is_ok());
        assert!(run(s, "_event.data.raw !== 'ack'").is_ok());
    }

    // B3: an ordering operator on a bytes field is rejected with the
    // dedicated operator-domain code, naming the offending operator.
    #[test]
    fn bytes_ordering_rejects() {
        for op in ["<", ">", "<=", ">="] {
            let s = schema("job.completed", vec![field("raw", SceType::Bytes)]);
            let cond = format!("_event.data.raw {op} 'ack'");
            let err = run(s, &cond).expect_err("ordering on bytes should reject");
            let ForgeError::Validation(v) = &err.error else {
                panic!("expected Validation, got {err:?}");
            };
            assert!(
                matches!(**v, ValidationError::BytesComparisonNotEquality { .. }),
                "expected BytesComparisonNotEquality, got {v:?}"
            );
            let msg = format!("{err}");
            assert!(msg.contains("bytes"), "{msg}");
            assert!(msg.contains(op), "{msg}");
        }
    }

    // B3 is operand-order independent — the bytes field on the right of
    // the operator is rejected the same way.
    #[test]
    fn bytes_ordering_reversed_operand_rejects() {
        let s = schema("job.completed", vec![field("raw", SceType::Bytes)]);
        let err = run(s, "'ack' < _event.data.raw").expect_err("should reject");
        let ForgeError::Validation(v) = &err.error else {
            panic!("expected Validation, got {err:?}");
        };
        assert!(matches!(
            **v,
            ValidationError::BytesComparisonNotEquality { .. }
        ));
    }

    // B2: a non-printable-ASCII literal (here a non-ASCII byte) has no
    // unambiguous cross-backend byte constant, so even an equality
    // comparison is rejected — reusing the cross-kind type-mismatch code.
    #[test]
    fn bytes_non_ascii_literal_rejects() {
        let s = schema("job.completed", vec![field("raw", SceType::Bytes)]);
        let err = run(s, "_event.data.raw === 'café'").expect_err("should reject");
        let ForgeError::Validation(v) = &err.error else {
            panic!("expected Validation, got {err:?}");
        };
        assert!(
            matches!(**v, ValidationError::CrossKindTypeMismatch { .. }),
            "expected CrossKindTypeMismatch, got {v:?}"
        );
        let msg = format!("{err}");
        assert!(msg.contains("bytes"), "{msg}");
    }

    #[test]
    fn empty_schema_map_skips_check() {
        let scxml = SCXMLModel {
            name: "test".to_string(),
            ..Default::default()
        };
        let schemas = BTreeMap::new();
        let enums = BTreeMap::new();
        check(&scxml, &schemas, &enums, "diag").expect("empty map should pass trivially");
    }

    // ─── Cross-doc Enum literal width narrowing ───────────
    //
    // All tests in this section use `enum_model_open` so the
    // membership layer silent-skips and the assertions exercise the
    // width axis in isolation. Membership behavior has its own
    // dedicated test section further below.

    #[test]
    fn enum_int_literal_within_underlying_width_passes() {
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        let mut enums = BTreeMap::new();
        enums.insert(
            "Result".to_string(),
            enum_model_open("Result", SceType::Uint8),
        );
        assert!(run_with_enums(s, "_event.data.status === 255", enums).is_ok());
    }

    #[test]
    fn enum_int_literal_overflows_underlying_rejects() {
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        let mut enums = BTreeMap::new();
        enums.insert(
            "Result".to_string(),
            enum_model_open("Result", SceType::Uint8),
        );
        let err = run_with_enums(s, "_event.data.status === 256", enums)
            .expect_err("256 must overflow uint8 underlying");
        let msg = format!("{err}");
        assert!(msg.contains("overflows"), "{msg}");
        assert!(msg.contains("uint8"), "{msg}");
        assert!(msg.contains("Result"), "{msg}");
    }

    #[test]
    fn enum_hex_literal_overflows_underlying_rejects() {
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        let mut enums = BTreeMap::new();
        enums.insert(
            "Result".to_string(),
            enum_model_open("Result", SceType::Uint8),
        );
        // 0x1FFFF = 131071 > 255
        let err = run_with_enums(s, "_event.data.status === 0x1FFFF", enums)
            .expect_err("0x1FFFF must overflow uint8 underlying");
        let msg = format!("{err}");
        assert!(msg.contains("131071"), "{msg}");
        assert!(msg.contains("uint8"), "{msg}");
    }

    #[test]
    fn enum_hex_literal_at_underlying_boundary_passes() {
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        let mut enums = BTreeMap::new();
        enums.insert(
            "Result".to_string(),
            enum_model_open("Result", SceType::Uint8),
        );
        // 0xFF = 255, exact uint8 boundary.
        assert!(run_with_enums(s, "_event.data.status === 0xFF", enums).is_ok());
    }

    #[test]
    fn enum_int_literal_within_wider_underlying_passes() {
        let s = schema(
            "job.completed",
            vec![field(
                "code",
                SceType::Enum(EnumRef {
                    alias: "Code".to_string(),
                }),
            )],
        );
        let mut enums = BTreeMap::new();
        enums.insert("Code".to_string(), enum_model_open("Code", SceType::Uint16));
        // 65535 = u16::MAX, exact uint16 boundary.
        assert!(run_with_enums(s, "_event.data.code === 65535", enums).is_ok());
    }

    #[test]
    fn enum_int_literal_overflows_uint16_underlying_rejects() {
        let s = schema(
            "job.completed",
            vec![field(
                "code",
                SceType::Enum(EnumRef {
                    alias: "Code".to_string(),
                }),
            )],
        );
        let mut enums = BTreeMap::new();
        enums.insert("Code".to_string(), enum_model_open("Code", SceType::Uint16));
        // 65536 > u16::MAX.
        let err = run_with_enums(s, "_event.data.code === 65536", enums)
            .expect_err("65536 must overflow uint16 underlying");
        let msg = format!("{err}");
        assert!(msg.contains("65536"), "{msg}");
        assert!(msg.contains("uint16"), "{msg}");
    }

    #[test]
    fn enum_int_literal_unknown_alias_silent_skips() {
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        // No imported enums declared — narrowing silent-skips
        // (conservative-accept), but category check still requires Int.
        let enums = BTreeMap::new();
        assert!(run_with_enums(s, "_event.data.status === 999999", enums).is_ok());
    }

    // ─── Strict variant membership ─────────────────────────────

    /// Membership-axis test helper: strict enum with author-supplied
    /// declared variants. Use this when the test exercises membership
    /// behavior and needs the declared set to be a concrete, asserted
    /// surface (e.g. "value 7 is rejected because it's not declared
    /// among {ok=0, error=1, timeout=2}").
    fn enum_model_strict_with_variants(
        name: &str,
        underlying: SceType,
        variants: &[(&str, i128)],
    ) -> EnumModel {
        EnumModel {
            name: name.to_string(),
            underlying_type: underlying,
            variants: variants
                .iter()
                .map(|(n, v)| EnumVariant {
                    name: (*n).to_string(),
                    value: *v,
                    // Built here, not read from a document.
                    value_text: String::new(),
                    text: None,
                    since: None,
                    source_line: None,
                })
                .collect(),
            strict_variants: true,
            revision: None,
            source_location: None,
        }
    }

    /// Membership opt-out test helper: same as
    /// [`enum_model_strict_with_variants`] but with the opt-out flag
    /// flipped. Use this when the test exercises the opt-out branch
    /// (open-set vocabularies where undeclared values are legal).
    fn enum_model_open_with_variants(
        name: &str,
        underlying: SceType,
        variants: &[(&str, i128)],
    ) -> EnumModel {
        let mut m = enum_model_strict_with_variants(name, underlying, variants);
        m.strict_variants = false;
        m
    }

    #[test]
    fn enum_declared_variant_value_passes_membership() {
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        let mut enums = BTreeMap::new();
        enums.insert(
            "Result".to_string(),
            enum_model_strict_with_variants(
                "Result",
                SceType::Uint8,
                &[("ok", 0), ("error", 1), ("timeout", 2)],
            ),
        );
        assert!(run_with_enums(s, "_event.data.status === 1", enums).is_ok());
    }

    #[test]
    fn enum_undeclared_value_within_width_rejects() {
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        let mut enums = BTreeMap::new();
        enums.insert(
            "Result".to_string(),
            enum_model_strict_with_variants(
                "Result",
                SceType::Uint8,
                &[("ok", 0), ("error", 1), ("timeout", 2)],
            ),
        );
        // 7 fits uint8 width (passes width narrowing) but is not declared.
        let err = run_with_enums(s, "_event.data.status === 7", enums)
            .expect_err("7 must be rejected by the strict variant-membership check");
        // Its own refusal, not a cross-kind mismatch: the declared values are
        // a closed set the record carries as candidates.
        let ForgeError::Validation(v) = &err.error else {
            panic!("expected Validation, got {err:?}");
        };
        let ValidationError::EnumValueNotDeclared {
            enum_alias,
            value,
            variants,
            ..
        } = &**v
        else {
            panic!("expected EnumValueNotDeclared, got {v:?}");
        };
        assert_eq!(enum_alias, "Result");
        assert_eq!(*value, 7);
        // The declared set, in declaration order.
        let declared: Vec<(&str, i128)> = variants
            .iter()
            .map(|(name, at)| (name.as_str(), *at))
            .collect();
        assert_eq!(declared, [("ok", 0), ("error", 1), ("timeout", 2)]);
        let msg = format!("{err}");
        assert!(
            msg.contains("is the value of none of its variants") && msg.contains("'Result'"),
            "{msg}"
        );
        assert!(
            msg.contains("(declared: ok=0, error=1, timeout=2)"),
            "{msg}"
        );
    }

    #[test]
    fn enum_overflow_diagnostic_wins_over_membership() {
        // Design lock #3 ordering: 256 both overflows uint8 AND is
        // not a declared variant — the width diagnostic must surface,
        // not the membership one.
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        let mut enums = BTreeMap::new();
        enums.insert(
            "Result".to_string(),
            enum_model_strict_with_variants(
                "Result",
                SceType::Uint8,
                &[("ok", 0), ("error", 1), ("timeout", 2)],
            ),
        );
        let err = run_with_enums(s, "_event.data.status === 256", enums)
            .expect_err("256 must overflow uint8 (width diagnostic wins)");
        let msg = format!("{err}");
        assert!(msg.contains("overflows"), "{msg}");
        assert!(!msg.contains("none of its variants"), "{msg}");
    }

    #[test]
    fn enum_opt_out_silent_skips_membership_but_keeps_width() {
        // Design lock #4: opt-out skips membership but width still runs.
        let s = schema(
            "uds.response",
            vec![field(
                "code",
                SceType::Enum(EnumRef {
                    alias: "UdsNrc".to_string(),
                }),
            )],
        );
        let mut enums = BTreeMap::new();
        enums.insert(
            "UdsNrc".to_string(),
            enum_model_open_with_variants(
                "UdsNrc",
                SceType::Uint8,
                &[("generalReject", 0x10), ("serviceNotSupported", 0x11)],
            ),
        );
        // 0x21 (33) is undeclared but fits uint8 → opt-out accepts.
        assert!(run_with_enums(s.clone(), "_event.data.code === 0x21", enums.clone()).is_ok());
        // 0x1FF (511) overflows uint8 → width still rejects.
        let err = run_with_enums(s, "_event.data.code === 0x1FF", enums)
            .expect_err("width narrowing must still reject overflow on opt-out enum");
        let msg = format!("{err}");
        assert!(msg.contains("overflows"), "{msg}");
    }

    #[test]
    fn enum_hex_literal_membership_check_uses_decimal_value() {
        // Authors may write `0x10` for value 16; the diagnostic
        // canonicalizes to the decimal numeric value so the rendered
        // candidate list lines up with the source variants' declared
        // numbers.
        let s = schema(
            "job.completed",
            vec![field(
                "status",
                SceType::Enum(EnumRef {
                    alias: "Result".to_string(),
                }),
            )],
        );
        let mut enums = BTreeMap::new();
        enums.insert(
            "Result".to_string(),
            enum_model_strict_with_variants("Result", SceType::Uint8, &[("ok", 0), ("error", 1)]),
        );
        // 0x05 = 5, undeclared and fits uint8.
        let err = run_with_enums(s, "_event.data.status === 0x05", enums)
            .expect_err("0x05 must be rejected by membership check");
        let msg = format!("{err}");
        assert!(msg.contains("integer literal 5"), "{msg}");
    }
}
