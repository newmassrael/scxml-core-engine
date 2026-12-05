// SCE-GENERATED — DO NOT EDIT
// source-hash: bd9d349a8455b3a06798085c2d7aa0028701708eb33d93ed535c20ccb13dfbd9
// source: queue_conformance_event.scxml
// source: queue_conformance_locked.scxml
// source: queue_conformance_scq.scxml
// source: queue_conformance_segmented.scxml
// source: queue_conformance_segmented_many.scxml
// source: queue_conformance_sequential.scxml
// source: queue_conformance_spsc.scxml
// SCE-MAP: queue_conformance_locked.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="queue")
// Runtime: SceForgeRuntime
// Do not edit — regenerate from the source SCXML file.
//
// SCE Protocol-Synthesis RFC section synth-5-P queue: a first-in first-out queue that hands elements
// from one thread to another. The document states the contract (element type, many
// producer(s), one consumer(s), `blocking`) and names no algorithm; the
// algorithm below is what the selection table gives that contract.
//
// Selected: locked ring. Push is blocking, pop is blocking.
//
// The queue runs the table of ADR 0157 D1 as written under one `Mutex`, so any number of threads may
// push and pop.
// A push into the full queue evicts the oldest element, answers `.evicted` with it and counts it lost.
// A closed queue answers every push `.closed` with its element, and delivers what it held before a pop
// answers `.closed`.
// Nothing the queue does not deliver is dropped by it: it goes back to the push.
//
// Operations (from `LockedRing`):
//   makeQueueConformanceLocked()        the queue, over its own slots
//   tryPush(v) -> RingPush   the answer, with the element handed back
//   tryPop() -> RingPop
//   close()
//   lost()                   how many elements the queue has lost
//   drain() -> [Element]     every element still held, oldest first
//   capacity

import SceForgeRuntime

/// What the document declared, and what the algorithm the selection table gave it provides. A
/// namespace of its own, so that the units of one module do not meet in constants of the same name.
public enum QueueConformanceLockedContract {
    /// The most elements the queue holds (`<sce:bounded>`).
    public static let capacity: Int = 4

    /// What the document requires of push and pop (`<sce:progress>`).
    public static let declaredProgress: String = "blocking"

    /// What the selected algorithm gives push.
    public static let pushProgress: String = "blocking"

    /// What the selected algorithm gives pop.
    public static let popProgress: String = "blocking"

    /// The algorithm the selection table gave this contract.
    public static let algorithm: String = "locked ring"

    /// What a push into the full queue does (`<sce:on-full>`).
    public static let onFull: QueueOnFull = .evictOldest

    /// `onFull` as the document spells it.
    public static let onFullWord: String = "evict-oldest"

    /// Whether the queue has a close (`<sce:closable/>`).
    public static let closable: Bool = true
}

/// The queue. Its storage is one allocation, made when the queue is built,
/// and never again; an element that has left it is not referenced by it.
public typealias QueueConformanceLocked = LockedRing<QueueConformanceEvent>

/// An empty queue of `QueueConformanceLockedContract.capacity` elements.
public func makeQueueConformanceLocked() -> QueueConformanceLocked {
    LockedRing<QueueConformanceEvent>(capacity: QueueConformanceLockedContract.capacity, onFull: QueueConformanceLockedContract.onFull)
}
