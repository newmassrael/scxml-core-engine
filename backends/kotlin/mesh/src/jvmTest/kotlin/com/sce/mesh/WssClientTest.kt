// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE-VERIFIES: mesh-18 mesh-18.1 mesh-18.2 mesh-18.3
//
// The OkHttp client of the WebSocket binding (SCE_MESH.md §18) against a
// real WebSocket server, the Kotlin twin of the Rust binding's socket tests.
// It pins what the client puts on the wire and how it reports the link: the
// path that names the client (§18.1), one link frame per binary message and
// the 1003 close a text message earns (§18.2), and the ready and lost
// edges (§18.3).

package com.sce.mesh

import com.sce.forge.runtime.SceCursor
import com.sce.generated.envelope.Envelope
import com.sce.runtime.StateMachineEngine
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue
import kotlin.test.fail
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import okhttp3.OkHttpClient
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import okio.ByteString.Companion.toByteString

class WssClientTest {
    private val server = MockWebServer()
    private val serverSockets = LinkedBlockingQueue<WebSocket>()
    private val serverReceived = LinkedBlockingQueue<ByteArray>()
    private val serverCloseCodes = LinkedBlockingQueue<Int>()
    private val clientEvents = LinkedBlockingQueue<LinkEvent>()

    /** The server machine's side of the link, as a peer writing and reading envelopes. */
    private val serverListener = object : WebSocketListener() {
        override fun onOpen(webSocket: WebSocket, response: okhttp3.Response) {
            opened += webSocket
            serverSockets += webSocket
        }

        override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
            serverReceived += bytes.toByteArray()
        }

