// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The router core's receive half: an envelope off the wire, through duplicate suppression
// (SCE_MESH.md §mesh-10.5) and receiver ordering (§mesh-10.6), to the envelopes the engine may now
// see, in order. The Swift twin of backends/kotlin/mesh Inbound.kt and
// backends/rust/mesh/src/inbound.rs, with the semantics of the C++ `OrderingBuffer` and
// `DedupRouter`.
//
// Every decision is a call into the generated standard rules (`sce:std/mesh`); what this adds is the
// state they are applied to, kept per sender, and the envelopes themselves while they are held. The
// ordering rules keep at most 256 held envelopes on every backend (stdlib/mesh/ordering_hold.scxml),
// and one more held ahead of sequence fails the rule `capacityExceeded`, which this one answers as
// `AdmitError.rule`.

import SceForgeRuntime

/// What one binding asks of the envelopes it receives: dedup only where the transport does not
/// already suppress duplicates (§mesh-10.5), ordering only where the binding declares it and the
/// transport does not supply it (§mesh-10.6).
public struct Delivery: Equatable, Sendable {
    public var dedup: Bool
    public var ordered: Bool

    public init(dedup: Bool, ordered: Bool) {
        self.dedup = dedup
        self.ordered = ordered
    }
}

/// The patterns of a subscription to a published value (docs/adr/0152, D4): `valueSubscribe`,
/// `valueReset`, `valueChange` and `valueEnd`, which are not numbered in the mailbox and reach no
/// engine.
let valuePatterns: Set<PatternKind> = [.valueSubscribe, .valueReset, .valueChange, .valueEnd]

/// Whether an envelope of `pattern` is in its sender's sequence on a binding that orders
/// (§mesh-10.6.3, §mesh-10.6.4): stamped by the sender from the binding's counter, and released by the
/// receiver in that order. The one answer the send half and the receive half both ask, so a number is
/// taken exactly by the envelopes a receiver waits for.
///
/// A reply (`rpcReply`) and a field notification (`fieldNotify`) find what they answer by its id, not
/// by their place in the stream: they take no number, and the receiver passes them past its ordering
/// buffer (still through the duplicate window), whether or not their sender numbered them. A binding
/// with durable receipt numbers and orders every envelope (SCE_MESH.md section 10.11); this core
/// carries none. The patterns of a subscription to a published value (`valuePatterns`) are numbered on
/// no binding (docs/adr/0152, D4). The Rust core's `sequenced`.
func sequenced(_ pattern: PatternKind) -> Bool {
    pattern != .rpcReply && pattern != .fieldNotify && !valuePatterns.contains(pattern)
}

/// The number a sender gives the first envelope of a stream it numbers, and so the number a receiver
/// expects first of a stream it has no state for (SCE_MESH.md sections 10.6.3 and 10.6.4). One value for both
/// halves, so a receiver waits for exactly the number its sender starts at. The Rust core's
/// `FIRST_SEQUENCE`.
let firstSequence: UInt64 = 1

/// What one call released, in the order the engine must see it, and what it signalled.
public struct Outcome {
    public var released: [Envelope] = []
    public var signals: [Signal] = []
}

/// Why an envelope was not admitted.
public enum AdmitError: Equatable, Sendable {
    /// The bytes are not an envelope the standard document accepts.
    case malformed

    /// The binding is ordered, the envelope is one it orders (`sequenced`), and it carries no
    /// `sequence_no` (§mesh-10.6.3). Refused before the dedup window sees its id, so a refused
    /// envelope does not take a window slot.
    case unstamped

    /// A rule refused its input: a sequence at the `UInt64` maximum, a clock that cannot be
    /// subtracted, or one envelope more held ahead of sequence than the 256 a sender's list carries
    /// (`capacityExceeded`).
    case rule(AlgorithmError)
}

/// An admission's answer: what it released, or why it was refused.
public enum Admission {
    case admitted(Outcome)
    case refused(AdmitError)
}

/// A rule of `sce:std/mesh` throws only the contract's own failures (`AlgorithmError`), which is
/// what the receive half answers with.
func ruleFailure(_ error: any Error) -> AlgorithmError {
    guard let failure = error as? AlgorithmError else {
        preconditionFailure("a standard Mesh rule threw \(error), which is not an AlgorithmError")
    }
    return failure
}

/// One sender's receive state.
private final class Sender {
    var window: [EnvelopeIdPayload] = []

    /// The sequence this sender is expected to send next; nil until its first ordered envelope
    /// arrives, which expects `firstSequence` whatever that envelope's own number is (SCE_MESH.md section 10.6.4).
    /// An envelope ahead of it waits for the gap below it like any other: a stream whose first
    /// envelopes arrive out of order is released in order, and one joined after its start tells the
    /// numbers below its first arrival lost once that gap has waited out its timeout. No number is
    /// dropped without being released or told.
    var next: UInt64?
    var pending: [OrderingSlotPayload] = []
    var held: [UInt64: Envelope] = [:]

    /// Release everything held that follows on from `start` without a gap, and expect what comes
    /// after it.
    func releaseFrom(_ start: UInt64, into out: inout Outcome) throws {
        let drained = try OrderingDrain.orderingDrain(pending, start)
        for sequence in held.keys.filter({ $0 < drained }).sorted() {
            if let envelope = held.removeValue(forKey: sequence) {
                out.released.append(envelope)
            }
        }
        pending = OrderingPrune.orderingPrune(pending, drained)
        next = drained
    }
}

