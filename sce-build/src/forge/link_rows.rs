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
//!
//! A frame, or a value of one, that raises no event is a refusal
//! (docs/adr/0111, D2). A link that names the event its refusals are posted as
//! (`<sce:refused event>`) hands the machine each one with the record
//! `sce:std/link/link_refusal.scxml`, and beside its fields the two the link itself
//! types: `path`, an enum of the link's own with a value for each codec that
//! can refuse ([`RefusalCodecs`]) and one for a frame no row holds for, and
//! `header`, the framer's record view where the framer read it.
//!
//! A link that signals its backpressure (`<sce:backpressure event>`, under the
//! policy `signal-event`) tells the machine of the events of an instance's
//! rows its inbox had no room for by the event it names, with the record
//! `sce:std/link/backpressure.scxml` and, before its fields, the handle of the
//! instance as `link`.
//!
//! A link that names its listeners (`<sce:listeners>`, docs/adr/0111, D1, as
//! amended 2026-12-08) posts the event `<sce:opened>` names with the fields of
//! `sce:std/link/opened.scxml` and, after them, `listener`: the one the
//! instance came in on, a value of an enum of the link's own with a variant
//! for each name ([`listener_enum`]). The record of each of its rows, of its
//! refusals and of its signal holds the same `listener` after the handle, the
//! one the machine's table keeps for the instance (amendment of 2026-12-14),
//! optional where the machine dials the link too ([`RowListener`]).

use std::path::{Path, PathBuf};

use crate::forge::codec_roles::{self, ElementId, Role};
use crate::forge::error::{ForgeError, GenerateError, ImportError, Located, ValidationError};
use crate::forge::model::{
    BitSize, BufferPoolModel, CachePolicy, CodecEncoding, CodecField, CodecModel, EnumModel,
    EnumRef, EnumVariant, EventSchemaModel, FlagInput, ForgeDocument, ForgeImport, ForgeKind,
    LinkInboundEvent, LinkModel, LinkRowInput, PoolSharing, SceType,
};
use crate::forge::value_type::{Bound, ScopedRecord, TypeScope, ValueType};
use crate::model::{
    LinkSendRow, LinkSendSide, LinkSendValue, SCXMLModel, LINK_BACKPRESSURE_SRC, LINK_OPENED_SRC,
    LINK_REFUSAL_SRC, SLOT_INDEX_SRC,
};

/// The field of a row's event data that holds the handle of the instance the
/// event came from.
pub const LINK_FIELD: &str = "link";

/// The field of a row's event data that holds the framer's record view, where
/// the row's value is not the framer's own; and the field of a refusal's that
/// holds it where the framer read it.
pub const HEADER_FIELD: &str = "header";

/// The field of a refusal's event data that holds where the frame was refused
/// (docs/adr/0111, D2), a value of the link's own enum ([`refusal_path_enum`]).
pub const PATH_FIELD: &str = "path";

/// The field of a refusal's event data that holds why, a value of
/// `sce:std/link/refusal_reason.scxml`.
pub const REASON_FIELD: &str = "reason";

/// The field of a refusal's event data that holds how many bytes of the frame
/// were read when it was refused.
pub const OFFSET_FIELD: &str = "offset";

/// The field of a refusal's event data that says the instance is closed for
/// it.
pub const CLOSES_FIELD: &str = "closes";

/// The field of a refusal's event data that holds how many later refusals of
/// the instance the latch counted into it while it was held for a full inbox
/// (docs/adr/0111, D2, "A refusal is never lost").
pub const UNTOLD_FIELD: &str = "untold";

/// The field of the data of the event a link signals its backpressure by that
/// holds how many events of the instance's rows the inbox had no room for
/// (docs/adr/0111, D2), a field of `sce:std/link/backpressure.scxml`.
pub const LOST_FIELD: &str = "lost";

/// The field of the data of the event a link that names its listeners posts
/// for an instance its host accepted (docs/adr/0111, D1, as amended
/// 2026-12-08) that holds the listener the instance came in on, a value of the
/// link's own enum ([`listener_enum`]). The record of each row, refusal and
/// signal of such a link holds it too, after the handle ([`RowListener`]).
pub const LISTENER_FIELD: &str = "listener";

/// The most listeners a link names: a listener is a value of a `uint8`.
pub const LISTENERS_MAX: usize = 256;

/// The variant of a link's refusal path that names a frame no row's `when`
/// holds for, spelled as the standard library spells a variant.
pub const NO_ROW_VARIANT: &str = "noRow";

/// The spelling a Rust link gives the path of a frame no row's `when` holds
/// for, which no codec's path may take.
pub const NO_ROW_PATH: &str = "NoRow";

/// The variant of `sce:std/link/refusal_reason.scxml` for a frame whose
/// header states a length past the slot the instance reads into.
pub const REASON_OVERSIZE: &str = "oversize";

/// The variant of `sce:std/link/refusal_reason.scxml` for a frame no row's
/// `when` holds for.
pub const REASON_UNMATCHED: &str = "unmatched";

/// The variant of `sce:std/link/refusal_reason.scxml` for a codec's refusal
/// outside the vocabulary a decode answers
/// ([`crate::forge::codec_failure::CodecFailure`]).
pub const REASON_OTHER: &str = "other";

/// The codecs a refusal of a link names (docs/adr/0111, D2), each by the alias
/// the link imports it under: the framer first, then each codec a row decodes
/// by, in the order the rows first name them. Both readers of a link name a
/// refusal's place from it: the link's generation, whose path has a value for
/// each, and a machine that imports the link, whose own enum has the same
/// values in the same order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusalCodecs {
    aliases: Vec<String>,
}

impl RefusalCodecs {
    /// Those of a link whose framer is imported as `framer`, before a row is
    /// read.
    pub fn of_framer(framer: &str) -> Self {
        Self {
            aliases: vec![framer.to_string()],
        }
    }

    /// Note `alias`, the codec a row decodes by: true where no refusal names
    /// it yet, the framer among those that do.
    pub fn name(&mut self, alias: &str) -> bool {
        if self.aliases.iter().any(|named| named == alias) {
            return false;
        }
        self.aliases.push(alias.to_string());
        true
    }

    /// Those of `link`, every row read.
    pub fn of(link: &LinkModel) -> Self {
        let mut codecs = Self::of_framer(&link.framer);
        for alias in link.inbound.iter().filter_map(|row| row.decode.as_deref()) {
            codecs.name(alias);
        }
        codecs
    }

