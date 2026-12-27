// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The types module of a suite (ADR 0091 C2; docs/SCE_TEST_PROFILE.md §6.3,
//! §9.2 E1, §9.5), held as one model: the template writes the module from it
//! and, serialized, it is the module's structural manifest, so the two cannot
//! say different things.
//!
//! The module holds the eight integer types of the type grammar, each its
//! range under its own name; one definition for each enum, event schema and
//! union the suite reaches, and for each record, union and enum the record
//! view of a codec message type holds (docs/adr/0102, sections 1.4 and 4), in
//! the order of their names, among them the octets message type of each bound
//! a port type lists (docs/adr/0102, amendment of 2026-12-23) and, where a port
//! type takes in what the system under test sends as octets, the record of
//! those no codec reads ([`UNREADABLE_OCTETS`]); and, for each
//! type a system port of the suite carries, the external functions that encode
//! and decode it, which the export declares and does not implement.
//!
//! A codec message type the suite binds to a consumer's module
//! (`<sce:codec-binding>`, docs/adr/0102, section 1.3), and every type its
//! record view reaches, is the consumer's: the manifest states it with the
//! module that defines it, and the types module writes neither it nor its
//! codec functions.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use super::behaviour::Source;
use super::names::{unit_name, written, Declared, Namespace, Origin, Row};
use super::reach::{Reach, Reached};
use crate::forge::error::{ForgeError, GenerateError, Located, SourceLocation};
use crate::forge::model::{
    octets_type_name, CodecEncoding, EnumModel, EventSchemaModel, ForgeDocument, ForgeImport,
    ForgeKind, SceType, TestPortMessage, TestPortTypeModel, TestSuiteModel, UnionModel,
};
use crate::forge::record_view::MessageView;
use crate::forge::stdlib;
use crate::forge::test_profile_assembly::{reach_types, TypeNames};
use crate::forge::value_type::{
    declaration_key, ScopedEnum, ScopedRecord, ScopedUnion, TypeOf, TypeScope, ValueType,
};
use crate::model::AuthoredPositions;

/// The version of the manifest's shape, its `v`.
pub const MANIFEST_VERSION: u32 = 1;

/// The integer types of the type grammar, in its order: each a definition of
/// the types module under its own name, its range the type's.
const INTEGERS: [SceType; 8] = [
    SceType::Uint8,
    SceType::Uint16,
    SceType::Uint32,
    SceType::Uint64,
    SceType::Int8,
    SceType::Int16,
    SceType::Int32,
    SceType::Int64,
];

/// The types module as its template reads it: the model the manifest is
/// written from, the `encode` attribute of each codec message type, which the
/// manifest states as its binding's `encoding`, and the codec functions the
/// module writes, which are not those of a type a consumer's module defines.
#[derive(Serialize)]
pub(super) struct TypesModuleText<'a> {
    #[serde(flatten)]
    module: &'a TypesModule,
    encodes: &'a BTreeMap<String, String>,
    written_codec: Vec<&'a Codec>,
}

impl<'a> TypesModuleText<'a> {
    /// What the template writes `module` from.
    pub(super) fn of(module: &'a TypesModule) -> Self {
        Self {
            module,
            encodes: &module.encodes,
            written_codec: module.written_codec().collect(),
        }
    }
}

/// The record of octets no codec reads (docs/adr/0102, amendment of
/// 2026-12-26): what a test port appends to its queue for octets the decoding
/// function of their type does not read whole. A queue of a TTCN-3 port holds
/// values of the types the port lists, so every port type that takes octets in
/// lists it ([`takes_octets`]). No template of the suite is of it, so no receive
/// with a template takes one, and a receive any does.
pub const UNREADABLE_OCTETS: &str = "unreadable_octets";

/// The names the codec functions' parameters take: the message and its
/// octets.
pub const CODEC_PARAMETERS: [&str; 2] = ["msg", "octets"];

/// The types module of a suite, and its manifest.
#[derive(Debug, Clone, Serialize)]
pub struct TypesModule {
    /// The version of the manifest's shape ([`MANIFEST_VERSION`]).
    pub v: u32,
    /// The suite's name, which names its modules.
    pub suite: String,
    /// The module's name, `<suite>_Types`.
    pub module: String,
    /// Every type definition, in the order the module holds them.
    pub types: Vec<TypeDef>,
    /// The codec functions, one pair per message type a system port of the
    /// suite carries, in the order of the types' names.
    pub codec: Vec<Codec>,
    /// The `encode` attribute of each codec message type the module writes,
    /// by the type's name: the encoding rules and their version
    /// (docs/adr/0102, section 1.4). Not in the manifest, whose codec entry
    /// states it as its binding's `encoding`.
    #[serde(skip)]
    pub encodes: BTreeMap<String, String>,
    /// The consumer modules the suite binds a codec message type to, each
    /// once, in the order of their names (E16).
    #[serde(skip)]
    pub consumer_modules: Vec<String>,
}

impl TypesModule {
    /// The codec functions the module writes: those of every type but one a
    /// consumer's module defines.
    pub fn written_codec(&self) -> impl Iterator<Item = &Codec> {
        self.codec.iter().filter(|codec| codec.written())
    }
}

