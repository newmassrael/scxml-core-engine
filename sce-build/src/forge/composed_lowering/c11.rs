// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C11 spelling of the walks over a composed value ([`super`])
//! (docs/adr/0086, section 7.1, the C11 row), with no allocator and no
//! closure.
//!
//! | `list<T>[N]` | `string[N]` / `bytes[N]` | `optional<T>` | record |
//! |---|---|---|---|
//! | `{ size_t len; T data[N]; }` | `sce_static_string_<N>_t` / `sce_static_bytes_<N>_t` | `{ bool present; T value; }` | the machine's struct |
//!
//! Every composition is one named type, its name made of its parts and its
//! bound and its declaration guarded by that name (section 7.2), so a place
//! that holds a value of one shape, a variable, a record, a payload or a part
//! of one at any depth, holds it in one type, and a value copies by
//! assignment, as a C struct that holds an array does. A list's members are
//! the library's views' (`len`, `data`), so an expression reads its length and
//! its elements as it reads a list variable's. The machine's storage is the
//! compiler's `sizeof` of these layouts, known at build time.
//!
//! **Readers.** C has no closure to hand a reader of a part to the reader of
//! the part that holds it, so a reader of a value that holds parts is a
//! function of the machine, one per type ([`C11Composed::take_readers`]),
//! which reads the value's text at `sce_value` into the place `sce_out` its
//! type names through the runtime's bounded readers (`sce/event_payload.h`),
//! and answers the sentence of a refusal, or NULL. A reader text the walk
//! composes is an expression of that sentence over the value at the reader's
//! binding (`sce_at`), the place `sce_into` (a `void *`, which the function's
//! typed parameter takes as it is), and the path `sce_path` the caller holds,
//! which each reader extends by the part it reads and leaves at the refused
//! one. Every bound is the type's own: a list past its bound, a text or a
//! byte string past its bound, is refused whole before anything of it is
//! kept, and nothing is cut.
//!
//! **Writers.** A writer is the statements that write a value bare where the
//! wire writer `sce_wire` (a `sce_forge_wire_t *`, `sce/c/forge/wire.h`)
//! stands, part by part: a scalar is a value, a list and a record a container
//! of parts. An element and a present value are bound to `sce_item_<depth>`,
//! a pointer to it, in a block of their own. Every local a writer declares
//! around the writer of a part is numbered by the depth of the bindings it
//! stands inside (`write_local`), so a binding never reads itself, and a part
//! nested in another, whose block stands inside the outer one's, shadows none
//! of the outer one's locals (`-Wshadow`). A host builds a
//! payload by hand, so each writer holds the value to its type as it writes
//! it: a list past the room of its type, a text with no end in its buffer, a
//! byte string past its buffer and an enum value no variant names each refuse
//! the object whole (section 5.4, `sce_forge_wire_refuse`).

use std::cell::RefCell;
use std::collections::BTreeSet;

use super::*;

/// The name a C11 reader binds the text of a part to: the element a list's
/// cursor hands out, a record's field, the present value of one that may be
/// absent.
const C11_READ_BINDING: &str = "sce_at";

/// The place a C11 reader fills, a `void *` to the part's own type.
pub const C11_INTO: &str = "sce_into";

/// The path a C11 reader names the place it refused by, and the room of it.
pub const C11_PATH: &str = "sce_path";
pub const C11_PATH_CAP: &str = "sce_path_cap";

/// The place a C11 reader writes the bound a refused value broke into, a
/// `uint32_t *`: a text's or a byte string's bound for `tooLong`, a list's bound
/// for `tooMany` and its lower count for `tooFew` (docs/adr/0087, section 2.4),
/// written only where the reader refuses. A lift names it in its refusal
/// record; a delivery's reason names the path alone.
pub const C11_BOUND: &str = "sce_bound";

/// The member of a C11 union that holds its tag, a value of the machine's enum
/// of it, whatever key the tag is written under (docs/adr/0092, section 7, the
/// C11 row: `.tag`).
pub const C11_UNION_TAG: &str = "tag";

/// The member of a C11 union that holds the record of its case, a C `union` of
/// one member per case that holds a record (section 7, the C11 row: `.as`).
pub const C11_UNION_CASES: &str = "as";

/// The wire writer a C11 writer writes through, a `sce_forge_wire_t *`.
pub const C11_WIRE: &str = "sce_wire";

/// The type a C11 machine holds a byte string it is lent in: the runtime's
/// view of bytes another holder keeps (`sce/c/forge/bytes.h`), whose `data` and
/// `len` are the members a reader names in the buffer of a bound too
/// ([`ComposedSpelling::bytes_type`]), so a reader reads either by one
/// spelling. A record of a row of a link holds a byte string of its own as
/// one (docs/adr/0111, D2, as amended 2026-12-08).
pub const C11_LENT_BYTES: &str = "sce_forge_bytes_view_t";

/// The name a C11 writer binds a pointer to an element, a present value or the
/// record of a union's case to, numbered by the depth it is bound at
/// (`write_local`), so the binding never reads itself: the value it points into
/// is read through the binding one depth out.
const C11_WRITE_BINDING: &str = "sce_item";

/// The index a C11 writer walks the elements of a list by.
const C11_WRITE_INDEX: &str = "sce_i";
/// The frames, the count of states and the stop of the check a writer holds a
/// regular expression to (docs/adr/0149, D3), one of each per depth.
const C11_WRITE_FRAMES: &str = "sce_frames";
const C11_WRITE_STATES: &str = "sce_states";
const C11_WRITE_STOP: &str = "sce_stop";

/// The pointer to a union a C11 writer writes, and the declared name of the
/// case the union is in.
const C11_WRITE_UNION: &str = "sce_union";
const C11_WRITE_VARIANT: &str = "sce_variant";

/// The local `name` a C11 writer declares around the writer of a part of a
/// value spelled inside `depth` bindings ([`Held::depth`]), numbered by that
/// depth. The writer of a part stands in a block inside the block of the
/// writer of the value that holds it, so locals of one name at two depths
/// would shadow one another (`-Wshadow`); writers of parts side by side stand
/// in blocks of their own, and share their names.
fn write_local(name: &str, depth: usize) -> String {
    format!("{name}_{depth}")
}

/// The type a C11 writer's binding of a part names, which the walk gives every
/// part a C11 writer binds ([`ComposedSpelling::written_type`], a union's
/// record type).
fn c11_written(ty: Option<&str>) -> &str {
    ty.expect("the C11 spelling names the type of every part its writer binds")
}

/// The name a C11 copy binds a pointer to an element or a present value to.
const C11_COPY_BINDING: &str = "sce_copied";

/// Why a C11 copy meets no value whose parts change their type: a C11 machine
/// takes a composed value whole only into a list variable, whose element is a
/// number, a `bool` or a record of entries (docs/SCE_ACCEPTED_SUBSET.md section
/// 2.15), each of one type in the list it is copied from and the one it is
/// copied into.
const C11_COPIES_ELEMENTS_AS_THEY_ARE: &str =
    "a C11 machine takes a list whole only into a list variable, whose element is a number, a \
     bool or a record of entries, of one type on both sides of the copy";

/// The declarations and reader functions a C11 walk reached, each once, in the
/// order it reached them, an inner part's before the outer one that names it.
#[derive(Debug, Default)]
struct Reached {
    /// Each type a part is held in, by its name, with its declaration.
    types: Vec<String>,
    type_names: BTreeSet<String>,
    types_taken: usize,
    /// Each reader function, and each function that makes a machine's value
    /// of a received message's part from its unit's
    /// ([`C11Composed::made_by`]), by its name, with its definition.
    readers: Vec<String>,
    reader_names: BTreeSet<String>,
    readers_taken: usize,
}

/// The C11 spellings of the walks, for the machine `machine`, whose symbols
/// carry its suite prefix (section 7.1, the C11 row).
///
/// What a walk reaches is declared once by the machine: the types of the
/// parts ([`Self::take_declarations`], which a record's declaration takes
/// first, [`ComposedSpelling::record_def`]) and the reader functions
/// ([`Self::take_readers`]). One spelling walks every payload of a machine, so
/// a type or a reader two payloads share is declared once.
pub struct C11Composed<'a> {
    pub machine: &'a str,
    /// The type each enum the machine holds is declared as (`<document>_enum_t`,
    /// [`crate::forge::static_lowering::StaticTarget::enum_type`]), by the name
    /// the statechart holds it by: what an enum's declared name is written by.
    enums: BTreeMap<String, String>,
    reached: RefCell<Reached>,
    /// docs/adr/0175, D11: where each whole value the walk spelled is kept
    /// ([`crate::forge::static_lowering::CWhole`]), so a place takes it where
    /// it stands: the machine's target's own where the target handed the walk
    /// out ([`Self::keeping_wholes`]), and the walk's own otherwise, which
    /// the functions it defines write their values by.
    wholes: crate::forge::static_lowering::CWholes,
}

impl<'a> C11Composed<'a> {
    /// The spelling of the machine `machine`, which holds each enum of `enums`
    /// (by the statechart's name for it) in the type it maps it to.
    pub fn new(machine: &'a str, enums: BTreeMap<String, String>) -> Self {
        Self {
            machine,
            enums,
            reached: RefCell::new(Reached::default()),
            wholes: crate::forge::static_lowering::CWholes::default(),
        }
    }

    /// This spelling, keeping each whole value it spells in `wholes`, the
    /// machine's target's (docs/adr/0175, D11), where the target keeps any.
    pub(crate) fn keeping_wholes(
        mut self,
        wholes: Option<crate::forge::static_lowering::CWholes>,
    ) -> Self {
        if let Some(wholes) = wholes {
            self.wholes = wholes;
        }
        self
    }

    /// `text`, the spelling of the whole value `whole`, kept where the
    /// walk keeps its wholes ([`Self::wholes`]).
    fn spelled(&self, text: String, whole: crate::forge::static_lowering::CWhole) -> String {
        crate::forge::static_lowering::c11_spelled(Some(&self.wholes), text, whole)
    }

    /// The statements that write `value`, a value this walk spelled or any
    /// other, into the place `dest` where it stands
    /// ([`crate::forge::static_lowering::c11_put`]).
    fn write_in_place(&self, dest: &str, value: &str) -> String {
        crate::forge::static_lowering::c11_put(Some(&self.wholes), dest, value)
    }

    /// The list of the type `list_ty` made of the `{value}.len` elements at
    /// `{value}.{items}` by the constructor its declaration holds
    /// (`c11_list_def`), kept as a whole a place takes where it stands.
    fn list_of(&self, list_ty: &str, value: &str, items: &str) -> String {
        self.spelled(
            format!("{}_of({value}.{items}, {value}.len)", stem(list_ty)),
            crate::forge::static_lowering::CWhole::List {
                ty: list_ty.to_string(),
                data: format!("{value}.{items}"),
                len: format!("{value}.len"),
            },
        )
    }

    /// The declarations of the types the walks reached since the last call,
    /// an inner one first, each under the guard of its name.
    pub fn take_declarations(&self) -> Vec<String> {
        let mut reached = self.reached.borrow_mut();
        let taken = reached.types_taken;
        reached.types_taken = reached.types.len();
        reached.types[taken..].to_vec()
    }

    /// The reader functions the walks reached since the last call, a reader of
    /// a part before the reader of the value that holds it, and the functions
    /// that make a machine's value from a unit's, a part's before the one of
    /// the value that holds it.
    pub fn take_readers(&self) -> Vec<String> {
        let mut reached = self.reached.borrow_mut();
        let taken = reached.readers_taken;
        reached.readers_taken = reached.readers.len();
        reached.readers[taken..].to_vec()
    }

    /// Note the declaration `def` of the type `name`, once.
    fn declare(&self, name: &str, def: impl FnOnce() -> String) {
        if self.reached.borrow().type_names.contains(name) {
            return;
        }
        let def = def();
        let mut reached = self.reached.borrow_mut();
        reached.type_names.insert(name.to_string());
        reached.types.push(def);
    }

    /// The call of the reader function of the type `ty` over the value at
    /// `value`, defined once by `body`, the statements of the function over
    /// its parameters `sce_value` and `sce_out`, a `ty *`.
    ///
    /// The definition stands under a guard of its name, as a type's does, so a
    /// machine whose payload channel and whose `<sce:lift>` each read a value of
    /// one type, each through a spelling of its own, defines its reader once.
    fn reader_of(
        &self,
        name: &str,
        ty: &str,
        value: &str,
        body: impl FnOnce() -> String,
    ) -> String {
        let function = format!("sce_composed_read_{name}");
        self.define(&function, || {
            format!(
                "/* docs/adr/0086, section 4: a value of `{ty}` read out of the text at `sce_value`\n   \
                 into `sce_out`, refused whole, its path left in `{C11_PATH}` and the bound it broke\n   \
                 in `*{C11_BOUND}`, when it is outside its type. */\n\
                 SCE_C_UNUSED static const char *{function}(const char *sce_value, {ty} *sce_out, char \
                 *{C11_PATH},\n        size_t {C11_PATH_CAP}, uint32_t *{C11_BOUND}) {{\n    \
                 (void){C11_PATH};\n    (void){C11_PATH_CAP};\n    (void){C11_BOUND};\n{}}}",
                body()
            )
        });
        format!("{function}({value}, {C11_INTO}, {C11_PATH}, {C11_PATH_CAP}, {C11_BOUND})")
    }

    /// Note the function `function`, defined by `def`, once, under a guard of
    /// its name, as a reader is ([`Self::reader_of`]), among the functions
    /// [`Self::take_readers`] answers.
    fn define(&self, function: &str, def: impl FnOnce() -> String) {
        if self.reached.borrow().reader_names.contains(function) {
            return;
        }
        let guard = function.to_uppercase();
        let def = format!("#ifndef {guard}\n#define {guard}\n{}\n#endif\n", def());
        let mut reached = self.reached.borrow_mut();
        reached.reader_names.insert(function.to_string());
        reached.readers.push(def);
    }

    /// The call of the function that makes a value of the machine's `to_ty`
    /// from `held`, a value of `from_ty` as a unit declares it, defined once
    /// by `def` over the function's name (docs/SCE_TEST_PROFILE.md §12.3): C
    /// has no closure to make a part by where its value is read, so a part
    /// that is made part by part is made by a function of the machine
    /// ([`ComposedSpelling::take_functions`]), named by the two types, which
    /// say all it does.
    fn made_by(
        &self,
        to_ty: &str,
        from_ty: &str,
        held: &Held,
        def: impl FnOnce(&str) -> String,
    ) -> String {
        let function = format!("{}_from_{}", stem(to_ty), stem(from_ty));
        self.define(&function, || def(&function));
        format!("{function}({})", value_of(held))
    }

    /// [`Self::made_by`] of a value of a struct type (docs/adr/0175, D11): the
    /// function `def` defines writes the value where its place stands,
    /// handed the place and a pointer to `held` (`void f(T *made, const U
    /// *value)`), so neither the value nor the unit's is held in a frame. The
    /// spelling is kept as a whole a place takes by calling the function
    /// ([`crate::forge::static_lowering::CWhole::Made`]); `held` is a place.
    fn made_in_place_by(
        &self,
        to_ty: &str,
        from_ty: &str,
        held: &Held,
        def: impl FnOnce(&str) -> String,
    ) -> String {
        let function = format!("{}_from_{}", stem(to_ty), stem(from_ty));
        self.define(&function, || def(&function));
        let from = value_of(held);
        self.spelled(
            format!("{function}({from})"),
            crate::forge::static_lowering::CWhole::Made {
                ty: to_ty.to_string(),
                function,
                from,
                staged: None,
            },
        )
    }

    /// The statement that writes the JSON value `value`, a `sce_forge_wire_value_t`,
    /// where the writer stands.
    fn put(value: &str) -> String {
        format!("sce_forge_wire_put_value({C11_WIRE}, {value});\n")
    }

    /// The JSON of the byte string the record at `record` holds lent as its
    /// field `field` ([`C11_LENT_BYTES`]): its byte-exact Latin-1 text, as
    /// [`ComposedSpelling::write_bytes`] writes one held in a buffer. A view
    /// has no room of its own to hold its length to, so the length is held to
    /// `max`, the bound of the field's type, and one past it refuses the
    /// object.
    pub fn write_lent_bytes(&self, max: u32, record: &Held, field: &str) -> String {
        let value = value_of(&record.part(self.write_field(record, field)));
        format!(
            "if ({value}.len > {max}u) {{\n    sce_forge_wire_refuse({C11_WIRE});\n}} else {{\n    {}}}\n",
            Self::put(&format!("sce_forge_wire_bytes({value})"))
        )
    }
}

/// The value `held` is, or the one it points to: what a writer and a copy
/// read a part through.
fn value_of(held: &Held) -> String {
    if held.by_reference {
        format!("(*{})", held.text)
    } else {
        format!("({})", held.text)
    }
}

/// Whether a C11 machine holds the enum of the document `document` in
/// `machine_ty`, the type the document's own header declares, which its unit
/// holds a value in: a value then crosses as it is
/// ([`ComposedSpelling::unit_enum`]).
fn holds_enum_as_its_document(machine_ty: &str, document: &str) -> bool {
    machine_ty == crate::forge::static_lowering::c11_enum_type(document)
}

