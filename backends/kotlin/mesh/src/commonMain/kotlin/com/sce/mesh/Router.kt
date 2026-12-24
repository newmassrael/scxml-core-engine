// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The router core: one machine's Mesh endpoint, joining the send half
// ([Outbound]) and the receive half ([Inbound]) to the engine's
// host-processor surface. The Kotlin twin of backends/rust/mesh/src/router.rs.
//
// Sans-IO: every call answers with [Effect]s and the host performs them — it
// owns the transport, the clock and the randomness an envelope id needs, the
// shape SCE_MESH.md §mesh-6.4 gives a transport: the transport moves bytes,
// the core decides.

package com.sce.mesh

import com.sce.forge.runtime.AlgorithmError
import com.sce.forge.runtime.AlgorithmResult
import com.sce.forge.runtime.SceCursor
import com.sce.generated.envelope.Envelope
import com.sce.generated.envelope.EnvelopeCausalPartnerBytes
import com.sce.generated.envelope.EnvelopeDataBytes
import com.sce.generated.envelope.EnvelopeEventTypeText
import com.sce.generated.envelope.EnvelopeIdBytes
import com.sce.generated.envelope.EnvelopeInvokeIdBytes
import com.sce.generated.envelope.EnvelopeSourceText
import com.sce.generated.envelope.EnvelopeSubjectText
import com.sce.generated.pattern_kind.PatternKind
import com.sce.generated.payload_codec.PayloadCodec
import com.sce.generated.rpc_status.RpcStatus
import com.sce.runtime.StateMachineEngine

/** What deployment says about one peer this machine talks to. */
data class PeerConfig(
    /** The binding's transport kind (`"wss"`, `"custom_tcp"`, ...): the `transport` column of its §mesh-16.7 rows. */
    val transport: String,
    /** deploy.yaml's `outbound_buffer:` section, or `null` when the machine declares none and every send is dispatched directly (§mesh-10.10). */
    val buffer: OutboundBuffer?,
    /** deploy.yaml's `retry` block, if the binding has one (§mesh-10.10). */
    val retry: RetryPolicy?,
    /**
     * Whether envelopes TO this peer carry a `sequence_no`: `ordering: required` on a transport that does not order
     * (§mesh-10.6.3). Only the envelopes the receiver orders take one ([sequenced]); a reply goes unnumbered.
     */
    val stampSequence: Boolean,
    /** How envelopes FROM this peer are delivered (§mesh-10.5, §mesh-10.6). */
    val delivery: Delivery,
    /** The machines whose reply may answer a request sent to this peer — the binding's `reply_from:`, or the peer alone (§mesh-14.6). Never empty. */
    val responders: List<String>,
    /** deploy.yaml's binding-level request deadline, which a request to this peer takes when it carries no `_mesh_deadline_ms`; `null` lets it wait for its reply indefinitely (§mesh-9.5). */
    val deadlineMs: Long?,
    /**
     * The events this machine sends to the peer as replies (`service.response.*`, §mesh-8.1). One goes out as
     * `RpcReply` with the invokeid of the request being handled, which is how the requester matches it
     * (§mesh-10.7); every other send is `FireForget`.
     */
    val replyEvents: List<String>,
    /**
     * The causal group this binding is the route of (docs/adr/0085, section 3.2), or `null` for the
     * per-source rules. A causal peer's changes go through its causal layer ([Router.startCausal]),
     * which then replaces the duplicate window and the sequence buffer for it.
     */
    val causal: CausalGroup?,
) {
    /**
     * Whether the link of this binding names the machine that sent what arrives on it, so that an
     * envelope whose `source` names another machine is refused ([RouterError.SourceNotLink],
     * SCE_MESH.md section 10.9, invariant 10). Every transport a host core serves joins this
     * machine to one peer per link and tells the core that peer's name, which the host
     * authenticated (`wss` by the path, or the URL the client dialed, section 18.1). So does every
     * binding but a causal route, which is a group: a member's change reaches a copy through any
     * member or relay as its author wrote it (§mesh-10.12). The Rust core's
     * `PeerConfig::link_names_sender`.
     */
    val linkNamesSender: Boolean
        get() = causal == null
}

/** One thing the host must do. */
sealed class Effect {
    /** Hand [bytes] to the transport bound to [peer]. */
    class Transmit(val peer: String, val bytes: ByteArray) : Effect()

    /**
     * Raise [event] on the engine's external queue with [data] as
     * `_event.data`; [source] is the machine that sent it, [sendId] the id
     * its `<send>` carried (§mesh-10.7: the envelope's `subject`), and
     * [invokeId] the request's wire invokeid as RFC 4122 text when the envelope is an
     * `RpcRequest` — the one field that comes back on the reply (§mesh-10.7).
     */
    data class Deliver(
        val event: String,
        val data: String,
        val source: String,
        val sendId: String?,
        val invokeId: String?,
    ) : Effect()

    /** Raise `error.communication` with this §mesh-16.7 row; [peer] names the binding it is about, when there is one. */
    data class Raise(val peer: String?, val signal: Signal) : Effect()

