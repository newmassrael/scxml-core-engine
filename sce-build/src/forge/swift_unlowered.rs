// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What of a document the Swift backend does not write, named as the refusal its
//! generation answers.

use crate::forge::local_spelling::swift_local_spelling;
use crate::forge::model::{
    AlgorithmModel, AlgorithmStmt, AlgorithmValueType, CodecModel, EntryType, EnumModel,
    ForgeDocument, ForgeImport, ForgeKind, SceType,
};
use crate::forge::type_spelling::algorithm_optional_spelled;

/// What each backend that writes `doc`'s kind in part
/// ([`crate::forge::codegen_matrix::ships_in_part`]) refuses of `doc`, whose own
/// imports are `imports`: the refusal its generation would answer, so a document
/// that calls `doc` is refused for that backend by the same reason
/// ([`crate::forge::type_ctx::StaticCallee::unlowered_by`]). `schema_fields` reads
/// the `(id, type)` fields of the event schema an import of `doc` names, which the
/// callee's own generation reads from the imports it resolved, and
/// `import_unlowered` what of the algorithm or enum an import of `doc` names the Swift
/// backend does not write, which the caller's unit would name a unit for.
pub(crate) fn unlowered_in_part(
    doc: &ForgeDocument,
    imports: &[ForgeImport],
    schema_fields: &dyn Fn(&ForgeImport) -> Option<EntryFields>,
    import_unlowered: &dyn Fn(&ForgeImport) -> Option<String>,
) -> Vec<(crate::language::Language, String)> {
    use crate::language::Language;
    Language::ALL
        .iter()
        .copied()
        .filter(|lang| crate::forge::codegen_matrix::ships_in_part(doc.kind(), *lang))
        .filter_map(|lang| {
            let construct = match lang {
                // A statechart and an event schema, the other kinds Swift writes in
                // part, are never a callee.
                Language::Swift => match doc {
                    ForgeDocument::Algorithm(m) => {
                        swift_unlowered_construct(m, imports, schema_fields, import_unlowered)
                            .map(|construct| swift_algorithm_refusal(m, &construct))
                    }
                    _ => None,
                },
                // No kind is written in part on these.
                Language::Rust
                | Language::Cpp
                | Language::Kotlin
                | Language::Go
                | Language::Python
                | Language::C11 => None,
            };
            construct.map(|why| (lang, why))
        })
        .collect()
}

/// The construct of the algorithm `m`, whose own imports are `imports`, that the Swift
/// backend does not write ([`swift_algorithm_unlowered`]), with what each import names
/// read by the callbacks of [`unlowered_in_part`].
pub(crate) fn swift_unlowered_construct(
    m: &AlgorithmModel,
    imports: &[ForgeImport],
    schema_fields: &dyn Fn(&ForgeImport) -> Option<EntryFields>,
    import_unlowered: &dyn Fn(&ForgeImport) -> Option<String>,
) -> Option<String> {
    let views: Vec<SwiftImport> = imports
        .iter()
        .map(|imp| SwiftImport {
            alias: imp.alias.clone(),
            kind: match (imp.kind, schema_fields(imp)) {
                (_, Some(fields)) => SwiftImportKind::Schema(fields),
                (ForgeKind::Algorithm, None) => SwiftImportKind::Algorithm {
                    unlowered: import_unlowered(imp),
                },
                (ForgeKind::Enum, None) => SwiftImportKind::Enum {
                    unlowered: import_unlowered(imp),
                },
                // The unit of a union is written for every union Swift generates, so a
                // callee that takes one is no more refused than its own generation is.
                (ForgeKind::Union, None) => SwiftImportKind::Union,
                _ => SwiftImportKind::Other,
            },
        })
        .collect();
    swift_algorithm_unlowered(m, &views)
}

/// The refusal of the algorithm `m` for the Swift construct `construct` it holds
/// ([`swift_algorithm_unlowered`]).
pub fn swift_algorithm_refusal(m: &AlgorithmModel, construct: &str) -> String {
    format!(
        "algorithm '{}': {construct} has no Swift lowering yet",
        m.name
    )
}

