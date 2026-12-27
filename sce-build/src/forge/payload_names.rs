// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a generated machine calls the typed data of an event: the struct or class
//! that holds it, the parts a reader is handed, and the C11 constant, tag and
//! functions that go with one event.

use crate::forge::model::{EntrySchema, SceType};
use crate::forge::unit_names::{go_package_alias, python_module_alias};
use crate::{letter_case, member_spelling};

/// The name another document uses for the payload struct the event-schema
/// document `schema_name` declares — `<Pascal>Payload`, qualified the way
/// that document's import brings it into scope on `lang` (the same matrix
/// `enum_qualified_type` records for an enum).
pub fn event_schema_payload_type(schema_name: &str, lang: crate::language::Language) -> String {
    use crate::language::Language;
    let pascal = letter_case::to_pascal_case(schema_name.to_string());
    let snake = letter_case::to_snake_case(schema_name.to_string());
    match lang {
        Language::Cpp => format!("SCE::Generated::{pascal}::{pascal}Payload"),
        Language::Rust => format!("{snake}::{pascal}Payload"),
        Language::Kotlin => format!("{pascal}Payload"),
        Language::Go => format!("{}.{pascal}Payload", go_package_alias(&snake)),
        Language::Python => format!("{}.{pascal}Payload", python_module_alias(&snake)),
        Language::C11 => format!("{pascal}Payload_t"),
        // A file of the module that imports it, so the type is named as it is
        // declared.
        Language::Swift => format!("{pascal}Payload"),
    }
}

/// The struct the typed payload channel of the Rust machine `machine_name`
/// holds `event`'s payload in (`forge::generator::build_rust_event_payload`): one name for the
/// declaration and for every site that builds one.
pub fn rust_payload_struct(machine_name: &str, event: &str) -> String {
    format!(
        "{machine_name}{}Payload",
        member_spelling::to_event_variant(event.to_string())
    )
}

/// The machine `machine_name`'s `StatePolicy::EventData`: the data of the event
/// being processed as every reader reads it (docs/adr/0124).
pub fn rust_event_data_enum(machine_name: &str) -> String {
    format!("{machine_name}EventData")
}

/// The parts `event`'s payload is read through on the Rust machine
/// `machine_name` (docs/adr/0124): one member per field of its schema, a text
/// or a byte string borrowed.
pub fn rust_data_struct(machine_name: &str, event: &str) -> String {
    format!(
        "{machine_name}{}Ref",
        member_spelling::to_event_variant(event.to_string())
    )
}

/// The type a reader of the Rust machine `machine_name` holds `event`'s payload
/// as when its schema is `schema`, a schema of entries (docs/adr/0124): its parts,
/// with the lifetime they borrow for when a field is a text or a byte string.
pub(crate) fn rust_data_type(machine_name: &str, event: &str, schema: &EntrySchema) -> String {
    let parts = rust_data_struct(machine_name, event);
    let borrows = schema
        .fields
        .iter()
        .any(|f| matches!(f.sce_type.present_type(), SceType::String | SceType::Bytes));
    if borrows {
        format!("{parts}<'_>")
    } else {
        parts
    }
}

/// The struct a C11 machine named `name` (its stem, without the suite prefix)
/// holds the typed data of `event` in, a member of its payload union.
pub fn c11_payload_struct(name: &str, event: &str) -> String {
    format!("{name}_{}_payload_t", c11_event_token(event).to_lowercase())
}

/// The name of the function by which a C11 machine `sm` (its symbol, the
/// suite prefix included) processes `event`, which a row of a link it imports
/// raises, with the record its coupling made lent for the call (docs/adr/0111,
/// D2; docs/adr/0124, D2): a function of the machine's source alone, which the
/// link's `_receive_` calls.
pub fn c11_row_lend(sm: &str, event: &str) -> String {
    format!("{sm}_lend_{}", c11_event_token(event).to_lowercase())
}

/// Where a C11 machine holds the data of the event being processed, which every
/// guard, act and transition content reads it through (docs/adr/0124, D1): a
/// `<name>_event_data_t`, the tag of its event and a pointer to that event's
/// struct, the payload the machine holds for a queued event or the struct a
/// host lent.
pub const C11_EVENT_DATA: &str = "sm->event_data";

/// The struct of the data of the event being processed ([`C11_EVENT_DATA`]),
/// read as the event whose member of the payload union is `member`: a reader
/// reads a field of it by appending `.<field>`.
pub fn c11_event_data_read(member: &str) -> String {
    format!("(*{C11_EVENT_DATA}.as.{member})")
}

/// The tag of `event`'s member of the payload union of the C11 machine named
/// `name` (its stem, without the suite prefix).
pub fn c11_payload_tag(name: &str, event: &str) -> String {
    format!(
        "{}_PAYLOAD_{}",
        name.to_uppercase(),
        c11_event_token(event).to_uppercase()
    )
}

/// The constant of `event` in the event enum of the C11 machine whose symbols
/// start with `machine`, the suite prefix included.
pub fn c11_event_const(machine: &str, event: &str) -> String {
    format!(
        "{}_EVENT_{}",
        machine.to_uppercase(),
        c11_event_token(event).to_uppercase()
    )
}