    /**
     * End the start [token] of the SCXML invocation [invokeId] with
     * `done.invoke.<invokeId>`: [data] is the reply's payload text and [source]
     * the machine that answered, whose `mesh://<source>` is the event's
     * `_event.origin` (§mesh-9.5).
     */
    data class Complete(val invokeId: String, val token: Long, val data: String, val source: String) : Effect()

    /**
     * End it with `error.invoke.<invokeId>` instead: [data] is the §mesh-10.7.1
     * `errorName: "invoke"` object, and [source] the machine that answered —
     * `null` when the requester's own deadline ended it.
     */
    data class Fail(val invokeId: String, val token: Long, val data: String, val source: String?) : Effect()

    /**
     * A change the document sent to the causal peer [peer] was accepted and
     * tagged with [dot] (docs/adr/0085, section 3, "offer and verdict"). The
     * host records it with its dot in the copy's journal, then calls
     * [Router.committed]; nothing of it leaves before.
     */
    data class Accepted(val peer: String, val dot: Dot) : Effect()

    /**
     * A change the document sent to the causal peer [peer] was refused: it
     * took no number and no copy takes it in. The host tells the copy, which
     * tells `noRoomForHistory`.
     */
    data class Refused(val peer: String, val refusal: Refusal) : Effect()

    /**
     * The causal peer [peer] is owed this copy's `causalVector`, its link
     * having come back or its period having passed. The host draws an
     * envelope id and calls [Router.announce].
     */
    data class AnnounceDue(val peer: String) : Effect()

    /**
     * Hand [bytes] to the transport bound to the causal peer [peer], a group,
     * for its one member [member]: the machine whose `causalVector` they answer
     * (docs/adr/0085, section 3.4), so that a repair reaches the copy that
     * asked for it and no other ([Transport.transmitTo]). A lost one is asked
     * for again by that copy's next vector, so the host neither retries it nor
     * raises its loss.
     */
    class TransmitTo(val peer: String, val member: String, val bytes: ByteArray) : Effect()
}

/** What became of a request [Router.invoke] was handed. */
sealed class Invoked {
    /** It is on its way (or queued for its peer); its answer arrives later as [Effect.Complete] or [Effect.Fail]. */
    class Started(val effects: List<Effect>) : Invoked()

    /**
     * It could not reach the wire, so the invocation never starts: the host
     * refuses it with this `_event.data`, and the engine raises
     * `error.execution` (§mesh-9.5's pre-envelope tier).
     */
    data class Refused(val data: String) : Invoked()

    /** Only the host can act on it (see [RouterError]). */
    data class Failed(val error: RouterError) : Invoked()
}

/** Why the router could not do what the host asked. None of these is a §mesh-16.7 row: each is the host's to act on. */
sealed class RouterError {
    /** The host handed [Router.send] a target that is not a Mesh peer reference (see [meshPeer]). */
    data class NotMeshTarget(val target: String) : RouterError()

    /** The host named a peer it never bound with [Router.addPeer]. */
    data class UnknownPeer(val peer: String) : RouterError()

    /**
     * An envelope arrived on the link of [peer] naming another machine, [source], as its sender, and
     * was dropped: the link names the machine the host authenticated at its other end, and an
     * envelope's `source` is only what its writer wrote (SCE_MESH.md section 10.9, invariant 10).
     * Nothing the router keeps by sender saw it, and the machine was not told. Never refused on a
     * causal route ([PeerConfig.linkNamesSender]).
     */
    data class SourceNotLink(val peer: String, val source: String) : RouterError()

    /** A standard rule refused its input: a sequence at the `ULong` maximum, or a clock that cannot be subtracted. */
    data class Rule(val error: AlgorithmError) : RouterError()

    /** The envelope could not be written within the bounds its document declares. */
    data object Encode : RouterError()

    /** A Mesh request reached [Router.invoke] without a reserved param the build always gives it. */
    data class MissingParam(val name: String) : RouterError()

    /** A reserved param's value is not what the build writes there. */
    data class BadParam(val name: String, val value: String) : RouterError()

    /** An event arrived on a link that may not deliver it, and was dropped before the machine was told ([Endpoint.forbidEventsFrom]). */
    data class EventForbidden(val peer: String, val event: String) : RouterError()

    /** An event arrived that the host's [EventAdmission] did not admit, and was dropped before the machine was told; [reason] is its word for it. */
    data class EventNotAdmitted(val peer: String, val event: String, val reason: String) : RouterError()

    /** An event the machine sent was not sent: the host's [Sealer] said it must not leave; [reason] is its word for it. */
    data class EventNotSealed(val target: String, val event: String, val reason: String) : RouterError()

    /** The host asked for the causal layer of a peer whose binding is not causal. */
    data class NotCausal(val peer: String) : RouterError()

    /** A causal peer was used before the host started its causal layer ([Router.startCausal]). */
    data class CausalNotStarted(val peer: String) : RouterError()
}

/** A router call's answer: the effects to perform, or why there are none. */
sealed class Routed {
    class Done(val effects: List<Effect>) : Routed()

    data class Refused(val error: RouterError) : Routed()
}

