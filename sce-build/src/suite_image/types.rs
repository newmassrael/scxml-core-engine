// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The type descriptors of a suite image and its values (docs/adr/0242, D3).
//! A value a run holds is made, compared, matched and written by these
//! descriptors, so one walk serves every type of a suite.

use std::collections::BTreeMap;

use crate::forge::model::SceType;
use crate::forge::value_type::{ScopedRecord, TypeOf, TypeScope, ValueType};

use super::ImageError;

/// An integer type: its width in bits and whether it is signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct IntType {
    pub bits: u8,
    pub signed: bool,
}

/// The name the test log and the types module of a suite's TTCN-3 export give
/// the record `record` (rule E1, docs/SCE_TEST_PROFILE.md §9.5): the unit name
/// of its document's file stem.
pub fn log_type_name(record: &ScopedRecord) -> String {
    let stem = std::path::Path::new(&record.identity)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or(&record.name);
    crate::letter_case::to_snake_case(stem.to_string())
}

/// One case of a union: the variant of the tag's enum it is for, by name and
/// number, and the record it holds, or none for a case of its tag alone.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnionCase {
    pub variant: String,
    pub value: i128,
    /// The record's descriptor, by its number in the table.
    pub record: Option<u32>,
}

/// One type the suite reaches. A descriptor names another by its number in the
/// table, which is below its own.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum TypeDescriptor {
    Bool,
    Int(IntType),
    /// A float of `bits` 32 or 64.
    Float {
        bits: u8,
    },
    /// A UTF-8 text of at most `max` bytes.
    Text {
        max: u32,
    },
    /// A byte string of at most `max` bytes.
    Bytes {
        max: u32,
    },
    Enum {
        name: String,
        underlying: IntType,
        /// Whether a number no variant declares is refused.
        strict: bool,
        /// Each variant's name and number, in the order declared.
        variants: Vec<(String, i128)>,
    },
    Record {
        name: String,
        /// Each field's name and type, in the order declared.
        fields: Vec<(String, u32)>,
    },
    Union {
        name: String,
        /// The key the tag is written under.
        tag: String,
        /// The enum the tag is a value of.
        tag_enum: u32,
        cases: Vec<UnionCase>,
    },
    Optional {
        elem: u32,
    },
    List {
        elem: u32,
        max: u32,
    },
}

/// The descriptors of an image, each once.
#[derive(Debug, Clone, Default)]
pub struct TypeTable {
    types: Vec<TypeDescriptor>,
    index: BTreeMap<TypeDescriptor, u32>,
}

fn int_type(ty: &SceType) -> Option<IntType> {
    ty.int_bit_width().map(|bits| IntType {
        // An integer type of the profile is 8, 16, 32 or 64 bits wide.
        bits: bits as u8,
        signed: ty.is_signed(),
    })
}

impl TypeTable {
    /// The descriptors, in the order of their numbers.
    pub fn into_types(self) -> Vec<TypeDescriptor> {
        self.types
    }

    fn add(&mut self, descriptor: TypeDescriptor) -> Result<u32, ImageError> {
        if let Some(&number) = self.index.get(&descriptor) {
            return Ok(number);
        }
        let number =
            u32::try_from(self.types.len()).map_err(|_| ImageError::TooLarge("the types"))?;
        self.types.push(descriptor.clone());
        self.index.insert(descriptor, number);
        Ok(number)
    }

    fn enumeration(&mut self, alias: &str, scope: &TypeScope) -> Result<u32, ImageError> {
        let declared = scope.enums.get(alias).ok_or_else(|| {
            ImageError::Unsupported(format!("the enum '{alias}' is not in scope"))
        })?;
        let underlying = int_type(&declared.underlying).ok_or_else(|| {
            ImageError::Unsupported(format!("the enum '{alias}' is of no integer type"))
        })?;
        self.add(TypeDescriptor::Enum {
            name: declared.name.clone(),
            underlying,
            strict: declared.strict,
            variants: declared
                .variants
                .iter()
                .map(|variant| (variant.name.clone(), variant.value))
                .collect(),
        })
    }

