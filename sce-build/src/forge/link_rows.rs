// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The rows of a link a machine receives (docs/adr/0111, D1), as both of their
//! readers hold them: the link's generation, which decodes each row's value,
//! and a machine that imports the link, which types each row's event by that
//! value.
//!
//! A row's value is the framer's decoded frame, or, where the row names
//! `decode="C"`, the value of the codec `C`, decoded from the bytes of the
//! frame after those the framer read, its flag inputs taken from the row's
//! `<sce:input>` children. Where the row names `each="F"`, every entry of the
//! list field `F` of that value is an event of its own, carrying the entry.
//! [`judge`] holds a row to the codec its value is decoded by, so the two
//! readers refuse the same rows in the same words.
//!
//! A machine receives each row's event with the record view of its value
//! (docs/adr/0102, section 1.1) as its data ([`type_rows`]): the handle of the
//! instance it came from as `link`, the framer's record view as `header` where
//! the value is not the framer's own, and the fields of the value, each a field
//! of the event's data.

use std::path::{Path, PathBuf};

use crate::forge::codec_roles::{self, ElementId, Role};
use crate::forge::error::{ForgeError, GenerateError, ImportError, Located, ValidationError};
use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecModel, EventSchemaModel, FlagInput, ForgeDocument,
    ForgeImport, ForgeKind, LinkInboundEvent, LinkModel, LinkRowInput, SceType,
};
use crate::forge::value_type::{Bound, ScopedRecord, TypeScope, ValueType};
use crate::model::{SCXMLModel, SLOT_INDEX_SRC};

/// The field of a row's event data that holds the handle of the instance the
/// event came from.
pub const LINK_FIELD: &str = "link";

/// The field of a row's event data that holds the framer's record view, where
/// the row's value is not the framer's own.
pub const HEADER_FIELD: &str = "header";

/// The codec a row's value is decoded by, as a reader of the link holds it:
/// the codec `decode` names, or the framer where the row names none.
#[derive(Debug, Clone, Copy)]
pub struct RowCodec<'c> {
    /// The alias the link imports it under.
    pub alias: &'c str,
    /// Its fields, in declaration order.
    pub fields: &'c [CodecField],
    /// The flag inputs its decode takes, in the order it takes them.
    pub flag_inputs: &'c [FlagInput],
    /// Its decode takes its variant's tag from its caller.
    pub caller_tag: bool,
}

/// A row held to the codec its value is decoded by ([`judge`]).
#[derive(Debug, Clone)]
pub struct JudgedRow<'r> {
    /// The list field each entry of which is an event, where the row names one.
    pub each: Option<&'r CodecField>,
    /// The `<sce:input>` bound to each flag input of the codec, in the order
    /// its decode takes them.
    pub inputs: Vec<&'r LinkRowInput>,
}

/// Hold `row` to `codec`, the codec its value is decoded by: its decode takes
/// no tag from its caller, the row binds every flag input it takes and none it
/// does not, and `each` names a list field every value holds. The refusal is
/// the clause a reader places after the row it names.
pub fn judge<'r>(row: &'r LinkInboundEvent, codec: &RowCodec<'r>) -> Result<JudgedRow<'r>, String> {
    if codec.caller_tag {
        return Err(format!(
            "the codec '{}' takes its variant's tag from its caller, and a row hands its \
             decode the bytes and the row's inputs alone",
            codec.alias
        ));
    }
    let mut inputs = Vec::with_capacity(codec.flag_inputs.len());
    for input in codec.flag_inputs {
        match row.inputs.iter().find(|bound| bound.name == input.name) {
            Some(bound) => inputs.push(bound),
            None => {
                return Err(format!(
                    "the codec '{}' takes the flag input '{}', and the row binds it no \
                     <sce:input name=\"{}\" expr=\"...\"/>",
                    codec.alias, input.name, input.name
                ))
            }
        }
    }
    if let Some(unknown) = row.inputs.iter().find(|bound| {
        !codec
            .flag_inputs
            .iter()
            .any(|input| input.name == bound.name)
    }) {
        let taken: Vec<&str> = codec
            .flag_inputs
            .iter()
            .map(|input| input.name.as_str())
            .collect();
        return Err(format!(
            "its <sce:input name=\"{}\"> names no flag input of the codec '{}', which takes {}",
            unknown.name,
            codec.alias,
            if taken.is_empty() {
                "none".to_string()
            } else {
                taken.join(", ")
            }
        ));
    }
    let each = match row.each.as_deref() {
        None => None,
        Some(name) => {
            let field = codec
                .fields
                .iter()
                .find(|field| field.id == name)
                .ok_or_else(|| {
                    format!(
                        "each=\"{name}\" names no field of the codec '{}'",
                        codec.alias
                    )
                })?;
            if !matches!(field.bit_size, BitSize::Repeat { .. }) {
                return Err(format!(
                    "each=\"{name}\" names a field of the codec '{}' that is no list: each \
                     names an <sce:repeat> field, every entry of which is an event",
                    codec.alias
                ));
            }
            if field.present_if.is_some() {
                return Err(format!(
                    "each=\"{name}\" names a list of the codec '{}' that a value may not \
                     hold (sce:present-if): each names a list every value holds",
                    codec.alias
                ));
            }
            Some(field)
        }
    };
    Ok(JudgedRow { each, inputs })
}