/// What of the algorithm `m` the Swift backend does not lower yet, described for a
/// refusal by name (`generate/unsupported-feature`) before `forge::generator::render_algorithm`
/// reaches a helper that has no Swift spelling; `imports` are the documents `m`
/// imports.
///
/// Swift lowers a body of scalars and records: parameters and a return of a number,
/// a `bool`, a string or a record of an event schema the Swift backend writes
/// (`forge::generator::swift_event_schema_unlowered`), a `list<T>` of those as a read-only parameter
/// that `<sce:foreach>` walks, a byte string as a read-only parameter whose length and
/// bytes are read, and locals of the same, written by `<sce:var>`,
/// `<sce:assign>`, `<sce:if>` and `<sce:return>`. Each construct past
/// those is named here until its spelling is written, which is what
/// [`crate::forge::codegen_matrix::ships_in_part`] promises of an in-part backend:
/// what it does not write is refused, never emitted wrong. A `may-fail` signature
/// is lowered: the function `throws`, and each integer operation is checked.
pub fn swift_algorithm_unlowered(m: &AlgorithmModel, imports: &[SwiftImport]) -> Option<String> {
    // A number, a `bool`, a string or a value of an enum; a byte string is held in
    // `[UInt8]`, which a parameter reads (`lowered_param`) and which a buffer local
    // fills and a body returns (`lowered_buffer`). A record is
    // the struct of its schema's unit, which the check of the imports below has
    // already held to fields Swift writes, and an enum is the unit of its document,
    // which that check has held to one Swift writes.
    //
    // A value that may be absent is the `T?` over one of those, where
    // [`algorithm_optional_spelled`] says Swift spells the element.
    fn lowered(ty: &AlgorithmValueType) -> bool {
        ty.record_alias().is_some()
            // A union is held whole, as the enum its unit declares (docs/adr/0092, Landing
            // order step 5); one that may be absent, or in a list, is refused where the judge
            // reads it, as `optional<list<T>>` is.
            || ty.union_alias().is_some()
            || ty.scalar().is_some_and(|ty| !matches!(ty, SceType::Bytes))
            || ty.optional_elem().is_some_and(|elem| {
                algorithm_optional_spelled(crate::language::Language::Swift, elem)
            })
    }
    // A `list<T>` is an `Array` of the element, of the same elements a value is: a
    // parameter, a buffer local a body appends to, and the list it returns. A union
    // element is the enum its unit declares, a value as a record's struct is
    // (docs/adr/0099, "Still open" item 2), read at an index by `Checked.at`, which
    // answers nothing in place of an element outside the array.
    fn lowered_list(ty: &AlgorithmValueType) -> bool {
        ty.list_elem().is_some_and(|elem| match elem {
            AlgorithmValueType::Scalar(ty) => !matches!(ty, SceType::Bytes | SceType::Enum(_)),
            AlgorithmValueType::Record { .. } | AlgorithmValueType::Union { .. } => true,
            AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Regexp { .. }
            | AlgorithmValueType::Bytes { .. }
            | AlgorithmValueType::Optional { .. }
            | AlgorithmValueType::List { .. }
            | AlgorithmValueType::Map { .. }
            | AlgorithmValueType::Set { .. }
            | AlgorithmValueType::Decimal(_)
            | AlgorithmValueType::Param { .. }
            | AlgorithmValueType::JsonObject(_)
            | AlgorithmValueType::Inductive { .. } => false,
        })
    }
    // A byte string is a read-only parameter, the `[UInt8]` its length and bytes are
    // read from; and so is a list of texts, the `[String]` each element is read from as
    // a `String` parameter is (docs/adr/0223, D6).
    fn lowered_param(ty: &AlgorithmValueType) -> bool {
        lowered(ty)
            || ty.scalar().is_some_and(|ty| matches!(ty, SceType::Bytes))
            || ty.is_list_of_texts()
    }
    // A byte string is also the one buffer local a body appends to and returns by name
    // (SCE_FORGE.md §4.12, byte-buffer-build): an `Array` of bytes pre-sized for the
    // capacity the author declared. It is no element and no optional value.
    fn lowered_buffer(ty: &AlgorithmValueType) -> bool {
        ty.scalar().is_some_and(|ty| matches!(ty, SceType::Bytes))
    }
    // A parameter and a local are named as the author wrote them, so one Swift
    // reserves cannot be either.
    let reserved = |name: &str| {
        crate::reader_names::is_reserved_word(
            crate::language::Language::Swift,
            &swift_local_spelling(name),
        )
    };
    fn unlowered(stmts: &[AlgorithmStmt], reserved: &dyn Fn(&str) -> bool) -> Option<String> {
        stmts.iter().find_map(|s| match s {
            AlgorithmStmt::Var { name, sce_type, .. }
                if !lowered(sce_type) && !lowered_list(sce_type) && !lowered_buffer(sce_type) =>
            {
                Some(format!(
                    "the <sce:var name=\"{name}\"> of {}",
                    sce_type.as_attr()
                ))
            }
            AlgorithmStmt::Var { name, .. } | AlgorithmStmt::RecordVar { name, .. }
                if reserved(name) =>
            {
                Some(format!(
                    "the <sce:var name=\"{name}\">, a name Swift reserves,"
                ))
            }
            AlgorithmStmt::Var { .. }
            | AlgorithmStmt::RecordVar { .. }
            | AlgorithmStmt::Assign { .. }
            | AlgorithmStmt::Return { .. }
            // An element appended to a buffer local, which the buffer's own
            // declaration has already held to a list Swift lowers.
            | AlgorithmStmt::Append { .. }
            // A precondition of a may-fail body, thrown as `AlgorithmError.precondition`.
            | AlgorithmStmt::Require { .. }
            // docs/adr/0209, D2: no lane meets a static statement.
            | AlgorithmStmt::Static(_) => None,
            // docs/adr/0165, D7: a graph, which no Swift algorithm lowers.
            AlgorithmStmt::Graph(decl) => Some(format!(
                "the <sce:graph id=\"{}\">, which no Swift algorithm lowers ({})",
                decl.id,
                crate::forge::graph::served_by()
            )),
            AlgorithmStmt::GraphSearch(search) => Some(format!(
                "the <sce:{} graph=\"{}\">, which no Swift algorithm lowers ({})",
                search.search.element(),
                search.statement.graph.trim(),
                crate::forge::graph::served_by()
            )),
            // A statement of a map or a set, which no Swift algorithm holds
            // (docs/adr/0108, D10).
            AlgorithmStmt::Put { target, .. }
            | AlgorithmStmt::Remove { target, .. }
            | AlgorithmStmt::Clear { target, .. } => Some(format!(
                "the write of the map `{}`, which no Swift algorithm holds yet ({})",
                target.trim(),
                crate::forge::value_type::MAP_LANDING
            )),
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => unlowered(then_body, reserved)
                .or_else(|| else_body.as_deref().and_then(|b| unlowered(b, reserved))),
            // A record received whole from a call of an algorithm that returns one, the
            // callee held to one written for Swift by the check of the imports below.
            AlgorithmStmt::RecordFromCall { name, .. } if reserved(name) => Some(format!(
                "the <sce:var name=\"{name}\">, a name Swift reserves,"
            )),
            AlgorithmStmt::RecordFromCall { .. } => None,
            // A union an algorithm holds is the enum its unit declares, built whole as the case
            // its tag names (docs/adr/0092, Landing order step 5), so the local is named as
            // written like any other.
            AlgorithmStmt::UnionVar { name, .. } | AlgorithmStmt::UnionCopied { name, .. }
                if reserved(name) =>
            {
                Some(format!(
                    "the <sce:var name=\"{name}\">, a name Swift reserves,"
                ))
            }
            AlgorithmStmt::UnionVar { .. } | AlgorithmStmt::UnionCopied { .. } => None,
            AlgorithmStmt::While { body, .. } => unlowered(body, reserved),
            // Over a `list<T>` parameter, the one list a body holds that is lowered
            // (a byte string and a bounded collection are refused where they are
            // declared); its item is a local, named as written.
            AlgorithmStmt::Foreach { item, .. } if reserved(item) => Some(format!(
                "the <sce:foreach item=\"{item}\">, a name Swift reserves,"
            )),
            AlgorithmStmt::Foreach { body, .. } => unlowered(body, reserved),
            // A call of an imported algorithm, which the check of the imports below
            // has held to one written for Swift.
            AlgorithmStmt::Call { .. } => None,
        })
    }
    // An import of an event schema is the unit a record of it is typed by, which the
    // Swift backend writes when the schema's fields are ones it lowers; an import of
    // an algorithm is a call of the unit that algorithm is written as, which exists
    // when the callee is written for Swift; an import of any other kind has no Swift
    // unit.
    for import in imports {
        match &import.kind {
            SwiftImportKind::Other => {
                return Some(format!("the <sce:import as=\"{}\">", import.alias))
            }
            SwiftImportKind::Algorithm {
                unlowered: Some(why),
            } => {
                return Some(format!(
                    "the <sce:import as=\"{}\">, an algorithm that {why}",
                    import.alias
                ))
            }
            SwiftImportKind::Algorithm { unlowered: None } => {}
            SwiftImportKind::Enum {
                unlowered: Some(why),
            } => {
                return Some(format!(
                    "the <sce:import as=\"{}\">, an enum with {why}",
                    import.alias
                ))
            }
            SwiftImportKind::Enum { unlowered: None } => {}
            SwiftImportKind::BoundedCollection {
                unlowered: Some(why),
            } => {
                return Some(format!(
                    "the <sce:import as=\"{}\">, a bounded collection {why}",
                    import.alias
                ))
            }
            SwiftImportKind::BoundedCollection { unlowered: None } => {}
            SwiftImportKind::Union => {}
            SwiftImportKind::Schema(fields) => {
                if let Some(why) = swift_schema_fields_unlowered(
                    fields
                        .iter()
                        .map(|(id, ty, enum_unlowered)| (id.as_str(), ty, enum_unlowered.clone())),
                ) {
                    return Some(format!(
                        "the <sce:import as=\"{}\">, a schema with {why}",
                        import.alias
                    ));
                }
            }
        }
    }
    // A `<sce:const>` is a `static let` member of the unit's enum, folded where the unit
    // is generated, and a `<sce:test-vector>` is the oracle's to hold: the sidecar the other
    // backends write beside the unit has no Swift test target to receive it, and the
    // conformance harness runs the same vectors against the unit.
    if let Some(p) = m
        .signature
        .params
        .iter()
        .find(|p| !lowered_param(&p.sce_type) && !lowered_list(&p.sce_type))
    {
        return Some(format!(
            "the <sce:param name=\"{}\"> of {}",
            p.name,
            p.sce_type.as_attr()
        ));
    }
    if let Some(p) = m.signature.params.iter().find(|p| reserved(&p.name)) {
        return Some(format!(
            "the <sce:param name=\"{}\">, a name Swift reserves,",
            p.name
        ));
    }
    if let Some(ret) = m
        .signature
        .return_type
        .as_ref()
        .filter(|t| !lowered(t) && !lowered_list(t) && !lowered_buffer(t))
    {
        return Some(format!("a <sce:return> of {}", ret.as_attr()));
    }
    unlowered(&m.body, &reserved)
}