/**
 * The peer a `<send target>` names, when it names one — the runtime's
 * predicate, so the router and a generated send site's choice to reach it are
 * one answer rather than two copies of it.
 */
fun meshPeer(target: String): String? = com.sce.runtime.SendHelper.meshPeer(target)

/**
 * One machine's Mesh endpoint, with the receive side's dedup window and gap
 * timeout (deploy.yaml `window_size`, `gap_timeout_ms`).
 */
class Router(val machine: String, dedupWindow: UInt, gapTimeoutMs: Long) {
    private class Peer(val config: PeerConfig) {
        val outbound = Outbound(config.buffer)
        var nextSequence: ULong = FIRST_SEQUENCE

        /** The causal layer of a causal peer, once the host started it. */
        var causal: Causal? = null
    }

    /** A causal peer's layer and when it last announced its vector. */
    private class Causal(val layer: CausalLayer<ByteArray>, val announceEveryMs: Long) {
        var announcedMs: Long? = null
    }

    private val inbound = Inbound(dedupWindow, gapTimeoutMs)
    private val peers = mutableMapOf<String, Peer>()
    private val requests = Correlation()

    /** Bind [peer] — the name a document writes as `#peer`. */
    fun addPeer(peer: String, config: PeerConfig) {
        peers[peer] = Peer(config)
    }

    /**
     * Start the causal layer of the causal peer [peer] (docs/adr/0085,
     * sections 3.2 and 3.3): [start] is the incarnation the host read from the
     * copy's journal, or a new one; [room] the most changes the layer may hold
     * not yet stable; [announceEveryMs] the period of its `causalVector`. A
     * send to a causal peer before this is refused. `null` when it started.
     */
    fun startCausal(peer: String, start: CausalStart, room: Int, announceEveryMs: Long): RouterError? {
        val bound = peers[peer] ?: return RouterError.UnknownPeer(peer)
        val group = bound.config.causal ?: return RouterError.NotCausal(peer)
        // §mesh-10.12, what a host does: the peer's layer begins from the
        // incarnation the host read from the copy's journal, or a new one.
        bound.causal =Causal(CausalLayer(group, start, room), announceEveryMs)
        return null
    }

    /** The causal layer of [peer], for the host to read (its replica, its delivered vector, what it holds). */
    fun causalLayer(peer: String): CausalLayer<ByteArray>? = peers[peer]?.causal?.layer

    /**
     * The host committed the journal record of [dot], a change of the causal
     * peer [peer]: what it releases goes to that peer's send half.
     */
    fun committed(peer: String, dot: Dot, nowMs: Long): Routed {
        val bound = peers[peer] ?: return Routed.Refused(RouterError.UnknownPeer(peer))
        val causal = bound.causal ?: return Routed.Refused(notStarted(peer, bound))
        return Routed.Done(causal.layer.committed(dot).flatMap { dispatch(peer, bound, it, nowMs) })
    }

    /**
     * Send this copy's `causalVector` to the causal peer [peer] (pattern 23:
     * the epoch and its delivered vector, keys 19 and 20, and the repair
     * partner it names, key 22). [id] is the envelope id the host drew. Each
     * vector is one step of the partner's rotation (docs/adr/0085, section
     * 3.4).
     */
    fun announce(peer: String, id: ByteArray, nowMs: Long): Routed {
        val bound = peers[peer] ?: return Routed.Refused(RouterError.UnknownPeer(peer))
        val causal = bound.causal ?: return Routed.Refused(notStarted(peer, bound))
        val tag = causal.layer.summary()
        val partner = causal.layer.nextPartner()
        causal.announcedMs = nowMs
        // Each entry is made in the class of its bound (docs/adr/0081 §2): one
        // past it is an envelope that cannot be written.
        val envelope = Envelope(
            id = EnvelopeIdBytes.of(id) ?: return Routed.Refused(RouterError.Encode),
            source = EnvelopeSourceText.of(machine) ?: return Routed.Refused(RouterError.Encode),
            // A `causalVector` names no event: the empty text.
            event_type = EnvelopeEventTypeText.fewest(),
            pattern = PatternKind.CAUSAL_VECTOR,
            datacontenttype = PayloadCodec.NONE,
            causal_partner = partner?.let {
                EnvelopeCausalPartnerBytes.of(it.toBytes()) ?: return Routed.Refused(RouterError.Encode)
            },
        )
        val bytes = stamp(envelope, tag)?.encodeToByteArray() ?: return Routed.Refused(RouterError.Encode)
        return Routed.Done(dispatch(peer, bound, bytes, nowMs))
    }

    /** Why [peer], bound as [bound], has no causal layer to use. */
    private fun notStarted(peer: String, bound: Peer): RouterError =
        if (bound.config.causal == null) RouterError.NotCausal(peer) else RouterError.CausalNotStarted(peer)

    /** The retry policy the host applies when a transmission to [peer] fails. */
    fun retryPolicy(peer: String): RetryPolicy? = peers[peer]?.config?.retry

    /**
     * The binding a raised row names: the peer an [Effect.Raise] carries, with
     * the transport the deployment bound it to. A peer the deployment never
     * bound is named with no transport.
     */
    fun binding(peer: String?): Binding? = peer?.let { Binding(it, peers[it]?.config?.transport) }

