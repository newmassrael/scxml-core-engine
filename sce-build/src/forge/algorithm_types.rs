// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the names of an algorithm body are typed as: its parameters, its locals,
//! the fields of the records and the elements of the lists it reads, and the
//! storage its maps take.

use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::import_context::{
    bounded_collection_import, collect_bc_foreach_member_types, import_type_scope,
    record_import_alias, record_param_list_field, refuse_unheld_union, resolve_record,
    resolve_record_param, CalleeSlot, ForeachMembers, ImportContext, MemberAccessor, RecordField,
    RecordImport, RecordListElem,
};
use crate::forge::local_spelling::kotlin_case_ident;
use crate::forge::model::{AlgorithmModel, AlgorithmStmt, AlgorithmValueType, EntryType, SceType};

/// A record built whole from `fields`, one `<sce:set>` per field of
/// `alias`: the given fields in the schema's order (`declared`). A field the
/// schema does not declare, or one given twice, is refused on its `name`; a
/// declared field no `<sce:set>` gives is refused on the attribute that
/// names the record (`name_attr` of `element`, whose value is `record_name`).
///
/// The one reading of "built whole", for an algorithm's record local and a
/// `sce-static` statechart's record variable alike (SCE_FORGE.md §4.12, SCE
/// Accepted Subset §2.15).
pub fn order_record_fields<'f>(
    fields: &'f [crate::forge::model::RecordFieldInit],
    declared: &[&str],
    alias: &str,
    element: String,
    name_attr: &str,
    record_name: &str,
    name_spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
) -> Result<Vec<&'f crate::forge::model::RecordFieldInit>, ForgeError> {
    use crate::forge::error::ValidationError;
    use crate::forge::expression_site::WrittenAt;
    let field_refusal = |at: WrittenAt<'_>, value: &str, rule: String| -> ForgeError {
        at.place_reporting(
            ValidationError::AttributeRuleViolated {
                element: "<sce:set>".into(),
                attr: "name".into(),
                value: value.to_string(),
                rule,
            }
            .into(),
        )
    };
    let mut given: std::collections::HashMap<&str, &crate::forge::model::RecordFieldInit> =
        std::collections::HashMap::new();
    for f in fields {
        if !declared.contains(&f.name.as_str()) {
            return Err(field_refusal(
                WrittenAt::value(f.name_spelling.as_ref()),
                &f.name,
                format!("a field of {alias}: one of {}", declared.join(", ")),
            ));
        }
        if given.insert(f.name.as_str(), f).is_some() {
            return Err(field_refusal(
                WrittenAt::value(f.name_spelling.as_ref()),
                &f.name,
                format!("given once — `{}` is already given above", f.name),
            ));
        }
    }
    if let Some(missing) = declared.iter().find(|id| !given.contains_key(*id)) {
        return Err(WrittenAt::value(name_spelling).place_reporting(
            ValidationError::AttributeRuleViolated {
                element,
                attr: name_attr.into(),
                value: record_name.to_string(),
                rule: format!(
                    "a record built whole — every field of {alias} given by a \
                     <sce:set>, and `{missing}` is not"
                ),
            }
            .into(),
        ));
    }
    Ok(declared.iter().map(|id| given[id]).collect())
}

/// The value of the union whose unit's type is `union_type` in the case
/// `variant`, holding `record` (the case's record, built) or nothing for an
/// empty case, as the backend `lang` builds a case of its unit (docs/adr/0092,
/// section 7 item 3: built only whole): Rust's enum variant
/// ([`crate::forge::composed_lowering::rust::rust_case_ident`]) and Kotlin's class
/// nested in the sealed interface, or its `data object`
/// ([`kotlin_case_ident`]). Spelled with a binding in place of `record`, it is
/// the pattern a Rust `match` takes the case apart by. Go's is the call of the
/// constructor of the case its unit declares, `<Union><Case>(r)` or
/// `<Union><Case>()` ([`crate::forge::composed_lowering::go::go_case_ident`]),
/// which no `switch` takes apart, Swift's the case of the unit's enum
/// (lowerCamelCase), called with the record or named alone, Python's the call
/// of the class of the case, spelled alike
/// ([`crate::forge::composed_lowering::python::python_case_ident`]), and C11's the
/// spelling of the constructor the unit declares beside its typedef,
/// `<snake>_case_<case>(r)` or `<snake>_case_<case>()`
/// ([`crate::forge::composed_lowering::c11::c11_case_ident`]), which starts the
/// value where its place stands and is no expression of a value: a place takes
/// it where it stands ([`crate::forge::static_lowering::c11_union_case`]).
pub fn algorithm_union_case(
    lang: crate::language::Language,
    union_type: &str,
    variant: &str,
    record: Option<&str>,
) -> String {
    use crate::language::Language;
    let case = match lang {
        Language::Rust => format!(
            "{union_type}::{}",
            crate::forge::composed_lowering::rust_case_ident(variant)
        ),
        Language::Kotlin => format!("{union_type}.{}", kotlin_case_ident(variant)),
        // A constructor is called with nothing as with a record.
        Language::Go => {
            return format!(
                "{union_type}{}({})",
                crate::forge::composed_lowering::go_case_ident(variant),
                record.unwrap_or_default()
            )
        }
        // The union's struct of the case's alternative, nested in it, holding
        // the record or nothing, as a machine's union is built.
        Language::Cpp => {
            return format!(
                "{union_type}{{{union_type}::{}{{{}}}}}",
                crate::forge::composed_lowering::cpp_case_ident(variant),
                record.unwrap_or_default()
            )
        }
        // A case of the unit's enum, named as the unit declares it (lowerCamelCase, whatever
        // the tag's document is called); built by its constructor with the record or nothing.
        Language::Swift => format!(
            "{union_type}.{}",
            crate::forge::enum_naming::variant_ident(Language::Swift, "", variant)
        ),
        // The class of the case, named after the union's class (Python spells
        // no nesting a case is named by), called with the record or nothing, as
        // a machine's union is built.
        Language::Python => {
            return format!(
                "{union_type}{}({})",
                crate::forge::composed_lowering::python_case_ident(variant),
                record.unwrap_or_default()
            )
        }
        // The constructor of the case the union's unit declares beside its
        // typedef and the record after it, spelled `<snake>_case_<case>(r)` or
        // `<snake>_case_<case>()`, as a machine's union is built: a value a
        // place takes where it stands
        // ([`crate::forge::static_lowering::c11_union_case`]).
        Language::C11 => {
            return crate::forge::static_lowering::c11_union_case(
                None,
                union_type,
                &crate::forge::composed_lowering::c11_case_ident(variant),
                record,
            )
        }
    };
    match record {
        Some(record) => format!("{case}({record})"),
        None => case,
    }
}

/// Each statement of `block` and of every block it holds, a statement before
/// the ones its blocks hold, in the order the body states them.
pub fn each_algorithm_statement<'a>(
    block: &'a [AlgorithmStmt],
    visit: &mut dyn FnMut(&'a AlgorithmStmt),
) {
    use crate::forge::narrowing::Statement;
    for s in block {
        visit(s);
        for nested in s.blocks() {
            each_algorithm_statement(nested, visit);
        }
    }
}

/// The map and set locals of `m`, by name, each with its type.
pub fn map_locals(m: &AlgorithmModel) -> Vec<(&str, &AlgorithmValueType)> {
    m.body_bindings()
        .into_iter()
        .filter_map(|binding| match binding {
            crate::forge::model::AlgorithmBinding::Local { name, sce_type }
                if sce_type.map_key().is_some() =>
            {
                Some((name, sce_type))
            }
            _ => None,
        })
        .collect()
}

/// docs/adr/0108, D6 item 3: each `<sce:foreach>` of `m` over a map or a set
/// its body writes, which walks a copy of the map as it was when the loop
/// began, with the name of the map it walks, in the order the body states the
/// walks, an outer walk before the ones its body holds.
pub fn writing_map_walks(m: &AlgorithmModel) -> Vec<(&AlgorithmStmt, &str)> {
    let mut maps: Vec<&str> = m
        .signature
        .params
        .iter()
        .filter(|p| p.sce_type.map_key().is_some())
        .map(|p| p.name.as_str())
        .collect();
    maps.extend(map_locals(m).into_iter().map(|(name, _)| name));
    let mut walks = Vec::new();
    each_algorithm_statement(&m.body, &mut |s| {
        if let AlgorithmStmt::Foreach { source, body, .. } = s {
            let source = source.trim();
            if maps.contains(&source)
                && crate::forge::narrowing::Writes::of_block(body.as_slice()).reaches(source)
            {
                walks.push((s, source));
            }
        }
    });
    walks
}

/// The map local `m` returns, the one its first `<sce:return>` names, for an
/// algorithm that returns a map or a set (docs/adr/0108, D5): the map its body
/// builds in its caller's storage on a lane without a heap. `None` for one that
/// returns no map. That it is a map local, which every return names, is judged
/// before a lane asks ([`crate::forge::algorithm_judgement::judge_algorithm_body`]).
pub fn map_output(m: &AlgorithmModel) -> Option<&str> {
    m.signature.return_type.as_ref()?.map_key()?;
    let mut returned = None;
    each_algorithm_statement(&m.body, &mut |s| {
        if let AlgorithmStmt::Return { expr: Some(e), .. } = s {
            returned.get_or_insert(e.trim());
        }
    });
    returned
}

