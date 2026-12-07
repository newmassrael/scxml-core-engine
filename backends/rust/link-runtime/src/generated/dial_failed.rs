// SCE-GENERATED — DO NOT EDIT
// source-hash: c27502d1ccc5e4e17bf8f3584732cc3b0e523d07d0909ad0d95f08c341d4f073
// source: dial_failed.scxml
#![doc = "SCE-MAP: dial_failed.scxml:15 :: _forge_body"]
// SCE-MAP: dial_failed.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: link.dial-failed
// Do not edit — regenerate from the source SCXML file.

use super::dial_cause;

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0xc27502d1ccc5e4e1;
/// The event this schema types (`sce:event-name`), as a host names it.
#[allow(dead_code)]
pub const EVENT_NAME: &str = "link.dial-failed";
/// The revision of the schema (`sce:revision`, 1 when the document declares none).
#[allow(dead_code)]
pub const REVISION: u32 = 1;
/// The most bytes the event's `_event.data` JSON text takes: every list full, every
/// text at its bound, every number at its longest spelling.
#[allow(dead_code)]
pub const DATA_MAX_LEN: u64 = 44;
/// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
/// `$id` of `JSON_SCHEMA`.
#[allow(dead_code)]
pub const SCHEMA_ID: &str = "urn:sce:schema:dial_failed:1";
/// The payload as a JSON Schema (2020-12): one spelling of each value, every
/// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
#[allow(dead_code)]
pub const JSON_SCHEMA: &str = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:dial_failed:1\",\"x-sce-source-hash\":\"c27502d1ccc5e4e17bf8f3584732cc3b0e523d07d0909ad0d95f08c341d4f073\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"cause\":{\"enum\":[\"unresolved\",\"unreachable\",\"refused\",\"unsupported\",\"invalidLocator\",\"resources\",\"deadline\",\"other\"]},\"retriable\":{\"type\":\"boolean\"}},\"required\":[\"cause\",\"retriable\"],\"additionalProperties\":false}";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DialFailedPayload {
    pub cause: dial_cause::DialCause,
    pub retriable: bool,
}

/// docs/adr/0108, D1: a payload is a key of a map by its fields' atoms, in the
/// order its schema declares the fields.
impl ::sce_forge_runtime::portable::MapKey for DialFailedPayload {
    const ATOMS: usize = ::sce_forge_runtime::portable::RecordAtoms::<Self>::new()
        .field(|key| &key.cause)
        .field(|key| &key.retriable)
        .atoms();
    #[inline]
    fn atom(&self, at: usize) -> ::sce_forge_runtime::portable::KeyAtom<'_> {
        ::sce_forge_runtime::portable::FieldAtoms::at(at)
            .field(&self.cause)
            .field(&self.retriable)
            .atom()
    }
}