/// Whether the machine holds an element of `elem`, the element of a list as
/// a unit declares it, in `elem_ty`, the type the unit holds it in, so the
/// walk copies the element as it is: a number, a `bool` and a text, which the
/// unit holds in the machine's own types ([`ComposedSpelling::unit_whole`]),
/// and an enum the machine holds in its document's own type
/// ([`holds_enum_as_its_document`]). `documents` as [`UnitPart::documents`].
fn unit_element_as_it_is(
    elem: &ValueType,
    documents: &BTreeMap<String, String>,
    elem_ty: &str,
) -> bool {
    match elem {
        ValueType::Scalar(SceType::Enum(reference)) => documents
            .get(&reference.alias)
            .is_some_and(|document| holds_enum_as_its_document(elem_ty, document)),
        ValueType::Scalar(_) | ValueType::Text { .. } | ValueType::Regexp { .. } => true,
        ValueType::Bytes { .. }
        | ValueType::Optional { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => false,
    }
}

/// What a map or a set field of a record starts at in the record's literal
/// ([`ComposedSpelling::empty_map`]): the zero storage the machine's memset
/// made, named member by member so no brace is left to a compiler's reading,
/// which is no map (`sce/c/forge/map.h`: `layout` is what a map is) until the
/// record's maps are started ([`ComposedSpelling::record_maps_start`]).
const C11_UNSTARTED_MAP: &str = "{ .core = { .layout = NULL } }";

/// `name` without the `_t` its type name ends in: what the name of a function
/// of the type is made of.
fn stem(ty: &str) -> &str {
    ty.trim_end_matches("_t")
}

/// The statements of a reader whose one refusal names `bound`: the refusal of
/// the runtime's `read`, the bound written where it refuses
/// ([`C11_BOUND`]).
fn refused_at_bound(read: &str, bound: u32) -> String {
    format!(
        "    const char *const sce_refusal = {read};\n    if (sce_refusal != NULL) {{\n        \
         *{C11_BOUND} = {bound}u;\n    }}\n    return sce_refusal;\n"
    )
}

/// The identifier of the case `variant` of a C11 union: its member of the
/// union's `as`, named as the variant in snake case (docs/adr/0092, section 7
/// item 1), on a machine's union as on a unit's.
pub fn c11_case_ident(variant: &str) -> String {
    crate::letter_case::to_snake_case(variant.to_string())
}

/// The read of the record of the case `variant` where a test proved it, after
/// the union's value: its member of `as` (section 7, the C11 row).
fn c11_case_read(variant: &str) -> String {
    format!("{C11_UNION_CASES}.{}", c11_case_ident(variant))
}

/// The name of the accessor a field several cases share is written through,
/// after the union's type ([`SharedFieldDef`]): a function of the union's type
/// whose other cases end the process, as a C++ and a Go union's are.
fn c11_shared_read(field: &str) -> String {
    format!(
        "proven_field_{}",
        crate::letter_case::to_snake_case(field.to_string())
    )
}

/// What follows a C11 union's value to read `member` where it may be in the
/// cases `left` ([`ComposedSpelling::union_member`]), as [`union_member_of`]
/// reads it: the tag's member, or the field of the one case left through that
/// case's member of `as`. A field several cases share has no member path that
/// names it in each: the expression lowering reads it by a test of the tag over
/// the cases left ([`c11_shared_union_read`]), so `Err` here names that read.
pub fn c11_union_member(
    union: &ScopedUnion,
    left: &[&ScopedCase],
    member: &str,
) -> Result<String, String> {
    match union_member_of(union, left, member)? {
        UnionMember::Tag => Ok(C11_UNION_TAG.to_string()),
        UnionMember::Case(case) => Ok(format!("{}.{member}", c11_case_read(&case.variant.name))),
        UnionMember::Shared => Err(format!(
            "`{member}` of `union:{}`, which the cases {} share, is read on C11 by a test of the \
             tag over those cases, which no member path after the union's value spells \
             (docs/adr/0092, section 6.1)",
            union.name,
            left.iter()
                .map(|case| format!("`{}`", case.variant.name))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// The C11 read of `member` of the union value `holder`, a parameter or a local
/// of an algorithm spelled as C11 names it, whose type is the struct the
/// union's own unit declares (docs/adr/0092, section 7, the C11 row, and
/// Landing order step 5), where the value may be in the cases `left`, as
/// [`unit_union_member_of`] classifies it: the tag as its member, which the
/// unit's struct holds whatever key the tag is written under; the field of the
/// one case left, as that case's member of `as`; or the field the cases left
/// each declare, read by a conditional over the tag whose last arm is the last
/// case left, the narrowing having proved the value is in one of them. A
/// parameter and a local are names, so reading the holder once per case reads
/// one value. The tag's constants are the ones the tag's enum document
/// declares, which the union's unit includes. A case's record is the payload
/// struct its event schema's unit declares, whose fields are named as the
/// schema writes them ([`crate::forge::local_spelling::event_schema_field_ident`]).
/// `Err` as [`unit_union_member_of`]'s.
pub fn c11_unit_union_read(
    holder: &str,
    union: &ScopedUnion,
    left: &[&ScopedCase],
    member: &str,
) -> Result<String, String> {
    use crate::forge::expr::c_tree::{CBinOp, CExpr};
    let field = crate::forge::local_spelling::event_schema_field_ident(
        member,
        crate::language::Language::C11,
    );
    let held = || CExpr::atom(holder);
    let read = |case: &ScopedCase| {
        held()
            .field(c11_case_read(&case.variant.name))
            .field(field.as_str())
    };
    let read = match unit_union_member_of(union, left, member)? {
        UnionMember::Tag => held().field(C11_UNION_TAG),
        UnionMember::Case(case) => read(case),
        UnionMember::Shared => {
            let tag_enum = union
                .scope
                .enums
                .get(&union.tag_enum)
                .map(|held| held.name.as_str())
                .ok_or_else(|| {
                    format!(
                        "`union:{}` has its tag of the enum `{}`, which its scope does not hold",
                        union.name, union.tag_enum
                    )
                })?;
            let mut cases = left.iter().rev();
            let Some(last) = cases.next() else {
                return Err(format!(
                    "`{member}` of `union:{}` is read where no case is left",
                    union.name
                ));
            };
            let mut conditional = read(last);
            for case in cases {
                let tag = CExpr::atom(crate::forge::enum_naming::variant_ident(
                    crate::language::Language::C11,
                    tag_enum,
                    &case.variant.name,
                ));
                conditional = CExpr::conditional(
                    CExpr::binary(CBinOp::Eq, held().field(C11_UNION_TAG), tag),
                    read(case),
                    conditional,
                );
            }
            conditional
        }
    };
    // The read stands where the expression emitter splices it as it is
    // (`ExprKind::Raw`), so it is printed as one operand.
    Ok(read.as_operand())
}

/// The read of `member` of a C11 union where it may be in the cases `left`
/// and is a field those cases share ([`UnionMember::Shared`]): one member path
/// after the union's value per case left, each with the constant of the tag's
/// enum that names that case, which `constant` answers for a variant's
/// declared name. C has no expression that takes a case apart, so the
/// expression lowering reads it by a conditional over the tag whose last arm
/// is the last case, the narrowing having proved the value is in one of them.
/// `None` for any other read, which [`c11_union_member`] spells.
pub fn c11_shared_union_read(
    union: &ScopedUnion,
    left: &[&ScopedCase],
    member: &str,
    constant: &dyn Fn(&str) -> Option<String>,
) -> Result<Option<Vec<(String, String)>>, String> {
    if union_member_of(union, left, member)? != UnionMember::Shared {
        return Ok(None);
    }
    left.iter()
        .map(|case| {
            let variant = case.variant.name.as_str();
            let tag = constant(variant).ok_or_else(|| {
                format!(
                    "`union:{}`: the statechart's enum of its tag declares no variant \
                     `{variant}`",
                    union.name
                )
            })?;
            Ok((tag, format!("{}.{member}", c11_case_read(variant))))
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Some)
}

/// The JSON text of the key `id`, quoted and escaped, as a C string literal's
/// body, and its length in bytes with the colon after it.
fn c11_key(id: &str) -> (String, usize) {
    let json = format!(
        "\"{}\"",
        crate::literal_escape::escape_json_string(id.to_string())
    );
    let len = json.len() + 1;
    (crate::literal_escape::escape_c(json), len)
}

/// The statements that write each of `fields`, each its id with the
/// statements of its value ([`super::field_writers`]), as a pair of the top
/// object the wire writer `sce_wire` stands in, its key ascending by its
/// bytes (ARCHITECTURE.md, "JSON Object Key Order", at every depth): what the
/// inject seam writes a payload as.
pub fn c11_pairs(fields: &[(String, String)]) -> String {
    // A record's ids are distinct, so the pairs order by their ids.
    let mut sorted: Vec<&(String, String)> = fields.iter().collect();
    sorted.sort();
    sorted
        .into_iter()
        .map(|(id, written)| {
            let (key, _) = c11_key(id);
            format!("sce_forge_wire_pair_key({C11_WIRE}, \"{key}\");\n{written}")
        })
        .collect()
}

/// The most bytes of the path below a value of `ty`, written in the scope
/// `within` names, that a reader of it extends the path by (docs/adr/0086,
/// section 4.2): a `/` and the field's id for each record on the way, a `/`
/// and the digits of the last index for each list, nothing for an optional
/// value, whose present value stands where it does. What the buffer a C11
/// lift names a refused place in is sized by. `Err` names a part no C11 walk
/// reads (a record or a union the statechart does not hold).
pub fn c11_path_len(
    ty: &ValueType,
    within: Option<&str>,
    records: &dyn RecordEnv,
) -> Result<u64, String> {
    Ok(match ty {
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Decimal(_) => 0,
        ValueType::Optional { elem } => c11_path_len(elem, within, records)?,
        ValueType::List { elem, max } => {
            let last = max.max.saturating_sub(1);
            1 + last.to_string().len() as u64 + c11_path_len(elem, within, records)?
        }
        ValueType::Record { alias } => {
            let held = records.record(within, alias)?;
            let mut longest = 0;
            for field in &held.schema.fields {
                let below = c11_path_len(&field.sce_type, Some(held.alias), records)?;
                longest = longest.max(1 + field.id.len() as u64 + below);
            }
            longest
        }
        // A field of a case stands at the union's own place (docs/adr/0092,
        // section 2.1), so the longest path below a union is the longest below
        // any case's record, or the tag's, where a refusal of the tag stands.
        ValueType::Union { alias } => {
            let held = records.union(within, alias)?;
            let mut longest = 1 + held.union.tag.len() as u64;
            for case in &held.union.cases {
                if let Some(record) = &case.record {
                    let below = c11_path_len(
                        &ValueType::Record {
                            alias: record.clone(),
                        },
                        Some(&held.key),
                        records,
                    )?;
                    longest = longest.max(below);
                }
            }
            longest
        }
        // docs/adr/0108, D7: no lift reads a map, which has no wire form.
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(crate::forge::value_type::map_unlowered(&ty.to_string()))
        }
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
        // docs/adr/0163, "Amendment (2026-12-25)", A5: C11 serves no
        // JSON object of no schema.
        ValueType::JsonObject(_) => {
            return Err(crate::forge::value_type::json_object_unserved_on(
                &ty.to_string(),
                crate::language::Language::C11,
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

/// The C11 function `name` that writes a value of the union `to_ty` where it
/// stands, mapped case by case from a value of the union `from_ty`, opening
/// with the sentence `why`: the machine's own struct and the one the union's
/// unit declares, each of which answers the declared name of the case a value
/// is in (`<stem>_variant`), the name its tag is written as (docs/adr/0092,
/// section 7, the C11 row). The function is handed the place and a pointer to
/// the leaving value (`void f(T *made, const U *value)`), so neither union is
/// held in its frame (docs/adr/0175, D11). One arm per case of `arms`, which
/// binds a pointer to the case's record of the leaving value to `binding`
/// where the case holds one, of the type the arm names, and writes the arm's
/// value, the case the value arrives as, where the place stands by `put`.
/// C checks no case analysis for exhaustiveness, so the property that a case
/// either side gains is a build error is the function's regeneration with the
/// document, which writes one arm per case of the union as the statechart
/// imports it; a value in no case, which no constructor builds, ends the
/// process rather than cross as the zeroed struct, as Go's adapter panics.
/// What an adapter maps a union across a call by, and what a received
/// message's union is made by ([`ComposedSpelling::unit_union`]). `None`
/// where a case that holds a record names no type of it.
pub fn c11_union_crossing(
    name: &str,
    from_ty: &str,
    to_ty: &str,
    why: &str,
    binding: &str,
    arms: &[UnitUnionArm],
    put: &dyn Fn(&str, &str) -> String,
) -> Option<String> {
    let mut written = String::new();
    for arm in arms {
        let bound = if arm.holds_record {
            format!(
                "        const {} *const {binding} = &value->{C11_UNION_CASES}.{};\n",
                arm.record_ty.as_deref()?,
                c11_case_ident(&arm.variant)
            )
        } else {
            String::new()
        };
        written.push_str(&format!(
            "    if (sce_text_compare(variant, \"{}\") == 0) {{\n{bound}        {}\n        \
             return;\n    }}\n",
            crate::literal_escape::escape_c(arm.variant.clone()),
            put("(*made)", &arm.value)
        ));
    }
    Some(format!(
        "/* {why} */\n\
         static inline void {name}({to_ty} *made, const {from_ty} *value) {{\n    \
         const char *const variant = {}_variant(value);\n    \
         if (variant == NULL) {{\n        SCE_UNREACHED();\n    }}\n{written}    SCE_UNREACHED();\n}}",
        stem(from_ty)
    ))
}

/// What a C11 unit names from outside the type of the part `part`
/// ([`crate::forge::schema_unit_type::UnitNames`]), as the event schema's unit
/// that holds it names it (`SchemaUnitNames` of the generator): a number and a
/// `bool` as every field of a unit spells them, an enum as the typedef its
/// document's header declares, a record as the payload type its event
/// schema's header declares, a union as the typedef its document's header
/// declares, each found in the scope the part is written in.
struct C11UnitNames<'p> {
    part: &'p UnitPart<'p>,
}

impl C11UnitNames<'_> {
    /// The document of the enum the statechart holds as `alias`, or the alias
    /// itself for one it holds no document of.
    fn document(&self, alias: &str) -> String {
        self.part
            .documents
            .get(alias)
            .cloned()
            .unwrap_or_else(|| alias.to_string())
    }
}

impl crate::forge::schema_unit_type::UnitNames for C11UnitNames<'_> {
    fn scalar(&self, ty: &SceType) -> String {
        match ty {
            SceType::Enum(reference) => crate::forge::unit_names::enum_qualified_type(
                &self.document(&reference.alias),
                crate::language::Language::C11,
            ),
            other => crate::forge::type_spelling::c_type(other).to_string(),
        }
    }
    fn record(&self, alias: &str) -> Option<String> {
        let held = self.part.records.record(self.part.within, alias).ok()?;
        Some(crate::forge::payload_names::event_schema_payload_type(
            &held.schema.name,
            crate::language::Language::C11,
        ))
    }
    fn union(&self, alias: &str) -> Option<String> {
        let held = self.part.records.union(self.part.within, alias).ok()?;
        Some(crate::forge::unit_names::union_unit_type(
            &held.union.name,
            crate::language::Language::C11,
        ))
    }
    fn enum_mangle(&self, alias: &str) -> String {
        crate::letter_case::to_snake_case(self.document(alias))
    }
}

/// The type the C11 unit of a record holds the part `part` in: a field of one
/// entry that may be absent, of an enum, in the optional value named by the
/// enum's document (`sce_optional_enum_<document>_t`), as the unit spells
/// every field of one entry ([`UnitPart::entry`]) and a machine holds the same
/// value; every other part in the composition's own type, named by its
/// structure ([`crate::forge::schema_unit_type::unit_type`]), which the unit
/// declares. `Err` names a part whose type names a record or a union the scope
/// does not hold.
fn c11_unit_type(part: &UnitPart<'_>) -> Result<String, String> {
    use crate::forge::schema_unit_type::{unit_type, C11Declarations, UnitNames};
    let names = C11UnitNames { part };
    if let (true, ValueType::Optional { elem }) = (part.entry, part.ty) {
        if let ValueType::Scalar(SceType::Enum(reference)) = &**elem {
            return Ok(format!(
                "sce_optional_enum_{}_t",
                names.enum_mangle(&reference.alias)
            ));
        }
    }
    unit_type(
        crate::language::Language::C11,
        part.ty,
        &names,
        &mut C11Declarations::default(),
    )
}

impl ComposedSpelling for C11Composed<'_> {
    fn scalar_type(&self, ty: &SceType) -> String {
        crate::forge::type_spelling::c_type(ty).to_string()
    }
    // The buffer of the bound, which a variable and a record's field of that
    // bound hold a text in too, declared under its guard.
    fn text_type(&self, max: u32) -> String {
        let ty = crate::forge::static_lowering::c_string_storage_type(max);
        self.declare(&ty, || {
            crate::forge::static_lowering::c_string_storage_def(max)
        });
        ty
    }
    fn bytes_type(&self, max: u32) -> String {
        let ty = crate::forge::static_lowering::c_bytes_storage_type(max);
        self.declare(&ty, || {
            crate::forge::static_lowering::c_bytes_storage_def(max)
        });
        ty
    }
    // The one struct of a flag and a value (`sce/c/forge/optional.h`): the
    // runtime's own for a number or a `bool`, and one declared beside its
    // element for a text, a byte string, an enum or a struct.
    fn optional_type(&self, elem: &str) -> String {
        use crate::forge::static_lowering as lowering;
        let Some(name) = lowering::c11_optional_elem(elem) else {
            unreachable!("every C11 type a part is held in ends in `_t` or is a scalar: `{elem}`")
        };
        let ty = format!("sce_optional_{name}_t");
        if lowering::c11_scalar_word(elem).is_none() {
            self.declare(&ty, || {
                lowering::c11_optional_declaration(elem)
                    .unwrap_or_else(|| lowering::c11_optional_record_declaration(&name, elem))
            });
        }
        ty
    }
    fn list_type(&self, elem: &str, max: u32) -> String {
        use crate::forge::static_lowering as lowering;
        let ty = lowering::c11_list_type(elem, max);
        self.declare(&ty, || {
            lowering::c11_list_def(
                elem,
                max,
                &format!("docs/adr/0086, section 7.2: a list of at most {max} of `{elem}`."),
            )
        });
        ty
    }
    // The name a statechart's record variable of the same schema is held in
    // (`StaticTarget::record_type`), so a record a payload holds is the type a
    // variable holds.
    fn record_type(&self, alias: &str) -> String {
        crate::forge::static_lowering::c11_record_type(self.machine, alias)
    }
    // Plain data by the record rule: a struct of the schema's fields in the
    // schema's order, each named as the schema names it, which is how a read
    // names it, after the types of its fields. A C struct has no constructor
    // that could refuse a value, so a writer holds a host's value to its type
    // as it writes it, and no check is declared beside it.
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
        let mut parts = self.take_declarations();
        parts.push(format!(
            "/* docs/adr/0086, section 7.2: a `record:{alias}` a composed value holds. */\n\
             typedef struct {{\n{members}}} {ty};"
        ));
        parts.join("\n\n")
    }

    fn read_binding(&self) -> &'static str {
        C11_READ_BINDING
    }
    // The runtime's reader of the width (`sce/event_payload.h`), which refuses a
    // value the width cannot hold.
    fn read_scalar(&self, ty: &SceType, value: &str) -> String {
        format!(
            "sce_payload_value_{}({value}, {C11_INTO})",
            crate::forge::payload_names::c11_payload_value_suffix(ty)
        )
    }
    // By the variant's declared name, against the names the enum declares, in
    // place: a name it does not declare is refused.
    fn read_enum(&self, held: &MachineEnum, value: &str) -> String {
        let names: String = held
            .variants
            .iter()
            .map(|(declared, _)| {
                format!(
                    "\"{}\", ",
                    crate::literal_escape::escape_c(declared.clone())
                )
            })
            .collect();
        let values: String = held
            .variants
            .iter()
            .map(|(_, ident)| format!("{ident}, "))
            .collect();
        let ty = &held.ty;
        self.reader_of(stem(ty), ty, value, || {
            format!(
                "    static const char *const sce_names[] = {{ {names}}};\n    \
                 static const {ty} sce_values[] = {{ {values}}};\n    \
                 size_t sce_index = 0u;\n    \
                 const char *const sce_refusal =\n        \
                 sce_payload_value_variant(sce_value, sce_names, sizeof(sce_names) / \
                 sizeof(sce_names[0]), &sce_index);\n    \
                 if (sce_refusal != NULL) {{\n        return sce_refusal;\n    }}\n    \
                 *sce_out = sce_values[sce_index];\n    return NULL;\n"
            )
        })
    }
    // Into the buffer of the bound, its terminator after it; a text past it is
    // refused with that bound.
    fn read_text(&self, max: u32, value: &str) -> String {
        let ty = self.text_type(max);
        self.reader_of(stem(&ty), &ty, value, || {
            refused_at_bound(
                &format!("sce_payload_value_text(sce_value, sce_out->data, {max}u)"),
                max,
            )
        })
    }
    // Into the buffer of the bound, as a text is, then checked by the
    // runtime's RFC 9485 reader over frames of the reader's own, one for each
    // byte the bound allows (docs/adr/0149, D3). A refusal of too many states
    // names the bound of states it broke; any other names the bound of bytes.
    fn read_regexp(&self, max: u32, states: u32, value: &str) -> String {
        let ty = self.text_type(max);
        let frames = max.max(1);
        self.reader_of(&format!("{}_regexp", stem(&ty)), &ty, value, || {
            format!(
                "    sce_iregexp_frame_t sce_frames[{frames}u];\n    const char *const sce_refusal = \
                 sce_payload_value_regexp(sce_value, sce_out->data, {max}u, {states}u, \
                 sce_frames);\n    if (sce_refusal != NULL) {{\n        *{C11_BOUND} = sce_refusal == \
                 SCE_PAYLOAD_REFUSE_REGEXP_TOO_LARGE ? {states}u : {max}u;\n    }}\n    return \
                 sce_refusal;\n"
            )
        })
    }
    fn read_bytes(&self, max: u32, value: &str) -> String {
        let ty = self.bytes_type(max);
        self.reader_of(stem(&ty), &ty, value, || {
            refused_at_bound(
                &format!(
                    "sce_payload_value_bytes(sce_value, sce_out->data, {max}u, &sce_out->len)"
                ),
                max,
            )
        })
    }
    // `null` is absent; any other value is the present value, read as its type
    // is.
    fn read_optional(&self, value: &str, elem: &str, elem_ty: &str) -> String {
        let ty = self.optional_type(elem_ty);
        self.reader_of(stem(&ty), &ty, value, || {
            format!(
                "    if (sce_payload_is_null(sce_value)) {{\n        sce_out->present = false;\n        \
                 return NULL;\n    }}\n    {{\n        \
                 const char *const {C11_READ_BINDING} = sce_value;\n        \
                 void *const {C11_INTO} = &sce_out->value;\n        \
                 sce_out->present = true;\n        return {elem};\n    }}\n"
            )
        })
    }
    // The elements are counted when the list is opened, and a list past its
    // bound or short of its lower count is refused before any is read (section
    // 15.5), with the count it broke; each element is read into the next slot,
    // at its index's path.
    fn read_list(&self, value: &str, least: u32, max: u32, elem: &str, elem_ty: &str) -> String {
        let ty = self.list_type(elem_ty, max);
        let name = if least == 0 {
            stem(&ty).to_string()
        } else {
            format!("{}_from_{least}", stem(&ty))
        };
        self.reader_of(&name, &ty, value, || {
            format!(
                "    sce_payload_list_t sce_cursor;\n    \
                 const char *{C11_READ_BINDING} = NULL;\n    \
                 const char *sce_refusal = sce_payload_list_open_within(sce_value, {least}u, {max}u, \
                 &sce_cursor);\n    \
                 const size_t sce_head = sce_text_length({C11_PATH});\n    \
                 sce_out->len = 0u;\n    \
                 if (sce_refusal != NULL) {{\n        \
                 *{C11_BOUND} = (sce_refusal == SCE_PAYLOAD_REFUSE_SHORT_COUNT) ? {least}u : \
                 {max}u;\n        return sce_refusal;\n    }}\n    \
                 while (sce_payload_list_next(&sce_cursor, &{C11_READ_BINDING})) {{\n        \
                 void *const {C11_INTO} = &sce_out->data[sce_out->len];\n        \
                 (void)sce_payload_path_index({C11_PATH}, {C11_PATH_CAP}, {C11_PATH}, \
                 (uint32_t)sce_out->len);\n        \
                 sce_refusal = {elem};\n        \
                 if (sce_refusal != NULL) {{\n            return sce_refusal;\n        }}\n        \
                 {C11_PATH}[sce_head] = '\\0';\n        \
                 sce_out->len++;\n    }}\n    return NULL;\n"
            )
        })
    }
    // Each field read out of the object by its name, a field a later revision
    // added out of the schema's defaults where the value lacks it, at its own
    // path; a key the schema does not declare is never asked for.
    fn read_record(
        &self,
        value: &str,
        defaults: Option<&str>,
        ty: &str,
        fields: &[(String, String)],
    ) -> String {
        let defaults = defaults.map_or_else(
            || "NULL".to_string(),
            |json| format!("\"{}\"", crate::literal_escape::escape_c(json.to_string())),
        );
        let reads: String = fields
            .iter()
            .map(|(id, read)| {
                let id = crate::literal_escape::escape_c(id.clone());
                format!(
                    "    {{\n        const char *{C11_READ_BINDING} = NULL;\n        \
                     void *const {C11_INTO} = &sce_out->{id};\n        \
                     (void)sce_payload_path_join({C11_PATH}, {C11_PATH_CAP}, {C11_PATH}, \"{id}\");\n        \
                     sce_refusal = sce_payload_field(&sce_fields, \"{id}\", &{C11_READ_BINDING});\n        \
                     if (sce_refusal == NULL) {{\n            sce_refusal = {read};\n        }}\n        \
                     if (sce_refusal != NULL) {{\n            return sce_refusal;\n        }}\n        \
                     {C11_PATH}[sce_head] = '\\0';\n    }}\n"
                )
            })
            .collect();
        self.reader_of(stem(ty), ty, value, || {
            format!(
                "    sce_payload_fields_t sce_fields;\n    \
                 const char *sce_refusal = sce_payload_record_open(sce_value, {defaults}, &sce_fields);\n    \
                 const size_t sce_head = sce_text_length({C11_PATH});\n    \
                 if (sce_refusal != NULL) {{\n        return sce_refusal;\n    }}\n\
                 {reads}    return NULL;\n"
            )
        })
    }

    // A local of the block the element or the present value is written in,
    // which stands inside the block of every binding the value is written
    // inside: one name per depth.
    fn write_binding(&self, depth: usize) -> String {
        write_local(C11_WRITE_BINDING, depth)
    }
    // As a scalar param crosses (`StaticTarget::wire_value`): an integer of at
    // most 32 bits widened to 64 and a `float32` to `float64`, both exactly, and
    // a 64-bit integer as the text of its digits.
    fn write_scalar(&self, ty: &SceType, held: &Held) -> String {
        let value = value_of(held);
        let wired = match ty {
            SceType::Bool => format!("sce_forge_wire_bool({value})"),
            SceType::Int64 => format!("sce_forge_wire_wide_int((int64_t){value})"),
            SceType::Uint64 => format!("sce_forge_wire_wide_uint((uint64_t){value})"),
            SceType::Int8 | SceType::Int16 | SceType::Int32 => {
                format!("sce_forge_wire_int((int64_t){value})")
            }
            SceType::Uint8 | SceType::Uint16 | SceType::Uint32 => {
                format!("sce_forge_wire_uint((uint64_t){value})")
            }
            SceType::Float32 | SceType::Float64 => format!("sce_forge_wire_real((double){value})"),
            SceType::String | SceType::Bytes | SceType::Enum(_) => unreachable!(
                "a text, a byte string and an enum are each written by a writer of their own"
            ),
        };
        Self::put(&wired)
    }
    fn write_enum(&self, _held: &Held) -> String {
        unreachable!(
            "a C11 value of an enum is written by the enum's own function of its declared names, \
             which the walk names by its alias (`write_enum_of`)"
        )
    }
    // The name the enum's document declares for the value
    // (`<document>_declared_name`, `StaticTarget::enum_def`); a value no
    // variant names refuses the object.
    fn write_enum_of(&self, alias: &str, held: &Held) -> String {
        let ty = self.enums.get(alias).unwrap_or_else(|| {
            panic!(
                "`enum:{alias}` reached the C11 writer of a machine that holds no type for it: the \
                 static lowering declares every enum a composed value names before it is written"
            )
        });
        let named = format!("{}_declared_name", ty.trim_end_matches("_enum_t"));
        format!(
            "{{\n    const char *const sce_name = {named}({});\n    \
             if (sce_name == NULL) {{\n        sce_forge_wire_refuse({C11_WIRE});\n    }} else {{\n        \
             {}    }}\n}}\n",
            value_of(held),
            Self::put("sce_forge_wire_string(sce_name)")
        )
    }
    // The text up to its terminator, which a buffer a host filled by hand holds
    // inside its bound or not at all.
    fn write_text(&self, held: &Held) -> String {
        let value = value_of(held);
        format!(
            "if (sce_text_find_byte({value}.data, '\\0', sizeof({value}.data)) == NULL) {{\n    \
             sce_forge_wire_refuse({C11_WIRE});\n}} else {{\n    {}}}\n",
            Self::put(&format!("sce_forge_wire_string({value}.data)"))
        )
    }
    // docs/adr/0149, D3: the text up to its terminator, as a text is written,
    // held first to RFC 9485 and the build's bound of states over frames of its
    // own: the inject seam writes a payload a host filled by hand, so one that
    // holds no regular expression of its type refuses the wire, and the seam
    // queues nothing, as a text a buffer holds no terminator of refuses it.
    fn write_regexp(&self, max: u32, states: u32, held: &Held) -> String {
        let value = value_of(held);
        let (frames, counted, stop) = (
            write_local(C11_WRITE_FRAMES, held.depth),
            write_local(C11_WRITE_STATES, held.depth),
            write_local(C11_WRITE_STOP, held.depth),
        );
        format!(
            "{{\n    sce_iregexp_frame_t {frames}[{}u];\n    uint64_t {counted} = 0u;\n    \
             size_t {stop} = 0u;\n    if (sce_text_find_byte({value}.data, '\\0', \
             sizeof({value}.data)) == NULL || sce_iregexp_check({value}.data, \
             sce_text_length({value}.data), {frames}, {max}u, &{counted}, &{stop}) != \
             SCE_IREGEXP_VALID || {counted} > {states}u) {{\n        \
             sce_forge_wire_refuse({C11_WIRE});\n    }} else {{\n        {}    }}\n}}\n",
            max.max(1),
            Self::put(&format!("sce_forge_wire_string({value}.data)"))
        )
    }
    // Its byte-exact Latin-1 text, as a byte string param crosses.
    fn write_bytes(&self, held: &Held) -> String {
        let value = value_of(held);
        format!(
            "if ({value}.len > sizeof({value}.data)) {{\n    sce_forge_wire_refuse({C11_WIRE});\n}} \
             else {{\n    {}}}\n",
            Self::put(&format!(
                "sce_forge_wire_bytes((sce_forge_bytes_view_t){{ {value}.data, {value}.len }})"
            ))
        )
    }
    // The type the machine holds the part in, which each binding of a
    // pointer to a part names (no `__typeof__`, a GNU extension): the enum's
    // own type for a value of an enum the machine holds by its alias.
    fn written_type(
        &self,
        ty: &ValueType,
        within: Option<&str>,
        records: &dyn RecordEnv,
    ) -> Result<Option<String>, String> {
        let enums: BTreeMap<String, MachineEnum> = self
            .enums
            .iter()
            .map(|(alias, ty)| {
                (
                    alias.clone(),
                    MachineEnum {
                        alias: alias.clone(),
                        ty: ty.clone(),
                        variants: Vec::new(),
                    },
                )
            })
            .collect();
        machine_type(ty, within, records, &enums, self).map(Some)
    }
    // `null` where it is absent, and its present value where it is present.
    fn write_optional(&self, held: &Held, elem: &str, elem_ty: Option<&str>) -> String {
        let value = value_of(held);
        let item = self.write_binding(held.depth);
        format!(
            "if ({value}.present) {{\n    \
             const {} *const {item} = &{value}.value;\n\
             {elem}}} else {{\n    {}}}\n",
            c11_written(elem_ty),
            Self::put("sce_forge_wire_null()")
        )
    }
    // Each element in the list's order, after the count is held to the room
    // of the list's type.
    fn write_list(&self, held: &Held, elem: &str, elem_ty: Option<&str>) -> String {
        let value = value_of(held);
        let index = write_local(C11_WRITE_INDEX, held.depth);
        let item = self.write_binding(held.depth);
        let elem_ty = c11_written(elem_ty);
        format!(
            "if ({value}.len > sizeof({value}.data) / sizeof({value}.data[0])) {{\n    \
             sce_forge_wire_refuse({C11_WIRE});\n}} else {{\n    \
             sce_forge_wire_open_container({C11_WIRE}, '[');\n    \
             for (size_t {index} = 0u; {index} < {value}.len; ++{index}) {{\n        \
             const {elem_ty} *const {item} = &{value}.data[{index}];\n        \
             sce_forge_wire_next_in_container({C11_WIRE});\n{elem}    }}\n    \
             sce_forge_wire_close({C11_WIRE});\n}}\n"
        )
    }
    fn write_field(&self, held: &Held, field: &str) -> String {
        format!("{}.{field}", value_of(held))
    }
    // The count held first, as the list's room is: a list short of its
    // field's lower count refuses the wire before any of it is written.
    fn send_counted(&self, held: &Held, _field: &str, least: u32, sent: String) -> Option<String> {
        Some(format!(
            "if ({}.len < {least}u) {{\n    sce_forge_wire_refuse({C11_WIRE});\n}} else {{\n{sent}}}\n",
            value_of(held)
        ))
    }
    // An object of the fields, its keys ascending by their bytes.
    fn write_record(&self, fields: &[(String, String)]) -> String {
        // A record's ids are distinct, so the members order by their ids.
        let mut sorted: Vec<&(String, String)> = fields.iter().collect();
        sorted.sort();
        let members: String = sorted
            .into_iter()
            .map(|(id, written)| {
                let (key, len) = c11_key(id);
                format!(
                    "sce_forge_wire_next_in_container({C11_WIRE});\n\
                     sce_forge_wire_put({C11_WIRE}, \"{key}:\", {len}u);\n{written}"
                )
            })
            .collect();
        format!(
            "sce_forge_wire_open_container({C11_WIRE}, '{{');\n{members}\
             sce_forge_wire_close({C11_WIRE});\n"
        )
    }

    fn copy_binding(&self) -> &'static str {
        C11_COPY_BINDING
    }
    // A C struct copies by assignment, an array it holds included.
    fn copy_whole(&self, held: &Held, _plain: bool) -> String {
        value_of(held)
    }

    // A record's unit names its fields as the schema does
    // ([`crate::forge::local_spelling::event_schema_field_ident`]); the value read
    // is the record a pointer or a place holds.
    fn unit_field(&self, held: &Held, field: &str) -> Option<String> {
        Some(format!(
            "{}.{}",
            value_of(held),
            crate::forge::local_spelling::event_schema_field_ident(
                field,
                crate::language::Language::C11
            )
        ))
    }
    // An element of the list's `items`, and the record of a case as the case's
    // member of the union's `as`, as an algorithm reads one
    // ([`c11_unit_union_read`]); each of the value a pointer or a place holds.
    fn unit_element(&self, held: &Held, index: u32) -> Option<String> {
        Some(format!("{}.items[{index}]", value_of(held)))
    }
    fn unit_case(&self, held: &Held, variant: &str) -> Option<String> {
        Some(format!("{}.{}", value_of(held), c11_case_read(variant)))
    }
    // A unit holds a byte string that is one entry of its record in the buffer
    // of its bound beside its length, and the machine in the buffer of the
    // same bound, which is filled from the view of the unit's bytes.
    fn unit_entry_bytes(&self, max: u32, held: &Held) -> String {
        self.copy_bytes(max, held)
    }
    // A unit holds a byte string that may be absent in the runtime's struct over
    // the buffer of its bound, which no branch takes from a received message yet
    // (`StaticTarget::take_branch`, a record of entries, refuses one by name), so
    // nor does this walk.
    fn unit_optional_entry_bytes(
        &self,
        _max: u32,
        _held: &Held,
        _machine_ty: &str,
    ) -> Option<String> {
        None
    }
    // A number, a `bool`, a text and an optional one of them are held by the
    // unit in the types the machine holds them in (the runtime's optional, the
    // buffer of a text's bound) and copied by assignment; a byte string a
    // composition holds is filled into the machine's buffer of its bound from
    // the view of the unit's, and a list of numbers, `bool`s or texts into
    // the machine's list of its bound from the unit's elements, which are of
    // the machine's element type, the unit's list being a struct of its own
    // whose elements are `items`. Every other list and value that may be
    // absent is made part by part ([`Self::unit_made_by_parts`]), and reaches
    // no copy here.
    fn unit_whole(&self, held: &Held, ty: &ValueType) -> Option<String> {
        match ty {
            ValueType::Scalar(_) | ValueType::Text { .. } | ValueType::Regexp { .. } => {
                Some(value_of(held))
            }
            ValueType::Optional { elem }
                if matches!(
                    **elem,
                    ValueType::Scalar(_) | ValueType::Text { .. } | ValueType::Regexp { .. }
                ) =>
            {
                Some(value_of(held))
            }
            ValueType::Bytes { max } => Some(self.copy_bytes(max.max, held)),
            ValueType::List { elem, max } => {
                let elem = match &**elem {
                    ValueType::Scalar(scalar) => self.scalar_type(scalar),
                    ValueType::Text { max } | ValueType::Regexp { max } => self.text_type(max.max),
                    ValueType::Bytes { .. }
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
                };
                let list = self.list_type(&elem, max.max);
                Some(self.list_of(&list, &value_of(held), "items"))
            }
            ValueType::Optional { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => None,
        }
    }
    // The unit's own type of the part (`schema_unit_type`), which a function
    // of the machine binds a pointer to a part of the unit's value by.
    fn unit_type(&self, unit: &UnitPart<'_>) -> Option<String> {
        c11_unit_type(unit).ok()
    }
    // A unit holds a list or a value that may be absent inside a composition
    // in a composite struct of its own (`schema_unit_type`, `{ uint32_t len;
    // T items[N]; }`, `{ bool present; T value; }`): a list's elements are the
    // machine's only for a number, a `bool` and a text, and a composite value
    // that may be absent is never the machine's optional, which the runtime
    // names (`sce_optional_<element>_t`). Only a field of one entry that may be
    // absent, of a number, a `bool` or a text, is held in the machine's own
    // optional, and copied whole. Every other one is made by a function of the
    // machine, element by element: a list of byte strings, of lists or of
    // values that may be absent, and a value that may be absent inside a
    // composition.
    fn unit_made_by_parts(&self, unit: &UnitPart<'_>) -> bool {
        match unit.ty {
            ValueType::List { elem, .. } => !matches!(
                **elem,
                ValueType::Scalar(_) | ValueType::Text { .. } | ValueType::Regexp { .. }
            ),
            ValueType::Optional { elem } => {
                !(unit.entry
                    && matches!(
                        **elem,
                        ValueType::Scalar(_) | ValueType::Text { .. } | ValueType::Regexp { .. }
                    ))
            }
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => false,
        }
    }
    // A C11 machine holds an enum in the type its document's own header
    // declares, under the machine's alias of it (`StaticTarget::enum_type`),
    // so a value crosses as it is. One held in a type of its own crosses by
    // the declared name of its variant, through a function of the machine
    // whose conditional answers the last variant for every value the others
    // do not, as C++'s does.
    fn unit_enum(&self, machine: &MachineEnum, document: &str, held: &Held) -> Option<String> {
        use crate::language::Language;
        if holds_enum_as_its_document(&machine.ty, document) {
            return Some(value_of(held));
        }
        let unit = crate::forge::unit_names::enum_qualified_type(document, Language::C11);
        let mut arms: Vec<(String, &str)> = machine
            .variants
            .iter()
            .map(|(declared, ident)| {
                (
                    crate::forge::enum_naming::variant_ident(Language::C11, document, declared),
                    ident.as_str(),
                )
            })
            .collect();
        let (_, last) = arms.pop()?;
        let chosen: String = arms
            .iter()
            .map(|(from, to)| format!("value == {from} ? {to} : "))
            .collect();
        let ty = &machine.ty;
        Some(self.made_by(ty, &unit, held, |function| {
            format!(
                "/* docs/SCE_TEST_PROFILE.md §12.3: a value of `{document}` as its unit declares \
                 it, made into the\n   machine's `{ty}` by the declared name of its variant. */\n\
                 static inline {ty} {function}({unit} value) {{\n    return {chosen}{last};\n}}"
            )
        }))
    }
    // C has no expression that binds the record of a case, so the union is
    // made by a function of the machine, one arm per case binding a pointer
    // to the unit's record of the case, as an adapter maps a union across a
    // call ([`c11_union_crossing`]).
    fn unit_union(
        &self,
        held: &Held,
        union: &ScopedUnion,
        arms: &[UnitUnionArm],
    ) -> Option<String> {
        let document = &union.name;
        let unit =
            crate::forge::unit_names::union_unit_type(document, crate::language::Language::C11);
        let ty = self.union_type(document);
        let def = c11_union_crossing(
            &format!("{}_from_{}", stem(&ty), stem(&unit)),
            &unit,
            &ty,
            &format!(
                "docs/SCE_TEST_PROFILE.md §12.3: a value of `{document}` as its unit \
                 declares it, made into the\n   machine's own case by case where it stands."
            ),
            C11_COPY_BINDING,
            arms,
            &|dest, value| self.write_in_place(dest, value),
        )?;
        Some(self.made_in_place_by(&ty, &unit, held, |_| def))
    }
    // The elements as they are where the machine holds them in the type the
    // unit holds them in (an enum, whose type is its document's), by the
    // constructor of the machine's list; otherwise a function of the machine
    // over the unit's list type, which makes each element bound by a pointer
    // to it. Which one is read from the types, not from the element's copy.
    fn unit_list(
        &self,
        held: &Held,
        unit: &UnitPart<'_>,
        elem: &str,
        elem_ty: &str,
        list_ty: &str,
    ) -> Option<String> {
        let ValueType::List {
            elem: unit_elem,
            max,
        } = unit.ty
        else {
            return None;
        };
        if unit_element_as_it_is(unit_elem, unit.documents, elem_ty) {
            return Some(self.list_of(list_ty, &value_of(held), "items"));
        }
        let ValueType::List {
            elem: unit_elem, ..
        } = unit.ty
        else {
            return None;
        };
        let from = c11_unit_type(unit).ok()?;
        let from_elem = c11_unit_type(&UnitPart {
            ty: unit_elem,
            entry: false,
            ..*unit
        })
        .ok()?;
        let capacity = max.max;
        let written = self.write_in_place("made->data[i]", elem);
        Some(self.made_in_place_by(list_ty, &from, held, |function| {
            format!(
                "/* docs/SCE_TEST_PROFILE.md §12.3: a list of `{from}` made into the machine's \
                 `{list_ty}` where it\n   stands, element by element. */\n\
                 static inline void {function}({list_ty} *made, const {from} *value) {{\n    \
                 memset(made, 0, sizeof(*made));\n    \
                 for (uint32_t i = 0u; i < value->len && i < {capacity}u; ++i) {{\n        \
                 const {from_elem} *const {C11_COPY_BINDING} = &value->items[i];\n        \
                 {written}\n    }}\n    \
                 made->len = value->len < {capacity}u ? value->len : {capacity}u;\n}}"
            )
        }))
    }
    // The value as it is where the unit holds it in the machine's optional
    // type (a record's field of one entry that may be absent, of an enum the
    // machine holds in its document's own type), whose present value is then
    // of one type on both sides; otherwise a function of the machine over the
    // unit's type, which makes the present value bound by a pointer to it.
    fn unit_optional(
        &self,
        held: &Held,
        unit: &UnitPart<'_>,
        elem: &str,
        elem_ty: &str,
    ) -> Option<String> {
        let optional = self.optional_type(elem_ty);
        let from = c11_unit_type(unit).ok()?;
        if from == optional {
            return Some(value_of(held));
        }
        let ValueType::Optional { elem: unit_elem } = unit.ty else {
            return None;
        };
        let from_elem = c11_unit_type(&UnitPart {
            ty: unit_elem,
            entry: false,
            ..*unit
        })
        .ok()?;
        let written = self.write_in_place("made->value", elem);
        Some(self.made_in_place_by(&optional, &from, held, |function| {
            format!(
                "/* docs/SCE_TEST_PROFILE.md §12.3: a value of `{from}` that may be absent made \
                 into the machine's\n   `{optional}` where it stands, absent as its bytes zeroed. */\n\
                 static inline void {function}({optional} *made, const {from} *value) {{\n    \
                 memset(made, 0, sizeof(*made));\n    \
                 if (!value->present) {{\n        return;\n    }}\n    \
                 const {from_elem} *const {C11_COPY_BINDING} = &value->value;\n    \
                 {written}\n    made->present = true;\n}}"
            )
        }))
    }
    // The buffer of the larger bound, filled from the text, which fits it.
    fn copy_text(&self, max: u32, held: &Held) -> String {
        let text = format!("{}.data", value_of(held));
        self.spelled(
            format!(
                "{}({text})",
                crate::forge::static_lowering::c_string_storage_of(max)
            ),
            crate::forge::static_lowering::CWhole::Text {
                ty: crate::forge::static_lowering::c_string_storage_type(max),
                capacity: max,
                text,
            },
        )
    }
    fn copy_bytes(&self, max: u32, held: &Held) -> String {
        let value = value_of(held);
        let view = format!("(sce_forge_bytes_view_t){{ {value}.data, {value}.len }}");
        self.spelled(
            format!(
                "{}({view})",
                crate::forge::static_lowering::c_bytes_storage_of(max)
            ),
            crate::forge::static_lowering::CWhole::Bytes {
                ty: crate::forge::static_lowering::c_bytes_storage_type(max),
                capacity: max,
                view,
            },
        )
    }
    fn copy_optional(&self, _held: &Held, _elem: &str, _elem_ty: &str) -> String {
        unreachable!("{C11_COPIES_ELEMENTS_AS_THEY_ARE}")
    }
    fn copy_present(&self, _value: &str) -> String {
        unreachable!(
            "a C11 value is lifted into the optional value of the type of the place it is \
             copied into, which the walk names (`copy_present_into`)"
        )
    }
    // The optional value of the place's own element, made present by the
    // constructor its declaration holds (`sce/c/forge/optional.h`): a union put
    // whole into a variable that may be absent (docs/adr/0092, section 6.1 item
    // 5).
    fn copy_present_into(&self, value: &str, present: &str) -> String {
        let Some(name) = crate::forge::static_lowering::c11_optional_elem(present) else {
            unreachable!(
                "every C11 type a part is held in ends in `_t` or is a scalar: `{present}`"
            )
        };
        self.spelled(
            format!("sce_optional_{name}_some({value})"),
            crate::forge::static_lowering::CWhole::Present {
                ty: format!("sce_optional_{name}_t"),
                value: value.to_string(),
            },
        )
    }
    fn copy_list(&self, _held: &Held, _elem: &str, _elem_ty: &str) -> String {
        unreachable!(
            "a C11 list is copied into the type of the place it is copied into, which the walk \
             names (`copy_list_into`)"
        )
    }
    // The list of the place's own type made of the elements, by the
    // constructor its declaration holds (`c11_list_def`): the elements are of
    // one type on both sides, which the walk tells.
    fn copy_list_into(
        &self,
        held: &Held,
        elem: &str,
        _elem_ty: &str,
        list_ty: &str,
        elements_alike: bool,
    ) -> String {
        if !elements_alike {
            unreachable!("{C11_COPIES_ELEMENTS_AS_THEY_ARE}: `{elem}`")
        }
        self.list_of(list_ty, &value_of(held), "data")
    }

    // A record that holds a composition carries its saved form in the
    // functions a record of entries' has (`<type>_saved_write`,
    // `<type>_saved_read`, `StaticTarget::record_def`), so a union's saved
    // form reads one spelling for either: an object of its fields keyed by
    // their ids in the schema's order, each written and read as its type says
    // ([`c11_saved_writer`], [`c11_saved_reader`]), a list held to its bound
    // and to the lower count its type states. Its members are written by a
    // function of their own, which a union's saved form writes beside its tag.
    fn saved_record_ext(
        &self,
        alias: &str,
        records: &dyn RecordEnv,
        enums: &BTreeMap<String, MachineEnum>,
    ) -> Result<Option<String>, String> {
        let members = record_members(alias, records, enums, self)?;
        self.saved_record_ext_held(alias, &members, records, enums)
    }
    // A map or a set field (docs/adr/0108, D13 item 2) is written and read by
    // the saved form of the type the machine holds it in, which `members`
    // names and the machine's saved unit declares before the record's
    // (`c11_map_saved_def`): the array of its entries, read at each record's
    // first revision, as a map held at a key of another is. A record that
    // holds a map or a set at any depth is read where it is kept, each field
    // into `out`, since zero storage is no map: what holds the record started
    // each map of it under its seed, which a map read back keeps, and a record
    // such a record holds is read where it stands by the same rule.
    fn saved_record_ext_held(
        &self,
        alias: &str,
        members: &[(String, String)],
        records: &dyn RecordEnv,
        enums: &BTreeMap<String, MachineEnum>,
    ) -> Result<Option<String>, String> {
        let held = records.record(None, alias)?;
        let ty = self.record_type(alias);
        let in_place = record_holds_map(None, alias, records)?;
        let mut writes = String::new();
        let mut reads = String::new();
        for field in &held.schema.fields {
            let id = crate::literal_escape::escape_c(field.id.clone());
            let refused =
                |why: String| format!("the field `{}` of `{}`: {why}", field.id, held.schema.name);
            // The fields of the record name their types in its own document's scope.
            let names = (records, enums, Some(held.alias));
            let dest = if in_place {
                format!("value->{}", field.id)
            } else {
                format!("value.{}", field.id)
            };
            let (write, read) = if field.sce_type.map_key().is_some() {
                let map_ty = members
                    .iter()
                    .find(|(member, _)| *member == field.id)
                    .map(|(_, ty)| ty.as_str())
                    .ok_or_else(|| {
                        refused("the machine's record declares no member for it".to_string())
                    })?;
                (
                    format!("    {map_ty}_saved_write(w, &(value->{}));\n", field.id),
                    format!(
                        "    if (!{map_ty}_saved_read(member, member_what, 1u, 1u, &({dest}), NULL, \
                         err)) {{\n        return false;\n    }}\n"
                    ),
                )
            } else {
                (
                    c11_saved_writer(
                        &field.sce_type,
                        names,
                        self,
                        &format!("value->{}", field.id),
                        1,
                    )
                    .map_err(refused)?,
                    c11_saved_reader(
                        &field.sce_type,
                        names,
                        self,
                        ("member", "member_what"),
                        &dest,
                        1,
                    )
                    .map_err(refused)?,
                )
            };
            writes.push_str(&format!("    sce_jw_key(w, \"{id}\");\n{write}"));
            reads.push_str(&format!(
                "    if (!sce_saved_field(v, what, \"{id}\", &member, err)) {{\n        return \
                 false;\n    }}\n    sce_saved_path_field(member_what, sizeof(member_what), what, \
                 \"{id}\");\n{read}"
            ));
        }
        let written = format!(
            "/* The members of `value` as a saved state writes them, each keyed by its id, into \
             the\n   object being written. */\n\
             static inline void {ty}_saved_write_members(sce_jw_t *w, const {ty} *value) {{\n\
             {writes}}}\n\n\
             /* `value` as a saved state writes it: an object of the schema's fields keyed by \
             their ids. */\n\
             static inline void {ty}_saved_write(sce_jw_t *w, const {ty} *value) {{\n    \
             sce_jw_begin_object(w);\n    {ty}_saved_write_members(w, value);\n    \
             sce_jw_end_object(w);\n}}\n\n"
        );
        let read = if in_place {
            format!(
                "/* The value a saved state holds, refused unless it is one, read where it is \
                 kept: `out` is\n   not NULL, and each map and set it holds was started by what \
                 holds the record\n   (docs/adr/0108, D13 item 2), so a map read back keeps its \
                 seed. A session is judged whole\n   before it is kept, so a record that is kept \
                 is one that was read. */\n\
                 static inline bool {ty}_saved_read(sce_jv_t v, const char *what, unsigned at, \
                 {ty} *out,\n    sce_saved_error_t *err) {{\n    {ty} *const value = out;\n    \
                 char member_what[SCE_SAVED_AT_LEN];\n    sce_jv_t member;\n    (void)at;\n    \
                 if (value == NULL) {{\n        return sce_saved_refuse(err, \"'%s' holds a \
                 map, and no storage was given to read it in\", what);\n    }}\n    \
                 if (sce_jv_kind(v) != SCE_JSON_OBJECT) {{\n        \
                 return sce_saved_refuse(err, \"'%s' is not an object\", what);\n    }}\n{reads}    \
                 return true;\n}}"
            )
        } else {
            format!(
                "/* The value a saved state holds, refused unless it is one, each list held to \
                 its bound and\n   to the lower count its type states. `out` may be NULL, which \
                 judges the value and keeps\n   nothing. */\n\
                 static inline bool {ty}_saved_read(sce_jv_t v, const char *what, unsigned at, \
                 {ty} *out,\n    sce_saved_error_t *err) {{\n    {ty} value;\n    char \
                 member_what[SCE_SAVED_AT_LEN];\n    sce_jv_t member;\n    (void)at;\n    \
                 memset(&value, 0, sizeof(value));\n    if (sce_jv_kind(v) != SCE_JSON_OBJECT) \
                 {{\n        return sce_saved_refuse(err, \"'%s' is not an object\", \
                 what);\n    }}\n{reads}    if (out != NULL) {{\n        *out = value;\n    \
                 }}\n    return true;\n}}"
            )
        };
        Ok(Some(written + &read))
    }
    // The union's saved form is one object, its tag beside the fields of its
    // case (docs/adr/0092, section 6.1 item 7): the tag written first by the
    // runtime's `sce_saved_write_union_tag`, as the declared name the union's
    // own function answers, and the case's record's members after it; read by
    // its tag first (`sce_saved_read_union_tag`), which names the record the
    // rest of the object is read as, into the case's member of the value the
    // constructor of the case started.
    fn saved_union_ext(
        &self,
        def: &UnionDef,
        key: &str,
        records: &dyn RecordEnv,
    ) -> Result<Option<String>, String> {
        let tag = crate::literal_escape::escape_c(records.union_of_key(key)?.union.tag.clone());
        let ty = &def.ty;
        let stem = stem(ty);
        let mut writes = String::new();
        let mut names = String::new();
        let mut reads = String::new();
        // An `if` of its own for each case, of which one holds: an `else if`
        // stands within the `if` before it, and a compiler counts a level of
        // nesting for each case of the union (docs/adr/0245).
        for (index, case) in def.cases.iter().enumerate() {
            names.push_str(&format!(
                "        \"{}\",\n",
                crate::literal_escape::escape_c(case.variant.clone())
            ));
            let ident = &case.ident;
            match &case.record {
                Some(record) => {
                    writes.push_str(&format!(
                        "    if (value->{C11_UNION_TAG} == {}) {{\n        \
                         {record}_saved_write_members(w, &value->{C11_UNION_CASES}.{ident});\n    }}\n",
                        case.tag_ident
                    ));
                    reads.push_str(&format!(
                        "    if (index == {index}u) {{\n        {stem}_case_{ident}(&value);\n        \
                         if (!{record}_saved_read(v, what, at, &value.{C11_UNION_CASES}.{ident}, err)) \
                         {{\n            return false;\n        }}\n    }}\n"
                    ));
                }
                None => {
                    writes.push_str(&format!(
                        "    if (value->{C11_UNION_TAG} == {}) {{\n        /* Its tag \
                         alone. */\n    }}\n",
                        case.tag_ident
                    ));
                    reads.push_str(&format!(
                        "    if (index == {index}u) {{\n        \
                         {stem}_case_{ident}(&value);\n    }}\n"
                    ));
                }
            }
        }
        let name = crate::literal_escape::escape_c(def.name.clone());
        Ok(Some(format!(
            "/* `value` as a saved state writes it: one object, its tag first beside the fields \
             of its case. */\n\
             static inline void {ty}_saved_write(sce_jw_t *w, const {ty} *value) {{\n    \
             const char *const declared = {stem}_variant(value);\n    \
             sce_jw_begin_object(w);\n    sce_saved_write_union_tag(w, \"{tag}\", declared != \
             NULL ? declared : \"\");\n{writes}    sce_jw_end_object(w);\n}}\n\n\
             /* The value a saved state holds, read by its tag first, refused unless it is one of \
             the\n   cases of {name}. `out` may be NULL, which judges the value and keeps nothing. \
             */\n\
             static inline bool {ty}_saved_read(sce_jv_t v, const char *what, unsigned at, {ty} \
             *out,\n    sce_saved_error_t *err) {{\n    static const char *const names[] = \
             {{\n{names}    }};\n    size_t index = 0u;\n    {ty} value;\n    \
             memset(&value, 0, sizeof(value));\n    if (!sce_saved_read_union_tag(v, what, \
             \"{tag}\", \"{name}\", names, sizeof(names) / sizeof(names[0]), &index, err)) {{\n        \
             return false;\n    }}\n{reads}    (void)at;\n    if (out != NULL) {{\n        \
             *out = value;\n    }}\n    return true;\n}}"
        )))
    }

    fn take_declared(&self) -> Vec<String> {
        self.take_declarations()
    }
    // C has no closure: a reader of a part is a function of the machine, each
    // guarded by its name, after the types it reads into.
    fn take_functions(&self) -> Vec<String> {
        let mut defs = self.take_declarations();
        defs.extend(self.take_readers());
        defs
    }

    // The struct's compound literal, each member designated by the name its
    // declaration gives it ([`ComposedSpelling::record_def`]), as a record of
    // entries' is (`StaticTarget::record_value`).
    fn record_of(&self, ty: &str, fields: &[(String, String)]) -> Option<String> {
        let members: Vec<String> = fields
            .iter()
            .map(|(id, value)| format!(".{id} = {value}"))
            .collect();
        Some(self.spelled(
            format!("({ty}){{ {} }}", members.join(", ")),
            crate::forge::static_lowering::CWhole::Record {
                ty: ty.to_string(),
                fields: fields.to_vec(),
            },
        ))
    }
    // The list's struct of no element: the library's `{len, data[bound]}`,
    // its length zero (`c11_list_def`).
    fn empty_list(&self, ty: &str) -> Option<String> {
        Some(self.spelled(
            format!("({ty}){{ .len = 0u }}"),
            crate::forge::static_lowering::CWhole::Zero { ty: ty.to_string() },
        ))
    }
    // The type `sce/c/forge/map.h` declares for the key, the value and the
    // bound, named by them as a map variable's is
    // (`static_lowering::c11_map_type`); the machine declares it where its
    // types are declared, and names the field by the type it declared: the
    // type of the order its keys were put, the one order a record's field
    // names.
    fn map_type(&self, key: &str, value: Option<&str>, max: u32) -> Option<String> {
        Some(crate::forge::static_lowering::c11_map_type(
            key, value, max, None,
        ))
    }
    // Zero storage, which is no map until it is started under its seed
    // ([`Self::record_maps_start`]): a map is no value a C expression builds,
    // so the record's literal leaves the member as the machine's memset left
    // it, and names no type of the map's.
    fn empty_map(&self, _ty: &str) -> Option<String> {
        Some(C11_UNSTARTED_MAP.to_string())
    }
    // One function per record type, after the type: each map and set field by
    // its own type's `_start`, and each record field that holds one by that
    // record's function, each under the seed drawn for the field's place in
    // the schema (`sce_map_seed_derive`), so no two maps of one record are
    // keyed alike. What a map of such records is declared over
    // (`SCE_MAP_HOLDING_DECLARE`) and a variable of one is started by.
    fn record_maps_start(&self, ty: &str, members: &[KeyedMember]) -> Option<String> {
        let function = crate::forge::static_lowering::c11_record_maps_start(ty);
        let starts: String = members
            .iter()
            .map(|member| {
                let start = if member.record {
                    crate::forge::static_lowering::c11_record_maps_start(&member.ty)
                } else {
                    format!("{}_start", stem(&member.ty))
                };
                format!(
                    "    {start}(&value->{}, sce_map_seed_derive(seed, {}u));\n",
                    member.id, member.ordinal
                )
            })
            .collect();
        Some(format!(
            "/* docs/adr/0108, D13 item 2: each map and set a `{ty}` holds, started empty where \
             the record\n   stands, each under a seed of its own drawn from `seed` by its \
             field's place in the schema.\n   The rest of the record is as it was. */\n\
             static inline void {function}({ty} *value, sce_map_seed_t seed) {{\n{starts}}}"
        ))
    }

    // The machine's own struct, beside its records (docs/adr/0092, section 7,
    // the C11 row): named by the union's document, so one union is one type of
    // the machine whichever alias names it.
    fn union_type(&self, name: &str) -> String {
        format!(
            "{}_union_{}_t",
            self.machine,
            crate::letter_case::to_snake_case(name.to_string())
        )
    }
    // The variant in snake case, the case's member of the union's `as`.
    fn union_case_ident(&self, variant: &str) -> String {
        c11_case_ident(variant)
    }
    // A member of `as` is named as the variant is: one C reserves, or one the
    // preprocessor expands, has no member of that name to be.
    fn union_case_refused(&self, variant: &str) -> Option<String> {
        let ident = c11_case_ident(variant);
        crate::reader_names::is_reserved_word(crate::language::Language::C11, &ident).then(|| {
            format!(
                "the case `{variant}` is held in the C11 member `{ident}`, a word C reserves; \
                 rename the variant"
            )
        })
    }
    // The tag is the one member every union of a C11 unit and of a C11 machine
    // holds it in, whatever key it is written under.
    fn union_tag_read(&self, _tag: &str) -> Option<String> {
        Some(C11_UNION_TAG.to_string())
    }
    fn union_case_read(&self, variant: &str) -> String {
        c11_case_read(variant)
    }
    fn union_shared_read(&self, field: &str) -> String {
        c11_shared_read(field)
    }
    // A struct of the tag and a C `union` of one member per case that holds a
    // record (section 7, the C11 row): its storage is the tag and the largest
    // case's record, the compiler's `sizeof` (section 5.1). A value is started
    // only by the constructor of its case where it stands, which zeroes the
    // value and writes its tag, and the record of a case that holds one is
    // written into its member after it, so two equal values are the same bytes
    // (section 7 item 3) and no value of the union is handed back by value
    // (docs/adr/0175, D11). A read
    // the narrowing proves is the case's member itself; beside the type stand
    // the declared name of the case a value is in, which its writers name it
    // by, and the place of each field several cases share, which a write goes
    // through ([`Self::union_member_place`]) and whose other cases end the
    // process, the one place they are written.
    fn union_def(&self, def: &UnionDef) -> String {
        let ty = &def.ty;
        let stem = stem(ty);
        let mut members = String::new();
        let mut declared = String::new();
        let mut built = String::new();
        for case in &def.cases {
            let (ident, variant, tag) = (&case.ident, &case.variant, &case.tag_ident);
            declared.push_str(&format!(
                "    if (value->{C11_UNION_TAG} == {tag}) {{\n        return \"{}\";\n    }}\n",
                crate::literal_escape::escape_c(variant.clone())
            ));
            let holding = match &case.record {
                Some(record) => {
                    members.push_str(&format!("        {record} {ident};\n"));
                    format!(
                        ", whose record is then written into\n   `value->{C11_UNION_CASES}.{ident}`"
                    )
                }
                None => ", its tag alone".to_string(),
            };
            built.push_str(&format!(
                "\n\n/* The case `{variant}` started where `value` stands{holding}. */\n\
                 static inline void {stem}_case_{ident}({ty} *value) {{\n    \
                 memset(value, 0, sizeof(*value));\n    value->{C11_UNION_TAG} = {tag};\n}}"
            ));
        }
        let mut places = String::new();
        for field in &def.shared {
            let arms: String = field
                .cases
                .iter()
                .filter_map(|ident| def.cases.iter().find(|case| case.ident == *ident))
                .map(|case| {
                    format!(
                        "    if (value->{C11_UNION_TAG} == {}) {{\n        return \
                         &value->{C11_UNION_CASES}.{}.{};\n    }}\n",
                        case.tag_ident, case.ident, field.field
                    )
                })
                .collect();
            let (id, fty) = (&field.field, &field.ty);
            let place = self.union_place_of(&field.accessor);
            places.push_str(&format!(
                "\n\n/* The field `{id}` the cases that declare it share, written where a test of \
                 the tag\n   proved the value is in one of them. */\n\
                 static inline {fty} *{stem}_{place}({ty} *value) {{\n{arms}    SCE_UNREACHED();\n}}"
            ));
        }
        format!(
            "/* SCE Accepted Subset §2.15: a `union:{}` value (docs/adr/0092): exactly one case,\n   \
             told apart by its tag, holding the record of its case in `{C11_UNION_CASES}`, \
             started where it\n   stands by the constructor of its case (section 7, the C11 row, \
             and its item 3). */\n\
             typedef struct {{\n    {} {C11_UNION_TAG};\n    union {{\n{members}    }} \
             {C11_UNION_CASES};\n}} {ty};\n\n\
             /* The name the tag's document declares for the case `value` is in, which the \
             value is\n   written by (section 2.1); NULL for a tag that names no case, which \
             no constructor builds. */\n\
             static inline const char *{stem}_variant(const {ty} *value) {{\n{declared}    \
             return NULL;\n}}{built}{places}",
            def.name, def.tag_ty
        )
    }
    // The constructor of the case, which starts the value where its place
    // stands, and the record written into the case's member after it: a value
    // a place takes where it stands (docs/adr/0175, D11), never one handed
    // back by value.
    fn union_value(&self, ty: &str, _tag: &str, case: &str, record: Option<&str>) -> String {
        crate::forge::static_lowering::c11_union_case(Some(&self.wholes), ty, case, record)
    }
    // The tag first, against the names its enum declares, by the runtime's
    // `sce_payload_union_open`, which refuses a value that is no object before
    // it and says whether a refusal stands at the tag, whose key the path then
    // names; then the record of the case the tag names, read from the same
    // object by the reader of the record (docs/adr/0092, section 4) into the
    // case's member of the value the reader fills, which the case's
    // constructor started (docs/adr/0175, D11: no record of the case is a
    // local of the reader). A refused value is the reader's place written in
    // part, which no caller keeps. The tag's reader answers only a case the
    // union declares, so the last `return` is not reached.
    fn read_union(&self, value: &str, read: &UnionRead<'_>) -> String {
        let ty = &read.ty;
        let names: String = read
            .arms
            .iter()
            .map(|arm| {
                format!(
                    "\"{}\", ",
                    crate::literal_escape::escape_c(arm.variant.clone())
                )
            })
            .collect();
        let tag = crate::literal_escape::escape_c(read.tag.to_string());
        let arms: String = read
            .arms
            .iter()
            .enumerate()
            .map(|(index, arm)| {
                let start = format!("{}_case_{}(sce_out);", stem(ty), arm.case_ident);
                match &arm.record {
                    Some(record) => format!(
                        "    if (sce_index == {index}u) {{\n        {start}\n        {{\n            \
                         const char *const {C11_READ_BINDING} = sce_value;\n            \
                         void *const {C11_INTO} = &sce_out->{C11_UNION_CASES}.{case};\n            \
                         sce_refusal = {record};\n        }}\n        \
                         return sce_refusal;\n    }}\n",
                        case = arm.case_ident,
                    ),
                    None => format!(
                        "    if (sce_index == {index}u) {{\n        {start}\n        \
                         return NULL;\n    }}\n"
                    ),
                }
            })
            .collect();
        self.reader_of(stem(ty), ty, value, || {
            format!(
                "    static const char *const sce_names[] = {{ {names}}};\n    \
                 size_t sce_index = 0u;\n    bool sce_at_tag = false;\n    \
                 const char *sce_refusal = sce_payload_union_open(sce_value, \"{tag}\", sce_names, \
                 sizeof(sce_names) / sizeof(sce_names[0]), &sce_index, &sce_at_tag);\n    \
                 if (sce_refusal != NULL) {{\n        if (sce_at_tag) {{\n            \
                 (void)sce_payload_path_join({C11_PATH}, {C11_PATH_CAP}, {C11_PATH}, \"{tag}\");\n        \
                 }}\n        return sce_refusal;\n    }}\n{arms}    \
                 return SCE_PAYLOAD_REFUSE_UNKNOWN_VARIANT;\n"
            )
        })
    }
    // One object, the tag among the fields of the case, its keys ascending by
    // their bytes (docs/adr/0092, section 2.1): the case is told by the
    // declared name its union's own function answers, which the tag is written
    // as, and its record is bound in its arm as a record's writer reads it. A
    // value whose tag names no case, which no constructor builds but a host's
    // hand might, refuses the object whole (section 5.4). Each case leaves the
    // block when it is written, so no case stands within the one before it, as
    // an `else if` does (docs/adr/0245).
    fn write_union(&self, held: &Held, ty: &str, tag: &str, arms: &[UnionWriteArm]) -> String {
        let value = value_of(held);
        let union = write_local(C11_WRITE_UNION, held.depth);
        let named = write_local(C11_WRITE_VARIANT, held.depth);
        let item = self.write_binding(held.depth);
        let tag_written = Self::put(&format!("sce_forge_wire_string({named})"));
        let arms: String = arms
            .iter()
            .map(|arm| {
                let variant = crate::literal_escape::escape_c(arm.variant.clone());
                let mut members = arm.fields.clone().unwrap_or_default();
                members.push((tag.to_string(), tag_written.clone()));
                let written = self.write_record(&members);
                match &arm.fields {
                    Some(_) => format!(
                        "    if (sce_text_compare({named}, \"{variant}\") == 0) {{\n    \
                         const {} *const {item} = &{union}->{C11_UNION_CASES}.{case};\n{written}    \
                         break;\n    }}\n",
                        c11_written(arm.record_ty.as_deref()),
                        case = arm.case_ident
                    ),
                    None => format!(
                        "    if (sce_text_compare({named}, \"{variant}\") == 0) {{\n{written}    \
                         break;\n    }}\n"
                    ),
                }
            })
            .collect();
        format!(
            "do {{\n    const {ty} *const {union} = &{value};\n    \
             const char *const {named} = {}_variant({union});\n    \
             if ({named} == NULL) {{\n        sce_forge_wire_refuse({C11_WIRE});\n        \
             break;\n    }}\n{arms}    \
             sce_forge_wire_refuse({C11_WIRE});\n}} while (0);\n",
            stem(ty)
        )
    }
    fn union_member(
        &self,
        union: &ScopedUnion,
        left: &[&ScopedCase],
        member: &str,
    ) -> Result<String, String> {
        c11_union_member(union, left, member)
    }
    fn union_place_of(&self, read: &str) -> String {
        format!("{read}_place")
    }
    // A field is written in place: the field of the one case left is its
    // member, and a field the cases left share is written through the place
    // the union's own function answers, which takes the holder's address.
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
        Ok(match union_member_of(union, left, member)? {
            UnionMember::Case(case) => {
                format!("{holder}.{}.{member}", c11_case_read(&case.variant.name))
            }
            UnionMember::Shared => format!(
                "(*{}_{}(&{holder}))",
                stem(&self.union_type(&union.name)),
                self.union_place_of(&c11_shared_read(member))
            ),
            UnionMember::Tag => unreachable!("the tag is refused above"),
        })
    }
}

/// The names a C11 saved form of a value reads: the records and unions it
/// holds, the machine's enums, and the scope its type is written in.
type C11SavedNames<'n> = (
    &'n dyn RecordEnv,
    &'n BTreeMap<String, MachineEnum>,
    Option<&'n str>,
);

/// The C statements that write `value`, an lvalue of a value of `ty`, as a saved
/// state does (`sce/saved_values.h`) into the writer `w`, where its key or its
/// element stands: a number and a truth value by the runtime's writer of its
/// type, an enum, a record and a union by their own `<type>_saved_write`, a text
/// and a byte string from the buffer that holds them, a value that may be
/// absent as `null` or its present value, and a list element by element. `depth`
/// names each loop's index, so none hides its holder's. `Err` for a byte string
/// inside a list, which a saved state would write as an array where it writes a
/// byte string as its text.
fn c11_saved_writer(
    ty: &ValueType,
    names: C11SavedNames<'_>,
    spelling: &C11Composed<'_>,
    value: &str,
    depth: usize,
) -> Result<String, String> {
    let (records, enums, within) = names;
    let pad = "    ".repeat(depth);
    Ok(match ty {
        ValueType::Scalar(SceType::Enum(_)) | ValueType::Record { .. } | ValueType::Union { .. } => {
            let held = machine_type(ty, within, records, enums, spelling)?;
            if matches!(ty, ValueType::Scalar(_)) {
                format!("{pad}{held}_saved_write(w, {value});\n")
            } else {
                format!("{pad}{held}_saved_write(w, &({value}));\n")
            }
        }
        ValueType::Scalar(scalar) => {
            format!("{pad}sce_saved_write_{}(w, {value});\n", scalar.as_attr())
        }
        ValueType::Text { .. } | ValueType::Regexp { .. } => format!("{pad}sce_saved_write_string(w, ({value}).data);\n"),
        ValueType::Bytes { .. } => {
            format!("{pad}sce_saved_write_bytes(w, ({value}).data, ({value}).len);\n")
        }
        ValueType::Optional { elem } => format!(
            "{pad}if (({value}).present) {{\n{}{pad}}} else {{\n{pad}    sce_jw_null(w);\n{pad}}}\n",
            c11_saved_writer(elem, names, spelling, &format!("({value}).value"), depth + 1)?
        ),
        ValueType::List { elem, .. } => {
            if matches!(**elem, ValueType::Bytes { .. }) {
                return Err(
                    "a byte string inside a list, which a saved state has no text for".to_string(),
                );
            }
            let at = format!("at_{depth}");
            format!(
                "{pad}sce_jw_begin_array(w);\n{pad}for (size_t {at} = 0u; {at} < ({value}).len; \
                 ++{at}) {{\n{pad}    sce_jw_element(w);\n{}{pad}}}\n{pad}sce_jw_end_array(w);\n",
                c11_saved_writer(
                    elem,
                    names,
                    spelling,
                    &format!("({value}).data[{at}]"),
                    depth + 1
                )?
            )
        }
        ValueType::Decimal(_) => {
            return Err(crate::forge::value_type::decimal_unserved_on(
                &ty.to_string(),
                crate::language::Language::C11,
            ))
        }
        // docs/adr/0108, D13 item 2: a map or a set is a field's own type,
        // which the record's saved form writes by the type the machine holds
        // it in ([`ComposedSpelling::saved_record_ext_held`]); none stands
        // inside another type.
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(crate::forge::value_type::map_unlowered(&ty.to_string()))
        }
        // docs/adr/0163, "Amendment (2026-12-25)", A5: C11 serves no
        // JSON object of no schema.
        ValueType::JsonObject(_) => {
            return Err(crate::forge::value_type::json_object_unserved_on(
                &ty.to_string(),
                crate::language::Language::C11,
            ))
        }
        // docs/adr/0164, D13: no lowering holds a value of a member of an
        // inductive document yet.
        ValueType::Inductive { .. } => {
            return Err(crate::forge::value_type::inductive_unlowered(&ty.to_string()))
        }
        ValueType::Param { .. } => unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING),
    })
}

/// The C statements that read the saved value `member` (a `sce_jv_t`), which
/// `what` (a `const char *`) names in a refusal, into `dest`, an lvalue of a
/// value of `ty`, as [`c11_saved_writer`] writes it, each ending the reading
/// function with `false` at the first refusal: a text and a byte string into the
/// buffer of the bound the type states, a list to its bound and to the lower
/// count it states, an enum, a record and a union by their own
/// `<type>_saved_read`, and a value that may be absent read absent from `null`.
/// A record and a union are read at the revision `at` the reading function was
/// handed. `depth` names each loop's locals, so none hides its holder's.
fn c11_saved_reader(
    ty: &ValueType,
    names: C11SavedNames<'_>,
    spelling: &C11Composed<'_>,
    from: (&str, &str),
    dest: &str,
    depth: usize,
) -> Result<String, String> {
    let (records, enums, within) = names;
    let (member, what) = from;
    let pad = "    ".repeat(depth);
    let refused = |read: String| format!("{pad}if (!{read}) {{\n{pad}    return false;\n{pad}}}\n");
    Ok(match ty {
        ValueType::Scalar(SceType::Enum(_)) => refused(format!(
            "{}_saved_read({member}, {what}, &({dest}), err)",
            machine_type(ty, within, records, enums, spelling)?
        )),
        ValueType::Record { .. } | ValueType::Union { .. } => refused(format!(
            "{}_saved_read({member}, {what}, at, &({dest}), err)",
            machine_type(ty, within, records, enums, spelling)?
        )),
        ValueType::Scalar(scalar) => refused(format!(
            "sce_saved_read_{}({member}, {what}, &({dest}), err)",
            scalar.as_attr()
        )),
        ValueType::Text { max } => refused(format!(
            "sce_saved_read_string_bounded({member}, {what}, ({dest}).data, {}u, err)",
            max.max
        )),
        // docs/adr/0149, D3: a regular expression read back is checked as one
        // a decode reads is, over a frame for each byte its bound holds.
        ValueType::Regexp { max } => format!(
            "{pad}{{\n{pad}    sce_iregexp_frame_t frames_{depth}[{frames}u];\n{pad}    if \
             (!sce_saved_read_regexp({member}, {what}, ({dest}).data, {bound}u, {states}u, \
             frames_{depth}, {bound}u, err)) {{\n{pad}        return false;\n{pad}    }}\n{pad}}}\n",
            frames = max.max.max(1),
            bound = max.max,
            states = crate::forge::regexp_literal::nfa_state_bound()
        ),
        ValueType::Bytes { max } => refused(format!(
            "sce_saved_read_bytes({member}, {what}, ({dest}).data, {}u, &({dest}).len, err)",
            max.max
        )),
        ValueType::Optional { elem } => format!(
            "{pad}if (sce_jv_is_null({member})) {{\n{pad}    ({dest}).present = false;\n{pad}}} \
             else {{\n{pad}    ({dest}).present = true;\n{}{pad}}}\n",
            c11_saved_reader(
                elem,
                names,
                spelling,
                from,
                &format!("({dest}).value"),
                depth + 1
            )?
        ),
        ValueType::List { elem, max } => {
            let (count, it, item, at, at_what) = (
                format!("count_{depth}"),
                format!("it_{depth}"),
                format!("item_{depth}"),
                format!("at_{depth}"),
                format!("what_{depth}"),
            );
            format!(
                "{pad}{{\n{pad}    size_t {count} = 0u;\n{pad}    sce_jiter_t {it};\n{pad}    \
                 sce_jv_t {item};\n{pad}    char {at_what}[SCE_SAVED_AT_LEN];\n{pad}    if \
                 (!sce_saved_list_within({member}, {what}, {}u, {}u, &{count}, err)) {{\n{pad}        \
                 return false;\n{pad}    }}\n{pad}    (void){count};\n{pad}    \
                 (void)sce_jv_iter({member}, &{it});\n{pad}    ({dest}).len = 0u;\n{pad}    for \
                 (size_t {at} = 0u; sce_jiter_element(&{it}, &{item}); ++{at}) {{\n{pad}        \
                 sce_saved_path_index({at_what}, sizeof({at_what}), {what}, {at});\n{}{pad}        \
                 ({dest}).len = {at} + 1u;\n{pad}    }}\n{pad}}}\n",
                max.min,
                max.max,
                c11_saved_reader(
                    elem,
                    names,
                    spelling,
                    (item.as_str(), at_what.as_str()),
                    &format!("({dest}).data[{at}]"),
                    depth + 2
                )?
            )
        }
        ValueType::Decimal(_) => {
            return Err(crate::forge::value_type::decimal_unserved_on(
                &ty.to_string(),
                crate::language::Language::C11,
            ))
        }
        // docs/adr/0108, D13 item 2: read by the record's saved form, as it is
        // written ([`c11_saved_writer`]).
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(crate::forge::value_type::map_unlowered(&ty.to_string()))
        }
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
        // docs/adr/0163, "Amendment (2026-12-25)", A5: C11 serves no
        // JSON object of no schema.
        ValueType::JsonObject(_) => {
            return Err(crate::forge::value_type::json_object_unserved_on(
                &ty.to_string(),
                crate::language::Language::C11,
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

    /// The C11 spelling of the machine `m`, which holds the enum `Level` as
    /// the type its document declares.
    fn c11() -> C11Composed<'static> {
        C11Composed::new(
            "m",
            [("Level".to_string(), "level_enum_t".to_string())].into(),
        )
    }

    /// docs/adr/0175, D11: the spelling a machine's target hands out keeps each
    /// whole value it spells where the target keeps its own, so a place takes
    /// it part by part; a spelling handed nowhere keeps them where it writes
    /// its own functions by them, and spells the same text.
    #[test]
    fn the_values_a_machine_s_walk_makes_whole_are_kept_by_its_target() {
        use crate::forge::static_lowering::{CWhole, CWholes};
        let wholes = CWholes::default();
        let spelling = c11().keeping_wholes(Some(wholes.clone()));
        let record = spelling
            .record_of("m_record_item_t", &[("id".to_string(), "1".to_string())])
            .expect("a record");
        let empty = spelling
            .empty_list("sce_static_list_uint8_2_t")
            .expect("a list");
        let present = spelling.copy_present_into("v", "int64_t");
        let kept = wholes.lock().expect("the wholes");
        assert!(
            matches!(kept.get(&record), Some(CWhole::Record { ty, fields })
                if ty == "m_record_item_t" && fields.len() == 1),
            "{kept:?}"
        );
        assert!(
            matches!(kept.get(&empty), Some(CWhole::Zero { ty }) if ty == "sce_static_list_uint8_2_t"),
            "{kept:?}"
        );
        assert!(
            matches!(kept.get(&present), Some(CWhole::Present { ty, value })
                if ty == "sce_optional_int64_t" && value == "v"),
            "{kept:?}"
        );
        drop(kept);
        // A spelling that keeps none spells the same text.
        assert_eq!(
            c11().record_of("m_record_item_t", &[("id".to_string(), "1".to_string())]),
            Some(record)
        );
    }

    /// docs/adr/0175, D11: a case of a machine's union is a whole value a place
    /// takes where it stands: the case's constructor starts the place, its
    /// bytes zeroed and its tag written, and the record is written into the
    /// case's member after it, a part at a time, so no value of the union is
    /// handed back by value.
    #[test]
    fn a_c11_union_case_is_started_where_its_place_stands() {
        use crate::forge::static_lowering::{c11_put, CWholes};
        let wholes = CWholes::default();
        let spelling = c11().keeping_wholes(Some(wholes.clone()));
        let record = spelling
            .record_of(
                "m_record_radius_t",
                &[("radius".to_string(), "r".to_string())],
            )
            .expect("a record");
        let circle = spelling.union_value("m_union_shape_t", "kind", "circle", Some(&record));
        assert_eq!(circle, format!("m_union_shape_case_circle({record})"));
        assert_eq!(
            c11_put(Some(&wholes), "sm->policy.v_s", &circle),
            "m_union_shape_case_circle(&(sm->policy.v_s)); \
             memset(&((sm->policy.v_s).as.circle), 0, sizeof((sm->policy.v_s).as.circle)); \
             ((sm->policy.v_s).as.circle).radius = r;"
        );
        let dot = spelling.union_value("m_union_shape_t", "kind", "dot", None);
        assert_eq!(
            c11_put(Some(&wholes), "sm->policy.v_s", &dot),
            "m_union_shape_case_dot(&(sm->policy.v_s));"
        );
    }

    /// A `record:R` variable of a record that holds a composition starts at the
    /// struct's compound literal of designated members, a list of no lower
    /// count at its struct of length zero (docs/adr/0087, "Decided while
    /// landing item 8", decision 10).
    #[test]
    fn a_record_is_built_from_its_fields_and_a_list_starts_empty() {
        let spelling = c11();
        assert_eq!(
            spelling
                .record_of(
                    "m_record_board_t",
                    &[
                        ("title".to_string(), "t".to_string()),
                        ("rects".to_string(), "l".to_string()),
                    ],
                )
                .as_deref(),
            Some("(m_record_board_t){ .title = t, .rects = l }")
        );
        assert_eq!(
            spelling
                .empty_list(&spelling.list_type("m_record_rect_t", 3))
                .as_deref(),
            Some("(m_record_rect_list_3_t){ .len = 0u }")
        );
    }

    /// The enums the walks read, the C11 type of `Level` among them.
    fn c11_enums() -> BTreeMap<String, MachineEnum> {
        [(
            "Level".to_string(),
            MachineEnum {
                alias: "Level".to_string(),
                ty: "level_enum_t".to_string(),
                variants: vec![
                    ("low".to_string(), "LEVEL_LOW".to_string()),
                    ("high".to_string(), "LEVEL_HIGH".to_string()),
                ],
            },
        )]
        .into()
    }

    /// The C11 row of the one table of what each backend lowers of a composed
    /// value: a payload read at any depth, a list taken whole and a composed
    /// value sent (docs/adr/0086, sections 5 and 6), and a union held, read by
    /// its tag, lifted and saved (docs/adr/0092, section 7), and a variable of
    /// a record that holds a composition, which a lift writes whole and a saved
    /// state keeps by its type (docs/adr/0087, "Landing order" item 8), and a
    /// map or a set variable (docs/adr/0108, "Order of work", step 6), whose
    /// value may be a map, a list or a record that holds one (D12), and which
    /// may be walked in the order of the comparison its type names
    /// (docs/adr/0207, "Order of work", step 5).
    #[test]
    fn the_c11_row_lowers_every_composed_position() {
        use crate::forge::event_schema_check::ComposedLowering;
        assert_eq!(
            ComposedLowering::of(crate::language::Language::C11),
            ComposedLowering {
                name: "c11",
                reads: true,
                copies: true,
                unions: true,
                records: true,
                sends: true,
                maps: true,
                map_values: true,
                map_orders: true,
                map_lookups: false,
                text_lists: true,
                record_lists: true,
                record_maps: true,
                host_arguments: true,
            }
        );
    }

    /// The C11 row of section 7.1: every composition a named type of its
    /// parts and bound, a list the library's view of its elements, a value
    /// that may be absent the one struct of a flag and a value, a record the
    /// machine's struct after the types of its fields, each type declared once
    /// under its guard.
    #[test]
    fn a_c11_machine_holds_each_constructor_in_a_type_named_by_its_shape() {
        let held = held();
        let enums = c11_enums();
        let spelling = c11();
        let spelled =
            |text: &str| machine_type(&ty(text), None, &held, &enums, &spelling).expect("a type");
        assert_eq!(spelled("uint16"), "uint16_t");
        assert_eq!(spelled("string[8]"), "sce_static_string_8_t");
        assert_eq!(spelled("bytes[4]"), "sce_static_bytes_4_t");
        assert_eq!(spelled("optional<int64>"), "sce_optional_int64_t");
        assert_eq!(
            spelled("list<list<uint8>[2]>[3]"),
            "sce_static_list_uint8_2_list_3_t"
        );
        assert_eq!(spelled("list<enum:Level>[2]"), "level_enum_list_2_t");
        assert_eq!(spelled("list<record:Item>[3]"), "m_record_item_list_3_t");
        assert_eq!(
            spelled("optional<list<uint8>[2]>"),
            "sce_optional_record_sce_static_list_uint8_2_t"
        );
        assert_eq!(
            spelled("list<optional<uint16>>[2]"),
            "sce_optional_uint16_list_2_t"
        );
        let declared = spelling.take_declarations().join("\n");
        // Each type once, under the guard of its name, an inner one first.
        assert_eq!(
            declared
                .matches("#ifndef SCE_STATIC_LIST_UINT8_2\n")
                .count(),
            1,
            "{declared}"
        );
        let inner = declared
            .find("} sce_static_list_uint8_2_t;")
            .expect("the inner list is declared");
        let outer = declared
            .find("} sce_static_list_uint8_2_list_3_t;")
            .expect("the outer list is declared");
        assert!(inner < outer, "{declared}");
        assert!(
            declared.contains("    size_t len;\n    sce_static_list_uint8_2_t data[3];\n"),
            "{declared}"
        );
        assert!(
            declared.contains(
                "SCE_OPTIONAL_DECLARE_RECORD(record_sce_static_list_uint8_2, \
                 sce_static_list_uint8_2_t)"
            ),
            "{declared}"
        );
        assert!(
            spelling.take_declarations().is_empty(),
            "what was taken is not taken again"
        );
        let members = record_members("Item", &held, &enums, &spelling).expect("members");
        let def = spelling.record_def("m_record_item_t", "Item", &members, &[]);
        assert!(
            def.ends_with(
                "typedef struct {\n    uint32_t id;\n    level_enum_t level;\n    \
                 sce_optional_int64_t due;\n    sce_static_bytes_4_t blob;\n    \
                 sce_static_string_8_list_4_t tags;\n} m_record_item_t;"
            ),
            "{def}"
        );
        // The types its fields are held in come before it.
        assert!(
            def.find("} sce_static_string_8_list_4_t;") < def.find("} m_record_item_t;"),
            "{def}"
        );
    }

    /// A scalar read by the runtime's reader of its width; every other part by
    /// a function of the machine per type, defined once, a part's before the
    /// one that holds it, each bound and lower count handed to the cursor that
    /// holds it before any element is read.
    #[test]
    fn a_c11_reader_is_one_function_per_type_over_the_runtime_readers() {
        let held = held();
        let enums = c11_enums();
        let spelling = c11();
        let read =
            |text: &str| reader(&ty(text), None, &held, &enums, &spelling, "v").expect("read");
        assert_eq!(read("uint8"), "sce_payload_value_u8(v, sce_into)");
        assert_eq!(read("int64"), "sce_payload_value_i64(v, sce_into)");
        assert_eq!(read("float32"), "sce_payload_value_f32(v, sce_into)");
        assert_eq!(read("bool"), "sce_payload_value_bool(v, sce_into)");
        assert_eq!(
            read("list<list<uint8>[2]>[3]"),
            "sce_composed_read_sce_static_list_uint8_2_list_3(v, sce_into, sce_path, sce_path_cap, \
             sce_bound)"
        );
        let readers = spelling.take_readers();
        assert_eq!(readers.len(), 2, "{readers:#?}");
        assert!(
            readers[0].contains("sce_composed_read_sce_static_list_uint8_2(const char *sce_value")
                && readers[0]
                    .contains("sce_payload_list_open_within(sce_value, 0u, 2u, &sce_cursor)")
                && readers[0].contains("sce_refusal = sce_payload_value_u8(sce_at, sce_into);"),
            "{}",
            readers[0]
        );
        // Each reader stands under a guard of its name, so a machine that reads one
        // type through two spellings defines its reader once, and writes the bound a
        // list breaks, past its bound or short of its lower count.
        assert!(
            readers[0].starts_with(
                "#ifndef SCE_COMPOSED_READ_SCE_STATIC_LIST_UINT8_2\n\
                 #define SCE_COMPOSED_READ_SCE_STATIC_LIST_UINT8_2\n"
            ) && readers[0].ends_with("#endif\n")
                && readers[0].contains("size_t sce_path_cap, uint32_t *sce_bound) {")
                && readers[0].contains(
                    "*sce_bound = (sce_refusal == SCE_PAYLOAD_REFUSE_SHORT_COUNT) ? 0u : 2u;"
                ),
            "{}",
            readers[0]
        );
        assert!(
            readers[1].contains("sce_payload_list_open_within(sce_value, 0u, 3u, &sce_cursor)")
                && readers[1].contains(
                    "sce_refusal = sce_composed_read_sce_static_list_uint8_2(sce_at, sce_into, \
                     sce_path, sce_path_cap, sce_bound);"
                )
                && readers[1].contains(
                    "(void)sce_payload_path_index(sce_path, sce_path_cap, sce_path, \
                     (uint32_t)sce_out->len);"
                ),
            "{}",
            readers[1]
        );
        // A reader of a type already read is not defined again.
        let _ = read("list<uint8>[2]");
        assert!(spelling.take_readers().is_empty());
        // A list that states its lower count reads with it, by a reader of its own.
        assert_eq!(
            read("list<uint8>[1..2]"),
            "sce_composed_read_sce_static_list_uint8_2_from_1(v, sce_into, sce_path, \
             sce_path_cap, sce_bound)"
        );
        let within = spelling.take_readers().join("\n");
        assert!(
            within.contains("sce_payload_list_open_within(sce_value, 1u, 2u, &sce_cursor)")
                && within.contains(
                    "*sce_bound = (sce_refusal == SCE_PAYLOAD_REFUSE_SHORT_COUNT) ? 1u : 2u;"
                ),
            "{within}"
        );
        // A text and a byte string into the buffer of their bound, held to it, the
        // bound written where it refuses.
        let _ = read("string[8]");
        let _ = read("bytes[4]");
        let readers = spelling.take_readers().join("\n");
        assert!(
            readers.contains(
                "    const char *const sce_refusal = sce_payload_value_text(sce_value, \
                 sce_out->data, 8u);\n    if (sce_refusal != NULL) {\n        *sce_bound = \
                 8u;\n    }\n    return sce_refusal;\n"
            ) && readers.contains(
                "const char *const sce_refusal = sce_payload_value_bytes(sce_value, \
                 sce_out->data, 4u, &sce_out->len);\n    if (sce_refusal != NULL) {\n        \
                 *sce_bound = 4u;"
            ),
            "{readers}"
        );
        // A regular expression supplied at run time into the buffer of its
        // bound, checked over frames of its own, each refusal naming the bound
        // it broke (docs/adr/0149, D3).
        let _ = read("regexp[8]");
        let regexp = spelling.take_readers().join("\n");
        assert!(
            regexp.contains("sce_iregexp_frame_t sce_frames[8u];")
                && regexp.contains(
                    "sce_payload_value_regexp(sce_value, sce_out->data, 8u, 1024u, sce_frames);"
                )
                && regexp.contains(
                    "*sce_bound = sce_refusal == SCE_PAYLOAD_REFUSE_REGEXP_TOO_LARGE ? 1024u : 8u;"
                ),
            "{regexp}"
        );
        // An enum by the names its document declares.
        let _ = read("enum:Level");
        let level = spelling.take_readers().join("\n");
        assert!(
            level.contains("static const char *const sce_names[] = { \"low\", \"high\", };")
                && level.contains(
                    "static const level_enum_t sce_values[] = { LEVEL_LOW, LEVEL_HIGH, };"
                ),
            "{level}"
        );
        // A record field by field at each field's path, with its schema's
        // defaults, and a value that may be absent as `null` or its value.
        let _ = read("record:Batch");
        let batch = spelling.take_readers().join("\n");
        assert!(
            batch
                .contains("sce_payload_record_open(sce_value, \"{\\\"late\\\":[]}\", &sce_fields)")
                && batch.contains(
                    "(void)sce_payload_path_join(sce_path, sce_path_cap, sce_path, \"items\");"
                )
                && batch
                    .contains("sce_refusal = sce_payload_field(&sce_fields, \"due\", &sce_at);")
                && batch.contains("if (sce_payload_is_null(sce_value)) {"),
            "{batch}"
        );
    }

    /// A writer writes each part bare where the wire writer stands, a list's
    /// count and a text's end held to the room of its type, a record's keys
    /// ascending, an enum by its declared name or the object refused.
    #[test]
    fn a_c11_writer_writes_each_part_where_it_stands() {
        let held = held();
        let spelling = c11();
        let write = |text: &str| {
            writer(&ty(text), None, &held, &spelling, &Held::place("p")).expect("a writer")
        };
        assert_eq!(
            write("uint8"),
            "sce_forge_wire_put_value(sce_wire, sce_forge_wire_uint((uint64_t)(p)));\n"
        );
        assert_eq!(
            write("int64"),
            "sce_forge_wire_put_value(sce_wire, sce_forge_wire_wide_int((int64_t)(p)));\n"
        );
        let list = write("list<uint8>[2]");
        assert!(
            list.starts_with(
                "if ((p).len > sizeof((p).data) / sizeof((p).data[0])) {\n    \
                 sce_forge_wire_refuse(sce_wire);\n}"
            ) && list.contains("sce_forge_wire_open_container(sce_wire, '[');")
                && list.contains(
                    "sce_forge_wire_put_value(sce_wire, sce_forge_wire_uint((uint64_t)(*sce_item_0)));"
                )
                && list.contains("sce_forge_wire_close(sce_wire);"),
            "{list}"
        );
        let text = write("string[8]");
        assert!(
            text.contains("if (sce_text_find_byte((p).data, '\\0', sizeof((p).data)) == NULL) {")
                && text.contains("sce_forge_wire_string((p).data)"),
            "{text}"
        );
        // docs/adr/0149, D3: a regular expression a host filled by hand is held
        // to RFC 9485 and the build's states as it is written, over frames of
        // its depth, and refuses the wire where it is none.
        let regexp = write("regexp[8]");
        assert_eq!(
            regexp,
            "{\n    sce_iregexp_frame_t sce_frames_0[8u];\n    uint64_t sce_states_0 = 0u;\n    \
             size_t sce_stop_0 = 0u;\n    if (sce_text_find_byte((p).data, '\\0', \
             sizeof((p).data)) == NULL || sce_iregexp_check((p).data, \
             sce_text_length((p).data), sce_frames_0, 8u, &sce_states_0, &sce_stop_0) != \
             SCE_IREGEXP_VALID || sce_states_0 > 1024u) {\n        \
             sce_forge_wire_refuse(sce_wire);\n    } else {\n        \
             sce_forge_wire_put_value(sce_wire, sce_forge_wire_string((p).data));\n    }\n}\n"
        );
        let level = write("enum:Level");
        assert!(
            level.contains("const char *const sce_name = level_declared_name((p));")
                && level
                    .contains("if (sce_name == NULL) {\n        sce_forge_wire_refuse(sce_wire);"),
            "{level}"
        );
        let optional = write("optional<int64>");
        assert!(
            optional.starts_with("if ((p).present) {")
                && optional.contains("sce_forge_wire_put_value(sce_wire, sce_forge_wire_null());"),
            "{optional}"
        );
        // Item's keys ascending by their bytes: blob, due, id, level, tags.
        let item = write("record:Item");
        let at = |key: &str| {
            item.find(&format!("sce_forge_wire_put(sce_wire, \"\\\"{key}\\\":\""))
                .unwrap_or_else(|| panic!("`{key}` in {item}"))
        };
        assert!(
            at("blob") < at("due")
                && at("due") < at("id")
                && at("id") < at("level")
                && at("level") < at("tags"),
            "{item}"
        );
        assert!(
            item.contains("sce_forge_wire_put(sce_wire, \"\\\"tags\\\":\", 7u);"),
            "{item}"
        );
        // The pairs of a payload, its keys ascending, each named first.
        let pairs = c11_pairs(&[
            ("b".to_string(), "B;\n".to_string()),
            ("a".to_string(), "A;\n".to_string()),
        ]);
        assert_eq!(
            pairs,
            "sce_forge_wire_pair_key(sce_wire, \"\\\"a\\\"\");\nA;\n\
             sce_forge_wire_pair_key(sce_wire, \"\\\"b\\\"\");\nB;\n"
        );
    }

    /// docs/adr/0111, D2, as amended 2026-12-08: a byte string a record holds
    /// lent is written as the view it is, its length held to the bound of the
    /// field's type, since a view has no buffer whose size could hold it. Red
    /// if the length is held to `sizeof` of the view's pointer, which refuses
    /// every byte string longer than a pointer, or to nothing.
    #[test]
    fn a_c11_writer_holds_a_lent_byte_string_to_the_bound_of_its_type() {
        let spelling = c11();
        assert_eq!(
            spelling.write_lent_bytes(4, &Held::reference("payload"), "tag"),
            "if (((*payload).tag).len > 4u) {\n    sce_forge_wire_refuse(sce_wire);\n} else {\n    \
             sce_forge_wire_put_value(sce_wire, sce_forge_wire_bytes(((*payload).tag)));\n}\n"
        );
    }

    /// A list taken whole into a place of the same type is the value as it is;
    /// into one of a larger bound, the place's own type made of its elements.
    #[test]
    fn a_c11_list_is_copied_into_the_type_of_its_place() {
        let held = held();
        let enums = c11_enums();
        let spelling = c11();
        let copy = |from: &str, to: &str| {
            copier(
                &ty(from),
                None,
                &ty(to),
                None,
                &held,
                &enums,
                &spelling,
                &Held::place("p"),
            )
            .expect("a copy")
        };
        assert_eq!(copy("list<uint8>[2]", "list<uint8>[2]"), "(p)");
        assert_eq!(
            copy("list<uint8>[2]", "list<uint8>[4]"),
            "sce_static_list_uint8_4_of((p).data, (p).len)"
        );
        assert_eq!(
            copy("list<record:Item>[2]", "list<record:Item>[3]"),
            "m_record_item_list_3_of((p).data, (p).len)"
        );
    }

    /// The path a refusal names a place by is as long as the longest path a
    /// value of the type has: a `/` and an id per record, a `/` and the digits
    /// of the last index per list, nothing for a value that may be absent.
    #[test]
    fn a_c11_path_is_as_long_as_the_longest_place_of_its_type() {
        let held = held();
        let len = |text: &str| c11_path_len(&ty(text), None, &held).expect("a length");
        assert_eq!(len("uint8"), 0);
        assert_eq!(len("optional<int64>"), 0);
        assert_eq!(len("list<uint8>[10]"), 2);
        assert_eq!(len("list<uint8>[11]"), 3);
        // `/tags/3` below an item.
        assert_eq!(len("record:Item"), 7);
        // `/items/2/tags/3`, the longest below a batch.
        assert_eq!(len("record:Batch"), 15);
        // A field of a case stands at the union's place: `/radius`, longer than
        // the tag's `/kind`.
        assert_eq!(
            c11_path_len(&ty("union:Shape"), None, &shapes()),
            Ok(7),
            "the longest place below a shape"
        );
        assert!(c11_path_len(&ty("union:Shape"), None, &held).is_err());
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
    /// (docs/adr/0092, section 7, the C11 row), its tag held in `tag` whatever
    /// key it is written under, and a value built whole by the constructor of
    /// its case.
    #[test]
    fn a_c11_machine_holds_a_union_in_its_own_struct() {
        let shapes = shapes();
        let kinds = kinds();
        let spelling = c11();
        assert_eq!(
            machine_type(&ty("union:Shape"), None, &shapes, &kinds, &spelling),
            Ok("m_union_shape_t".to_string())
        );
        assert_eq!(
            machine_type(
                &ty("list<optional<union:Shape>>[3]"),
                None,
                &shapes,
                &kinds,
                &spelling
            ),
            Ok("sce_optional_record_m_union_shape_list_3_t".to_string())
        );
        assert!(
            spelling
                .take_declarations()
                .join("\n")
                .contains("SCE_OPTIONAL_DECLARE_RECORD(record_m_union_shape, m_union_shape_t)"),
            "a union that may be absent is the runtime's struct over the union"
        );
        assert_eq!(spelling.union_tag_read("type"), Some("tag".to_string()));
        assert_eq!(
            spelling.union_value("m_union_shape_t", "type", "dot", None),
            "m_union_shape_case_dot()"
        );
        assert_eq!(
            spelling.union_value("m_union_shape_t", "type", "circle", Some("r")),
            "m_union_shape_case_circle(r)"
        );
        assert_eq!(
            spelling.copy_present_into("(p)", "m_union_shape_t"),
            "sce_optional_record_m_union_shape_some((p))"
        );
    }

    /// The declaration (section 7, the C11 row): a struct of the tag and a C
    /// `union` of a member per case that holds a record, an empty case none; the
    /// declared name of the case a value is in; a constructor per case that
    /// zeroes the value first (section 7 item 3); and the place of `radius`,
    /// which `circle` and `disc` share, ending the process in another case.
    #[test]
    fn a_c11_union_is_declared_with_its_tag_its_cases_and_its_constructors() {
        let spelling = c11();
        let def = union_definition(SHAPE_KEY, &shapes(), &kinds(), &spelling).expect("declared");
        assert_eq!(def.ty, "m_union_shape_t");
        assert_eq!(def.tag_method, "tag");
        assert_eq!(
            def.shared,
            vec![SharedFieldDef {
                field: "radius".to_string(),
                accessor: "proven_field_radius".to_string(),
                ty: "uint16_t".to_string(),
                cases: vec!["circle".to_string(), "disc".to_string()],
            }]
        );
        let text = spelling.union_def(&def);
        for fragment in [
            "typedef struct {\n    MKindEnum tag;\n    union {\n        m_record_radius_t circle;\n        \
             m_record_radius_t disc;\n    } as;\n} m_union_shape_t;\n",
            "static inline const char *m_union_shape_variant(const m_union_shape_t *value) {\n    \
             if (value->tag == Dot) {\n        return \"dot\";\n    }\n",
            "/* The case `dot` started where `value` stands, its tag alone. */\n\
             static inline void m_union_shape_case_dot(m_union_shape_t *value) {\n    \
             memset(value, 0, sizeof(*value));\n    value->tag = Dot;\n}",
            "/* The case `circle` started where `value` stands, whose record is then written \
             into\n   `value->as.circle`. */\n\
             static inline void m_union_shape_case_circle(m_union_shape_t *value) {\n    \
             memset(value, 0, sizeof(*value));\n    value->tag = Circle;\n}",
            "static inline uint16_t *m_union_shape_proven_field_radius_place(m_union_shape_t \
             *value) {\n    if (value->tag == Circle) {\n        return \
             &value->as.circle.radius;\n    }\n    if (value->tag == Disc) {\n        return \
             &value->as.disc.radius;\n    }\n    SCE_UNREACHED();\n}",
        ] {
            assert!(text.contains(fragment), "expected `{fragment}` in:\n{text}");
        }
        // An empty case holds no record and has no member.
        assert!(!text.contains(" dot;"), "{text}");
        // docs/adr/0175, D11: no constructor hands a value of the union back.
        assert!(!text.contains("return value;"), "{text}");
    }

    /// A case is a member named as its variant, so a variant C reserves the
    /// spelling of is refused by name before anything is declared.
    #[test]
    fn a_c11_case_spelled_as_a_word_c_reserves_is_refused() {
        let spelling = c11();
        assert_eq!(spelling.union_case_refused("circle"), None);
        let refused = spelling
            .union_case_refused("default")
            .expect("`default` is a word C reserves");
        assert!(refused.contains("`default`"), "{refused}");
    }

    /// A read of a union's member (docs/adr/0092, section 6.1): the tag by its
    /// member, a field of the one case left through that case's member of
    /// `as`, and a field two cases share by a test of the tag over them; a
    /// write goes through the member, or through the place the union's own
    /// function answers, and the tag is never written alone.
    #[test]
    fn a_c11_proven_read_and_write_are_spelled_by_the_cases_left() {
        let shapes = shapes();
        let union = &shapes.union;
        let spelling = c11();
        let all: Vec<&ScopedCase> = union.cases.iter().collect();
        let both = [case(&shapes, "circle"), case(&shapes, "disc")];
        let disc = [case(&shapes, "disc")];
        assert_eq!(c11_union_member(union, &all, "kind"), Ok("tag".into()));
        assert_eq!(
            spelling.union_member(union, &disc, "radius"),
            Ok("as.disc.radius".into())
        );
        let shared = c11_union_member(union, &both, "radius").expect_err("no one member path");
        assert!(shared.contains("test of the tag"), "{shared}");
        let constant = |variant: &str| Some(format!("K_{variant}"));
        assert_eq!(
            c11_shared_union_read(union, &both, "radius", &constant),
            Ok(Some(vec![
                ("K_circle".to_string(), "as.circle.radius".to_string()),
                ("K_disc".to_string(), "as.disc.radius".to_string()),
            ]))
        );
        assert_eq!(
            c11_shared_union_read(union, &disc, "radius", &constant),
            Ok(None)
        );
        assert!(c11_union_member(union, &[case(&shapes, "dot")], "radius").is_err());
        assert_eq!(
            spelling.union_member_place("v_s", union, &disc, "radius"),
            Ok("v_s.as.disc.radius".into())
        );
        assert_eq!(
            spelling.union_member_place("v_s", union, &both, "radius"),
            Ok("(*m_union_shape_proven_field_radius_place(&v_s))".into())
        );
        let tag = spelling
            .union_member_place("v_s", union, &all, "kind")
            .expect_err("the tag is never written alone");
        assert!(tag.contains("never written alone"), "{tag}");
    }

    /// A union is read by a function of the machine (docs/adr/0092, section
    /// 4): its tag first, against the names its enum declares, a refusal at the
    /// tag naming its key in the path; then the record of the case it names
    /// from the same object, by the reader of the record, defined before it.
    #[test]
    fn a_c11_union_is_read_by_its_tag_first() {
        let shapes = shapes();
        let spelling = c11();
        assert_eq!(
            reader(&ty("union:Shape"), None, &shapes, &kinds(), &spelling, "v"),
            Ok(
                "sce_composed_read_m_union_shape(v, sce_into, sce_path, sce_path_cap, sce_bound)"
                    .to_string()
            )
        );
        let readers = spelling.take_readers().join("\n");
        for fragment in [
            "static const char *const sce_names[] = { \"dot\", \"circle\", \"disc\", };",
            "const char *sce_refusal = sce_payload_union_open(sce_value, \"kind\", sce_names, \
             sizeof(sce_names) / sizeof(sce_names[0]), &sce_index, &sce_at_tag);",
            "        if (sce_at_tag) {\n            (void)sce_payload_path_join(sce_path, \
             sce_path_cap, sce_path, \"kind\");\n        }\n",
            "    if (sce_index == 0u) {\n        m_union_shape_case_dot(sce_out);\n        \
             return NULL;\n    }\n",
            "    if (sce_index == 2u) {\n        m_union_shape_case_disc(sce_out);\n        {\n            \
             const char *const sce_at = sce_value;\n            \
             void *const sce_into = &sce_out->as.disc;\n            \
             sce_refusal = sce_composed_read_m_record_radius(sce_at, sce_into, sce_path, \
             sce_path_cap, sce_bound);\n        }\n        return sce_refusal;\n    }\n",
        ] {
            assert!(
                readers.contains(fragment),
                "expected `{fragment}` in:\n{readers}"
            );
        }
        // docs/adr/0175, D11: the case's record is read where the value the
        // reader fills stands, no local of its type beside it.
        assert!(
            !readers.contains("sce_case") && !readers.contains("__typeof__"),
            "{readers}"
        );
        let record = readers
            .find("sce_composed_read_m_record_radius(const char *sce_value")
            .expect("the record's reader");
        let union = readers
            .find("sce_composed_read_m_union_shape(const char *sce_value")
            .expect("the union's reader");
        assert!(record < union, "{readers}");
    }

    /// A union is written as one object, its tag among its case's fields, its
    /// keys ascending, the case told by the declared name its union's function
    /// answers, a value in no case refusing the object.
    #[test]
    fn a_c11_union_is_written_as_its_tag_beside_its_case() {
        let shapes = shapes();
        let spelling = c11();
        let written = writer(
            &ty("union:Shape"),
            None,
            &shapes,
            &spelling,
            &Held::place("p"),
        )
        .expect("a writer");
        // No type named by `__typeof__`, a GNU extension under `-std=c11`.
        assert!(!written.contains("__typeof__"), "{written}");
        for fragment in [
            "const m_union_shape_t *const sce_union_0 = &(p);",
            "const char *const sce_variant_0 = m_union_shape_variant(sce_union_0);",
            "if (sce_variant_0 == NULL) {\n        sce_forge_wire_refuse(sce_wire);\n        \
             break;\n    }\n",
            "    if (sce_text_compare(sce_variant_0, \"disc\") == 0) {\n    \
             const m_record_radius_t *const sce_item_0 = &sce_union_0->as.disc;",
            "    break;\n    }\n    sce_forge_wire_refuse(sce_wire);\n} while (0);\n",
            "sce_forge_wire_put_value(sce_wire, sce_forge_wire_string(sce_variant_0));",
            "sce_forge_wire_uint((uint64_t)((*sce_item_0).radius))",
        ] {
            assert!(
                written.contains(fragment),
                "expected `{fragment}` in:\n{written}"
            );
        }
        // The keys ascend: `kind` before `radius` in a case that holds both.
        let disc = written.find("\"disc\") == 0").expect("the disc arm");
        let kind = written[disc..]
            .find("\"\\\"kind\\\":\"")
            .expect("the tag's key");
        let radius = written[disc..]
            .find("\"\\\"radius\\\":\"")
            .expect("the radius key");
        assert!(kind < radius, "{written}");
    }

    /// The locals a writer declares around the writer of a part are numbered by
    /// the depth of the bindings the part stands inside, so the writer of a
    /// part nested in another, whose block stands inside the outer one's,
    /// declares none of the outer one's names (`-Wshadow`, which the C11
    /// received-parts component compiles under): a list of lists, a list of
    /// values that may be absent, a value that may be absent of a list, and a
    /// union in a list.
    #[test]
    fn a_c11_writer_numbers_its_locals_by_the_depth_of_the_part() {
        let held = held();
        let shapes = shapes();
        let spelling = c11();
        let write = |text: &str, records: &dyn RecordEnv| {
            writer(&ty(text), None, records, &spelling, &Held::place("p")).expect("a writer")
        };
        // Each name a declaration in `written` introduces, in its order.
        let declared = |written: &str| -> Vec<String> {
            written
                .split(['=', ';'])
                .filter_map(|part| {
                    let head = part.trim_end();
                    let name = head.rsplit([' ', '*', '(']).next()?;
                    (head.contains(" *const ") || head.contains("size_t "))
                        .then(|| name.to_string())
                })
                .collect()
        };
        let grid = write("list<list<uint8>[2]>[2]", &held);
        for fragment in [
            "for (size_t sce_i_0 = 0u; sce_i_0 < (p).len; ++sce_i_0) {",
            "const sce_static_list_uint8_2_t *const sce_item_0 = &(p).data[sce_i_0];",
            "for (size_t sce_i_1 = 0u; sce_i_1 < (*sce_item_0).len; ++sce_i_1) {",
            "const uint8_t *const sce_item_1 = &(*sce_item_0).data[sce_i_1];",
            "sce_forge_wire_uint((uint64_t)(*sce_item_1))",
        ] {
            assert!(grid.contains(fragment), "`{fragment}` in:\n{grid}");
        }
        assert_eq!(
            declared(&grid),
            ["sce_i_0", "sce_item_0", "sce_i_1", "sce_item_1"],
            "{grid}"
        );
        let slots = write("list<optional<uint16>>[2]", &held);
        assert!(
            slots.contains(
                "if ((*sce_item_0).present) {\n    const uint16_t *const sce_item_1 = \
                 &(*sce_item_0).value;\n"
            ),
            "{slots}"
        );
        assert_eq!(
            declared(&slots),
            ["sce_i_0", "sce_item_0", "sce_item_1"],
            "{slots}"
        );
        let spare = write("optional<list<uint8>[2]>", &held);
        assert!(
            spare.contains(
                "const sce_static_list_uint8_2_t *const sce_item_0 = &(p).value;\n\
                 if ((*sce_item_0).len > "
            ) && spare
                .contains("for (size_t sce_i_1 = 0u; sce_i_1 < (*sce_item_0).len; ++sce_i_1)"),
            "{spare}"
        );
        assert_eq!(
            declared(&spare),
            ["sce_item_0", "sce_i_1", "sce_item_1"],
            "{spare}"
        );
        let union = write("list<union:Shape>[2]", &shapes);
        for fragment in [
            "const m_union_shape_t *const sce_union_1 = &(*sce_item_0);",
            "const char *const sce_variant_1 = m_union_shape_variant(sce_union_1);",
            "const m_record_radius_t *const sce_item_1 = &sce_union_1->as.disc;",
            "sce_forge_wire_uint((uint64_t)((*sce_item_1).radius))",
            "sce_forge_wire_string(sce_variant_1)",
        ] {
            assert!(union.contains(fragment), "`{fragment}` in:\n{union}");
        }
    }

    /// The saved form (docs/adr/0092, section 6.1 item 7): one object, the tag
    /// written first beside the members of its case's record, read back by its
    /// tag first and built by the constructor of the case.
    #[test]
    fn a_c11_saved_union_is_its_tag_beside_its_case_and_is_read_back_by_its_tag() {
        let shapes = shapes();
        let spelling = c11();
        let def = union_definition(SHAPE_KEY, &shapes, &kinds(), &spelling).expect("declared");
        let saved = spelling
            .saved_union_ext(&def, SHAPE_KEY, &shapes)
            .expect("a saved form")
            .expect("a C11 union carries its saved form");
        for fragment in [
            "static inline void m_union_shape_t_saved_write(sce_jw_t *w, const m_union_shape_t \
             *value) {",
            "sce_saved_write_union_tag(w, \"kind\", declared != NULL ? declared : \"\");",
            "    if (value->tag == Circle) {\n        \
             m_record_radius_t_saved_write_members(w, &value->as.circle);\n    }\n",
            "if (!sce_saved_read_union_tag(v, what, \"kind\", \"shape\", names, sizeof(names) / \
             sizeof(names[0]), &index, err)) {",
            "    if (index == 0u) {\n        m_union_shape_case_dot(&value);\n",
            "    if (index == 2u) {\n        m_union_shape_case_disc(&value);\n        \
             if (!m_record_radius_t_saved_read(v, what, at, &value.as.disc, err)) {",
        ] {
            assert!(
                saved.contains(fragment),
                "expected `{fragment}` in:\n{saved}"
            );
        }
    }

    /// A record that holds a composition carries its saved form (section 6.1
    /// item 7), its members written by a function of their own a union writes
    /// beside its tag, each list held to its bound and its lower count as it is
    /// read back, element by element.
    #[test]
    fn a_c11_composed_record_carries_its_saved_form() {
        let held = held();
        let spelling = c11();
        let saved = spelling
            .saved_record_ext("Batch", &held, &c11_enums())
            .expect("a saved form")
            .expect("a C11 composed record carries its saved form");
        for fragment in [
            "static inline void m_record_batch_t_saved_write_members(sce_jw_t *w, const \
             m_record_batch_t *value) {\n    sce_jw_key(w, \"items\");\n    \
             sce_jw_begin_array(w);\n    for (size_t at_1 = 0u; at_1 < (value->items).len; \
             ++at_1) {\n        sce_jw_element(w);\n        m_record_item_t_saved_write(w, \
             &((value->items).data[at_1]));\n    }\n    sce_jw_end_array(w);\n",
            "    m_record_batch_t_saved_write_members(w, value);\n",
            "if (!sce_saved_list_within(member, member_what, 0u, 3u, &count_1, err)) {",
            "            if (!m_record_item_t_saved_read(item_1, what_1, at, \
             &((value.items).data[at_1]), err)) {",
            "            (value.items).len = at_1 + 1u;\n",
        ] {
            assert!(
                saved.contains(fragment),
                "expected `{fragment}` in:\n{saved}"
            );
        }
    }

    /// docs/adr/0108, D13 item 2 on C11: a record's map or set field is held
    /// in the type `sce/c/forge/map.h` declares for its parts and its bound, the
    /// record's literal leaves it zero storage, which is no map, and one
    /// function of the record's type starts each under a seed drawn by its
    /// field's place in the schema, a record that holds one by that record's
    /// function.
    #[test]
    fn a_c11_record_that_holds_a_map_starts_each_where_the_record_stands() {
        let hats = hats();
        let spelling = c11();
        let members =
            record_members("Hat", &hats, &c11_enums(), &spelling).expect("a hat's members");
        assert_eq!(
            members,
            vec![
                ("id".to_string(), "uint32_t".to_string()),
                (
                    "subs".to_string(),
                    "sce_static_map_uint8_uint16_2_t".to_string()
                ),
                ("seen".to_string(), "sce_static_set_uint32_4_t".to_string()),
            ]
        );
        assert_eq!(
            spelling
                .empty_map("sce_static_map_uint8_uint16_2_t")
                .as_deref(),
            Some("{ .core = { .layout = NULL } }")
        );
        let hat = spelling.record_type("Hat");
        assert_eq!(hat, "m_record_hat_t");
        let keyed = keyed_members("Hat", &members, &hats).expect("the fields that hold a map");
        let start = spelling
            .record_maps_start(&hat, &keyed)
            .expect("C11 starts the maps a record holds");
        assert!(
            start.ends_with(
                "static inline void m_record_hat_start_maps(m_record_hat_t *value, \
                 sce_map_seed_t seed) {\n    \
                 sce_static_map_uint8_uint16_2_start(&value->subs, sce_map_seed_derive(seed, \
                 1u));\n    \
                 sce_static_set_uint32_4_start(&value->seen, sce_map_seed_derive(seed, 2u));\n}"
            ),
            "{start}"
        );
        let worn_members =
            record_members("Worn", &hats, &c11_enums(), &spelling).expect("its members");
        assert_eq!(
            worn_members,
            vec![
                ("by".to_string(), "uint8_t".to_string()),
                ("hat".to_string(), "m_record_hat_t".to_string()),
            ]
        );
        let worn = spelling
            .record_maps_start(
                &spelling.record_type("Worn"),
                &keyed_members("Worn", &worn_members, &hats).expect("the field that holds a hat"),
            )
            .expect("C11 starts the maps of a record a record holds");
        assert!(
            worn.ends_with(
                "static inline void m_record_worn_start_maps(m_record_worn_t *value, \
                 sce_map_seed_t seed) {\n    \
                 m_record_hat_start_maps(&value->hat, sce_map_seed_derive(seed, 1u));\n}"
            ),
            "{worn}"
        );
    }

    /// docs/adr/0108, D13 item 2 on C11: the saved form of a record that
    /// holds a map writes the map by its own type's saved form and reads the
    /// record where it is kept, each field into `out` and none into a local
    /// of zero storage, which is no map: a map field by its type's read, a
    /// record that holds one where it stands, and storage that is absent
    /// refused by name.
    #[test]
    fn a_c11_record_that_holds_a_map_is_read_back_where_it_is_kept() {
        let hats = hats();
        let spelling = c11();
        let saved = spelling
            .saved_record_ext("Hat", &hats, &c11_enums())
            .expect("a saved form")
            .expect("a C11 record that holds a map carries its saved form");
        for fragment in [
            "    sce_jw_key(w, \"subs\");\n    \
             sce_static_map_uint8_uint16_2_t_saved_write(w, &(value->subs));\n",
            "    sce_jw_key(w, \"seen\");\n    \
             sce_static_set_uint32_4_t_saved_write(w, &(value->seen));\n",
            "    m_record_hat_t *const value = out;\n",
            "    if (value == NULL) {\n        return sce_saved_refuse(err, \"'%s' holds a map, \
             and no storage was given to read it in\", what);\n    }\n",
            "&(value->id), err)) {",
            "    if (!sce_static_map_uint8_uint16_2_t_saved_read(member, member_what, 1u, 1u, \
             &(value->subs), NULL, err)) {\n        return false;\n    }\n",
            "    if (!sce_static_set_uint32_4_t_saved_read(member, member_what, 1u, 1u, \
             &(value->seen), NULL, err)) {\n        return false;\n    }\n",
        ] {
            assert!(
                saved.contains(fragment),
                "expected `{fragment}` in:\n{saved}"
            );
        }
        for absent in ["memset(&value, 0, sizeof(value));", "*out = value;"] {
            assert!(!saved.contains(absent), "`{absent}` in:\n{saved}");
        }
        let worn = spelling
            .saved_record_ext("Worn", &hats, &c11_enums())
            .expect("a saved form")
            .expect("a C11 record that holds such a record carries its saved form");
        for fragment in [
            "    m_record_worn_t *const value = out;\n",
            "    if (!m_record_hat_t_saved_read(member, member_what, at, &(value->hat), err)) {",
        ] {
            assert!(worn.contains(fragment), "expected `{fragment}` in:\n{worn}");
        }
        // A record that holds no map keeps the form that judges with no storage.
        let batch = spelling
            .saved_record_ext("Batch", &held(), &c11_enums())
            .expect("a saved form")
            .expect("a C11 composed record carries its saved form");
        assert!(
            batch.contains("memset(&value, 0, sizeof(value));")
                && batch.contains("        *out = value;\n")
                && !batch.contains("*const value = out;"),
            "{batch}"
        );
    }

    /// docs/adr/0149, D3: a regular expression is read back from a saved state
    /// checked as a decode checks it, by the runtime's `sce_saved_read_regexp`
    /// over a frame for each byte of its bound declared where it is read; a
    /// text by `sce_saved_read_string_bounded`, which holds no grammar.
    #[test]
    fn a_c11_saved_regexp_is_read_back_checked() {
        let held = held();
        let enums = c11_enums();
        let spelling = c11();
        let read = |text: &str| {
            c11_saved_reader(
                &ty(text),
                (&held, &enums, None),
                &spelling,
                ("member", "member_what"),
                "value->rule",
                1,
            )
            .expect("a read")
        };
        assert_eq!(
            read("regexp[8]"),
            "    {\n        sce_iregexp_frame_t frames_1[8u];\n        if \
             (!sce_saved_read_regexp(member, member_what, (value->rule).data, 8u, 1024u, \
             frames_1, 8u, err)) {\n            return false;\n        }\n    }\n"
        );
        assert_eq!(
            read("string[8]"),
            "    if (!sce_saved_read_string_bounded(member, member_what, (value->rule).data, 8u, \
             err)) {\n        return false;\n    }\n"
        );
    }

    /// A list sent where its field asks a lower count it does not prove is
    /// held to the count before any of it is written (docs/adr/0086, section
    /// 15.6), the wire refused as the list's room refuses it.
    #[test]
    fn a_list_sent_short_of_its_fields_count_refuses_the_wire() {
        assert_eq!(
            c11().send_counted(&Held::place("sm->taking"), "ops", 1, "W;\n".to_string()),
            Some(
                "if ((sm->taking).len < 1u) {\n    sce_forge_wire_refuse(sce_wire);\n} else {\nW;\n}\n"
                    .to_string()
            )
        );
    }

    /// docs/SCE_TEST_PROFILE.md §12.3: the machine's value of a message is
    /// made from the value its record's unit holds, read through the pointer
    /// the statement binds. A number, a text and an optional one of them are
    /// assigned, a list of numbers is made into the machine's list of its
    /// bound from the unit's `items`, and a byte string filled from the view of
    /// the unit's.
    #[test]
    fn a_c11_message_is_made_from_its_units_value_where_its_parts_convert() {
        let c11 = c11();
        // Each a field of its record, as the walk of a record makes it.
        let made = |text: &str, read: &str| {
            field_from_unit(
                &ty(text),
                None,
                &held(),
                &enums(),
                &BTreeMap::new(),
                &c11,
                &Held::place(read),
            )
        };
        assert_eq!(
            c11.unit_field(&Held::reference("r"), "late"),
            Some("(*r).late".to_string())
        );
        assert_eq!(made("uint32", "(*r).count"), Ok("((*r).count)".to_string()));
        assert_eq!(
            made("optional<string[32]>", "(*r).note"),
            Ok("((*r).note)".to_string())
        );
        let list = made("list<uint8>[2]", "(*r).late").expect("a list of numbers converts");
        assert!(
            list.ends_with("_of(((*r).late).items, ((*r).late).len)"),
            "{list}"
        );
        assert_eq!(
            made("bytes[4]", "(*r).blob"),
            Ok(
                "sce_static_bytes_4_of((sce_forge_bytes_view_t){ ((*r).blob).data, \
                ((*r).blob).len })"
                    .to_string()
            )
        );
    }

    /// A list of byte strings, a list of lists and a value that may be absent
    /// inside a composition, each of which the unit holds in a composite
    /// struct of its own the machine's is not, are made by a function of the
    /// machine over the unit's type, element by element, each element made
    /// from a pointer to the unit's, so a record that holds them is made whole.
    #[test]
    fn a_c11_composite_the_machine_holds_apart_is_made_by_a_function_of_the_machine() {
        let c11 = c11();
        let made = |text: &str| {
            from_unit(
                &ty(text),
                None,
                &held(),
                &enums(),
                &BTreeMap::new(),
                &c11,
                &Held::place("(*r).part"),
            )
            .unwrap_or_else(|why| panic!("{text} converts: {why}"))
        };
        let cases = [
            (
                "list<bytes[4]>[2]",
                "sce_static_bytes_4_list_2_from_sce_list_2_bytes_4",
                "static inline void sce_static_bytes_4_list_2_from_sce_list_2_bytes_4(\
                 sce_static_bytes_4_list_2_t *made, const sce_list_2_bytes_4_t *value) {\n    \
                 memset(made, 0, sizeof(*made));\n",
                "        const sce_bytes_4_t *const sce_copied = &value->items[i];\n        \
                 { const sce_forge_bytes_view_t sce_bytes_ = (sce_forge_bytes_view_t){ \
                 (*sce_copied).data, (*sce_copied).len }; ",
            ),
            (
                "list<list<uint8>[2]>[2]",
                "sce_static_list_uint8_2_list_2_from_sce_list_2_list_2_uint8",
                "static inline void sce_static_list_uint8_2_list_2_from_sce_list_2_list_2_uint8(\
                 sce_static_list_uint8_2_list_2_t *made, const sce_list_2_list_2_uint8_t *value) \
                 {\n",
                "        const sce_list_2_uint8_t *const sce_copied = &value->items[i];\n        \
                 { const size_t sce_len_ = (*sce_copied).len; \
                 memset(&(made->data[i]), 0, sizeof(made->data[i])); ",
            ),
            (
                "optional<list<uint8>[2]>",
                "sce_optional_record_sce_static_list_uint8_2_from_sce_opt_list_2_uint8",
                "static inline void \
                 sce_optional_record_sce_static_list_uint8_2_from_sce_opt_list_2_uint8(\
                 sce_optional_record_sce_static_list_uint8_2_t *made, \
                 const sce_opt_list_2_uint8_t *value) {\n    memset(made, 0, sizeof(*made));\n    \
                 if (!value->present) {\n        return;\n    }\n    \
                 const sce_list_2_uint8_t *const sce_copied = &value->value;\n",
                "    { const size_t sce_len_ = (*sce_copied).len; \
                 memset(&(made->value), 0, sizeof(made->value)); ",
            ),
            (
                "list<optional<uint16>>[2]",
                "sce_optional_uint16_list_2_from_sce_list_2_opt_uint16",
                "static inline void sce_optional_uint16_list_2_from_sce_list_2_opt_uint16(\
                 sce_optional_uint16_list_2_t *made, const sce_list_2_opt_uint16_t *value) {\n",
                "        const sce_opt_uint16_t *const sce_copied = &value->items[i];\n        \
                 sce_optional_uint16_from_sce_opt_uint16(&(made->data[i]), &(*sce_copied));\n",
            ),
        ];
        for (text, function, head, element) in cases {
            assert_eq!(made(text), format!("{function}(((*r).part))"), "{text}");
            let functions = c11.take_functions().join("\n");
            for fragment in [head, element] {
                assert!(
                    functions.contains(fragment),
                    "{text}: `{fragment}` in:\n{functions}"
                );
            }
            // docs/adr/0175, D11: each is written where its place stands, its
            // unit's value read through a pointer, no value of either handed
            // by value, and no type named by `__typeof__`.
            assert!(
                !functions.contains("return made;") && !functions.contains("__typeof__"),
                "{text}: {functions}"
            );
        }
        // A record that holds a list of records with an enum of the machine's
        // own type, a list of lists and a list of numbers is made field by
        // field, the list of lists by its function.
        let documents: BTreeMap<String, String> =
            [("Level".to_string(), "level".to_string())].into();
        let held = held();
        let batch = held.record(None, "Batch").expect("the record");
        let fields = fields_from_unit(
            batch,
            &held,
            &enums(),
            &documents,
            &c11,
            &Held::reference("r"),
        )
        .expect("every field of the record is made");
        let ids: Vec<&str> = fields.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["items", "grid", "late"]);
        assert_eq!(
            fields[1].1,
            "sce_static_list_uint8_2_list_2_from_sce_list_2_list_2_uint8(((*r).grid))"
        );
    }

    /// A field of one entry that may be absent is held in the machine's own
    /// optional, a number's or a text's copied whole; a byte string that may be
    /// absent no unit holds (the record's unit refuses it by name), so the walk
    /// refuses it too, rather than make half a message.
    #[test]
    fn a_c11_entry_that_may_be_absent_is_copied_whole_but_for_a_byte_string() {
        let c11 = c11();
        let field = |text: &str| {
            field_from_unit(
                &ty(text),
                None,
                &held(),
                &enums(),
                &BTreeMap::new(),
                &c11,
                &Held::place("(*r).part"),
            )
        };
        assert_eq!(field("optional<uint16>"), Ok("((*r).part)".to_string()));
        assert_eq!(field("optional<string[8]>"), Ok("((*r).part)".to_string()));
        assert_eq!(
            field("optional<bytes[4]>"),
            Err(
                "`optional<bytes[4]>` has no machine's value made from its unit's on this backend"
                    .to_string()
            )
        );
    }

    /// docs/SCE_TEST_PROFILE.md §12.3: a record inside a message is a
    /// compound literal of the machine's struct, each field designated by its
    /// id; a list of records is made by a function of the machine over the
    /// unit's list type, each element bound by a pointer to it; an enum the
    /// machine holds in its document's own type is assigned as it is, and a
    /// list of texts is made into the machine's list from the unit's `items`.
    #[test]
    fn a_c11_list_of_records_is_made_by_a_function_of_the_machine() {
        let c11 = c11();
        let documents: BTreeMap<String, String> =
            [("Level".to_string(), "level".to_string())].into();
        let made = from_unit(
            &ty("list<record:Item>[3]"),
            None,
            &held(),
            &c11_enums(),
            &documents,
            &c11,
            &Held::place("(*r).items"),
        )
        .expect("a list of records converts");
        let function = "m_record_item_list_3_from_sce_list_3_record_ItemPayload";
        assert_eq!(made, format!("{function}(((*r).items))"));
        let functions = c11.take_functions().join("\n");
        for fragment in [
            format!("#ifndef {}\n", function.to_uppercase()),
            format!(
                "static inline void {function}(m_record_item_list_3_t *made, \
                 const sce_list_3_record_ItemPayload_t *value) {{\n    \
                 memset(made, 0, sizeof(*made));\n    \
                 for (uint32_t i = 0u; i < value->len && i < 3u; ++i) {{\n        \
                 const ItemPayload_t *const sce_copied = &value->items[i];\n        \
                 memset(&(made->data[i]), 0, sizeof(made->data[i])); \
                 (made->data[i]).id = ((*sce_copied).id); (made->data[i]).level = \
                 ((*sce_copied).level); (made->data[i]).due = ((*sce_copied).due); "
            ),
            "{ const size_t sce_len_ = ((*sce_copied).tags).len; \
             memset(&((made->data[i]).tags), 0, sizeof((made->data[i]).tags)); "
                .to_string(),
            "((made->data[i]).tags).data[sce_at_] = (((*sce_copied).tags).items)[sce_at_]; }"
                .to_string(),
            "\n    }\n    made->len = value->len < 3u ? value->len : 3u;\n}\n#endif\n".to_string(),
        ] {
            assert!(
                functions.contains(&fragment),
                "`{fragment}` in:\n{functions}"
            );
        }
        assert!(
            c11.take_functions().is_empty(),
            "what was taken is not taken again"
        );
    }

    /// An enum the machine holds in a type of its own crosses by the declared
    /// name of its variant, through a function of the machine whose last
    /// variant answers every value the others do not.
    #[test]
    fn a_c11_enum_of_a_type_of_the_machines_own_crosses_by_its_declared_name() {
        let c11 = c11();
        let documents: BTreeMap<String, String> =
            [("Level".to_string(), "level".to_string())].into();
        let made = from_unit(
            &ty("enum:Level"),
            None,
            &held(),
            &enums(),
            &documents,
            &c11,
            &Held::place("(*r).level"),
        )
        .expect("the enum converts");
        assert_eq!(made, "MLevelEnum_from_Level(((*r).level))");
        let functions = c11.take_functions().join("\n");
        let low = crate::forge::enum_naming::variant_ident(
            crate::language::Language::C11,
            "level",
            "low",
        );
        assert!(
            functions.contains(&format!(
                "static inline MLevelEnum MLevelEnum_from_Level(Level_t value) {{\n    \
                 return value == {low} ? Low : High;\n}}"
            )),
            "{functions}"
        );
        // The machine's own type of the document crosses as it is.
        let as_it_is = from_unit(
            &ty("enum:Level"),
            None,
            &held(),
            &c11_enums(),
            &documents,
            &c11,
            &Held::place("(*r).level"),
        );
        assert_eq!(as_it_is, Ok("((*r).level)".to_string()));
    }

    /// docs/adr/0092, section 7: C has no expression that binds a case's
    /// record, so a union inside a message is made by a function of the
    /// machine named by the machine's union and the unit's, one arm per case,
    /// each binding a pointer to the unit's record of its case and answering
    /// the machine's case built from it; a value in no case ends the process.
    #[test]
    fn a_c11_union_is_made_from_its_units_value_by_a_function_of_the_machine() {
        let shapes = shapes();
        let c11 = c11();
        let made = from_unit(
            &ty("union:Shape"),
            None,
            &shapes,
            &kinds(),
            &BTreeMap::new(),
            &c11,
            &Held::place("(*r).shape"),
        )
        .expect("the union is made");
        assert_eq!(made, "m_union_shape_from_shape(((*r).shape))");
        let functions = c11.take_functions().join("\n");
        for fragment in [
            "#ifndef M_UNION_SHAPE_FROM_SHAPE\n#define M_UNION_SHAPE_FROM_SHAPE\n",
            "static inline void m_union_shape_from_shape(m_union_shape_t *made, \
             const shape_t *value) {\n    \
             const char *const variant = shape_variant(value);\n    \
             if (variant == NULL) {\n        SCE_UNREACHED();\n    }\n",
            "    if (sce_text_compare(variant, \"dot\") == 0) {\n        \
             m_union_shape_case_dot(&((*made)));\n        return;\n    }\n",
            "    if (sce_text_compare(variant, \"circle\") == 0) {\n        \
             const ShapeRadiusPayload_t *const sce_copied = &value->as.circle;\n        \
             m_union_shape_case_circle(&((*made))); \
             memset(&(((*made)).as.circle), 0, sizeof(((*made)).as.circle)); \
             (((*made)).as.circle).radius = ((*sce_copied).radius);\n        return;\n    }\n",
            "    SCE_UNREACHED();\n}\n#endif\n",
        ] {
            assert!(
                functions.contains(fragment),
                "`{fragment}` in:\n{functions}"
            );
        }
    }

    /// A value that may be absent of a record is made by a function of the
    /// machine over the unit's optional type: the machine's absent value for
    /// an absent one, and the present value made from a pointer to the unit's.
    #[test]
    fn a_c11_optional_record_is_made_by_a_function_of_the_machine() {
        let c11 = c11();
        let documents: BTreeMap<String, String> =
            [("Level".to_string(), "level".to_string())].into();
        let made = from_unit(
            &ty("optional<record:Item>"),
            None,
            &held(),
            &c11_enums(),
            &documents,
            &c11,
            &Held::place("(*r).maybe"),
        )
        .expect("an optional record converts");
        let function = "sce_optional_record_m_record_item_from_sce_opt_record_ItemPayload";
        assert_eq!(made, format!("{function}(((*r).maybe))"));
        let functions = c11.take_functions().join("\n");
        assert!(
            functions.contains(&format!(
                "static inline void {function}(sce_optional_record_m_record_item_t *made, \
                 const sce_opt_record_ItemPayload_t *value) {{\n    \
                 memset(made, 0, sizeof(*made));\n    \
                 if (!value->present) {{\n        return;\n    }}\n    \
                 const ItemPayload_t *const sce_copied = &value->value;\n    \
                 memset(&(made->value), 0, sizeof(made->value)); \
                 (made->value).id = ((*sce_copied).id); "
            )) && functions.contains("\n    made->present = true;\n}"),
            "{functions}"
        );
    }

    /// The enum `Level` held in a type of the machine's own, `m_level_t`, as a
    /// machine that declares its own enum holds it.
    fn machine_own_level() -> BTreeMap<String, MachineEnum> {
        [(
            "Level".to_string(),
            MachineEnum {
                alias: "Level".to_string(),
                ty: "m_level_t".to_string(),
                variants: vec![
                    ("low".to_string(), "M_LEVEL_LOW".to_string()),
                    ("high".to_string(), "M_LEVEL_HIGH".to_string()),
                ],
            },
        )]
        .into()
    }

    /// A list of enums inside a message is taken element by element as it is
    /// where the machine holds the enum in its document's own type, the type
    /// the unit holds an element in, and made by a function of the machine
    /// where it holds the enum in a type of its own: which one is read from the
    /// two types. Taken as it is, the list's type is still declared, which the
    /// machine holds it in, and no function is defined.
    #[test]
    fn a_c11_list_of_enums_is_taken_as_it_is_only_where_both_hold_one_type() {
        let documents: BTreeMap<String, String> =
            [("Level".to_string(), "level".to_string())].into();
        let made = |enums: &BTreeMap<String, MachineEnum>, c11: &C11Composed<'_>| {
            from_unit(
                &ty("list<enum:Level>[2]"),
                None,
                &held(),
                enums,
                &documents,
                c11,
                &Held::place("(*r).levels"),
            )
            .expect("a list of enums converts")
        };
        let alike = c11();
        assert_eq!(
            made(&c11_enums(), &alike),
            "level_enum_list_2_of(((*r).levels).items, ((*r).levels).len)"
        );
        // The list's type is declared, and no function of the machine makes
        // the list: the elements are taken as they are.
        assert!(
            alike
                .take_declarations()
                .join("\n")
                .contains("} level_enum_list_2_t;"),
            "the list's type is not declared"
        );
        assert!(
            alike.take_readers().is_empty(),
            "a function of the machine makes a list taken as it is"
        );
        let own = c11();
        let crossed = made(&machine_own_level(), &own);
        assert!(
            crossed.starts_with("m_level_list_2_from_") && crossed.ends_with("(((*r).levels))"),
            "{crossed}"
        );
        let functions = own.take_functions().join("\n");
        assert!(
            functions.contains("made->data[i] = m_level_from_Level((*sce_copied));"),
            "{functions}"
        );
    }

    /// A field of one entry that may be absent, of an enum the machine holds
    /// in its document's own type, is held by the unit in the machine's own
    /// optional type and taken as it is; the same value inside a composition
    /// the unit holds in a struct of its own, which a function of the machine
    /// makes into the machine's: which one is read from the two types. Taken as
    /// it is, the optional type is still declared, which the machine holds it
    /// in, and no function is defined.
    #[test]
    fn a_c11_optional_enum_is_taken_as_it_is_only_in_the_machines_optional_type() {
        let documents: BTreeMap<String, String> =
            [("Level".to_string(), "level".to_string())].into();
        let records = held();
        let maybe = ty("optional<enum:Level>");
        let part = |entry: bool| UnitPart {
            ty: &maybe,
            within: None,
            records: &records,
            documents: &documents,
            entry,
        };
        let c11 = c11();
        let held = Held::place("(*r).maybe");
        assert_eq!(
            c11.unit_optional(&held, &part(true), "(*sce_copied)", "level_enum_t")
                .as_deref(),
            Some("((*r).maybe)")
        );
        // The optional type is declared, and no function of the machine
        // makes the value: it is taken as it is.
        assert!(
            c11.take_declarations()
                .join("\n")
                .contains("SCE_OPTIONAL_DECLARE(enum_level, level_enum_t, "),
            "the optional type is not declared"
        );
        assert!(
            c11.take_readers().is_empty(),
            "a function of the machine makes an optional taken as it is"
        );
        let made = c11
            .unit_optional(&held, &part(false), "(*sce_copied)", "level_enum_t")
            .expect("an optional enum inside a composition converts");
        assert!(
            made.starts_with("sce_optional_enum_level_from_") && made.ends_with("(((*r).maybe))"),
            "{made}"
        );
        let functions = c11.take_functions().join("\n");
        assert!(
            functions.contains("made->value = (*sce_copied);\n    made->present = true;"),
            "{functions}"
        );
    }

    /// A C11 machine copies a list whole only where the walk found its
    /// elements held in one type on both sides; a list whose elements are
    /// copied into another type (a text into a larger bound) has no copy here,
    /// which the walk's judgement of the two types, not the text of the
    /// element's copy, decides.
    #[test]
    #[should_panic(expected = "a C11 machine takes a list whole only into a list variable")]
    fn a_c11_list_whose_elements_change_type_is_not_copied_whole() {
        let _ = copier(
            &ty("list<string[4]>[2]"),
            None,
            &ty("list<string[8]>[2]"),
            None,
            &held(),
            &c11_enums(),
            &c11(),
            &Held::place("p"),
        );
    }
}
