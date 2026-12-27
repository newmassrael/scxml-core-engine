// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C++ spelling of the walks over a composed value ([`super`])
//! (docs/adr/0086, section 7.1, the C++ row), and the checks a C++ raise seam
//! runs over a host's value before it encodes it (section 5.4).
//!
//! | `list<T>[N]` | `string[N]` / `bytes[N]` | `optional<T>` | record |
//! |---|---|---|---|
//! | `OwnedList<T, N, S>` | `OwnedText<N, S>` / `OwnedBytes<N, S>` | `std::optional<T>` | the machine's struct |
//!
//! Each bounded type is the forge runtime's (`sce/forge/bounded.h`), its bound
//! and the storage `S` it holds its elements in in its type (sections 7.4 and
//! 16.12, [`CppPlace`]), as the Rust row's are: a value past it is no
//! value of the type, so a host cannot build one, and a copy into a place of a
//! larger bound widens by type. Two places of one type are copied by the assignment,
//! which copies a list by value at every depth.

use std::collections::BTreeSet;

use super::*;
use crate::forge::schema_unit_type::{
    cpp_storage_arguments, record_holds_storage, union_holds_storage,
};

/// The namespace of the forge runtime's bounded types and checked
/// constructions (`sce/forge/bounded.h`, `sce/forge/algorithm.h`).
pub const CPP_FORGE: &str = "::SCE::Forge";

/// The storage a generated C++ machine holds each bounded value in where its
/// deployment names no other for the place (docs/adr/0086, section 16.12), the
/// last argument of each of its types: the value itself, so a machine that is
/// built allocates nothing for what its variables hold.
pub const CPP_MACHINE_STORAGE: &str = "::SCE::Forge::Inline";

/// The storage a value of a C++ codec and a message of a test hold their
/// elements in, and a place of a machine its deployment names `grown`
/// (docs/adr/0086, section 16.12): the runtime's `Heap`, a `std::string` or a
/// `std::vector` that grows to the bound.
pub const CPP_GROWN_STORAGE: &str = "::SCE::Forge::Heap";

/// The storage a generated C++ algorithm holds the lists, texts and byte strings
/// it builds and returns in, and names the records it reads and returns in
/// (docs/adr/0086, section 16.12): the value itself, so a call allocates nothing.
pub const CPP_ALGORITHM_STORAGE: &str = "::SCE::Forge::Inline";

/// The storage parameter of a record or a union a C++ schema unit declares
/// (docs/adr/0086, section 16.12): every list, text and byte string of it lies
/// in the storage its holder names, and none is named by default.
pub const CPP_UNIT_STORAGE: &str = "SceStorage";

/// The type of a list of at most `max` values held in `elem`, in `storage`.
pub fn cpp_owned_list(elem: &str, max: u32, storage: &str) -> String {
    format!("{CPP_FORGE}::OwnedList<{elem}, {max}, {storage}>")
}

/// The type of a text of at most `max` bytes, in `storage`.
pub fn cpp_owned_text(max: u32, storage: &str) -> String {
    format!("{CPP_FORGE}::OwnedText<{max}, {storage}>")
}

/// The type of a byte string of at most `max` bytes, in `storage`.
pub fn cpp_owned_bytes(max: u32, storage: &str) -> String {
    format!("{CPP_FORGE}::OwnedBytes<{max}, {storage}>")
}

/// The type a generated C++ algorithm builds and returns a list of at most
/// `max` values held in `elem` in, and the type an adapter hands one across a
/// call in.
pub fn cpp_algorithm_list(elem: &str, max: u32) -> String {
    cpp_owned_list(elem, max, CPP_ALGORITHM_STORAGE)
}

/// The list `from`, a `Bounded`, with each element `item` of it copied by
/// `element` into a value held in `elem`: a list of the bound of `from` in the
/// storage of [`cpp_algorithm_list`], what an adapter makes of a list of records
/// it hands an algorithm or takes back from one.
pub fn cpp_algorithm_list_mapped(elem: &str, from: &str, item: &str, element: &str) -> String {
    format!(
        "{CPP_FORGE}::widenedMap<{elem}, {CPP_ALGORITHM_STORAGE}>({from}, [&](const auto &{item}) \
         {{ return {element}; }})"
    )
}

/// The type a generated C++ algorithm builds and returns a byte string of at
/// most `max` bytes in.
pub fn cpp_algorithm_bytes(max: u32) -> String {
    cpp_owned_bytes(max, CPP_ALGORITHM_STORAGE)
}

/// The type a generated C++ algorithm holds a text of at most `max` bytes in: a
/// local of the body, the text it builds, and the one it returns.
pub fn cpp_algorithm_text(max: u32) -> String {
    cpp_owned_text(max, CPP_ALGORITHM_STORAGE)
}

/// How a C++ machine holds the value of a place (docs/adr/0086, section 16.12):
/// in the machine itself, as every place of a machine whose deployment names none
/// `grown` is, or, at every depth, in the storage that grows. The types two places
/// of one written type are held in are one C++ type where the two are held alike
/// (section 7.4), and otherwise two, of which the machine stores a value of either
/// in the other by the forge runtime's `store`.
#[derive(Debug, Clone, Copy)]
pub struct CppPlace<'a> {
    /// The names, as a place held in the machine itself names them, of the records
    /// and unions of the machine that are two types, one for each storage
    /// ([`CppTwins`]): `None` in a machine no place of which grows, whose every
    /// value is held in one storage.
    twice: Option<&'a BTreeSet<String>>,
    /// Whether the place grows.
    grown: bool,
}

impl<'a> CppPlace<'a> {
    /// A place of a machine no place of which grows.
    pub const IN_PLACE: CppPlace<'static> = CppPlace {
        twice: None,
        grown: false,
    };

    /// Whether the machine holds places of both storages, so that a value written to
    /// a place may be held in the other one.
    pub(crate) fn mixed(self) -> bool {
        self.twice.is_some()
    }

    /// Whether `ty`, a type of this place's, is one of two the machine declares for
    /// one record or union, a type for each storage.
    pub(crate) fn is_twin(self, ty: &str) -> bool {
        self.twice
            .is_some_and(|twice| twice.contains(ty.strip_suffix(CPP_GROWN_SUFFIX).unwrap_or(ty)))
    }

    /// The storage each bounded value of the place names.
    pub(crate) fn storage(self) -> &'static str {
        if self.grown {
            CPP_GROWN_STORAGE
        } else {
            CPP_MACHINE_STORAGE
        }
    }

    /// The type of a list of at most `max` values held in `elem`, a type of the
    /// place's.
    pub(crate) fn list(self, elem: &str, max: u32) -> String {
        cpp_owned_list(elem, max, self.storage())
    }

    /// The type of a text of at most `max` bytes.
    pub(crate) fn text(self, max: u32) -> String {
        cpp_owned_text(max, self.storage())
    }

    /// The type of a byte string of at most `max` bytes.
    pub(crate) fn bytes(self, max: u32) -> String {
        cpp_owned_bytes(max, self.storage())
    }

    /// The type of the record `alias` of the machine `machine`: one name for a
    /// record that holds nothing a storage keeps, wherever it is held.
    pub(crate) fn record(self, machine: &str, alias: &str) -> String {
        self.named(cpp_record_name(machine, alias))
    }

    /// The type of the union the document `name` declares.
    pub(crate) fn union(self, machine: &str, name: &str) -> String {
        self.named(cpp_union_name(machine, name))
    }

    /// The type of the record or the union `ty` names where it is held in the
    /// machine itself.
    fn named(self, ty: String) -> String {
        let twin = self.twice.is_some_and(|twice| twice.contains(&ty));
        if self.grown && twin {
            format!("{ty}{CPP_GROWN_SUFFIX}")
        } else {
            ty
        }
    }
}

/// What the name of a record or a union of a C++ machine ends in where the type
/// holds its texts, byte strings and lists in the storage that grows and the
/// machine holds a value of it in itself as well.
const CPP_GROWN_SUFFIX: &str = "Grown";

/// The name of the record `alias` of the C++ machine `machine`, held in the machine
/// itself.
fn cpp_record_name(machine: &str, alias: &str) -> String {
    format!(
        "{machine}{}Record",
        crate::letter_case::to_pascal_case(alias.to_string())
    )
}

/// The name of the union of the document `name`, held in the machine itself.
fn cpp_union_name(machine: &str, name: &str) -> String {
    format!(
        "{machine}{}Union",
        crate::letter_case::to_pascal_case(name.to_string())
    )
}

/// The records and unions a C++ machine holds that hold a text, a byte string or a
/// list at any depth, each under the name of the type a place held in the machine
/// itself has: the ones that are two types in a machine some place of which grows
/// (docs/adr/0086, section 16.12). `None` in a machine no place of which grows.
#[derive(Debug, Clone)]
pub struct CppTwins(Option<BTreeSet<String>>);

impl CppTwins {
    /// Those of the machine `machine`, generated from `model`.
    pub fn of(model: &crate::model::SCXMLModel, machine: &str) -> Self {
        if model.grown.is_empty() {
            return Self(None);
        }
        let records = StatechartRecords::of(model);
        let held = records
            .scope
            .records
            .iter()
            .filter(|(_, record)| record_holds_storage(record))
            .map(|(alias, _)| cpp_record_name(machine, alias));
        let unions = records
            .unions
            .values()
            .filter(|union| union_holds_storage(union))
            .map(|union| cpp_union_name(machine, &union.name));
        Self(Some(held.chain(unions).collect()))
    }

    /// How a place of the machine holds its value; `grown` tells whether the
    /// machine's deployment lets the place grow.
    pub fn place(&self, grown: bool) -> CppPlace<'_> {
        CppPlace {
            twice: self.0.as_ref(),
            grown,
        }
    }
}

/// The function a C++ machine declares beside the record `ty`, one of two types of
/// it ([`CppPlace::is_twin`]), that stores a value of either in a place of `ty`,
/// each of the fields `fields` by the forge runtime's `store`, which finds the
/// function by the type of the place (docs/adr/0086, section 16.12).
pub fn cpp_record_store<'f>(ty: &str, fields: impl IntoIterator<Item = &'f str>) -> String {
    let stores: String = fields
        .into_iter()
        .map(|id| format!("    {CPP_FORGE}::store(to.{id}, from.{id});\n"))
        .collect();
    format!(
        "/// Store in `to` the value `from` holds, a `{ty}` or the same record held in the \
         other\n/// storage.\ntemplate <typename SceFrom> void sceStore({ty} &to, const SceFrom \
         &from) {{\n{stores}}}"
    )
}

/// The type a host of a C++ machine reads a text it holds through
/// (docs/adr/0086, section 16.12): a view of the machine's own bytes, which
/// copies none and through which no host writes one.
pub const CPP_HELD_TEXT_VIEW: &str = "::std::string_view";

/// ... a byte string of at most `max` bytes, the view the forge runtime gives
/// every codec's, its bound in its type.
pub fn cpp_held_bytes_view(max: u32) -> String {
    format!("{CPP_FORGE}::Bytes<{max}>")
}

/// ... and a list of at most `max` values held in `elem`.
pub fn cpp_held_list_view(elem: &str, max: u32) -> String {
    format!("{CPP_FORGE}::List<{elem}, {max}>")
}

/// The C++ spellings of the walks, for the machine `machine` (section 7.1, the
/// C++ row): the runtime's `EventPayloadValue` (`common/EventPayloadLift.h`)
/// reads each constructor, and its writers write them into `carrier`.
///
/// A C++ reader fills a place and answers its refusal, so a reader here is a
/// lambda of the value and the place (`CPP_READER`), which the reader of
/// the part that holds it hands to the runtime's combinator (`readList`,
/// `readOptional`, `readRecord`); the place's type is deduced, so no reader
/// names one. A writer and a copy walk a list by a range `for` and a value
/// that may be absent by its `has_value`, each in a lambda the value is handed
/// to as its argument. A binding of a nested lambda is its own parameter or
/// local, which hides its holder's of the same name: the holder's value was
/// handed in before the inner one is bound, and each part reads its own.
pub struct CppComposed<'a> {
    pub machine: &'a str,
    pub carrier: CppCarrier,
    /// How the place the walked value is written to, or read into, holds it.
    pub held: CppPlace<'a>,
}

/// What a C++ writer spells a composed value into: one walk of the value's
/// type, written as the carrier the place that takes it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CppCarrier {
    /// The JSON text itself, by the runtime's `EventPayloadFields::json`,
    /// `list` and `record`: what the inject seam writes as the event's `data`
    /// beside the typed carrier (section 3.1).
    Json,
    /// The `ScriptValue` a `<send>` holds each param in
    /// (`StaticTarget::wire_value`) until `EventDataHelper::buildEventDataJson`
    /// writes them as one JSON object: a list as a `ScriptArray` of its
    /// elements, a record as a `ScriptObject` of its fields, whose keys the
    /// writer orders by their bytes at every depth, an absent value as
    /// `ScriptNull`, and every scalar as a `<send>`'s scalar param is (section
    /// 5.3; ARCHITECTURE.md, "JSON Object Key Order").
    Wire,
}

/// The namespace of the C++ runtime's payload reader, writers and checks
/// (`sce/include/common/EventPayloadLift.h`).
const CPP_COMMON: &str = "::SCE::Common";

/// The name a C++ reader binds the value it reads to: the first parameter of
/// [`CPP_READER`].
const CPP_READ_BINDING: &str = "sceValue";

/// The head of every C++ reader: a lambda of the value it reads and the place
/// it fills, whose type is deduced where the runtime's combinator hands it
/// one, answering the refusal of a value outside its type, empty where it
/// filled the place.
const CPP_READER: &str = "[&](const ::SCE::Common::EventPayloadValue &sceValue, auto &sceInto) \
                          -> ::SCE::Common::EventPayloadRefusal";

/// The name a C++ writer binds an element or a present value to.
const CPP_ELEMENT_BINDING: &str = "sceElement";

/// The name a C++ copy binds an element or a present value to.
const CPP_COPY_BINDING: &str = "sceCopied";

/// The method a C++ union answers the value of its tag's enum by, whatever key
/// the tag is written under (docs/adr/0092, section 7, the C++ row: `kind()`
/// from the alternative's index), on a machine's union as on a unit's.
pub const CPP_UNION_KIND: &str = "kind";