/// The receive half of a router: every sender's window and held envelopes, with deploy.yaml's
/// `window_size` (§mesh-10.5) and `gap_timeout_ms` (§mesh-10.6.1).
public final class Inbound {
    private let dedupWindow: UInt32
    private let gapTimeoutMs: Int64
    private var senders: [String: Sender] = [:]

    public init(dedupWindow: UInt32, gapTimeoutMs: Int64) {
        precondition(dedupWindow > 0, "deploy.yaml's window_size is 0; §mesh-10.5 needs at least one id")
        precondition(gapTimeoutMs >= 0, "deploy.yaml's gap_timeout_ms is negative")
        self.dedupWindow = dedupWindow
        self.gapTimeoutMs = gapTimeoutMs
    }

    /// How many senders this half keeps state for: one per link it admitted an envelope from
    /// (SCE_MESH.md section 10.5).
    public var senderCount: Int {
        senders.count
    }

    /// Admit the envelope `bytes` that arrived on the link of `link`, from a binding asking
    /// `delivery`, at `nowMs` on the host's monotonic clock. The window and ordering state it is
    /// judged by are `link`'s, whatever `source` it writes (SCE_MESH.md section 10.5): a caller passes
    /// only a link it admitted, so the senders kept are as many as those links. §mesh-10.6.4: an
    /// ordered envelope below its sender's expected sequence is dropped, one above it is held, and
    /// the one it expects is released together with every held envelope that now follows on.
    public func admit(link: String, _ bytes: [UInt8], delivery: Delivery, nowMs: Int64) -> Admission {
        var cursor = SceCursor(bytes)
        guard let envelope = try? Envelope.decode(&cursor) else {
            return .refused(.malformed)
        }
        let sequence = envelope.sequence_no
        // §mesh-10.6.4: a reply or a field notification passes the ordering buffer, numbered or not;
        // every other envelope of an ordered binding is placed by its number.
        let ordered = delivery.ordered && sequenced(envelope.pattern)
        if ordered && sequence == nil {
            return .refused(.unstamped)
        }
        do {
            return .admitted(
                try admitDecoded(
                    link: link, envelope, sequence: sequence, dedup: delivery.dedup, ordered: ordered,
                    nowMs: nowMs))
        } catch {
            return .refused(.rule(ruleFailure(error)))
        }
    }

    private func admitDecoded(
        link: String, _ envelope: Envelope, sequence: UInt64?, dedup: Bool, ordered: Bool, nowMs: Int64
    ) throws -> Outcome {
        var out = Outcome()
        let sender = senderFor(link)
        if dedup {
            let id = envelopeID(envelope.id)
            if DedupHolds.dedupHolds(sender.window, id) {
                return out
            }
            let full = sender.window.count >= Int(dedupWindow)
            sender.window = try DedupAdmit.dedupAdmit(sender.window, id, dedupWindow)
            if full {
                out.signals.append(.dedupWindowOverflow(source: link, windowSize: dedupWindow))
            }
        }
        guard ordered, let sequence else {
            out.released.append(envelope)
            return out
        }
        let next: UInt64
        if let anchored = sender.next {
            next = anchored
        } else {
            next = firstSequence
            sender.next = firstSequence
        }
        if sequence < next {
            return out
        }
        if sequence > next {
            sender.pending = try OrderingHold.orderingHold(sender.pending, sequence, nowMs)
            // A re-delivery of a held sequence keeps its first copy, as ordering_hold keeps its
            // first arrival time.
            if sender.held[sequence] == nil {
                sender.held[sequence] = envelope
            }
            return out
        }
        out.released.append(envelope)
        if sequence == UInt64.max {
            throw AlgorithmError.overflow
        }
        try sender.releaseFrom(sequence + 1, into: &out)
        return out
    }

    private func senderFor(_ source: String) -> Sender {
        if let sender = senders[source] {
            return sender
        }
        let sender = Sender()
        senders[source] = sender
        return sender
    }

    /// End every gap that has waited `gap_timeout_ms` by `nowMs`: signal the sequences lost and
    /// release what was held behind them. The host calls this on its own schedule, so a gap ends
    /// even when nothing else arrives from that sender. Senders are visited in name order, as the
    /// Rust core visits them.
    public func tick(nowMs: Int64) -> Admission {
        do {
            var out = Outcome()
            for source in senders.keys.sorted() {
                guard let sender = senders[source], let next = sender.next else {
                    continue
                }
                let end = try OrderingGapEnd.orderingGapEnd(sender.pending, next, nowMs, gapTimeoutMs)
                if end == next {
                    continue
                }
                out.signals.append(.orderingGap(source: source, lostLo: next, lostHi: end - 1))
                try sender.releaseFrom(end, into: &out)
            }
            return .admitted(out)
        } catch {
            return .refused(.rule(ruleFailure(error)))
        }
    }
}

/// An envelope id as the rules hold it: its first eight bytes and its last eight, big-endian
/// (`sce:std/mesh/envelope_id`). The envelope document fixes `id` at exactly 16 bytes, so a decoded
/// id always splits.
private func envelopeID(_ id: [UInt8]) -> EnvelopeIdPayload {
    func half(_ from: Int) -> UInt64 {
        var value: UInt64 = 0
        for index in from..<(from + 8) {
            value = (value << 8) | UInt64(id[index])
        }
        return value
    }
    return EnvelopeIdPayload(hi: half(0), lo: half(8))
}
