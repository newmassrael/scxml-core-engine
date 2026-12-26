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
//! One derivation serves each reader, which differ in what they reach
//! ([`Reach`]):
//!
//! - the row of a link a machine receives, whose event carries the record view
//!   of the value the row decodes (docs/adr/0111, D1,
//!   [`crate::forge::link_rows`]): a positional codec's fields, each record
//!   named `<Codec>View`;
//! - a message type of the test profile (docs/adr/0102, section 1.1, as
//!   amended 2026-12-21, [`message_view`]): every value read from octets
//!   alone, positional, CBOR and content-line, each record named by the
//!   codec's unit name.
//!
//! A message type's view holds what the link's does and more:
//!
//! - a field of an enumeration is a value of that enum, read in the scope of
//!   the codec's own imports;
//! - a chain of entries (`<sce:tlv-chain>`) is a list of the entry's record view,
//!   bounded by the chain's `max-depth` (the number its limit takes);
//! - a gated list is a list that may be absent, `optional<list<T>[N]>`;
//! - a variant is a field `arm` of the union `<codec>_arm`, one case per arm,
//!   named by the alias the codec reads the arm's body by and holding the
//!   body's record view (none for a body of no field); the catch-all arm
//!   (`<sce:default>`) is the case `other`, whose record `<codec>_other` holds the
//!   tag it read and then the body's fields: a whole field's tag by its type, a
//!   flag's (of a carrier, or of the arm's first byte, `<sce:peek-byte>`) as
//!   the narrowest unsigned integer of its bits, and the tag of a field that
//!   leaves flags out of it (`tag-except`) by the field's type, the bits it
//!   leaves out clear, since they are their holder's. The case is a value of
//!   the enum `<codec>_arm_tag`, each variant numbered by its arm's tag;
//! - a carrier of flags some of which the encoding derives (a gate's flag, a
//!   fixed flag, the part of a tag, a flag bound to an input a body says, the
//!   flag a body's arm is chosen by) or the codec's holder writes (a chain's
//!   continuation flag of its entries, the tag a variant reads from its arm's
//!   first byte) is held by the flags it leaves, each a field
//!   `<carrier>_<flag>` of its own, a `bool` of one bit and the narrowest
//!   unsigned integer of its bits otherwise; the codec's encode writes the
//!   derived bits back (docs/adr/0102, amendment of 2026-12-22);
//! - a flag the encoding derives in some values only, from a body, a list or an
//!   arm a value may leave out, is such a field too, optional: present exactly
//!   where nothing the value holds says the flag (docs/adr/0102, amendment of
//!   2026-12-25);
//! - a content-line codec is the table of docs/adr/0102, section 4.1, with a
//!   line record `<codec>_<entry>_line` for each repeated property that has a
//!   parameter or a separator;
//! - a CBOR codec is its entries, each of its own type (docs/adr/0102,
//!   section 4.3).
//!
//! What the view has no form for is refused by name, as
//! `generate/unsupported-feature`: a codec that takes a flag input or its
//! variant's tag from its caller, a field bounded by a limit the build fixes,
//! a carrier of a derived flag that holds a bit no flag names, and a text read
//! by a grammar.

use std::path::{Path, PathBuf};

use crate::forge::codec_constraints::flag_bits;
use crate::forge::codec_roles::{Determined, ElementId, Role, Sayer};
use crate::forge::error::{ForgeError, GenerateError, Located, ValidationError};
use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecModel, CodecVariant, ContentLineEntry, EntryType,
    EventSchemaModel, ForgeDocument, ForgeImport, ForgeKind, ParsedForge, SceType,
    TlvTerminateStrategy,
};
use crate::forge::value_type::{
    Bound, ScopedCase, ScopedEnum, ScopedRecord, ScopedUnion, ScopedVariant, TypeScope, ValueType,
};

/// A record the build derives, by its alias, with its schema and its scoped
/// description ([`crate::forge::seam_call::record`]).
pub type Derived = (String, EventSchemaModel, ScopedRecord);

/// The fields of a record view, each with its type, and the scope they name
/// the records of their types in.
pub type ViewFields = (Vec<(String, ValueType)>, TypeScope);

/// The field of a message type's record view that holds its codec's variant.
pub const ARM_FIELD: &str = "arm";

/// The case of a variant's union that holds a value of its catch-all arm
/// (`<sce:default>`), which reads every tag no other arm names.
pub const OTHER_ARM: &str = "other";

/// What follows `#` in the identity of the record of the case [`OTHER_ARM`].
const OTHER_ARM_RECORD: &str = "other-arm";

/// The alias of the record a link derives for the record view of the codec
/// named `codec` (docs/adr/0111, D1): `<Codec>View`.
pub fn view_alias(codec: &str) -> String {
    format!(
        "{}View",
        crate::letter_case::to_pascal_case(codec.to_string())
    )
}

/// What follows `#` in the identity of the record view of a message type
/// (docs/adr/0102, section 1.1), which tells it apart from every record the
/// view derives and from a link's view.
pub const MESSAGE_VIEW: &str = "message-view";

/// Whether `identity` is the identity of the record view of a message type:
/// [`MESSAGE_VIEW`] after the codec's document, alone or followed by the
/// flags the codec's holder writes, which tell a view without them apart from
/// the codec's own (docs/adr/0102, amendment of 2026-12-22).
pub fn is_message_view(identity: &str) -> bool {
    identity
        .split_once('#')
        .and_then(|(_, made)| made.strip_prefix(MESSAGE_VIEW))
        .is_some_and(|written| written.is_empty() || written.starts_with('-'))
}

/// What follows `#` in the identity of the union of the arms of a codec's
/// variant, which the codec's record view derives (docs/adr/0102, section 1.1).
const ARM_UNION: &str = "arm";

/// Whether a record view derives `union`, the union of the arms of a codec's
/// variant: its unit, and the unit of the enum of its tag, are then the view's
/// to write. Every other union a view holds is one a document declares, which an
/// entry of a CBOR codec names, and has the unit its own document is generated
/// as (docs/adr/0102, amendment of 2026-12-27).
pub fn is_derived_union(union: &ScopedUnion) -> bool {
    union
        .identity
        .strip_suffix(ARM_UNION)
        .is_some_and(|document| document.ends_with('#'))
}

/// The name of the native unit the record `record` is generated as: a
/// message type's record view is `<codec unit>_message`, since the codec's
/// own unit holds the codec's name on every backend (docs/adr/0102, section
/// 1.1); every other record is generated under its own name.
pub fn record_unit(record: &ScopedRecord) -> String {
    if is_message_view(&record.identity) {
        format!("{}_message", record.name)
    } else {
        record.name.clone()
    }
}

/// What a record view is derived for, which decides what it reaches and how
/// the records it makes are named.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Reach {
    /// The value a link's row carries (docs/adr/0111, D1): a positional
    /// codec's fields, each record under [`view_alias`].
    #[default]
    Link,
    /// A message type of the test profile (docs/adr/0102, section 1.1): every
    /// value read from octets alone, each record named by its codec's unit
    /// name.
    Message,
}

/// A codec as the record view reads it: its model, its imports, the directory
/// they resolve against, and the identity of its document.
pub struct ReadCodec {
    pub model: CodecModel,
    pub imports: Vec<ForgeImport>,
    pub dir: PathBuf,
    pub identity: String,
}

/// The codec `alias` names among `imports`, which resolve against `dir`, read;
/// `None` where no codec import has the alias or its document cannot be read
/// as a codec.
pub(crate) fn read_codec(dir: &Path, imports: &[ForgeImport], alias: &str) -> Option<ReadCodec> {
    let import = imports
        .iter()
        .find(|import| import.alias == alias && import.kind == ForgeKind::Codec)?;
    read_import(dir, import)
}