        // Answer a close, so the closing handshake completes and the server
        // can shut down, and keep the status the client closed with.
        override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
            serverCloseCodes += code
            webSocket.close(1000, null)
        }
    }

    /** Every server socket a test opened; OkHttp adds to it from its own thread. */
    private val opened = java.util.concurrent.CopyOnWriteArrayList<WebSocket>()

    @BeforeTest
    fun start() {
        server.start()
    }

    @AfterTest
    fun stop() {
        // A socket a test left open would hold the server's queue open. A
        // server-side socket has no call to cancel, so it is closed; closing
        // one that already is does nothing.
        opened.forEach { it.close(1001, "the test is over") }
        server.close()
    }

    private fun <T> LinkedBlockingQueue<T>.next(): T = poll(5, TimeUnit.SECONDS) ?: fail("nothing within five seconds")

    private class Counting : Environment {
        private var now = 0L
        private var ids = 0

        override fun nowMs(): Long = ++now

        override fun nowUnixMs(): Long = now

        override fun envelopeId(): ByteArray {
            ids += 1
            return ByteArray(16) { ids.toByte() }
        }

        override fun jitterDraw(): Long = 0
    }

    /** The events [this] endpoint queued, which in these tests are all it queued. */
    private fun Endpoint.takeEvents(): List<EngineEvent> =
        takeCalls().map { (it as? EngineCall.Raise ?: error("expected only events, got $it")).event }

    private fun router(machine: String, peer: String): Router =
        Router(machine, 8u, 50).also {
            it.addPeer(
                peer,
                PeerConfig(
                    transport = "wss",
                    buffer = OutboundBuffer(maxPending = 8u, maxAgeMs = 0),
                    retry = null,
                    stampSequence = false,
                    delivery = Delivery(dedup = true, ordered = false),
                    responders = listOf(peer),
                    deadlineMs = null,
                    replyEvents = emptyList(),
                    causal = null,
                ),
            )
        }

    private fun client() = WssClient(
        OkHttpClient(),
        base = server.url("/").toString(),
        own = "client",
        server = "server",
        events = { clientEvents += it },
    )

    private fun request(event: String) = StateMachineEngine.HostSendRequest(
        processorType = MESH_PROCESSOR_TYPE,
        eventName = event,
        target = "#server",
        sendId = "s-1",
        eventData = """{"v":1}""",
    )

    @Test
    fun envelopesCrossARealSocketBothWays() {
        server.enqueue(MockResponse.Builder().webSocketUpgrade(serverListener).build())
        val link = client()
        val endpoint = Endpoint(router("client", "server"), link, Counting())
        link.connect()

        assertEquals(LinkEvent.Ready("server"), clientEvents.next())
        assertEquals("/sce-mesh/2/client", server.takeRequest().url.encodedPath)
        deliver(endpoint, LinkEvent.Ready("server"))

        // Client to server: the core's envelope, in a frame for the group, as the socket carried it.
        endpoint.send(request("go"))
        val frame = LinkFrames.unframe(serverReceived.next()) ?: fail("not a link frame")
        assertEquals(null, frame.member)
        val sent = Envelope.decode(SceCursor(frame.envelope)).valueOr { fail("not an envelope: ${it.error}") }
        assertEquals("go", sent.event_type.text)
        assertEquals("client", sent.source.text)
        assertEquals("s-1", sent.subject?.text)

        // Server to client: an envelope the server machine's core wrote.
        val serverRouter = router("server", "client")
        assertTrue((serverRouter.peerReady("client", 0) as Routed.Done).effects.isEmpty())
        val reply = (serverRouter.send(
            request("done").copy(target = "#client", sendId = ""),
            ByteArray(16) { 9 },
            0,
        ) as Routed.Done).effects.single() as Effect.Transmit
        serverSockets.next().send(framed(reply.bytes, null))
        val received = clientEvents.next()
        assertIs<LinkEvent.Received>(received)
        deliver(endpoint, received)

        val event = endpoint.takeEvents().single()
        assertEquals("done", event.name)
        assertEquals("mesh://server", event.metadata.origin?.address)
        assertTrue(endpoint.takeHostErrors().isEmpty())
        link.close()
    }

    /** [envelope] in a link frame for [member] alone, or for the group, as a binary message. */
    private fun framed(envelope: ByteArray, member: String?): ByteString =
        (LinkFrames.frame(envelope, member) ?: fail("a frame within its bounds")).toByteString()

    /**
     * docs/adr/0085, section 3.4: an answer to one member of a group goes on the link to the
     * server, the group's relay, in a link frame that names the member, and is refused while no
     * link is open. Red if the frame names no member, which the relay would send to the whole
     * group, or the client refuses the answer on an open link.
     */
    @Test
    fun anAnswerToOneMemberGoesToTheRelayInAFrameNamingIt() {
        server.enqueue(MockResponse.Builder().webSocketUpgrade(serverListener).build())
        val link = client()
        val answer = byteArrayOf(1, 2, 3)
        assertEquals(true, link.transmitTo("server", "tablet", answer)?.retryable, "no link is open")
        link.connect()
        assertEquals(LinkEvent.Ready("server"), clientEvents.next())

        assertEquals(null, link.transmitTo("server", "tablet", answer))
        val frame = LinkFrames.unframe(serverReceived.next()) ?: fail("not a link frame")
        assertEquals("tablet", frame.member)
        assertTrue(frame.envelope.contentEquals(answer))
        link.close()
    }

    /**
     * SCE_MESH.md section 18.2: a client forwards nothing, so it takes the envelope of a frame that names no
     * member or names it, drops one for another member, and hands bytes that are no frame to its
     * core as they are. Red if the client takes an envelope the relay meant for another member.
     */
    @Test
    fun aClientTakesOnlyTheFramesForItOrForTheGroup() {
        server.enqueue(MockResponse.Builder().webSocketUpgrade(serverListener).build())
        val link = client()
        link.connect()
        assertEquals(LinkEvent.Ready("server"), clientEvents.next())
        val socket = serverSockets.next()

        socket.send(framed(byteArrayOf(1), "tablet"))
        socket.send(framed(byteArrayOf(2), "client"))
        socket.send(framed(byteArrayOf(3), null))
        socket.send(byteArrayOf(4).toByteString())
        for (expected in listOf(byteArrayOf(2), byteArrayOf(3), byteArrayOf(4))) {
            val received = clientEvents.next()
            assertIs<LinkEvent.Received>(received)
            assertTrue(received.bytes.contentEquals(expected), "got ${received.bytes.toList()}")
        }
        link.close()
    }

    @Test
    fun aRefusedUpgradeIsReportedAsALostLinkNotAReadyOne() {
        server.enqueue(MockResponse.Builder().code(404).build())
        client().connect()
        val event = clientEvents.next()
        assertIs<LinkEvent.Lost>(event)
        assertEquals("server", event.peer)
    }

    @Test
    fun aClosedLinkEndsReadinessAndTheCoreRaisesRowOne() {
        server.enqueue(MockResponse.Builder().webSocketUpgrade(serverListener).build())
        val link = client()
        val endpoint = Endpoint(router("client", "server"), link, Counting())
        link.connect()
        deliver(endpoint, clientEvents.next())

        serverSockets.next().close(1000, "the server is done")
        val lost = clientEvents.next()
        assertIs<LinkEvent.Lost>(lost)
        deliver(endpoint, lost)
        assertEquals(
            """{"errorName":"communication","reason":"transportUnavailable","target":"server","transport":"wss"}""",
            endpoint.takeEvents().single().metadata.data,
        )
    }

    @Test
    fun aTextMessageIsAProtocolErrorClosedWithStatus1003() {
        server.enqueue(MockResponse.Builder().webSocketUpgrade(serverListener).build())
        client().connect()
        assertEquals(LinkEvent.Ready("server"), clientEvents.next())

        // An envelope is a binary message; text is not one (§18.2).
        serverSockets.next().send("this is text, not an envelope")

        val lost = clientEvents.next()
        assertIs<LinkEvent.Lost>(lost)
        assertEquals("server", lost.peer)
        assertEquals(1003, serverCloseCodes.next())
    }

    @Test
    fun aNameThatIsNotAPathSegmentCannotDial() {
        val refused = runCatching {
            WssClient(OkHttpClient(), server.url("/").toString(), "a/b", "server") {}
        }
        assertTrue(refused.isFailure)
    }
}
