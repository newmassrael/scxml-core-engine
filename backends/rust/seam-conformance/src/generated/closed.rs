// SCE-GENERATED — DO NOT EDIT
// source-hash: 707bf9d7cc2da9f44e29af79d4d155619c4f6e6dc1bc1003a5074c9f5c136220
// source: closed.scxml
#![doc = "SCE-MAP: closed.scxml:14 :: _forge_body"]
// SCE-MAP: closed.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: link.closed
// Do not edit — regenerate from the source SCXML file.

use super::close_reason;

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x707bf9d7cc2da9f4;
/// The event this schema types (`sce:event-name`), as a host names it.
#[allow(dead_code)]
pub const EVENT_NAME: &str = "link.closed";
/// The revision of the schema (`sce:revision`, 1 when the document declares none).
#[allow(dead_code)]
pub const REVISION: u32 = 1;
/// The most bytes the event's `_event.data` JSON text takes: every list full, every
/// text at its bound, every number at its longest spelling.
#[allow(dead_code)]
pub const DATA_MAX_LEN: u64 = 42;
/// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
/// `$id` of `JSON_SCHEMA`.
#[allow(dead_code)]
pub const SCHEMA_ID: &str = "urn:sce:schema:closed:1";
/// The payload as a JSON Schema (2020-12): one spelling of each value, every
/// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
#[allow(dead_code)]
pub const JSON_SCHEMA: &str = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:closed:1\",\"x-sce-source-hash\":\"707bf9d7cc2da9f44e29af79d4d155619c4f6e6dc1bc1003a5074c9f5c136220\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"reason\":{\"enum\":[\"asked\",\"discarded\",\"peer\",\"host\",\"unclaimed\",\"restored\",\"dropped\"]},\"unsent\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"reason\",\"unsent\"],\"additionalProperties\":false}";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClosedPayload {
    pub reason: close_reason::CloseReason,
    pub unsent: u32,
}

/// docs/adr/0108, D1: a payload is a key of a map by its fields' atoms, in the
/// order its schema declares the fields.
impl ::sce_forge_runtime::portable::MapKey for ClosedPayload {
    const ATOMS: usize = ::sce_forge_runtime::portable::RecordAtoms::<Self>::new()
        .field(|key| &key.reason)
        .field(|key| &key.unsent)
        .atoms();
    #[inline]
    fn atom(&self, at: usize) -> ::sce_forge_runtime::portable::KeyAtom<'_> {
        ::sce_forge_runtime::portable::FieldAtoms::at(at)
            .field(&self.reason)
            .field(&self.unsent)
            .atom()
    }
}