/// One type definition of the module.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind")]
pub enum TypeDef {
    /// `type integer <name> (<min> .. <max>)`: an integer type of the type
    /// grammar.
    #[serde(rename = "integer")]
    Integer {
        name: String,
        min: String,
        max: String,
        /// The suite, whose types module states every integer type of the
        /// type grammar (E1). Not in the manifest, which states structure.
        #[serde(skip)]
        source: Source,
    },
    /// `type enumerated <name> { <variant>(<value>), … }`: an enum, its
    /// variants in declared order with their declared numbers.
    #[serde(rename = "enumerated")]
    Enumerated {
        name: String,
        variants: Vec<Variant>,
        /// The consumer module that defines it, where a binding's closure
        /// holds it (docs/adr/0102, section 4.6).
        #[serde(skip_serializing_if = "Option::is_none")]
        module: Option<String>,
        /// The enum's document, or the codec whose record view derives it
        /// (E1).
        #[serde(skip)]
        source: Source,
    },
    /// `type record <name> { … }`: an event schema, or a record a codec's
    /// record view holds, its fields in declared order, and the event its
    /// messages travel under, where it travels as one.
    #[serde(rename = "record")]
    Record {
        name: String,
        /// The event a message of the record travels under: none for a
        /// record a view derives that travels as no message, a line record
        /// or the record of a catch-all arm (docs/adr/0102, section 4.6).
        #[serde(skip_serializing_if = "Option::is_none")]
        event: Option<String>,
        /// The codec type and the entry a line record is the line of
        /// (docs/adr/0102, section 4.1).
        #[serde(skip_serializing_if = "Option::is_none")]
        line: Option<LineOf>,
        fields: Vec<Field>,
        /// The consumer module that defines it, where a binding's closure
        /// holds it.
        #[serde(skip_serializing_if = "Option::is_none")]
        module: Option<String>,
        /// The event schema's document, or the codec whose record view
        /// derives it (E1).
        #[serde(skip)]
        source: Source,
    },
    /// `type union <name> { … }`: a union, one alternative per case in its
    /// tag enum's order, named by its variant.
    #[serde(rename = "union")]
    Union {
        name: String,
        alternatives: Vec<Alternative>,
        /// The consumer module that defines it, where a binding's closure
        /// holds it.
        #[serde(skip_serializing_if = "Option::is_none")]
        module: Option<String>,
        /// The union's document, or the codec whose record view derives it
        /// (E1).
        #[serde(skip)]
        source: Source,
    },
    /// `type octetstring <name> length (0 .. <max_octets>)`: the octets
    /// message type of a bound (docs/adr/0102, amendment of 2026-12-23), a
    /// named type since a port type's message list names types, declared once
    /// for every port type that lists one of its bound.
    #[serde(rename = "octetstring")]
    Octets {
        name: String,
        max_octets: u32,
        /// The first port type, in the order of the documents, that lists it
        /// (E1).
        #[serde(skip)]
        source: Source,
    },
}

/// What a line record is the line of: the codec type, by its name, and the
/// entry, by its id (docs/adr/0102, section 4.6).
#[derive(Debug, Clone, Serialize)]
pub struct LineOf {
    pub codec: String,
    pub entry: String,
}

impl TypeDef {
    /// The definition's name.
    pub fn name(&self) -> &str {
        match self {
            TypeDef::Integer { name, .. }
            | TypeDef::Enumerated { name, .. }
            | TypeDef::Record { name, .. }
            | TypeDef::Union { name, .. }
            | TypeDef::Octets { name, .. } => name,
        }
    }

    /// The consumer module that defines the type, where one does: the types
    /// module writes it then not at all.
    pub fn module(&self) -> Option<&str> {
        match self {
            TypeDef::Integer { .. } | TypeDef::Octets { .. } => None,
            TypeDef::Enumerated { module, .. }
            | TypeDef::Record { module, .. }
            | TypeDef::Union { module, .. } => module.as_deref(),
        }
    }

    /// Whether the types module writes the type: every type but one a
    /// consumer's module defines.
    pub fn written(&self) -> bool {
        self.module().is_none()
    }

    /// The construct the definition was translated from, and its rule, E1.
    pub fn source(&self) -> &Source {
        match self {
            TypeDef::Integer { source, .. }
            | TypeDef::Enumerated { source, .. }
            | TypeDef::Record { source, .. }
            | TypeDef::Union { source, .. }
            | TypeDef::Octets { source, .. } => source,
        }
    }
}

/// A variant of an enumerated type: its name and its number, the number as
/// the text of its digits, as every value of the manifest is.
#[derive(Debug, Clone, Serialize)]
pub struct Variant {
    pub name: String,
    pub value: String,
}

/// A field of a record.
#[derive(Debug, Clone, Serialize)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: TypeExpr,
    /// Whether the field is `optional`: an `optional<T>` field of the schema.
    pub optional: bool,
}

/// An alternative of a union.
#[derive(Debug, Clone, Serialize)]
pub struct Alternative {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: TypeExpr,
}

/// The type a field, an alternative, an element, a template or a formal
/// parameter is of, each kind named as TTCN-3 spells the type.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind")]
pub enum TypeExpr {
    /// A definition of the module, by its name.
    #[serde(rename = "ref")]
    Ref { name: String },
    #[serde(rename = "boolean")]
    Boolean,
    /// A text of no bound in ISO/IEC 646 characters: the name of a type, which
    /// is one (docs/SCE_TEST_PROFILE.md §9.5).
    #[serde(rename = "charstring")]
    Charstring,
    /// A `string[N]`: TTCN-3 counts its length in characters, so the bound,
    /// in bytes of UTF-8, is stated beside it and held by the codec.
    #[serde(rename = "universal charstring")]
    Text { max_utf8_bytes: u32 },
    /// A `bytes[N]`, its bound in octets, stated beside it as a text's is;
    /// `min_octets` its exact length, where a codec states one (a CBOR
    /// entry's `sce:length`, docs/adr/0102, section 4.3). `max_octets` is none
    /// of the octets no codec reads alone, which are kept whole however many
    /// they are ([`UNREADABLE_OCTETS`]).
    #[serde(rename = "octetstring")]
    Octets {
        #[serde(skip_serializing_if = "Option::is_none")]
        min_octets: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        max_octets: Option<u32>,
    },
    /// A `list<T>[M..N]`: `record length (M .. N) of T`.
    #[serde(rename = "record of")]
    List {
        min_length: u32,
        max_length: u32,
        element: Box<TypeExpr>,
    },
    /// A record written in place: the empty record of a union's case that
    /// holds no record.
    #[serde(rename = "record")]
    Record { fields: Vec<Field> },
}

/// The codec functions of one message type.
#[derive(Debug, Clone, Serialize)]
pub struct Codec {
    #[serde(rename = "type")]
    pub ty: String,
    /// `external function <encode>(in <type> msg) return octetstring`.
    pub encode: String,
    /// `external function <decode>(inout octetstring octets, out <type> msg)
    /// return integer`.
    pub decode: String,
    /// Who implements the type's encoding, for a codec message type
    /// (docs/adr/0102, sections 1.2 and 4.6); none for an event schema,
    /// whose encoding is the test system's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binding: Option<Binding>,
    /// The type's document, whose E1 form the codec is part of, or the
    /// suite where no event schema of that name is reached. Not in the
    /// manifest.
    #[serde(skip)]
    pub source: Source,
}