/// What of the CBOR codec `m` the Swift codec does not lower yet, for the shared refusal
/// ([`crate::forge::cbor_codec::refusal`]) that the generator and the conformance schedule both read.
pub(crate) fn swift_cbor_unlowered(m: &CodecModel) -> Option<String> {
    cbor_unlowered(m)
}

/// `forge::generator::swift_enum_unit_unlowered` of the enum document `name`, whose variants are
/// `variants` in declaration order and which is closed where `strict`: the one answer
/// for the enum a document is read as and the one a type's scope holds
/// ([`crate::forge::value_type::ScopedEnum`]).
pub fn swift_enum_variants_unlowered<'a>(
    name: &str,
    variants: impl IntoIterator<Item = &'a str>,
    strict: bool,
) -> Option<String> {
    use crate::language::Language;
    // The names the struct of an open enum already has: a variant spelled as one would
    // declare it twice.
    const OPEN_MEMBERS: [&str; 4] = ["rawValue", "declaredName", "toUnderlying", "fromUnderlying"];
    variants.into_iter().find_map(|variant| {
        let ident = crate::forge::enum_naming::variant_ident(Language::Swift, name, variant);
        if crate::reader_names::is_reserved_word(Language::Swift, &ident) {
            Some(format!(
                "a variant `{variant}` named for a word Swift reserves"
            ))
        } else if !strict && OPEN_MEMBERS.contains(&ident.as_str()) {
            Some(format!(
                "a variant `{variant}` named for a member of the type an open enum is"
            ))
        } else {
            None
        }
    })
}