/// The codec `import` names, resolved against `dir`, read; `None` where its
/// document cannot be read as a codec.
fn read_import(dir: &Path, import: &ForgeImport) -> Option<ReadCodec> {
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
pub enum Refused {
    /// A codec the view holds could not be read, in these words.
    Unread(String),
    /// The record view has no form for what the value holds.
    Unsupported(String),
    /// Two records would be held under one name.
    Taken { what: String, id: String },
}

/// The record view of a codec a profile document names as a message type
/// (docs/adr/0102, section 1.1): the record, named by the codec's unit name
/// and travelling under it as its event, its schema, and every record the
/// view derives, itself among them, each by its alias.
#[derive(Debug, Clone)]
pub struct MessageView {
    /// The alias the importing document names the codec by.
    pub alias: String,
    /// The record view, read in its own scope.
    pub record: ScopedRecord,
    /// The record view as an event schema.
    pub schema: EventSchemaModel,
    /// Every record the view derives, the view itself among them, in the
    /// order they were made.
    pub made: Vec<Derived>,
}

/// The record view of the codec `import` names, resolved against `dir`, as a
/// message type (docs/adr/0102, section 1.1).
///
/// Refused by name (`generate/unsupported-feature`) where its value cannot be
/// read from octets alone, a codec that takes a flag input or its variant's
/// tag from its caller, and where an entry has no type of the profile, naming
/// the input or the entry; `validation/duplicate-id` where two records it
/// derives take one name.
pub fn message_view(dir: &Path, import: &ForgeImport) -> Result<MessageView, ForgeError> {
    let refusal = |refused: Refused| message_refusal(&import.alias, refused);
    let codec = read_import(dir, import).ok_or_else(|| {
        refusal(Refused::Unread(format!(
            "the codec '{}' could not be read",
            import.src
        )))
    })?;
    let name = &codec.model.name;
    if let Some(input) = codec.model.flag_inputs.first() {
        return Err(refusal(Refused::Unsupported(format!(
            "the codec '{name}' takes the flag input '{}' from its caller, and a message's value \
             is read from its octets alone",
            input.name
        ))));
    }
    if codec
        .model
        .variant
        .as_ref()
        .is_some_and(|variant| variant.tag_field.is_none())
    {
        return Err(refusal(Refused::Unsupported(format!(
            "the codec '{name}' takes the tag of its variant from its caller, and a message's \
             value is read from its octets alone"
        ))));
    }
    let mut views = Views::message();
    let (alias, record) = views.view(&codec).map_err(refusal)?;
    let schema = views
        .made()
        .iter()
        .find(|(made, ..)| *made == alias)
        .map(|(_, schema, _)| schema.clone())
        .ok_or_else(|| {
            refusal(Refused::Unread(format!(
                "the record view of the codec '{name}' was not made"
            )))
        })?;
    Ok(MessageView {
        alias: import.alias.clone(),
        record,
        schema,
        made: views.into_made(),
    })
}

/// The record view of each codec the profile document `parsed` imports, its
/// imports resolved against `dir`, where the document names the codec as a
/// message type on `language`: each codec a template or a port type imports,
/// on a backend that generates a codec message type
/// ([`crate::forge::codegen_matrix::CODEC_MESSAGE_BACKENDS`]), in the order of
/// its imports. None for any other document, and on any other backend, which
/// refuses the document by name where it is generated. A view
/// [`message_view`] refuses is given with the line of the codec's import.
pub fn named_messages(
    parsed: &ParsedForge,
    dir: &Path,
    language: crate::language::Language,
) -> Result<Vec<MessageView>, (ForgeError, Option<u32>)> {
    let names = matches!(
        parsed.document,
        ForgeDocument::TestTemplate(_) | ForgeDocument::TestPortType(_)
    ) && crate::forge::codegen_matrix::CODEC_MESSAGE_BACKENDS.contains(&language);
    if !names {
        return Ok(Vec::new());
    }
    parsed
        .imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Codec)
        .map(|import| message_view(dir, import).map_err(|error| (error, import.line)))
        .collect()
}

/// The refusal `refused` is, of the codec a document imports as `alias` and
/// names as a message type.
fn message_refusal(alias: &str, refused: Refused) -> ForgeError {
    let import = format!("<sce:import kind=\"codec\" as=\"{alias}\">");
    match refused {
        Refused::Unread(why) => GenerateError::InvalidConfig(format!("{import}: {why}")).into(),
        Refused::Unsupported(why) => GenerateError::unsupported(format!(
            "{import}: a message type is the record view of its codec, and {why} \
             (docs/adr/0102, section 1.1)"
        ))
        .into(),
        Refused::Taken { what, id } => ValidationError::DuplicateId {
            kind: ForgeKind::Codec,
            what,
            id,
        }
        .into(),
    }
}

/// The scope a profile document that imports `imports`, resolved against `dir`,
/// names its types in: the types its imports declare
/// ([`crate::forge::import_source::type_scope`]) and the record view of each
/// codec it imports, under the codec's alias (docs/adr/0102, section 1.1).
/// The refusal of a codec's view is given with the line of its import.
pub fn message_scope(
    imports: &[ForgeImport],
    dir: &Path,
) -> Result<TypeScope, (ForgeError, Option<u32>)> {
    let mut scope = crate::forge::import_source::type_scope(imports, dir);
    for import in imports.iter().filter(|i| i.kind == ForgeKind::Codec) {
        let view = message_view(dir, import).map_err(|error| (error, import.line))?;
        scope.records.insert(view.alias, view.record);
    }
    Ok(scope)
}

/// Bind the record view of each codec the test component `model` imports
/// (docs/adr/0102, section 1.1), resolved against `base_dir`: the view is
/// held as the record the component imports under the codec's alias, as an
/// imported event schema's is, so a receive branch whose template is of the
/// codec reads the message typed by it, and its event is the view's. Nothing
/// for any other statechart. Run once the component's own records are read,
/// before anything reads the event map.
///
/// A record an entry of a CBOR codec names is one a document declares, known
/// through the codec's imports: it is held, with every record it reaches, as
/// one a schema of the component's imports is
/// ([`crate::forge::event_schema_check::name_schema_records`]).
///
/// Refused at the import: a view [`message_view`] refuses, in its words; and
/// an alias or an event an imported schema holds already
/// (`validation/duplicate-id`).
pub fn bind_messages(
    model: &mut crate::model::SCXMLModel,
    base_dir: &Path,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    if model.test_component.is_none() {
        return Ok(());
    }
    let codecs: Vec<ForgeImport> = model
        .forge_imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Codec)
        .cloned()
        .collect();
    for import in &codecs {
        let at_the_import = |error: ForgeError| Located::new(error, diag_label, import.line, None);
        let taken = |what: &str, id: &str| {
            at_the_import(
                ValidationError::DuplicateId {
                    kind: ForgeKind::TestComponent,
                    what: what.to_string(),
                    id: id.to_string(),
                }
                .into(),
            )
        };
        let view = message_view(base_dir, import).map_err(at_the_import)?;
        let event = view.schema.event_name.clone();
        if model.imported_records.contains_key(&import.alias) {
            return Err(taken(
                "alias of the record view of a codec, which the document imports another \
                 record under",
                &import.alias,
            ));
        }
        if model.imported_event_schemas.contains_key(&event) {
            return Err(taken(
                "event the record view of a codec travels under, which an imported schema \
                 types too",
                &event,
            ));
        }
        // Every other record the view derives, the record of an arm, of an
        // entry of a chain or of the catch-all arm, is held as a link row's
        // derived records are ([`crate::forge::link_rows::type_rows`]), so a
        // walk that reaches it through the view finds it by its identity.
        let derived: Vec<Derived> = view
            .made
            .into_iter()
            .filter(|(_, _, scoped)| scoped.identity != view.record.identity)
            .collect();
        if let Some((alias, ..)) = derived.iter().find(|(alias, ..)| {
            model.imported_records.contains_key(alias) || *alias == import.alias
        }) {
            return Err(taken(
                "name of a record the record view of a codec derives, which the document \
                 imports another record under",
                alias,
            ));
        }
        model
            .imported_event_schemas
            .insert(event, view.schema.clone());
        model
            .imported_records
            .insert(import.alias.clone(), view.schema);
        model
            .imported_type_scope
            .records
            .insert(import.alias.clone(), view.record);
        for (alias, schema, scoped) in derived {
            model.imported_records.insert(alias.clone(), schema);
            model.imported_type_scope.records.insert(alias, scoped);
        }
    }
    let mut declared = std::collections::BTreeMap::new();
    for import in &codecs {
        if let Some(codec) = read_codec(base_dir, std::slice::from_ref(import), &import.alias) {
            declared.extend(
                crate::forge::import_source::imported_types(&codec.imports, &codec.dir)
                    .documents
                    .schemas,
            );
        }
    }
    crate::forge::event_schema_check::name_schema_records(model, &declared);
    Ok(())
}