/// The function of the C11 machine whose symbols start with `machine` that
/// writes the JSON `event` carries from its typed payload, into a buffer of a
/// given size, false when it does not fit.
pub fn c11_payload_wire_fn(machine: &str, event: &str) -> String {
    format!("{machine}_wire_{}", c11_event_token(event).to_lowercase())
}

/// The C identifier token for an event name: `.`/`-` collapse to `_`
/// (mirrors the `event | replace('.','_') | replace('-','_')` the C11
/// templates apply to the event enum). The caller upper/lower-cases it for
/// the tag constant vs the struct/member spelling.
pub fn c11_event_token(event: &str) -> String {
    event.replace(['.', '-'], "_")
}

/// The member of a C11 machine that holds the text of the field `id` of the
/// payload of `event`, which the payload channel's field points into: where the
/// lift reads a delivery's text (`forge::generator::build_c11_event_payload`), and where a test
/// component's receive branch copies the text of the message it took
/// (`StaticTarget::take_branch`). A byte string the record of a row of a link
/// holds lent is lifted into a member of this name too, the buffer of its bound
/// (`forge::generator::c11_composed_payload`).
pub fn c11_lifted_text(event: &str, id: &str) -> String {
    format!("lifted_{}_{id}", c11_event_token(event).to_lowercase())
}

/// The suffix `sce/event_payload.h` names its readers of a number or a `bool`
/// of the width `ty` by (`sce_payload_read_u8`, `sce_payload_value_u8`): one
/// per width, which refuses a value the width cannot hold.
pub fn c11_payload_value_suffix(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 => "u8",
        SceType::Uint16 => "u16",
        SceType::Uint32 => "u32",
        SceType::Uint64 => "u64",
        SceType::Int8 => "i8",
        SceType::Int16 => "i16",
        SceType::Int32 => "i32",
        SceType::Int64 => "i64",
        SceType::Float32 => "f32",
        SceType::Float64 => "f64",
        SceType::Bool => "bool",
        SceType::String | SceType::Bytes | SceType::Enum(_) => {
            unreachable!("a text, a byte string and an enum are each read by a reader of their own")
        }
    }
}

/// Whether the own readers of the machine `model` read an event's data as
/// JSON, a script engine or an autoforwarded child: such a machine keeps its
/// own copy of the data of every event, so what hands it an event's typed data
/// writes the JSON beside it, a lend (docs/adr/0124, D2) and the post of a
/// link's row (docs/adr/0111, D2) alike. One rule for the C11 lane and for the
/// Rust lane's builds that have the wire.
pub fn reads_event_wire(model: &crate::model::SCXMLModel) -> bool {
    model.needs_script_engine || model.invokes.iter().any(|i| i.autoforward())
}

/// The struct the typed payload channel of the Go machine `machine` holds
/// `event`'s payload in (`forge::generator::build_go_event_payload`): one name for the
/// declaration and for every site that builds one.
pub fn go_payload_struct(machine: &str, event: &str) -> String {
    format!(
        "{machine}{}Payload",
        member_spelling::to_event_variant(event.to_string())
    )
}

/// The struct the typed payload channel of the Swift machine `machine` holds
/// `event`'s payload in (`forge::generator::build_swift_event_payload`): one name for the
/// declaration and for every site that builds one, an adapter's argument and a
/// test component's receive branch among them.
pub fn swift_payload_struct(machine: &str, event: &str) -> String {
    format!(
        "{machine}{}Payload",
        member_spelling::to_event_variant(event.to_string())
    )
}

/// The data class the typed payload channel of the Kotlin machine `machine`
/// holds `event`'s payload in (`forge::generator::build_kotlin_event_payload`): one name for
/// the declaration and for every site that builds one.
pub fn kotlin_payload_class(machine: &str, event: &str) -> String {
    format!(
        "{machine}{}Payload",
        member_spelling::to_event_variant(event.to_string())
    )
}

/// The dataclass the typed payload channel of the Python machine `machine`
/// holds `event`'s payload in (`forge::generator::build_python_event_payload`): one name for
/// the declaration and for every site that builds one, a test component's
/// receive branch among them (`StaticTarget::take_branch`).
pub fn python_payload_class(machine: &str, event: &str) -> String {
    format!(
        "{machine}{}Payload",
        member_spelling::to_event_variant(event.to_string())
    )
}

/// The name an `<sce:inbound when>` predicate reads the decoded frame by
/// (`when="decoded.msg_id === 0x02"`, the RFC's own example).
pub const DECODED: &str = "decoded";

/// The suffix of the C11 enumerator a link names its event `event` by, placed
/// after the link's own prefix and the side the event is of
/// (`<LINK>_INBOUND_<suffix>`, `<LINK>_OUTBOUND_<suffix>`): what the link's
/// header declares, and what a machine that imports the link names the event
/// by.
pub fn c11_event_constant(event: &str) -> String {
    letter_case::to_upper_snake_case(event.to_string())
}

/// The C11 member of a link's received value, or of its sent one, that points
/// at the value of the event whose enumerator's suffix is `constant`
/// ([`c11_event_constant`]): the suffix in lower case, after `ev_`, so that no
/// event name spells a keyword of the language. Two names of one side are
/// never one enumerator (`forge::generator::link_events::EventNames`), so no two are one member.
pub fn c11_value_member(constant: &str) -> String {
    format!("ev_{}", constant.to_ascii_lowercase())
}
