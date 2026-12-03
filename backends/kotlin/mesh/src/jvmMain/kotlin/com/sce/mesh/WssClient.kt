// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The WebSocket binding's client (SCE_MESH.md §mesh-18) over OkHttp: the
// socket plumbing between one server link and the router core, and nothing
// else. It dials `<base>/sce-mesh/2/<own>`, writes each envelope in a link
// frame (§mesh-18.2), reports what happens on the link as [LinkEvent]s, and is
// the [Transport] the core's sends reach the socket through. It is the Kotlin
// row of the implementations table (§mesh-18.4), which lists a client and no
// server.
//
// OkHttp calls back on its own threads, so [events] runs there; the host
// posts each event to the thread that steps its engine and calls [deliver]
// there, which keeps the endpoint confined to that thread.

package com.sce.mesh

import java.time.Duration
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import okio.ByteString.Companion.toByteString

/** The keepalive interval when the deployment sets none (SCE_MESH.md §mesh-18.3). */
val DEFAULT_KEEPALIVE: Duration = Duration.ofSeconds(30)

/**
 * One link to the server machine [server] at [base] (a `ws://` or `wss://`
 * URL before the binding's path), as the machine [own]. [client] is the host's
 * OkHttp client — its TLS settings and interceptors (an authentication header,
 * §mesh-18.1) are the link's; this adds only the keepalive ping.
 */