    /// The aliases, the framer's first.
    pub fn into_aliases(self) -> Vec<String> {
        self.aliases
    }
}

/// How the backends a coupling is written for, Rust and C11, spell the variant
/// `variant` of an enum of a link's own, each as it declares a variant
/// ([`crate::forge::enum_naming::variant_ident`]).
fn spelled(variant: &str) -> [String; 2] {
    use crate::generator::Language;
    [Language::Rust, Language::C11]
        .map(|lang| crate::forge::enum_naming::variant_ident(lang, "", variant))
}

/// Whether one of the backends spells two variants alike ([`spelled`]).
fn alike(a: &[String; 2], b: &[String; 2]) -> bool {
    a.iter().zip(b).any(|(a, b)| a == b)
}

/// Hold `codecs`, the codecs a refusal of a link names ([`RefusalCodecs`]), to
/// the enum its path is a value of ([`refusal_path_enum`]): no codec is
/// imported under a name a machine spells as it spells a frame no row holds
/// for, no two under names it spells alike, and the enum, a `uint8`, has a
/// value for each of them and for that frame. A machine spells a variant as
/// the backend that writes it does
/// ([`crate::forge::enum_naming::variant_ident`]), and a coupling is written
/// for Rust and for C11. The refusal is the clause a reader places after the
/// link it names.
pub fn judge_refusal_codecs(codecs: &[String]) -> Result<(), String> {
    let no_row = spelled(NO_ROW_VARIANT);
    let mut named: Vec<(&str, [String; 2])> = Vec::with_capacity(codecs.len());
    for codec in codecs {
        let names = spelled(codec);
        if alike(&names, &no_row) {
            return Err(format!(
                "a codec it imports as '{codec}' would name the path of a refusal as a frame no \
                 row holds for is named ('{NO_ROW_VARIANT}')"
            ));
        }
        if let Some((other, _)) = named.iter().find(|(_, given)| alike(given, &names)) {
            return Err(format!(
                "the codecs it imports as '{other}' and '{codec}' would name one path of a \
                 refusal, which generated code spells alike"
            ));
        }
        named.push((codec.as_str(), names));
    }
    if codecs.len() > usize::from(u8::MAX) {
        return Err(format!(
            "its refusals name {} codecs, and the path of a refusal, a uint8, holds {} and a \
             frame no row holds for",
            codecs.len(),
            u8::MAX
        ));
    }
    Ok(())
}

/// The alias a machine holds the enum of the refusal paths of the link it
/// imports as `link` under, which its text names a path by:
/// `<Link>RefusalPath`.
pub fn refusal_path_alias(link: &str) -> String {
    format!(
        "{}RefusalPath",
        crate::filters::to_pascal_case(link.to_string())
    )
}

/// The enum of the refusal paths of the link document named `link`, whose
/// refusals name `codecs` ([`RefusalCodecs`]): a variant named after each
/// codec's alias, numbered from 0 in their order, and [`NO_ROW_VARIANT`] last,
/// the numbers a C11 link gives its own.
///
/// It is named `refusal_path_of_<link>`, the link's name last: a C11 machine
/// declares each enum it holds by the enum's name, in the one scope C has, and
/// includes the header of the link, whose own path is `<link>_refusal_path_t`
/// with an enumerator `<LINK>_REFUSAL_PATH_<CODEC>` for each codec. An enum
/// named `<link>_refusal_path` would declare those enumerators a second time.
pub fn refusal_path_enum(link: &str, codecs: &[String]) -> EnumModel {
    own_enum(
        format!(
            "refusal_path_of_{}",
            crate::filters::to_snake_case(link.to_string())
        ),
        codecs
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(NO_ROW_VARIANT)),
    )
}