/// The member of a C++ union that holds its `std::variant` of one alternative
/// per case, on a machine's union as on a unit's.
pub const CPP_UNION_CASES: &str = "cases";

/// The member of a C++ union's alternative that holds the case's record, on a
/// machine's union as on a unit's.
pub const CPP_CASE_VALUE: &str = "value";

/// The statement a C++ union's reads end in where the narrowing proved the
/// value is in none of the cases the read takes apart: the one statement no
/// path reaches, which ends the process rather than read another case's
/// storage, as Rust's `unreachable!()` and Go's `panic` do.
pub const CPP_UNREACHED: &str = "::std::abort();";

/// The identifier of the case `variant` of a C++ union: the struct of its
/// alternative, nested in the union's struct and named as the tag's enum
/// names the variant (docs/adr/0092, section 7 items 1 and 2), on a machine's
/// union as on a unit's.
pub fn cpp_case_ident(variant: &str) -> String {
    crate::forge::enum_naming::variant_ident(crate::language::Language::Cpp, "", variant)
}

/// The read of the record of the case `variant` where a test proved it, on a
/// machine's union as on a unit's.
pub fn cpp_case_read(variant: &str) -> String {
    format!(
        "proven{}",
        crate::letter_case::to_pascal_case(variant.to_string())
    )
}

/// The read of a field several cases share ([`SharedFieldDef`]) on a machine's
/// union.
fn cpp_shared_read(field: &str) -> String {
    format!(
        "provenField{}",
        crate::letter_case::to_pascal_case(field.to_string())
    )
}

/// The accessor of the reference a write of what the read `read` answers (a
/// case's record, a shared field) goes through (docs/adr/0092, section 6.1
/// item 6).
fn cpp_place_of(read: &str) -> String {
    format!("{read}Place")
}

/// A C++ string literal of `text`.
fn cpp_literal(text: &str) -> String {
    format!(
        "\"{}\"",
        crate::literal_escape::escape_cpp(text.to_string())
    )
}

/// The C++ spelling of what follows a union's value to read `member` where it
/// may be in the cases `left` ([`ComposedSpelling::union_member`]), as
/// [`union_member_of`] reads it: the tag's method; the field of the one case
/// left, through that case's proven read; or the accessor of a field several
/// cases share. `Err` as [`union_member_of`]'s.
pub fn cpp_union_member(
    union: &ScopedUnion,
    left: &[&ScopedCase],
    member: &str,
) -> Result<String, String> {
    Ok(match union_member_of(union, left, member)? {
        UnionMember::Tag => format!("{CPP_UNION_KIND}()"),
        UnionMember::Case(case) => format!("{}().{member}", cpp_case_read(&case.variant.name)),
        UnionMember::Shared => format!("{}()", cpp_shared_read(member)),
    })
}

/// The C++ read of `member` of the union value `holder`, a parameter or a local
/// of an algorithm spelled as C++ names it, whose type `ty` is the struct the
/// union's own unit declares (docs/adr/0092, section 7, the C++ row, and
/// Landing order step 5), where the value may be in the cases `left`, as
/// [`unit_union_member_of`] classifies it: the tag by `kind()`, which the
/// unit's struct answers whatever key the tag is written under; the field of
/// the one case left, through that case's proven read; or the field the cases
/// left each declare, read by a lambda called where it is written, which takes
/// each case left apart by `std::get_if` on its alternative and returns the
/// field, and whose end the narrowing proved is never reached
/// ([`CPP_UNREACHED`]). The lambda's result is deduced from its returns, which
/// [`unit_union_member_of`] proved are of one type. A case's record is the
/// payload struct its event schema's unit declares, whose fields are named as
/// the schema writes them ([`crate::forge::local_spelling::event_schema_field_ident`]).
/// `Err` as [`unit_union_member_of`]'s.
pub fn cpp_unit_union_read(
    holder: &str,
    ty: &str,
    union: &ScopedUnion,
    left: &[&ScopedCase],
    member: &str,
) -> Result<String, String> {
    let field = crate::forge::local_spelling::event_schema_field_ident(
        member,
        crate::language::Language::Cpp,
    );
    Ok(match unit_union_member_of(union, left, member)? {
        UnionMember::Tag => format!("{holder}.{CPP_UNION_KIND}()"),
        UnionMember::Case(case) => {
            format!("{holder}.{}().{field}", cpp_case_read(&case.variant.name))
        }
        UnionMember::Shared => {
            let arms: String = left
                .iter()
                .map(|case| {
                    format!(
                        "if (const auto *sceCase = ::std::get_if<{ty}::{}>(&{holder}.\
                         {CPP_UNION_CASES})) {{ return sceCase->{CPP_CASE_VALUE}.{field}; }} ",
                        cpp_case_ident(&case.variant.name)
                    )
                })
                .collect();
            format!("[&]() {{ {arms}{CPP_UNREACHED} }}()")
        }
    })
}

/// The check of a C++ value of `ty`, written in the scope `within` names, at
/// `value`, named `path` (an expression of a `std::string`): an expression of
/// type `std::string` that is the refusal, naming the path to the place, of a
/// list short of the lower count its type states at any depth, and empty
/// where there is none (docs/adr/0086, sections 5.4 and 15.6). One call of the
/// runtime's `EventPayloadBounds::listWithin` per list that states a lower
/// count, of `list` per list whose elements hold one, and of `optional` for a
/// value that may be absent, the check of an element or a present value
/// inside the lambda the call hands it to, its parameters named by their
/// `depth`; a record is checked field by field where it stands, at the path of
/// each field below its own. `None` for a type that holds no lower count at
/// any depth.
///
/// A text's, a byte string's and a list's upper bound is its type's
/// (`OwnedText`, `OwnedBytes`, `OwnedList`; section 7.4), so a host cannot
/// build a value past one, and nothing checks it again. A lower count is held
/// by no type, as on every backend, so a C++ raise seam runs this check over
/// the payload a host hands it before it encodes it.
fn cpp_bound_check(
    ty: &ValueType,
    within: Option<&str>,
    path: &str,
    value: &str,
    depth: usize,
    records: &dyn RecordEnv,
) -> Result<Option<String>, String> {
    let bounds = format!("{CPP_COMMON}::EventPayloadBounds");
    let (inner_path, inner_value) = (format!("scePath{depth}"), format!("sceValue{depth}"));
    // The lambda the runtime hands a part to, at the part's own path.
    let part = |inner: &str| {
        format!(
            "[&](const ::std::string &{inner_path}, const auto &{inner_value}) -> ::std::string \
             {{ return {inner}; }}"
        )
    };
    Ok(match ty {
        // The bound is the type's (section 7.4).
        ValueType::Text { .. } | ValueType::Bytes { .. } => None,
        // docs/adr/0149, D3: what a regular expression is beside its bound is
        // held by no type, so one a host builds is checked where it is made,
        // as one a decode reads is.
        ValueType::Regexp { max } => Some(format!(
            "{bounds}::regexp({path}, {value}, {}u, {}u)",
            max.max,
            crate::forge::regexp_literal::nfa_state_bound()
        )),
        // A lower count is held whatever the elements are, an element with
        // nothing of its own to check handed to a lambda that checks nothing;
        // a list without one is walked only for an element that holds one.
        ValueType::List { elem, max } => {
            let inner =
                cpp_bound_check(elem, within, &inner_path, &inner_value, depth + 1, records)?;
            match (max.min, inner) {
                (0, None) => None,
                (0, Some(inner)) => Some(format!(
                    "{bounds}::list({path}, {value}, {}u, {})",
                    max.max,
                    part(&inner)
                )),
                (least, inner) => {
                    let each = inner.map_or_else(
                        || {
                            "[](const ::std::string &, const auto &) -> ::std::string { return {}; }"
                                .to_string()
                        },
                        |inner| part(&inner),
                    );
                    Some(format!(
                        "{bounds}::listWithin({path}, {value}, {least}u, {}u, {each})",
                        max.max
                    ))
                }
            }
        }
        // An absent value holds nothing to check; a present one is checked at
        // the place's own path, which the runtime hands the lambda.
        ValueType::Optional { elem } => {
            let Some(inner) =
                cpp_bound_check(elem, within, &inner_path, &inner_value, depth + 1, records)?
            else {
                return Ok(None);
            };
            Some(format!(
                "{bounds}::optional({path}, {value}, {})",
                part(&inner)
            ))
        }
        ValueType::Record { alias } => {
            let held = records.record(within, alias)?;
            let mut checks = Vec::new();
            for field in &held.schema.fields {
                let below = format!(
                    "{path} + \"/{}\"",
                    crate::literal_escape::escape_cpp(field.id.clone())
                );
                if let Some(check) = cpp_bound_check(
                    &field.sce_type,
                    Some(held.alias),
                    &below,
                    &format!("{value}.{}", field.id),
                    depth,
                    records,
                )? {
                    checks.push(check);
                }
            }
            match checks.as_slice() {
                [] => None,
                [one] => Some(one.clone()),
                many => {
                    let each: String = many
                        .iter()
                        .map(|check| {
                            format!(
                                "sceRefused = {check}; if (!sceRefused.empty()) {{ return \
                                 sceRefused; }} "
                            )
                        })
                        .collect();
                    Some(format!(
                        "[&]() -> ::std::string {{ ::std::string sceRefused; {each}return \
                         sceRefused; }}()"
                    ))
                }
            }
        }
        ValueType::Scalar(_) | ValueType::Decimal(_) => None,
        // The record of the case the value is in, checked as a record is, at
        // the union's own path: a field of a case stands at the union's place
        // (docs/adr/0092, section 2.1). The case is told by its alternative,
        // which the union's `std::variant` holds in the tag enum's order, so
        // the check names no type. A case whose record holds no lower count,
        // and an empty case, check nothing.
        ValueType::Union { alias } => {
            let held = records.union(within, alias)?;
            let case_value = format!("sceCase{depth}");
            let mut arms = String::new();
            for (index, case) in held.union.cases.iter().enumerate() {
                let Some(record) = &case.record else {
                    continue;
                };
                if let Some(check) = cpp_bound_check(
                    &ValueType::Record {
                        alias: record.clone(),
                    },
                    Some(held.key.as_str()),
                    path,
                    &format!("{case_value}->{CPP_CASE_VALUE}"),
                    depth + 1,
                    records,
                )? {
                    arms.push_str(&format!(
                        "if (const auto *{case_value} = ::std::get_if<{index}>(&({value}).\
                         {CPP_UNION_CASES})) {{ return {check}; }} "
                    ));
                }
            }
            (!arms.is_empty()).then(|| format!("[&]() -> ::std::string {{ {arms}return {{}}; }}()"))
        }
        // docs/adr/0108, D7: no payload holds a map, which has no wire form.
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(crate::forge::value_type::map_unlowered(&ty.to_string()))
        }
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
        // docs/adr/0163, "Amendment (2026-12-25)", A5: C++ serves no
        // JSON object of no schema.
        ValueType::JsonObject(_) => {
            return Err(crate::forge::value_type::json_object_unserved_on(
                &ty.to_string(),
                crate::language::Language::Cpp,
            ))
        }
        // docs/adr/0164, D13: no lowering holds a value of a member of an
        // inductive document yet.
        ValueType::Inductive { .. } => {
            return Err(crate::forge::value_type::inductive_unlowered(
                &ty.to_string(),
            ))
        }
    })
}

/// The checks a C++ raise seam runs over the fields of the payload a host
/// hands it, each a parameter of the seam named by the field's id, before it
/// encodes any of it ([`cpp_bound_check`]): one expression of type
/// `std::string` per field whose type holds a bound at any depth, in the
/// schema's order, the path of each the field's id. A field of `lent` is a
/// byte string held as the view of a slot (docs/adr/0233, D9 step 2), whose
/// bound the decode of its frame held, and has none.
pub fn cpp_raise_checks(
    held: HeldRecord<'_>,
    records: &dyn RecordEnv,
    lent: &std::collections::BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let mut checks = Vec::new();
    for field in held
        .schema
        .fields
        .iter()
        .filter(|field| !lent.contains(&field.id))
    {
        let path = format!(
            "::std::string(\"{}\")",
            crate::literal_escape::escape_cpp(field.id.clone())
        );
        if let Some(check) = cpp_bound_check(
            &field.sce_type,
            Some(held.alias),
            &path,
            &field.id,
            0,
            records,
        )? {
            checks.push(check);
        }
    }
    Ok(checks)
}

impl CppComposed<'_> {
    /// The runtime's JSON of the scalar `value`, at the spelling its type
    /// deserves (`EventPayloadFields::json`).
    fn json(value: &str) -> String {
        format!("{CPP_COMMON}::EventPayloadFields::json({value})")
    }
}

