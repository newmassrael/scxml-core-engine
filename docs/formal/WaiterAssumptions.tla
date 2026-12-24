---- MODULE WaiterAssumptions ----
\* What the models of the document sce-build/tests/fixtures/formal_seam_call/waiter.scxml assume of the constants a run
\* gives them (docs/adr/0156, D4), written by `sce-codegen model
\* --assumptions`: regenerate it, never edit it. The flat module
\* WaiterFlat extends it, so every run of either module of the document
\* checks each assumption at the constants it is given, and a theorem of
\* the flat module rests on these and on no other (docs/adr/0179, D4).
\* sce-semantics-sha256: 28ebf1c2ffd509cf29df81ac447575929d00cf4b0e476e8d8a44820dd0db2631
EXTENDS Naturals

CONSTANTS
    \* the most events that come from outside
    \* @type: Int;
    MaxOutside,
    \* each comes only when the machine is settled
    \* @type: Bool;
    ArriveSettled,
    \* @type: Bool;
    ExitOrder,
    \* @type: Bool;
    EntryOrder,
    \* @type: Bool;
    RemoveConflicts,
    \* @type: Bool;
    EnterAncestors,
    \* @type: Bool;
    FillParallel,
    \* @type: Bool;
    RecordHistory,
    \* @type: Bool;
    DeepHistory,
    \* @type: Bool;
    DoneCompound,
    \* @type: Bool;
    DoneParallel,
    \* @type: Bool;
    RunToCompletion,
    \* @type: Bool;
    ExitOneByOne,
    \* @type: Bool;
    EntryUpToActive,
    \* @type: Bool;
    HistoryEntryInactive,
    \* @type: Bool;
    CallsComplete

\* Arrivals are counted from none, and each part of Appendix D is in or
\* out.
ASSUME
    /\ MaxOutside \in Nat
    /\ ArriveSettled \in BOOLEAN
    /\ ExitOrder \in BOOLEAN
    /\ EntryOrder \in BOOLEAN
    /\ RemoveConflicts \in BOOLEAN
    /\ EnterAncestors \in BOOLEAN
    /\ FillParallel \in BOOLEAN
    /\ RecordHistory \in BOOLEAN
    /\ DeepHistory \in BOOLEAN
    /\ DoneCompound \in BOOLEAN
    /\ DoneParallel \in BOOLEAN
    /\ RunToCompletion \in BOOLEAN
    /\ ExitOneByOne \in BOOLEAN
    /\ EntryUpToActive \in BOOLEAN
    /\ HistoryEntryInactive \in BOOLEAN
    /\ CallsComplete \in BOOLEAN

\* The seams the document calls keep their contracts: an outcome of a call
\* keeps the operation's postconditions where the chart kept its
\* preconditions (docs/adr/0170, the amendment in order step 8, item 3).
CONSTANTS
    \* @type: Bool;
    SeamsKeepContracts

ASSUME
    /\ SeamsKeepContracts \in BOOLEAN

\* The capacity of the external queue, which the internal queue takes too
\* (docs/adr/0076): 64, the runtime's MAX_EVENT_QUEUE_DEPTH: the document declares no sce:capacity; held in the slots s1..s1.
\* The capacity of the delayed sends waiting: 32, the runtime's MAX_SCHEDULED_EVENTS: the document declares no sce:scheduler-capacity; held in the slots s1..s1.
\* A run chooses each capacity, at most the slots its queue is held in. A
\* run that reaches every state at a capacity with NoOverflow holding
\* has the behaviours of every larger capacity, the document's among them,
\* since no step it takes passes the smaller (docs/adr/0156, D17).
CONSTANTS
    \* @type: Int;
    QueueCapacity,
    \* @type: Int;
    DelayedCapacity

ASSUME QueueCapacity \in 0..1 /\ DelayedCapacity \in 0..1
====