/// The alias of the record the build derives for the record view of the codec
/// named `codec` (docs/adr/0102, section 1.1): `<Codec>View`.
pub fn view_alias(codec: &str) -> String {
    format!("{}View", crate::filters::to_pascal_case(codec.to_string()))
}

/// The alias of the record the build derives for the data of the row event
/// `event`: `<Event>Row`.
pub fn row_alias(event: &str) -> String {
    format!("{}Row", crate::filters::to_pascal_case(event.to_string()))
}

/// A record the build derives, by its alias, with its schema and its scoped
/// description ([`crate::forge::seam_call::record`]).
type Derived = (String, EventSchemaModel, ScopedRecord);

/// The fields of a record view, each with its type, and the scope they name
/// the records of their types in.
type ViewFields = (Vec<(String, ValueType)>, TypeScope);

/// The rows of one link kind as [`type_rows`] types them: the kind's position,
/// each event with its record, the events in the order the rows name them, and
/// the name of the link's framer.
type TypedKind = (usize, Vec<(String, Derived)>, Vec<String>, String);

/// Why a row of a link a machine imports is not typed.
enum Untyped {
    /// The link's own generation refuses the row, in these words.
    Link(String),
    /// The record view has no form for what the value holds.
    Unsupported(String),
    /// Two documents would be held under one name.
    Taken { what: String, id: String },
    /// The event is typed by an imported schema too.
    Twice { event: String, schema: String },
}

/// A codec as the record view reads it: its model, its imports, the directory
/// they resolve against, and the identity of its document.
struct ReadCodec {
    model: CodecModel,
    imports: Vec<ForgeImport>,
    dir: PathBuf,
    identity: String,
}

