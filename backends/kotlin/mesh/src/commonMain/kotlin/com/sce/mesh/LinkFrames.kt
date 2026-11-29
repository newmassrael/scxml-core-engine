// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The link frame (`sce:std/mesh/link_frame`): one message of a link of version
// `framed` of the WebSocket and HTTPS bindings (SCE_MESH.md sections 18.2 and
// 22.2), an envelope and the member of a group the node at the other end of the
// link forwards it to alone, or none. The frame is written and read by the codec
// generated from the one document; what is here is the rule every reader keeps
// (the Rust core's `frame` module): a frame is read only in the version it
// names, and only when it is the whole message.

package com.sce.mesh

import com.sce.forge.runtime.SceCursor
import com.sce.generated.link_frame.LinkFrame
import com.sce.generated.link_frame.LinkFrameEnvelopeBytes
import com.sce.generated.link_frame.LinkFrameMemberText
import com.sce.generated.link_version.LinkVersion

/** What a link frame carries: the member its envelope is for alone (`null`, every other member), and the envelope. */
class Unframed(val member: String?, val envelope: ByteArray)

object LinkFrames {
    /**
     * [envelope] in a frame of version `framed`, for [member] alone or, when it
     * is `null`, for every other member of the group the link reaches; `null`
     * when the envelope or the name is past the frame's bound for it.
     */
    fun frame(envelope: ByteArray, member: String?): ByteArray? {
        val frame = LinkFrame(
            version = LinkVersion.FRAMED,
            envelope = LinkFrameEnvelopeBytes.of(envelope) ?: return null,
            member = member?.let { LinkFrameMemberText.of(it) ?: return null },
        )
        return frame.encodeToByteArray()
    }

    /** The frame [message] is, when it is one whole frame of version `framed`; `null` otherwise. */
    fun unframe(message: ByteArray): Unframed? {
        val cursor = SceCursor(message)
        val frame = LinkFrame.decode(cursor).valueOrNull() ?: return null
        if (cursor.remaining() != 0 || frame.version != LinkVersion.FRAMED) return null
        return Unframed(frame.member?.text, frame.envelope.bytes)
    }
}