/// Hold the enum of the tag of each union the record view of a codec the test
/// component `model` imports derives, at any depth (docs/adr/0102, section 1.1),
/// once the enums it imports are read: under the name the view gives it
/// (`<codec>_arm_tag`), or that name with a suffix `_2`, `_3`... where the
/// document holds another enum under its spelling, with the enums the
/// document imports, as a link holds the enum of its refusal paths
/// ([`crate::forge::link_rows::hold_refusal_enums`]). The enum is derived and
/// declared by no document, so the machine holds a type for it only here, and
/// reads a value of the union by its tag; the tag of a union a document declares
/// is of an enum a document declares, which the component imports where its text
/// names it, as it does for an event schema's. Nothing for any other statechart,
/// and for a view [`bind_messages`] refused.
pub fn hold_message_enums(model: &mut crate::model::SCXMLModel, base_dir: &Path) {
    if model.test_component.is_none() {
        return;
    }
    let views: Vec<MessageView> = model
        .forge_imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Codec)
        .filter_map(|import| message_view(base_dir, import).ok())
        .collect();
    let spelled = |name: &str| crate::letter_case::to_pascal_case(name.to_string());
    for view in views {
        let mut tags: Vec<ScopedEnum> = Vec::new();
        for (_, _, scoped) in &view.made {
            for union in scoped.scope.unions.values().filter(|u| is_derived_union(u)) {
                if let Some(tag) = union.scope.enums.get(&union.tag_enum) {
                    if !tags.iter().any(|held| held.is(tag)) {
                        tags.push(tag.clone());
                    }
                }
            }
        }
        for tag in tags {
            if model
                .imported_type_scope
                .enums
                .values()
                .any(|held| held.is(&tag))
            {
                continue;
            }
            let taken = |candidate: &str| {
                let candidate = spelled(candidate);
                model
                    .imported_enums
                    .keys()
                    .chain(model.imported_type_scope.enums.keys())
                    .chain(model.schema_enums.keys())
                    .any(|name| spelled(name) == candidate)
            };
            let base = tag.name.as_str();
            let name = std::iter::once(base.to_string())
                .chain((2u32..).map(|n| format!("{base}_{n}")))
                .find(|candidate| !taken(candidate.as_str()))
                .expect("an endless run of names holds one a finite set does not take");
            model
                .imported_enums
                .insert(name.clone(), derived_enum(&tag));
            model.imported_type_scope.enums.insert(name, tag);
        }
    }
}

/// The enum document the derived enum `declared` would be, the tag of the
/// arms of a variant: its variants and their numbers, its carrier and its
/// membership rule, at its first revision, each variant written as its name.
/// What a machine holds it as ([`hold_message_enums`]) and what its unit is
/// generated from.
pub fn derived_enum(declared: &ScopedEnum) -> crate::forge::model::EnumModel {
    crate::forge::model::EnumModel {
        name: declared.name.clone(),
        underlying_type: declared.underlying.clone(),
        variants: declared
            .variants
            .iter()
            .map(|variant| crate::forge::model::EnumVariant {
                name: variant.name.clone(),
                value: variant.value,
                value_text: variant.value.to_string(),
                text: None,
                since: None,
                source_line: None,
            })
            .collect(),
        strict_variants: declared.strict,
        revision: None,
        source_location: None,
    }
}

/// The derived records of the record views read so far, each made once.
#[derive(Default)]
pub(crate) struct Views {
    reach: Reach,
    made: Vec<Derived>,
}

impl Views {
    /// No view read yet, for a message type.
    pub(crate) fn message() -> Self {
        Self {
            reach: Reach::Message,
            made: Vec::new(),
        }
    }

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
    pub fn fields(&mut self, codec: &ReadCodec) -> Result<ViewFields, Refused> {
        self.fields_written(codec, &[])
    }