/// The codec `alias` names among `imports`, which resolve against `dir`, read;
/// `None` where no codec import has the alias or its document cannot be read
/// as a codec.
fn read_codec(dir: &Path, imports: &[ForgeImport], alias: &str) -> Option<ReadCodec> {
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

/// The derived records of the record views read so far, each made once.
#[derive(Default)]
struct Views {
    made: Vec<Derived>,
}

impl Views {
    /// The fields of the record view of `codec` and the scope they name the
    /// records of their types in: each field the value says, in declaration
    /// order, and none the encoding derives (a count, a length, a flag a gated
    /// field is announced by). A nested codec's view is made a record of its
    /// own ([`Self::record`]).
    fn fields(&mut self, codec: &ReadCodec) -> Result<ViewFields, Untyped> {
        let name = &codec.model.name;
        if !matches!(codec.model.encoding, CodecEncoding::Positional) {
            return Err(Untyped::Unsupported(format!(
                "the codec '{name}' is not positional, and a record view is derived of a \
                 positional codec's fields"
            )));
        }
        if codec.model.variant.is_some() {
            return Err(Untyped::Unsupported(format!(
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
    ) -> Result<ValueType, Untyped> {
        let name = &codec.model.name;
        let unsupported = |why: &str| {
            Untyped::Unsupported(format!(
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
    ) -> Result<(String, ScopedRecord), Untyped> {
        let held = read_codec(&codec.dir, &codec.imports, body).ok_or_else(|| {
            Untyped::Link(format!(
                "the field '{}' of the codec '{}' holds the codec '{body}', which could not be \
                 read",
                field.id, codec.model.name
            ))
        })?;
        self.view(&held)
    }

    /// The record of the view of `codec`, made once under [`view_alias`].
    fn view(&mut self, codec: &ReadCodec) -> Result<(String, ScopedRecord), Untyped> {
        let alias = view_alias(&codec.model.name);
        let identity = format!("{}#record-view", codec.identity);
        if let Some((_, _, scoped)) = self.made.iter().find(|(made, ..)| *made == alias) {
            if scoped.identity == identity {
                return Ok((alias, scoped.clone()));
            }
            return Err(Untyped::Taken {
                what: "alias of the record view of two codecs of one name".to_string(),
                id: alias,
            });
        }
        let (fields, scope) = self.fields(codec)?;
        if fields.is_empty() {
            return Err(Untyped::Unsupported(format!(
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
            scope,
        );
        let scoped = record.2.clone();
        self.made.push(record);
        Ok((alias, scoped))
    }
}

/// The value one row of a link carries, as its event's data holds it: the
/// fields of the value, and the record the framer's view is held in where the
/// data holds a header.
struct RowValue {
    /// What names the value, so two rows of one event are held to one.
    key: String,
    /// The value's codec, as a refusal names it.
    codec: String,
    fields: Vec<(String, ValueType)>,
    scope: TypeScope,
    header: bool,
}

/// What a link a machine imports makes of its rows: each event with the
/// record its data is, the records that record names, the events in the
/// order the rows first name them, and the framer whose value a pump hands on
/// beside each.
struct LinkRows {
    rows: Vec<(String, Derived)>,
    events: Vec<String>,
    /// The name the document of the link's framer gives itself, where the link
    /// declares rows.
    framer: String,
}

/// Read the rows of `link`, the document of the import `import` read from
/// `dir` against `imports`, into the records their events carry (docs/adr/0111,
/// D1), each view of a codec made in `views`. `slot` is the alias of the record
/// a handle is and `slot_scoped` its scoped description.
fn link_rows(
    link: &LinkModel,
    dir: &Path,
    imports: &[ForgeImport],
    slot: &str,
    slot_scoped: &ScopedRecord,
    views: &mut Views,
) -> Result<LinkRows, Untyped> {
    let mut out = LinkRows {
        rows: Vec::new(),
        events: Vec::new(),
        framer: String::new(),
    };
    if link.inbound.is_empty() {
        return Ok(out);
    }
    let framer = read_codec(dir, imports, &link.framer).ok_or_else(|| {
        Untyped::Link(format!(
            "it declares events, and the codec '{}' its <sce:framer ref> names is not an import \
             it reads",
            link.framer
        ))
    })?;
    out.framer.clone_from(&framer.model.name);
    let mut values: Vec<(String, RowValue)> = Vec::new();
    for row in &link.inbound {
        let in_row = |why: String| {
            Untyped::Link(format!(
                "its <sce:inbound event=\"{}\"> row: {why}",
                row.event
            ))
        };
        let decoded = match row.decode.as_deref() {
            Some(alias) => Some(read_codec(dir, imports, alias).ok_or_else(|| {
                in_row(format!(
                    "the codec '{alias}' its <sce:inbound decode> names is not an import it \
                     reads"
                ))
            })?),
            None => None,
        };
        let codec = decoded.as_ref().unwrap_or(&framer);
        let alias = row.decode.as_deref().unwrap_or(&link.framer);
        let judged = judge(
            row,
            &RowCodec {
                alias,
                fields: &codec.model.fields,
                flag_inputs: &codec.model.flag_inputs,
                caller_tag: codec
                    .model
                    .variant
                    .as_ref()
                    .is_some_and(|variant| variant.tag_field.is_none()),
            },
        )
        .map_err(in_row)?;
        let entry = match judged.each {
            Some(field) => {
                let body = field.repeat_body_alias.as_deref().unwrap_or_default();
                Some(read_codec(&codec.dir, &codec.imports, body).ok_or_else(|| {
                    in_row(format!(
                        "the entries of the list '{}' of the codec '{alias}' are of a codec \
                         this generation could not read",
                        field.id
                    ))
                })?)
            }
            None => None,
        };
        let carried = entry.as_ref().unwrap_or(codec);
        let (fields, scope) = views.fields(carried)?;
        let header = decoded.is_some() || entry.is_some();
        let value = RowValue {
            key: format!("{}|{header}", carried.identity),
            codec: carried.model.name.clone(),
            fields,
            scope,
            header,
        };
        match values.iter().find(|(event, _)| *event == row.event) {
            Some((_, given)) if given.key != value.key => {
                return Err(in_row(format!(
                    "the rows of the event carry values of two codecs, {} and {}: an event is \
                     of one type, so the rows of one event decode one value",
                    given.codec, value.codec
                )));
            }
            Some(_) => {}
            None => values.push((row.event.clone(), value)),
        }
    }
    // The framer's view, where a row's data holds it and the framer says a
    // field: a framer whose every field the encoding derives has no header.
    let header =
        if values.iter().any(|(_, value)| value.header) && !views.fields(&framer)?.0.is_empty() {
            Some(views.view(&framer)?)
        } else {
            None
        };
    for (event, value) in values {
        let mut fields = vec![(
            LINK_FIELD.to_string(),
            ValueType::Record {
                alias: slot.to_string(),
            },
        )];
        let mut scope = TypeScope::default();
        scope.records.insert(slot.to_string(), slot_scoped.clone());
        if value.header {
            if let Some((alias, scoped)) = &header {
                fields.push((
                    HEADER_FIELD.to_string(),
                    ValueType::Record {
                        alias: alias.clone(),
                    },
                ));
                scope.records.insert(alias.clone(), scoped.clone());
            }
        }
        for (id, ty) in value.fields {
            if id == LINK_FIELD || id == HEADER_FIELD {
                return Err(Untyped::Taken {
                    what: format!(
                        "field of the data of the event {event}, which holds the instance's \
                         handle as '{LINK_FIELD}' and the framer's view as '{HEADER_FIELD}', \
                         of the codec '{}'",
                        value.codec
                    ),
                    id,
                });
            }
            fields.push((id, ty));
        }
        scope.records.extend(value.scope.records);
        let alias = row_alias(&event);
        let record = crate::forge::seam_call::record(
            &alias,
            crate::filters::to_snake_case(alias.clone()),
            event.clone(),
            format!("sce:link-row#{}#{event}", link.name),
            fields,
            scope,
        );
        out.events.push(event.clone());
        out.rows.push((event, record));
    }
    Ok(out)
}

/// Type the rows of each link `model` imports, read again from the files
/// beside it in `base_dir` (docs/adr/0111, D1): each row's event is an event of
/// the machine whose data is the record view of the value its row carries,
/// with the handle of the instance it came from and, where the value is not
/// the framer's own, the framer's view. Every record is derived into
/// `model.imported_records` and its type scope, each event bound to its record
/// and kept on its kind ([`crate::model::LinkKind::rows`]). Run once the
/// statechart's records are read and named, before anything reads the event
/// map.
///
/// Refused at the import: a row the link's own generation refuses, in its
/// words (`generate/invalid-config`); a value whose record view the build does
/// not hold yet (`generate/unsupported-feature`); an event another link, a
/// link's table or a host handle's end posts, or a record the derived names of
/// which the document already holds (`validation/duplicate-id`); and an event
/// an imported schema types too (`validation/link-row-typed-twice`).
pub fn type_rows(
    model: &mut SCXMLModel,
    base_dir: &Path,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    if model.link_kinds.is_empty() {
        return Ok(());
    }
    let Some(slot) = model.host_handle_record(SLOT_INDEX_SRC).map(str::to_string) else {
        return Ok(());
    };
    let Some(slot_scoped) = model.imported_type_scope.records.get(&slot).cloned() else {
        return Ok(());
    };
    let mut views = Views::default();
    let mut typed: Vec<TypedKind> = Vec::new();
    for (index, kind) in model.link_kinds.iter().enumerate() {
        let Some(import) = model
            .forge_imports
            .iter()
            .find(|import| import.kind == ForgeKind::Link && import.alias == kind.alias)
        else {
            continue;
        };
        let at_the_import = |error: ForgeError| Located::new(error, diag_label, kind.line, None);
        let unread = |error: ImportError| at_the_import(error.into());
        let Some(parsed) = crate::forge::import_source::imported(base_dir, import)
            .map_err(|failure| failure.located(unread))?
            .parsed
        else {
            continue;
        };
        let ForgeDocument::Link(link) = parsed.document else {
            continue;
        };
        let path = crate::forge::stdlib::resolve(base_dir, &import.src);
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let read = link_rows(
            &link,
            &dir,
            &parsed.imports,
            &slot,
            &slot_scoped,
            &mut views,
        )
        .map_err(|untyped| at_the_import(refusal(&link.name, &kind.alias, untyped)))?;
        typed.push((index, read.rows, read.events, read.framer));
    }
    // Each event is posted by one producer and typed by one record.
    let mut seen: Vec<&str> = Vec::new();
    for (index, rows, ..) in &typed {
        let kind = &model.link_kinds[*index];
        let at_the_import = |error: ForgeError| Located::new(error, diag_label, kind.line, None);
        for (event, (alias, ..)) in rows {
            let posted_twice = seen.contains(&event.as_str())
                || model
                    .link_kinds
                    .iter()
                    .any(|other| other.table_events().any(|posted| posted == event))
                || model
                    .host_handles
                    .iter()
                    .any(|handle| handle.end_events().any(|end| end == event));
            if posted_twice {
                return Err(at_the_import(
                    ValidationError::DuplicateId {
                        kind: ForgeKind::Statechart,
                        what: "event a link's row raises (docs/adr/0111, D1)".to_string(),
                        id: event.clone(),
                    }
                    .into(),
                ));
            }
            seen.push(event);
            if let Some(schema) = model.imported_event_schemas.get(event) {
                return Err(at_the_import(refusal(
                    &kind.link,
                    &kind.alias,
                    Untyped::Twice {
                        event: event.clone(),
                        schema: schema.name.clone(),
                    },
                )));
            }
            if model.imported_records.contains_key(alias) {
                return Err(at_the_import(refusal(
                    &kind.link,
                    &kind.alias,
                    Untyped::Taken {
                        what: "alias of the record a link's row event carries, which the \
                               document imports another record under"
                            .to_string(),
                        id: alias.clone(),
                    },
                )));
            }
        }
    }
    if let Some((alias, ..)) = views
        .made
        .iter()
        .find(|(alias, ..)| model.imported_records.contains_key(alias))
    {
        let kind = &model.link_kinds[typed.first().map_or(0, |(index, ..)| *index)];
        return Err(Located::new(
            ValidationError::DuplicateId {
                kind: ForgeKind::Statechart,
                what: "alias of the record view of a codec a link's row carries, which the \
                       document imports another record under"
                    .to_string(),
                id: alias.clone(),
            }
            .into(),
            diag_label,
            kind.line,
            None,
        ));
    }
    for (alias, schema, scoped) in views.made {
        model.imported_records.insert(alias.clone(), schema);
        model.imported_type_scope.records.insert(alias, scoped);
    }
    for (index, rows, events, framer) in typed {
        for (event, (alias, schema, scoped)) in rows {
            model
                .imported_event_schemas
                .insert(event.clone(), schema.clone());
            model.imported_records.insert(alias.clone(), schema);
            model.imported_type_scope.records.insert(alias, scoped);
            model.events.insert(event);
        }
        model.link_kinds[index].rows = events;
        model.link_kinds[index].framer = framer;
    }
    Ok(())
}

/// The refusal `untyped` is, of a row of the link `link` imported as `alias`.
fn refusal(link: &str, alias: &str, untyped: Untyped) -> ForgeError {
    match untyped {
        Untyped::Link(why) => GenerateError::InvalidConfig(format!("link '{link}': {why}")).into(),
        Untyped::Unsupported(why) => GenerateError::unsupported(format!(
            "<sce:import kind=\"link\" as=\"{alias}\">: a row's event carries the record view of \
             its value, and {why} (docs/adr/0111, D1)"
        ))
        .into(),
        Untyped::Taken { what, id } => ValidationError::DuplicateId {
            kind: ForgeKind::Statechart,
            what,
            id,
        }
        .into(),
        Untyped::Twice { event, schema } => ValidationError::LinkRowTypedTwice {
            construct: format!("<sce:import kind=\"link\" as=\"{alias}\">"),
            event,
            detail: format!(
                "a row of the link '{link}' raises it with the record view of its value, and \
                 the imported schema {schema} types it too"
            ),
        }
        .into(),
    }
}