impl ComposedSpelling for CppComposed<'_> {
    fn scalar_type(&self, ty: &SceType) -> String {
        crate::forge::type_spelling::cpp_type(ty).to_string()
    }
    // The C++ row of section 7.1: the forge runtime's bounded storage, `N` on
    // the type (section 7.4), which the reader fills and a host builds through
    // the type's own checked constructions.
    fn text_type(&self, max: u32) -> String {
        self.held.text(max)
    }
    fn bytes_type(&self, max: u32) -> String {
        self.held.bytes(max)
    }
    // The one C++ spelling of a value that may be absent (docs/adr/0055,
    // section 5).
    fn optional_type(&self, elem: &str) -> String {
        format!("std::optional<{elem}>")
    }
    fn list_type(&self, elem: &str, max: u32) -> String {
        self.held.list(elem, max)
    }
    // The name a statechart's record variable of the same schema is held in
    // (`StaticTarget::record_type`), so a record a payload holds is the type a
    // variable holds.
    fn record_type(&self, alias: &str) -> String {
        self.held.record(self.machine, alias)
    }
    // Plain data by the record rule: a struct of the schema's fields in the
    // schema's order, each named as the schema names it, which is how a read
    // names it, and which a host builds by position in that order
    // (docs/adr/0059, section 5). Every upper bound is held by a member's type
    // (section 7.4); a list's lower count, which no type holds, is checked by
    // the raise seam that takes one before it sends it (section 5.4), so no
    // check is declared beside it.
    fn record_def(
        &self,
        ty: &str,
        alias: &str,
        fields: &[(String, String)],
        _checks: &[String],
    ) -> String {
        let members: String = fields
            .iter()
            .map(|(id, ty)| format!("    {ty} {id};\n"))
            .collect();
        let store = if self.held.is_twin(ty) {
            let fields = fields.iter().map(|(id, _)| id.as_str());
            format!("\n\n{}", cpp_record_store(ty, fields))
        } else {
            String::new()
        };
        format!(
            "/// SCE Accepted Subset §2.15: a `record:{alias}` value that holds a composed\n\
             /// value (docs/adr/0086), built by position in the schema's order; each\n\
             /// member's type holds its bound.\n\
             struct {ty} {{\n{members}}};{store}"
        )
    }

    fn read_binding(&self) -> &'static str {
        CPP_READ_BINDING
    }
    // The width is the place's own type, which the runtime's reader is
    // instantiated at, so a field widened in its schema cannot keep being read
    // at the old width.
    fn read_scalar(&self, ty: &SceType, _value: &str) -> String {
        let read = match ty {
            SceType::Uint64 | SceType::Int64 => "readWide",
            SceType::Float32 | SceType::Float64 => "readFloating",
            SceType::Bool => "readBool",
            SceType::Uint8
            | SceType::Uint16
            | SceType::Uint32
            | SceType::Int8
            | SceType::Int16
            | SceType::Int32 => "readInteger",
            SceType::String | SceType::Bytes | SceType::Enum(_) => unreachable!(
                "a text, a byte string and an enum are cases of their own in the walk, never \
                 a scalar of a value type"
            ),
        };
        format!("{CPP_READER} {{ return sceValue.{read}(sceInto); }}")
    }
    // The variant whose declared name the wire carries; a name the enum does
    // not declare is refused with the code and pointer of the refusal.
    fn read_enum(&self, held: &MachineEnum, _value: &str) -> String {
        let arms: String = held
            .variants
            .iter()
            .map(|(declared, ident)| {
                format!(
                    "if (sceName == \"{}\") {{ sceInto = {}::{ident}; return {{}}; }} ",
                    crate::literal_escape::escape_cpp(declared.clone()),
                    held.ty
                )
            })
            .collect();
        format!(
            "{CPP_READER} {{ ::std::string sceName; {CPP_COMMON}::EventPayloadRefusal sceNamed = \
             sceValue.readName(sceName); if (!sceNamed.empty()) {{ return sceNamed; }} {arms}return \
             sceValue.unknownVariant(sceName, \"{}\"); }}",
            crate::literal_escape::escape_cpp(held.alias.clone())
        )
    }
    fn read_text(&self, max: u32, _value: &str) -> String {
        format!("{CPP_READER} {{ return sceValue.readText({max}u, sceInto); }}")
    }
    fn read_regexp(&self, max: u32, states: u32, _value: &str) -> String {
        format!("{CPP_READER} {{ return sceValue.readRegexp({max}u, {states}u, sceInto); }}")
    }
    fn read_bytes(&self, max: u32, _value: &str) -> String {
        format!("{CPP_READER} {{ return sceValue.readBytes({max}u, sceInto); }}")
    }
    fn read_optional(&self, _value: &str, elem: &str, _elem_ty: &str) -> String {
        format!("{CPP_READER} {{ return sceValue.readOptional(sceInto, {elem}); }}")
    }
    // The bound, and a lower count where the type states one, are held before
    // any element is read (docs/adr/0086, section 15.5).
    fn read_list(&self, _value: &str, least: u32, max: u32, elem: &str, _elem_ty: &str) -> String {
        if least == 0 {
            format!("{CPP_READER} {{ return sceValue.readList({max}u, sceInto, {elem}); }}")
        } else {
            format!(
                "{CPP_READER} {{ return sceValue.readListWithin({least}u, {max}u, sceInto, {elem}); \
                 }}"
            )
        }
    }
    // Each field read into the struct in the schema's order by its own reader,
    // the first refusal returned as it is; a field a later revision added is
    // read out of the defaults where the value lacks it.
    fn read_record(
        &self,
        _value: &str,
        defaults: Option<&str>,
        _ty: &str,
        fields: &[(String, String)],
    ) -> String {
        let defaults = defaults.map_or_else(
            || "nullptr".to_string(),
            |json| {
                format!(
                    "\"{}\"",
                    crate::literal_escape::escape_cpp(json.to_string())
                )
            },
        );
        // A record of no fields fills nothing of its place.
        if fields.is_empty() {
            return format!(
                "{CPP_READER} {{ (void)sceInto; return sceValue.readRecord({defaults}, [](const \
                 {CPP_COMMON}::EventPayloadFields &) -> {CPP_COMMON}::EventPayloadRefusal {{ \
                 return {{}}; }}); }}"
            );
        }
        let members: String = fields
            .iter()
            .map(|(id, read)| {
                format!(
                    "sceRefused = sceFields.value(\"{}\", sceField); if (!sceRefused.empty()) {{ \
                     return sceRefused; }} sceRefused = ({read})(sceField, sceInto.{id}); if \
                     (!sceRefused.empty()) {{ return sceRefused; }} ",
                    crate::literal_escape::escape_cpp(id.clone())
                )
            })
            .collect();
        format!(
            "{CPP_READER} {{ return sceValue.readRecord({defaults}, [&](const \
             {CPP_COMMON}::EventPayloadFields &sceFields) -> {CPP_COMMON}::EventPayloadRefusal {{ \
             {CPP_COMMON}::EventPayloadValue sceField; {CPP_COMMON}::EventPayloadRefusal \
             sceRefused; {members}return {{}}; }}); }}"
        )
    }

    fn write_binding(&self, _depth: usize) -> String {
        CPP_ELEMENT_BINDING.to_string()
    }
    fn write_scalar(&self, ty: &SceType, held: &Held) -> String {
        let value = &held.text;
        let wide = matches!(ty, SceType::Uint64 | SceType::Int64);
        match self.carrier {
            // The one spelling of a payload field on the wire the inject seam
            // of a schema of entries writes too: a 64-bit integer as the text
            // of its digits.
            CppCarrier::Json if wide => Self::json(&format!("::std::to_string({value})")),
            CppCarrier::Json => Self::json(value),
            // As a scalar param is (`StaticTarget::wire_value`): an integer of
            // at most 32 bits widened to `int64_t` and a real to `double`,
            // both exactly, and a 64-bit integer as the text of its digits.
            CppCarrier::Wire => match ty {
                SceType::Uint8
                | SceType::Uint16
                | SceType::Uint32
                | SceType::Int8
                | SceType::Int16
                | SceType::Int32 => format!(
                    "ScriptValue(std::in_place_type<int64_t>, static_cast<int64_t>({value}))"
                ),
                SceType::Uint64 | SceType::Int64 => {
                    format!("ScriptValue(std::in_place_type<std::string>, std::to_string({value}))")
                }
                SceType::Float32 | SceType::Float64 => {
                    format!("ScriptValue(std::in_place_type<double>, static_cast<double>({value}))")
                }
                SceType::Bool => format!("ScriptValue(std::in_place_type<bool>, {value})"),
                SceType::String | SceType::Bytes | SceType::Enum(_) => unreachable!(
                    "a text, a byte string and an enum are cases of their own in the walk, \
                     never a scalar of a value type"
                ),
            },
        }
    }
    // The machine's enum's `sceLogName` answers the name its document
    // declares.
    fn write_enum(&self, held: &Held) -> String {
        let name = format!("::std::string(sceLogName({}))", held.text);
        match self.carrier {
            CppCarrier::Json => Self::json(&name),
            CppCarrier::Wire => format!("ScriptValue(std::in_place_type<std::string>, {name})"),
        }
    }
    fn write_text(&self, held: &Held) -> String {
        match self.carrier {
            CppCarrier::Json => Self::json(&held.text),
            CppCarrier::Wire => format!(
                "ScriptValue(std::in_place_type<std::string>, {})",
                held.text
            ),
        }
    }
    // JSON has no byte string: it crosses as its byte-exact Latin-1 text,
    // which `EventPayloadFields::json` writes a `std::vector<uint8_t>` as.
    fn write_bytes(&self, held: &Held) -> String {
        match self.carrier {
            CppCarrier::Json => Self::json(&held.text),
            CppCarrier::Wire => format!(
                "ScriptValue(std::in_place_type<std::string>, ::SCE::Latin1Bytes::textOf({}))",
                held.text
            ),
        }
    }
    // The present value where there is one, and `null` where there is none,
    // as an absent scalar param is. The value is the argument of the lambda
    // that writes it, read once, so no binding inside it names a place
    // outside.
    fn write_optional(&self, held: &Held, elem: &str, _elem_ty: Option<&str>) -> String {
        let (result, absent) = match self.carrier {
            CppCarrier::Json => ("::std::string", "\"null\""),
            CppCarrier::Wire => ("ScriptValue", "ScriptValue(ScriptNull{})"),
        };
        format!(
            "[&](const auto &sceOptional) -> {result} {{ if (!sceOptional.has_value()) {{ return \
             {absent}; }} const auto &{CPP_ELEMENT_BINDING} = *sceOptional; return {elem}; }}({})",
            held.text
        )
    }
    // Each element written in the list's order.
    fn write_list(&self, held: &Held, elem: &str, _elem_ty: Option<&str>) -> String {
        match self.carrier {
            CppCarrier::Json => format!(
                "{CPP_COMMON}::EventPayloadFields::list({}, [&](const auto &{CPP_ELEMENT_BINDING}) \
                 -> ::std::string {{ return {elem}; }})",
                held.text
            ),
            CppCarrier::Wire => format!(
                "[&](const auto &sceList) -> ScriptValue {{ auto sceItems = \
                 ::std::make_shared<ScriptArray>(); for (const auto &{CPP_ELEMENT_BINDING} : \
                 sceList) {{ sceItems->elements.push_back({elem}); }} return \
                 ScriptValue(std::in_place_type<std::shared_ptr<ScriptArray>>, \
                 ::std::move(sceItems)); }}({})",
                held.text
            ),
        }
    }
    fn write_field(&self, held: &Held, field: &str) -> String {
        format!("{}.{field}", held.text)
    }
    // The runtime writes the keys ascending by their bytes at every depth
    // (ARCHITECTURE.md, "JSON Object Key Order"), `EventPayloadFields::record`
    // and the writer of a send's typed params alike.
    fn write_record(&self, fields: &[(String, String)]) -> String {
        let members: Vec<String> = fields
            .iter()
            .map(|(id, value)| {
                format!(
                    "{{\"{}\", {value}}}",
                    crate::literal_escape::escape_cpp(id.clone())
                )
            })
            .collect();
        let members = members.join(", ");
        match self.carrier {
            CppCarrier::Json => format!("{CPP_COMMON}::EventPayloadFields::record({{{members}}})"),
            CppCarrier::Wire => format!(
                "ScriptValue(std::in_place_type<std::shared_ptr<ScriptObject>>, \
                 ::std::make_shared<ScriptObject>(ScriptObject{{{members}}}))"
            ),
        }
    }
    // The count held first, by the `sce_failure_` a `<send>` declares for a
    // param that can fail and reads after it, then the list written.
    fn send_counted(&self, held: &Held, _field: &str, least: u32, sent: String) -> Option<String> {
        Some(format!(
            "[&]() -> ScriptValue {{ if ({}.size() < {least}u) {{ \
             sce_failure_.fail(::SCE::Forge::AlgorithmError::Precondition); }} return {sent}; }}()",
            held.text
        ))
    }

    fn copy_binding(&self) -> &'static str {
        CPP_COPY_BINDING
    }
    // C++ copies by value: an assignment of a list, a record or an optional
    // one copies every element at every depth, so the variable it is copied
    // into, which is appended to and emptied in place, shares nothing with
    // the place the value was taken from.
    fn copy_whole(&self, held: &Held, _plain: bool) -> String {
        held.text.clone()
    }
    // The fit was proven, and the widening of the runtime's bounded type
    // asserts it again by its bounds, so a copy the build did not prove does
    // not compile (docs/adr/0086, section 7.4).
    fn copy_text(&self, max: u32, held: &Held) -> String {
        format!("{}({})", self.held.text(max), held.text)
    }
    fn copy_bytes(&self, max: u32, held: &Held) -> String {
        format!("{}({})", self.held.bytes(max), held.text)
    }
    // In a machine that holds places of both storages, a value of the place's
    // type made by the runtime's `store`, whichever of the two holds the value
    // copied (section 16.12).
    fn copy_stored(&self, ty: &str, held: &Held) -> Option<String> {
        self.held
            .mixed()
            .then(|| format!("{CPP_FORGE}::stored<{ty}>({})", held.text))
    }
    // The value is the argument of the lambda that copies it, as a writer's
    // is.
    fn copy_optional(&self, held: &Held, elem: &str, elem_ty: &str) -> String {
        format!(
            "[&](const auto &sceOptional) -> std::optional<{elem_ty}> {{ if \
             (!sceOptional.has_value()) {{ return std::nullopt; }} const auto &{CPP_COPY_BINDING} \
             = *sceOptional; return {elem}; }}({})",
            held.text
        )
    }
    // A `T` converts to a `std::optional<T>` where one is expected.
    fn copy_present(&self, value: &str) -> String {
        value.to_string()
    }
    // Each element copied into the place's element type, in a list of the
    // copied list's own bound (`widenedMap`), which the place then takes by
    // widening, its own bound being at least that one (section 7.4).
    fn copy_list(&self, held: &Held, elem: &str, elem_ty: &str) -> String {
        format!(
            "{CPP_FORGE}::widenedMap<{elem_ty}, {}>({}, [&](const auto &{CPP_COPY_BINDING}) -> \
             {elem_ty} {{ return {elem}; }})",
            self.held.storage(),
            held.text
        )
    }

    // A record's unit names its fields as the schema does
    // ([`crate::forge::local_spelling::event_schema_field_ident`]).
    fn unit_field(&self, held: &Held, field: &str) -> Option<String> {
        Some(format!(
            "{}.{}",
            held.text,
            crate::forge::local_spelling::event_schema_field_ident(
                field,
                crate::language::Language::Cpp
            )
        ))
    }
    // The unit of a message holds a text, a byte string and a list as the
    // machine does, in the runtime's `OwnedText`, `OwnedBytes` and `OwnedList` of
    // one bound, but in the storage the message's type names
    // ([`CPP_GROWN_STORAGE`]) and not in the place's ([`CppPlace`]): so each is
    // copied into the place's own type of it, and a list, or a value that may be
    // absent of one of them, part by part. A number and a `bool`, and one that may be
    // absent, are one type in both.
    fn unit_whole(&self, held: &Held, ty: &ValueType) -> Option<String> {
        match ty {
            ValueType::Text { max } | ValueType::Regexp { max } => {
                Some(self.copy_text(max.max, held))
            }
            ValueType::Bytes { max } => Some(self.copy_bytes(max.max, held)),
            ValueType::Scalar(_) | ValueType::Optional { .. } => {
                Some(self.copy_whole(held, plain(ty)))
            }
            // A list is made part by part, and no unit of a message is asked for
            // any other of these whole.
            ValueType::List { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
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
    fn unit_entry_bytes(&self, max: u32, held: &Held) -> String {
        self.copy_bytes(max, held)
    }
    fn unit_made_by_parts(&self, unit: &UnitPart<'_>) -> bool {
        match unit.ty {
            ValueType::List { .. } => true,
            ValueType::Optional { elem } => !matches!(**elem, ValueType::Scalar(_)),
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => false,
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        }
    }
    // An element by the list's index, and the record of a case by the case's
    // proven read the union's unit declares, as an algorithm reads one
    // ([`cpp_unit_union_read`]).
    fn unit_element(&self, held: &Held, index: u32) -> Option<String> {
        Some(format!("{}[{index}]", held.text))
    }
    fn unit_case(&self, held: &Held, variant: &str) -> Option<String> {
        Some(format!("{}.{}()", held.text, cpp_case_read(variant)))
    }
    // A conditional over every variant the machine's enum declares, each the
    // unit's variant of the same declared name, as a value of an enum crosses
    // a call (`StaticTarget::enum_crossing`), in a lambda that reads the value
    // once.
    fn unit_enum(&self, machine: &MachineEnum, document: &str, held: &Held) -> Option<String> {
        use crate::language::Language;
        let unit = crate::forge::unit_names::enum_qualified_type(document, Language::Cpp);
        let mut arms: Vec<(String, String)> = machine
            .variants
            .iter()
            .map(|(declared, ident)| {
                (
                    crate::forge::enum_naming::variant_ref(
                        Language::Cpp,
                        &unit,
                        document,
                        declared,
                    ),
                    format!("{}::{ident}", machine.ty),
                )
            })
            .collect();
        let (_, last) = arms.pop()?;
        let chosen: String = arms
            .into_iter()
            .map(|(from, to)| format!("sceEnum == {from} ? {to} : "))
            .collect();
        Some(format!(
            "[&](const {unit} &sceEnum) -> {} {{ return {chosen}{last}; }}({})",
            machine.ty, held.text
        ))
    }
    // A `std::visit` of the unit's variant of cases by a struct of one
    // operator per case, as a union crosses a call (`cpp_union_crossing`), the
    // one that holds a record binding it, each answering the machine's case
    // of the same variant; `std::visit` asks for every alternative, so a case
    // either side gains is a build error. The unit's union is named in the
    // storage a message holds its values in ([`CPP_GROWN_STORAGE`]).
    fn unit_union(
        &self,
        held: &Held,
        union: &ScopedUnion,
        arms: &[UnitUnionArm],
    ) -> Option<String> {
        let unit = format!(
            "{}{}",
            crate::forge::unit_names::union_unit_type(&union.name, crate::language::Language::Cpp),
            cpp_storage_arguments(union_holds_storage(union), CPP_GROWN_STORAGE)
        );
        let ty = self.union_type(&union.name);
        let operators: String = arms
            .iter()
            .map(|arm| {
                let alternative = format!("{unit}::{}", cpp_case_ident(&arm.variant));
                if arm.holds_record {
                    format!(
                        "{ty} operator()(const {alternative} &sceCase) const {{ const auto \
                         &{CPP_COPY_BINDING} = sceCase.{CPP_CASE_VALUE}; return {}; }} ",
                        arm.value
                    )
                } else {
                    format!(
                        "{ty} operator()(const {alternative} &) const {{ return {}; }} ",
                        arm.value
                    )
                }
            })
            .collect();
        Some(format!(
            "[&]() -> {ty} {{ struct sceArms {{ {operators}}}; return ::std::visit(sceArms{{}}, \
             ({}).{CPP_UNION_CASES}); }}()",
            held.text
        ))
    }

    // A record that holds a composition carries its saved form in two
    // functions beside its struct, the names a record of entries' saved form
    // has (`<Type>ToSaved`, `<Type>FromSaved`, `StaticTarget::record_def`), so a
    // union's saved form reads one spelling for either: an object of its
    // fields keyed by their ids in the schema's order, each written and read
    // as its type says ([`cpp_saved_writer`], [`cpp_saved_reader`]), a list
    // held to its bound and to the lower count its type states.
    fn saved_record_ext(
        &self,
        alias: &str,
        records: &dyn RecordEnv,
        enums: &BTreeMap<String, MachineEnum>,
    ) -> Result<Option<String>, String> {
        let held = records.record(None, alias)?;
        let ty = self.record_type(alias);
        let mut writes = String::new();
        let mut reads = String::new();
        for field in &held.schema.fields {
            let key = cpp_literal(&field.id);
            let refused =
                |why: String| format!("the field `{}` of `{}`: {why}", field.id, held.schema.name);
            // The fields of the record name their types in its own document's scope.
            let within = Some(held.alias);
            let write = cpp_saved_writer(&field.sce_type, within, (records, enums), self, 0)
                .map_err(refused)?;
            let read = cpp_saved_reader(&field.sce_type, within, (records, enums), self)
                .map_err(refused)?;
            writes.push_str(&format!(
                "    members.set({key}, ({write})(value.{}));\n",
                field.id
            ));
            reads.push_str(&cpp_saved_field_read(&key, &field.id, &read));
        }
        Ok(Some(format!(
            "/// `value` as a saved state writes it.\ninline ::SCE::Saved::JsonValue {ty}ToSaved(const \
             {ty} &value) {{\n    ::SCE::Saved::JsonValue saved{{::SCE::Saved::JsonObject{{}}}};\n    \
             ::SCE::Saved::JsonObject &members = saved.asObject();\n{writes}    return \
             saved;\n}}\n\n/// The value a saved state \
             holds, read into `out`, refused unless it is one.\ninline void {ty}FromSaved(const \
             ::SCE::Saved::JsonValue &value, const std::string &what, {ty} &out) {{\n{reads}}}"
        )))
    }
    // The union's saved form is one object, its tag beside the fields of its
    // case (docs/adr/0092, section 6.1 item 7): written by the runtime's
    // `savedWriteUnion` over the record's own `<Record>ToSaved`, and read by
    // its tag first, which names the record the rest of the object is read
    // as; a tag the union has no case for is refused naming the union.
    fn saved_union_ext(
        &self,
        def: &UnionDef,
        key: &str,
        records: &dyn RecordEnv,
    ) -> Result<Option<String>, String> {
        let tag = cpp_literal(&records.union_of_key(key)?.union.tag);
        let ty = &def.ty;
        let mut writes = String::new();
        let mut reads = String::new();
        for case in &def.cases {
            let variant = cpp_literal(&case.variant);
            let alternative = format!("{ty}::{}", case.ident);
            match &case.record {
                Some(record) => {
                    writes.push_str(&format!(
                        "    if (const auto *held = ::std::get_if<{alternative}>(&value.\
                         {CPP_UNION_CASES})) {{\n        return \
                         ::SCE::Saved::savedWriteUnion({tag}, {variant}, \
                         {record}ToSaved(held->{CPP_CASE_VALUE}));\n    }}\n"
                    ));
                    reads.push_str(&format!(
                        "    if (tag == {variant}) {{\n        {record}FromSaved(value, what, \
                         out.{CPP_UNION_CASES}.emplace<{alternative}>().{CPP_CASE_VALUE});\n        \
                         return;\n    }}\n"
                    ));
                }
                None => {
                    writes.push_str(&format!(
                        "    if (::std::holds_alternative<{alternative}>(value.{CPP_UNION_CASES})) \
                         {{\n        return ::SCE::Saved::savedWriteUnion({tag}, {variant}, \
                         ::std::nullopt);\n    }}\n"
                    ));
                    reads.push_str(&format!(
                        "    if (tag == {variant}) {{\n        \
                         out.{CPP_UNION_CASES}.emplace<{alternative}>();\n        return;\n    }}\n"
                    ));
                }
            }
        }
        let name = crate::literal_escape::escape_cpp(def.name.clone());
        Ok(Some(format!(
            "/// `value` as a saved state writes it: its tag beside the fields of its case.\ninline \
             ::SCE::Saved::JsonValue {ty}ToSaved(const {ty} &value) {{\n{writes}    \
             {CPP_UNREACHED}\n}}\n\n/// The value a saved state holds, read into `out` by its tag \
             first, refused unless it is\n/// one of the cases of {name}.\ninline void \
             {ty}FromSaved(const ::SCE::Saved::JsonValue &value, const std::string &what, {ty} &out) \
             {{\n    const std::string tag = ::SCE::Saved::savedReadUnionTag(value, what, \
             {tag});\n{reads}    \
             ::SCE::Saved::detail::refuse(\"'\" + what + \"' (\" + tag + \") is not a case of \
             {name}\");\n}}"
        )))
    }

    // The aggregate built by position, every member given in the schema's order
    // its declaration stands in ([`ComposedSpelling::record_def`]), each named
    // beside its value as a record of entries' is.
    fn record_of(&self, ty: &str, fields: &[(String, String)]) -> Option<String> {
        Some(format!(
            "{ty}{{{}}}",
            crate::forge::value_spelling::cpp_positional_init(fields)
        ))
    }
    // The list's type value-initialized: the forge runtime's `OwnedList` that
    // holds nothing.
    fn empty_list(&self, ty: &str) -> Option<String> {
        Some(format!("{ty}{{}}"))
    }

    // The machine's own struct, beside its records (docs/adr/0092, section 7,
    // the C++ row): named by the union's document, so one union is one type of
    // the machine whichever alias names it.
    fn union_type(&self, name: &str) -> String {
        self.held.union(self.machine, name)
    }
    // The struct of the case's alternative, nested in the union's (section 7
    // items 1 and 2).
    fn union_case_ident(&self, variant: &str) -> String {
        cpp_case_ident(variant)
    }
    // The tag is read by the one method every union of a C++ unit and of a C++
    // machine answers it by, whatever key it is written under.
    fn union_tag_read(&self, _tag: &str) -> Option<String> {
        Some(CPP_UNION_KIND.to_string())
    }
    fn union_case_read(&self, variant: &str) -> String {
        cpp_case_read(variant)
    }
    fn union_shared_read(&self, field: &str) -> String {
        cpp_shared_read(field)
    }
    // A struct of one `std::variant`, an alternative per case in the tag enum's
    // order, each a struct of its own holding the case's record, or empty (section
    // 7 item 2: a `std::variant` names an alternative by its type, and two cases
    // may hold one record). Its tag is the alternative's index, so the two
    // cannot disagree. Every read the narrowing proves is a method of it, beside
    // the method of the reference a write goes through
    // ([`Self::union_member_place`]), whose other cases end the process, the one
    // place they are written ([`CPP_UNREACHED`]).
    fn union_def(&self, def: &UnionDef) -> String {
        let name = crate::literal_escape::escape_cpp(def.name.clone());
        let ty = &def.ty;
        let mut alternatives = String::new();
        let mut kinds = String::new();
        let mut reads = String::new();
        for (index, case) in def.cases.iter().enumerate() {
            let (ident, variant) = (&case.ident, &case.variant);
            kinds.push_str(&format!(
                "        case {index}:\n            return {}::{};\n",
                def.tag_ty, case.tag_ident
            ));
            let Some(record) = &case.record else {
                alternatives.push_str(&format!(
                    "    /// The case `{variant}`, its tag alone.\n    struct {ident} {{}};\n"
                ));
                continue;
            };
            alternatives.push_str(&format!(
                "    /// The case `{variant}`, holding its record.\n    struct {ident} {{\n        \
                 {record} {CPP_CASE_VALUE};\n    }};\n"
            ));
            let (read, place) = (&case.proven, cpp_place_of(&case.proven));
            reads.push_str(&format!(
                "\n    /// The record of the case `{variant}`, read where a test of the tag proved \
                 the value is in it.\n    const {record} &{read}() const {{\n        const {ident} \
                 *held = ::std::get_if<{ident}>(&{CPP_UNION_CASES});\n        if (held == nullptr) \
                 {{\n            {CPP_UNREACHED}\n        }}\n        return \
                 held->{CPP_CASE_VALUE};\n    }}\n\n    /// The record of the case `{variant}`, \
                 written where a test of the tag proved the value is in it.\n    {record} \
                 &{place}() {{\n        {ident} *held = ::std::get_if<{ident}>(&{CPP_UNION_CASES});\n\
                 \x20       if (held == nullptr) {{\n            {CPP_UNREACHED}\n        }}\n        \
                 return held->{CPP_CASE_VALUE};\n    }}\n"
            ));
        }
        for field in &def.shared {
            let arms = |constant: &str| -> String {
                field
                    .cases
                    .iter()
                    .map(|ident| {
                        format!(
                            "        if ({constant}auto *held = ::std::get_if<{ident}>(&\
                             {CPP_UNION_CASES})) {{\n            return \
                             held->{CPP_CASE_VALUE}.{};\n        }}\n",
                            field.field
                        )
                    })
                    .collect()
            };
            let (id, accessor, fty) = (&field.field, &field.accessor, &field.ty);
            let place = cpp_place_of(accessor);
            reads.push_str(&format!(
                "\n    /// The field `{id}` the cases that declare it share, read where a test of \
                 the tag proved\n    /// the value is in one of them.\n    {fty} {accessor}() \
                 const {{\n{}        {CPP_UNREACHED}\n    }}\n\n    /// The field `{id}` the cases \
                 that declare it share, written where a test of the tag\n    /// proved the value \
                 is in one of them.\n    {fty} &{place}() {{\n{}        {CPP_UNREACHED}\n    }}\n",
                arms("const "),
                arms(""),
            ));
        }
        let listed: Vec<&str> = def.cases.iter().map(|case| case.ident.as_str()).collect();
        let store = if self.held.is_twin(ty) {
            format!("\n\n{}", cpp_union_store(def))
        } else {
            String::new()
        };
        format!(
            "/// SCE Accepted Subset §2.15: a `union:{name}` value (docs/adr/0092): exactly one \
             case, held\n/// as the alternative of its own struct, built only whole from it \
             (section 7 items 2 and 3).\nstruct {ty} {{\n{alternatives}\n    ::std::variant<{}> \
             {CPP_UNION_CASES};\n\n    /// The case this value is in, as its tag names it.\n    \
             {} {}() const {{\n        switch ({CPP_UNION_CASES}.index()) {{\n{kinds}        \
             }}\n        {CPP_UNREACHED}\n    }}\n{reads}}};{store}",
            listed.join(", "),
            def.tag_ty,
            def.tag_method,
        )
    }
    // The case's alternative, handed the record or nothing, as the one member
    // of the union's struct.
    fn union_value(&self, ty: &str, _tag: &str, case: &str, record: Option<&str>) -> String {
        format!("{ty}{{{ty}::{case}{{{}}}}}", record.unwrap_or_default())
    }
    // The tag first, by the enum's reader, in the runtime's `readUnion`, which
    // refuses a value that is no object before it; then the record of the case
    // the tag names, read from the same value into the case's alternative where
    // it stands in the place, by the arm of a `switch` over the tag's enum
    // (docs/adr/0092, section 4; docs/adr/0086, section 16.12). The
    // tag's reader answers only a variant the enum declares, so the `switch`
    // ends in no case left.
    fn read_union(&self, _value: &str, read: &UnionRead<'_>) -> String {
        let ty = &read.ty;
        let arms: String = read
            .arms
            .iter()
            .map(|arm| {
                let alternative = format!("{ty}::{}", arm.case_ident);
                match &arm.record {
                    Some(record) => format!(
                        "case {}::{}: return ({record})(sceValue, \
                         sceInto.{CPP_UNION_CASES}.template emplace<{alternative}>().\
                         {CPP_CASE_VALUE}); ",
                        read.tag_ty, arm.tag_ident
                    ),
                    None => format!(
                        "case {}::{}: sceInto.{CPP_UNION_CASES}.template emplace<{alternative}>(); \
                         return {{}}; ",
                        read.tag_ty, arm.tag_ident
                    ),
                }
            })
            .collect();
        format!(
            "{CPP_READER} {{ return sceValue.readUnion<{tag_ty}>({}, {}, [&](const {tag_ty} \
             &sceTag, const {CPP_COMMON}::EventPayloadValue &sceValue) -> \
             {CPP_COMMON}::EventPayloadRefusal {{ switch (sceTag) {{ {arms}}} {CPP_UNREACHED} \
             }}); }}",
            cpp_literal(read.tag),
            read.tag_reader,
            tag_ty = read.tag_ty,
        )
    }
    // One object, the tag among the fields of the case (docs/adr/0092, section
    // 2.1): the runtime's `EventPayloadFields::unionCase`, which orders the keys
    // as `record` does, or the `ScriptObject` a `<send>` holds a record in with
    // the tag beside its fields, whose keys the writer orders. The case is told
    // by its alternative, its record bound in its arm as a record's writer
    // reads it.
    fn write_union(&self, held: &Held, ty: &str, tag: &str, arms: &[UnionWriteArm]) -> String {
        let result = match self.carrier {
            CppCarrier::Json => "::std::string",
            CppCarrier::Wire => "ScriptValue",
        };
        let arms: String = arms
            .iter()
            .map(|arm| {
                let fields = arm.fields.clone().unwrap_or_default();
                let written = match self.carrier {
                    CppCarrier::Json => {
                        let pairs: Vec<String> = fields
                            .iter()
                            .map(|(id, json)| format!("{{{}, {json}}}", cpp_literal(id)))
                            .collect();
                        format!(
                            "{CPP_COMMON}::EventPayloadFields::unionCase({}, {}, {{{}}})",
                            cpp_literal(tag),
                            cpp_literal(&arm.variant),
                            pairs.join(", ")
                        )
                    }
                    CppCarrier::Wire => {
                        let mut members = vec![(
                            tag.to_string(),
                            format!(
                                "ScriptValue(std::in_place_type<std::string>, \
                                 ::std::string({}))",
                                cpp_literal(&arm.variant)
                            ),
                        )];
                        members.extend(fields);
                        self.write_record(&members)
                    }
                };
                let alternative = format!("{ty}::{}", arm.case_ident);
                match &arm.fields {
                    Some(_) => format!(
                        "if (const auto *sceCase = ::std::get_if<{alternative}>(&sceUnion.\
                         {CPP_UNION_CASES})) {{ const auto &{CPP_ELEMENT_BINDING} = \
                         sceCase->{CPP_CASE_VALUE}; return {written}; }} "
                    ),
                    None => format!(
                        "if (::std::holds_alternative<{alternative}>(sceUnion.{CPP_UNION_CASES})) \
                         {{ return {written}; }} "
                    ),
                }
            })
            .collect();
        format!(
            "[&](const auto &sceUnion) -> {result} {{ {arms}{CPP_UNREACHED} }}({})",
            held.text
        )
    }
    fn union_member(
        &self,
        union: &ScopedUnion,
        left: &[&ScopedCase],
        member: &str,
    ) -> Result<String, String> {
        cpp_union_member(union, left, member)
    }
    fn union_place_of(&self, read: &str) -> String {
        cpp_place_of(read)
    }
    // A field is written in place, through the reference the method beside its
    // proven read answers: the field of the one case left, or the field the
    // cases left share.
    fn union_member_place(
        &self,
        holder: &str,
        union: &ScopedUnion,
        left: &[&ScopedCase],
        member: &str,
    ) -> Result<String, String> {
        if member == union.tag {
            return Err(format!(
                "the tag `{member}` of `union:{}` is never written alone: the case changes by a \
                 whole assignment (docs/adr/0092, section 6.1 item 6)",
                union.name
            ));
        }
        // The read stands exactly where the write does: one case left that
        // declares the field, or several that share it.
        cpp_union_member(union, left, member)?;
        Ok(match left {
            [case] => format!(
                "{holder}.{}().{member}",
                cpp_place_of(&cpp_case_read(&case.variant.name))
            ),
            _ => format!("{holder}.{}()", cpp_place_of(&cpp_shared_read(member))),
        })
    }
}

/// The function a C++ machine declares beside the union `def`, one of two types of
/// it, that stores a value of either in a place of it ([`cpp_record_store`]): the
/// case the value is in, told by its alternative, which both types hold in the tag
/// enum's order, and the case's record written where the alternative stands.
fn cpp_union_store(def: &UnionDef) -> String {
    let ty = &def.ty;
    let arms: String = def
        .cases
        .iter()
        .enumerate()
        .map(|(index, case)| match &case.record {
            Some(_) => format!(
                "    if (const auto *held = ::std::get_if<{index}>(&from.{CPP_UNION_CASES})) \
                 {{\n        {CPP_FORGE}::store(to.{CPP_UNION_CASES}.template emplace<{index}>()\
                 .{CPP_CASE_VALUE}, held->{CPP_CASE_VALUE});\n        return;\n    }}\n"
            ),
            None => format!(
                "    if (from.{CPP_UNION_CASES}.index() == {index}U) {{\n        \
                 to.{CPP_UNION_CASES}.template emplace<{index}>();\n        return;\n    }}\n"
            ),
        })
        .collect();
    format!(
        "/// Store in `to` the value `from` holds, a `{ty}` or the same union held in the \
         other\n/// storage: its case, and the record of the case where it stands.\ntemplate \
         <typename SceFrom> void sceStore({ty} &to, const SceFrom &from) {{\n{arms}}}"
    )
}

/// The C++ function value that writes a value of `ty` as a saved state does (a
/// callable of the value answering `::SCE::Saved::JsonValue`): a number, a
/// truth value, a text and a byte string by the runtime's writer of its type,
/// an enum, a record and a union by their own `<Type>ToSaved`, a value that may
/// be absent as null or as its present value, and a list element by element.
/// `within` is the scope the type is written in, `depth` names the parameter of
/// each nested lambda, so none hides its holder's. `Err` for a byte string
/// inside a list, which a saved state would write as an array where it writes a
/// byte string as its text.
fn cpp_saved_writer(
    ty: &ValueType,
    within: Option<&str>,
    names: (&dyn RecordEnv, &BTreeMap<String, MachineEnum>),
    spelling: &CppComposed<'_>,
    depth: usize,
) -> Result<String, String> {
    let (records, enums) = names;
    let element = format!("sceSaved{depth}");
    Ok(match ty {
        ValueType::Scalar(SceType::Enum(_))
        | ValueType::Record { .. }
        | ValueType::Union { .. } => {
            format!(
                "{}ToSaved",
                machine_type(ty, within, records, enums, spelling)?
            )
        }
        ValueType::Scalar(scalar) => format!(
            "::SCE::Saved::savedWrite{}",
            crate::letter_case::to_pascal_case(scalar.as_attr())
        ),
        ValueType::Text { .. } | ValueType::Regexp { .. } => {
            "::SCE::Saved::savedWriteString".to_string()
        }
        ValueType::Bytes { .. } => "::SCE::Saved::savedWriteBytes".to_string(),
        ValueType::Optional { elem } => format!(
            "[](const auto &{element}) {{ return ::SCE::Saved::savedWriteOptional({element}, {}); \
             }}",
            cpp_saved_writer(elem, within, names, spelling, depth + 1)?
        ),
        ValueType::List { elem, .. } => {
            if matches!(**elem, ValueType::Bytes { .. }) {
                return Err(
                    "a byte string inside a list, which a saved state has no text for".to_string(),
                );
            }
            format!(
                "[](const auto &{element}) {{ return ::SCE::Saved::savedWriteList({element}, {}); \
                 }}",
                cpp_saved_writer(elem, within, names, spelling, depth + 1)?
            )
        }
        ValueType::Decimal(_) => {
            return Err(crate::forge::value_type::decimal_unserved_on(
                &ty.to_string(),
                crate::language::Language::Cpp,
            ))
        }
        // docs/adr/0108, D10: no C++ machine holds a map yet.
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(crate::forge::value_type::map_unlowered(&ty.to_string()))
        }
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
        // docs/adr/0163, "Amendment (2026-12-25)", A5: C++ serves no
        // JSON object of no schema.
        ValueType::JsonObject(_) => {
            return Err(crate::forge::value_type::json_object_unserved_on(
                &ty.to_string(),
                crate::language::Language::Cpp,
            ))
        }
        // docs/adr/0164, D13: no lowering holds a value of a member of an
        // inductive document yet.
        ValueType::Inductive { .. } => {
            return Err(crate::forge::value_type::inductive_unlowered(
                &ty.to_string(),
            ))
        }
    })
}

/// The statement of a record's `<Type>FromSaved` that reads its field, saved
/// under `key` (a C++ literal) and held in the member `member` of the record
/// being read, by the reader `read` ([`cpp_saved_reader`]).
pub fn cpp_saved_field_read(key: &str, member: &str, read: &str) -> String {
    format!("    ::SCE::Saved::savedReadField(value, what, {key}, out.{member}, {read});\n")
}

/// The C++ function value that reads a saved value back as a value of `ty`, as
/// [`cpp_saved_writer`] writes it, one the runtime's `savedReadInto` runs over
/// the place the value is read into, where it stands: a number and an enum by
/// the reader that answers it, and every other type by the runtime's reader of
/// it, which writes the place, a text, a byte string and a list held to the
/// bound the place's own type states, a list to the lower count its type states
/// as well, a record and a union by their own `<Type>FromSaved`, and a value
/// that may be absent read absent from null. Each refusal is the runtime's
/// `StateRefusal`. `within` as [`cpp_saved_writer`]'s.
fn cpp_saved_reader(
    ty: &ValueType,
    within: Option<&str>,
    names: (&dyn RecordEnv, &BTreeMap<String, MachineEnum>),
    spelling: &CppComposed<'_>,
) -> Result<String, String> {
    let (records, enums) = names;
    Ok(match ty {
        ValueType::Scalar(SceType::Enum(_))
        | ValueType::Record { .. }
        | ValueType::Union { .. } => {
            format!(
                "{}FromSaved",
                machine_type(ty, within, records, enums, spelling)?
            )
        }
        ValueType::Scalar(scalar) => format!(
            "::SCE::Saved::savedRead{}",
            crate::letter_case::to_pascal_case(scalar.as_attr())
        ),
        ValueType::Text { .. } => "::SCE::Saved::savedOwnedText()".to_string(),
        // docs/adr/0149, D3: a regular expression read back is checked as one
        // a decode reads is.
        ValueType::Regexp { .. } => format!(
            "::SCE::Saved::savedOwnedRegexp({}u)",
            crate::forge::regexp_literal::nfa_state_bound()
        ),
        ValueType::Bytes { .. } => "::SCE::Saved::savedOwnedBytes()".to_string(),
        ValueType::Optional { elem } => format!(
            "::SCE::Saved::savedOptional({})",
            cpp_saved_reader(elem, within, names, spelling)?
        ),
        ValueType::List { elem, max } => {
            let element = cpp_saved_reader(elem, within, names, spelling)?;
            match max.min {
                0 => format!("::SCE::Saved::savedOwnedList({element})"),
                least => format!("::SCE::Saved::savedOwnedListWithin({least}u, {element})"),
            }
        }
        ValueType::Decimal(_) => {
            return Err(crate::forge::value_type::decimal_unserved_on(
                &ty.to_string(),
                crate::language::Language::Cpp,
            ))
        }
        // docs/adr/0108, D10: no C++ machine holds a map yet.
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(crate::forge::value_type::map_unlowered(&ty.to_string()))
        }
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
        // docs/adr/0163, "Amendment (2026-12-25)", A5: C++ serves no
        // JSON object of no schema.
        ValueType::JsonObject(_) => {
            return Err(crate::forge::value_type::json_object_unserved_on(
                &ty.to_string(),
                crate::language::Language::Cpp,
            ))
        }
        // docs/adr/0164, D13: no lowering holds a value of a member of an
        // inductive document yet.
        ValueType::Inductive { .. } => {
            return Err(crate::forge::value_type::inductive_unlowered(
                &ty.to_string(),
            ))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;

    const CPP: CppComposed<'static> = CppComposed {
        machine: "M",
        carrier: CppCarrier::Json,
        held: CppPlace::IN_PLACE,
    };

    /// A `record:R` variable of a record that holds a composition starts at the
    /// aggregate built by position, a list of no lower count at its type
    /// value-initialized (docs/adr/0087, "Decided while landing item 8",
    /// decision 10).
    #[test]
    fn a_record_is_built_from_its_fields_and_a_list_starts_empty() {
        assert_eq!(
            CPP.record_of(
                "MBoardRecord",
                &[
                    ("title".to_string(), "t".to_string()),
                    ("rects".to_string(), "l".to_string()),
                ],
            )
            .as_deref(),
            Some("MBoardRecord{/*title=*/t, /*rects=*/l}")
        );
        assert_eq!(
            CPP.empty_list(&CPP.list_type("MRectRecord", 3)).as_deref(),
            Some("::SCE::Forge::OwnedList<MRectRecord, 3, ::SCE::Forge::Inline>{}")
        );
    }

    /// The C++ row of the one table of what each backend lowers of a composed
    /// value: a payload read at any depth, a list taken whole and a composed
    /// value sent (docs/adr/0086, sections 5 and 6), and a union held, read by
    /// its tag, lifted and saved (docs/adr/0092, section 7), and a variable of
    /// a record that holds a composition, which a lift writes whole and a saved
    /// state keeps by its type (docs/adr/0087, "Landing order" item 8).
    #[test]
    fn the_cpp_row_lowers_every_composed_position() {
        use crate::forge::event_schema_check::ComposedLowering;
        assert_eq!(
            ComposedLowering::of(crate::language::Language::Cpp),
            ComposedLowering {
                name: "cpp",
                reads: true,
                copies: true,
                unions: true,
                records: true,
                sends: true,
                maps: false,
                map_values: false,
                map_orders: false,
                text_lists: false,
                record_lists: false,
                record_maps: false,
                host_arguments: true,
            }
        );
    }

    /// The head of every C++ reader, as the tests below spell what they
    /// expect of one.
    const R: &str = "[&](const ::SCE::Common::EventPayloadValue &sceValue, auto &sceInto) -> \
                     ::SCE::Common::EventPayloadRefusal";

    /// The C++ row of section 7.1: a text, a byte string and a list are held
    /// in the runtime's type of each, its bound in the type (section 7.4), a
    /// value that may be absent is `std::optional` over its type, a record is
    /// the machine's struct, at any depth; no check is declared beside a
    /// record, whose members' types hold every bound.
    #[test]
    fn a_cpp_machine_holds_each_constructor_in_its_own_type_at_any_depth() {
        let held = held();
        let enums = enums();
        let spelled =
            |text: &str| machine_type(&ty(text), None, &held, &enums, &CPP).expect("a type");
        assert_eq!(spelled("uint16"), "uint16_t");
        assert_eq!(
            spelled("string[8]"),
            "::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>"
        );
        assert_eq!(
            spelled("bytes[4]"),
            "::SCE::Forge::OwnedBytes<4, ::SCE::Forge::Inline>"
        );
        assert_eq!(spelled("optional<int64>"), "std::optional<int64_t>");
        assert_eq!(
            spelled("list<list<uint8>[2]>[3]"),
            "::SCE::Forge::OwnedList<::SCE::Forge::OwnedList<uint8_t, 2, ::SCE::Forge::Inline>, 3, \
             ::SCE::Forge::Inline>"
        );
        assert_eq!(
            spelled("list<enum:Level>[2]"),
            "::SCE::Forge::OwnedList<MLevelEnum, 2, ::SCE::Forge::Inline>"
        );
        assert_eq!(
            spelled("list<record:Item>[3]"),
            "::SCE::Forge::OwnedList<MItemRecord, 3, ::SCE::Forge::Inline>"
        );
        assert_eq!(
            spelled("optional<list<uint8>[2]>"),
            "std::optional<::SCE::Forge::OwnedList<uint8_t, 2, ::SCE::Forge::Inline>>"
        );
        assert_eq!(
            spelled("list<optional<uint16>>[2]"),
            "::SCE::Forge::OwnedList<std::optional<uint16_t>, 2, ::SCE::Forge::Inline>"
        );
        let members = record_members("Item", &held, &enums, &CPP).expect("members");
        let checks = record_checks("Item", &held, &CPP).expect("checks");
        assert!(checks.is_empty(), "{checks:?}");
        let def = CPP.record_def("MItemRecord", "Item", &members, &checks);
        assert!(
            def.ends_with(
                "struct MItemRecord {\n    uint32_t id;\n    MLevelEnum level;\n    \
                 std::optional<int64_t> due;\n    \
                 ::SCE::Forge::OwnedBytes<4, ::SCE::Forge::Inline> blob;\n    \
                 ::SCE::Forge::OwnedList<::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>, 4, \
                 ::SCE::Forge::Inline> tags;\n};"
            ),
            "{def}"
        );
    }

    /// One lambda of the value and the place per constructor, each calling
    /// the runtime's reader of its constructor, the reader of a part handed to
    /// the combinator of its holder; a bound and a lower count handed to the
    /// list that holds them, a record read field by field into its struct with
    /// its defaults.
    #[test]
    fn a_cpp_reader_is_one_lambda_per_constructor() {
        let held = held();
        let enums = enums();
        let read = |text: &str| reader(&ty(text), None, &held, &enums, &CPP, "v").expect("read");
        let whole = format!("{R} {{ return sceValue.readInteger(sceInto); }}");
        assert_eq!(read("uint8"), whole);
        assert_eq!(read("int16"), whole);
        let wide = format!("{R} {{ return sceValue.readWide(sceInto); }}");
        assert_eq!(read("uint64"), wide);
        assert_eq!(read("int64"), wide);
        assert_eq!(
            read("bool"),
            format!("{R} {{ return sceValue.readBool(sceInto); }}")
        );
        assert_eq!(
            read("float32"),
            format!("{R} {{ return sceValue.readFloating(sceInto); }}")
        );
        assert_eq!(
            read("string[8]"),
            format!("{R} {{ return sceValue.readText(8u, sceInto); }}")
        );
        assert_eq!(
            read("bytes[4]"),
            format!("{R} {{ return sceValue.readBytes(4u, sceInto); }}")
        );
        assert_eq!(
            read("regexp[8]"),
            format!("{R} {{ return sceValue.readRegexp(8u, 1024u, sceInto); }}")
        );
        assert_eq!(
            read("optional<int64>"),
            format!("{R} {{ return sceValue.readOptional(sceInto, {wide}); }}")
        );
        assert_eq!(
            read("list<list<uint8>[2]>[3]"),
            format!(
                "{R} {{ return sceValue.readList(3u, sceInto, {R} {{ return \
                 sceValue.readList(2u, sceInto, {whole}); }}); }}"
            )
        );
        assert_eq!(
            read("list<list<uint8>[1..2]>[2..3]"),
            format!(
                "{R} {{ return sceValue.readListWithin(2u, 3u, sceInto, {R} {{ return \
                 sceValue.readListWithin(1u, 2u, sceInto, {whole}); }}); }}"
            )
        );
        assert_eq!(
            read("enum:Level"),
            format!(
                "{R} {{ ::std::string sceName; ::SCE::Common::EventPayloadRefusal sceNamed = \
                 sceValue.readName(sceName); if (!sceNamed.empty()) {{ return sceNamed; }} if \
                 (sceName == \"low\") {{ sceInto = MLevelEnum::Low; return {{}}; }} if (sceName \
                 == \"high\") {{ sceInto = MLevelEnum::High; return {{}}; }} return \
                 sceValue.unknownVariant(sceName, \"Level\"); }}"
            )
        );
        let item = read("record:Item");
        assert!(
            item.starts_with(&format!(
                "{R} {{ return sceValue.readRecord(nullptr, [&](const \
                 ::SCE::Common::EventPayloadFields &sceFields) -> \
                 ::SCE::Common::EventPayloadRefusal {{ ::SCE::Common::EventPayloadValue \
                 sceField; ::SCE::Common::EventPayloadRefusal sceRefused; sceRefused = \
                 sceFields.value(\"id\", sceField); if (!sceRefused.empty()) {{ return \
                 sceRefused; }} sceRefused = ({whole})(sceField, sceInto.id); if \
                 (!sceRefused.empty()) {{ return sceRefused; }} "
            )),
            "{item}"
        );
        assert!(
            item.ends_with(&format!(
                "sceRefused = ({R} {{ return sceValue.readList(4u, sceInto, {R} {{ return \
                 sceValue.readText(8u, sceInto); }}); }})(sceField, sceInto.tags); if \
                 (!sceRefused.empty()) {{ return sceRefused; }} return {{}}; }}); }}"
            )),
            "{item}"
        );
        // A list the second revision added reads empty where a delivery lacks it.
        let batch = read("record:Batch");
        assert!(
            batch.starts_with(&format!(
                "{R} {{ return sceValue.readRecord(\"{{\\\"late\\\":[]}}\", "
            )),
            "{batch}"
        );
    }

    /// The JSON a value is spelled as, one call of the runtime's writers per
    /// constructor: a list by `EventPayloadFields::list`, a value that may be
    /// absent handed to a lambda that writes `null` where it is absent, a
    /// record by its field ids, which the runtime orders.
    #[test]
    fn a_cpp_writer_is_one_runtime_call_per_constructor() {
        let held = held();
        let write =
            |text: &str, at: Held| writer(&ty(text), None, &held, &CPP, &at).expect("write");
        let j = "::SCE::Common::EventPayloadFields::json";
        assert_eq!(write("uint8", Held::place("x.n")), format!("{j}(x.n)"));
        assert_eq!(
            write("int64", Held::place("x.n")),
            format!("{j}(::std::to_string(x.n))")
        );
        assert_eq!(write("bytes[4]", Held::place("x.b")), format!("{j}(x.b)"));
        assert_eq!(
            write("enum:Level", Held::reference("sceElement")),
            format!("{j}(::std::string(sceLogName(sceElement)))")
        );
        assert_eq!(
            write("list<optional<uint16>>[2]", Held::place("x.maybe")),
            format!(
                "::SCE::Common::EventPayloadFields::list(x.maybe, [&](const auto &sceElement) -> \
                 ::std::string {{ return [&](const auto &sceOptional) -> ::std::string {{ if \
                 (!sceOptional.has_value()) {{ return \"null\"; }} const auto &sceElement = \
                 *sceOptional; return {j}(sceElement); }}(sceElement); }})"
            )
        );
        let items = write("list<record:Item>[3]", Held::place("x.items"));
        for part in [
            "::SCE::Common::EventPayloadFields::list(x.items, [&](const auto &sceElement) -> \
             ::std::string { return ::SCE::Common::EventPayloadFields::record({{\"id\", "
                .to_string(),
            format!("{{\"id\", {j}(sceElement.id)}}, "),
            format!("{{\"level\", {j}(::std::string(sceLogName(sceElement.level)))}}, "),
            format!(
                "{{\"due\", [&](const auto &sceOptional) -> ::std::string {{ if \
                 (!sceOptional.has_value()) {{ return \"null\"; }} const auto &sceElement = \
                 *sceOptional; return {j}(::std::to_string(sceElement)); }}(sceElement.due)}}, "
            ),
            format!("{{\"blob\", {j}(sceElement.blob)}}, "),
            format!(
                "{{\"tags\", ::SCE::Common::EventPayloadFields::list(sceElement.tags, [&](const \
                 auto &sceElement) -> ::std::string {{ return {j}(sceElement); }})}}}}); }})"
            ),
        ] {
            assert!(items.contains(&part), "expected `{part}` in:\n{items}");
        }
    }

    /// The value a C++ `<send>` holds a composed param in: a `ScriptValue`
    /// holding a `ScriptArray`, a `ScriptObject` whose keys the writer orders,
    /// `ScriptNull` where a value is absent, and each scalar as a scalar param
    /// is (a narrow integer widened to `int64_t`, a 64-bit one as its digits, a
    /// real as a `double`, a byte string as its Latin-1 text, an enum value as
    /// its declared name).
    #[test]
    fn a_cpp_send_writes_each_constructor_into_the_value_it_holds_params_in() {
        let held = held();
        let wire = CppComposed {
            machine: "M",
            carrier: CppCarrier::Wire,
            held: CppPlace::IN_PLACE,
        };
        let write =
            |text: &str, at: Held| writer(&ty(text), None, &held, &wire, &at).expect("write");
        assert_eq!(
            write("uint8", Held::place("x.n")),
            "ScriptValue(std::in_place_type<int64_t>, static_cast<int64_t>(x.n))"
        );
        assert_eq!(
            write("int64", Held::place("x.n")),
            "ScriptValue(std::in_place_type<std::string>, std::to_string(x.n))"
        );
        assert_eq!(
            write("float32", Held::place("x.n")),
            "ScriptValue(std::in_place_type<double>, static_cast<double>(x.n))"
        );
        assert_eq!(
            write("bool", Held::place("x.b")),
            "ScriptValue(std::in_place_type<bool>, x.b)"
        );
        let inner = "[&](const auto &sceList) -> ScriptValue { auto sceItems = \
                     ::std::make_shared<ScriptArray>(); for (const auto &sceElement : sceList) { \
                     sceItems->elements.push_back(ScriptValue(std::in_place_type<int64_t>, \
                     static_cast<int64_t>(sceElement))); } return \
                     ScriptValue(std::in_place_type<std::shared_ptr<ScriptArray>>, \
                     ::std::move(sceItems)); }(sceElement)";
        assert_eq!(
            write("list<list<uint8>[2]>[2]", Held::place("x.grid")),
            format!(
                "[&](const auto &sceList) -> ScriptValue {{ auto sceItems = \
                 ::std::make_shared<ScriptArray>(); for (const auto &sceElement : sceList) {{ \
                 sceItems->elements.push_back({inner}); }} return \
                 ScriptValue(std::in_place_type<std::shared_ptr<ScriptArray>>, \
                 ::std::move(sceItems)); }}(x.grid)"
            )
        );
        assert_eq!(
            write("optional<list<uint8>[2]>", Held::place("x.spare")),
            format!(
                "[&](const auto &sceOptional) -> ScriptValue {{ if (!sceOptional.has_value()) {{ \
                 return ScriptValue(ScriptNull{{}}); }} const auto &sceElement = *sceOptional; \
                 return {inner}; }}(x.spare)"
            )
        );
        let items = write("list<record:Item>[3]", Held::place("x.items"));
        for part in [
            "sceItems->elements.push_back(ScriptValue(std::in_place_type<std::shared_ptr<\
             ScriptObject>>, ::std::make_shared<ScriptObject>(ScriptObject{{\"id\", \
             ScriptValue(std::in_place_type<int64_t>, static_cast<int64_t>(sceElement.id))}, ",
            "{\"level\", ScriptValue(std::in_place_type<std::string>, \
             ::std::string(sceLogName(sceElement.level)))}, ",
            "{\"blob\", ScriptValue(std::in_place_type<std::string>, \
             ::SCE::Latin1Bytes::textOf(sceElement.blob))}, ",
        ] {
            assert!(items.contains(part), "expected `{part}` in:\n{items}");
        }
        // The writers write the `ScriptValue` a send holds its params in.
        assert_eq!(wire.send_param("x".to_string()), "x");
        // A list sent where its field asks a lower count it does not prove is
        // held to the count before it is written (docs/adr/0086, section 15.6).
        assert_eq!(
            wire.send_counted(&Held::place("taking_"), "ops", 1, "W".to_string()),
            Some(
                "[&]() -> ScriptValue { if (taking_.size() < 1u) { \
                 sce_failure_.fail(::SCE::Forge::AlgorithmError::Precondition); } return W; }()"
                    .to_string()
            )
        );
    }

    /// Two places of one type are copied by the assignment, which copies a
    /// list by value at every depth; where the bounds differ, a list is mapped
    /// element by element into the place's element type and widened into the
    /// place's bound, and a text is widened, the runtime's types asserting the
    /// fit the build proved (docs/adr/0086, section 7.4).
    #[test]
    fn a_cpp_copy_of_a_value_that_fits_widens_into_the_place() {
        let held = held();
        let enums = enums();
        let copy = |from: &str, to: &str| {
            copier(
                &ty(from),
                None,
                &ty(to),
                None,
                &held,
                &enums,
                &CPP,
                &Held::place("x"),
            )
        };
        assert_eq!(
            copy("list<uint8>[2]", "list<uint8>[2]"),
            Ok("x".to_string())
        );
        assert_eq!(
            copy("list<uint8>[2]", "list<uint8>[4]"),
            Ok(
                "::SCE::Forge::widenedMap<uint8_t, ::SCE::Forge::Inline>(x, [&](const auto \
                 &sceCopied) -> uint8_t { \
                 return sceCopied; })"
                    .to_string()
            )
        );
        assert_eq!(
            copy("list<string[4]>[2]", "list<string[8]>[3]"),
            Ok(
                "::SCE::Forge::widenedMap<::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>, \
                 ::SCE::Forge::Inline>(x, [&](const auto \
                 &sceCopied) -> ::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline> { return \
                 ::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>(sceCopied); })"
                    .to_string()
            )
        );
        assert_eq!(
            copy("list<record:Item>[2]", "list<record:Item>[3]"),
            Ok(
                "::SCE::Forge::widenedMap<MItemRecord, ::SCE::Forge::Inline>(x, [&](const auto \
                 &sceCopied) -> \
                 MItemRecord { return sceCopied; })"
                    .to_string()
            )
        );
        assert_eq!(
            copy("list<uint8>[2]", "list<optional<uint8>>[2]"),
            Ok(
                "::SCE::Forge::widenedMap<std::optional<uint8_t>, ::SCE::Forge::Inline>(x, \
                 [&](const auto &sceCopied) \
                 -> std::optional<uint8_t> { return sceCopied; })"
                    .to_string()
            )
        );
    }

    /// A C++ raise seam checks of a host's value only what no type holds, a
    /// list's lower count (docs/adr/0086, sections 5.4 and 7.4): one check per
    /// list that states one, an element's or a present value's inside the
    /// lambda the runtime hands it to, each parameter named by its depth, and
    /// a list without one walked only for an element that holds one. A text,
    /// a byte string and a list's upper bound are their types', so a payload
    /// of no lower count is not checked at all; a regular expression is
    /// checked against what no type holds of it (docs/adr/0149, D3).
    #[test]
    fn a_cpp_raise_seam_checks_each_lower_count_before_it_encodes() {
        let held = held();
        let check = |text: &str, id: &str| {
            cpp_bound_check(
                &ty(text),
                None,
                &format!("::std::string(\"{id}\")"),
                id,
                0,
                &held,
            )
            .expect("a check")
        };
        let b = "::SCE::Common::EventPayloadBounds";
        let nothing = "[](const ::std::string &, const auto &) -> ::std::string { return {}; }";
        assert_eq!(check("uint8", "n"), None);
        assert_eq!(check("enum:Level", "level"), None);
        assert_eq!(check("optional<int64>", "due"), None);
        assert_eq!(check("string[4]", "note"), None);
        assert_eq!(check("bytes[4]", "blob"), None);
        // docs/adr/0149, D3: what a regular expression is beside its bound
        // no type holds, so it is checked against its bound and its states.
        assert_eq!(
            check("regexp[4]", "rule"),
            Some(format!(
                "{b}::regexp(::std::string(\"rule\"), rule, 4u, 1024u)"
            ))
        );
        assert_eq!(check("list<list<string[4]>[2]>[3]", "grid"), None);
        assert_eq!(
            check("list<list<uint8>[2]>[2..3]", "grid"),
            Some(format!(
                "{b}::listWithin(::std::string(\"grid\"), grid, 2u, 3u, {nothing})"
            ))
        );
        assert_eq!(
            check("list<list<uint8>[1..2]>[3]", "grid"),
            Some(format!(
                "{b}::list(::std::string(\"grid\"), grid, 3u, [&](const ::std::string \
                 &scePath0, const auto &sceValue0) -> ::std::string {{ return \
                 {b}::listWithin(scePath0, sceValue0, 1u, 2u, {nothing}); }})"
            ))
        );
        assert_eq!(
            check("optional<list<string[4]>[1..2]>", "spare"),
            Some(format!(
                "{b}::optional(::std::string(\"spare\"), spare, [&](const ::std::string \
                 &scePath0, const auto &sceValue0) -> ::std::string {{ return \
                 {b}::listWithin(scePath0, sceValue0, 1u, 2u, {nothing}); }})"
            ))
        );
        let batch = held.record(None, "Batch").expect("Batch");
        assert_eq!(
            cpp_raise_checks(batch, &held, &std::collections::BTreeSet::new()).expect("checks"),
            Vec::<String>::new(),
            "every bound of the batch is its types'"
        );
    }

    /// The case of the shape union named `name`.
    fn case<'s>(shapes: &'s Shapes, name: &str) -> &'s ScopedCase {
        shapes
            .union
            .cases
            .iter()
            .find(|case| case.variant.name == name)
            .expect("a case")
    }

    /// A union is the machine's own struct at any depth, named by its document
    /// (docs/adr/0092, section 7, the C++ row), its tag read by `kind()`
    /// whatever key it is written under, and a value built whole from the
    /// alternative of its case.
    #[test]
    fn a_cpp_machine_holds_a_union_in_its_own_struct() {
        let shapes = shapes();
        let kinds = kinds();
        assert_eq!(
            machine_type(&ty("union:Shape"), None, &shapes, &kinds, &CPP),
            Ok("MShapeUnion".to_string())
        );
        assert_eq!(
            machine_type(
                &ty("list<optional<union:Shape>>[3]"),
                None,
                &shapes,
                &kinds,
                &CPP
            ),
            Ok("::SCE::Forge::OwnedList<std::optional<MShapeUnion>, 3, \
                ::SCE::Forge::Inline>"
                .to_string())
        );
        assert_eq!(CPP.union_tag_read("type"), Some("kind".to_string()));
        assert_eq!(
            CPP.union_value("MShapeUnion", "kind", "Dot", None),
            "MShapeUnion{MShapeUnion::Dot{}}"
        );
        assert_eq!(
            CPP.union_value("MShapeUnion", "kind", "Circle", Some("r")),
            "MShapeUnion{MShapeUnion::Circle{r}}"
        );
    }

    /// The declaration: one alternative struct per case in the tag enum's
    /// order, the record of a case its `value`, an empty case empty; the
    /// `std::variant` of them; `kind()` from the alternative's index; a proven
    /// read per case that holds a record beside the reference a write goes
    /// through, each ending the process in another case; and one accessor for
    /// `radius`, which `circle` and `disc` share.
    #[test]
    fn a_cpp_union_is_declared_with_its_alternatives_and_its_proven_reads() {
        let def = union_definition(SHAPE_KEY, &shapes(), &kinds(), &CPP).expect("declared");
        assert_eq!(def.ty, "MShapeUnion");
        assert_eq!(def.tag_method, "kind");
        assert_eq!(
            def.shared,
            vec![SharedFieldDef {
                field: "radius".to_string(),
                accessor: "provenFieldRadius".to_string(),
                ty: "uint16_t".to_string(),
                cases: vec!["Circle".to_string(), "Disc".to_string()],
            }]
        );
        let text = CPP.union_def(&def);
        for fragment in [
            "struct MShapeUnion {\n    /// The case `dot`, its tag alone.\n    struct Dot {};\n",
            "    struct Circle {\n        MRadiusRecord value;\n    };\n",
            "\n    ::std::variant<Dot, Circle, Disc> cases;\n",
            "    MKindEnum kind() const {\n        switch (cases.index()) {\n        case 0:\n            \
             return MKindEnum::Dot;\n        case 1:\n            return MKindEnum::Circle;\n",
            "    const MRadiusRecord &provenCircle() const {\n        const Circle *held = \
             ::std::get_if<Circle>(&cases);\n        if (held == nullptr) {\n            \
             ::std::abort();\n        }\n        return held->value;\n    }\n",
            "    MRadiusRecord &provenCirclePlace() {\n        Circle *held = \
             ::std::get_if<Circle>(&cases);\n        if (held == nullptr) {\n",
            "    uint16_t provenFieldRadius() const {\n        if (const auto *held = \
             ::std::get_if<Circle>(&cases)) {\n            return held->value.radius;\n        }\n",
            "    uint16_t &provenFieldRadiusPlace() {\n        if (auto *held = \
             ::std::get_if<Circle>(&cases)) {\n            return held->value.radius;\n        }\n",
        ] {
            assert!(text.contains(fragment), "expected `{fragment}` in:\n{text}");
        }
        // An empty case holds no record and has nothing to read.
        assert!(!text.contains("provenDot"), "{text}");
    }

    /// A read of a union's member (docs/adr/0092, section 6.1): the tag by its
    /// method, a field of the one case left through that case's proven read,
    /// and a field two cases share through its accessor; a write goes through
    /// the reference the method beside each answers, and the tag is never
    /// written alone.
    #[test]
    fn a_cpp_proven_read_and_write_are_spelled_by_the_cases_left() {
        let shapes = shapes();
        let union = &shapes.union;
        let all: Vec<&ScopedCase> = union.cases.iter().collect();
        let both = [case(&shapes, "circle"), case(&shapes, "disc")];
        assert_eq!(cpp_union_member(union, &all, "kind"), Ok("kind()".into()));
        assert_eq!(
            cpp_union_member(union, &[case(&shapes, "disc")], "radius"),
            Ok("provenDisc().radius".into())
        );
        assert_eq!(
            CPP.union_member(union, &both, "radius"),
            Ok("provenFieldRadius()".into())
        );
        assert!(cpp_union_member(union, &[case(&shapes, "dot")], "radius").is_err());
        assert_eq!(
            CPP.union_member_place("v_s", union, &[case(&shapes, "disc")], "radius"),
            Ok("v_s.provenDiscPlace().radius".into())
        );
        assert_eq!(
            CPP.union_member_place("v_s", union, &both, "radius"),
            Ok("v_s.provenFieldRadiusPlace()".into())
        );
        let tag = CPP
            .union_member_place("v_s", union, &all, "kind")
            .expect_err("the tag is never written alone");
        assert!(tag.contains("never written alone"), "{tag}");
    }

    /// An algorithm's union is its unit's struct (docs/adr/0092, Landing order
    /// step 5): the tag by `kind()`, the field of the one case left by that
    /// case's proven read, a field several cases declare by a lambda that takes
    /// each case left apart by its alternative and ends the process past them,
    /// and no read where no case left declares the field.
    #[test]
    fn an_algorithms_union_is_read_on_its_units_struct() {
        let shapes = shapes();
        let union = &shapes.union;
        let read = |left: &[&ScopedCase], member: &str| {
            cpp_unit_union_read("shape", "U", union, left, member)
        };
        let both = [case(&shapes, "circle"), case(&shapes, "disc")];
        assert_eq!(read(&[], "kind"), Ok("shape.kind()".to_string()));
        assert_eq!(
            read(&[case(&shapes, "circle")], "radius"),
            Ok("shape.provenCircle().radius".to_string())
        );
        assert_eq!(
            read(&both, "radius"),
            Ok(
                "[&]() { if (const auto *sceCase = ::std::get_if<U::Circle>(&shape.cases)) { \
                 return sceCase->value.radius; } if (const auto *sceCase = \
                 ::std::get_if<U::Disc>(&shape.cases)) { return sceCase->value.radius; } \
                 ::std::abort(); }()"
                    .to_string()
            )
        );
        assert!(read(&[], "radius").is_err());
        assert!(read(&[case(&shapes, "dot"), case(&shapes, "circle")], "radius").is_err());
    }

    /// The reader reads the tag by the enum's reader inside the runtime's
    /// `readUnion`, and then the record of the case it names from the same
    /// value into the case's alternative where it stands, each case an arm of a
    /// `switch` over the tag's enum; the writer tells the case by its alternative and writes
    /// the tag among the case's fields, as the JSON text and as the value a
    /// `<send>` holds; a union is copied by the assignment.
    #[test]
    fn a_cpp_union_is_read_tag_first_written_by_its_case_and_copied_by_value() {
        let shapes = shapes();
        let kinds = kinds();
        let read = reader(&ty("union:Shape"), None, &shapes, &kinds, &CPP, "v").expect("read");
        for fragment in [
            format!("{R} {{ return sceValue.readUnion<MKindEnum>(\"kind\", {R} {{ "),
            "[&](const MKindEnum &sceTag, const ::SCE::Common::EventPayloadValue &sceValue) -> \
             ::SCE::Common::EventPayloadRefusal { switch (sceTag) { case MKindEnum::Dot: \
             sceInto.cases.template emplace<MShapeUnion::Dot>(); return {}; case MKindEnum::Circle: \
             return ("
                .to_string(),
            "(sceValue, sceInto.cases.template emplace<MShapeUnion::Circle>().value); ".to_string(),
            "} ::std::abort(); }); }".to_string(),
        ] {
            assert!(
                read.contains(&fragment),
                "expected `{fragment}` in:\n{read}"
            );
        }
        let json =
            writer(&ty("union:Shape"), None, &shapes, &CPP, &Held::place("x.s")).expect("write");
        assert_eq!(
            json,
            "[&](const auto &sceUnion) -> ::std::string { if \
             (::std::holds_alternative<MShapeUnion::Dot>(sceUnion.cases)) { return \
             ::SCE::Common::EventPayloadFields::unionCase(\"kind\", \"dot\", {}); } if (const auto \
             *sceCase = ::std::get_if<MShapeUnion::Circle>(&sceUnion.cases)) { const auto \
             &sceElement = sceCase->value; return \
             ::SCE::Common::EventPayloadFields::unionCase(\"kind\", \"circle\", {{\"radius\", \
             ::SCE::Common::EventPayloadFields::json(sceElement.radius)}}); } if (const auto \
             *sceCase = ::std::get_if<MShapeUnion::Disc>(&sceUnion.cases)) { const auto \
             &sceElement = sceCase->value; return \
             ::SCE::Common::EventPayloadFields::unionCase(\"kind\", \"disc\", {{\"radius\", \
             ::SCE::Common::EventPayloadFields::json(sceElement.radius)}}); } ::std::abort(); \
             }(x.s)"
        );
        let wire = CppComposed {
            machine: "M",
            carrier: CppCarrier::Wire,
            held: CppPlace::IN_PLACE,
        };
        let sent = writer(
            &ty("union:Shape"),
            None,
            &shapes,
            &wire,
            &Held::place("x.s"),
        )
        .expect("write");
        assert!(
            sent.contains(
                "ScriptObject{{\"kind\", ScriptValue(std::in_place_type<std::string>, \
                 ::std::string(\"circle\"))}, {\"radius\", \
                 ScriptValue(std::in_place_type<int64_t>, \
                 static_cast<int64_t>(sceElement.radius))}}"
            ),
            "{sent}"
        );
        let copy = |from: &str, to: &str| {
            copier(
                &ty(from),
                None,
                &ty(to),
                None,
                &shapes,
                &kinds,
                &CPP,
                &Held::place("x"),
            )
        };
        assert_eq!(copy("union:Shape", "union:Shape"), Ok("x".to_string()));
        assert_eq!(
            copy("optional<union:Shape>", "optional<union:Shape>"),
            Ok("x".to_string())
        );
        assert_eq!(
            copy("union:Shape", "optional<union:Shape>"),
            Ok("x".to_string())
        );
    }

    /// A union is saved as its tag beside the fields of its case, written by
    /// the runtime's `savedWriteUnion` over the record's own `ToSaved`, and
    /// read back by its tag first (docs/adr/0092, section 6.1 item 7); a tag no
    /// case names is refused naming the union.
    #[test]
    fn a_cpp_union_is_saved_by_its_tag_beside_its_case() {
        let shapes = shapes();
        let def = union_definition(SHAPE_KEY, &shapes, &kinds(), &CPP).expect("declared");
        let text = CPP
            .saved_union_ext(&def, SHAPE_KEY, &shapes)
            .expect("spelled")
            .expect("a C++ union carries its saved form");
        for fragment in [
            "inline ::SCE::Saved::JsonValue MShapeUnionToSaved(const MShapeUnion &value) {\n    if \
             (::std::holds_alternative<MShapeUnion::Dot>(value.cases)) {\n        return \
             ::SCE::Saved::savedWriteUnion(\"kind\", \"dot\", ::std::nullopt);\n    }\n    if \
             (const auto *held = ::std::get_if<MShapeUnion::Circle>(&value.cases)) {\n        \
             return ::SCE::Saved::savedWriteUnion(\"kind\", \"circle\", \
             MRadiusRecordToSaved(held->value));\n    }\n",
            "inline void MShapeUnionFromSaved(const ::SCE::Saved::JsonValue &value, const \
             std::string &what, MShapeUnion &out) {\n    const std::string tag = \
             ::SCE::Saved::savedReadUnionTag(value, what, \"kind\");\n",
            // Each case is read where it stands in the union.
            "    if (tag == \"dot\") {\n        out.cases.emplace<MShapeUnion::Dot>();\n        \
             return;\n    }\n",
            "    if (tag == \"circle\") {\n        MRadiusRecordFromSaved(value, what, \
             out.cases.emplace<MShapeUnion::Circle>().value);\n        return;\n    }\n",
            "::SCE::Saved::detail::refuse(\"'\" + what + \"' (\" + tag + \") is not a case of \
             shape\");",
        ] {
            assert!(text.contains(fragment), "expected `{fragment}` in:\n{text}");
        }
    }

    /// A composed record's saved form: each field written by the runtime's
    /// writer of its type and read back into its member of the record handed
    /// over, whose type holds every bound its type states, a list's lower count
    /// told to its reader (docs/adr/0086, section 15.6), in the schema's order.
    #[test]
    fn a_cpp_composed_record_is_saved_field_by_field_by_its_types() {
        let held = held();
        let enums = enums();
        let text = CPP
            .saved_record_ext("Item", &held, &enums)
            .expect("spelled")
            .expect("a C++ composed record carries its saved form");
        for fragment in [
            // docs/adr/0236, D1, "use-after-move": the object is written in place in
            // the value returned, so no object is moved from and then destroyed.
            "inline ::SCE::Saved::JsonValue MItemRecordToSaved(const MItemRecord &value) {\n    \
             ::SCE::Saved::JsonValue saved{::SCE::Saved::JsonObject{}};\n    \
             ::SCE::Saved::JsonObject &members = saved.asObject();\n",
            "    return saved;\n}",
            "    members.set(\"id\", (::SCE::Saved::savedWriteUint32)(value.id));\n",
            "    members.set(\"level\", (MLevelEnumToSaved)(value.level));\n",
            "    members.set(\"due\", ([](const auto &sceSaved0) { return \
             ::SCE::Saved::savedWriteOptional(sceSaved0, ::SCE::Saved::savedWriteInt64); \
             })(value.due));\n",
            "inline void MItemRecordFromSaved(const ::SCE::Saved::JsonValue &value, const \
             std::string &what, MItemRecord &out) {\n    \
             ::SCE::Saved::savedReadField(value, what, \"id\", out.id, \
             ::SCE::Saved::savedReadUint32);\n",
            "    ::SCE::Saved::savedReadField(value, what, \"level\", out.level, \
             MLevelEnumFromSaved);\n",
            "    ::SCE::Saved::savedReadField(value, what, \"blob\", out.blob, \
             ::SCE::Saved::savedOwnedBytes());\n",
            "    ::SCE::Saved::savedReadField(value, what, \"due\", out.due, \
             ::SCE::Saved::savedOptional(::SCE::Saved::savedReadInt64));\n",
            "    ::SCE::Saved::savedReadField(value, what, \"tags\", out.tags, \
             ::SCE::Saved::savedOwnedList(::SCE::Saved::savedOwnedText()));\n",
        ] {
            assert!(text.contains(fragment), "expected `{fragment}` in:\n{text}");
        }
    }

    /// docs/adr/0149, D3: a regular expression is read back from a saved state
    /// checked as a decode checks it, by the runtime's `savedOwnedRegexp`; a
    /// text by `savedOwnedText`, which holds no grammar; and a list by the lower
    /// count its type states, where it states one.
    #[test]
    fn a_cpp_saved_regexp_is_read_back_checked() {
        let held = held();
        let enums = enums();
        let read =
            |text: &str| cpp_saved_reader(&ty(text), None, (&held, &enums), &CPP).expect("a read");
        assert_eq!(read("regexp[8]"), "::SCE::Saved::savedOwnedRegexp(1024u)");
        assert_eq!(read("string[8]"), "::SCE::Saved::savedOwnedText()");
        assert_eq!(
            read("list<uint8>[2..3]"),
            "::SCE::Saved::savedOwnedListWithin(2u, ::SCE::Saved::savedReadUint8)"
        );
    }

    /// A union a raise seam is handed is checked by the record of the case it
    /// is in, at the union's own path; one whose cases hold no lower count
    /// checks nothing, and a union the statechart does not hold is refused.
    #[test]
    fn a_cpp_raise_seam_checks_a_union_by_its_case() {
        let shapes = shapes();
        assert_eq!(
            cpp_bound_check(&ty("union:Shape"), None, "path", "one", 0, &shapes),
            Ok(None)
        );
        assert!(cpp_bound_check(&ty("union:Other"), None, "path", "one", 0, &shapes).is_err());
    }

    /// docs/SCE_TEST_PROFILE.md §12.3: the machine's value of a message is
    /// made from the value its record's unit holds, each field read by its id.
    /// A list of records is widened element by element into the machine's
    /// structs, built by position with each member's name in a comment beside
    /// its value (docs/adr/0059, section 5), an enum chosen by the declared
    /// name of the unit's variant, a text, a byte string and a list, which the
    /// unit holds grown, made in the machine's own type of it, in place
    /// (docs/adr/0086, section 16.12), at every depth, and a number, a `bool`
    /// and an optional one of them copied whole.
    #[test]
    fn a_cpp_message_is_made_from_its_units_value_field_by_field() {
        let held = held();
        let documents: BTreeMap<String, String> =
            [("Level".to_string(), "level".to_string())].into();
        let batch = held.record(None, "Batch").expect("the record");
        let fields = fields_from_unit(
            batch,
            &held,
            &enums(),
            &documents,
            &CPP,
            &Held::reference("sceValue"),
        )
        .expect("every field is made");
        let ids: Vec<&str> = fields.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["items", "grid", "late"]);
        for needle in [
            "::SCE::Forge::widenedMap<MItemRecord, ::SCE::Forge::Inline>(sceValue.items, [&](const \
             auto &sceCopied) \
             -> MItemRecord { return MItemRecord{/*id=*/sceCopied.id, /*level=*/[&](const ",
            " &sceEnum) -> MLevelEnum { return sceEnum == ",
            " ? MLevelEnum::Low : MLevelEnum::High; }(sceCopied.level), /*due=*/sceCopied.due, \
             /*blob=*/::SCE::Forge::OwnedBytes<4, ::SCE::Forge::Inline>(sceCopied.blob), \
             /*tags=*/::SCE::Forge::widenedMap<::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>, \
             ::SCE::Forge::Inline>(sceCopied.tags, [&](const auto &sceCopied) -> \
             ::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline> { return \
             ::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>(sceCopied); })}; })",
        ] {
            assert!(fields[0].1.contains(needle), "{needle} in {}", fields[0].1);
        }
        assert_eq!(
            fields[1].1,
            "::SCE::Forge::widenedMap<::SCE::Forge::OwnedList<uint8_t, 2, ::SCE::Forge::Inline>, \
             ::SCE::Forge::Inline>(sceValue.grid, [&](const auto &sceCopied) -> \
             ::SCE::Forge::OwnedList<uint8_t, 2, ::SCE::Forge::Inline> { return \
             ::SCE::Forge::widenedMap<uint8_t, ::SCE::Forge::Inline>(sceCopied, [&](const auto \
             &sceCopied) -> uint8_t { return sceCopied; }); })"
        );
        assert_eq!(
            fields[2].1,
            "::SCE::Forge::widenedMap<uint8_t, ::SCE::Forge::Inline>(sceValue.late, [&](const auto \
             &sceCopied) -> uint8_t { return sceCopied; })"
        );
    }

    /// The parts of a message that hold no list: a text and a byte string are
    /// each made in the machine's type of it, and so is a present one that may
    /// be absent, where a number that may be is one type in the unit and the
    /// machine.
    #[test]
    fn a_cpp_message_s_text_is_made_in_the_machines_storage() {
        let made = |text: &str| {
            from_unit(
                &ty(text),
                None,
                &held(),
                &enums(),
                &BTreeMap::new(),
                &CPP,
                &Held::reference("x"),
            )
            .expect("a value is made")
        };
        assert_eq!(
            made("string[8]"),
            "::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>(x)"
        );
        assert_eq!(
            made("bytes[4]"),
            "::SCE::Forge::OwnedBytes<4, ::SCE::Forge::Inline>(x)"
        );
        assert_eq!(made("optional<uint8>"), "x");
        assert_eq!(
            made("optional<string[8]>"),
            "[&](const auto &sceOptional) -> std::optional<::SCE::Forge::OwnedText<8, \
             ::SCE::Forge::Inline>> { if (!sceOptional.has_value()) { return std::nullopt; } const \
             auto &sceCopied = *sceOptional; return ::SCE::Forge::OwnedText<8, \
             ::SCE::Forge::Inline>(sceCopied); }(x)"
        );
    }

    /// docs/adr/0092, section 7: a union is made by a `std::visit` of the
    /// unit's cases by one operator per case, the one that holds a record
    /// binding it, each answering the machine's case of the same variant.
    #[test]
    fn a_cpp_union_is_made_from_its_units_value_case_by_case() {
        let shapes = shapes();
        let made = from_unit(
            &ty("union:Shape"),
            None,
            &shapes,
            &kinds(),
            &BTreeMap::new(),
            &CPP,
            &Held::place("sceValue.shape"),
        )
        .expect("the union is made");
        for needle in [
            "[&]() -> MShapeUnion { struct sceArms { MShapeUnion operator()(const \
             SCE::Generated::Shape::Shape::",
            " &sceCase) const { const auto &sceCopied = sceCase.value; return MShapeUnion{",
            "MRadiusRecord{/*radius=*/sceCopied.radius}",
            "return ::std::visit(sceArms{}, (sceValue.shape).cases); }()",
        ] {
            assert!(made.contains(needle), "{needle} in {made}");
        }
    }
}