impl Codec {
    /// Whether the types module declares the functions: every type's but
    /// those of a type a consumer's module defines with its functions.
    pub fn written(&self) -> bool {
        !matches!(self.binding, Some(Binding::Consumer { .. }))
    }
}

/// The binding of a codec message type (docs/adr/0102, section 1.2).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Binding {
    /// The reference binding of the codec's encoding: `encoding` is the
    /// text of the type's `encode` attribute, `document` the codec document
    /// as the witness names a document, which the binding reads the format's
    /// parameters from.
    Reference { encoding: String, document: String },
    /// A consumer binding: the module that defines the type and its codec
    /// functions, and whether its encode writes the one encoding the codec
    /// document writes.
    Consumer { module: String, canonical: bool },
    /// The octets message type (docs/adr/0102, amendment of 2026-12-23),
    /// whose message is its octets: the encode returns the message as it is,
    /// and the decode takes every octet it is given as the message.
    Octets,
}

/// Where a type is read, as a refusal of it says: the document, and what in
/// it the type is of.
pub(super) struct Site {
    pub(super) origin: Origin,
    pub(super) subject: String,
}

impl Site {
    /// The row the element is written on whose start tag stands at `line`,
    /// `col` of the text `positions` holds, its document's with its includes
    /// expanded; none where the model keeps none. A row that leads to none
    /// its author wrote is refused, since a witness that named another would
    /// be believed.
    pub(super) fn row(
        &self,
        positions: &AuthoredPositions,
        line: Option<u32>,
        col: Option<u32>,
    ) -> Result<Option<Row>, Located<ForgeError>> {
        let Some(line) = line else {
            return Ok(None);
        };
        let (file, row) = positions.written_at(line, col).ok_or_else(|| {
            self.refuse(format!(
                "row {line} of the document with its includes expanded is no row of it or of a \
                 file it includes that the correspondence witness can name"
            ))
        })?;
        Ok(Some(Row {
            line: row,
            file: (file != positions.document).then_some(file),
        }))
    }

    /// The refusal of a type the export has no TTCN-3 form for, for `why`
    /// (`generate/unsupported-feature`).
    pub(super) fn refuse(&self, why: impl std::fmt::Display) -> Located<ForgeError> {
        Located::in_file(
            GenerateError::unsupported_at(
                format!("{}: {why}", self.subject),
                Some(SourceLocation {
                    file: self.origin.label.clone(),
                    line: self.origin.line,
                    col: None,
                }),
            )
            .into(),
            self.origin.label.clone(),
        )
    }
}

/// The octets message type each port type the suite reaches lists, in the
/// order of the documents: its bound, the port type and the message
/// (docs/adr/0102, amendment of 2026-12-23).
pub(super) fn octets_messages(
    reach: &Reach,
) -> impl Iterator<Item = (u32, &Reached, &TestPortMessage)> {
    reach.sorted().into_iter().filter_map(|document| {
        let ForgeDocument::TestPortType(model) = &document.parsed.document else {
            return None;
        };
        let message = model.octets()?;
        Some((message.octets()?, document, message))
    })
}

/// Whether the port type `model`, whose document imports `imports`, takes in what
/// the system under test sends as octets: a message of its `in` list is of a
/// codec, or of the octets message type. Its queue then holds octets no codec
/// reads as well (docs/adr/0102, amendment of 2026-12-26).
///
/// It is asked of the port type alone and not of the ports of it: a `map` asks
/// that the component's port type take in all the system's does (ES 201 873-1
/// §21.1.1 c), so a rule that listed the record for the system's alone would
/// refuse the map of two port types.
pub(super) fn takes_octets(model: &TestPortTypeModel, imports: &[ForgeImport]) -> bool {
    model.messages.iter().any(|message| {
        message.direction.is_in()
            && (message.octets().is_some()
                || imports
                    .iter()
                    .any(|i| i.alias == message.schema && i.kind == ForgeKind::Codec))
    })
}

/// The TTCN-3 type of the message `message` of a port type, read in `scope`:
/// the record of its event schema or the record view of its codec, or the
/// octets message type of its bound, by its name.
pub(super) fn message_type_expr(
    message: &TestPortMessage,
    scope: &TypeScope,
    site: &Site,
) -> Result<TypeExpr, Located<ForgeError>> {
    match message.octets() {
        Some(max) => Ok(TypeExpr::Ref {
            name: octets_type_name(max),
        }),
        None => type_expr(
            &TypeOf::Record {
                alias: message.schema.clone(),
            },
            scope,
            site,
        ),
    }
}

