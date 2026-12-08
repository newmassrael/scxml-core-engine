// SCE-GENERATED — DO NOT EDIT
// source-hash: f3f75804c369842102ee7379f04f0918109643513159548a6cb11836c3ec3ec3
// source: sce:std/auth/identity_finished.scxml
// SCE-MAP: identity_finished.scxml:36 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: auth.identity-finished
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_IdentityFinished_f3f75804c3698421 {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum IdentityFinished {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xf3f75804c3698421

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "auth.identity-finished"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most UTF-8 bytes `issuer` holds (the bound its type writes), as this build resolved it.
    public static let issuerMaxSize: UInt32 = 1024

    /// The most UTF-8 bytes `subject` holds (the bound its type writes), as this build resolved it.
    public static let subjectMaxSize: UInt32 = 256

    /// The most UTF-8 bytes `email` holds (the bound its type writes), as this build resolved it.
    public static let emailMaxSize: UInt32 = 254

    /// The most UTF-8 bytes `name` holds (the bound its type writes), as this build resolved it.
    public static let nameMaxSize: UInt32 = 256

    /// The most UTF-8 bytes `acr` holds (the bound its type writes), as this build resolved it.
    public static let acrMaxSize: UInt32 = 256

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 12482

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:identity_finished:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:identity_finished:1\",\"x-sce-source-hash\":\"f3f75804c369842102ee7379f04f0918109643513159548a6cb11836c3ec3ec3\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"outcome\":{\"enum\":[\"unknown_flow\",\"flow_spent\",\"flow_expired\",\"state_mismatch\",\"declined\",\"provider_refused\",\"provider_unreachable\",\"malformed\",\"signature_invalid\",\"issuer_mismatch\",\"audience_mismatch\",\"expired\",\"nonce_mismatch\",\"authentication_unmet\",\"verified\"]},\"issuer\":{\"type\":\"string\",\"maxLength\":1024,\"x-sce-max-bytes\":1024},\"subject\":{\"type\":\"string\",\"maxLength\":256,\"x-sce-max-bytes\":256},\"email\":{\"type\":\"string\",\"maxLength\":254,\"x-sce-max-bytes\":254},\"email_verified\":{\"type\":\"boolean\"},\"name\":{\"type\":\"string\",\"maxLength\":256,\"x-sce-max-bytes\":256},\"issued_ms\":{\"type\":\"string\",\"pattern\":\"^(-([1-9][0-9]{0,17}|[1-8][0-9]{18}|9[0-1][0-9]{17}|92[0-1][0-9]{16}|922[0-2][0-9]{15}|9223[0-2][0-9]{14}|92233[0-6][0-9]{13}|922337[0-1][0-9]{12}|92233720[0-2][0-9]{10}|922337203[0-5][0-9]{9}|9223372036[0-7][0-9]{8}|92233720368[0-4][0-9]{7}|922337203685[0-3][0-9]{6}|9223372036854[0-6][0-9]{5}|92233720368547[0-6][0-9]{4}|922337203685477[0-4][0-9]{3}|9223372036854775[0-7][0-9]{2}|922337203685477580[0-8])|0|[1-9][0-9]{0,17}|[1-8][0-9]{18}|9[0-1][0-9]{17}|92[0-1][0-9]{16}|922[0-2][0-9]{15}|9223[0-2][0-9]{14}|92233[0-6][0-9]{13}|922337[0-1][0-9]{12}|92233720[0-2][0-9]{10}|922337203[0-5][0-9]{9}|9223372036[0-7][0-9]{8}|92233720368[0-4][0-9]{7}|922337203685[0-3][0-9]{6}|9223372036854[0-6][0-9]{5}|92233720368547[0-6][0-9]{4}|922337203685477[0-4][0-9]{3}|9223372036854775[0-7][0-9]{2}|922337203685477580[0-7])$\"},\"multi_factor\":{\"type\":\"boolean\"},\"auth_time_ms\":{\"anyOf\":[{\"type\":\"string\",\"pattern\":\"^(-([1-9][0-9]{0,17}|[1-8][0-9]{18}|9[0-1][0-9]{17}|92[0-1][0-9]{16}|922[0-2][0-9]{15}|9223[0-2][0-9]{14}|92233[0-6][0-9]{13}|922337[0-1][0-9]{12}|92233720[0-2][0-9]{10}|922337203[0-5][0-9]{9}|9223372036[0-7][0-9]{8}|92233720368[0-4][0-9]{7}|922337203685[0-3][0-9]{6}|9223372036854[0-6][0-9]{5}|92233720368547[0-6][0-9]{4}|922337203685477[0-4][0-9]{3}|9223372036854775[0-7][0-9]{2}|922337203685477580[0-8])|0|[1-9][0-9]{0,17}|[1-8][0-9]{18}|9[0-1][0-9]{17}|92[0-1][0-9]{16}|922[0-2][0-9]{15}|9223[0-2][0-9]{14}|92233[0-6][0-9]{13}|922337[0-1][0-9]{12}|92233720[0-2][0-9]{10}|922337203[0-5][0-9]{9}|9223372036[0-7][0-9]{8}|92233720368[0-4][0-9]{7}|922337203685[0-3][0-9]{6}|9223372036854[0-6][0-9]{5}|92233720368547[0-6][0-9]{4}|922337203685477[0-4][0-9]{3}|9223372036854775[0-7][0-9]{2}|922337203685477580[0-7])$\"},{\"type\":\"null\"}]},\"acr\":{\"anyOf\":[{\"type\":\"string\",\"maxLength\":256,\"x-sce-max-bytes\":256},{\"type\":\"null\"}]}},\"required\":[\"outcome\",\"issuer\",\"subject\",\"email\",\"email_verified\",\"name\",\"issued_ms\",\"multi_factor\",\"auth_time_ms\",\"acr\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct IdentityFinishedPayload: Equatable, Sendable {
    public var outcome: IdentityFinishOutcome
    public var issuer: String
    public var subject: String
    public var email: String
    public var email_verified: Bool
    public var name: String
    public var issued_ms: Int64
    public var multi_factor: Bool
    public var auth_time_ms: Int64?
    public var acr: String?

    public init(outcome: IdentityFinishOutcome, issuer: String, subject: String, email: String, email_verified: Bool, name: String, issued_ms: Int64, multi_factor: Bool, auth_time_ms: Int64?, acr: String?) {
        self.outcome = outcome
        self.issuer = issuer
        self.subject = subject
        self.email = email
        self.email_verified = email_verified
        self.name = name
        self.issued_ms = issued_ms
        self.multi_factor = multi_factor
        self.auth_time_ms = auth_time_ms
        self.acr = acr
    }
}
