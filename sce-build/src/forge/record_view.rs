// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The record view of a codec (docs/adr/0102, section 1.1): its presented
//! entries (docs/adr/0058, section 1), in declaration order, as a record of the
//! type grammar, each entry of the type its encoding gives it. The build derives
//! it once from the document, as an event-schema model and one more for each
//! record it holds that no document declares, and every reader of a codec's
//! value reads the derived record as it reads a written one.
//!
//! One derivation serves each reader: the row of a link a machine receives,
//! whose event carries the record view of the value the row decodes
//! (docs/adr/0111, D1, [`crate::forge::link_rows`]).

use std::path::{Path, PathBuf};

use crate::forge::codec_roles::{self, ElementId, Role};
use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecModel, EventSchemaModel, ForgeDocument, ForgeImport,
    ForgeKind, SceType,
};
use crate::forge::value_type::{Bound, ScopedRecord, TypeScope, ValueType};

/// A record the build derives, by its alias, with its schema and its scoped
/// description ([`crate::forge::seam_call::record`]).
pub(crate) type Derived = (String, EventSchemaModel, ScopedRecord);

/// The fields of a record view, each with its type, and the scope they name
/// the records of their types in.
pub(crate) type ViewFields = (Vec<(String, ValueType)>, TypeScope);

/// The alias of the record a link derives for the record view of the codec
/// named `codec` (docs/adr/0111, D1): `<Codec>View`.
pub fn view_alias(codec: &str) -> String {
    format!("{}View", crate::filters::to_pascal_case(codec.to_string()))
}

/// A codec as the record view reads it: its model, its imports, the directory
/// they resolve against, and the identity of its document.
pub(crate) struct ReadCodec {
    pub(crate) model: CodecModel,
    pub(crate) imports: Vec<ForgeImport>,
    pub(crate) dir: PathBuf,
    pub(crate) identity: String,
}

/// The codec `alias` names among `imports`, which resolve against `dir`, read;
/// `None` where no codec import has the alias or its document cannot be read
/// as a codec.
pub(crate) fn read_codec(dir: &Path, imports: &[ForgeImport], alias: &str) -> Option<ReadCodec> {
    let import = imports
        .iter()
        .find(|import| import.alias == alias && import.kind == ForgeKind::Codec)?;
    let parsed = crate::forge::import_source::imported(dir, import)
        .ok()?
        .parsed?;
    let ForgeDocument::Codec(model) = parsed.document else {
        return None;
    };
    let path = crate::forge::stdlib::resolve(dir, &import.src);
    Some(ReadCodec {
        model,
        imports: parsed.imports,
        dir: path.parent().map(Path::to_path_buf).unwrap_or_default(),
        identity: crate::forge::stdlib::identity(&path),
    })
}

/// Why the record view of a codec is not derived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    /// A codec the view holds could not be read, in these words.
    Unread(String),
    /// The record view has no form for what the value holds.
    Unsupported(String),
    /// Two records would be held under one name.
    Taken { what: String, id: String },
}

/// The derived records of the record views read so far, each made once.
#[derive(Default)]
pub(crate) struct Views {
    made: Vec<Derived>,
}

impl Views {
    /// The records made so far, each once, in the order they were made.
    pub(crate) fn made(&self) -> &[Derived] {
        &self.made
    }

    /// The records made, each once, in the order they were made.
    pub(crate) fn into_made(self) -> Vec<Derived> {
        self.made
    }

    /// The fields of the record view of `codec` and the scope they name the
    /// records of their types in: each field the value says, in declaration
    /// order, and none the encoding derives (a count, a length, a flag a gated
    /// field is announced by). A nested codec's view is made a record of its
    /// own ([`Self::record`]).
    pub(crate) fn fields(&mut self, codec: &ReadCodec) -> Result<ViewFields, Refused> {
        let name = &codec.model.name;
        if !matches!(codec.model.encoding, CodecEncoding::Positional) {
            return Err(Refused::Unsupported(format!(
                "the codec '{name}' is not positional, and a record view is derived of a \
                 positional codec's fields"
            )));
        }
        if codec.model.variant.is_some() {
            return Err(Refused::Unsupported(format!(
                "the codec '{name}' is a variant, and a record view of a value that is one of \
                 its arms is no record of fields"
            )));
        }
        let roles = codec_roles::classify(&codec.model, &[]);
        let mut fields = Vec::new();
        let mut scope = TypeScope::default();
        for field in &codec.model.fields {
            if matches!(
                roles.role_of(&ElementId::Field(field.id.clone())),
                Some(Role::Derived(_))
            ) {
                continue;
            }
            let ty = self.field_type(codec, field, &mut scope)?;
            fields.push((field.id.clone(), ty));
        }
        Ok((fields, scope))
    }