/// The storage `m`'s maps take from its caller on a lane without a heap
/// (docs/adr/0108, D4 "Storage" and D6 item 3,
/// [`crate::forge::type_ctx::MapStorage`]): its map
/// locals, the one it returns aside, and the copy each writing walk walks, held
/// with the locals where it walks one of them and handed by the caller where it
/// walks a map the caller lends or takes back. Where `calls_seeded`, it calls an
/// algorithm that takes its caller's seed, whose own maps the struct of its
/// locals holds too (`forge::generator::C11AlgorithmMaps`).
pub(crate) fn algorithm_map_storage(
    m: &AlgorithmModel,
    calls_seeded: bool,
) -> crate::forge::type_ctx::MapStorage {
    use crate::forge::type_ctx::{MapCopy, MapStorage};
    let output = map_output(m);
    let own = map_locals(m)
        .into_iter()
        .any(|(name, _)| Some(name) != output);
    let mut storage = MapStorage {
        locals: own || calls_seeded,
        copies: Vec::new(),
    };
    for (_, source) in writing_map_walks(m) {
        if Some(source) == output {
            storage.copies.push(MapCopy::Returned);
        } else if let Some(index) = m.signature.params.iter().position(|p| p.name == source) {
            storage.copies.push(MapCopy::Lent(index));
        }
    }
    storage
}

/// Every record local of `body` — `(name, alias, type spelling)` — nested
/// bodies included. The names are also in `AlgorithmModel::body_bindings`;
/// this walk adds where each type is written, which a refusal of the record
/// type is placed at.
pub fn record_locals(
    body: &[AlgorithmStmt],
) -> Vec<(
    &str,
    &str,
    Option<&crate::attribute_spelling::AttributeSpelling>,
)> {
    let mut out = Vec::new();
    fn walk<'b>(
        stmts: &'b [AlgorithmStmt],
        out: &mut Vec<(
            &'b str,
            &'b str,
            Option<&'b crate::attribute_spelling::AttributeSpelling>,
        )>,
    ) {
        for s in stmts {
            match s {
                AlgorithmStmt::RecordVar {
                    name,
                    alias,
                    type_spelling,
                    ..
                }
                | AlgorithmStmt::RecordFromCall {
                    name,
                    alias,
                    type_spelling,
                    ..
                } => out.push((name, alias, type_spelling.as_ref())),
                AlgorithmStmt::If {
                    then_body,
                    else_body,
                    ..
                } => {
                    walk(then_body, out);
                    if let Some(eb) = else_body {
                        walk(eb, out);
                    }
                }
                AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                    walk(body, out)
                }
                AlgorithmStmt::Var { .. }
                | AlgorithmStmt::UnionVar { .. }
                | AlgorithmStmt::UnionCopied { .. }
                | AlgorithmStmt::Assign { .. }
                | AlgorithmStmt::Append { .. }
                | AlgorithmStmt::Put { .. }
                | AlgorithmStmt::Remove { .. }
                | AlgorithmStmt::Clear { .. }
                | AlgorithmStmt::Return { .. }
                | AlgorithmStmt::Call { .. }
                | AlgorithmStmt::Require { .. }
                | AlgorithmStmt::Graph(_)
                | AlgorithmStmt::GraphSearch(_)
                // docs/adr/0209, D2: no lane meets a static statement.
                | AlgorithmStmt::Static(_) => {}
            }
        }
    }
    walk(body, &mut out);
    out
}

/// Every `optional<record:<alias>>` local of `body` — the name and the alias —
/// at any depth (docs/adr/0055, step 9). A local of this type starts absent and
/// is a statement of its own kind ([`crate::forge::model::AlgorithmStmt::Var`]), whose type
/// [`record_locals`] does not read.
fn optional_record_locals(body: &[AlgorithmStmt]) -> Vec<(&str, &str)> {
    optional_locals(body)
        .into_iter()
        .filter_map(|(name, elem)| Some((name, elem.record_alias()?)))
        .collect()
}

/// Every local of `body` that holds a value that may be absent — its name and the
/// element it holds one of — at any depth (docs/adr/0055).
pub fn optional_locals(body: &[AlgorithmStmt]) -> Vec<(&str, &AlgorithmValueType)> {
    fn walk<'b>(stmts: &'b [AlgorithmStmt], out: &mut Vec<(&'b str, &'b AlgorithmValueType)>) {
        for s in stmts {
            match s {
                AlgorithmStmt::Var { name, sce_type, .. } => {
                    if let Some(elem) = sce_type.optional_elem() {
                        out.push((name.as_str(), elem));
                    }
                }
                AlgorithmStmt::If {
                    then_body,
                    else_body,
                    ..
                } => {
                    walk(then_body, out);
                    if let Some(eb) = else_body {
                        walk(eb, out);
                    }
                }
                AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                    walk(body, out)
                }
                AlgorithmStmt::RecordVar { .. }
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
                | AlgorithmStmt::Require { .. }
                | AlgorithmStmt::Graph(_)
                | AlgorithmStmt::GraphSearch(_)
                // docs/adr/0209, D2: no lane meets a static statement.
                | AlgorithmStmt::Static(_) => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(body, &mut out);
    out
}

/// A list of records an algorithm's body reads an element of at an index by a
/// field, `xs[i].f` (SCE_FORGE.md §4.12): a list parameter's or a list local's.
pub struct IndexedList<'a> {
    /// The list's name in the body.
    pub name: String,
    /// The alias of the schema of its element.
    pub alias: String,
    /// The place of its element, `<list>[]`: a record of [`Self::alias`],
    /// whose fields a read at an index is typed and bounded by.
    pub element: String,
    /// The record its element is.
    pub record: &'a RecordImport,
}