/// The TTCN-3 type of `ty`, read in `scope`, which is not itself optional.
///
/// Refused by name: a float, which the profile leaves out (§8.1); a decimal,
/// which the export does not serve (docs/adr/0162, D12); a list of
/// values that may be absent, since the elements of a `record of` are never
/// omitted; and a value that may be absent anywhere but at the top of a
/// field, which TTCN-3 writes as `optional` there alone.
pub(super) fn type_expr(
    ty: &ValueType,
    scope: &TypeScope,
    site: &Site,
) -> Result<TypeExpr, Located<ForgeError>> {
    let unread = |alias: &str| site.refuse(format!("'{alias}' names no type its document reads"));
    match ty {
        TypeOf::Scalar(SceType::Bool) => Ok(TypeExpr::Boolean),
        TypeOf::Scalar(SceType::Enum(reference)) => scope
            .enums
            .get(&reference.alias)
            .map(|e| TypeExpr::Ref {
                name: unit_name(&e.name),
            })
            .ok_or_else(|| unread(&reference.alias)),
        TypeOf::Scalar(scalar) if scalar.int_bit_width().is_some() => Ok(TypeExpr::Ref {
            name: scalar.as_attr(),
        }),
        TypeOf::Scalar(scalar) => Err(site.refuse(format!(
            "{} has no type in the test profile, which leaves floats out \
             (docs/SCE_TEST_PROFILE.md §6.3, §8.1)",
            scalar.as_attr()
        ))),
        TypeOf::Text { max } | TypeOf::Regexp { max } => Ok(TypeExpr::Text {
            max_utf8_bytes: max.max,
        }),
        TypeOf::Bytes { max } => Ok(TypeExpr::Octets {
            min_octets: None,
            max_octets: Some(max.max),
        }),
        TypeOf::Record { alias } => scope
            .records
            .get(alias)
            .map(|r| TypeExpr::Ref {
                name: unit_name(&r.name),
            })
            .ok_or_else(|| unread(alias)),
        TypeOf::Union { alias } => scope
            .unions
            .get(alias)
            .map(|u| TypeExpr::Ref {
                name: unit_name(&u.name),
            })
            .ok_or_else(|| unread(alias)),
        TypeOf::List { elem, max } => {
            if matches!(elem.as_ref(), TypeOf::Optional { .. }) {
                return Err(site.refuse(format!(
                    "{ty} is a list of values that may be absent, and the elements of a \
                     TTCN-3 `record of` are never omitted"
                )));
            }
            Ok(TypeExpr::List {
                min_length: max.min,
                max_length: max.max,
                element: Box::new(type_expr(elem, scope, site)?),
            })
        }
        TypeOf::Optional { .. } => Err(site.refuse(format!(
            "{ty} may be absent where TTCN-3 writes no `optional`: only a field of a \
             record may be absent"
        ))),
        // A test's type holds no map, which has no wire form (docs/adr/0108,
        // D7): refused where the type is read, and named here.
        TypeOf::Map { .. } | TypeOf::Set { .. } => Err(site.refuse(format!(
            "{ty} is a map or a set, which has no wire form and no type in the test profile \
             (docs/adr/0108, D7)"
        ))),
        // docs/adr/0162, D12: the export serves no decimal, which is refused
        // by name with the lanes that serve one.
        TypeOf::Decimal(_) => Err(site.refuse(crate::forge::value_type::decimal_unserved(
            &ty.to_string(),
            "the TTCN-3 export",
        ))),
        // docs/adr/0163, "Amendment (2026-12-25)", A5: nor a JSON object of no
        // schema, refused by name with the lanes that serve one.
        TypeOf::JsonObject(_) => Err(site.refuse(crate::forge::value_type::json_object_unserved(
            &ty.to_string(),
            "the TTCN-3 export",
        ))),
        // docs/adr/0164, D13: the export writes no recursive type, and refuses
        // a value of a member of an inductive document by name.
        TypeOf::Inductive { .. } => Err(site.refuse(format!(
            "{ty} is a value of a member of an inductive document, which the TTCN-3 export \
             does not write (docs/adr/0164, D13)"
        ))),
        TypeOf::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// What the suite binds (docs/adr/0102, section 1.3): each codec message type
/// it binds to a consumer's module, read.
#[derive(Debug, Default)]
pub(super) struct Bindings {
    bound: Vec<Bound>,
}

/// One `<sce:codec-binding>`, read: the codec it binds, by the identity of its
/// document; the consumer's module; whether its encode is canonical; and its
/// closure, every record, union and enum the codec's record view reaches, each
/// by what tells it from every other ([`declaration_key`]).
#[derive(Debug)]
struct Bound {
    identity: String,
    module: String,
    canonical: bool,
    closure: BTreeSet<String>,
}

impl Bindings {
    /// The bindings of `suite`, whose `imports` resolve against `dir`; `at`
    /// is the suite, where a record view that is refused is placed. The
    /// suite's own check holds each binding to `test-profile/codec-binding`
    /// first ([`super::reach::check_document`]), so a binding read here binds
    /// a codec the suite imports, which a system port carries, once, to a
    /// module whose closure no other module's and no type of the types module
    /// shares.
    pub(super) fn read(
        suite: &TestSuiteModel,
        imports: &[ForgeImport],
        dir: &Path,
        at: &Origin,
    ) -> Result<Self, Located<ForgeError>> {
        if suite.codec_bindings.is_empty() {
            return Ok(Self::default());
        }
        let scope = crate::forge::record_view::message_scope(imports, dir)
            .map_err(|(error, line)| Located::new(error, at.label.clone(), line, None))?;
        let mut bound = Vec::new();
        for binding in &suite.codec_bindings {
            let Some(import) = imports
                .iter()
                .find(|i| i.alias == binding.codec_type && i.kind == ForgeKind::Codec)
            else {
                continue;
            };
            let mut closure = TypeNames::new();
            reach_types(
                &TypeOf::Record {
                    alias: import.alias.clone(),
                },
                &scope,
                &mut closure,
            );
            bound.push(Bound {
                identity: stdlib::identity(&stdlib::resolve(dir, &import.src)),
                module: binding.ttcn3_module.clone(),
                canonical: binding.canonical,
                closure: closure.into_keys().collect(),
            });
        }
        Ok(Self { bound })
    }

    /// The consumer modules, each once, in the order of their names (E16).
    pub(super) fn modules(&self) -> Vec<String> {
        let modules: BTreeSet<&str> = self.bound.iter().map(|b| b.module.as_str()).collect();
        modules.into_iter().map(str::to_string).collect()
    }

    /// The consumer module whose closure holds the type `key` tells apart.
    fn module_of(&self, key: &str) -> Option<String> {
        self.bound
            .iter()
            .find(|b| b.closure.contains(key))
            .map(|b| b.module.clone())
    }

    /// The binding of the codec whose document is `identity`.
    fn of_codec(&self, identity: &str) -> Option<&Bound> {
        self.bound.iter().find(|b| b.identity == identity)
    }
}

/// The types module of the suite `suite`, every name it writes entered in
/// `names`; `at` is the suite, where the names the export makes are placed,
/// and `base` the directory of its document, which a binding names a codec
/// document relative to.
pub(super) fn types_module(
    suite: &str,
    reach: &Reach,
    bindings: &Bindings,
    base: &Path,
    names: &mut Namespace,
    at: &Origin,
) -> Result<TypesModule, Located<ForgeError>> {
    // The integer types translate no document's construct: the types module
    // of every suite states them (§6.3), so the witness names the suite.
    let suite_source = Source::new("E1", &at.label, "scxml".to_string(), at.row().as_ref());
    let mut types = Vec::new();
    for scalar in &INTEGERS {
        let name = scalar.as_attr();
        names.definition(&name, Declared::made("the integer type", at.clone()))?;
        let (min, max) = scalar
            .int_value_range()
            .expect("an integer type of the grammar has a range");
        types.push(TypeDef::Integer {
            name,
            min: min.to_string(),
            max: max.to_string(),
            source: suite_source.clone(),
        });
    }
    // Every other definition with what tells it from every other: the
    // documents' first, then what the record views derive.
    let mut defined: Vec<(String, TypeDef)> = Vec::new();
    for document in reach.sorted() {
        let module = bindings.module_of(&document.identity);
        let definition = match &document.parsed.document {
            ForgeDocument::Enum(model) => enumerated(document, model, module, names)?,
            ForgeDocument::EventSchema(schema) => record(document, schema, module, names)?,
            ForgeDocument::Union(model) => union(document, model, module, names)?,
            _ => continue,
        };
        defined.push((document.identity.clone(), definition));
    }
    // docs/adr/0102, amendment of 2026-12-23: the octets message type of each
    // bound, under the name that tells it from every other, so two port types
    // that list one bound share its one declaration.
    for (max, port_type, message) in octets_messages(reach) {
        let name = octets_type_name(max);
        if defined.iter().any(|(key, _)| *key == name) {
            continue;
        }
        names.definition(
            &name,
            Declared::made(
                "the octets message type",
                port_type.origin().at(message.source_line),
            ),
        )?;
        defined.push((
            name.clone(),
            TypeDef::Octets {
                name,
                max_octets: max,
                source: port_type.source("E1"),
            },
        ));
    }
    // docs/adr/0102, amendment of 2026-12-26: the record of octets no codec
    // reads, declared once, by the first port type that takes octets in.
    let taking = reach
        .sorted()
        .into_iter()
        .find(|document| match &document.parsed.document {
            ForgeDocument::TestPortType(model) => takes_octets(model, &document.parsed.imports),
            _ => false,
        });
    if let Some(port_type) = taking {
        names.definition(
            UNREADABLE_OCTETS,
            Declared::made("the record of octets no codec reads", port_type.origin()),
        )?;
        defined.push((
            UNREADABLE_OCTETS.to_string(),
            unreadable_octets(port_type.source("E1")),
        ));
    }
    let messages = message_types(reach)?;
    let mut encodes = BTreeMap::new();
    let mut held = Held::default();
    for message in &messages {
        let record = &message.view.record;
        let key = declaration_key(&record.identity, &record.name);
        if bindings.module_of(key).is_none() {
            encodes.insert(unit_name(&record.name), encoding(message.codec)?);
        }
        held.record(record);
    }
    for (key, definition) in held.derived(reach, bindings, names)? {
        defined.push((key, definition));
    }
    defined.sort_by(|(a_key, a), (b_key, b)| (a.name(), a_key).cmp(&(b.name(), b_key)));
    types.extend(defined.into_iter().map(|(_, definition)| definition));
    let codec = codec(reach, bindings, &encodes, base, names, at, &suite_source)?;
    Ok(TypesModule {
        v: MANIFEST_VERSION,
        suite: suite.to_string(),
        module: format!("{suite}_Types"),
        types,
        codec,
        encodes,
        consumer_modules: bindings.modules(),
    })
}

/// The record [`UNREADABLE_OCTETS`], declared for the port type `source` names:
/// the name of the type the octets were to be of, and the octets as they came,
/// whole, so their count is the length of what was sent.
fn unreadable_octets(source: Source) -> TypeDef {
    let field = |name: &str, ty: TypeExpr| Field {
        name: name.to_string(),
        ty,
        optional: false,
    };
    TypeDef::Record {
        name: UNREADABLE_OCTETS.to_string(),
        event: None,
        line: None,
        fields: vec![
            field("message_type", TypeExpr::Charstring),
            field(
                "octets",
                TypeExpr::Octets {
                    min_octets: None,
                    max_octets: None,
                },
            ),
        ],
        module: None,
        source,
    }
}

/// A codec a document of the suite names as a message type (docs/adr/0102,
/// section 1.1): its document and its record view.
struct MessageType<'r> {
    codec: &'r Reached,
    view: MessageView,
}

/// The record view of every codec a port type, a template or a test component
/// of the suite imports, each codec once, refused at the import where the view
/// is ([`crate::forge::record_view::message_view`]).
fn message_types(reach: &Reach) -> Result<Vec<MessageType<'_>>, Located<ForgeError>> {
    let documents = reach
        .sorted()
        .into_iter()
        .filter(|document| {
            matches!(
                document.parsed.document,
                ForgeDocument::TestPortType(_) | ForgeDocument::TestTemplate(_)
            )
        })
        .map(|document| {
            (
                document.parsed.imports.as_slice(),
                document.dir.as_path(),
                document.label.as_str(),
            )
        });
    let components = reach.components().into_iter().map(|component| {
        (
            component.model.forge_imports.as_slice(),
            component.dir.as_path(),
            component.label.as_str(),
        )
    });
    let mut seen = BTreeSet::new();
    let mut messages = Vec::new();
    for (imports, dir, label) in documents.chain(components) {
        for import in imports.iter().filter(|i| i.kind == ForgeKind::Codec) {
            let Some(codec) = reach.imported(dir, import) else {
                continue;
            };
            if !seen.insert(codec.identity.clone()) {
                continue;
            }
            let view = crate::forge::record_view::message_view(dir, import)
                .map_err(|error| Located::new(error, label.to_string(), import.line, None))?;
            messages.push(MessageType { codec, view });
        }
    }
    Ok(messages)
}