    /**
     * Perform a `<send target="#peer">` the engine handed the host. [id] is the
     * envelope id the host drew (a UUID v7), [nowMs] its monotonic clock. A
     * Mesh target this router has no binding for is unreachable, and says so
     * as §mesh-16.7 row 1.
     */
    fun send(request: StateMachineEngine.HostSendRequest, id: ByteArray, nowMs: Long): Routed {
        val peerName = meshPeer(request.target) ?: return Routed.Refused(RouterError.NotMeshTarget(request.target))
        val peer = peers[peerName]
            ?: return Routed.Done(listOf(Effect.Raise(peerName, Signal.TransportUnavailable)))
        // §mesh-8.1, §mesh-10.7: a reply the deployment names for this peer goes
        // out as `RpcReply`, carrying the invokeid of the request the document
        // was handling when it sent it — the one field that makes the round
        // trip. A reply sent with no request current carries none, and the
        // requester delivers it as the event it names.
        val reply = request.eventName in peer.config.replyEvents
        // Each entry is made in the class of its bound (docs/adr/0081 §2): one
        // past it is an envelope that cannot be written.
        val unwritable = Routed.Refused(RouterError.Encode)
        val envelope = Envelope(
            id = EnvelopeIdBytes.of(id) ?: return unwritable,
            source = EnvelopeSourceText.of(machine) ?: return unwritable,
            event_type = EnvelopeEventTypeText.of(request.eventName) ?: return unwritable,
            pattern = if (reply) PatternKind.RPC_REPLY else PatternKind.FIRE_FORGET,
            datacontenttype = payloadCodec(request.eventData),
            data = EnvelopeDataBytes.of(request.eventData.encodeToByteArray()) ?: return unwritable,
            // §mesh-10.7: the receiver's `_event.sendid` is the envelope's `subject`.
            subject = request.sendId.ifEmpty { null }?.let { EnvelopeSubjectText.of(it) ?: return unwritable },
            invoke_id = if (reply) {
                parseUuidText(request.invokeId)?.let { EnvelopeInvokeIdBytes.of(it) ?: return unwritable }
            } else {
                null
            },
            rpc_status = if (reply) RpcStatus.OK else null,
        )
        if (peer.config.causal != null) return offer(peerName, peer, envelope)
        return transmit(peerName, peer, envelope, nowMs)?.let { Routed.Done(it) }
            ?: Routed.Refused(RouterError.Encode)
    }

    /**
     * Offer [envelope] to the causal layer of [peerName] (docs/adr/0085,
     * section 3, "offer and verdict"): the verdict is the host's to act on,
     * and nothing leaves before the host commits an accepted change's journal
     * record.
     */
    private fun offer(peerName: String, peer: Peer, envelope: Envelope): Routed {
        val causal = peer.causal ?: return Routed.Refused(notStarted(peerName, peer))
        val verdict = when (val offered = causal.layer.offer { tag -> stamp(envelope, tag)?.encodeToByteArray() }) {
            Offered.Unbuilt -> return Routed.Refused(RouterError.Encode)
            is Offered.Failed -> return Routed.Refused(RouterError.Rule(offered.error))
            is Offered.Answered -> offered.verdict
        }
        val effect = when (verdict) {
            is Verdict.Accepted -> Effect.Accepted(peerName, verdict.dot)
            is Verdict.Refused -> Effect.Refused(peerName, verdict.refusal)
        }
        return Routed.Done(listOf(effect))
    }

    /**
     * Start an `<invoke type="sce:mesh-rpc">` the engine handed the host
     * (§mesh-9.5): write its `RpcRequest` and keep it until its reply, its
     * deadline or its cancellation ends it.
     *
     * [wireId] is the `invoke_id` the host minted for this invocation and [id]
     * the envelope's own id — two UUID v7s, so correlation and dedup never
     * share a key. [nowMs] is the host's monotonic clock, which the deadline is
     * kept against, and [nowUnixMs] its wall clock, which the wire's
     * `deadline_unix_ms` is written in.
     *
     * A target that names no Mesh peer, or one this router has no binding for,
     * cannot reach the wire: the invocation is [Invoked.Refused].
     */
    fun invoke(
        request: StateMachineEngine.HostInvokeRequest,
        wireId: ByteArray,
        id: ByteArray,
        nowMs: Long,
        nowUnixMs: Long,
    ): Invoked {
        val peerName = meshPeer(request.src)
            ?: return Invoked.Refused(srcNotFoundData("'${request.src}' names no Mesh peer"))
        val peer = peers[peerName] ?: return Invoked.Refused(srcNotFoundData("no binding for '#$peerName'"))
        val event = request.params[MESH_EVENT_PARAM]?.firstOrNull()
            ?: return Invoked.Failed(RouterError.MissingParam(MESH_EVENT_PARAM))
        // §mesh-9.5 deadline precedence: the invoke's own param, else the binding's, else none.
        val deadlineMs = when (val text = request.params[MESH_DEADLINE_PARAM]?.firstOrNull()) {
            null -> peer.config.deadlineMs
            // Read as the Rust core reads it — any u64 — and held as a Long,
            // beyond which no deadline is distinguishable from none.
            else -> text.toULongOrNull()?.let { minOf(it, Long.MAX_VALUE.toULong()).toLong() }
                ?: return Invoked.Failed(RouterError.BadParam(MESH_DEADLINE_PARAM, text))
        }
        // Each entry is made in the class of its bound (docs/adr/0081 §2): one
        // past it is an envelope that cannot be written.
        val unwritable = Invoked.Failed(RouterError.Encode)
        val envelope = Envelope(
            id = EnvelopeIdBytes.of(id) ?: return unwritable,
            source = EnvelopeSourceText.of(machine) ?: return unwritable,
            event_type = EnvelopeEventTypeText.of(event) ?: return unwritable,
            pattern = PatternKind.RPC_REQUEST,
            datacontenttype = payloadCodec(request.eventData),
            data = EnvelopeDataBytes.of(request.eventData.encodeToByteArray()) ?: return unwritable,
            invoke_id = EnvelopeInvokeIdBytes.of(wireId) ?: return unwritable,
            deadline_unix_ms = deadlineMs?.let { saturatingAdd(nowUnixMs, it).toULong() },
        )
        val effects = transmit(peerName, peer, envelope, nowMs) ?: return Invoked.Failed(RouterError.Encode)
        requests.register(
            wireId,
            Pending(
                request.invokeId,
                request.token,
                peerName,
                peer.config.responders,
                deadlineMs?.let { saturatingAdd(nowMs, it) },
            ),
        )
        return Invoked.Started(effects)
    }