    fn record(&mut self, alias: &str, scope: &TypeScope) -> Result<u32, ImageError> {
        let declared = scope.records.get(alias).ok_or_else(|| {
            ImageError::Unsupported(format!("the record '{alias}' is not in scope"))
        })?;
        let fields = declared
            .fields
            .iter()
            .map(|(name, ty)| Ok((name.clone(), self.intern(ty, &declared.scope)?)))
            .collect::<Result<Vec<_>, ImageError>>()?;
        self.add(TypeDescriptor::Record {
            name: log_type_name(declared),
            fields,
        })
    }

    /// The number of the type `ty`, whose aliases `scope` names. A type the
    /// image has no form for is refused by name (docs/adr/0242, D2).
    pub fn intern(&mut self, ty: &ValueType, scope: &TypeScope) -> Result<u32, ImageError> {
        let refused = |ty: &ValueType| {
            ImageError::Unsupported(format!("the type {ty} has no form in a suite image"))
        };
        match ty {
            TypeOf::Scalar(scalar) => match scalar {
                SceType::Bool => self.add(TypeDescriptor::Bool),
                SceType::Uint8
                | SceType::Uint16
                | SceType::Uint32
                | SceType::Uint64
                | SceType::Int8
                | SceType::Int16
                | SceType::Int32
                | SceType::Int64 => {
                    let int = int_type(scalar).ok_or_else(|| refused(ty))?;
                    self.add(TypeDescriptor::Int(int))
                }
                SceType::Float32 => self.add(TypeDescriptor::Float { bits: 32 }),
                SceType::Float64 => self.add(TypeDescriptor::Float { bits: 64 }),
                SceType::Enum(reference) => self.enumeration(&reference.alias, scope),
                SceType::String | SceType::Bytes => Err(refused(ty)),
            },
            TypeOf::Text { max } => self.add(TypeDescriptor::Text { max: max.max }),
            TypeOf::Bytes { max } => self.add(TypeDescriptor::Bytes { max: max.max }),
            TypeOf::Optional { elem } => {
                let elem = self.intern(elem, scope)?;
                self.add(TypeDescriptor::Optional { elem })
            }
            TypeOf::List { elem, max } => {
                let elem = self.intern(elem, scope)?;
                self.add(TypeDescriptor::List { elem, max: max.max })
            }
            TypeOf::Record { alias } => self.record(alias, scope),
            TypeOf::Union { alias } => {
                let declared = scope.unions.get(alias).ok_or_else(|| {
                    ImageError::Unsupported(format!("the union '{alias}' is not in scope"))
                })?;
                let tag_enum = self.enumeration(&declared.tag_enum, &declared.scope)?;
                let cases = declared
                    .cases
                    .iter()
                    .map(|case| {
                        let record = case
                            .record
                            .as_deref()
                            .map(|record| self.record(record, &declared.scope))
                            .transpose()?;
                        Ok(UnionCase {
                            variant: case.variant.name.clone(),
                            value: case.variant.value,
                            record,
                        })
                    })
                    .collect::<Result<Vec<_>, ImageError>>()?;
                self.add(TypeDescriptor::Union {
                    name: declared.name.clone(),
                    tag: declared.tag.clone(),
                    tag_enum,
                    cases,
                })
            }
            TypeOf::Regexp { .. }
            | TypeOf::Map { .. }
            | TypeOf::Set { .. }
            | TypeOf::Decimal(_)
            | TypeOf::JsonObject(_)
            | TypeOf::Inductive { .. }
            | TypeOf::Param { .. } => Err(refused(ty)),
        }
    }
}

/// A value a document writes: a module parameter's default, or the value a
/// map hands a system adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageValue {
    Bool(bool),
    Integer(i128),
    Text(String),
    Bytes(Vec<u8>),
    /// An enum value, by its variant's name.
    Variant(String),
}
