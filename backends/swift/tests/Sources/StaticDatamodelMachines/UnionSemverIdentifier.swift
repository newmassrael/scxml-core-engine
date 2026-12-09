// SCE-GENERATED — DO NOT EDIT
// source-hash: 467b4df8b62b4dbdba8276a12d12281ce1d4aa9d490cef4acc6f2d2278950193
// source: union_semver_identifier.scxml
// SCE-MAP: union_semver_identifier.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="union")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// A value of `union_semver_identifier`: exactly one case, told apart by its tag `kind`, a value of
/// ``EnumSemverIdentifierKind``. Two values are equal when they are in one case and their records are equal.
public enum UnionSemverIdentifier: Equatable, Sendable {
    /// The revision of the union: its tag enum's, `enum_semver_identifier_kind`'s (a union declares none of its own).
    public static let revision: UInt32 = 1

    /// The most bytes a value's JSON text takes: its largest case, every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 417

    /// The id of the union's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:union_semver_identifier:1"

    /// A value as a JSON Schema (2020-12): the `oneOf` of the cases, each its tag `kind` beside the
    /// fields of its record, every bound as this build resolved it.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:union_semver_identifier:1\",\"x-sce-source-hash\":\"467b4df8b62b4dbdba8276a12d12281ce1d4aa9d490cef4acc6f2d2278950193\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"oneOf\":[{\"type\":\"object\",\"properties\":{\"kind\":{\"const\":\"numeric\"},\"number\":{\"type\":\"string\",\"pattern\":\"^(0|[1-9][0-9]{0,18}|1[0-7][0-9]{18}|18[0-3][0-9]{17}|184[0-3][0-9]{16}|1844[0-5][0-9]{15}|18446[0-6][0-9]{14}|184467[0-3][0-9]{13}|1844674[0-3][0-9]{12}|184467440[0-6][0-9]{10}|1844674407[0-2][0-9]{9}|18446744073[0-6][0-9]{8}|1844674407370[0-8][0-9]{6}|18446744073709[0-4][0-9]{5}|184467440737095[0-4][0-9]{4}|18446744073709550[0-9]{3}|18446744073709551[0-5][0-9]{2}|1844674407370955160[0-9]|1844674407370955161[0-5])$\"}},\"required\":[\"kind\",\"number\"],\"additionalProperties\":false},{\"type\":\"object\",\"properties\":{\"kind\":{\"const\":\"alphanumeric\"},\"text\":{\"type\":\"string\",\"maxLength\":64,\"x-sce-max-bytes\":64}},\"required\":[\"kind\",\"text\"],\"additionalProperties\":false}]}"

    /// The case `numeric`, holding its record.
    case numeric(SemverNumericPayload)

    /// The case `alphanumeric`, holding its record.
    case alphanumeric(SemverAlphanumericPayload)

    /// The case this value is in: the tag its text writes under `kind`.
    public var kind: EnumSemverIdentifierKind {
        switch self {
        case .numeric:
            return EnumSemverIdentifierKind.numeric
        case .alphanumeric:
            return EnumSemverIdentifierKind.alphanumeric
        }
    }

    /// The record of the case `numeric`, read where a test of the tag proved the value is in it.
    public var provenNumeric: SemverNumericPayload {
        guard case .numeric(let value) = self else {
            Swift.preconditionFailure("a union_semver_identifier read as numeric is in \(kind.declaredName)")
        }
        return value
    }

    /// The record of the case `alphanumeric`, read where a test of the tag proved the value is in it.
    public var provenAlphanumeric: SemverAlphanumericPayload {
        guard case .alphanumeric(let value) = self else {
            Swift.preconditionFailure("a union_semver_identifier read as alphanumeric is in \(kind.declaredName)")
        }
        return value
    }
}