    /**
     * The state that started the start [token] of [invokeId] exited: stop
     * waiting for its answer. Nothing goes on the wire, and an answer that
     * arrives later is dropped (§mesh-9.5, `<cancel>`).
     */
    fun cancelInvoke(invokeId: String, token: Long) {
        requests.cancel(invokeId, token)
    }

    /**
     * Write [envelope] for [peerName] and hand it to that peer's send half:
     * what [send] and [invoke] share once they know what to say, so a request
     * and a send to one peer draw from one counter. `null` when it could not
     * be written.
     */
    private fun transmit(peerName: String, peer: Peer, envelope: Envelope, nowMs: Long): List<Effect>? {
        // §mesh-10.6.3: the binding's next number, when it stamps and the
        // envelope is one the receiver orders ([sequenced]: a reply takes none).
        val stamps = peer.config.stampSequence && sequenced(envelope.pattern)
        envelope.sequence_no = if (stamps) peer.nextSequence else null
        val bytes = envelope.encodeToByteArray() ?: return null
        // §mesh-10.6.3: the counter advances once per envelope written, and has
        // no wrap guard.
        if (stamps) peer.nextSequence += 1u
        return dispatch(peerName, peer, bytes, nowMs)
    }

    /** Hand written envelope [bytes] to [peer]'s send half. */
    private fun dispatch(peerName: String, peer: Peer, bytes: ByteArray, nowMs: Long): List<Effect> =
        when (val admitted = peer.outbound.admit(bytes, nowMs)) {
            is Admitted.Send -> listOf(Effect.Transmit(peerName, admitted.bytes))
            Admitted.Queued -> emptyList()
            is Admitted.Dropped -> listOf(Effect.Raise(peerName, admitted.signal))
        }

    /** [peer]'s transport became ready: release what waited for it. */
    fun peerReady(peer: String, nowMs: Long): Routed {
        val bound = peers[peer] ?: return Routed.Refused(RouterError.UnknownPeer(peer))
        // docs/adr/0085, section 3.2: a link that comes back carries this
        // copy's vector at once, so what was lost while it was down is
        // repaired without waiting for the period.
        val announce = if (bound.causal != null) listOf(Effect.AnnounceDue(peer)) else emptyList()
        return when (val drained = bound.outbound.markReady(nowMs)) {
            is AlgorithmResult.Failed -> Routed.Refused(RouterError.Rule(drained.error))
            is AlgorithmResult.Ok -> Routed.Done(
                drained.value.send.map { Effect.Transmit(peer, it) } +
                    drained.value.signals.map { Effect.Raise(peer, it) } +
                    announce,
            )
        }
    }

    /** [peer]'s transport stopped being ready. */
    fun peerNotReady(peer: String): Routed {
        val bound = peers[peer] ?: return Routed.Refused(RouterError.UnknownPeer(peer))
        // A request waiting on the link can no longer be answered over it: it is
        // forgotten, as a cancel forgets it, and each is §mesh-16.7 row 5 — the
        // peer-down path the C++ core takes for the same requests.
        val lost = requests.forgetSentTo(peer).map { Effect.Raise(peer, Signal.InvokeChildLost(it, peer)) }
        return Routed.Done(listOfNotNull(bound.outbound.markNotReady()?.let { Effect.Raise(peer, it) }) + lost)
    }

