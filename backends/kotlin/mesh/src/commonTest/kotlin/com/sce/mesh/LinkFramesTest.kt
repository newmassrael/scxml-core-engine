// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The link frame's rule (SCE_MESH.md section 18.2), the Kotlin twin of the Rust
// core's `frame` tests.

package com.sce.mesh

import com.sce.forge.runtime.SceCursor
import com.sce.generated.envelope.Envelope
import com.sce.generated.envelope.EnvelopeIdBytes
import com.sce.generated.envelope.EnvelopeSourceText
import com.sce.generated.link_frame.LinkFrame
import com.sce.generated.link_frame.LinkFrameEnvelopeBytes
import com.sce.generated.link_version.LinkVersion
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

class LinkFramesTest {
    /** A frame is read back as it was written. Red if [LinkFrames.frame] drops the member. */
    @Test
    fun aFrameIsReadBackAsItWasWritten() {
        val toBob = assertNotNull(LinkFrames.unframe(assertNotNull(LinkFrames.frame(byteArrayOf(1, 2), "bob"))))
        assertEquals("bob", toBob.member)
        assertContentEquals(byteArrayOf(1, 2), toBob.envelope)
        val toAll = assertNotNull(LinkFrames.unframe(assertNotNull(LinkFrames.frame(byteArrayOf(3), null))))
        assertNull(toAll.member)
        assertContentEquals(byteArrayOf(3), toAll.envelope)
    }

    /**
     * A frame of another version, one with bytes after it, and an envelope are
     * no frame. Red if a frame is read whatever its version, or an envelope as a
     * frame.
     */
    @Test
    fun aFrameOfAnotherVersionOrAnEnvelopeIsNoFrame() {
        val bare = assertNotNull(
            LinkFrame(version = LinkVersion.BARE, envelope = assertNotNull(LinkFrameEnvelopeBytes.of(byteArrayOf(1))))
                .encodeToByteArray(),
        )
        assertNull(LinkFrames.unframe(bare))
        assertNull(LinkFrames.unframe(assertNotNull(LinkFrames.frame(byteArrayOf(1), null)) + byteArrayOf(0)))
        val envelope = assertNotNull(
            Envelope(
                id = assertNotNull(EnvelopeIdBytes.of(ByteArray(16) { 7 })),
                source = assertNotNull(EnvelopeSourceText.of("alice")),
            ).encodeToByteArray(),
        )
        assertNull(LinkFrames.unframe(envelope))
        assertNotNull(Envelope.decode(SceCursor(envelope)).valueOrNull())
    }
}