    /// [`Self::fields`] of a codec whose holder writes the flags `written`
    /// of it ([`chain_written`], [`peek_written`]), which its view holds no
    /// more than a flag the encoding derives.
    fn fields_written(
        &mut self,
        codec: &ReadCodec,
        written: &[ElementId],
    ) -> Result<ViewFields, Refused> {
        let name = &codec.model.name;
        match (self.reach, &codec.model.encoding) {
            (_, CodecEncoding::Positional) => {}
            (Reach::Link, _) => {
                return Err(Refused::Unsupported(format!(
                    "the codec '{name}' is not positional, and a record view is derived of a \
                     positional codec's fields"
                )))
            }
            (Reach::Message, CodecEncoding::Cbor) => return Ok(cbor_fields(codec)),
            (Reach::Message, CodecEncoding::ContentLine) => return self.content_line(codec),
            (Reach::Message, CodecEncoding::Grammar) => {
                return Err(Refused::Unsupported(format!(
                    "the codec '{name}' reads a text by a grammar (sce:encoding=\"grammar\"), \
                     whose value no table of docs/adr/0102, section 4, gives a record"
                )))
            }
        }
        if self.reach == Reach::Link && codec.model.variant.is_some() {
            return Err(Refused::Unsupported(format!(
                "the codec '{name}' is a variant, and a record view of a value that is one of \
                 its arms is no record of fields"
            )));
        }
        let mut fields = Vec::new();
        let mut scope = TypeScope::default();
        match self.reach {
            Reach::Link => {
                let roles = crate::forge::imported_codec::codec_roles_of_document(
                    &codec.model,
                    &codec.imports,
                    &codec.dir,
                );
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
            }
            Reach::Message => {
                for held in held_fields(codec, written)? {
                    match held {
                        Held::Whole(field) => {
                            let ty = self.field_type(codec, field, &mut scope)?;
                            fields.push((field.id.clone(), ty));
                        }
                        Held::Parts { parts, .. } => fields.extend(
                            parts
                                .iter()
                                .map(|part| (part.id.clone(), part.value_type())),
                        ),
                    }
                }
                let twice = fields
                    .iter()
                    .enumerate()
                    .find(|(at, (id, _))| fields[..*at].iter().any(|(held, _)| held == id));
                if let Some((_, (id, _))) = twice {
                    return Err(Refused::Taken {
                        what: format!(
                            "field of the record view of the codec '{name}', which holds a flag \
                             of a field under '<field>_<flag>'"
                        ),
                        id: id.clone(),
                    });
                }
            }
        }
        if let Some(variant) = &codec.model.variant {
            let arms = self.arms(codec, variant, &mut scope)?;
            if fields.iter().any(|(id, _)| id == ARM_FIELD) {
                return Err(Refused::Taken {
                    what: format!(
                        "field of the record view of the codec '{name}', which holds its \
                         variant as '{ARM_FIELD}'"
                    ),
                    id: ARM_FIELD.to_string(),
                });
            }
            fields.push((ARM_FIELD.to_string(), arms));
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
        let message = self.reach == Reach::Message;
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
                    SceType::Enum(reference) if message => {
                        let declared =
                            crate::forge::import_source::type_scope(&codec.imports, &codec.dir)
                                .enums
                                .remove(&reference.alias)
                                .ok_or_else(|| {
                                    Refused::Unread(format!(
                                "the field '{}' of the codec '{name}' is of the enum '{}', \
                                 which could not be read",
                                field.id, reference.alias
                            ))
                                })?;
                        scope.enums.insert(reference.alias.clone(), declared);
                        ValueType::Scalar(field.sce_type.clone())
                    }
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
            BitSize::Tail | BitSize::LengthRef { .. }
                if message && field.bound_at_build().is_some() =>
            {
                return Err(unsupported(
                    "is bounded by a limit the build that compiles the tree fixes \
                     (docs/adr/0222), and the type of a message states its bound by a number",
                ))
            }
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
            BitSize::TlvChain { .. } if message => {
                let max = bound(field.declared_bound())?;
                let body = field.tlv_chain_body_alias.as_deref().unwrap_or_default();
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
            (Some(_), ValueType::List { .. }) if !message => Err(unsupported(
                "is a list a value may not hold, which the record view does not hold yet",
            )),
            (Some(_), present) => Ok(ValueType::Optional {
                elem: Box::new(present),
            }),
        }
    }

    /// The union of the arms of `variant`, the variant of `codec`, added to
    /// `scope` as `<codec>_arm`: a case per arm, in declaration order, named by the
    /// alias the codec reads its body by, then the catch-all arm's, [`OTHER_ARM`].
    fn arms(
        &mut self,
        codec: &ReadCodec,
        variant: &CodecVariant,
        scope: &mut TypeScope,
    ) -> Result<ValueType, Refused> {
        let name = &codec.model.name;
        let union_alias = format!("{name}_arm");
        let tag_alias = format!("{name}_arm_tag");
        let mut union_scope = TypeScope::default();
        let mut cases: Vec<ScopedCase> = Vec::new();
        for arm in &variant.arms {
            if cases.iter().any(|case| case.variant.name == arm.body_alias) {
                return Err(Refused::Unsupported(format!(
                    "the codec '{name}' reads two arms of its variant by the codec \
                     '{}', and a case of the record view is named by the alias its arm's \
                     body is read by: import the body once for each arm, under a name of its \
                     own",
                    arm.body_alias
                )));
            }
            let body = self.arm_body(codec, &arm.body_alias)?;
            let written = peek_written(variant, &body, name, &arm.body_alias)?;
            let record = match self.fields_written(&body, &written)?.0.is_empty() {
                // docs/adr/0102, section 4.4: an arm with no body is a case of
                // no record.
                true => None,
                false => {
                    let (alias, scoped) = self.view_written(&body, &written)?;
                    union_scope.records.insert(alias.clone(), scoped);
                    Some(alias)
                }
            };
            cases.push(ScopedCase {
                variant: ScopedVariant {
                    name: arm.body_alias.clone(),
                    value: i128::from(arm.value),
                },
                record,
            });
        }
        if let Some(other) = &variant.default_arm {
            let Some((tag, tag_type)) = other_tag(&codec.model, variant) else {
                return Err(Refused::Unsupported(format!(
                    "the catch-all arm of the codec '{name}' reads a tag its caller hands it, \
                     which no field of its record holds"
                )));
            };
            if cases.iter().any(|case| case.variant.name == OTHER_ARM) {
                return Err(Refused::Taken {
                    what: format!(
                        "case of the union of the arms of the codec '{name}', which names its \
                         catch-all arm '{OTHER_ARM}'"
                    ),
                    id: OTHER_ARM.to_string(),
                });
            }
            let body = self.arm_body(codec, &other.body_alias)?;
            let written = peek_written(variant, &body, name, &other.body_alias)?;
            let (body_fields, body_scope) = self.fields_written(&body, &written)?;
            if body_fields.iter().any(|(id, _)| *id == tag) {
                return Err(Refused::Taken {
                    what: format!(
                        "field of the catch-all arm of the codec '{name}', which holds the tag \
                         it read as '{tag}'"
                    ),
                    id: tag,
                });
            }
            let mut fields = vec![(tag, ValueType::Scalar(tag_type))];
            fields.extend(body_fields);
            let alias = format!("{name}_{OTHER_ARM}");
            let scoped = self.derive(
                &alias,
                alias.clone(),
                format!("{}#{OTHER_ARM_RECORD}", codec.identity),
                fields,
                body_scope,
            )?;
            union_scope.records.insert(alias.clone(), scoped);
            // A number past every arm's: the catch-all arm is read by every
            // tag no arm names, and its case by none of theirs.
            let past = cases
                .iter()
                .map(|case| case.variant.value)
                .max()
                .map_or(0, |most| most + 1);
            cases.push(ScopedCase {
                variant: ScopedVariant {
                    name: OTHER_ARM.to_string(),
                    value: past,
                },
                record: Some(alias),
            });
        }
        let most = cases
            .iter()
            .map(|case| case.variant.value)
            .max()
            .unwrap_or_default();
        union_scope.enums.insert(
            tag_alias.clone(),
            ScopedEnum {
                identity: format!("{}#arm-tag", codec.identity),
                name: tag_alias.clone(),
                variants: cases.iter().map(|case| case.variant.clone()).collect(),
                underlying: narrowest_unsigned(most),
                strict: true,
            },
        );
        scope.unions.insert(
            union_alias.clone(),
            ScopedUnion {
                identity: format!("{}#{ARM_UNION}", codec.identity),
                name: union_alias.clone(),
                tag: ARM_FIELD.to_string(),
                tag_enum: tag_alias,
                cases,
                scope: union_scope,
            },
        );
        Ok(ValueType::Union { alias: union_alias })
    }

    /// The codec an arm of `codec` reads its body by, the import `alias` names.
    fn arm_body(&self, codec: &ReadCodec, alias: &str) -> Result<ReadCodec, Refused> {
        read_codec(&codec.dir, &codec.imports, alias).ok_or_else(|| {
            Refused::Unread(format!(
                "an arm of the codec '{}' holds the codec '{alias}', which could not be read",
                codec.model.name
            ))
        })
    }

    /// The fields of the record view of the content-line codec `codec`
    /// (docs/adr/0102, section 4.1), each entry in declaration order: a
    /// single-valued property and each parameter of one a field of its type,
    /// optional where it is `optional<T>`; a property cut at a separator a list
    /// of its values; a repeated property a list of its lines, each a line
    /// record where the property has a parameter or a separator. A list's
    /// fewest elements are one where the entry is required and none where it
    /// is `optional<T>`.
    fn content_line(&mut self, codec: &ReadCodec) -> Result<ViewFields, Refused> {
        let name = &codec.model.name;
        let entries = codec
            .model
            .content_line
            .as_ref()
            .map(|lines| lines.entries.as_slice())
            .unwrap_or_default();
        let types = crate::forge::import_source::type_scope(&codec.imports, &codec.dir);
        let property_of = |entry: &ContentLineEntry| {
            entries
                .iter()
                .find(|held| held.param.is_none() && held.property == entry.property)
        };
        let mut fields = Vec::new();
        let mut scope = TypeScope::default();
        for entry in entries {
            if entry.param.is_some() {
                // A parameter of a repeated property is a field of the
                // property's line record.
                if property_of(entry).is_some_and(|property| property.repeated) {
                    continue;
                }
                fields.push((
                    entry.id.clone(),
                    line_entry_type(name, entry, &types, &mut scope)?,
                ));
                continue;
            }
            let required = matches!(entry.sce_type, EntryType::Scalar(_));
            let least = u32::from(required);
            // The enum a value names is held by the scope of the record that
            // holds the value: the view's, or its line record's.
            let mut value_scope = TypeScope::default();
            let one = line_value(name, entry, &types, &mut value_scope)?;
            let values = entry
                .separator
                .as_ref()
                .map(|_| {
                    entry.max_values.map(Bound::of).ok_or_else(|| {
                        line_refused(
                            name,
                            entry,
                            "is cut at a separator and states no sce:max-values, and a list of \
                             the profile states its bound",
                        )
                    })
                })
                .transpose()?;
            let ty = if entry.repeated {
                let count = entry.max_count.ok_or_else(|| {
                    line_refused(
                        name,
                        entry,
                        "is a repeated property with no sce:max-count, and a list of the \
                         profile states its bound",
                    )
                })?;
                let params: Vec<&ContentLineEntry> = entries
                    .iter()
                    .filter(|held| held.param.is_some() && held.property == entry.property)
                    .collect();
                let elem = if params.is_empty() && values.is_none() {
                    scope.enums.extend(value_scope.enums);
                    one
                } else {
                    let mut line_scope = value_scope;
                    let mut line = Vec::new();
                    for param in params {
                        line.push((
                            param.id.clone(),
                            line_entry_type(name, param, &types, &mut line_scope)?,
                        ));
                    }
                    // A line holds its value, so the value is never optional
                    // and a list of values holds one at least.
                    let value = match values {
                        Some(max) => ValueType::List {
                            elem: Box::new(one),
                            max: max.at_least(1),
                        },
                        None => one,
                    };
                    line.push((entry.id.clone(), value));
                    let alias = format!("{name}_{}_line", entry.id);
                    let scoped = self.derive(
                        &alias,
                        alias.clone(),
                        format!("{}#{}-line", codec.identity, entry.id),
                        line,
                        line_scope,
                    )?;
                    scope.records.insert(alias.clone(), scoped);
                    ValueType::Record { alias }
                };
                ValueType::List {
                    elem: Box::new(elem),
                    max: Bound::of(count).at_least(least),
                }
            } else {
                scope.enums.extend(value_scope.enums);
                if let Some(max) = values {
                    ValueType::List {
                        elem: Box::new(one),
                        max: max.at_least(least),
                    }
                } else if required {
                    one
                } else {
                    ValueType::Optional {
                        elem: Box::new(one),
                    }
                }
            };
            fields.push((entry.id.clone(), ty));
        }
        Ok((fields, scope))
    }

    /// The record of the view of the codec `body` names among the imports of
    /// `codec`, which `field` holds: made once, without the flag of its
    /// entries a chain writes ([`chain_written`]).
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
        let written = chain_written(field, &held.model);
        self.view_written(&held, &written)
    }

