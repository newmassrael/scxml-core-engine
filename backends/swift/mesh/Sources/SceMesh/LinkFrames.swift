// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The link frame (`sce:std/mesh/link_frame`): one message of a link of version `framed` of the
// WebSocket and HTTPS bindings (SCE_MESH.md sections 18.2 and 22.2), an envelope and the member of a
// group the node at the other end of the link forwards it to alone, or none. The frame is written and
// read by the codec generated from the one document; what is here is the rule every reader keeps (the
// Rust core's `frame` module): a frame is read only in the version it names, and only when it is the
// whole message.

import SceForgeRuntime

/// What a link frame carries: the member its envelope is for alone (`nil`, every other member), and
/// the envelope.
public struct Unframed: Equatable, Sendable {
    public let member: String?
    public let envelope: [UInt8]

    public init(member: String?, envelope: [UInt8]) {
        self.member = member
        self.envelope = envelope
    }
}

/// The link frame's rule, once for every Swift reader and writer of it.
public enum LinkFrames {
    /// `envelope` in a frame of version `framed`, for `member` alone or, when it is `nil`, for every
    /// other member of the group the link reaches; `nil` when the envelope or the name is past the
    /// frame's bound for it.
    public static func frame(_ envelope: [UInt8], member: String?) -> [UInt8]? {
        let frame = LinkFrame(version: .framed, envelope: envelope, member: member)
        return encodeToBytes({ sink in try frame.encode(into: &sink) })
    }

    /// The frame `message` is, when it is one whole frame of version `framed`; `nil` otherwise.
    public static func unframe(_ message: [UInt8]) -> Unframed? {
        var cursor = SceCursor(message)
        guard let frame = try? LinkFrame.decode(&cursor), cursor.remaining == 0, frame.version == .framed else {
            return nil
        }
        return Unframed(member: frame.member, envelope: frame.envelope)
    }
}