/// Every name an algorithm body's expressions are typed against, and its
/// type — what [`AlgorithmTypes::type_ctx`] assembles into the one
/// [`TypeCtx`](crate::forge::types::TypeCtx) the renderer lowers with and the
/// integer arithmetic contract judges with (SCE_FORGE.md §3.4.1), so the two
/// cannot type a name differently. Nothing here depends on the language:
/// what a backend spells differently (a record member's identifier) is
/// derived from [`AlgorithmTypes::records`] where it is rendered.
pub struct AlgorithmTypes<'a> {
    /// Parameters, locals and byte foreach items, each a scalar.
    pub env: Vec<(String, SceType)>,
    /// Every parameter and local of `decimal(P, S)` (docs/adr/0162), with its
    /// type: a value as a number of [`Self::env`] is, of a type every number an
    /// expression meets it with is held to.
    decimals: Vec<(String, crate::forge::value_type::DecimalType)>,
    /// Every parameter and local of `optional<T>` (docs/adr/0055), with the
    /// element it holds when present: read by `x !== null`, `x.value` where a
    /// test proves it present and `x ?? d`, and written whole.
    optionals: Vec<(String, crate::forge::types::OptionalElem)>,
    /// The enum a parameter or local that is `optional<enum:…>` holds when it is
    /// present, by the path its present value is read at (`given.value`): the
    /// path, and not the optional value, is a value of the enum (docs/adr/0055).
    optional_enums: Vec<(String, String)>,
    /// Every `list<T>` parameter and its element type: read by `xs[i]`,
    /// `len(xs)` and `<sce:foreach in="xs">`, never written.
    list_params: Vec<(String, AlgorithmValueType)>,
    /// Every list the body holds — a list parameter, a list local and the list
    /// field of a record parameter — by its place, with the type of its element
    /// and its bound ([`crate::forge::types::TypeCtx::held_lists`]).
    list_elems: Vec<(String, crate::forge::types::HeldList)>,
    /// Every list field of a record parameter (docs/adr/0086, section 7.3): its
    /// place (`order.lines`), the place of its element (`order.lines[]`) and
    /// the element, read as a list parameter's is.
    record_lists: Vec<(String, String, AlgorithmValueType)>,
    /// Every `list<T>` local of a scalar element — a buffer the body builds
    /// by `<sce:append>` and may read back by `len(xs)` and `xs[i]`, e.g. a
    /// breadth-first walk's queue (SCE_FORGE.md §4.12) — with its element.
    list_buffers: Vec<(String, SceType)>,
    /// Every `list<record:…>` local — a buffer read back by `len(xs)`, a
    /// `<sce:foreach>` item and a field of its element at an index
    /// ([`Self::indexed_lists`], SCE_FORGE.md §4.12, v2) — with its element.
    record_list_buffers: Vec<(String, AlgorithmValueType)>,
    /// Every list parameter and list local of records, by name, with the record
    /// its element is: a list whose element is read at an index by a field,
    /// `xs[i].f` (SCE_FORGE.md §4.12). Each field is registered among
    /// [`Self::record_members`] under `<list>[].<field>`, and a text among
    /// [`Self::text_members`], as a loop item's are, so the field is typed,
    /// judged and spelled as the same field of a record the body names.
    pub indexed_lists: Vec<IndexedList<'a>>,
    /// Every `bytes` local — the one output buffer a byte-buffer-build body
    /// builds, read back by `len(out)` and `out[i]` (SCE_FORGE.md §4.12).
    bytes_buffers: Vec<String>,
    /// Every text buffer — the one output a body that builds its text in a
    /// buffer builds, read back by `len(out)` alone (docs/adr/0184, D3).
    pub text_buffers: Vec<String>,
    /// Foreach items over a bounded collection, and whether their element
    /// schema was threaded (closed) or not (open).
    record_items: Vec<(&'a str, crate::forge::types::RecordShape)>,
    /// Each foreach item over a bounded collection whose element the import
    /// carries, by name, with the alias of the collection: a place of the
    /// element's record, which [`AlgorithmTypes::held_scope`] holds under
    /// that alias ([`crate::forge::import_context::CollectionElement::record`]).
    element_items: Vec<(&'a str, &'a str)>,
    /// Every `record:<alias>` parameter and local — its name, the alias, and
    /// the event-schema import that types it (SCE_FORGE.md §4.12).
    pub records: Vec<(&'a str, &'a str, &'a RecordImport)>,
    /// Every `optional<record:<alias>>` parameter and local — its name, the
    /// alias, and the event-schema import that types it (docs/adr/0055, step 9).
    /// The fields of its present value are read as `<name>.value.<field>`, and
    /// the body holds it whole, by name, never as a record of its own.
    pub optional_records: Vec<(&'a str, &'a str, &'a RecordImport)>,
    /// `"<name>.value"` of each optional record: the closed record
    /// [`AlgorithmTypes::type_ctx`] declares its present value's fields under.
    optional_record_values: Vec<String>,
    /// The foreach items over a list of records: a record the body reads
    /// through a borrow of the caller's element and does not own, which a
    /// backend that holds a text-bearing record by clone rather than by copy
    /// must clone before it stores or returns one. A parameter that holds the
    /// value of a codec is one too: it is lent by reference
    /// (`forge::generator::record_param_type`), and returned as a clone of what it lends.
    pub borrowed_records: std::collections::HashSet<String>,
    /// The decode and the encode of each codec the algorithm imports whose
    /// value the backend holds, as the functions [`AlgorithmTypes::type_ctx`]
    /// registers under `<alias>.decode` and `<alias>.encode`
    /// ([`crate::forge::codec_call::signatures`], docs/adr/0205).
    codec_calls: Vec<(String, crate::forge::types::FuncSig)>,
    /// Every parameter and local that holds a regular expression supplied at
    /// run time (docs/adr/0149, D3, [`crate::forge::types::TypeCtx::regexps`]),
    /// beside the text or the optional value it is read as.
    pub regexps: Vec<(String, crate::forge::regexp_value::RegexpName)>,
    /// Every place of the body but a parameter that holds a text, or an
    /// optional text or byte string, whole, by its path, with the bound its type
    /// states: a local but a text buffer, which each value stored in it is held
    /// to ([`crate::forge::int_ranges::HeldStores`]), and an element of a
    /// parameter's list of texts, read at an index or by a walk, which the
    /// argument holds. It is what a value read from the place is bounded by and
    /// a call it is lent to is held to, as a parameter that states its bound is
    /// ([`crate::forge::types::TypeCtx::stated_lengths`], docs/adr/0192, D3).
    pub text_bounds: Vec<(String, crate::forge::value_type::Bound)>,
    /// `"<name>.<field>"` for a collection element's fields.
    pub members: Vec<(String, SceType)>,
    /// Each field of a collection element the backend prints from its plan,
    /// which C++ and Go read through the element's accessor and Kotlin out of
    /// the value class a byte string or a text is held in (docs/adr/0081 step
    /// 4).
    pub member_accessors: Vec<MemberAccessor>,
    /// `"<name>.<field>"` for a record's fields, each typed as its schema
    /// declares it — a scalar, or an optional scalar (docs/adr/0055).
    pub record_members: Vec<(String, EntryType)>,
    /// `"<name>.<field>"` for each `string` field of a record: the members
    /// whose text lives in a buffer of the schema's bound
    /// ([`crate::forge::types::TypeCtx::record_text`]).
    text_members: Vec<String>,
    /// A collection element's `"<item>.<field>"` and its length sibling.
    member_lens: Vec<(String, String)>,
    /// The bounds the algorithm names (`sce:limit`): its locals' capacities, its
    /// return's `returns-max-size` and its records' text fields, each with the
    /// number the build resolved it to — what `_x.limits.<name>` reads
    /// (docs/adr/0050).
    pub limits: Vec<(String, crate::forge::type_ctx::BuildLimit)>,
    /// Every parameter and local of `union:<alias>` (docs/adr/0092, Landing
    /// order step 5), by name, with its union's alias: a place of the one value
    /// type, read through its tag and the fields of the cases a test of the tag
    /// leaves it in ([`crate::forge::value_path`]).
    pub unions: Vec<(&'a str, &'a str)>,
    /// Every parameter and local of a map or a set (docs/adr/0108, D5), and
    /// every item and key of a `<sce:foreach>` over one that is no number, bool
    /// or value of an enum, by name, with the type its place holds: what
    /// `len`, `has` and `m[k]` read and what a field of a record key or value
    /// is read through ([`crate::forge::value_path`]), as a statechart's map
    /// variable and its loop's item are.
    pub(crate) map_places: Vec<(String, crate::forge::value_type::ValueType)>,
    /// The scope the algorithm's imports name enums, records and unions in
    /// ([`import_type_scope`]): what a union place is walked in.
    pub scope: crate::forge::value_type::TypeScope,
    /// [`AlgorithmTypes::scope`] with the element of each collection a
    /// foreach walks held as a record under the collection's alias
    /// ([`AlgorithmTypes::element_items`]): what a field of a record the body
    /// holds is read in, an item's among them. `None` where no item walks a
    /// collection, and the records the body holds are read in the scope
    /// itself. An import's alias names one import, and a collection is no
    /// record, so no record of the scope is named by it.
    held_scope: Option<crate::forge::value_type::TypeScope>,
}

/// The place an algorithm's map or set slot of `ty` is read as
/// (docs/adr/0108, D5): its type with every bound inside it, its outermost the
/// one it states, or, for a parameter, which views its argument's and states
/// none, the most any map holds — what no read of it consults. `None` for a
/// type no place holds.
pub fn algorithm_map_place(ty: &AlgorithmValueType) -> Option<crate::forge::value_type::ValueType> {
    let held = if ty.stated_outer_bound().is_some() {
        ty.clone()
    } else {
        ty.clone()
            .with_outer_bound(crate::forge::value_type::Bound::of(u32::MAX))
            .ok()?
    };
    held.bounded().ok()
}

/// Each bound the locals of `body` name (`sce:limit` beside a `capacity`), with the
/// number the build resolved it to, at any depth.
fn body_limits(body: &[AlgorithmStmt]) -> Vec<(&str, u32)> {
    fn walk<'b>(stmts: &'b [AlgorithmStmt], out: &mut Vec<(&'b str, u32)>) {
        for s in stmts {
            match s {
                AlgorithmStmt::Var { sce_type, .. } => {
                    if let Some(crate::forge::value_type::Bound {
                        max,
                        limit: Some(name),
                        ..
                    }) = sce_type.stated_outer_bound()
                    {
                        out.push((name.as_str(), *max));
                    }
                }
                AlgorithmStmt::If {
                    then_body,
                    else_body,
                    ..
                } => {
                    walk(then_body, out);
                    if let Some(eb) = else_body {
                        walk(eb, out);
                    }
                }
                AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                    walk(body, out)
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(body, &mut out);
    out
}

impl<'a> AlgorithmTypes<'a> {
    /// Collect the names of `m` and their types, resolving each record
    /// through `imports`.
    ///
    /// ⚠ No duplicate check here. `forge::namespace::check` owns it and runs
    /// before any backend renders: a name declared twice is the DOCUMENT's
    /// fault. This renderer used to refuse a duplicate parameter itself, as
    /// `generate/invalid-config` — a rendering-stage code, so `check` filed
    /// it as six backend gaps and exited 0 (measured 2026-09-21).
    pub fn collect(
        m: &'a AlgorithmModel,
        imports: &'a [ImportContext],
    ) -> Result<Self, ForgeError> {
        use crate::forge::types::RecordShape;
        // A scalar parameter is a value; a `list<T>` one is a read-only
        // collection, typed below as a list of its element. A record one is
        // registered with its fields from the record bindings.
        let mut env: Vec<(String, SceType)> = m
            .signature
            .params
            .iter()
            .filter_map(|p| p.sce_type.scalar().map(|t| (p.name.clone(), t.clone())))
            .collect();
        let mut decimals: Vec<(String, crate::forge::value_type::DecimalType)> = m
            .signature
            .params
            .iter()
            .filter_map(|p| p.sce_type.decimal().map(|ty| (p.name.clone(), ty)))
            .collect();
        let list_params: Vec<(String, AlgorithmValueType)> = m
            .signature
            .params
            .iter()
            .filter_map(|p| p.sce_type.list_elem().map(|t| (p.name.clone(), t.clone())))
            .collect();
        // Each list the body holds, by its place, with the type of its
        // element and its bound: what a list lent to another algorithm's list
        // parameter is held to, the element and the bound that parameter states
        // ([`crate::forge::types::TypeCtx::held_lists`]). A list parameter
        // holds the bound it states (docs/adr/0169, D2.4).
        let held_elem = |ty: &AlgorithmValueType| ty.list_elem()?.clone().bounded().ok();
        let mut list_elems: Vec<(String, crate::forge::types::HeldList)> = m
            .signature
            .params
            .iter()
            .filter_map(|p| {
                let held = crate::forge::types::HeldList {
                    elem: held_elem(&p.sce_type)?,
                    max: p.bound.clone(),
                };
                Some((p.name.clone(), held))
            })
            .collect();
        // An optional parameter is a value that may be absent, read as one.
        let mut optionals: Vec<(String, crate::forge::types::OptionalElem)> = m
            .signature
            .params
            .iter()
            .filter_map(|p| {
                p.sce_type.optional_elem().map(|elem| {
                    (
                        p.name.clone(),
                        crate::forge::types::OptionalElem::of_value(elem),
                    )
                })
            })
            .collect();
        let mut optional_enums: Vec<(String, String)> = m
            .signature
            .params
            .iter()
            .filter_map(|p| {
                let SceType::Enum(reference) = p.sce_type.optional_elem()?.scalar()? else {
                    return None;
                };
                Some((
                    crate::forge::static_enum::present_value_path(&p.name),
                    reference.alias.clone(),
                ))
            })
            .collect();
        // An item over a list of records is a record, named by the item and
        // typed by its schema below, as a record parameter is.
        let mut record_list_items: Vec<(&str, &str, String)> = Vec::new();
        // An item over a bounded collection is an element — a record whose
        // fields `members` below registers from the element the collection
        // import carries (`ImportContext::bc_element`). Only then are its
        // members known: a collection whose element document was not read
        // leaves the item an open record, on every route alike.
        //
        // ⚠ This used to type EVERY foreach item a byte. Nothing read the slot
        // for a collection item, so nothing noticed until a value's members
        // were checked: `entry.pattern` then read as a member of a `uint8`
        // wherever the element schema is not threaded (measured 2026-09-21).
        let mut record_items: Vec<(&str, RecordShape)> = Vec::new();
        let mut element_items: Vec<(&str, &str)> = Vec::new();
        let mut list_buffers: Vec<(String, SceType)> = Vec::new();
        let mut record_list_buffers: Vec<(String, AlgorithmValueType)> = Vec::new();
        let mut bytes_buffers: Vec<String> = Vec::new();
        let mut text_buffers: Vec<String> = Vec::new();
        // A bound of bound parameters has no number before its instance, whose
        // body is the one judged.
        let numbered = |ty: &AlgorithmValueType| {
            ty.whole_value_bound()
                .filter(|bound| bound.expr.is_none())
                .cloned()
        };
        // Each element of a list of texts, which a parameter alone holds.
        let mut text_bounds: Vec<(String, crate::forge::value_type::Bound)> = m
            .signature
            .params
            .iter()
            .filter_map(|p| {
                let element = format!("{}{}", p.name, crate::forge::value_path::ELEMENT);
                Some((element, numbered(p.sce_type.list_elem()?)?))
            })
            .collect();
        let declared_text_buffers = m.text_buffers();
        let bindings = m.body_bindings();
        let regexp = |name: &str, ty: &AlgorithmValueType, max| {
            crate::forge::regexp_value::RegexpName::of(ty, max).map(|held| (name.to_string(), held))
        };
        let regexps: Vec<(String, crate::forge::regexp_value::RegexpName)> = m
            .signature
            .params
            .iter()
            .filter_map(|p| regexp(&p.name, &p.sce_type, p.bound.as_ref()))
            .chain(bindings.iter().filter_map(|binding| match binding {
                crate::forge::model::AlgorithmBinding::Local { name, sce_type } => {
                    regexp(name, sce_type, None)
                }
                crate::forge::model::AlgorithmBinding::ForeachItem { .. }
                | crate::forge::model::AlgorithmBinding::ForeachKey { .. }
                | crate::forge::model::AlgorithmBinding::RecordLocal { .. }
                | crate::forge::model::AlgorithmBinding::UnionLocal { .. } => None,
            }))
            .collect();
        // The element of every list local, which a foreach over that buffer
        // takes its item from as one over a list parameter does.
        let buffer_elems: std::collections::HashMap<&str, &AlgorithmValueType> = bindings
            .iter()
            .filter_map(|binding| match *binding {
                crate::forge::model::AlgorithmBinding::Local { name, sce_type } => {
                    sce_type.list_elem().map(|elem| (name, elem))
                }
                crate::forge::model::AlgorithmBinding::ForeachItem { .. }
                | crate::forge::model::AlgorithmBinding::ForeachKey { .. }
                | crate::forge::model::AlgorithmBinding::RecordLocal { .. }
                | crate::forge::model::AlgorithmBinding::UnionLocal { .. } => None,
            })
            .collect();
        // docs/adr/0108, D5: each parameter and local of a map or a set, by
        // name, a place of its type ([`algorithm_map_place`]); what a walk over
        // one binds is typed from it below.
        let map_slots: Vec<(&str, &AlgorithmValueType)> = m
            .signature
            .params
            .iter()
            .map(|p| (p.name.as_str(), &p.sce_type))
            .chain(bindings.iter().filter_map(|binding| match *binding {
                crate::forge::model::AlgorithmBinding::Local { name, sce_type } => {
                    Some((name, sce_type))
                }
                _ => None,
            }))
            .filter(|(_, ty)| ty.map_key().is_some())
            .collect();
        let map_slot = |source: &str| {
            map_slots
                .iter()
                .find(|(slot, _)| *slot == source.trim())
                .map(|&(_, ty)| ty)
        };
        let mut map_places: Vec<(String, crate::forge::value_type::ValueType)> = map_slots
            .iter()
            .filter_map(|&(name, ty)| Some((name.to_string(), algorithm_map_place(ty)?)))
            .collect();
        for binding in bindings {
            let ty = match binding {
                // A `list<T>` local is a buffer: it is appended to and returned
                // by name, and read back by `len(xs)` and a foreach over it —
                // typed below as a list buffer, never an operand as a whole. A
                // scalar element is read back by `xs[i]` too; a record element
                // only through the item of a foreach (SCE_FORGE.md §4.12, v2).
                // A `bytes` local is a buffer too, held in the algorithm's own
                // storage and not a `bytes` value.
                crate::forge::model::AlgorithmBinding::Local { name, sce_type } => {
                    if !declared_text_buffers.contains(&name) {
                        text_bounds
                            .extend(numbered(sce_type).map(|bound| (name.to_string(), bound)));
                    }
                    match sce_type.scalar() {
                        Some(SceType::Bytes) => {
                            bytes_buffers.push(name.to_string());
                            continue;
                        }
                        // A text buffer is the algorithm's own storage, no text
                        // value (docs/adr/0184, D3).
                        Some(SceType::String) if declared_text_buffers.contains(&name) => {
                            text_buffers.push(name.to_string());
                            continue;
                        }
                        Some(t) => t.clone(),
                        None => {
                            decimals.extend(sce_type.decimal().map(|ty| (name.to_string(), ty)));
                            if let Some(elem) = held_elem(sce_type) {
                                let held = crate::forge::types::HeldList {
                                    elem,
                                    max: sce_type.stated_outer_bound().cloned(),
                                };
                                list_elems.push((name.to_string(), held));
                            }
                            match sce_type.list_elem() {
                                Some(AlgorithmValueType::Scalar(elem)) => {
                                    list_buffers.push((name.to_string(), elem.clone()));
                                }
                                // A union element is held as a record element
                                // is: walked by a `<sce:foreach>`, and read at an
                                // index only whole, by a union local copied
                                // from it (docs/adr/0099, section 5.2).
                                Some(
                                    elem @ (AlgorithmValueType::Record { .. }
                                    | AlgorithmValueType::Union { .. }),
                                ) => {
                                    record_list_buffers.push((name.to_string(), elem.clone()));
                                }
                                _ => {}
                            }
                            // An optional local is read as an optional
                            // parameter is.
                            if let Some(elem) = sce_type.optional_elem() {
                                optionals.push((
                                    name.to_string(),
                                    crate::forge::types::OptionalElem::of_value(elem),
                                ));
                                if let Some(SceType::Enum(reference)) = elem.scalar() {
                                    optional_enums.push((
                                        crate::forge::static_enum::present_value_path(name),
                                        reference.alias.clone(),
                                    ));
                                }
                            }
                            continue;
                        }
                    }
                }
                // An item and a key of a walk over a map or a set
                // (docs/adr/0108, D5): a map's item is each value and its key
                // each key, a set's item each key. A number, a bool or a value
                // of an enum is typed as a local of that type; any other part,
                // a record or a text, is a place read as the map holds it.
                crate::forge::model::AlgorithmBinding::ForeachItem { name, source }
                | crate::forge::model::AlgorithmBinding::ForeachKey { name, source }
                    if map_slot(source).is_some() =>
                {
                    let keyed = matches!(
                        binding,
                        crate::forge::model::AlgorithmBinding::ForeachKey { .. }
                    );
                    let part = match map_slot(source) {
                        Some(AlgorithmValueType::Map { value, .. }) if !keyed => Some(&**value),
                        Some(map) => map.map_key(),
                        None => None,
                    };
                    match part {
                        Some(AlgorithmValueType::Scalar(t)) if !matches!(t, SceType::Bytes) => {
                            t.clone()
                        }
                        Some(part) => {
                            if let Ok(place) = part.clone().bounded() {
                                map_places.push((name.to_string(), place));
                            }
                            continue;
                        }
                        None => continue,
                    }
                }
                crate::forge::model::AlgorithmBinding::ForeachItem { name, source } => {
                    if let Some(imp) = bounded_collection_import(imports, source) {
                        let shape = if imp.bc_element.is_some() {
                            element_items.push((name, imp.alias.as_str()));
                            RecordShape::Closed
                        } else {
                            RecordShape::Open
                        };
                        record_items.push((name, shape));
                        continue;
                    }
                    // An item over the list field of a record parameter is an
                    // element of it (docs/adr/0086, section 7.3): a number or a
                    // `bool`, or a record of the algorithm's own import of the
                    // element's schema, typed below as a list parameter's record
                    // item is. An element of a schema the algorithm does not
                    // import is refused at the parameter, with the record.
                    if let Some(field) = record_param_list_field(m, imports, source) {
                        match &field.elem {
                            RecordListElem::Scalar(elem) => {
                                env.push((name.to_string(), elem.clone()));
                            }
                            RecordListElem::Record(id) => {
                                if let Some(alias) = record_import_alias(imports, *id) {
                                    record_list_items.push((
                                        name,
                                        alias,
                                        format!("<sce:foreach item=\"{name}\" in=\"{source}\">"),
                                    ));
                                }
                            }
                        }
                        continue;
                    }
                    // An item over a `list<T>` parameter or list buffer is an
                    // element; over `bytes`, a byte.
                    let elem = m
                        .signature
                        .params
                        .iter()
                        .find(|p| p.name == *source)
                        .and_then(|p| p.sce_type.list_elem())
                        .or_else(|| buffer_elems.get(source.trim()).copied());
                    match elem {
                        Some(AlgorithmValueType::Scalar(elem)) => elem.clone(),
                        // An item over a list of texts, which a parameter alone
                        // holds, is a text of the element's bound, read as a
                        // `string` parameter is (docs/adr/0223, D6).
                        Some(
                            text @ (AlgorithmValueType::Text { .. }
                            | AlgorithmValueType::Regexp { .. }),
                        ) => {
                            text_bounds
                                .extend(numbered(text).map(|bound| (name.to_string(), bound)));
                            SceType::String
                        }
                        Some(AlgorithmValueType::Record { alias }) => {
                            record_list_items.push((
                                name,
                                alias.as_str(),
                                format!("<sce:foreach item=\"{name}\" in=\"{source}\">"),
                            ));
                            continue;
                        }
                        // An item over a list of unions is a place of the one
                        // value type, registered as a union parameter is
                        // ([`crate::forge::model::algorithm_unions`]). A list of
                        // another element is a composition the list's own
                        // spelling refuses by name ([`ListSpelling::new`]); its
                        // item is typed by nothing.
                        Some(_) => continue,
                        None => SceType::Uint8,
                    }
                }
                // Registered with its fields from the record bindings below.
                crate::forge::model::AlgorithmBinding::RecordLocal { .. } => continue,
                // A place of the one value type, registered as the union
                // parameters are ([`AlgorithmTypes::type_ctx`]).
                crate::forge::model::AlgorithmBinding::UnionLocal { .. } => continue,
                // A key bound over anything but a map is refused where the
                // document is read; it is typed by nothing.
                crate::forge::model::AlgorithmBinding::ForeachKey { .. } => continue,
            };
            env.push((binding.name().to_string(), ty));
        }

        // RFC c7-wildcard W-project: register element fields of every
        // `<sce:foreach item in="<bc>">` as `"<item>.<field>"` so
        // `infer_types` types `entry.pattern` (Str) / `entry.callback_id`
        // (uint32), from the element each collection import carries. Empty for
        // a collection whose element document was not read — the byte-view
        // projection then does not fire and args fall through verbatim.
        // `member_lens` carries each field's C11 length sibling from the codec
        // SSOT rather than a `<field>_len` guess (borrowed-view projection
        // fix).
        let mut foreach_members = ForeachMembers::default();
        collect_bc_foreach_member_types(&m.body, imports, &mut foreach_members);
        let ForeachMembers {
            types: members,
            lens: member_lens,
            accessors: member_accessors,
        } = foreach_members;

        // SCE_FORGE.md §4.12 records: every `record:<alias>` parameter and
        // local is a closed record whose members are the schema's fields,
        // typed as the schema types them — registered the way a collection
        // element's are.
        let mut borrowed_records: std::collections::HashSet<String> = record_list_items
            .iter()
            .map(|(name, _, _)| (*name).to_string())
            .collect();
        // A parameter is the one place a record whose schema holds a list
        // stands ([`resolve_record_param`]).
        let bindings = m
            .signature
            .params
            .iter()
            .filter_map(|p| {
                p.sce_type.record_alias().map(|alias| {
                    (
                        p.name.as_str(),
                        alias,
                        p.type_spelling.as_ref(),
                        format!("<sce:param name=\"{}\">", p.name),
                        true,
                    )
                })
            })
            .chain(
                record_locals(&m.body)
                    .into_iter()
                    .map(|(name, alias, spelling)| {
                        (
                            name,
                            alias,
                            spelling,
                            format!("<sce:var name=\"{name}\">"),
                            false,
                        )
                    }),
            )
            .chain(
                record_list_items
                    .into_iter()
                    .map(|(name, alias, element)| (name, alias, None, element, false)),
            )
            .collect::<Vec<_>>();
        let mut records = Vec::new();
        let mut text_members = Vec::new();
        let mut record_members = Vec::new();
        let mut record_lists = Vec::new();
        for (name, alias, spelling, element, param) in &bindings {
            let record = if *param {
                resolve_record_param(imports, alias, *spelling, element)?
            } else {
                resolve_record(imports, alias, *spelling, element)?
            };
            // Each list field is a list the body reads by `len` and a
            // `<sce:foreach>`, a list of numbers or `bool`s by an index too, and
            // lends whole to another algorithm's list parameter, as a list
            // parameter of its element (docs/adr/0086, section 7.3). A record
            // element is read as a record of the algorithm's own import of its
            // schema, so a schema it does not import is refused here, at the
            // parameter.
            for field in &record.lists {
                let path = format!("{name}.{}", field.id);
                let elem = match &field.elem {
                    RecordListElem::Scalar(elem) => AlgorithmValueType::Scalar(elem.clone()),
                    RecordListElem::Record(id) => AlgorithmValueType::Record {
                        alias: record_import_alias(imports, *id)
                            .ok_or_else(|| {
                                crate::forge::expression_site::WrittenAt::value(*spelling)
                                    .place_reporting(
                                        GenerateError::unsupported(format!(
                                            "{element}: the field `{}` of `record:{alias}` \
                                             holds {}, a list of records of the event-schema \
                                             `{}`, which the algorithm does not import (an \
                                             algorithm reads a record of a schema it imports \
                                             with <sce:import kind=\"event-schema\">)",
                                            field.id,
                                            field.ty,
                                            id.schema_name()
                                        ))
                                        .into(),
                                    )
                            })?
                            .to_string(),
                    },
                };
                if let Ok(held) = elem.clone().bounded() {
                    let held = crate::forge::types::HeldList {
                        elem: held,
                        max: field.ty.outermost_bound().map(|(bound, _)| bound.clone()),
                    };
                    list_elems.push((path.clone(), held));
                }
                record_lists.push((
                    path.clone(),
                    format!("{path}{}", crate::forge::value_path::ELEMENT),
                    elem,
                ));
            }
            for field in &record.fields {
                let path = format!("{name}.{}", field.id);
                if matches!(field.ty, EntryType::Scalar(SceType::String)) {
                    text_members.push(path.clone());
                }
                record_members.push((path, field.ty.clone()));
            }
            // The value of a codec is lent to a parameter by reference
            // ([`record_param_type`], docs/adr/0205, D1), so the body does not
            // own what the parameter names.
            if *param && record.codec_value {
                borrowed_records.insert((*name).to_string());
            }
            records.push((*name, *alias, record));
        }
        // docs/adr/0055, step 9: every `optional<record:<alias>>` parameter and
        // local holds the record its schema describes when it is present. Its
        // fields are the members of `<name>.value`, typed as the schema types
        // them, and read only where a test proves it present.
        let optional_bindings = m
            .signature
            .params
            .iter()
            .filter_map(|p| {
                p.sce_type
                    .optional_elem()
                    .and_then(AlgorithmValueType::record_alias)
                    .map(|alias| {
                        (
                            p.name.as_str(),
                            alias,
                            p.type_spelling.as_ref(),
                            format!("<sce:param name=\"{}\">", p.name),
                        )
                    })
            })
            .chain(
                optional_record_locals(&m.body)
                    .into_iter()
                    .map(|(name, alias)| (name, alias, None, format!("<sce:var name=\"{name}\">"))),
            )
            .collect::<Vec<_>>();
        let mut optional_records = Vec::new();
        let mut optional_record_values = Vec::new();
        for (name, alias, spelling, element) in &optional_bindings {
            let record = resolve_record(imports, alias, *spelling, element)?;
            for field in &record.fields {
                let path = format!("{name}.value.{}", field.id);
                if matches!(field.ty, EntryType::Scalar(SceType::String)) {
                    text_members.push(path.clone());
                }
                record_members.push((path, field.ty.clone()));
            }
            optional_record_values.push(format!("{name}.value"));
            optional_records.push((*name, *alias, record));
        }
        let limits =
            crate::forge::type_ctx::named_limits(
                body_limits(&m.body)
                    .into_iter()
                    .chain(
                        m.signature
                            .returns_limit()
                            .zip(m.signature.returns_max_size()),
                    )
                    .chain(records.iter().chain(optional_records.iter()).flat_map(
                        |(_, _, record)| {
                            record
                                .fields
                                .iter()
                                .filter_map(|f| Some((f.limit.as_deref()?, f.max_size?)))
                        },
                    )),
            );
        // docs/adr/0092, Landing order step 5: a parameter, a local and the
        // return of `union:<alias>`, each a union every case of which holds a
        // record an algorithm holds.
        let scope = import_type_scope(imports);
        let unions = m.unions();
        let returned_unions = m
            .signature
            .return_type
            .as_ref()
            .map(AlgorithmValueType::union_aliases)
            .unwrap_or_default();
        let union_lists = m.union_lists();
        for alias in unions
            .iter()
            .chain(union_lists.iter())
            .map(|&(_, alias)| alias)
            .chain(returned_unions)
        {
            refuse_unheld_union(&scope, alias)?;
        }
        // SCE_FORGE.md §4.12: an element of a list of records, a parameter's or
        // a local's, is read at an index by any of its fields, each registered
        // under `<list>[].<field>` as a loop item's is under `<item>.<field>`:
        // typed as the schema types it, a text held to the reads a record's text
        // has, a value of an enum to its enum, and a value that may be absent
        // read as one. The element is a record of the algorithm
        // ([`resolve_record`]); a schema that is none leaves the list unread at
        // an index, refused at `xs[i]`.
        let mut indexed_lists = Vec::new();
        let record_lists_held = list_params
            .iter()
            .chain(record_list_buffers.iter())
            .filter_map(|(name, elem)| match elem {
                AlgorithmValueType::Record { alias } => Some((name, alias)),
                _ => None,
            });
        for (name, alias) in record_lists_held {
            let Ok(record) = resolve_record(imports, alias, None, name) else {
                continue;
            };
            for field in &record.fields {
                let path = format!(
                    "{name}{}{}",
                    crate::forge::type_ctx::INDEXED_ELEMENT,
                    field.id
                );
                if matches!(field.ty, EntryType::Scalar(SceType::String)) {
                    text_members.push(path.clone());
                }
                record_members.push((path, field.ty.clone()));
            }
            indexed_lists.push(IndexedList {
                name: name.clone(),
                alias: alias.clone(),
                element: format!("{name}{}", crate::forge::value_path::ELEMENT),
                record,
            });
        }
        // The element each collection a foreach walks holds, a record of the
        // scope under the collection's alias, whose fields an item's reads are
        // typed and bounded by as a record parameter's are.
        let held_scope = (!element_items.is_empty()).then(|| {
            let mut held = scope.clone();
            for &(_, alias) in &element_items {
                if let Some(element) = bounded_collection_import(imports, alias)
                    .and_then(|imp| imp.bc_element.as_ref())
                {
                    held.records
                        .insert(alias.to_string(), element.record(imports));
                }
            }
            held
        });

        Ok(Self {
            env,
            decimals,
            optionals,
            optional_enums,
            list_params,
            list_elems,
            record_lists,
            list_buffers,
            record_list_buffers,
            indexed_lists,
            bytes_buffers,
            text_buffers,
            record_items,
            element_items,
            records,
            optional_records,
            optional_record_values,
            borrowed_records,
            codec_calls: crate::forge::codec_call::signatures(imports),
            regexps,
            text_bounds,
            members,
            member_accessors,
            record_members,
            text_members,
            member_lens,
            limits,
            unions,
            map_places,
            scope,
            held_scope,
        })
    }

    /// The unions the algorithm holds, in the scope its imports name them in
    /// ([`crate::forge::algorithm_union::AlgorithmUnions`]).
    pub fn union_rules(&self) -> crate::forge::algorithm_union::AlgorithmUnions<'_> {
        crate::forge::algorithm_union::AlgorithmUnions {
            scope: &self.scope,
            held: &self.unions,
        }
    }

    /// The alias of the enum the path `path` reads through a union parameter or
    /// local holds a value of (docs/adr/0092, section 6.1), by the alias the
    /// algorithm imports that enum under: the tag (`when.kind`), a value of the
    /// tag's enum; a field of a case (`when.weekday`), a value of the enum the
    /// cases that declare it each give it; and the present value of an optional
    /// field of one (`when.due.value`). `None` for any other path, for a field
    /// the cases give two types, and for an enum the algorithm does not import.
    fn union_enum_at(&self, path: &str) -> Option<&str> {
        use crate::forge::value_type::ValueType;
        let (holder, member) = path.split_once('.')?;
        let &(_, alias) = self.unions.iter().find(|(name, _)| *name == holder)?;
        let union = self.scope.unions.get(alias)?;
        let (field, present) = match member.split_once('.') {
            None => (member, false),
            Some((field, rest)) if rest == crate::forge::expr::OPTIONAL_VALUE => (field, true),
            Some(_) => return None,
        };
        let held = if field == union.tag {
            if present {
                return None;
            }
            union.scope.enums.get(&union.tag_enum)?
        } else {
            let mut found: Option<(&crate::forge::value_type::TypeScope, &ValueType)> = None;
            for case in &union.cases {
                let Some(record) = case
                    .record
                    .as_deref()
                    .and_then(|record| union.scope.records.get(record))
                else {
                    continue;
                };
                if let Some((_, ty)) = record.fields.iter().find(|(id, _)| id == field) {
                    match found {
                        Some((_, held)) if held != ty => return None,
                        _ => found = Some((&record.scope, ty)),
                    }
                }
            }
            let (record_scope, ty) = found?;
            let reference = match (ty, present) {
                (ValueType::Scalar(SceType::Enum(reference)), false) => reference,
                (ValueType::Optional { elem }, true) => match &**elem {
                    ValueType::Scalar(SceType::Enum(reference)) => reference,
                    ValueType::Scalar(_)
                    | ValueType::Text { .. }
                    | ValueType::Regexp { .. }
                    | ValueType::Bytes { .. }
                    | ValueType::Optional { .. }
                    | ValueType::Record { .. }
                    | ValueType::Union { .. }
                    | ValueType::List { .. }
                    | ValueType::Map { .. }
                    | ValueType::Set { .. }
                    | ValueType::Decimal(_)
                    | ValueType::Param { .. }
                    | ValueType::JsonObject(_)
                    | ValueType::Inductive { .. } => return None,
                },
                _ => return None,
            };
            record_scope.enums.get(&reference.alias)?
        };
        self.scope
            .enums
            .iter()
            .find(|(_, own)| own.is(held))
            .map(|(alias, _)| alias.as_str())
    }

    /// The alias of the enum the parameter, local, loop item or record field at
    /// `path` (`status`, `e.status`) holds, for one that holds a value of an enum.
    /// A record's optional enum field holds none, since a value of it may be
    /// absent: its present value does, read at `e.status.value` (docs/adr/0055).
    pub(crate) fn enum_at(&self, path: &str) -> Option<&str> {
        let scalar = self
            .env
            .iter()
            .chain(self.members.iter())
            .find(|(name, _)| name == path)
            .map(|(_, ty)| ty);
        let field = || {
            self.record_members.iter().find_map(|(name, ty)| match ty {
                EntryType::Scalar(ty) => (name == path).then_some(ty),
                EntryType::Optional { elem } => crate::forge::static_enum::present_value_of(path)
                    .is_some_and(|holder| holder == name)
                    .then_some(elem),
            })
        };
        match scalar.or_else(field) {
            Some(SceType::Enum(reference)) => Some(reference.alias.as_str()),
            Some(_) => None,
            None => self
                .optional_enums
                .iter()
                .find(|(present, _)| present == path)
                .map(|(_, alias)| alias.as_str())
                .or_else(|| self.union_enum_at(path)),
        }
    }

    /// The enum the path `path` holds a value of ([`Self::enum_at`]), with the
    /// alias the algorithm imports it under: what a test of the path names a
    /// variant of, and the variants a value at the path is one of
    /// ([`crate::forge::algorithm_end::exhausted`]). `None` for a path that
    /// holds no value of an enum, and for one whose enum the algorithm does not
    /// import.
    pub(crate) fn held_enum_at(
        &self,
        path: &str,
    ) -> Option<crate::forge::algorithm_end::HeldEnum<'_>> {
        let alias = self.enum_at(path)?;
        self.scope.enums.get(alias).map(|held| (alias, held))
    }

    /// Whether the body holds a value that may be absent (docs/adr/0055): an
    /// optional parameter or local, or a field of a record it holds: what
    /// decides whether its expressions have an optional value to be judged for.
    pub fn holds_optional(&self) -> bool {
        !self.optionals.is_empty()
            || self
                .record_members
                .iter()
                .any(|(_, ty)| ty.optional_elem().is_some())
    }

    /// Every record parameter, local and loop item by name, with the alias of the
    /// schema that types it.
    pub(crate) fn record_aliases(&self) -> Vec<(String, String)> {
        self.records
            .iter()
            .map(|&(name, alias, _)| (name.to_string(), alias.to_string()))
            .collect()
    }

    /// Every optional record parameter and local by name, with the alias of the
    /// schema that types it (docs/adr/0055, step 9).
    pub fn optional_record_aliases(&self) -> Vec<(String, String)> {
        self.optional_records
            .iter()
            .map(|&(name, alias, _)| (name.to_string(), alias.to_string()))
            .collect()
    }

    /// The refusal of a backend, `lang`, when a record the body holds has a
    /// field that may be absent and is of an element `spelled` says the backend
    /// holds no optional value of in an algorithm: a text or a value of an enum
    /// while a backend spells only a number and a `bool`
    /// ([`crate::forge::type_spelling::algorithm_optional_spelled`], docs/adr/0055). The body was judged
    /// before any backend was asked; this refuses it by name rather than render
    /// it with no type that holds the absence. One wording for every backend and
    /// the Interpreter.
    pub fn refuse_optional(
        &self,
        lang: &str,
        spelled: &dyn Fn(&AlgorithmValueType) -> bool,
    ) -> Result<(), GenerateError> {
        // An optional record parameter or local (docs/adr/0055, step 9) is held in
        // no type on a backend that does not spell one yet.
        if let Some(&(name, alias, _)) = self.optional_records.iter().find(|&&(_, alias, _)| {
            !spelled(&AlgorithmValueType::Record {
                alias: alias.to_string(),
            })
        }) {
            return Err(crate::forge::static_lowering::optional_not_lowered(
                &format!("`{name}`, an optional<record:{alias}> of an algorithm"),
                lang,
            ));
        }
        fn unheld<'r>(
            record: &'r RecordImport,
            spelled: &dyn Fn(&AlgorithmValueType) -> bool,
        ) -> Option<&'r RecordField> {
            record.first_unheld_optional_field(&|elem: &SceType| {
                spelled(&AlgorithmValueType::of_scalar(elem.clone()))
            })
        }
        // A record the body names, and the element of a list it reads at an
        // index (`xs[i].f`, SCE_FORGE.md §4.12), whose fields it reads alike.
        let held = self
            .records
            .iter()
            .find_map(|&(name, alias, record)| {
                unheld(record, spelled).map(|field| (format!("`{name}`"), alias, field))
            })
            .or_else(|| {
                self.indexed_lists.iter().find_map(|list| {
                    unheld(list.record, spelled)
                        .map(|field| (format!("`{}[…]`", list.name), list.alias.as_str(), field))
                })
            });
        match held {
            Some((name, alias, field)) => Err(crate::forge::static_lowering::optional_not_lowered(
                &format!(
                    "{name}, a record:{alias} whose field `{}` is {}",
                    field.id,
                    field.ty.as_attr()
                ),
                lang,
            )),
            None => Ok(()),
        }
    }

    /// The type context an expression of `m`'s body is lowered and judged in.
    pub fn type_ctx(
        &'a self,
        m: &'a AlgorithmModel,
        imports: &'a [ImportContext],
    ) -> crate::forge::types::TypeCtx<'a> {
        use crate::forge::types::{FuncSig, InferredType, RecordShape, TypeCtx};
        let mut type_ctx = TypeCtx::new();
        for (name, ty) in &self.env {
            type_ctx.insert_var(name.as_str(), InferredType::from_sce_type(ty));
        }
        for (name, decimal) in &self.decimals {
            type_ctx.insert_var(name.as_str(), InferredType::Decimal(*decimal));
        }
        for (name, elem) in &self.optionals {
            type_ctx.insert_var(name.as_str(), InferredType::Optional(*elem));
        }
        // A list parameter is a list as a value (`len(xs)`, a foreach source)
        // and its element under an index (`xs[i]`).
        // A list of records has no operand element: `xs[i]` alone is refused,
        // and an element is read through a foreach item or by a field at an
        // index (`xs[i].f`, registered below).
        for (name, elem) in &self.list_params {
            if let Some(list_elem) = crate::forge::types::ListElem::of_list(elem) {
                type_ctx.insert_var(name.as_str(), InferredType::List(list_elem));
            }
            if let Some(elem) = elem.scalar() {
                type_ctx.insert_array_elem(name.as_str(), InferredType::from_sce_type(elem));
            }
        }
        // A list buffer reads the same way, from the algorithm's own storage.
        // Its element is a fixed-width number, a `bool` or a value of an enum
        // ([`AlgorithmValueType::algorithm_view`]), which has no operand type
        // and is held to its enum by the enum rule, as an enum parameter is.
        for (name, elem) in &self.list_buffers {
            let list_elem = crate::forge::types::ListElem::of_value(
                &crate::forge::value_type::ValueType::Scalar(elem.clone()),
            );
            type_ctx.insert_var(name.as_str(), InferredType::ListBuffer(list_elem));
            type_ctx.insert_array_elem(name.as_str(), InferredType::from_sce_type(elem));
        }
        // A buffer of records is a list as a value (`len(xs)`, a foreach
        // source) and has no operand element, as a list parameter of records
        // has none.
        for (name, elem) in &self.record_list_buffers {
            if let Some(list_elem) = crate::forge::types::ListElem::of_list(elem) {
                type_ctx.insert_var(name.as_str(), InferredType::ListBuffer(list_elem));
            }
        }
        // SCE_FORGE.md §4.12: an element of a list of records, a parameter's
        // or a buffer's, is read at an index by a field, `xs[i].f`, typed under
        // `<list>[].<field>` whatever the index is (registered with the other
        // records' fields below), as a static statechart reads one.
        for list in &self.indexed_lists {
            type_ctx
                .indexed_records
                .insert(list.name.as_str(), list.alias.as_str());
        }
        for name in &self.bytes_buffers {
            type_ctx.insert_var(name.as_str(), InferredType::BytesBuffer);
        }
        for name in &self.text_buffers {
            type_ctx.insert_var(name.as_str(), InferredType::TextBuffer);
        }
        // The list field of a record parameter reads as a list parameter does
        // (docs/adr/0086, section 7.3): a list as a value (`len(r.f)`, a
        // foreach source) and, for a number or a `bool`, its element under an
        // index (`r.f[i]`). A list of records has no operand element, as a list
        // parameter of records has none.
        for (path, element, elem) in &self.record_lists {
            if let Some(list_elem) = crate::forge::types::ListElem::of_list(elem) {
                type_ctx.insert_var(path.as_str(), InferredType::List(list_elem));
            }
            if let Some(elem) = elem.scalar() {
                type_ctx.insert_var(element.as_str(), InferredType::from_sce_type(elem));
            }
        }
        // Each list the body holds, in the scope its imports name types in:
        // what a list lent to another algorithm's list parameter is held to.
        for (path, held) in &self.list_elems {
            type_ctx.held_lists.insert(path.as_str(), held.clone());
        }
        if !self.list_elems.is_empty() {
            type_ctx.list_scope = Some(&self.scope);
        }
        for &(name, shape) in &self.record_items {
            type_ctx.insert_record(name, shape);
        }
        for &(name, _, record) in &self.records {
            type_ctx.insert_record(name, RecordShape::Closed);
            // The name as a whole value: what a call passes to an algorithm
            // whose parameter is this record (SCE_FORGE.md §4.12).
            type_ctx.insert_var(name, InferredType::Record(record.id));
        }
        // The present value of an optional record is a closed record of the
        // schema's fields, read as `<name>.value.<field>` where a test proves
        // the record present (docs/adr/0055, step 9).
        for name in &self.optional_record_values {
            type_ctx.insert_record(name.as_str(), RecordShape::Closed);
        }
        // Each record the body holds is a place of the type its schema
        // declares, walked in the scope its imports name records in: a field
        // read from one at any depth holds at most the bound its schema states
        // of it, which a value read from it is bounded by and a call it is
        // lent to is held to, the one reading a statechart's record has
        // (`TypeCtx::declared_place`).
        for &(name, alias, _) in &self.records {
            type_ctx.held_records.insert(
                name,
                crate::forge::value_path::Place::of(crate::forge::value_type::ValueType::Record {
                    alias: alias.to_string(),
                }),
            );
        }
        for &(name, alias, _) in &self.optional_records {
            type_ctx.held_records.insert(
                name,
                crate::forge::value_path::Place::of(
                    crate::forge::value_type::ValueType::Optional {
                        elem: Box::new(crate::forge::value_type::ValueType::Record {
                            alias: alias.to_string(),
                        }),
                    },
                ),
            );
        }
        // The item of a walk over a collection is a place of the record its
        // element is, under the collection's alias: a byte or text field read
        // from it holds at most the bound the element's document states.
        for &(name, alias) in &self.element_items {
            type_ctx.held_records.insert(
                name,
                crate::forge::value_path::Place::of(crate::forge::value_type::ValueType::Record {
                    alias: alias.to_string(),
                }),
            );
        }
        // The element of a list of records read at an index, `<list>[]`, is a
        // place of its record as an item is: a text or a byte field read at an
        // index (`xs[i].f`) holds at most the bound the schema states of it,
        // which a call it is lent to is held to (docs/adr/0192, D3).
        for list in &self.indexed_lists {
            type_ctx.held_records.insert(
                list.element.as_str(),
                crate::forge::value_path::Place::of(crate::forge::value_type::ValueType::Record {
                    alias: list.alias.clone(),
                }),
            );
        }
        if !type_ctx.held_records.is_empty() {
            type_ctx.record_scope = Some(self.held_scope.as_ref().unwrap_or(&self.scope));
        }
        for (name, ty) in &self.members {
            type_ctx.insert_var(name.as_str(), InferredType::from_sce_type(ty));
        }
        for (name, ty) in &self.record_members {
            type_ctx.insert_var(name.as_str(), InferredType::of_field(ty));
        }
        for path in &self.text_members {
            type_ctx.insert_record_text(path.as_str());
        }
        // A union parameter or local is a declared name with no operand type of
        // its own, read through its value: its tag, and a field of the cases a
        // test of the tag leaves (docs/adr/0092, section 6.1), walked in the
        // scope the algorithm's imports name the union in, as a statechart's
        // union variable is.
        // A map or a set parameter or local, and what a walk over one binds
        // that is no number, bool or value of an enum, is a place of the one
        // value type (docs/adr/0108, D5), read by `len`, `has` and `m[k]` and
        // through its fields, as a statechart's map variable is.
        if !self.map_places.is_empty() {
            type_ctx.value_scope = Some(&self.scope);
            for (name, place) in &self.map_places {
                type_ctx.insert_var(name.as_str(), InferredType::Unknown);
                type_ctx.insert_value(
                    name.as_str(),
                    crate::forge::value_path::Place::of(place.clone()),
                );
            }
            // A record key is named whole by a record of its schema
            // (docs/adr/0108, D3), which the judge of a key finds as a place
            // of the record's type.
            for &(name, alias, _) in &self.records {
                type_ctx.insert_value(
                    name,
                    crate::forge::value_path::Place::of(
                        crate::forge::value_type::ValueType::Record {
                            alias: alias.to_string(),
                        },
                    ),
                );
            }
        }
        if !self.unions.is_empty() {
            type_ctx.value_scope = Some(&self.scope);
            for &(name, alias) in &self.unions {
                type_ctx.insert_var(name, InferredType::Unknown);
                type_ctx.insert_value(
                    name,
                    crate::forge::value_path::Place::of(
                        crate::forge::value_type::ValueType::Union {
                            alias: alias.to_string(),
                        },
                    ),
                );
            }
        }
        // A parameter holds at most the bound it states (docs/adr/0192, D3;
        // docs/adr/0169, D2.4): what a value read from a text or a byte string
        // is bounded by, and what a list, a map or a set lent on is held to. A
        // bound of bound parameters has no number before its instance, whose
        // body is the one judged.
        for param in &m.signature.params {
            if let Some(bound) = param.bound.as_ref().filter(|bound| bound.expr.is_none()) {
                type_ctx
                    .stated_lengths
                    .insert(param.name.as_str(), bound.clone());
            }
        }
        // A text local, held to it at each store, and an element of a list of
        // texts hold at most the bound their type states, as a parameter
        // holds the bound it states.
        for (path, bound) in &self.text_bounds {
            type_ctx.stated_lengths.insert(path.as_str(), bound.clone());
        }
        for (name, regexp) in &self.regexps {
            type_ctx.regexps.insert(name.as_str(), regexp.clone());
        }
        // What `_x.limits.<name>` reads (docs/adr/0050).
        for (name, value) in &self.limits {
            type_ctx.limits.insert(name.as_str(), *value);
        }
        for (path, len_member) in &self.member_lens {
            type_ctx.insert_member_len_field(path.as_str(), len_member.as_str());
        }
        // RFC c7-wildcard W-project: only the algorithm kind projects a `Str`
        // argument into a borrowed `bytes` view at a call site.
        // The per-backend `BytesView` emit assumes the algorithm-kind string
        // representation, so the flag stays off for every other kind.
        type_ctx.project_str_args_as_bytes_view = true;
        // SCE_FORGE.md §3.4.1: a `may-fail` algorithm checks every integer
        // operation it emits that the range analysis does not prove
        // (`TypeCtx::proven_in_body`, set where the body is rendered).
        type_ctx.receives_failures = m.signature.may_fail;
        // An algorithm that does not declare `may-fail` was refused unless the
        // analysis proved each of its integer operations and index reads: Rust
        // prints those through the forge runtime's `algorithm::proven`.
        type_ctx.integers_proven = !m.signature.may_fail;
        crate::forge::type_ctx::insert_enum_imports(&mut type_ctx, imports);
        crate::forge::type_ctx::close_the_scope(&mut type_ctx);
        // RFC §synth-5-F `<sce:const name="X" type="array<elem, N>">` registers
        // X as an indexable container with element type elem so `X[idx]` is
        // typed as `elem` instead of falling through to `Unknown`. Required
        // for Kotlin to emit a `.toInt()` wrap when the bitwise XOR widens
        // a UShort table lookup into Int operand context (see
        // crc16_table fixture). Other backends are unaffected — Rust /
        // Cpp / C11 rely on the host language's strict-type checker to
        // resolve the access at compile time.
        for c in &m.consts {
            match &c.sce_type {
                crate::forge::model::AlgorithmConstType::Array { elem, .. } => {
                    type_ctx.insert_array_elem(c.name.as_str(), InferredType::from_sce_type(elem));
                    // ⚠ The NAME is declared too, not only an array's element
                    // type. Registering only the element left `CRC16_TABLE`
                    // undeclared as a value, which nothing noticed until names
                    // were checked (measured 2026-09-21: 29 refusals, every one
                    // a committed fixture). An array's name is `Unknown` as a
                    // value: what inference makes of it is `lookup_array_elem`'s.
                    type_ctx.insert_var(c.name.as_str(), InferredType::Unknown);
                }
                // A scalar is a value of its declared type, like a parameter:
                // typed `Unknown` it was never converted where it meets a wider
                // operand, so a Kotlin `UShort` constant beside an `Int` was
                // `Int and UShort`, a compile error.
                crate::forge::model::AlgorithmConstType::Scalar(ty) => {
                    type_ctx.insert_var(c.name.as_str(), InferredType::from_sce_type(ty));
                }
                crate::forge::model::AlgorithmConstType::Decimal { decimal } => {
                    type_ctx.insert_var(c.name.as_str(), InferredType::Decimal(*decimal));
                }
            }
        }

        // RFC c7-wildcard W-project: register each cross-algorithm import's
        // signature under its alias so `infer_types` resolves the param /
        // return types of an `eq(a, b)` dispatch. The bounded-string
        // element-field → borrowed-`bytes`-view projection keys on a `bytes`
        // parameter receiving a `Str` argument; without the registered
        // FuncSig the argument would infer `Unknown` and the projection could
        // neither fire nor reject a mistyped argument. The alias also lives
        // in the rename map (`const_renames`), but that only rewrites the
        // callee spelling — not its type.
        for imp in imports {
            // A bounded collection's alias is a source a walk takes, read by
            // no expression as a value ([`TypeCtx::walks`]).
            if imp.kind == "bounded-collection" {
                type_ctx.walked_collections.insert(imp.alias.clone());
            }
            if imp.kind == "algorithm" {
                // docs/adr/0175, D11: a generated algorithm, which C11 calls
                // as its signature takes a call.
                type_ctx.algorithm_callees.insert(imp.alias.clone());
                // docs/adr/0210, D4: the most bytes of the text or the byte
                // string the callee returns, which a call of it appended whole
                // adds to a buffer at most: what the proof of every append's
                // bound reads (`int_ranges`).
                let ret_bound = imp
                    .returned_buffer
                    .as_ref()
                    .map(|returned| u64::from(returned.bound));
                // A callee with a record slot is callable from here, the
                // record slots typed by the schema the callee names — a call
                // passes only a record of that very schema (SCE_FORGE.md
                // §4.12) — and a union slot by the union document it names,
                // which the argument's union is held to where it stands
                // (docs/adr/0092, "Decided while handing a union from one
                // algorithm to another").
                if let Some(slots) = &imp.record_slots {
                    // A list the callee returns is taken whole by an
                    // `<sce:assign>` to a list local alone ([`whole_list_call`]),
                    // which reads the callee's slots and not this signature: an
                    // expression that calls it anywhere else is refused naming
                    // the return.
                    if let Some(list) = slots.ret.as_ref().and_then(CalleeSlot::list) {
                        type_ctx.insert_func(
                            imp.alias.as_str(),
                            FuncSig::host_only(format!("returns {}", list.written)),
                        );
                        continue;
                    }
                    // A list parameter is lent a list the body holds, by the
                    // place that holds it ([`crate::forge::types::FuncSig::lists`]).
                    type_ctx.insert_func(
                        imp.alias.as_str(),
                        FuncSig {
                            may_fail: imp.may_fail,
                            bounds: imp.param_bounds.clone(),
                            regexps: imp.regexps.clone(),
                            ret_bound,
                            unions: slots
                                .params
                                .iter()
                                .map(|slot| slot.union().cloned())
                                .collect(),
                            lists: slots
                                .params
                                .iter()
                                .map(|slot| slot.list().cloned())
                                .collect(),
                            ..FuncSig::new(
                                slots.params.iter().map(CalleeSlot::inferred).collect(),
                                slots
                                    .ret
                                    .as_ref()
                                    .map_or(InferredType::Unknown, CalleeSlot::inferred),
                            )
                        },
                    );
                    continue;
                }
                // A slot no algorithm of this backend fills has no signature to
                // register: the alias is registered as callable only by a host
                // (SCE_FORGE.md §4.12, "Where a list crosses").
                // A `may-fail` callee registers as one, and its call is judged
                // by whether this body receives failures (§3.4.1).
                if let Some(slot) = &imp.host_only {
                    type_ctx.insert_func(imp.alias.as_str(), FuncSig::host_only(slot.as_str()));
                    continue;
                }
                let params = imp
                    .param_types
                    .iter()
                    .map(InferredType::from_sce_type)
                    .collect();
                let ret = imp
                    .ret_type
                    .as_ref()
                    .map_or(InferredType::Unknown, InferredType::from_sce_type);
                type_ctx.insert_func(
                    imp.alias.as_str(),
                    FuncSig {
                        may_fail: imp.may_fail,
                        bounds: imp.param_bounds.clone(),
                        regexps: imp.regexps.clone(),
                        ret_bound,
                        ..FuncSig::new(params, ret)
                    },
                );
            }
        }
        // docs/adr/0205: the decode and the encode of a codec whose value the
        // backend holds, each a function of the alias the codec is imported
        // under, so every judge of the body types the call by one signature.
        for (name, signature) in &self.codec_calls {
            type_ctx.insert_func(name.as_str(), signature.clone());
        }
        type_ctx
    }
}