/// What of the enum `m` the Swift backend does not lower yet for what HOLDS a value of it,
/// described for a refusal by name (`generate/unsupported-feature`): an open set of
/// variants, whose value no variant declares and which a record's field, an algorithm's
/// slot or a machine's variable would hold in a closed enum's `switch`, and what
/// `forge::generator::swift_enum_unit_unlowered` refuses. A noun phrase, which a document that imports the
/// enum names it by as well (`an enum with …`): a type no consumer can hold.
pub fn swift_enum_unlowered(m: &EnumModel) -> Option<String> {
    swift_held_enum_unlowered(
        &m.name,
        m.variants.iter().map(|v| v.name.as_str()),
        m.strict_variants,
    )
}

/// [`swift_enum_unlowered`] of the enum document `name`, whose variants are `variants`
/// and which is closed where `strict`.
pub fn swift_held_enum_unlowered<'a>(
    name: &str,
    variants: impl IntoIterator<Item = &'a str>,
    strict: bool,
) -> Option<String> {
    if !strict {
        return Some("an open set of variants (`sce:strict-variants=\"false\"`)".to_string());
    }
    swift_enum_variants_unlowered(name, variants, strict)
}

/// What of the fields `(id, type, enum)` of an event schema the Swift backend does not
/// lower yet, described for a refusal: the one answer for the unit a schema is
/// written as (`forge::generator::swift_event_schema_unlowered`) and for an algorithm that holds a
/// record of it ([`swift_algorithm_unlowered`]), so an algorithm is never written
/// against a payload type the schema's own generation refuses. A field of an enum is
/// held in the unit of the enum, so `enum` says what of that enum is not written
/// (`None` when all of it is, and for a field of any other type).
pub fn swift_schema_fields_unlowered<'a>(
    mut fields: impl Iterator<Item = (&'a str, &'a EntryType, Option<String>)>,
) -> Option<String> {
    fields.find_map(|(id, ty, enum_unlowered)| {
        // A field that may be absent is the `T?` over one of the types a field holds,
        // where Swift spells the element ([`algorithm_optional_spelled`]): every one
        // but a byte string.
        if matches!(
            ty,
            EntryType::Optional { elem }
                if !algorithm_optional_spelled(
                    crate::language::Language::Swift,
                    &AlgorithmValueType::of_scalar(elem.clone()),
                )
        ) {
            Some(format!("the optional field `{id}`"))
        } else if let (SceType::Enum(_), Some(why)) = (ty.present_type(), enum_unlowered) {
            Some(format!("the field `{id}` of an enum with {why}"))
        } else if crate::reader_names::is_reserved_word(crate::language::Language::Swift, id) {
            Some(format!("the field `{id}`, a name Swift reserves,"))
        } else {
            None
        }
    })
}