    /// The record of the view of `codec`, made once: a link's under
    /// [`view_alias`], a message type's under the codec's unit name, which is
    /// its record's name and the event it travels under. A message type's view
    /// is told apart by its identity ([`MESSAGE_VIEW`]), which names the
    /// native unit it is generated as ([`record_unit`]).
    pub fn view(&mut self, codec: &ReadCodec) -> Result<(String, ScopedRecord), Refused> {
        self.view_written(codec, &[])
    }

    /// [`Self::view`] of a codec whose holder writes the flags `written` of
    /// it, which the view holds none of: a view of its own, told apart by its
    /// identity from the codec's view where nothing writes them.
    fn view_written(
        &mut self,
        codec: &ReadCodec,
        written: &[ElementId],
    ) -> Result<(String, ScopedRecord), Refused> {
        let (alias, record, event, made) = match self.reach {
            Reach::Link => {
                let alias = view_alias(&codec.model.name);
                let record = crate::letter_case::to_snake_case(alias.clone());
                (
                    alias,
                    record,
                    format!("sce.link.view.{}", codec.model.name),
                    "record-view",
                )
            }
            Reach::Message => (
                codec.model.name.clone(),
                codec.model.name.clone(),
                codec.model.name.clone(),
                MESSAGE_VIEW,
            ),
        };
        let identity = format!("{}#{made}{}", codec.identity, written_mark(written));
        if let Some(made) = self.made_as(&alias, &identity)? {
            return Ok((alias, made));
        }
        let (fields, scope) = self.fields_written(codec, written)?;
        if fields.is_empty() {
            return Err(Refused::Unsupported(format!(
                "the codec '{}' holds no field a value says, and a record holds one at least",
                codec.model.name
            )));
        }
        let scoped = self.made_once(&alias, record, event, identity, fields, scope);
        Ok((alias, scoped))
    }

    /// The record no document declares that a message type's view holds, made
    /// once under `alias` with the name `name`, which is the event it is named by
    /// too.
    fn derive(
        &mut self,
        alias: &str,
        name: String,
        identity: String,
        fields: Vec<(String, ValueType)>,
        scope: TypeScope,
    ) -> Result<ScopedRecord, Refused> {
        if let Some(made) = self.made_as(alias, &identity)? {
            return Ok(made);
        }
        let event = name.clone();
        Ok(self.made_once(alias, name, event, identity, fields, scope))
    }

    /// The record made under `alias` already, where it is the one of
    /// `identity`; refused where another record holds the alias.
    fn made_as(&self, alias: &str, identity: &str) -> Result<Option<ScopedRecord>, Refused> {
        match self.made.iter().find(|(made, ..)| made == alias) {
            Some((_, _, scoped)) if scoped.identity == identity => Ok(Some(scoped.clone())),
            Some(_) => Err(Refused::Taken {
                what: match self.reach {
                    Reach::Link => "alias of the record view of two codecs of one name",
                    Reach::Message => "name of two records the record views of codecs derive",
                }
                .to_string(),
                id: alias.to_string(),
            }),
            None => Ok(None),
        }
    }

    /// The record `alias` names, of `fields` read in `scope`, made and kept.
    fn made_once(
        &mut self,
        alias: &str,
        name: String,
        event: String,
        identity: String,
        fields: Vec<(String, ValueType)>,
        scope: TypeScope,
    ) -> ScopedRecord {
        let record = crate::forge::seam_call::record(
            alias,
            name,
            event,
            identity,
            fields,
            // A codec declares each field's type and wire and no mark.
            &crate::forge::sensitivity::FieldMarks::new(),
            scope,
        );
        let scoped = record.2.clone();
        self.made.push(record);
        scoped
    }
}

/// A field of a codec as a message type's record view holds it
/// ([`held_fields`]).
pub enum Held<'a> {
    /// The field whole, under its own id.
    Whole(&'a CodecField),
    /// A carrier of flags some of which the encoding derives or the codec's
    /// holder writes: each other flag is a field of the view
    /// ([`FlagPart`]), and the carrier is none, its encode writing the
    /// derived bits from what the value holds.
    Parts {
        carrier: &'a CodecField,
        parts: Vec<FlagPart>,
    },
}

/// A flag of a carrier that a record view holds as a field of its own
/// (docs/adr/0102, amendment of 2026-12-22): a `bool` of one bit, the
/// narrowest unsigned integer that holds its bits otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagPart {
    /// The field of the view, `<carrier>_<flag>` in snake case.
    pub id: String,
    /// The flag's lowest bit in its carrier.
    pub bit: u32,
    /// The flag's width in bits.
    pub width: u32,
    /// The parts of the value that say the flag while it holds one of them
    /// (docs/adr/0102, amendment of 2026-12-25): the view then holds none of
    /// it, and holds it where the value holds none of them. Empty for a flag
    /// the view always holds.
    pub sayers: Vec<Sayer>,
}

impl FlagPart {
    /// The type of the field of the view: the flag's own, optional where parts
    /// of the value may say it instead.
    pub fn value_type(&self) -> ValueType {
        let flag = ValueType::Scalar(match self.width {
            1 => SceType::Bool,
            width => bits_type(width),
        });
        if self.sayers.is_empty() {
            return flag;
        }
        ValueType::Optional {
            elem: Box::new(flag),
        }
    }
}

