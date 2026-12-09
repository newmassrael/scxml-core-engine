// SCE-GENERATED — DO NOT EDIT
// source-hash: 9b0ffc51a68cf36152361422f2e8ffe1d4c64c8114b4445fca02590087340f3d
// source: algorithm_fingerprint_input.scxml
// SCE-MAP: algorithm_fingerprint_input.scxml:26 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmFingerprintInput`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmFingerprintInput.algorithmFingerprintInput(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmFingerprintInput_9b0ffc51a68cf361 {}

public enum AlgorithmFingerprintInput {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x9b0ffc51a68cf361

    public static func algorithmFingerprintInput(_ machineId: [UInt8], _ facts: EventSchemaDeviceFactsPayload) throws(AlgorithmError) -> [UInt8] {
        if !(machineId.count <= 64) {
            throw AlgorithmError.precondition
        }
        var out: [UInt8] = []
        out.reserveCapacity(473)
        out.append(contentsOf: ("device/1").utf8)
        let idLen: UInt32 = UInt32(truncatingIfNeeded: machineId.count)
        let idHigh: UInt8 = (try Checked.narrow(idLen >> 8 & 255, to: UInt8.self))
        let idLow: UInt8 = (try Checked.narrow(idLen & 255, to: UInt8.self))
        out.append(idHigh)
        out.append(idLow)
        out.append(contentsOf: machineId)
        let hostLen: UInt32 = UInt32(truncatingIfNeeded: facts.hostName.utf8.count)
        let hostHigh: UInt8 = (try Checked.narrow(hostLen >> 8 & 255, to: UInt8.self))
        let hostLow: UInt8 = (try Checked.narrow(hostLen & 255, to: UInt8.self))
        out.append(hostHigh)
        out.append(hostLow)
        out.append(contentsOf: (facts.hostName).utf8)
        let osLen: UInt32 = UInt32(truncatingIfNeeded: facts.osName.utf8.count)
        let osHigh: UInt8 = (try Checked.narrow(osLen >> 8 & 255, to: UInt8.self))
        let osLow: UInt8 = (try Checked.narrow(osLen & 255, to: UInt8.self))
        out.append(osHigh)
        out.append(osLow)
        out.append(contentsOf: (facts.osName).utf8)
        let versionLen: UInt32 = UInt32(truncatingIfNeeded: facts.osVersion.utf8.count)
        let versionHigh: UInt8 = (try Checked.narrow(versionLen >> 8 & 255, to: UInt8.self))
        let versionLow: UInt8 = (try Checked.narrow(versionLen & 255, to: UInt8.self))
        out.append(versionHigh)
        out.append(versionLow)
        out.append(contentsOf: (facts.osVersion).utf8)
        let cores: UInt16 = facts.cores
        let coresHigh: UInt8 = (try Checked.narrow(cores >> 8 & 255, to: UInt8.self))
        let coresLow: UInt8 = (try Checked.narrow(cores & 255, to: UInt8.self))
        out.append(coresHigh)
        out.append(coresLow)
        let memory: UInt64 = facts.memory
        var k: UInt64 = 0
        while k < 8 {
            let part: UInt8 = (try Checked.narrow(memory >> (try Checked.mul(8, try Checked.sub(7, k))) & 255, to: UInt8.self))
            out.append(part)
            k = (try Checked.add(k, 1))
        }
        return out
    }
}