    /// The type of `field` of `codec` in its record view, with each record it
    /// names added to `scope`.
    fn field_type(
        &mut self,
        codec: &ReadCodec,
        field: &CodecField,
        scope: &mut TypeScope,
    ) -> Result<ValueType, Refused> {
        let name = &codec.model.name;
        let unsupported = |why: &str| {
            Refused::Unsupported(format!(
                "the field '{}' of the codec '{name}' {why}",
                field.id
            ))
        };
        let bound = |bound: Option<u64>| {
            bound
                .and_then(|max| u32::try_from(max).ok())
                .map(Bound::of)
                .ok_or_else(|| unsupported("states no bound a value of the record is held to"))
        };
        let present = match &field.bit_size {
            BitSize::Fixed { .. } | BitSize::Vle { .. } | BitSize::QuicVarint { .. } => {
                match &field.sce_type {
                    SceType::Enum(_) => {
                        return Err(unsupported(
                            "is of an enumeration, which the record view does not hold yet",
                        ))
                    }
                    SceType::String | SceType::Bytes => {
                        return Err(unsupported("is a text or a byte string of no length"))
                    }
                    scalar => ValueType::Scalar(scalar.clone()),
                }
            }
            // docs/adr/0222: a bound the build that compiles the tree fixes is
            // no number the record states.
            BitSize::Tail | BitSize::LengthRef { .. } if field.bound_at_build().is_some() => {
                return Err(unsupported(
                    "is bounded by a limit the build that compiles the tree fixes, which the \
                     record view does not hold yet",
                ))
            }
            BitSize::Tail | BitSize::LengthRef { .. } => match &field.sce_type {
                SceType::String => ValueType::Text {
                    max: bound(field.declared_bound())?,
                },
                SceType::Bytes => ValueType::Bytes {
                    max: bound(field.declared_bound())?,
                },
                _ => {
                    return Err(unsupported(
                        "is a run of bytes of no text or byte string type",
                    ))
                }
            },
            BitSize::Embed => {
                let body = field.embed_body_alias.as_deref().unwrap_or_default();
                let (alias, scoped) = self.record(codec, body, field)?;
                scope.records.insert(alias.clone(), scoped);
                ValueType::Record { alias }
            }
            BitSize::Repeat { .. } => {
                let max = bound(field.declared_bound())?;
                let body = field.repeat_body_alias.as_deref().unwrap_or_default();
                let (alias, scoped) = self.record(codec, body, field)?;
                scope.records.insert(alias.clone(), scoped);
                ValueType::List {
                    elem: Box::new(ValueType::Record { alias }),
                    max,
                }
            }
            BitSize::TlvChain { .. } => {
                return Err(unsupported(
                    "is a chain of entries, which the record view does not hold yet",
                ))
            }
        };
        match (&field.present_if, present) {
            (None, present) => Ok(present),
            (Some(_), ValueType::List { .. }) => Err(unsupported(
                "is a list a value may not hold, which the record view does not hold yet",
            )),
            (Some(_), present) => Ok(ValueType::Optional {
                elem: Box::new(present),
            }),
        }
    }

    /// The record of the view of the codec `body` names among the imports of
    /// `codec`, which `field` holds: made once, under [`view_alias`].
    fn record(
        &mut self,
        codec: &ReadCodec,
        body: &str,
        field: &CodecField,
    ) -> Result<(String, ScopedRecord), Refused> {
        let held = read_codec(&codec.dir, &codec.imports, body).ok_or_else(|| {
            Refused::Unread(format!(
                "the field '{}' of the codec '{}' holds the codec '{body}', which could not be \
                 read",
                field.id, codec.model.name
            ))
        })?;
        self.view(&held)
    }

    /// The record of the view of `codec`, made once under [`view_alias`].
    pub(crate) fn view(&mut self, codec: &ReadCodec) -> Result<(String, ScopedRecord), Refused> {
        let alias = view_alias(&codec.model.name);
        let identity = format!("{}#record-view", codec.identity);
        if let Some((_, _, scoped)) = self.made.iter().find(|(made, ..)| *made == alias) {
            if scoped.identity == identity {
                return Ok((alias, scoped.clone()));
            }
            return Err(Refused::Taken {
                what: "alias of the record view of two codecs of one name".to_string(),
                id: alias,
            });
        }
        let (fields, scope) = self.fields(codec)?;
        if fields.is_empty() {
            return Err(Refused::Unsupported(format!(
                "the codec '{}' holds no field a value says, and a record holds one at least",
                codec.model.name
            )));
        }
        let record = crate::forge::seam_call::record(
            &alias,
            crate::filters::to_snake_case(alias.clone()),
            format!("sce.link.view.{}", codec.model.name),
            identity,
            fields,
            // A codec declares each field's type and wire and no mark.
            &crate::forge::sensitivity::FieldMarks::new(),
            scope,
        );
        let scoped = record.2.clone();
        self.made.push(record);
        Ok((alias, scoped))
    }
}
