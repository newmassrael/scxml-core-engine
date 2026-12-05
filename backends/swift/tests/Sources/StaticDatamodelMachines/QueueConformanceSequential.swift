// SCE-GENERATED — DO NOT EDIT
// source-hash: bd9d349a8455b3a06798085c2d7aa0028701708eb33d93ed535c20ccb13dfbd9
// source: queue_conformance_event.scxml
// source: queue_conformance_locked.scxml
// source: queue_conformance_scq.scxml
// source: queue_conformance_segmented.scxml
// source: queue_conformance_segmented_many.scxml
// source: queue_conformance_sequential.scxml
// source: queue_conformance_spsc.scxml
// SCE-MAP: queue_conformance_sequential.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="queue")
// Runtime: SceForgeRuntime
// Do not edit — regenerate from the source SCXML file.
//
// SCE Protocol-Synthesis RFC section synth-5-P queue: a first-in first-out queue that hands elements
// from one thread to another. The document states the contract (element type, one
// producer(s), one consumer(s), `wait-free`) and names no algorithm; the
// algorithm below is what the selection table gives that contract.
//
// Selected: sequential ring. Push is wait-free, pop is wait-free.
//
// The queue runs the table of ADR 0157 D1 as written in the one context that owns it
// (`<sce:sharing>owner</sce:sharing>`), with no lock and no atomic access: it is not `Sendable`, so the
// compiler keeps it there.
// A push into the full queue answers `.dropped` with its element and counts it lost.
// The queue has no close: no push answers `.closed` and no pop `.closed`.
// Nothing the queue does not deliver is dropped by it: it goes back to the push.
//
// Operations (from `SequentialRing`):
//   makeQueueConformanceSequential() / makeQueueConformanceSequential(over:capacity:)  the queue, over its own slots or over slots
//                            the caller lends
//   tryPush(v) -> RingPush   the answer, with the element handed back
//   tryPop() -> RingPop
//   lost()                   how many elements the queue has lost
//   drain() -> [Element]     every element still held, oldest first
//   capacity

import SceForgeRuntime

/// What the document declared, and what the algorithm the selection table gave it provides. A
/// namespace of its own, so that the units of one module do not meet in constants of the same name.
public enum QueueConformanceSequentialContract {
    /// The most elements the queue holds (`<sce:bounded>`).
    public static let capacity: Int = 3

    /// What the document requires of push and pop (`<sce:progress>`).
    public static let declaredProgress: String = "wait-free"

    /// What the selected algorithm gives push.
    public static let pushProgress: String = "wait-free"

    /// What the selected algorithm gives pop.
    public static let popProgress: String = "wait-free"

    /// The algorithm the selection table gave this contract.
    public static let algorithm: String = "sequential ring"

    /// What a push into the full queue does (`<sce:on-full>`).
    public static let onFull: QueueOnFull = .dropNewest

    /// `onFull` as the document spells it.
    public static let onFullWord: String = "drop-newest"

    /// Whether the queue has a close (`<sce:closable/>`).
    public static let closable: Bool = false
}

/// The queue. Its storage is one allocation, made when the queue is built or lent by its caller,
/// and never again; an element that has left it is not referenced by it.
public typealias QueueConformanceSequential = SequentialRing<QueueConformanceEvent>

/// An empty queue of `QueueConformanceSequentialContract.capacity` elements.
public func makeQueueConformanceSequential() -> QueueConformanceSequential {
    SequentialRing<QueueConformanceEvent>(capacity: QueueConformanceSequentialContract.capacity, onFull: QueueConformanceSequentialContract.onFull)
}

/// An empty queue over initialized slots its caller lends, holding up to `capacity` elements, or nil when
/// `capacity` is not from one to `slots.count`. The slots must outlive the queue.
public func makeQueueConformanceSequential(over slots: UnsafeMutableBufferPointer<QueueConformanceEvent?>, capacity: Int) -> QueueConformanceSequential? {
    SequentialRing<QueueConformanceEvent>(over: slots, capacity: capacity, onFull: QueueConformanceSequentialContract.onFull)
}