/// One import of an algorithm, as the Swift lowering reads it: the alias it is
/// brought in by and what it names. Built from the imports a generation resolved
/// (`forge::generator::swift_imports_of_context`) and from the ones a statechart reads of a callee
/// ([`unlowered_in_part`]), which hold a schema in two shapes.
pub struct SwiftImport {
    pub alias: String,
    pub kind: SwiftImportKind,
}

/// What an import of an algorithm names, as far as the Swift backend writes it.
pub enum SwiftImportKind {
    /// An event schema, with its fields: the unit a record of it is typed by.
    Schema(EntryFields),
    /// An algorithm, called as a static member of the enum its own unit declares. The
    /// unit exists only when the callee is itself written for Swift, so `unlowered`
    /// says what of the callee is not (`None` when all of it is): a caller is refused
    /// for that, not left to name a unit nothing writes.
    Algorithm { unlowered: Option<String> },
    /// An enum, the type a value of it is held in: the unit its document is written
    /// as, which exists only when the enum is closed and named for no reserved word,
    /// so `unlowered` says what of it is not (`None` when none).
    Enum { unlowered: Option<String> },
    /// A bounded collection, a value over slots the unit of its document declares, which an
    /// algorithm takes as a parameter and walks slot by slot (`<sce:foreach in>`). The unit
    /// exists only when the collection's element is one Swift writes, so `unlowered` says
    /// what of it is not (`None` when none, or when the document-set compile that knows is not
    /// the route).
    BoundedCollection { unlowered: Option<String> },
    /// A union, the enum the unit of its document declares, which an algorithm takes, builds
    /// and gives back whole (docs/adr/0092, Landing order step 5). The unit is written for
    /// every union Swift generates ([`crate::forge::codegen_matrix::UNION_BACKENDS`]).
    Union,
    /// Any other kind, for which the Swift backend writes no unit yet.
    Other,
}