/// The narrowest unsigned integer that holds `width` bits.
pub fn bits_type(width: u32) -> SceType {
    narrowest_unsigned(i128::from(bits_mask(width)))
}

/// `width` bits, all set.
pub fn bits_mask(width: u32) -> u64 {
    flag_bits(0, width)
}

/// The fields of `codec` a message type's record view holds, in declaration
/// order: none the encoding derives whole; a carrier none of whose flags the
/// encoding derives or the codec's holder writes (`written`) whole; and any
/// other carrier by the flags left, each a field of its own (docs/adr/0102,
/// amendment of 2026-12-22), a flag the encoding derives in some values only
/// among them ([`FlagPart::sayers`]). The roles are the ones the codec's encode
/// is printed by, the codecs it holds read from their documents, so a flag
/// bound to an input a body says, or the flag its arm is chosen by, is derived
/// here as it is there. Refused by name where such a carrier holds a bit no
/// flag names, which no field of the view would hold: a bit of the number a
/// frame holds in it ([`BitSize::number_bits`]), the bits of a fixed size, of a
/// `vle` those of its type and of a `quic-varint` those of its type and
/// sixty-two at most.
pub(crate) fn held_fields<'a>(
    codec: &'a ReadCodec,
    written: &[ElementId],
) -> Result<Vec<Held<'a>>, Refused> {
    let roles = crate::forge::imported_codec::codec_roles_of_document(
        &codec.model,
        &codec.imports,
        &codec.dir,
    );
    let derived = |id: ElementId| {
        written.contains(&id) || matches!(roles.role_of(&id), Some(Role::Derived(_)))
    };
    let mut held = Vec::new();
    for field in &codec.model.fields {
        if derived(ElementId::Field(field.id.clone())) {
            continue;
        }
        let flag_of = |flag: &str| ElementId::Flag {
            field: field.id.clone(),
            flag: flag.to_string(),
        };
        if !field.flags.iter().any(|flag| derived(flag_of(&flag.name))) {
            held.push(Held::Whole(field));
            continue;
        }
        let named = field.flags.iter().fold(0u64, |bits, flag| {
            bits | bits_mask(flag.width).checked_shl(flag.bit).unwrap_or(0)
        });
        // The bits a frame holds of the carrier's number, by the form of its
        // size: the validator admits flags on a number alone.
        let Some(whole) = field.bit_size.number_bits().map(bits_mask) else {
            return Err(Refused::Unsupported(format!(
                "the field '{}' of the codec '{}' carries flags in a size that is no number \
                 ({})",
                field.id,
                codec.model.name,
                field.bit_size.as_attr()
            )));
        };
        if named != whole {
            return Err(Refused::Unsupported(format!(
                "the field '{}' of the codec '{}' carries a flag the encoding derives beside \
                 bits no flag names, and a record holds the other bits of such a field by the \
                 flags that name them",
                field.id, codec.model.name
            )));
        }
        let parts = field
            .flags
            .iter()
            .filter_map(|flag| {
                let id = flag_of(&flag.name);
                if written.contains(&id) {
                    return None;
                }
                let sayers = match roles.determined(&codec.model, &id) {
                    None => Vec::new(),
                    Some(Determined::Always) => return None,
                    Some(Determined::WhileHeld(sayers)) => sayers,
                };
                Some(FlagPart {
                    id: part_id(&field.id, &flag.name),
                    bit: flag.bit,
                    width: flag.width,
                    sayers,
                })
            })
            .collect();
        held.push(Held::Parts {
            carrier: field,
            parts,
        });
    }
    Ok(held)
}

/// The field of a view that holds the flag `flag` of the carrier `carrier`:
/// `<carrier>_<flag>` in snake case.
fn part_id(carrier: &str, flag: &str) -> String {
    crate::letter_case::to_snake_case(format!("{carrier}_{flag}"))
}

/// Why the record `record` holds no field `field`, where it is the record view
/// of a codec, or the record of its catch-all arm, and the codec has an element
/// that would be the field were its value not known without it: the element,
/// and what it is derived from (docs/adr/0102, amendment of 2026-12-25). `None`
/// for every other name and every other record. The codec is read again by the
/// identity of the record, so this is for the words of a refusal.
pub fn left_out(record: &ScopedRecord, field: &str) -> Option<String> {
    let (document, made) = record.identity.split_once('#')?;
    let import = ForgeImport::written(ForgeKind::Codec, document, &record.name);
    let codec = read_import(Path::new(""), &import)?;
    if made == OTHER_ARM_RECORD {
        let variant = codec.model.variant.as_ref()?;
        let arm = &variant.default_arm.as_ref()?.body_alias;
        let body = read_codec(&codec.dir, &codec.imports, arm)?;
        let written = peek_written(variant, &body, &codec.model.name, arm).ok()?;
        return element_left_out(&body, &written, field);
    }
    let written: Vec<ElementId> = made
        .strip_prefix(MESSAGE_VIEW)?
        .split('-')
        .filter_map(|flag| flag.split_once('.'))
        .map(|(field, flag)| ElementId::Flag {
            field: field.to_string(),
            flag: flag.to_string(),
        })
        .collect();
    element_left_out(&codec, &written, field)
}

/// [`left_out`] of the codec `codec`, whose holder writes the flags `written`
/// of it.
fn element_left_out(codec: &ReadCodec, written: &[ElementId], field: &str) -> Option<String> {
    let roles = crate::forge::imported_codec::codec_roles_of_document(
        &codec.model,
        &codec.imports,
        &codec.dir,
    );
    let derived_from = |id: &ElementId| match roles.role_of(id) {
        Some(Role::Derived(by)) => Some(
            by.iter()
                .map(|derivation| derivation.declared_by())
                .collect::<Vec<_>>()
                .join(" and "),
        ),
        Some(Role::Presented) | None => None,
    };
    let name = &codec.model.name;
    codec.model.fields.iter().find_map(|held| {
        let whole = ElementId::Field(held.id.clone());
        if held.id == field {
            if let Some(from) = derived_from(&whole) {
                return Some(format!(
                    "the encoding derives the field '{field}' of the codec '{name}' from {from}"
                ));
            }
        }
        held.flags
            .iter()
            .filter(|flag| part_id(&held.id, &flag.name) == field)
            .find_map(|flag| {
                let id = ElementId::Flag {
                    field: held.id.clone(),
                    flag: flag.name.clone(),
                };
                if written.contains(&id) {
                    return Some(format!(
                        "the codec that holds a '{name}' writes its flag '{id}'"
                    ));
                }
                derived_from(&id).map(|from| {
                    format!(
                        "the encoding derives the flag '{id}' of the codec '{name}' from {from}"
                    )
                })
            })
    })
}

/// The flag of `entry`, the codec the chain `field` holds its entries by,
/// that the chain writes: the flag that ends it (`terminate-on="entry-flag"`),
/// set on every entry but the last, so a view of an entry holds none of it.
/// None for a field of any other kind.
pub(crate) fn chain_written(field: &CodecField, entry: &CodecModel) -> Vec<ElementId> {
    let BitSize::TlvChain {
        terminate_on: TlvTerminateStrategy::EntryFlag { flag_name },
        ..
    } = &field.bit_size
    else {
        return Vec::new();
    };
    entry
        .fields
        .iter()
        .find(|carrier| carrier.flags.iter().any(|flag| flag.name == *flag_name))
        .map(|carrier| ElementId::Flag {
            field: carrier.id.clone(),
            flag: flag_name.clone(),
        })
        .into_iter()
        .collect()
}