/// An enum of a link's own, as a machine that imports the link holds it:
/// `name`, a `uint8` with a variant for each of `variants`, numbered from 0 in
/// their order, and no value past them.
fn own_enum<'v>(name: String, variants: impl Iterator<Item = &'v str>) -> EnumModel {
    EnumModel {
        name,
        underlying_type: SceType::Uint8,
        variants: variants
            .zip(0i128..)
            .map(|(name, value)| EnumVariant {
                name: name.to_string(),
                value,
                value_text: value.to_string(),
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

/// Why the names a link gives its listeners are no enum a machine holds
/// ([`judge_listeners`]). `at` is the position of the name it is said of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListenersRefused {
    /// `<sce:listeners>` names none.
    Empty,
    /// The name is none a statechart's expression writes as a variant and a
    /// deployment as a key ([`is_listener_name`]).
    NotAName { at: usize },
    /// The name is given twice.
    Twice { at: usize },
    /// Generated code spells the name as it spells the one at `first`.
    Alike { first: usize, at: usize },
    /// More names than a listener, a `uint8`, has values ([`LISTENERS_MAX`]).
    TooMany,
}

/// Whether `name` is one a link gives a listener: an ASCII letter, then
/// letters, digits and underscores. A statechart's expression writes it as a
/// variant of the link's enum, a deployment as the key of its endpoint, and
/// each backend spells a variant of its own from it.
pub fn is_listener_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Hold `names`, the names a link gives its listeners in the order it declares
/// them (docs/adr/0111, D1, as amended 2026-12-08), to the enum a listener is
/// a value of ([`listener_enum`]): there is one at least, each is a name
/// ([`is_listener_name`]) given once, no two are spelled alike by a backend a
/// coupling is written for ([`spelled`]), and the enum, a `uint8`, has a value
/// for each. The first name that breaks a rule is the one refused.
pub fn judge_listeners(names: &[String]) -> Result<(), ListenersRefused> {
    if names.is_empty() {
        return Err(ListenersRefused::Empty);
    }
    let mut named: Vec<[String; 2]> = Vec::with_capacity(names.len());
    for (at, name) in names.iter().enumerate() {
        if !is_listener_name(name) {
            return Err(ListenersRefused::NotAName { at });
        }
        if names[..at].contains(name) {
            return Err(ListenersRefused::Twice { at });
        }
        let spelling = spelled(name);
        if let Some(first) = named.iter().position(|given| alike(given, &spelling)) {
            return Err(ListenersRefused::Alike { first, at });
        }
        named.push(spelling);
    }
    if names.len() > LISTENERS_MAX {
        return Err(ListenersRefused::TooMany);
    }
    Ok(())
}

/// The alias a machine holds the enum of the listeners of the link it imports
/// as `link` under, which its text names a listener by: `<Link>Listener`.
pub fn listener_alias(link: &str) -> String {
    format!(
        "{}Listener",
        crate::filters::to_pascal_case(link.to_string())
    )
}

/// The enum of the listeners of the link document named `link`, which names
/// them `names`: a variant for each, numbered from 0 in the order the link
/// declares them, which is the number the host's accept names one by.
///
/// It is named `listener_of_<link>`, the link's name last, as the enum of a
/// refusal's path is ([`refusal_path_enum`]): a C11 machine declares each enum
/// it holds by the enum's name, in the one scope C has.
pub fn listener_enum(link: &str, names: &[String]) -> EnumModel {
    own_enum(
        format!(
            "listener_of_{}",
            crate::filters::to_snake_case(link.to_string())
        ),
        names.iter().map(String::as_str),
    )
}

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

/// One link kind as [`type_rows`] types it: the kind's position, and what the
/// link makes of its rows and its refusals.
type TypedKind = (usize, LinkRows);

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

/// The buffer pool `alias` names among `imports`, which resolve against
/// `dir`, read; `None` where no buffer-pool import has the alias or its
/// document cannot be read as a buffer pool.
fn read_pool(dir: &Path, imports: &[ForgeImport], alias: &str) -> Option<BufferPoolModel> {
    let import = imports
        .iter()
        .find(|import| import.alias == alias && import.kind == ForgeKind::BufferPool)?;
    let parsed = crate::forge::import_source::imported(dir, import)
        .ok()?
        .parsed?;
    match parsed.document {
        ForgeDocument::BufferPool(pool) => Some(pool),
        _ => None,
    }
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
            // A codec declares each field's type and wire and no mark.
            &crate::forge::sensitivity::FieldMarks::new(),
            scope,
        );
        let scoped = record.2.clone();
        self.made.push(record);
        Ok((alias, scoped))
    }
}

/// Whether a refusal of `link` says the instance closes for it (docs/adr/0111,
/// D2, and the amendment of 2026-12-07): the link frames a stream by its
/// framer's header and a header can be refused, which loses where the
/// stream's frames start
/// ([`crate::forge::link_framing::FrameLength::loses_boundary`]). The refusal
/// of any other link has no such member in either target, nothing of it
/// closing its instance. `dir` is the directory the link's imports,
/// `imports`, resolve against.
///
/// The framer is read as the link's own generation reads it
/// ([`crate::forge::link_framing::judge_link`]), so a machine that imports the
/// link reads of a refusal what the link's type holds. A framer the link's
/// own check refuses states no frame, and nothing is read of it here.
pub fn refusal_closes(link: &LinkModel, dir: &Path, imports: &[ForgeImport]) -> bool {
    let Some(length) = &link.framer_length else {
        return false;
    };
    let Some(framer) = read_codec(dir, imports, &link.framer) else {
        return false;
    };
    let open = crate::forge::link_framing::open_enums(&framer.imports, &framer.dir);
    crate::forge::link_framing::frame_length(&framer.model, length, &open)
        .is_ok_and(|frame| frame.loses_boundary())
}

/// What a machine that imports `link` reads of its transmit side, to send over
/// it (`<send type="sce:link">`, docs/adr/0111, D3): whether the link batches,
/// whether it lends from a transmit pool, and each `<sce:outbound>` row with
/// the value a statechart says of it ([`sent_value`]). `dir` is the directory
/// the link's imports, `imports`, resolve against.
///
/// A row whose value a statechart cannot say is no refusal of the link or of
/// its import: the link's host sends it. It is kept with why, and a send that
/// names it is refused in those words.
pub fn send_side(link: &LinkModel, dir: &Path, imports: &[ForgeImport]) -> LinkSendSide {
    LinkSendSide {
        staged: link.tx.stages.is_some(),
        pooled: link.tx_pool.is_some(),
        rows: link
            .outbound
            .iter()
            .map(|row| LinkSendRow {
                event: row.event.clone(),
                value: sent_value(dir, imports, &row.encode),
            })
            .collect(),
    }
}

/// The value the codec `alias` names among `imports`, which resolve against
/// `dir`, encodes, as a statechart says one: the fields of its record view
/// ([`Views::fields`]), where the value says every field the codec declares
/// and each is a number or a truth value, which a `<param>` of a send gives.
/// Why a statechart says none, otherwise: a codec that takes a flag input from
/// its caller, since a send hands its encode the value alone; one a field of
/// which the encoding derives; and one that holds a text, a byte string, a
/// list, a record or a value that may be absent, which no `<param>` gives
/// yet.
fn sent_value(dir: &Path, imports: &[ForgeImport], alias: &str) -> Result<LinkSendValue, String> {
    let codec = read_codec(dir, imports, alias).ok_or_else(|| {
        format!(
            "the codec '{alias}' its <sce:outbound encode> names is not an import the link \
             reads"
        )
    })?;
    let name = &codec.model.name;
    if let Some(input) = codec.model.flag_inputs.first() {
        return Err(format!(
            "the codec '{name}' takes the flag input '{}' from its caller, and a send hands its \
             encode the value alone",
            input.name
        ));
    }
    let (fields, _) = Views::default()
        .fields(&codec)
        .map_err(|untyped| match untyped {
            Untyped::Link(why) | Untyped::Unsupported(why) => why,
            Untyped::Taken { what, id } => format!("'{id}' is taken as the {what}"),
            Untyped::Twice { event, schema } => {
                format!("the event {event} is typed by the schema '{schema}' too")
            }
        })?;
    if fields.len() != codec.model.fields.len() {
        return Err(format!(
            "the codec '{name}' holds a field its encoding derives, and a send says every field \
             of the value it hands the codec"
        ));
    }
    let mut said = Vec::with_capacity(fields.len());
    for (id, ty) in fields {
        match ty {
            ValueType::Scalar(scalar)
                if !matches!(scalar, SceType::String | SceType::Bytes | SceType::Enum(_)) =>
            {
                said.push((id, scalar));
            }
            _ => {
                return Err(format!(
                    "the field '{id}' of the codec '{name}' is no number and no truth value, and \
                     a <param> of a send gives one or the other"
                ))
            }
        }
    }
    if said.is_empty() {
        return Err(format!(
            "the codec '{name}' holds no field a value says, and a send says one at least"
        ));
    }
    Ok(LinkSendValue {
        codec: name.clone(),
        fields: said,
    })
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
    /// The events of `events` whose value a C11 link hands on as the value
    /// that borrows its byte string ([`c11_value_is_lent`]).
    lent: Vec<String>,
    /// The name the document of the pool the link's instances gather their
    /// frames in gives itself, where the link is pumped over one
    /// ([`gathers_in`]).
    frames_pool: Option<String>,
    /// Whether that pool is `shared` (`<sce:sharing>`): a context other than
    /// the holder of the drive moves its slots too.
    frames_shared: bool,
    /// The name the document of the link's framer gives itself, where the link
    /// declares rows.
    framer: String,
    /// What the link's refusals are posted as, where it declares
    /// `<sce:refused>`.
    refusal: Option<LinkRefusal>,
    /// The event the link signals its backpressure by, where it declares
    /// `<sce:backpressure event>`, with the record it carries
    /// ([`link_signal`]).
    signal: Option<(String, Derived)>,
    /// What the host's open of an instance posts, where the link names its
    /// listeners ([`link_opened`]).
    opened: Option<LinkOpened>,
    /// The alias the machine holds the enum of the link's listeners under
    /// ([`listener_alias`]), with the enum, where the link names its
    /// listeners.
    listener: Option<(String, EnumModel)>,
}

/// The listener the records of a link that names its listeners carry after
/// the handle of the instance (docs/adr/0111, amendment of 2026-12-14): the
/// record of each of its rows, of its refusals and of its signal, as the
/// record of an open does ([`link_opened`]). Its value is the one the
/// machine's table keeps for the instance, and the enum is the link's own,
/// held under `alias`. It is optional where the machine dials the link as
/// well, since an instance it dialed came in on no listener.
struct RowListener {
    alias: String,
    listeners: EnumModel,
    optional: bool,
}

impl RowListener {
    /// The listener of `link`, imported as `alias`, where it names its
    /// listeners; `dialed` says the machine dials it too.
    fn of(link: &LinkModel, alias: &str, dialed: bool) -> Option<Self> {
        (!link.instances.listeners.is_empty()).then(|| Self {
            alias: listener_alias(alias),
            listeners: listener_enum(&link.name, &link.instances.listeners),
            optional: dialed,
        })
    }

    /// The listener's value, a value of the enum.
    fn value(&self) -> ValueType {
        ValueType::Scalar(SceType::Enum(EnumRef {
            alias: self.alias.clone(),
        }))
    }

    /// The field of a row's, a refusal's or a signal's record that holds it.
    fn field(&self) -> (String, ValueType) {
        let value = self.value();
        let ty = if self.optional {
            ValueType::Optional {
                elem: Box::new(value),
            }
        } else {
            value
        };
        (LISTENER_FIELD.to_string(), ty)
    }

    /// Name the enum in `scope`, the type scope of a record that holds it.
    fn name_in(&self, scope: &mut TypeScope) {
        scope.enums.insert(
            self.alias.clone(),
            crate::forge::import_source::scoped_enum(&self.listeners),
        );
    }

    /// The refusal of `fields`, the fields of the standard record `src` the
    /// event `event` carries, where one of them is named as the listener is.
    fn taken_in(
        &self,
        event: &str,
        src: &str,
        fields: &[(String, ValueType)],
    ) -> Result<(), Untyped> {
        if fields.iter().any(|(id, _)| id == LISTENER_FIELD) {
            return Err(Untyped::Taken {
                what: format!(
                    "field of the data of the event {event}, which holds the listener the \
                     instance came in on as '{LISTENER_FIELD}', of the record {src}"
                ),
                id: LISTENER_FIELD.to_string(),
            });
        }
        Ok(())
    }
}

/// The open of an instance of a link that names its listeners, as the data of
/// the event `<sce:opened>` names holds it (docs/adr/0111, D1, as amended
/// 2026-12-08).
struct LinkOpened {
    /// The event the open is posted as.
    event: String,
    /// The record the event carries: the fields of
    /// `sce:std/link/opened.scxml` and the listener the instance came in on.
    record: Derived,
}

/// The refusals of a link a machine imports, as its event's data holds them
/// (docs/adr/0111, D2).
struct LinkRefusal {
    /// The event each is posted as.
    event: String,
    /// The record the event carries: the fields of
    /// `sce:std/link/link_refusal.scxml`, the link's path and, where the framer
    /// says a field, its record view as an optional `header`.
    record: Derived,
    /// The codecs a refusal names ([`RefusalCodecs`]).
    codecs: Vec<String>,
    /// The alias the machine holds the enum of the path under
    /// ([`refusal_path_alias`]), with the enum.
    path: (String, EnumModel),
}

/// Whether a C11 link hands the value of its event `event` on as the value
/// that borrows its byte string (docs/adr/0111, amendment of 2026-12-08, "a
/// C11 decode lends the byte string it reads"): every row of the event decodes
/// its value by a codec whose C11 decode lends one, which `lends` answers of
/// the alias the link imports the codec under
/// ([`crate::forge::model::CodecModel::c11_lent_bytes`]).
///
/// The rows of one event carry one type, and the framer's own value is not
/// lent, so an event one of whose rows carries the framer's value is handed on
/// as the value that owns its bytes by every row, whatever codec another of
/// its rows decodes by. An entry of a list is of a codec read by a moving
/// cursor, which lends nothing.
///
/// The link's generation and the coupling of a machine that imports the link
/// both read it here, so the member a link declares for an event and the
/// member a machine reads are of one type.
pub(crate) fn c11_value_is_lent(
    link: &LinkModel,
    event: &str,
    lends: impl Fn(&str) -> bool,
) -> bool {
    let mut rows = link
        .inbound
        .iter()
        .filter(|row| row.event == event)
        .peekable();
    rows.peek().is_some()
        && rows.all(|row| row.each.is_none() && row.decode.as_deref().is_some_and(&lends))
}

/// The pool the instances of `link` gather their frames in (docs/adr/0111,
/// amendment of 2026-12-08, "a link with an rx-pool lends its frame's slot to
/// the events it posts"): the alias its `<sce:rx-pool ref>` names, where the
/// link declares a row to hand a frame to, imports the pool as a buffer pool,
/// and a call may fill that pool's slots. `policy` answers the cache policy of
/// the buffer pool the link imports under an alias, and none for an alias it
/// imports no buffer pool under.
///
/// None for a link that injects nothing, which gathers no frame; for a pool
/// the link does not import, whose cache policy it cannot read; and for a pool
/// that maintains a cache: `rx_complete` invalidates the lines of such a slot,
/// which loses what a call wrote, so its slots are a bus master's to fill.
///
/// The link's generation, which writes the pump over the pool by it, and a
/// machine that imports the link, whose posted event holds the slot that pump
/// hands it, both read it here.
pub(crate) fn gathers_in(
    link: &LinkModel,
    policy: impl Fn(&str) -> Option<CachePolicy>,
) -> Option<&str> {
    if link.inbound.is_empty() {
        return None;
    }
    let pool = link.rx_pool.as_deref()?;
    (policy(pool)? != CachePolicy::Maintain).then_some(pool)
}

/// What a machine's own imports give the typing of a link it imports: the
/// record a handle is, under the alias it holds it by, and the records
/// `sce:std/link/opened.scxml`, `sce:std/link/link_refusal.scxml` and
/// `sce:std/link/backpressure.scxml`, each where it imports it.
struct Standard<'m> {
    slot: &'m str,
    slot_scoped: &'m ScopedRecord,
    opened: Option<&'m ScopedRecord>,
    refusal: Option<&'m ScopedRecord>,
    backpressure: Option<&'m ScopedRecord>,
}