/// The text of the `encode` attribute of the record view of `codec`, a codec
/// message type the types module writes: the encoding rules and their version
/// (docs/adr/0102, section 1.4). A positional codec's view is refused by name:
/// the types module writes it with its reference binding, whose rows land
/// with step 8 of docs/adr/0102, and a consumer's module defines it until
/// then.
fn encoding(codec: &Reached) -> Result<String, Located<ForgeError>> {
    let ForgeDocument::Codec(model) = &codec.parsed.document else {
        unreachable!("a codec message type is read from a codec document")
    };
    let format = crate::forge::codec_format::CURRENT;
    match model.encoding {
        CodecEncoding::Cbor => Ok(format!("sce-cbor/{format}")),
        CodecEncoding::ContentLine => Ok(format!("sce-content-line/{format}")),
        CodecEncoding::Positional | CodecEncoding::Grammar => {
            let site = Site {
                origin: codec.origin(),
                subject: format!("codec '{}'", model.name),
            };
            Err(site.refuse(
                "the types module writes the record view of a codec message type with the \
                 reference binding of its encoding, and the reference binding and the rows of a \
                 positional codec land with step 8 of docs/adr/0102 (section 4.4): bind the \
                 type to a consumer's module (<sce:codec-binding>), which defines it",
            ))
        }
    }
}