    /**
     * Envelope [bytes] a transport received from [peer], at [nowMs]. An
     * envelope that cannot be read is §mesh-16.7 row 4 and one an ordered binding
     * cannot place is row 11, so both are effects; a rule's refusal is a
     * limit of this receiver, which no row names, so it is returned.
     */
    fun receive(peer: String, bytes: ByteArray, nowMs: Long): Routed {
        val bound = peers[peer] ?: return Routed.Refused(RouterError.UnknownPeer(peer))
        if (bound.config.causal != null) return receiveCausal(peer, bound, bytes)
        // SCE_MESH.md section 10.9, invariant 10: the link names the machine at its other end, and
        // `source` is only what the envelope says. One that names another machine is refused before
        // anything kept by sender sees it (the duplicate window, the ordering hold, a request's
        // correlation) and before the machine is told, so no link speaks for a machine it is not.
        val claimed = Envelope.decode(SceCursor(bytes)).valueOrNull()?.source?.text
        if (bound.config.linkNamesSender && claimed != null && claimed != peer) {
            return Routed.Refused(RouterError.SourceNotLink(peer, claimed))
        }
        val delivery = bound.config.delivery
        // §mesh-14.6: a reply is checked against its request's responder set on
        // arrival, while the binding it came in on is still known — an ordered
        // binding may hold it and release it on a later tick. One from outside
        // the set is refused before the dedup window or the ordering hold sees
        // it, so it takes no slot in either.
        undeclaredReply(bytes, peer)?.let { return Routed.Done(listOf(Effect.Raise(peer, it))) }
        // SCE_MESH.md section 10.5: the window is the link's, so a router keeps one per peer it
        // binds and no envelope makes one of its own.
        return when (val admission = inbound.admit(peer, bytes, delivery, nowMs)) {
            is Admission.Admitted -> Routed.Done(effectsOf(admission.outcome, peer))
            is Admission.Refused -> when (val error = admission.error) {
                // The bytes are the envelope's CBOR (§mesh-7.5); nothing in
                // them can be trusted to name a source.
                AdmitError.Malformed -> Routed.Done(listOf(Effect.Raise(peer, Signal.EnvelopeCorrupt(null, "cbor"))))
                AdmitError.Unstamped -> Routed.Done(listOf(Effect.Raise(peer, Signal.MissingSequence(peer))))
                is AdmitError.Rule -> Routed.Refused(RouterError.Rule(error.error))
            }
        }
    }

    /**
     * End every ordering gap that has waited out its timeout by [nowMs], then
     * every request whose deadline has passed: each ends in `error.invoke` with
     * `deadlineExceeded`, the same shape a peer's `DeadlineExceeded` reply takes
     * (§mesh-10.7.1).
     */
    fun tick(nowMs: Long): Routed {
        val gaps = when (val admission = inbound.tick(nowMs)) {
            is Admission.Admitted -> effectsOf(admission.outcome, null)
            is Admission.Refused -> when (val error = admission.error) {
                is AdmitError.Rule -> return Routed.Refused(RouterError.Rule(error.error))
                // A tick reads no bytes and stamps nothing.
                AdmitError.Malformed, AdmitError.Unstamped -> error("Inbound.tick decodes no envelope")
            }
        }
        val expired = requests.expire(nowMs).map { (wireIdHex, pending) ->
            Effect.Fail(
                pending.invokeId,
                pending.token,
                invokeErrorData(RpcStatus.DEADLINE_EXCEEDED, null, null, wireIdHex),
                null,
            )
        }
        // docs/adr/0085, section 3.2: each causal peer is owed this copy's
        // vector on its period, which repairs a loss no link edge reports.
        // Peers are visited in name order, as the Rust core visits them.
        val announce = peers.keys.sorted().mapNotNull { name ->
            val causal = peers.getValue(name).causal ?: return@mapNotNull null
            val at = causal.announcedMs
            if (at == null || saturatingSub(nowMs, at) >= causal.announceEveryMs) Effect.AnnounceDue(name) else null
        }
        return Routed.Done(gaps + expired + announce)
    }