/// The `(id, type, enum)` fields of an event schema, in declaration order: for a field
/// of an enum, `enum` says what of that enum the Swift backend does not write
/// ([`swift_schema_fields_unlowered`]).
pub type EntryFields = Vec<(String, EntryType, Option<String>)>;

/// What of the `sce:encoding="cbor"` codec `m` is Swift's own to refuse; `None` for one it writes as
/// far as Swift alone decides.
///
/// It is a struct with one property per entry, so an entry may not be named for a member the struct
/// has. Every other rule is the shared one (`cbor_codec::refusal`), which asks this last: an entry
/// of a type the printer does not lower yet (docs/adr/0101, section 5.4) and a list of records
/// where `cbor_codec::lowers_record_list` says none is written are refused there, in its one
/// sentence, and not judged a second time here. An entry that is an enumeration is read as its
/// carrier and converted by the enum's own `fromUnderlying`, which for an open enum is total.
pub(crate) fn cbor_unlowered(m: &CodecModel) -> Option<String> {
    m.cbor_entries
        .iter()
        .find(|e| MEMBERS.contains(&e.id.as_str()))
        .map(|e| {
            format!(
                "the CBOR entry '{}', named for a member of the struct",
                e.id
            )
        })
}

/// The members a codec struct has besides its fields and the flags its fields carry.
pub(crate) const MEMBERS: &[&str] = &["frameLength", "init", "decode", "encode"];