/// The records, unions and enums the record views of a suite's codec message
/// types hold, each once, by what tells it from every other.
#[derive(Default)]
struct Held {
    records: BTreeMap<String, ScopedRecord>,
    unions: BTreeMap<String, ScopedUnion>,
    enums: BTreeMap<String, ScopedEnum>,
}

impl Held {
    /// `record` and every record, union and enum its fields reach.
    fn record(&mut self, record: &ScopedRecord) {
        let key = declaration_key(&record.identity, &record.name).to_string();
        if self.records.contains_key(&key) {
            return;
        }
        self.records.insert(key, record.clone());
        for (_, field) in &record.fields {
            self.ty(field, &record.scope);
        }
    }

    /// Every record, union and enum `ty`, read in `scope`, reaches.
    fn ty(&mut self, ty: &ValueType, scope: &TypeScope) {
        match ty {
            TypeOf::Record { alias } => {
                if let Some(record) = scope.records.get(alias) {
                    self.record(record);
                }
            }
            TypeOf::Union { alias } => {
                let Some(union) = scope.unions.get(alias) else {
                    return;
                };
                let key = union.document_key().to_string();
                if self.unions.contains_key(&key) {
                    return;
                }
                self.unions.insert(key, union.clone());
                if let Some(tag) = union.scope.enums.get(&union.tag_enum) {
                    self.enumerated(tag);
                }
                for record in union.cases.iter().filter_map(|case| case.record.as_ref()) {
                    self.ty(
                        &TypeOf::Record {
                            alias: record.clone(),
                        },
                        &union.scope,
                    );
                }
            }
            TypeOf::Scalar(SceType::Enum(reference)) => {
                if let Some(e) = scope.enums.get(&reference.alias) {
                    self.enumerated(e);
                }
            }
            TypeOf::Optional { elem } | TypeOf::List { elem, .. } => self.ty(elem, scope),
            TypeOf::Scalar(_)
            | TypeOf::Text { .. }
            | TypeOf::Regexp { .. }
            | TypeOf::Bytes { .. }
            | TypeOf::Map { .. }
            | TypeOf::Set { .. }
            | TypeOf::Decimal(_)
            | TypeOf::Param { .. }
            | TypeOf::JsonObject(_)
            | TypeOf::Inductive { .. } => {}
        }
    }

    fn enumerated(&mut self, e: &ScopedEnum) {
        self.enums
            .entry(declaration_key(&e.identity, &e.name).to_string())
            .or_insert_with(|| e.clone());
    }

    /// The definition of each record, union and enum held that no document
    /// declares, with what tells it from every other: what a record view
    /// derives (docs/adr/0102, section 1.1), placed at the codec it derives it
    /// from. A type a document declares is that document's definition.
    fn derived(
        &self,
        reach: &Reach,
        bindings: &Bindings,
        names: &mut Namespace,
    ) -> Result<Vec<(String, TypeDef)>, Located<ForgeError>> {
        let mut defined = Vec::new();
        let records = self
            .records
            .iter()
            .map(|(key, r)| (key, Declaration::Record(r)));
        let unions = self
            .unions
            .iter()
            .map(|(key, u)| (key, Declaration::Union(u)));
        let enums = self
            .enums
            .iter()
            .map(|(key, e)| (key, Declaration::Enum(e)));
        for (key, declaration) in records.chain(unions).chain(enums) {
            if reach.document(key).is_some() {
                continue;
            }
            let codec = key
                .split_once('#')
                .and_then(|(codec, _)| reach.document(codec))
                .filter(|document| matches!(document.parsed.document, ForgeDocument::Codec(_)));
            let Some(codec) = codec else {
                unreachable!(
                    "a type a record view holds is a document the suite reaches or one a codec \
                     it reaches derives: {key}"
                )
            };
            let module = bindings.module_of(key);
            let definition = match declaration {
                Declaration::Record(record) => view_record(codec, key, record, module, names)?,
                Declaration::Union(union) => view_union(codec, union, module, names)?,
                Declaration::Enum(e) => view_enum(codec, e, module, names)?,
            };
            defined.push((key.clone(), definition));
        }
        Ok(defined)
    }
}