/// Read the rows of `link`, the document of the import `alias` read from
/// `dir` against `imports`, into the records their events carry (docs/adr/0111,
/// D1), and its refusals and the signal of its backpressure into theirs (D2),
/// each view of a codec made in `views`; and, where the link names its
/// listeners, the open of an instance into its own ([`link_opened`]), whether
/// the link declares a row or none, and the listener into the record of each
/// row, refusal and signal ([`RowListener`]), optional where `dialed` says the
/// machine dials the link too. `standard` holds the records the machine's own
/// imports give.
fn link_rows(
    link: &LinkModel,
    alias: &str,
    dialed: bool,
    dir: &Path,
    imports: &[ForgeImport],
    standard: &Standard<'_>,
    views: &mut Views,
) -> Result<LinkRows, Untyped> {
    let (slot, slot_scoped) = (standard.slot, standard.slot_scoped);
    let mut out = LinkRows {
        rows: Vec::new(),
        events: Vec::new(),
        lent: Vec::new(),
        frames_pool: None,
        frames_shared: false,
        framer: String::new(),
        refusal: None,
        signal: None,
        opened: None,
        listener: None,
    };
    let listener = RowListener::of(link, alias, dialed);
    out.listener = listener
        .as_ref()
        .map(|held| (held.alias.clone(), held.listeners.clone()));
    let listened = link.instances.opened.as_deref().zip(listener.as_ref());
    if let Some((event, held)) = listened {
        out.opened = Some(link_opened(link, event, held, standard)?);
    }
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
    // docs/adr/0111, amendment of 2026-12-08: the pool the link is pumped
    // over, read once and held to the rule the link's own generation reads.
    let frames = link
        .rx_pool
        .as_deref()
        .and_then(|alias| read_pool(dir, imports, alias))
        .filter(|pool| gathers_in(link, |_| Some(pool.cache_policy)).is_some());
    out.frames_shared = frames
        .as_ref()
        .is_some_and(|pool| pool.sharing == PoolSharing::Shared);
    out.frames_pool = frames.map(|pool| pool.name);
    let mut values: Vec<(String, RowValue)> = Vec::new();
    // docs/adr/0111, amendment of 2026-12-08: the codecs a row decodes by whose
    // C11 decode lends a byte string, each by the alias the link imports it
    // under.
    let mut lending: Vec<&str> = Vec::new();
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
        if let (Some(named), Some(read)) = (row.decode.as_deref(), decoded.as_ref()) {
            if read.model.c11_lent_bytes().is_some() && !lending.contains(&named) {
                lending.push(named);
            }
        }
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
        if let Some(held) = &listener {
            fields.push(held.field());
            held.name_in(&mut scope);
        }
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
            if listener.is_some() && id == LISTENER_FIELD {
                return Err(Untyped::Taken {
                    what: format!(
                        "field of the data of the event {event}, which holds the listener the \
                         instance came in on as '{LISTENER_FIELD}', of the codec '{}'",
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
            // The fields of a row are the build's own and a codec's, which
            // declare no mark.
            &crate::forge::sensitivity::FieldMarks::new(),
            scope,
        );
        if c11_value_is_lent(link, &event, |codec| lending.contains(&codec)) {
            out.lent.push(event.clone());
        }
        out.events.push(event.clone());
        out.rows.push((event, record));
    }
    if let Some(event) = &link.instances.refused {
        out.refusal = Some(link_refusal(
            link,
            alias,
            event,
            listener.as_ref(),
            standard,
            &framer,
            views,
        )?);
    }
    if let Some(event) = &link.instances.backpressure_event {
        out.signal = Some((
            event.clone(),
            link_signal(link, event, listener.as_ref(), standard)?,
        ));
    }
    Ok(out)
}

/// The open of an instance of `link`, imported as `alias` and posted as
/// `event`, as a machine holds it where the link names its listeners
/// (docs/adr/0111, D1, as amended 2026-12-08): the fields of the record
/// `sce:std/link/opened.scxml`, the handle of the instance among them, and
/// after them the listener the instance came in on, a value of the link's own
/// enum. A dial's completion carries the standard record alone, so an instance
/// the machine dialed names no listener by its type.
fn link_opened(
    link: &LinkModel,
    event: &str,
    listener: &RowListener,
    standard: &Standard<'_>,
) -> Result<LinkOpened, Untyped> {
    let opened = standard.opened.ok_or_else(|| {
        Untyped::Link(format!(
            "it names its listeners, and the record {LINK_OPENED_SRC} the event {event} carries \
             could not be read"
        ))
    })?;
    listener.taken_in(event, LINK_OPENED_SRC, &opened.fields)?;
    let mut scope = opened.scope.clone();
    listener.name_in(&mut scope);
    let mut fields = opened.fields.clone();
    // An open is the host's accept of an instance, so it names a listener
    // whether or not the machine dials the link too.
    fields.push((LISTENER_FIELD.to_string(), listener.value()));
    let record_alias = row_alias(event);
    let record = crate::forge::seam_call::record(
        &record_alias,
        crate::filters::to_snake_case(record_alias.clone()),
        event.to_string(),
        format!("sce:link-opened#{}#{event}", link.name),
        fields,
        // The standard record of an open declares no mark, and the field
        // beside its own is the build's.
        &crate::forge::sensitivity::FieldMarks::new(),
        scope,
    );
    Ok(LinkOpened {
        event: event.to_string(),
        record,
    })
}

/// The record of the event `event` the link `link` signals its backpressure
/// by, as a machine holds it (docs/adr/0111, D2): the handle of the instance,
/// as a row's record holds it, the listener the instance came in on where the
/// link names its listeners ([`RowListener`]), and the fields of the record
/// `sce:std/link/backpressure.scxml`, how many events were lost among them.
fn link_signal(
    link: &LinkModel,
    event: &str,
    listener: Option<&RowListener>,
    standard: &Standard<'_>,
) -> Result<Derived, Untyped> {
    let (slot, slot_scoped) = (standard.slot, standard.slot_scoped);
    let backpressure = standard.backpressure.ok_or_else(|| {
        Untyped::Link(format!(
            "it signals its backpressure by {event}, and the record {LINK_BACKPRESSURE_SRC} the \
             event carries could not be read"
        ))
    })?;
    if backpressure.fields.iter().any(|(id, _)| id == LINK_FIELD) {
        return Err(Untyped::Taken {
            what: format!(
                "field of the data of the event {event}, which holds the instance's handle as \
                 '{LINK_FIELD}', of the record {LINK_BACKPRESSURE_SRC}"
            ),
            id: LINK_FIELD.to_string(),
        });
    }
    let mut scope = backpressure.scope.clone();
    scope.records.insert(slot.to_string(), slot_scoped.clone());
    let mut fields = vec![(
        LINK_FIELD.to_string(),
        ValueType::Record {
            alias: slot.to_string(),
        },
    )];
    if let Some(held) = listener {
        held.taken_in(event, LINK_BACKPRESSURE_SRC, &backpressure.fields)?;
        fields.push(held.field());
        held.name_in(&mut scope);
    }
    fields.extend(backpressure.fields.iter().cloned());
    let record_alias = row_alias(event);
    Ok(crate::forge::seam_call::record(
        &record_alias,
        crate::filters::to_snake_case(record_alias.clone()),
        event.to_string(),
        format!("sce:link-backpressure#{}#{event}", link.name),
        fields,
        // The standard record of a signal declares no mark, and the handle
        // beside its fields is the build's.
        &crate::forge::sensitivity::FieldMarks::new(),
        scope,
    ))
}

/// The refusals of `link`, imported as `alias` and posted as `event`, as a
/// machine holds them (docs/adr/0111, D2): the handle of the instance, as a
/// row's record holds it, the listener the instance came in on where the link
/// names its listeners ([`RowListener`]), the link's own `path`, the fields of
/// the record `sce:std/link/link_refusal.scxml` and, where the framer says a
/// field, the framer's record view as an optional `header`.
fn link_refusal(
    link: &LinkModel,
    alias: &str,
    event: &str,
    listener: Option<&RowListener>,
    standard: &Standard<'_>,
    framer: &ReadCodec,
    views: &mut Views,
) -> Result<LinkRefusal, Untyped> {
    let (slot, slot_scoped) = (standard.slot, standard.slot_scoped);
    let refusal = standard.refusal.ok_or_else(|| {
        Untyped::Link(format!(
            "it posts its refusals as {event}, and the record {LINK_REFUSAL_SRC} they carry could \
             not be read"
        ))
    })?;
    let codecs = RefusalCodecs::of(link).into_aliases();
    judge_refusal_codecs(&codecs).map_err(Untyped::Link)?;
    let path_alias = refusal_path_alias(alias);
    let path = refusal_path_enum(&link.name, &codecs);
    let mut scope = refusal.scope.clone();
    scope.records.insert(slot.to_string(), slot_scoped.clone());
    scope.enums.insert(
        path_alias.clone(),
        crate::forge::import_source::scoped_enum(&path),
    );
    let mut fields = vec![(
        LINK_FIELD.to_string(),
        ValueType::Record {
            alias: slot.to_string(),
        },
    )];
    if let Some(held) = listener {
        held.taken_in(event, LINK_REFUSAL_SRC, &refusal.fields)?;
        fields.push(held.field());
        held.name_in(&mut scope);
    }
    fields.push((
        PATH_FIELD.to_string(),
        ValueType::Scalar(SceType::Enum(EnumRef {
            alias: path_alias.clone(),
        })),
    ));
    fields.extend(refusal.fields.iter().cloned());
    if !views.fields(framer)?.0.is_empty() {
        let (view, scoped) = views.view(framer)?;
        fields.push((
            HEADER_FIELD.to_string(),
            ValueType::Optional {
                elem: Box::new(ValueType::Record {
                    alias: view.clone(),
                }),
            },
        ));
        scope.records.insert(view, scoped);
    }
    let record_alias = row_alias(event);
    let record = crate::forge::seam_call::record(
        &record_alias,
        crate::filters::to_snake_case(record_alias.clone()),
        event.to_string(),
        format!("sce:link-refusal#{}#{event}", link.name),
        fields,
        // The standard record of a refusal declares no mark, and the handle,
        // the path and the framer's view beside its fields are the build's
        // and a codec's.
        &crate::forge::sensitivity::FieldMarks::new(),
        scope,
    );
    Ok(LinkRefusal {
        event: event.to_string(),
        record,
        codecs,
        path: (path_alias, path),
    })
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
/// The event a link posts its refusals as (D2) is typed the same way, by the
/// record of [`link_refusal`], and the codecs a refusal names are kept on its
/// kind ([`crate::model::LinkKind::refusal_codecs`]); the enum of its path is
/// named in the document's type scope here and held by the machine once its
/// enums are read ([`hold_refusal_enums`]). So is the event a link signals its
/// backpressure by, by the record of [`link_signal`]; and the event the open
/// of an instance of a link that names its listeners is posted as, by the
/// record of [`link_opened`], whose enum of the listeners is named and held as
/// the enum of a path is ([`hold_listener_enums`]).
///
/// Refused at the import: a row the link's own generation refuses, in its
/// words (`generate/invalid-config`); a value whose record view the build does
/// not hold yet (`generate/unsupported-feature`); an event another link, a
/// link's table or a host handle's end posts, or a record or an enum the
/// derived names of which the document already holds
/// (`validation/duplicate-id`); an event an imported schema types too
/// (`validation/link-row-typed-twice`); and the event of a listened link's
/// open that an imported schema types (`validation/duplicate-id`).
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
    let standard = Standard {
        slot: &slot,
        slot_scoped: &slot_scoped,
        opened: model
            .host_handle_record(LINK_OPENED_SRC)
            .and_then(|alias| model.imported_type_scope.records.get(alias)),
        refusal: model
            .host_handle_record(LINK_REFUSAL_SRC)
            .and_then(|alias| model.imported_type_scope.records.get(alias)),
        backpressure: model
            .host_handle_record(LINK_BACKPRESSURE_SRC)
            .and_then(|alias| model.imported_type_scope.records.get(alias)),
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
        // An instance the machine dialed came in on no listener.
        let dialed = model.link_dials().any(|(_, dial)| dial.link == kind.alias);
        let read = link_rows(
            &link,
            &kind.alias,
            dialed,
            &dir,
            &parsed.imports,
            &standard,
            &mut views,
        )
        .map_err(|untyped| at_the_import(refusal(&link.name, &kind.alias, untyped)))?;
        typed.push((index, read));
    }
    // Each event is posted by one producer and typed by one record.
    let mut seen: Vec<&str> = Vec::new();
    let mut enums: Vec<&str> = Vec::new();
    for (index, read) in &typed {
        let kind = &model.link_kinds[*index];
        let at_the_import = |error: ForgeError| Located::new(error, diag_label, kind.line, None);
        let rows = read.rows.iter().map(|(event, record)| {
            (
                event,
                record,
                "event a link's row raises (docs/adr/0111, D1)",
            )
        });
        let refused = read.refusal.iter().map(|refusal| {
            (
                &refusal.event,
                &refusal.record,
                "event a link's refusals are posted as (docs/adr/0111, D2)",
            )
        });
        let signalled = read.signal.iter().map(|(event, record)| {
            (
                event,
                record,
                "event a link signals its backpressure by (docs/adr/0111, D2)",
            )
        });
        for (event, (alias, ..), what) in rows.chain(refused).chain(signalled) {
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
                        what: what.to_string(),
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
        // The event of a listened link's open is the table's own, judged
        // among the events of every table where the kinds are read
        // ([`crate::forge::link_dial::read_kinds`]); here it is held to the one
        // record it carries.
        if let Some(opened) = &read.opened {
            let (alias, ..) = &opened.record;
            let taken = if let Some(schema) = model.imported_event_schemas.get(&opened.event) {
                Some(Untyped::Taken {
                    what: format!(
                        "typing of the event the open of an instance of a link that names its \
                         listeners is posted as, already of the imported schema {}, and \
                         carrying the record {LINK_OPENED_SRC} and the listener \
                         (docs/adr/0111, D1)",
                        schema.name
                    ),
                    id: opened.event.clone(),
                })
            } else if model.imported_records.contains_key(alias) {
                Some(Untyped::Taken {
                    what: "alias of the record the open of an instance of a link that names \
                           its listeners carries, which the document imports another record \
                           under"
                        .to_string(),
                    id: alias.clone(),
                })
            } else {
                None
            };
            if let Some(taken) = taken {
                return Err(at_the_import(refusal(&kind.link, &kind.alias, taken)));
            }
        }
        // The enum of a link's path and the enum of its listeners are each
        // held under a name the document's text writes, which no import of its
        // own and no other enum of a link takes.
        let path = read
            .refusal
            .as_ref()
            .map(|held| (&held.path.0, "refusal path"));
        let listener = read
            .listener
            .as_ref()
            .map(|(held_as, _)| (held_as, "listeners"));
        for (held_as, of) in path.into_iter().chain(listener) {
            let taken = enums.contains(&held_as.as_str())
                || model.imported_type_scope.enums.contains_key(held_as)
                || model
                    .forge_imports
                    .iter()
                    .any(|import| import.alias == *held_as);
            if taken {
                return Err(at_the_import(refusal(
                    &kind.link,
                    &kind.alias,
                    Untyped::Taken {
                        what: format!(
                            "alias of the enum of a link's {of}, which the document holds \
                             another name under"
                        ),
                        id: held_as.clone(),
                    },
                )));
            }
            enums.push(held_as);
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
    for (index, read) in typed {
        let (refused, named) = match read.refusal {
            Some(refusal) => (
                Some((refusal.event, refusal.record)),
                Some((refusal.path, refusal.codecs)),
            ),
            None => (None, None),
        };
        let opened = read.opened.map(|opened| (opened.event, opened.record));
        let listeners = read.listener;
        for (event, (alias, schema, scoped)) in read
            .rows
            .into_iter()
            .chain(refused)
            .chain(read.signal)
            .chain(opened)
        {
            model
                .imported_event_schemas
                .insert(event.clone(), schema.clone());
            model.imported_records.insert(alias.clone(), schema);
            model.imported_type_scope.records.insert(alias, scoped);
            model.events.insert(event);
        }
        model.link_kinds[index].rows = read.events;
        model.link_kinds[index].lent_rows = read.lent;
        model.link_kinds[index].frames_pool = read.frames_pool;
        model.link_kinds[index].frames_shared = read.frames_shared;
        model.link_kinds[index].framer = read.framer;
        if let Some(((path, held), codecs)) = named {
            model
                .imported_type_scope
                .enums
                .insert(path, crate::forge::import_source::scoped_enum(&held));
            model.link_kinds[index].refusal_codecs = codecs;
        }
        if let Some((held_as, held)) = listeners {
            model
                .imported_type_scope
                .enums
                .insert(held_as, crate::forge::import_source::scoped_enum(&held));
        }
    }
    Ok(())
}

/// Hold the enums of each refusal event `model` takes (docs/adr/0111, D2),
/// once the enums it imports and the enum documents of its schemas are read:
///
/// - the enum of each link's path ([`refusal_path_enum`]), under the alias its
///   text names it by ([`refusal_path_alias`]), with the enums the document
///   imports, since its text names a path as it names a variant of one of
///   those;
/// - the enum document of `reason`, which the record
///   `sce:std/link/link_refusal.scxml` imports, noted for each link's own refusal
///   event, so the field is named as every schema's enum field is
///   ([`crate::forge::event_schema_check::name_schema_enums`]).
///
/// Nothing for a link whose refusals [`type_rows`] did not type.
pub fn hold_refusal_enums(model: &mut SCXMLModel) {
    let standard = model
        .host_handle_record(LINK_REFUSAL_SRC)
        .and_then(|alias| model.imported_records.get(alias))
        .and_then(|schema| model.enum_documents.by_field.get(&schema.event_name))
        .cloned();
    for kind in &model.link_kinds {
        let Some(event) = &kind.refused else {
            continue;
        };
        if kind.refusal_codecs.is_empty() {
            continue;
        }
        model.imported_enums.insert(
            refusal_path_alias(&kind.alias),
            refusal_path_enum(&kind.link, &kind.refusal_codecs),
        );
        if let Some(fields) = &standard {
            model
                .enum_documents
                .by_field
                .entry(event.clone())
                .or_insert_with(|| fields.clone());
        }
    }
}

/// Hold the enum of the listeners of each link `model` imports that names
/// them (docs/adr/0111, D1, as amended 2026-12-08), once the enums it imports
/// are read: under the alias its text names a listener by
/// ([`listener_alias`]), with the enums the document imports, since its text
/// names a listener as it names a variant of one of those. Nothing for a link
/// whose listeners [`type_rows`] did not type.
pub fn hold_listener_enums(model: &mut SCXMLModel) {
    for kind in &model.link_kinds {
        let held_as = listener_alias(&kind.alias);
        if kind.listeners.is_empty() || !model.imported_type_scope.enums.contains_key(&held_as) {
            continue;
        }
        model
            .imported_enums
            .insert(held_as, listener_enum(&kind.link, &kind.listeners));
    }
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

#[cfg(test)]
mod tests {
    use super::{c11_value_is_lent, gathers_in};
    use crate::forge::model::{CachePolicy, ForgeDocument, LinkModel};

    /// A link whose framer is `frame` and whose rows are `rows`.
    fn link(rows: &str) -> LinkModel {
        let text = format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="lending" version="1.0">
  <sce:import as="frame" src="frame.scxml" kind="codec"/>
  <sce:import as="message" src="message.scxml" kind="codec"/>
  <sce:import as="note" src="note.scxml" kind="codec"/>
  <sce:import as="batch" src="batch.scxml" kind="codec"/>
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="frame"/>
  <sce:backpressure>drop</sce:backpressure>
  <sce:events>
{rows}
  </sce:events>
</scxml>"##
        );
        let label = crate::DocumentLabel {
            identifier: "lending",
            diagnostic_label: "lending.scxml",
        };
        match crate::forge::parser::parse_forge(&text, label) {
            Ok(Some(ForgeDocument::Link(link))) => link,
            other => panic!("the link parses: {other:?}"),
        }
    }

    /// docs/adr/0111, amendment of 2026-12-08, "a C11 decode lends the byte
    /// string it reads": an event's value is the one that borrows where every
    /// row of the event decodes by a codec that lends. Red if one row of
    /// several decides for the event (`any` for `all`), if a row that
    /// carries the framer's own value or an entry of a list is taken for one
    /// that lends, or if an event the link does not raise is.
    #[test]
    fn an_event_s_value_borrows_where_every_row_of_it_decodes_by_a_codec_that_lends() {
        let lends = |codec: &str| codec == "message" || codec == "frame";
        let rows = link(
            r##"    <sce:inbound event="one.message" when="decoded.kind === 1" decode="message"/>
    <sce:inbound event="two.message" when="decoded.kind === 2" decode="message"/>
    <sce:inbound event="two.message" when="decoded.kind === 3" decode="message"/>
    <sce:inbound event="one.note" when="decoded.kind === 4" decode="note"/>
    <sce:inbound event="mixed" when="decoded.kind === 5" decode="message"/>
    <sce:inbound event="mixed" when="decoded.kind === 6" decode="note"/>
    <sce:inbound event="framed" when="decoded.kind === 7"/>
    <sce:inbound event="nested" when="decoded.kind === 8"/>
    <sce:inbound event="nested" when="decoded.kind === 9" decode="frame"/>
    <sce:inbound event="each.item" when="decoded.kind === 10" decode="batch" each="items"/>"##,
        );
        assert!(c11_value_is_lent(&rows, "one.message", lends));
        assert!(c11_value_is_lent(&rows, "two.message", lends));
        assert!(
            !c11_value_is_lent(&rows, "one.note", lends),
            "a codec that lends nothing hands on the value that owns its bytes"
        );
        assert!(
            !c11_value_is_lent(&rows, "mixed", lends),
            "one row that lends does not decide for the event"
        );
        assert!(
            !c11_value_is_lent(&rows, "framed", lends),
            "the framer's own value is not lent"
        );
        assert!(
            !c11_value_is_lent(&rows, "nested", lends),
            "an event one of whose rows carries the framer's value is handed on as that value"
        );
        assert!(
            !c11_value_is_lent(&rows, "each.item", |_| true),
            "an entry of a list is of a codec read by a moving cursor"
        );
        assert!(
            !c11_value_is_lent(&rows, "unraised", |_| true),
            "an event no row raises has no value"
        );
    }

    /// docs/adr/0111, amendment of 2026-12-08, "a link with an rx-pool lends
    /// its frame's slot to the events it posts": a link gathers its frames in
    /// the pool its `<sce:rx-pool>` names where it declares a row, imports the
    /// pool as a buffer pool and a call may fill the pool's slots. Red if a
    /// link that injects nothing, one that names no pool, one whose pool is no
    /// buffer pool it imports, or one whose pool maintains a cache is said to
    /// gather: the link would be written a pump over a pool it cannot fill,
    /// and a machine that imports it a post that holds a slot no pump hands it.
    #[test]
    fn a_link_gathers_in_the_pool_it_names_where_a_call_may_fill_its_slots() {
        let row = r##"    <sce:inbound event="one.message" when="decoded.kind === 1" decode="message"/>"##;
        let mut pooled = link(row);
        pooled.rx_pool = Some("pool".to_string());
        let policy = |held: CachePolicy| move |alias: &str| (alias == "pool").then_some(held);
        assert_eq!(gathers_in(&pooled, policy(CachePolicy::None)), Some("pool"));
        assert_eq!(
            gathers_in(&pooled, policy(CachePolicy::NonCacheable)),
            Some("pool")
        );
        assert_eq!(
            gathers_in(&pooled, policy(CachePolicy::Maintain)),
            None,
            "the lines of a slot that maintains a cache are invalidated when a receive completes"
        );
        assert_eq!(
            gathers_in(&pooled, |_| None),
            None,
            "a pool the link imports no buffer pool under has no policy to read"
        );
        assert_eq!(
            gathers_in(&link(row), policy(CachePolicy::None)),
            None,
            "a link that names no pool gathers in none"
        );
        let mut silent = pooled.clone();
        silent.inbound.clear();
        assert_eq!(
            gathers_in(&silent, policy(CachePolicy::None)),
            None,
            "a link that injects nothing gathers no frame"
        );
    }
}
