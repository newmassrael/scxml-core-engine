// SCE-GENERATED — DO NOT EDIT
// source-hash: 7de96c72acfc901fef39f7d3e4f20bc970272729aa36437f8b5142157e0f140c
// source: sce:std/auth/identity_finish_outcome.scxml
// SCE-MAP: identity_finish_outcome.scxml:66 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `identity_finish_outcome` (sce:kind="enum").
public enum IdentityFinishOutcome: UInt8, CaseIterable, Sendable {
    case unknownFlow = 0
    case flowSpent = 1
    case flowExpired = 2
    case stateMismatch = 3
    case declined = 4
    case providerRefused = 5
    case providerUnreachable = 6
    case malformed = 7
    case signatureInvalid = 8
    case issuerMismatch = 9
    case audienceMismatch = 10
    case expired = 11
    case nonceMismatch = 12
    case authenticationUnmet = 13
    case verified = 14

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .unknownFlow: return "unknown_flow"
        case .flowSpent: return "flow_spent"
        case .flowExpired: return "flow_expired"
        case .stateMismatch: return "state_mismatch"
        case .declined: return "declined"
        case .providerRefused: return "provider_refused"
        case .providerUnreachable: return "provider_unreachable"
        case .malformed: return "malformed"
        case .signatureInvalid: return "signature_invalid"
        case .issuerMismatch: return "issuer_mismatch"
        case .audienceMismatch: return "audience_mismatch"
        case .expired: return "expired"
        case .nonceMismatch: return "nonce_mismatch"
        case .authenticationUnmet: return "authentication_unmet"
        case .verified: return "verified"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: IdentityFinishOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> IdentityFinishOutcome? {
        IdentityFinishOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "unknown_flow": self = .unknownFlow
        case "flow_spent": self = .flowSpent
        case "flow_expired": self = .flowExpired
        case "state_mismatch": self = .stateMismatch
        case "declined": self = .declined
        case "provider_refused": self = .providerRefused
        case "provider_unreachable": self = .providerUnreachable
        case "malformed": self = .malformed
        case "signature_invalid": self = .signatureInvalid
        case "issuer_mismatch": self = .issuerMismatch
        case "audience_mismatch": self = .audienceMismatch
        case "expired": self = .expired
        case "nonce_mismatch": self = .nonceMismatch
        case "authentication_unmet": self = .authenticationUnmet
        case "verified": self = .verified
        default: return nil
        }
    }
}

extension IdentityFinishOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x7de96c72acfc901f
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_IdentityFinishOutcome_7de96c72acfc901f {}