    /**
     * Envelope [bytes] the causal peer [peerName] delivered: a change goes
     * through the causal layer, which delivers it with whatever it releases,
     * holds it or drops it; a `causalVector` is recorded as its sender's mark
     * and, when it names this copy as its repair partner, answered with every
     * change of the log it lacks, sent to its sender alone (docs/adr/0085,
     * section 3.4). An envelope of another epoch, or by a replica the view does
     * not hold, is raised as `causalViewMismatch` and is not delivered
     * (docs/adr/0085, section 3.2).
     */
    private fun receiveCausal(peerName: String, peer: Peer, bytes: ByteArray): Routed {
        // §mesh-10.12: every envelope of a causal peer reaches its layer
        // before the engine; a `causalVector` is a repair and a mark, and
        // never reaches an engine.
        fun raise(signal: Signal) = Routed.Done(listOf(Effect.Raise(peerName, signal)))
        // The bytes are the envelope's CBOR (§mesh-7.5); nothing in them can
        // be trusted to name a source.
        val envelope = Envelope.decode(SceCursor(bytes)).valueOr { return raise(Signal.EnvelopeCorrupt(null, "cbor")) }
        val tag = when (val read = envelopeTag(envelope)) {
            is EnvelopeTag.Tagged -> read.tag
            // An envelope on a causal route carries its tag; one without it,
            // or with half of it, cannot be placed, and is not delivered.
            EnvelopeTag.Untagged, EnvelopeTag.HalfTagged ->
                return raise(Signal.EnvelopeCorrupt(envelope.source.text, "cbor"))
        }
        val causal = peer.causal ?: return Routed.Refused(notStarted(peerName, peer))
        val summary = envelope.pattern == PatternKind.CAUSAL_VECTOR
        val received = if (summary) {
            causal.layer.receiveSummary(tag, envelopePartner(envelope))
        } else {
            causal.layer.receive(tag, bytes)
        }
        val messages = when (received) {
            is CausalReceived.Messages -> received.messages
            is CausalReceived.Rejected -> return when (val rejection = received.rejection) {
                is Rejection.OtherEpoch ->
                    raise(viewMismatch(envelope.source.text, rejection.epoch, tag.vector.firstOrNull()?.let { Replica.of(it) }))
                is Rejection.NotInView -> raise(viewMismatch(envelope.source.text, tag.epoch, rejection.replica))
                Rejection.Malformed -> raise(Signal.EnvelopeCorrupt(envelope.source.text, "cbor"))
                is Rejection.Rule -> Routed.Refused(RouterError.Rule(rejection.error))
            }
        }
        // A vector is answered with the changes it lacks, sent back as they
        // were sent to the member that sent it alone (docs/adr/0085, section
        // 3.4); a change releases the changes it lets this copy deliver.
        if (summary) return Routed.Done(messages.map { Effect.TransmitTo(peerName, envelope.source.text, it) })
        // These bytes decoded on arrival, and decoding is a function of the
        // bytes alone.
        return Routed.Done(
            messages.mapNotNull { released -> Envelope.decode(SceCursor(released)).valueOrNull()?.let { deliver(it, peerName) } },
        )
    }

    /**
     * Row 14 for [bytes], if they are a reply to a live request that arrived on
     * a binding outside its responder set. Bytes that do not decode are left for
     * the receive half to report.
     */
    private fun undeclaredReply(bytes: ByteArray, peer: String): Signal? {
        val envelope = Envelope.decode(SceCursor(bytes)).valueOrNull() ?: return null
        val wireId = replyTo(envelope) ?: return null
        return when (requests.check(wireId, peer)) {
            Answer.UNDECLARED -> Signal.RpcReplyFromUndeclaredPeer(envelope.source.text, uuidText(wireId))
            Answer.ADMITTED, Answer.UNKNOWN -> null
        }
    }

    /** What the receive half released, as effects, in release order, followed by the rows it observed. */
    private fun effectsOf(outcome: Outcome, peer: String?): List<Effect> =
        outcome.released.mapNotNull { envelope ->
            // A reply's responder was checked on arrival.
            when (val wireId = replyTo(envelope)) {
                null -> deliver(envelope, peer)
                else -> answer(envelope, wireId, peer)
            }
        } + outcome.signals.map { Effect.Raise(peer, it) }

    /**
     * How a released reply ends the request [wireId] (§mesh-9.5), or `null`
     * when no request is waiting on it any more — it was answered, cancelled or
     * expired, and a late answer is dropped.
     *
     * `Ok` — or no status at all, which the requester reads as `Ok` as the C++
     * core does — completes it with the reply's payload; any other status fails
     * it. An `Ok` whose payload the engine cannot be handed is §mesh-16.7 row 4
     * and ends nothing: the request stays waiting for an answer it can use, or
     * for its deadline.
     */
    private fun answer(envelope: Envelope, wireId: ByteArray, peer: String?): Effect? {
        val status = envelope.rpc_status ?: RpcStatus.OK
        if (status == RpcStatus.OK) {
            val data = payloadText(envelope)
            if (data is PayloadText.Unreadable) {
                return if (requests.isWaiting(wireId)) {
                    Effect.Raise(peer, Signal.EnvelopeCorrupt(envelope.source.text, data.codec))
                } else {
                    null
                }
            }
            val pending = requests.retire(wireId) ?: return null
            return Effect.Complete(pending.invokeId, pending.token, (data as PayloadText.Text).text, envelope.source.text)
        }
        val pending = requests.retire(wireId) ?: return null
        return Effect.Fail(
            pending.invokeId,
            pending.token,
            invokeErrorData(status, envelope.rpc_error_message?.text, envelope.source.text, uuidText(wireId)),
            envelope.source.text,
        )
    }
}

/**
 * The wire id of the request [envelope] answers, when it is a reply that
 * carries one. A reply to a request this router never sent, or one already
 * retired, is then dropped rather than delivered: this core sends every
 * request with an `invoke_id`, so nothing else can be waiting for it.
 */
private fun replyTo(envelope: Envelope): ByteArray? =
    envelope.invoke_id?.bytes?.takeIf { envelope.pattern == PatternKind.RPC_REPLY }

/**
 * The codec a payload of the sending engine's own `_event.data` text travels
 * in: JSON, or nothing when there is none — the rule the C++ core applies to a
 * child's donedata (ChildSessionAdapter.h).
 */