/// What of an `<invoke>` the Swift statechart templates do not lower yet, in the
/// words the refusal names it by; `None` for one they do.
///
/// A static child session is lowered (§scxml-6.4): one the document carries or names
/// by a file, started when its state is entered, driven by its parent, forwarded
/// what the parent receives when it autoforwards, and cancelled when the state exits.
/// What the invocation hands the child (`<param>`, `namelist`) is lowered for a
/// `sce-static` document, whose static lowering writes each value, and so is the
/// `idlocation` the id of each start is written to. What the child hands back through
/// `<finalize>` and every other way of running one are not, and each is named.
pub fn swift_invoke_unlowered(
    invoke: &crate::model::Invoke,
    statically_lowered: bool,
    is_ecma: bool,
) -> Option<String> {
    let info = match invoke {
        crate::model::Invoke::Scxml(info) => info,
        crate::model::Invoke::Hybrid(info) => {
            return swift_hybrid_invoke_unlowered(info, statically_lowered, is_ecma)
        }
        crate::model::Invoke::MeshRpc(_) => {
            return Some("a Mesh remote-procedure <invoke>".to_string())
        }
        crate::model::Invoke::Unsupported(info) => {
            return swift_host_invoke_unlowered(info, statically_lowered, is_ecma)
        }
    };
    if info.remote_mesh_target.is_some() {
        return Some("an <invoke> of a Mesh peer".to_string());
    }
    // What the invocation hands the child is a value the static lowering writes
    // (`Param::native_seed`). An `ecmascript` parent reads every argument as the invocation
    // starts, and hands a child that runs a script engine every value it read, which the
    // child's top-level `<data>` of that name takes in place of its own (§scxml-6.4); a
    // child that runs none has no variable to take it, so its values are read for their
    // errors and not given.
    let hands_values = !info.common.base.params.is_empty() || !info.namelist.is_empty();
    if !statically_lowered && hands_values && !is_ecma {
        return Some("an <invoke> with a <param> or a namelist".to_string());
    }
    // An `ecmascript` parent writes the id of the invocation to the location `idlocation`
    // names when the invocation starts; a `sce-static` one holds the id in a string variable of
    // its own, by the statement the static lowering writes (`native_idlocation`, docs/adr/0045),
    // which refuses by name the variable that cannot hold it. This is asked before that lowering
    // runs, so a document under any other data model is the one named here.
    if !is_ecma && !statically_lowered && !info.common.base.idlocation.is_empty() {
        return Some("an <invoke idlocation>".to_string());
    }
    // What the child hands back is a script an `ecmascript` parent runs in its own data model,
    // with `_event` the event the child sent, before it selects on that event.
    if !is_ecma && info.finalizes() {
        return Some("an <invoke> with a <finalize>".to_string());
    }
    // A child that runs a script engine links the engine of its own, which is only the
    // machine an `ecmascript` parent is.
    if !is_ecma && info.common.child_needs_script_engine {
        return Some("an <invoke> of a child that runs a script engine".to_string());
    }
    // A child that declares acts is built with the host its parent's host answers
    // (`native_action::lower_child_hosts`). A child that states a duty is built under the
    // parent's own statement about a simulated host, which the parent's policy does not
    // hold yet.
    if info.common.child_declares_host_duties {
        return Some("an <invoke> of a child that states a duty".to_string());
    }
    None
}