/// A type a record view holds.
enum Declaration<'h> {
    Record(&'h ScopedRecord),
    Union(&'h ScopedUnion),
    Enum(&'h ScopedEnum),
}

/// The fields of a record, each read in `scope`, refused where `subject`
/// says, its name placed at `origin`.
fn fields_of<'f>(
    fields: impl IntoIterator<Item = (&'f str, &'f ValueType)>,
    scope: &TypeScope,
    origin: &Origin,
    subject: impl Fn(&str) -> String,
) -> Result<Vec<Field>, Located<ForgeError>> {
    let mut written_fields = Vec::new();
    for (id, ty) in fields {
        written(id, &Declared::read("the field", origin.clone()))?;
        let site = Site {
            origin: origin.clone(),
            subject: subject(id),
        };
        let (ty, optional) = match ty {
            TypeOf::Optional { elem } => (type_expr(elem, scope, &site)?, true),
            other @ (TypeOf::Scalar(_)
            | TypeOf::Text { .. }
            | TypeOf::Regexp { .. }
            | TypeOf::Bytes { .. }
            | TypeOf::Record { .. }
            | TypeOf::Union { .. }
            | TypeOf::List { .. }
            | TypeOf::Map { .. }
            | TypeOf::Set { .. }
            | TypeOf::Decimal(_)
            | TypeOf::Param { .. }
            | TypeOf::JsonObject(_)
            | TypeOf::Inductive { .. }) => (type_expr(other, scope, &site)?, false),
        };
        written_fields.push(Field {
            name: id.to_string(),
            ty,
            optional,
        });
    }
    Ok(written_fields)
}

/// A record the record view of `codec` holds, `key` what tells it apart: the
/// view of a codec, which travels under the codec's name; a line record of a
/// repeated property (docs/adr/0102, section 4.1); or the record of a variant's
/// catch-all arm. A byte string a CBOR entry states the exact length of
/// states it (section 4.3).
fn view_record(
    codec: &Reached,
    key: &str,
    record: &ScopedRecord,
    module: Option<String>,
    names: &mut Namespace,
) -> Result<TypeDef, Located<ForgeError>> {
    let ForgeDocument::Codec(model) = &codec.parsed.document else {
        unreachable!("a record view is derived from a codec document")
    };
    let origin = codec.origin();
    let name = unit_name(&record.name);
    let made = key.split_once('#').map_or("", |(_, made)| made);
    let view = crate::forge::record_view::is_message_view(key);
    names.definition(
        &name,
        if view {
            Declared::read("the record view of the codec", origin.clone())
        } else {
            Declared::made("the record a codec's record view derives", origin.clone())
        },
    )?;
    let mut fields = fields_of(
        record.fields.iter().map(|(id, ty)| (id.as_str(), ty)),
        &record.scope,
        &origin,
        |id| format!("codec '{}': the field '{id}' of '{name}'", model.name),
    )?;
    if view && model.encoding == CodecEncoding::Cbor {
        for field in &mut fields {
            let length = model
                .cbor_entries
                .iter()
                .find(|entry| entry.id == field.name)
                .and_then(|entry| entry.length);
            if let (Some(length), TypeExpr::Octets { min_octets, .. }) = (length, &mut field.ty) {
                *min_octets = Some(length);
            }
        }
    }
    let line = made.strip_suffix("-line").map(|entry| LineOf {
        codec: unit_name(&model.name),
        entry: entry.to_string(),
    });
    Ok(TypeDef::Record {
        event: view.then(|| record.name.clone()),
        name,
        line,
        fields,
        module,
        source: codec.source("E1"),
    })
}

/// The union of the arms of a variant the record view of `codec` holds
/// (docs/adr/0102, section 1.1, as amended 2026-12-21).
fn view_union(
    codec: &Reached,
    union: &ScopedUnion,
    module: Option<String>,
    names: &mut Namespace,
) -> Result<TypeDef, Located<ForgeError>> {
    let origin = codec.origin();
    let name = unit_name(&union.name);
    names.definition(
        &name,
        Declared::made("the union of the arms of a codec's variant", origin.clone()),
    )?;
    let site = Site {
        origin: origin.clone(),
        subject: format!(
            "codec '{}': the union '{name}'",
            codec.parsed.document.name()
        ),
    };
    Ok(TypeDef::Union {
        name,
        alternatives: alternatives(union, &origin, &site)?,
        module,
        source: codec.source("E1"),
    })
}

/// The enum of the tags of a variant the record view of `codec` holds, each
/// variant numbered by its arm's tag.
fn view_enum(
    codec: &Reached,
    e: &ScopedEnum,
    module: Option<String>,
    names: &mut Namespace,
) -> Result<TypeDef, Located<ForgeError>> {
    let origin = codec.origin();
    let name = unit_name(&e.name);
    names.definition(
        &name,
        Declared::made("the enum of the tags of a codec's variant", origin.clone()),
    )?;
    let mut variants = Vec::new();
    for variant in &e.variants {
        names.value(&variant.name, Declared::read("the arm", origin.clone()))?;
        variants.push(Variant {
            name: variant.name.clone(),
            value: variant.value.to_string(),
        });
    }
    Ok(TypeDef::Enumerated {
        name,
        variants,
        module,
        source: codec.source("E1"),
    })
}

/// An enum as an enumerated type. Refused by name when its set is open
/// (`sce:strict-variants="false"`): an `enumerated` holds its declared values
/// alone, and the enum holds every number of its underlying type.
fn enumerated(
    document: &Reached,
    model: &EnumModel,
    module: Option<String>,
    names: &mut Namespace,
) -> Result<TypeDef, Located<ForgeError>> {
    let origin = document.origin();
    names.definition(
        &document.name,
        Declared::read("the enumerated type", origin.clone()),
    )?;
    if !model.strict_variants {
        let site = Site {
            origin,
            subject: format!("enum '{}'", model.name),
        };
        return Err(site.refuse(
            "its set of values is open (sce:strict-variants=\"false\"), and a TTCN-3 \
             `enumerated` holds its declared values alone",
        ));
    }
    let mut variants = Vec::new();
    for variant in &model.variants {
        names.value(
            &variant.name,
            Declared::read("the variant", origin.at(variant.source_line)),
        )?;
        variants.push(Variant {
            name: variant.name.clone(),
            value: variant.value.to_string(),
        });
    }
    Ok(TypeDef::Enumerated {
        name: document.name.clone(),
        variants,
        module,
        source: document.source("E1"),
    })
}

/// An event schema as a record, its fields in declared order.
fn record(
    document: &Reached,
    schema: &EventSchemaModel,
    module: Option<String>,
    names: &mut Namespace,
) -> Result<TypeDef, Located<ForgeError>> {
    let origin = document.origin();
    names.definition(&document.name, Declared::read("the record", origin.clone()))?;
    let fields = fields_of(
        schema
            .fields
            .iter()
            .map(|field| (field.id.as_str(), &field.sce_type)),
        &document.scope,
        &origin,
        |id| format!("event-schema '{}': the field '{id}'", schema.name),
    )?;
    Ok(TypeDef::Record {
        name: document.name.clone(),
        event: Some(schema.event_name.clone()),
        line: None,
        fields,
        module,
        source: document.source("E1"),
    })
}

/// A union as a TTCN-3 union: one alternative per case, in its tag enum's
/// order, named by its variant; a case that holds no record is the empty
/// record (docs/SCE_TEST_PROFILE.md §6.3).
fn union(
    document: &Reached,
    model: &UnionModel,
    module: Option<String>,
    names: &mut Namespace,
) -> Result<TypeDef, Located<ForgeError>> {
    let origin = document.origin();
    names.definition(&document.name, Declared::read("the union", origin.clone()))?;
    let site = Site {
        origin: origin.clone(),
        subject: format!("union '{}'", model.name),
    };
    let scoped = crate::forge::import_source::union_in_scope(
        document.identity.clone(),
        model,
        document.scope.clone(),
    )
    .ok_or_else(|| site.refuse(format!("its tag's enum '{}' is not read", model.tag_enum)))?;
    let mut cases = Vec::new();
    for case in &scoped.cases {
        let line = model
            .case(&case.variant.name)
            .and_then(|case| case.source_line);
        cases.push(alternative(case, &scoped.scope, &origin.at(line), &site)?);
    }
    Ok(TypeDef::Union {
        name: document.name.clone(),
        alternatives: cases,
        module,
        source: document.source("E1"),
    })
}

/// The alternatives of `union`, one per case in its tag enum's order, each
/// named at `origin`.
fn alternatives(
    union: &ScopedUnion,
    origin: &Origin,
    site: &Site,
) -> Result<Vec<Alternative>, Located<ForgeError>> {
    union
        .cases
        .iter()
        .map(|case| alternative(case, &union.scope, origin, site))
        .collect()
}

/// The alternative `case` of a union whose cases read their records in
/// `scope`, its name placed at `origin`: the record it holds, or the empty
/// record where it holds none.
fn alternative(
    case: &crate::forge::value_type::ScopedCase,
    scope: &TypeScope,
    origin: &Origin,
    site: &Site,
) -> Result<Alternative, Located<ForgeError>> {
    written(
        &case.variant.name,
        &Declared::read("the alternative", origin.clone()),
    )?;
    let ty = match &case.record {
        Some(alias) => type_expr(
            &TypeOf::Record {
                alias: alias.clone(),
            },
            scope,
            site,
        )?,
        None => TypeExpr::Record { fields: Vec::new() },
    };
    Ok(Alternative {
        name: case.variant.name.clone(),
        ty,
    })
}

/// What a type a system port carries is read from: the document of its
/// message type, where the suite reaches it, or the bound of the octets
/// message type it is.
enum Carried<'r> {
    Message(Option<&'r Reached>),
    Octets(u32),
}

/// The codec functions of every type a system port of the suite carries, in
/// the order of the types' names, and of no other: a connected port does not
/// encode (docs/adr/0102, section 1.4). Each is placed at the type's document,
/// or at the suite, `at`, translated by `suite_source`, where none is
/// reached. A codec message type states its binding: the consumer's module
/// that defines it and its functions, or the reference binding of its
/// encoding, `encodes` giving each the text of its `encode` attribute and
/// `base` the directory its document is named relative to.
fn codec(
    reach: &Reach,
    bindings: &Bindings,
    encodes: &BTreeMap<String, String>,
    base: &Path,
    names: &mut Namespace,
    at: &Origin,
    suite_source: &Source,
) -> Result<Vec<Codec>, Located<ForgeError>> {
    for parameter in CODEC_PARAMETERS {
        names.nested(parameter, Declared::made("the codec parameter", at.clone()))?;
    }
    // Each type a system port carries, by its name, with what it is read from.
    let mut carried: BTreeMap<String, Carried<'_>> = BTreeMap::new();
    for document in reach.sorted() {
        let ForgeDocument::TestConfiguration(configuration) = &document.parsed.document else {
            continue;
        };
        for port in &configuration.system_ports {
            let Some(port_type) = document
                .parsed
                .imports
                .iter()
                .find(|i| i.alias == port.port_type && i.kind == ForgeKind::TestPortType)
                .and_then(|import| reach.imported(&document.dir, import))
            else {
                continue;
            };
            let ForgeDocument::TestPortType(model) = &port_type.parsed.document else {
                continue;
            };
            for message in &model.messages {
                let site = Site {
                    origin: port_type.origin().at(message.source_line),
                    subject: format!(
                        "test-port-type '{}': the message '{}'",
                        model.name, message.schema
                    ),
                };
                let ty = message_type_expr(message, &port_type.scope, &site)?;
                let TypeExpr::Ref { name } = ty else {
                    continue;
                };
                if let Some(max) = message.octets() {
                    carried.entry(name).or_insert(Carried::Octets(max));
                    continue;
                }
                let of = port_type
                    .parsed
                    .imports
                    .iter()
                    .find(|i| {
                        i.alias == message.schema
                            && matches!(i.kind, ForgeKind::EventSchema | ForgeKind::Codec)
                    })
                    .and_then(|import| reach.imported(&port_type.dir, import));
                carried.entry(name).or_insert(Carried::Message(of));
            }
        }
    }
    let mut codec = Vec::new();
    for (ty, document) in carried {
        let (origin, source, binding) = match document {
            // Placed where the types module declares the type: at the first
            // port type that lists it.
            Carried::Octets(max) => {
                let (origin, source) = octets_messages(reach)
                    .find(|(bound, ..)| *bound == max)
                    .map_or_else(
                        || (at.clone(), suite_source.clone()),
                        |(_, port_type, _)| (port_type.origin(), port_type.source("E1")),
                    );
                (origin, source, Some(Binding::Octets))
            }
            Carried::Message(Some(document)) => {
                let binding = match &document.parsed.document {
                    ForgeDocument::Codec(_) => Some(match bindings.of_codec(&document.identity) {
                        Some(bound) => Binding::Consumer {
                            module: bound.module.clone(),
                            canonical: bound.canonical,
                        },
                        None => Binding::Reference {
                            encoding: match encodes.get(&ty) {
                                Some(encoding) => encoding.clone(),
                                None => encoding(document)?,
                            },
                            document: super::witness::document_name(&document.label, base),
                        },
                    }),
                    _ => None,
                };
                (document.origin(), document.source("E1"), binding)
            }
            Carried::Message(None) => (at.clone(), suite_source.clone(), None),
        };
        let encode = format!("enc_{ty}");
        let decode = format!("dec_{ty}");
        names.definition(
            &encode,
            Declared::made("the encoding function", origin.clone()),
        )?;
        names.definition(&decode, Declared::made("the decoding function", origin))?;
        codec.push(Codec {
            ty,
            encode,
            decode,
            binding,
            source,
        });
    }
    Ok(codec)
}