/// The flag of the first byte of `body`, the codec the arm `arm` of
/// `variant`, the variant of the codec `holder`, reads its body by, that the
/// variant reads its tag from when it reads the tag from that byte
/// (`<sce:peek-byte>`): the arm's, which the view of the body holds none of.
/// None for a variant of any other tag; refused by name where the body's
/// first byte holds no flag of the tag's bits.
pub(crate) fn peek_written(
    variant: &CodecVariant,
    body: &ReadCodec,
    holder: &str,
    arm: &str,
) -> Result<Vec<ElementId>, Refused> {
    let Some(peek) = &variant.peek_byte else {
        return Ok(Vec::new());
    };
    let tag = variant
        .tag_flag
        .as_deref()
        .and_then(|name| peek.flags.iter().find(|flag| flag.name == name));
    let held = tag.and_then(|tag| {
        let carrier = body
            .model
            .fields
            .first()
            .filter(|carrier| matches!(carrier.bit_size, BitSize::Fixed { bits: 8 }))?;
        carrier
            .flags
            .iter()
            .find(|flag| flag.bit == tag.bit && flag.width == tag.width)
            .map(|flag| ElementId::Flag {
                field: carrier.id.clone(),
                flag: flag.name.clone(),
            })
    });
    held.map(|id| vec![id]).ok_or_else(|| {
        Refused::Unsupported(format!(
            "the arm '{arm}' of the codec '{holder}' reads the tag from its body's first byte, \
             and the body '{}' declares no flag of the tag's bits there, which its view would \
             hold beside the arm",
            body.model.name
        ))
    })
}

/// The field the record of the catch-all arm of `variant`, the variant of
/// `codec`, holds the tag it read under, and its type: a whole field by its
/// id and type; a flag of a carrier or of the first byte (`<sce:peek-byte>`)
/// by its name in snake case, an unsigned integer of the narrowest width that
/// holds its bits (docs/adr/0102, amendment of 2026-12-22). A whole field
/// that leaves flags out of the tag (`tag-except`) is held by its id and
/// type too, the bits it leaves out clear: they are their holder's, a chain's
/// continuation flag or a field of the view, and the encode writes them from
/// there and refuses a tag that sets one. None for a tag the caller hands the
/// variant.
pub(crate) fn other_tag(codec: &CodecModel, variant: &CodecVariant) -> Option<(String, SceType)> {
    let part = |flag: &crate::forge::model::FlagDef| {
        (
            crate::letter_case::to_snake_case(flag.name.clone()),
            bits_type(flag.width),
        )
    };
    match (&variant.peek_byte, &variant.tag_flag) {
        (Some(peek), Some(flag)) => peek.flags.iter().find(|f| f.name == *flag).map(part),
        (Some(_), None) => None,
        (None, flag) => {
            let tag = variant.tag_field.as_deref()?;
            let carrier = codec.fields.iter().find(|field| field.id == tag)?;
            match flag {
                Some(flag) => carrier.flags.iter().find(|f| f.name == *flag).map(part),
                None => Some((carrier.id.clone(), carrier.sce_type.clone())),
            }
        }
    }
}

/// What the identity of a view of a codec whose holder writes the flags
/// `written` of it adds after what the view is: each flag, so a view without
/// them is told apart from the codec's own, and the part before `#` stays the
/// codec's document.
fn written_mark(written: &[ElementId]) -> String {
    written
        .iter()
        .filter_map(|id| match id {
            ElementId::Flag { field, flag } => Some(format!("-{field}.{flag}")),
            ElementId::Field(_) | ElementId::Variant => None,
        })
        .collect()
}

/// The fields of the record view of the CBOR codec `codec` (docs/adr/0102,
/// section 4.3): its entries by their ids, in declaration order, each of its
/// own type, read in the scope of the codec's imports.
fn cbor_fields(codec: &ReadCodec) -> ViewFields {
    let fields = codec
        .model
        .cbor_entries
        .iter()
        .map(|entry| (entry.id.clone(), entry.sce_type.clone()))
        .collect();
    (
        fields,
        crate::forge::import_source::type_scope(&codec.imports, &codec.dir),
    )
}

/// The refusal of the content-line entry `entry` of the codec `codec`, for
/// `why`.
fn line_refused(codec: &str, entry: &ContentLineEntry, why: &str) -> Refused {
    Refused::Unsupported(format!(
        "the entry '{}' of the codec '{codec}' {why}",
        entry.id
    ))
}

/// The type of one value of the content-line entry `entry` of the codec
/// `codec`, an enum it names added to `scope` from `types`: a text or byte
/// string bounded by its `sce:max-size`, or the scalar itself.
fn line_value(
    codec: &str,
    entry: &ContentLineEntry,
    types: &TypeScope,
    scope: &mut TypeScope,
) -> Result<ValueType, Refused> {
    let scalar = match &entry.sce_type {
        EntryType::Scalar(scalar) | EntryType::Optional { elem: scalar } => scalar,
    };
    let bounded = || {
        entry.max_size.map(Bound::of).ok_or_else(|| {
            line_refused(
                codec,
                entry,
                "is a text with no sce:max-size, and a text of the profile states its bound",
            )
        })
    };
    Ok(match scalar {
        SceType::String => ValueType::Text { max: bounded()? },
        SceType::Bytes => ValueType::Bytes { max: bounded()? },
        SceType::Enum(reference) => {
            let declared = types.enums.get(&reference.alias).ok_or_else(|| {
                Refused::Unread(format!(
                    "the entry '{}' of the codec '{codec}' is of the enum '{}', which could not \
                     be read",
                    entry.id, reference.alias
                ))
            })?;
            scope
                .enums
                .insert(reference.alias.clone(), declared.clone());
            ValueType::Scalar(scalar.clone())
        }
        other => ValueType::Scalar(other.clone()),
    })
}

/// The type of the content-line entry `entry` of the codec `codec` that is a
/// field of a record, one value of it, optional where the entry is
/// `optional<T>` ([`line_value`]).
fn line_entry_type(
    codec: &str,
    entry: &ContentLineEntry,
    types: &TypeScope,
    scope: &mut TypeScope,
) -> Result<ValueType, Refused> {
    let one = line_value(codec, entry, types, scope)?;
    Ok(match entry.sce_type {
        EntryType::Scalar(_) => one,
        EntryType::Optional { .. } => ValueType::Optional {
            elem: Box::new(one),
        },
    })
}