class WssClient(
    client: OkHttpClient,
    private val base: String,
    private val own: String,
    private val server: String,
    keepalive: Duration = DEFAULT_KEEPALIVE,
    private val events: (LinkEvent) -> Unit,
) : Transport {
    init {
        require(isPathSegment(own)) { "'$own' is not a path segment as it stands (SCE_MESH.md §mesh-18.1)" }
    }

    // OkHttp pings on this interval and fails the socket when a pong does not
    // come back within it (§mesh-18.3).
    private val http = client.newBuilder().pingInterval(keepalive).build()
    private val lock = Any()

    /** The socket last dialled, open or not; callbacks from an older one are ignored. */
    private var current: WebSocket? = null

    /** Whether [current] completed its upgrade. */
    private var open = false

    /**
     * A message handed to OkHttp: its size on the wire, and the envelope a
     * closing link tells back unsent with the sends of it made before
     * (docs/adr/0181, D12), `null` for an answer to one member of a causal
     * group, which is never sent again nor raised (docs/adr/0085, section 3.4).
     */
    private class Handed(val size: Int, val unsent: Left?)

    /** An envelope a closing link tells back, and the sends of it made before the one it left on. */
    private class Left(val envelope: ByteArray, val attempts: Attempts)

    /**
     * What this link handed OkHttp and OkHttp may not have written yet, oldest
     * first. OkHttp keeps its own outgoing queue and never hands a message
     * back, but it reports the bytes still in it ([WebSocket.queueSize]), and
     * those are the newest messages — so the tail of this list whose sizes
     * add up to that count is what a closing link leaves unwritten.
     */
    private val handed = ArrayDeque<Handed>()
    private var handedBytes = 0L

    /** Dial the server. A client reconnects by calling this again, on its own backoff (§mesh-18.3). */
    fun connect() {
        val url = base.trimEnd('/') + WSS_PATH_PREFIX + own
        synchronized(lock) {
            open = false
            current = http.newWebSocket(Request.Builder().url(url).build(), Listener())
        }
    }

    /** Close the link as a client going away; its loss is reported as any other. */
    fun close() {
        synchronized(lock) { current }?.close(1001, "the client is going away")
    }

    /**
     * An envelope for the server, or for every other member of the group it
     * realises: a frame that names no member.
     */
    override fun transmit(peer: String, bytes: ByteArray): TransportFailure? = transmitAttempt(peer, bytes, Attempts())

    /**
     * As [transmit], with the sends of the envelope made before this one, which a closing link
     * tells back with it (docs/adr/0181, D12).
     */
    override fun transmitAttempt(peer: String, bytes: ByteArray, attempts: Attempts): TransportFailure? =
        send(peer, null, bytes, attempts)

    /**
     * The answer to a causal vector, to the one member [member] of the group
     * the server realises (docs/adr/0085, section 3.4): on the link to the
     * server, the group's relay, which every member dialled by the group's
     * name, in a link frame that names the member (§mesh-18.2). The relay
     * forwards it over that member's link alone, and the member reads it under
     * the group's name.
     */
    override fun transmitTo(peer: String, member: String, bytes: ByteArray): TransportFailure? =
        send(peer, member, bytes, null)

    /**
     * Write [envelope] on the link in a frame for [member] alone, or for the group when it is
     * `null`; [attempts] are what a closing link tells back with an envelope for the group.
     */
    private fun send(peer: String, member: String?, envelope: ByteArray, attempts: Attempts?): TransportFailure? {
        val message = LinkFrames.frame(envelope, member)
            ?: return TransportFailure(
                retryable = false,
                message = "the envelope to $peer is larger than a link frame holds",
            )
        synchronized(lock) {
            val socket = current?.takeIf { open }
                ?: return TransportFailure(retryable = true, message = "no link to $peer")
            if (!socket.send(message.toByteString())) {
                return TransportFailure(retryable = true, message = "the link to $peer closed")
            }
            prune(socket)
            val unsent = if (member == null && attempts != null) Left(envelope, attempts) else null
            handed.addLast(Handed(message.size, unsent))
            handedBytes += message.size
            return null
        }
    }

    /** Forget the messages OkHttp has written: everything but the unwritten tail. */
    private fun prune(open: WebSocket) {
        val unwritten = open.queueSize()
        while (handed.isNotEmpty() && handedBytes - handed.first().size >= unwritten) {
            handedBytes -= handed.removeFirst().size
        }
    }

    /**
     * The link ended — or never opened, when the upgrade was refused: report
     * what it left unwritten, then the loss, once.
     */
    private fun lost(webSocket: WebSocket, reason: String) {
        val unsent = synchronized(lock) {
            if (current !== webSocket) return
            current = null
            open = false
            prune(webSocket)
            // What `prune` kept is at least the unwritten tail; a message
            // partly written counts as unsent, since the peer cannot read it.
            handed.mapNotNull { it.unsent }.also {
                handed.clear()
                handedBytes = 0
            }
        }
        for (left in unsent) events(LinkEvent.Unsent(server, left.envelope, left.attempts))
        events(LinkEvent.Lost(server, reason))
    }

    private inner class Listener : WebSocketListener() {
        override fun onOpen(webSocket: WebSocket, response: Response) {
            synchronized(lock) {
                if (current !== webSocket) return
                open = true
                handed.clear()
                handedBytes = 0
            }
            events(LinkEvent.Ready(server))
        }

        /**
         * §mesh-18.2: the envelope of a frame that names no member, or names
         * this machine; a client forwards nothing, so one for another member is
         * not its to take. Bytes that are no frame reach the core as they are,
         * which reports them as an envelope that does not decode.
         */
        override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
            if (!synchronized(lock) { current === webSocket && open }) return
            val message = bytes.toByteArray()
            val unframed = LinkFrames.unframe(message)
            when {
                unframed == null -> events(LinkEvent.Received(server, message))
                unframed.member == null || unframed.member == own ->
                    events(LinkEvent.Received(server, unframed.envelope))
            }
        }

        // §mesh-18.2: text is not an envelope.
        override fun onMessage(webSocket: WebSocket, text: String) {
            webSocket.close(1003, "an envelope is a binary message")
            lost(webSocket, "the peer sent a text message")
        }

        override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
            webSocket.close(1000, null)
            lost(webSocket, "the peer closed the link ($code)")
        }

        override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
            lost(webSocket, "the link closed ($code)")
        }

        override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
            val why = response?.let { "the upgrade was answered ${it.code}" } ?: (t.message ?: t.toString())
            lost(webSocket, why)
        }
    }
}