/// What of an `<invoke>` a host runs the Swift templates do not lower yet, in the words
/// the refusal names it by; `None` for one they do.
///
/// One a host declared (the standard host features' types are declared by every host)
/// is started when its state is entered and cancelled when the state exits, and what
/// the host completes it with is a typed record. Its `<param>`s are the fields of the
/// request record when it types one, and the text the host is handed otherwise; a
/// `_sce_deadline_ms` among them is the engine's, which arms it and does not hand it on.
/// Its `src` and `<content>` are the request's, as written or, for a `sce-static` document,
/// as the string the expression computes when the invocation starts, and for an `ecmascript` one
/// as the engine computes it, which also reads its `<param>`s, its namelist and the `idlocation`
/// it writes the id to. What else the request carries is not lowered yet: a `namelist` of a
/// `sce-static` document, and any of these under a data model with no engine, each is named.
fn swift_host_invoke_unlowered(
    info: &crate::model::UnsupportedInvokeInfo,
    statically_lowered: bool,
    is_ecma: bool,
) -> Option<String> {
    let type_name = &info.invoke_type;
    if !info.host_served {
        // §scxml-6.4.1: `type` names no processor this platform implements and no host
        // declared, which classifies on `type` alone: one error.execution when the invoke
        // would have started, and nothing of the request is read. Only an `idlocation` is
        // named, because whether the id is written for an invoke that never ran is not
        // something the clause says.
        return (!info.base.idlocation.is_empty()).then(|| "an <invoke idlocation>".to_string());
    }
    // A `sce-static` document's request is native code its static lowering writes, which has no
    // namelist; the engine of an `ecmascript` one reads the namelist with the rest.
    if statically_lowered && !info.namelist.is_empty() {
        return Some(format!(
            "an <invoke type=\"{type_name}\"> a host runs with a namelist"
        ));
    }
    // A `src` and a `<content>` the document writes are the request's, as written. One an
    // expression computes is a string of the machine's fields for a `sce-static` document,
    // whose static lowering writes it, and the engine's for an `ecmascript` one; a document
    // of neither has nothing to compute it with.
    if !statically_lowered && !is_ecma {
        for (written, what) in [
            (&info.namelist, "a namelist"),
            (&info.srcexpr, "a srcexpr a script engine computes"),
            (
                &info.contentexpr,
                "a <content expr> a script engine computes",
            ),
        ] {
            if !written.is_empty() {
                return Some(format!(
                    "an <invoke type=\"{type_name}\"> a host runs with {what}"
                ));
            }
        }
    }
    // The id the invocation starts under is written to the location by the engine of an
    // `ecmascript` document; a static one writes it by native code the host-run start does not
    // carry yet.
    if !is_ecma && !info.base.idlocation.is_empty() {
        return Some("an <invoke idlocation>".to_string());
    }
    None
}

/// What of an `<invoke srcexpr>` the Swift templates do not lower yet, in the words the
/// refusal names it by; `None` for one they do (§scxml-6.4, docs/SCE_ACCEPTED_SUBSET.md
/// §2.13).
///
/// The value `srcexpr` computes names, by its document stem, one of the candidates the
/// invoke declares, and the build writes a child for each: so an invoke with no declared
/// candidate has nothing to start, a `contentexpr` computes a document the build never
/// saw, and a document under another data model has no lowered value to read.
fn swift_hybrid_invoke_unlowered(
    info: &crate::model::HybridInvokeInfo,
    statically_lowered: bool,
    is_ecma: bool,
) -> Option<String> {
    if !info.contentexpr.is_empty() {
        return Some("an <invoke> whose child a contentexpr computes".to_string());
    }
    // §scxml-6.4: with no candidates declared the child is the stub the build writes beside the
    // machine (an immediate `<final>`, [`crate::model::HybridInvokeInfo::stub_document`]); the
    // expression is read to classify its errors, and the stub is what starts. Only an engine
    // reads an expression, so a document of another data model has nothing to evaluate it with.
    if info.candidates.is_empty() && (!is_ecma || info.common.child_name.is_empty()) {
        return Some("an <invoke srcexpr> that declares no sce:candidates".to_string());
    }
    // §scxml-6.4: an `ecmascript` parent reads the `srcexpr` with its engine as the invocation
    // starts, hands the arguments to the candidate the value names as it does to a fixed child,
    // and writes the id to the `idlocation`. A `sce-static` one computes the value from its own
    // fields, and any other model has no language to write the expression in.
    if !statically_lowered && !is_ecma {
        return Some(
            "an <invoke srcexpr> in a document that is neither datamodel=\"sce-static\" nor \
             \"ecmascript\""
                .to_string(),
        );
    }
    // The `idlocation` is the id of each start, written by a `sce-static` parent to a string
    // variable of its own (docs/adr/0045) and by an `ecmascript` one through its engine: the
    // check above already refused every other data model.
    // A candidate that runs an engine of its own is a child an `ecmascript` parent hands its
    // values to as JSON; a `sce-static` parent has no way to give it one.
    if info
        .candidates
        .iter()
        .any(|c| (!is_ecma && c.child_needs_script_engine) || c.child_declares_host_duties)
    {
        return Some(
            "an <invoke srcexpr> with a candidate that runs a script engine or states a duty"
                .to_string(),
        );
    }
    None
}