private fun payloadCodec(eventData: String): PayloadCodec =
    if (eventData.isEmpty()) PayloadCodec.NONE else PayloadCodec.JSON

/** An envelope's payload as the text the engine is handed, or the codec that makes it unreadable. */
private sealed class PayloadText {
    class Text(val text: String) : PayloadText()

    class Unreadable(val codec: String) : PayloadText()
}

/**
 * A JSON or empty payload is the `_event.data` text the sender's engine wrote;
 * a payload in another codec is bytes the engine's text surface cannot be
 * handed, named by that codec so §mesh-16.7 row 4 can say which.
 */
private fun payloadText(envelope: Envelope): PayloadText =
    when (envelope.datacontenttype) {
        PayloadCodec.NONE -> PayloadText.Text("")
        PayloadCodec.JSON -> envelope.data.bytes.decodeToStringOrNull()?.let { PayloadText.Text(it) }
            ?: PayloadText.Unreadable("json")
        PayloadCodec.CBOR -> PayloadText.Unreadable("cbor")
        PayloadCodec.TYPED -> PayloadText.Unreadable("typed")
        PayloadCodec.RAW -> PayloadText.Unreadable("raw")
    }

/**
 * The patterns of a subscription to a published value (docs/adr/0152, D4):
 * `valueSubscribe`, `valueReset`, `valueChange` and `valueEnd`, which are not
 * numbered in the mailbox and reach no engine.
 */
internal val VALUE_PATTERNS: Set<PatternKind> = setOf(
    PatternKind.VALUE_SUBSCRIBE,
    PatternKind.VALUE_RESET,
    PatternKind.VALUE_CHANGE,
    PatternKind.VALUE_END,
)

/**
 * Whether an envelope of [pattern] is one an engine is told of. A causal
 * route's control message is not (docs/adr/0085, section 3.2): one on a
 * binding that is not causal is no message of its route, and is dropped. Nor
 * are the patterns of a subscription to a published value (docs/adr/0152, D4),
 * which are a server's and a client core's: one that took its place in an
 * order, or passed a duplicate window, is dropped once it is released. Nor is
 * the notice of a refused envelope (docs/adr/0116, "Amendment of 2026-12-25"),
 * which is a store binding's, and this core carries none.
 */
private fun reachesEngine(pattern: PatternKind): Boolean =
    pattern != PatternKind.CAUSAL_VECTOR && pattern != PatternKind.SEND_REFUSED && pattern !in VALUE_PATTERNS

/** [a] + [b] for non-negative [b], held at `Long.MAX_VALUE` rather than wrapping. */
private fun saturatingAdd(a: Long, b: Long): Long = if (a > Long.MAX_VALUE - b) Long.MAX_VALUE else a + b

/** [a] - [b], held at the bound it passes rather than wrapping, as Rust's `saturating_sub`. */
private fun saturatingSub(a: Long, b: Long): Long {
    val difference = a - b
    // The subtraction overflowed when the operands' signs differ and the
    // result's sign is not the minuend's.
    return if (((a xor b) and (a xor difference)) < 0) {
        if (a < 0) Long.MIN_VALUE else Long.MAX_VALUE
    } else {
        difference
    }
}

/**
 * The row an envelope of another epoch, or of a replica the view does not
 * hold, raises: §mesh-16.7 row 18, naming the replica as RFC 4122 text, or
 * nothing when the envelope named none.
 */
private fun viewMismatch(source: String, epoch: ULong, replica: Replica?): Signal =
    Signal.CausalViewMismatch(source, epoch, replica?.let { uuidText(it.toBytes()) } ?: "")

/**
 * The event an admitted envelope raises. A JSON or empty payload is the
 * `_event.data` text the sender's engine wrote; a payload in another codec is
 * bytes the engine's text surface cannot be handed, so it is §mesh-16.7 row 4
 * naming that codec. [peer] is the binding it arrived on, when a receipt
 * rather than a tick released it.
 *
 * The one place an envelope is handed toward the engine, which every path that
 * releases one passes, a binding's receive and a causal route's alike: an
 * envelope whose pattern reaches no engine ([reachesEngine]) is handed nothing
 * here, whichever path released it.
 */
private fun deliver(envelope: Envelope, peer: String?): Effect? {
    if (!reachesEngine(envelope.pattern)) return null
    return when (val data = payloadText(envelope)) {
        is PayloadText.Text -> Effect.Deliver(
            envelope.event_type.text,
            data.text,
            envelope.source.text,
            envelope.subject?.text,
            // §mesh-10.7: `_event.invokeid` of an inbound request is its wire invokeid, as RFC 4122 text.
            envelope.invoke_id?.bytes?.takeIf { envelope.pattern == PatternKind.RPC_REQUEST }?.let(::uuidText),
        )
        is PayloadText.Unreadable -> Effect.Raise(peer, Signal.EnvelopeCorrupt(envelope.source.text, data.codec))
    }
}

/** The bytes as UTF-8 text, or `null` when they are not UTF-8. */
private fun ByteArray.decodeToStringOrNull(): String? =
    try {
        decodeToString(throwOnInvalidSequence = true)
    } catch (_: CharacterCodingException) {
        null
    }