/// The narrowest unsigned integer that holds `most`.
fn narrowest_unsigned(most: i128) -> SceType {
    if most <= i128::from(u8::MAX) {
        SceType::Uint8
    } else if most <= i128::from(u16::MAX) {
        SceType::Uint16
    } else if most <= i128::from(u32::MAX) {
        SceType::Uint32
    } else {
        SceType::Uint64
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{message_view, read_codec, MessageView, Refused, Views, ARM_FIELD, OTHER_ARM};
    use crate::forge::error::{ForgeError, GenerateError};
    use crate::forge::model::{ForgeImport, ForgeKind, SceType};
    use crate::forge::value_type::ScopedRecord;

    /// The directory of the fixture a message type of each shape is read from.
    fn fixtures() -> PathBuf {
        Path::new(crate::PACKAGE_DIR).join("tests/fixtures/test_profile/codec_message")
    }

    /// The codecs of the forge conformance fixtures.
    fn resources() -> PathBuf {
        Path::new(crate::PACKAGE_DIR).join("../tests/forge/resources")
    }

    /// The record view of the codec `src` of `dir`, imported as `alias`.
    fn view(dir: &Path, src: &str, alias: &str) -> Result<MessageView, ForgeError> {
        message_view(dir, &ForgeImport::written(ForgeKind::Codec, src, alias))
    }

    /// Each field of `record` as `<id>: <type>`, the type as the grammar
    /// spells it.
    fn shape(record: &ScopedRecord) -> Vec<String> {
        record
            .fields
            .iter()
            .map(|(id, ty)| format!("{id}: {ty}"))
            .collect()
    }

    /// The detail of a refusal that is `generate/unsupported-feature`.
    fn unsupported(error: ForgeError) -> String {
        match error {
            ForgeError::Generate(generate) => match *generate {
                GenerateError::UnsupportedFeature { detail, .. } => detail,
                other => panic!("an unsupported feature, not {other:?}"),
            },
            other => panic!("an unsupported feature, not {other:?}"),
        }
    }

    /// docs/adr/0102, section 1.1, as amended 2026-12-21: a positional codec's
    /// record view holds a VLE integer as its integer, a field of an enum as a
    /// value of that enum, its variant as a union of its arms, each arm's
    /// body as its own record view, the catch-all arm as a record of the tag
    /// and the body, and a chain of entries as a list of the entry's view
    /// bounded by the chain's depth; the encoding's tag and length are none of
    /// its fields.
    #[test]
    fn a_binary_message_is_the_record_view_of_its_codec() {
        let message =
            view(&fixtures(), "codec_message_frame.scxml", "Frame").expect("the view is derived");
        assert_eq!(message.alias, "Frame");
        assert_eq!(message.record.name, "codec_message_frame");
        assert_eq!(message.schema.event_name, "codec_message_frame");
        assert_eq!(
            shape(&message.record),
            [
                "stamp: uint64",
                "mood: enum:Mood",
                "arm: union:codec_message_frame_arm"
            ]
        );
        let mood = &message.record.scope.enums["Mood"];
        assert_eq!(mood.name, "codec_message_mood");
        let arms = &message.record.scope.unions["codec_message_frame_arm"];
        assert_eq!(arms.tag, ARM_FIELD);
        let cases: Vec<(&str, i128, Option<&str>)> = arms
            .cases
            .iter()
            .map(|case| {
                (
                    case.variant.name.as_str(),
                    case.variant.value,
                    case.record.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            cases,
            [
                ("ping", 1, Some("codec_message_ping")),
                ("pong", 2, Some("codec_message_pong")),
                (OTHER_ARM, 3, Some("codec_message_frame_other")),
            ]
        );
        let tag = &arms.scope.enums[&arms.tag_enum];
        assert_eq!(tag.name, "codec_message_frame_arm_tag");
        assert_eq!(tag.underlying, SceType::Uint8);
        let ping = &arms.scope.records["codec_message_ping"];
        assert_eq!(
            shape(ping),
            [
                "serial: uint32",
                "options: list<record:codec_message_option>[4]"
            ]
        );
        assert_eq!(
            shape(&ping.scope.records["codec_message_option"]),
            ["code: uint8", "data: bytes[8]"]
        );
        assert_eq!(
            shape(&arms.scope.records["codec_message_pong"]),
            ["echo: uint16"]
        );
        assert_eq!(
            shape(&arms.scope.records["codec_message_frame_other"]),
            ["kind: uint8", "echo: uint16"]
        );
        let made: Vec<&str> = message
            .made
            .iter()
            .map(|(alias, ..)| alias.as_str())
            .collect();
        for record in [
            "codec_message_frame",
            "codec_message_ping",
            "codec_message_option",
            "codec_message_pong",
            "codec_message_frame_other",
        ] {
            assert!(made.contains(&record), "{record} is made: {made:?}");
        }
    }

    /// The link's reach is not widened: a link's row refuses the variant the
    /// message type holds, in the words it refused it in before.
    #[test]
    fn a_link_row_still_refuses_a_variant() {
        let codec = read_codec(
            &fixtures(),
            &[ForgeImport::written(
                ForgeKind::Codec,
                "codec_message_frame.scxml",
                "Frame",
            )],
            "Frame",
        )
        .expect("the codec is read");
        let refused = Views::default().view(&codec).map(|_| ());
        assert_eq!(
            refused,
            Err(Refused::Unsupported(
                "the codec 'codec_message_frame' is a variant, and a record view of a value \
                 that is one of its arms is no record of fields"
                    .to_string()
            ))
        );
    }

    /// docs/adr/0102, section 4.1: a repeated property with a parameter or a
    /// separator is a list of line records, the parameters first and the
    /// line's value last under the property's own id; a property cut at a
    /// separator a list of its values; an optional list holds none at least.
    #[test]
    fn a_content_line_message_holds_a_line_record_for_a_repeated_property() {
        let message = view(&resources(), "codec_content_line_records.scxml", "Records")
            .expect("the view is derived");
        assert_eq!(
            shape(&message.record),
            [
                "uid: string[24]",
                "attendee: list<record:codec_content_line_records_attendee_line>[3]",
                "exdate: list<record:codec_content_line_records_exdate_line>[3]",
                "categories: list<string[12]>[4]",
                "geo: list<string[16]>[2]",
            ]
        );
        let records = &message.record.scope.records;
        assert_eq!(
            shape(&records["codec_content_line_records_attendee_line"]),
            [
                "attendeeCn: optional<string[24]>",
                "attendeeRole: string[16]",
                "attendee: string[40]"
            ]
        );
        assert_eq!(
            shape(&records["codec_content_line_records_exdate_line"]),
            [
                "exdateTzid: optional<string[24]>",
                "exdate: list<string[20]>[1..3]"
            ]
        );
    }

    /// docs/adr/0102, section 4.3: a CBOR codec's record view is its entries,
    /// in declaration order, each of its own type.
    #[test]
    fn a_cbor_message_is_its_entries_each_of_its_own_type() {
        let message =
            view(&resources(), "codec_cbor_map.scxml", "Map").expect("the view is derived");
        let ids: Vec<&str> = message
            .record
            .fields
            .iter()
            .map(|(id, _)| id.as_str())
            .collect();
        assert_eq!(
            ids,
            ["source", "id", "pattern", "payload", "deadline", "urgent"]
        );
        assert_eq!(message.record.fields[0].1.to_string(), "string[64]");
        assert_eq!(message.record.fields[4].1.to_string(), "optional<uint64>");
    }

    /// docs/adr/0102, section 1.1: a codec whose value is not read from
    /// octets alone is no message type, refused naming its input.
    #[test]
    fn a_codec_that_takes_a_flag_input_or_its_tag_is_refused_by_name() {
        let input = unsupported(
            view(&resources(), "codec_some_arms_say.scxml", "Say").expect_err("refused"),
        );
        assert!(input.contains("takes the flag input 'N'"), "{input}");
        assert!(
            input.contains("<sce:import kind=\"codec\" as=\"Say\">"),
            "{input}"
        );
        let tag = unsupported(
            view(&resources(), "codec_source_leaf.scxml", "Leaf").expect_err("refused"),
        );
        assert!(tag.contains("takes the tag of its variant"), "{tag}");
    }

    /// docs/adr/0102, amendment of 2026-12-22: a carrier of a flag the
    /// encoding derives, or of a chain's continuation flag, is held by the
    /// flags it leaves, and one that holds a bit no flag names besides is
    /// refused by name, since no field of the view would hold that bit.
    #[test]
    fn a_carrier_of_a_derived_flag_with_bits_no_flag_names_is_refused_by_name() {
        let gated = unsupported(
            view(&resources(), "codec_chain_depth_gated.scxml", "Gated").expect_err("refused"),
        );
        assert!(
            gated.contains(
                "the field 'header' of the codec 'codec_chain_depth_gated' carries a flag the \
                 encoding derives beside bits no flag names"
            ),
            "{gated}"
        );
        let chain = unsupported(
            view(&resources(), "codec_chain_depth_plain.scxml", "Plain").expect_err("refused"),
        );
        assert!(
            chain.contains(
                "the field 'header' of the codec 'codec_chain_depth_entry' carries a flag the \
                 encoding derives beside bits no flag names"
            ),
            "{chain}"
        );
    }
}
