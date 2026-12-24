// SCE-GENERATED — DO NOT EDIT
// source-hash: c1115fc35f7c4089ac642d9a1f71264ca633c52764b13c4d4f7c5562288f7b30
// source: link_refusal.scxml
#![doc = "SCE-MAP: link_refusal.scxml:30 :: _forge_body"]
// SCE-MAP: link_refusal.scxml:30 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: link.refused
// Do not edit — regenerate from the source SCXML file.

use super::refusal_reason;

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0xc1115fc35f7c4089;
/// The event this schema types (`sce:event-name`), as a host names it.
#[allow(dead_code)]
pub const EVENT_NAME: &str = "link.refused";
/// The revision of the schema (`sce:revision`, 1 when the document declares none).
#[allow(dead_code)]
pub const REVISION: u32 = 1;
/// The most bytes the event's `_event.data` JSON text takes: every list full, every
/// text at its bound, every number at its longest spelling.
#[allow(dead_code)]
pub const DATA_MAX_LEN: u64 = 90;
/// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
/// `$id` of `JSON_SCHEMA`.
#[allow(dead_code)]
pub const SCHEMA_ID: &str = "urn:sce:schema:link_refusal:1";
/// The payload as a JSON Schema (2020-12): one spelling of each value, every
/// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
#[allow(dead_code)]
pub const JSON_SCHEMA: &str = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:link_refusal:1\",\"x-sce-source-hash\":\"c1115fc35f7c4089ac642d9a1f71264ca633c52764b13c4d4f7c5562288f7b30\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"reason\":{\"enum\":[\"oversize\",\"unmatched\",\"needMoreBytes\",\"lengthOutOfRange\",\"tooManyElements\",\"vleWidthOverflow\",\"invalidUtf8\",\"undeclaredEnumValue\",\"capacityExceeded\",\"variantArmNotBuilt\",\"fixedValueMismatch\",\"valueOutOfRange\",\"bytesAllZero\",\"cborMalformed\",\"cborWrongType\",\"cborDuplicateKey\",\"cborUnknownVariant\",\"cborUnionEntries\",\"cborRequiredKeyMissing\",\"cborWrongLength\",\"cborTooDeep\",\"cborOutOfRange\",\"lineMalformed\",\"lineRequiredMissing\",\"lineTooMany\",\"lineTooLong\",\"lineBadEscape\",\"lineBadValue\",\"other\",\"tagRefused\",\"tagUnmatched\"]},\"offset\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"closes\":{\"type\":\"boolean\"},\"untold\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"reason\",\"offset\",\"closes\",\"untold\"],\"additionalProperties\":false}";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkRefusalPayload {
    pub reason: refusal_reason::RefusalReason,
    pub offset: u32,
    pub closes: bool,
    pub untold: u32,
}

/// docs/adr/0108, D1: a payload is a key of a map by its fields' atoms, in the
/// order its schema declares the fields.
impl ::sce_forge_runtime::portable::MapKey for LinkRefusalPayload {
    const ATOMS: usize = ::sce_forge_runtime::portable::RecordAtoms::<Self>::new()
        .field(|key| &key.reason)
        .field(|key| &key.offset)
        .field(|key| &key.closes)
        .field(|key| &key.untold)
        .atoms();
    #[inline]
    fn atom(&self, at: usize) -> ::sce_forge_runtime::portable::KeyAtom<'_> {
        ::sce_forge_runtime::portable::FieldAtoms::at(at)
            .field(&self.reason)
            .field(&self.offset)
            .field(&self.closes)
            .field(&self.untold)
            .atom()
    }
}
