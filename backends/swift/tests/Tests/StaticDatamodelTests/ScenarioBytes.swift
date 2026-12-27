// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// A replay scenario as the Swift replays read it (docs/SCE_ACCEPTED_SUBSET.md §2.18, "A replay
// scenario"; sce-build/crates/emit/src/scenario_replay.rs). A byte string is written `{"hex": "<digits>"}`,
// two hexadecimal digits a byte, either case, and a machine's wire writes one as the text of its
// bytes, each byte the character of that code point: a scenario is read into that spelling as it is
// read, every value but its `deployment`, which is the text of a configuration file and is handed to
// the machine's reader as it is. A replay then hands a step's data to the machine, and compares what
// it holds, as the wire writes them, with no type in hand. Shared by the replays of the static
// scenarios (Replay.swift) and of the host feature scenarios (HostFeaturesTests.swift).

import Foundation
import SceRuntime

/// Why a byte string a scenario states is not read.
struct ScenarioBytesError: Error, CustomStringConvertible {
    let description: String
}

/// The wire's text of the bytes `digits` writes, two hexadecimal digits a byte: each byte the
/// character of that code point. Digits that are not two a byte are refused: the vocabulary refuses
/// the scenario (`bytes-hex`), and a replay that went on would hold the machine to a value nobody
/// meant.
func wireText(_ digits: String) throws -> String {
    let units = Array(digits.utf8)
    guard units.count % 2 == 0 else {
        throw ScenarioBytesError(
            description: "a byte string's hex is two digits a byte, and '\(digits)' is an odd number of digits")
    }
    func digit(_ unit: UInt8) throws -> UInt8 {
        switch unit {
        case UInt8(ascii: "0")...UInt8(ascii: "9"): return unit - UInt8(ascii: "0")
        case UInt8(ascii: "a")...UInt8(ascii: "f"): return unit - UInt8(ascii: "a") + 10
        case UInt8(ascii: "A")...UInt8(ascii: "F"): return unit - UInt8(ascii: "A") + 10
        default: throw ScenarioBytesError(description: "'\(digits)' holds a pair that is no hexadecimal byte")
        }
    }
    var text = String.UnicodeScalarView()
    var at = 0
    while at < units.count {
        let high = try digit(units[at])
        let low = try digit(units[at + 1])
        text.append(Unicode.Scalar(high * 16 + low))
        at += 2
    }
    return String(text)
}

/// `value` with every byte string in it, an object whose one member is `hex`, written as the
/// machine's wire writes one (`wireText`).
func bytesAsWire(_ value: JSONValue) throws -> JSONValue {
    switch value {
    case .object(let members):
        if members.count == 1, members[0].key == "hex" {
            guard case .text(let digits) = members[0].value else {
                throw ScenarioBytesError(description: "a byte string's hex is a text of hexadecimal digits")
            }
            let text = try wireText(digits)
            return .text(text)
        }
        var read: [(key: String, value: JSONValue)] = []
        for member in members {
            let value = try bytesAsWire(member.value)
            read.append((key: member.key, value: value))
        }
        return .object(read)
    case .array(let items):
        let read = try items.map(bytesAsWire)
        return .array(read)
    default:
        return value
    }
}

/// The scenario of the file at `path`, every byte string it states outside its `deployment`
/// written as the machine's wire writes one.
func readScenario(_ path: String) throws -> JSONValue {
    let scenario = try parseJSON(String(contentsOfFile: path, encoding: .utf8))
    guard case .object(let members) = scenario else {
        return try bytesAsWire(scenario)
    }
    var read: [(key: String, value: JSONValue)] = []
    for member in members {
        if member.key == "deployment" {
            read.append(member)
        } else {
            let value = try bytesAsWire(member.value)
            read.append((key: member.key, value: value))
        }
    }
    return .object(read)
}
