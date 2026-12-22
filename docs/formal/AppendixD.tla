---- MODULE AppendixD ----
(***************************************************************************)
(* The algorithm of the SCXML recommendation's Appendix D (docs/adr/0115,  *)
(* D7), once, over the tables of one document, read by TLC and by Apalache *)
(* alike (docs/adr/0156, D17). Each operator is the procedure or function  *)
(* of the same name, cited by its section, and computes what the           *)
(* recommendation's text computes: interpret, mainEventLoop with its       *)
(* macrostep of microsteps, selectEventlessTransitions, selectTransitions, *)
(* removeConflictingTransitions, exitStates, computeExitSet,               *)
(* executeTransitionContent, enterStates, computeEntrySet,                 *)
(* addDescendantStatesToEnter, addAncestorStatesToEnter, isInFinalState,   *)
(* getTransitionDomain, findLCCA, getEffectiveTargetStates,                *)
(* getProperAncestors, the internal and external queues, history recorded  *)
(* and restored, the done events of a compound state, of a parallel state  *)
(* and of the top level, and exitInterpreter.                              *)
(*                                                                         *)
(* No operator is recursive: each recursion of the recommendation is a     *)
(* fold over a sequence the tables fix, Values.tla's FoldSeqLeftStrict of  *)
(* Iteration's FoldSeqLeft: Apalache's own fold, which Apalache unrolls    *)
(* and TLC evaluates by its definition, and the same fold defined in core  *)
(* TLA+ for tlapm. What the tables fix alone,                              *)
(* the ancestors of every state, the rows each writes and the initial and  *)
(* default row of each, is the document's Structure, derived from the      *)
(* tables once (DocumentTables.tla, StructureOf) and held to be so by      *)
(* TablesHold, so that no step derives it again. The set a microstep       *)
(* enters is computed in closed form, by one fold over the document order  *)
(* that decides each state from its parent's decision, an attribute        *)
(* evaluated in preorder (Knuth, "Semantics of context-free languages",    *)
(* Mathematical Systems Theory 2, 1968): a state is entered where a        *)
(* target, a history's value or default, or an initial target of a         *)
(* compound state it descends into reaches it, where it lies between one   *)
(* of those and the state they are entered under, or where it is a child   *)
(* of an entered parallel state none of whose descendants is otherwise     *)
(* entered. That is the set the recommendation's recursion adds, given     *)
(* what TablesHold states of the tables and given that no two transitions  *)
(* of one microstep conflict, which removeConflictingTransitions makes so. *)
(*                                                                         *)
(* A document brings tables, written in the words of DocumentTables.tla:   *)
(* its states with their kind, parent and document order, its history      *)
(* kinds, its transitions by row (source, event descriptors, condition,    *)
(* targets, type, content), the initial transitions and the default        *)
(* transition of each history being rows too, the blocks of each state's   *)
(* <onentry> and <onexit> handlers, its datamodel and the block that binds *)
(* it, the table of its events' names (EventName), its event of no name    *)
(* (NoEvent), the done event of each state (Done), and the structure       *)
(* StructureOf derives from them (Structure); the states that invoke a     *)
(* seam (Invokers) and the states its seams may start in (ServicesStart);  *)
(* the states each entry of a journal a state takes is handed to (Takers,  *)
(* docs/adr/0243, D5);                                                     *)
(* and four operators, its conditions (Guard), its blocks (Execute), its   *)
(* calls (Invoke) and the values the environment gives its data (Sample).  *)
(* A module of one document extends DocumentTables.tla and Effects.tla,    *)
(* writes its tables and its operators, declares each table as a constant  *)
(* of its own, which its configuration gives by the definition the module  *)
(* writes (Kind <- DocKind), and instantiates this module with its         *)
(* operators alone: INSTANCE AppendixD WITH Guard <- DocGuard, Execute <-  *)
(* DocExecute, Invoke <- DocInvoke, Sample <- DocSample. A definition      *)
(* substituted here would be written out wherever this module reads it, as *)
(* Apalache inlines it, and a constant is read by its name. Its types are  *)
(* the document's: the aliases $data, $event, $call and $services, which   *)
(* the document's module defines.                                          *)
(*                                                                         *)
(* Sample(start, d) is the set of datamodels the environment may give a    *)
(* session whose datamodel is d as a turn opens: at the start (start       *)
(* TRUE), each value the deployment supplies and each input the host       *)
(* holds; at a later turn each input again, the deployment's values kept   *)
(* (docs/adr/0109, D12; docs/adr/0172, D2 and D6). A turn opens at the     *)
(* start, and where an event arrives or a delayed send comes due to a      *)
(* Settled machine (TurnOpened); an arrival to a machine not settled joins *)
(* the turn under way. A document that reads neither has Sample give {d}.  *)
(*                                                                         *)
(* An event is a variant of Variants.tla, its tag the event's name as the  *)
(* document's table of names gives it and its value its data, UNIT where   *)
(* it carries none; NameMatch reads its tokens through EventName. A        *)
(* condition answers whether it holds, the errors it raised and whether it *)
(* computed Beyond; a block answers an Effect of Effects.tla. Both are     *)
(* handed the configuration at the moment they run, as In() reads it       *)
(* there, and the event being processed, as _event reads it.               *)
(*                                                                         *)
(* The parts, each a constant that is TRUE in the recommendation as        *)
(* docs/adr/0191 amends it, and each taken out by a run of a document's    *)
(* module that must find what it breaks:                                   *)
(*   ExitOrder        states are exited in exitOrder, else document order  *)
(*   EntryOrder       states are entered in entryOrder, else reversed      *)
(*   RemoveConflicts  removeConflictingTransitions filters the selection   *)
(*   EnterAncestors   computeEntrySet enters the ancestors of the targets  *)
(*                    within the transition's domain                       *)
(*   FillParallel     entering a parallel state enters each child          *)
(*   RecordHistory    exitStates records the history of an exited state    *)
(*   DeepHistory      a deep history records atomic descendants, else the  *)
(*                    children, as a shallow one does                      *)
(*   DoneCompound     a final child raises done.state of its parent        *)
(*   DoneParallel     the last final region raises done.state of the       *)
(*                    parallel state                                       *)
(*   RunToCompletion  an external event is taken only when the macrostep   *)
(*                    is done and its calls are made                       *)
(*   ExitOneByOne     exitStates and exitInterpreter remove each state     *)
(*                    from the configuration right after its own <onexit>, *)
(*                    else the exit set after every <onexit> has run       *)
(*   EntryUpToActive  computeEntrySet enters the ancestors of the targets  *)
(*                    that are not active, up to the scxml element: up to  *)
(*                    the domain exitStates exited below, else up to the   *)
(*                    domain computed again from the histories exitStates  *)
(*                    has just recorded (docs/adr/0191)                    *)
(*   HistoryEntryInactive  what a history stands for is entered with its   *)
(*                    ancestors below its parent that are not active, else *)
(*                    with every one of them (docs/adr/0191)               *)
(*   CallsComplete    the environment completes a call that waits: its     *)
(*                    completion comes onto the external queue (Complete)  *)
(* and the parts of the value modules, which a document's model takes out  *)
(* as these are (Values.tla, Checked.tla, Map.tla, Effects.tla).           *)
(*                                                                         *)
(* One step is a microstep, the taking of an event that enables nothing,   *)
(* the start or the exit of the interpreter, the calls a macrostep leaves  *)
(* to make (Call), or a step of the environment. told is a history         *)
(* variable: what the last step exited, which rows it took and what it     *)
(* entered, in order, as a trace of a run tells it, and the calls of the   *)
(* host its blocks made, in the order they ran (called), which no step     *)
(* reads. A step of the interpreter that would compute Beyond is not taken *)
(* (CutHere): TLC cannot hold what it computes.                            *)
(*                                                                         *)
(* Taken as given: a condition and a block are functions of the datamodel, *)
(* the current event, the configuration and, for a block, the delayed      *)
(* sends pending, named by the document (Guard, Execute) over a finite     *)
(* domain it names, so a block that fails raises what the document says it *)
(* raises; the datamodel is bound early, every <data> in document order    *)
(* before the first state is entered (BindData); a delayed send is due at  *)
(* any moment after it is made, since time is D15's, unless a <cancel> of  *)
(* its id removes it first, onto the queue it was sent to (one sent to the *)
(* internal queue only between macrosteps, as the processor takes it in    *)
(* before the next macrostep, after the calls the macrostep left to make)  *)
(* or, made out of the session, told as the output it is (docs/adr/0214,   *)
(* D2), and each send pending is owed its coming due on its own, however   *)
(* often the steps between take its turn away (the mark FreeMark gives it  *)
(* in Effects.tla, which a strong fairness of the properties reads,        *)
(* docs/adr/0115, the amendment of 2026-12-11); an event from outside is   *)
(* any of Outside, at most MaxOutside of                                   *)
(* them; or, where ArriveSettled holds, any number of them, each given     *)
(* only when the machine is Settled (running, its macrostep done, its      *)
(* calls made and its external queue empty), which is then also the only   *)
(* moment a delayed send comes due, so time does not pass within a         *)
(* macrostep and arrived stays 0 (docs/adr/0115, D15, the environment that *)
(* waits); a call of the host, an <sce:action>, is an output with no       *)
(* answer, which the host performs (docs/adr/0156, D17). An invocation is  *)
(* a call of a seam (docs/adr/0170, order step 8), and so is a host-run    *)
(* invocation of a feature a standard seam states (the amendment of        *)
(* 2026-12-09), whose refusal raises error.execution and completes         *)
(* nothing: the states a macrostep entered and did not exit are invoked    *)
(* once it is done, in entry order, in one step of their own (Call) that   *)
(* takes any answer Invoke allows from the state the seams are in          *)
(* (services), the seam's contract read as the chart's environment         *)
(* (assume-guarantee, Abadi and Lamport 1995): the events each answers go  *)
(* onto the queues, and whether the chart kept the precondition of each    *)
(* call is told (kept), which CallsKeepPreconditions asks of every call.   *)
(* A call of an operation that waits (docs/adr/0243, D1) answers at its    *)
(* start what its start does: the refusal of a precondition it checks, or  *)
(* the state its contract leaves the seam in, the call placed at its       *)
(* start. Its completion, the event of the same outcome, is held (awaited) *)
(* with the state that made the call; a step of the environment puts it    *)
(* onto the external queue (Complete) after any other step, and the exit   *)
(* of that state drops it first, as the cancel of the invocation drops a   *)
(* completion that comes after it. Each completion held is owed its        *)
(* coming, as a call is owed its answer (LiveSpec).                        *)
(* Not modelled, and refused by name where a document has one: an          *)
(* invocation of a child session or of a peer and of any other host        *)
(* feature, finalize and autoforward, the cancel event of a parent         *)
(* session, late binding, and a send to another session.                   *)
(***************************************************************************)

(*
  @typeAlias: condition = {holds: Bool, raise: Seq($event), cut: Bool};
  @typeAlias: effect = {data: $data, raise: Seq($event), send: Seq($event),
                        timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
  @typeAlias: machine = {conf: Set(Str), hist: Str -> Set(Str), data: $data,
                         intq: Seq($event), extq: Seq($event), delayed: Seq($pending),
                         armed: Seq($pending), event: $event, phase: Str, calls: Seq($call),
                         cut: Bool, made: Seq($made), inv: Set(Str)};
  @typeAlias: awaited = {state: Str, events: Seq($event)};
  @typeAlias: answer = {intq: Seq($event), extq: Seq($event), wait: Seq($awaited),
                        services: $services, kept: Bool, cut: Bool};
  @typeAlias: told = {exited: Seq(Str), fired: Seq(Int), entered: Seq(Str), called: Seq($call)};
  @typeAlias: result = {m: $machine, told: $told};
  @typeAlias: selection = {ts: Seq(Int), raise: Seq($event), cut: Bool};
  @typeAlias: resolved = {states: Set(Str), path: Set(Str), content: Str -> Str};
  @typeAlias: entry = {enter: Set(Str), defaultEntry: Set(Str), historyContent: Str -> Str,
                       roots: Set(Str), path: Set(Str)};
*)
AppendixDTypes == TRUE

CONSTANTS
    \* the <state>, <parallel>, <final> and <history> ids
    \* @type: Set(Str);
    States,
    \* the <scxml> element, not one of States
    \* @type: Str;
    Root,
    \* [States -> {"state", "parallel", "final", "history"}]
    \* @type: Str -> Str;
    Kind,
    \* [States -> States \cup {Root}]
    \* @type: Str -> Str;
    Parent,
    \* every state once, in document order
    \* @type: Seq(Str);
    DocumentOrder,
    \* [the history states -> {"shallow", "deep"}]
    \* @type: Str -> Str;
    HistoryType,
    \* the rows, in document order
    \* @type: Seq($row);
    Transitions,
    \* [States -> the block of each <onentry> handler, in document order]
    \* @type: Str -> Seq(Str);
    OnEntry,
    \* [States -> the block of each <onexit> handler, in document order]
    \* @type: Str -> Seq(Str);
    OnExit,
    \* the datamodel the session starts with
    \* @type: $data;
    Data0,
    \* the block that binds each <data> whose value is computed, in document
    \* order, or NoContent
    \* @type: Str;
    BindData,
    \* Guard(cond, datamodel, event, configuration): a condition's answer
    \* @type: (Str, $data, $event, Set(Str)) => $condition;
    Guard(_, _, _, _),
    \* Execute(block, datamodel, event, configuration, pending): an Effect,
    \* pending the delayed sends pending as the block begins
    \* @type: (Str, $data, $event, Set(Str), Seq($pending)) => $effect;
    Execute(_, _, _, _, _),
    \* the states that invoke a seam: each <invoke type="sce:seam"> of theirs
    \* is a call of it (docs/adr/0170, order step 8)
    \* @type: Set(Str);
    Invokers,
    \* the states the seams the document calls may start in
    \* @type: Set($services);
    ServicesStart,
    \* [the tag of each event that is an entry of a journal a state takes ->
    \* the states that take it]: such an event comes from outside only while
    \* one of them is active (docs/adr/0243, D5)
    \* @type: Str -> Set(Str);
    Takers,
    \* Invoke(state, datamodel, event, configuration, services): every answer
    \* the invocations of the state, in document order, may give, from the
    \* state the seams are in, as their contracts allow
    \* @type: (Str, $data, $event, Set(Str), $services) => Set($answer);
    Invoke(_, _, _, _, _),
    \* Sample(start, datamodel): every datamodel the environment may give as
    \* a turn opens, the session's first where start holds
    \* @type: (Bool, $data) => Set($data);
    Sample(_, _),
    \* [the tag of each event -> the sequence of its name's tokens]
    \* @type: Str -> Seq(Str);
    EventName,
    \* the event of no name, which selects the eventless transitions
    \* @type: $event;
    NoEvent,
    \* [States -> done.state.<id>]
    \* @type: Str -> $event;
    Done,
    \* StructureOf the tables above, which the document's module defines once
    \* @type: $structure;
    Structure,
    \* the events that may come from outside
    \* @type: Set($event);
    Outside,
    \* the most of them that come
    \* @type: Int;
    MaxOutside,
    \* each comes only when the machine is Settled
    \* @type: Bool;
    ArriveSettled,
    \* @type: Bool;
    CutToTLC,
    \* @type: Bool;
    BoundInBytes,
    \* @type: Bool;
    AdditionChecked,
    \* @type: Bool;
    TruncatedQuotient,
    \* @type: Bool;
    PutInPlace,
    \* @type: Bool;
    WalkInPutOrder,
    \* @type: Bool;
    FailureEndsBlock,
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

LOCAL INSTANCE DocumentTables
LOCAL INSTANCE Effects

VARIABLES
    \* the active states
    \* @type: Set(Str);
    configuration,
    \* [the history states -> the states recorded, or {}]
    \* @type: Str -> Set(Str);
    historyValue,
    \* @type: $data;
    datamodel,
    \* @type: Seq($event);
    internalQueue,
    \* @type: Seq($event);
    externalQueue,
    \* the delayed sends not yet due, in the order made, each with its id, its
    \* mark and the queue it comes due onto or the output it tells
    \* (Effects.tla's Timed)
    \* @type: Seq($pending);
    delayed,
    \* datamodel["_event"]: the event being processed
    \* @type: $event;
    currentEvent,
    \* "start", "loop" (running), "exit", "end"
    \* @type: Str;
    phase,
    \* what the last step did, in order
    \* @type: $told;
    told,
    \* how many events have come from outside
    \* @type: Int;
    arrived,
    \* the top-level final state the session ended in
    \* @type: Str;
    outcome,
    \* the states entered and not exited since the last calls were made, whose
    \* invocations are made once the macrostep is done (statesToInvoke)
    \* @type: Set(Str);
    invoking,
    \* the state of the seams the document calls, which only a call moves
    \* @type: $services;
    services,
    \* the completions of the calls that wait, each with the state that made
    \* its call, in the order the calls were made
    \* @type: Seq($awaited);
    awaited

vars == <<configuration, historyValue, datamodel, internalQueue, externalQueue,
          delayed, currentEvent, phase, told, arrived, outcome, invoking, services,
          awaited>>

\* @type: Set(Str);
Histories == {s \in States : Kind[s] = "history"}

\* @type: Set(Int);
Rows == DOMAIN Transitions

\* §scxml-D-getChildStates: the <state>, <final> and <parallel> children.
\* @type: Str -> Set(Str);
ChildrenOf == [s \in States \cup {Root} |->
                 {c \in States : Parent[c] = s /\ Kind[c] # "history"}]

\* @type: Str => Bool;
IsHistory(s) == Kind[s] = "history"
\* @type: Str => Bool;
IsFinal(s) == Kind[s] = "final"
\* @type: Str => Bool;
IsParallel(s) == Kind[s] = "parallel"
\* @type: Str => Bool;
IsCompound(s) == Kind[s] = "state" /\ ChildrenOf[s] # {}
\* @type: Str => Bool;
IsAtomic(s) == IsFinal(s) \/ (Kind[s] = "state" /\ ChildrenOf[s] = {})
\* @type: Str => Bool;
IsCompoundOrScxml(s) == s = Root \/ IsCompound(s)

\* The proper ancestors of each state, its parent first and the scxml element
\* last, and the set of them, as the document's structure holds them.
\* @type: Str -> Seq(Str);
PathOf == Structure.path

\* @type: Str -> Set(Str);
AncestorsOf == Structure.ancestors

\* §scxml-D-isDescendant
\* @type: (Str, Str) => Bool;
IsDescendant(s1, s2) == s2 \in AncestorsOf[s1]

\* §scxml-D-getProperAncestors: in ancestry order, up to and including the
\* scxml element when stop is None, else up to stop and without it; nothing
\* when stop is s, its parent's descendant, or no ancestor of it.
\* @type: (Str, Str) => Seq(Str);
ProperAncestors(s, stop) ==
    LET \* @type: Str => Bool;
        Below(a) == IsDescendant(a, stop)
    IN IF stop = None THEN PathOf[s]
       ELSE IF IsDescendant(s, stop) THEN SelectSeq(PathOf[s], Below)
       ELSE <<>>

\* @type: Seq(a) => Seq(a);
Reverse(sq) ==
    LET \* @type: (Seq(a), a) => Seq(a);
        Prepend(reversed, x) == <<x>> \o reversed
    IN FoldSeqLeftStrict(Prepend, <<>>, sq)

\* A set of states in document order, which is entryOrder; exitOrder is its
\* reverse (§scxml-D-enterStates, §scxml-D-exitStates).
\* @type: Set(Str) => Seq(Str);
InDocumentOrder(S) ==
    LET \* @type: Str => Bool;
        Member(x) == x \in S
    IN SelectSeq(DocumentOrder, Member)

\* @type: Set(Str) => Seq(Str);
EntrySequence(S) == IF EntryOrder THEN InDocumentOrder(S) ELSE Reverse(InDocumentOrder(S))
\* @type: Set(Str) => Seq(Str);
ExitSequence(S) == IF ExitOrder THEN Reverse(InDocumentOrder(S)) ELSE InDocumentOrder(S)

\* @type: Seq(Str);
HistoryOrder == InDocumentOrder(Histories)

\* s.transition.sort(documentOrder), of each state.
\* @type: Str -> Seq(Int);
RowsBySource == Structure.rows

\* @type: Str => Seq(Int);
TransitionsOf(s) == RowsBySource[s]

\* @type: Set(Str);
Compounds == {x \in States : IsCompound(x)}

\* The row of the initial transition of each state and of the document, and
\* of the default transition of each history, or 0.
\* @type: Str -> Int;
InitialOf == Structure.initial
\* @type: Str -> Int;
DefaultOf == Structure.default

\* What a module that instantiates this one assumes of the tables it gives:
\* well formed, the structure derived from them, every compound state and
\* the document with an initial transition, every history with a default
\* one, no row whose targets are one another's ancestors, and the empty name
\* of NoEvent.
\* @type: Bool;
TablesHold ==
    /\ Root \notin States
    /\ None \notin States \cup {Root}
    /\ DOMAIN Kind = States
    /\ \A s \in States : Kind[s] \in {"state", "parallel", "final", "history"}
    /\ DOMAIN Parent = States
    /\ \A s \in States : Parent[s] \in States \cup {Root}
    /\ Len(DocumentOrder) = Cardinality(States)
    /\ Range(DocumentOrder) = States
    /\ \A i \in DOMAIN DocumentOrder :
           \/ Parent[DocumentOrder[i]] = Root
           \/ \E j \in DOMAIN DocumentOrder : j < i /\ DocumentOrder[j] = Parent[DocumentOrder[i]]
    /\ DOMAIN HistoryType = Histories
    /\ DOMAIN OnEntry = States
    /\ DOMAIN OnExit = States
    /\ DOMAIN Done = States
    /\ Invokers \subseteq States
    /\ ServicesStart # {}
    /\ DOMAIN Takers \subseteq DOMAIN EventName
    /\ \A t \in DOMAIN Takers : Takers[t] # {} /\ Takers[t] \subseteq States
    /\ \A r \in Rows : Transitions[r].source \in States \cup {Root}
    /\ Structure = StructureOf(States, Parent, DocumentOrder, Transitions, Root)
    /\ \A s \in Compounds \cup {Root} : InitialOf[s] # 0
    /\ \A h \in Histories : DefaultOf[h] # 0
    /\ \A r \in Rows : \A i, j \in DOMAIN Transitions[r].target :
           i # j => ~IsDescendant(Transitions[r].target[i], Transitions[r].target[j])
    /\ VariantTag(NoEvent) \in DOMAIN EventName
    /\ EventName[VariantTag(NoEvent)] = <<>>

\* The global variables of the algorithm as one value, which each procedure
\* below takes and gives (§scxml-D-GlobalVariables); running is phase = "loop".
\* calls is no variable: the calls of the host the step has made so far, in
\* the order made, which each step starts without and tells; cut, whether it
\* computed Beyond, is no variable either; nor is armed, the delayed sends
\* pending as the step began, whose marks no send the step makes takes
\* (Effects.tla's FreeMark); nor is made, the sends the step made, each by
\* its mark and its delay (Effects.tla's TimedMade), which no step here
\* reads and a timed module reads to give each its time (docs/adr/0115,
\* D15). inv is statesToInvoke.
\* @type: $machine;
Machine == [conf |-> configuration, hist |-> historyValue, data |-> datamodel,
            intq |-> internalQueue, extq |-> externalQueue, delayed |-> delayed,
            armed |-> delayed, event |-> currentEvent, phase |-> phase, calls |-> <<>>,
            cut |-> FALSE, made |-> <<>>, inv |-> invoking]

\* @type: $told;
NoTold == [exited |-> <<>>, fired |-> <<>>, entered |-> <<>>, called |-> <<>>]

\* The global variables at §scxml-D-interpret, before the datamodel is bound,
\* as the one value Machine is: what Init gives the variables, and the
\* record a statechart taken a macrostep at a time beside the machine starts
\* from (an observer, docs/adr/0115, D15). It has every field Machine has.
\* @type: $machine;
Unstarted == [conf |-> {}, hist |-> [h \in Histories |-> {}], data |-> Data0,
              intq |-> <<>>, extq |-> <<>>, delayed |-> <<>>, armed |-> <<>>,
              event |-> NoEvent, phase |-> "start", calls |-> <<>>, cut |-> FALSE,
              made |-> <<>>, inv |-> {}]

\* m as the variables keep it: the calls a step made are told, never kept,
\* and the sends it made are kept only as they are pending.
\* @type: $machine => $machine;
Kept(m) == [m EXCEPT !.calls = <<>>, !.cut = FALSE, !.made = <<>>]

\* executeContent of one block: it reads the datamodel, the event, the
\* configuration and the delayed sends pending at this moment; the queues
\* take what it raises and sends, the delayed sends its timers in the order
\* set (Effects.tla's Timed), the step's calls the calls it makes, in the
\* order it makes them, and the sends it made those its timers made.
\* @type: (Str, $machine) => $machine;
RunBlock(b, m) ==
    IF b = NoContent THEN m
    ELSE LET blockEffect == Execute(b, m.data, m.event, m.conf, m.delayed)
         IN [m EXCEPT !.data = blockEffect.data, !.intq = @ \o blockEffect.raise,
                      !.extq = @ \o blockEffect.send,
                      !.delayed = Timed(@, blockEffect.timers, m.armed),
                      !.calls = @ \o blockEffect.call, !.cut = @ \/ blockEffect.cut,
                      !.made = @ \o TimedMade(m.delayed, blockEffect.timers, m.armed)]

\* Each block of bs in turn, each a separate executeContent.
\* @type: (Seq(Str), $machine) => $machine;
RunBlocks(bs, m) ==
    LET \* @type: ($machine, Str) => $machine;
        Run(acc, b) == RunBlock(b, acc)
    IN FoldSeqLeftStrict(Run, m, bs)

\* §scxml-3.12.1: a descriptor matches a name whose tokens it is, or a prefix
\* of them; "*" matches every name. A descriptor that ends in ".*" is written
\* without it. An event's name is read through the table of names.
\* @type: (Set(Seq(Str)), $event) => Bool;
NameMatch(descriptors, e) ==
    LET name == EventName[VariantTag(e)]
    IN \E d \in descriptors : d = <<"*">> \/ (Len(d) <= Len(name) /\ SubSeq(name, 1, Len(d)) = d)

\* Whether the row t is one the event e may select: an eventless transition
\* where e is NoEvent, else one whose descriptors match e.
\* @type: (Int, $event) => Bool;
EventMatches(t, e) ==
    IF e = NoEvent
    THEN Transitions[t].events = {}
    ELSE Transitions[t].events # {} /\ NameMatch(Transitions[t].events, e)

\* conditionMatch: what the condition of the row t answers in m; a row with
\* none holds.
\* @type: (Int, $machine) => $condition;
ConditionOf(t, m) ==
    IF Transitions[t].cond = NoCond THEN Holds(TRUE)
    ELSE Guard(Transitions[t].cond, m.data, m.event, m.conf)

\* The first transition, in document order, of the first state of ss that the
\* event e enables, or 0, with the errors the conditions it tested raised, in
\* the order tested, and whether one computed Beyond. A condition is tested
\* only where the row's descriptors match.
\* @type: (Seq(Str), $event, $machine) => {t: Int, raise: Seq($event), cut: Bool};
FirstEnabled(ss, e, m) ==
    LET \* @type: ({t: Int, raise: Seq($event), cut: Bool}, Int) => {t: Int, raise: Seq($event), cut: Bool};
        Try(acc, t) ==
            IF acc.t # 0 \/ ~EventMatches(t, e) THEN acc
            ELSE LET c == ConditionOf(t, m)
                 IN [t |-> IF c.holds THEN t ELSE 0,
                     raise |-> acc.raise \o c.raise, cut |-> acc.cut \/ c.cut]
        \* @type: ({t: Int, raise: Seq($event), cut: Bool}, Str) => {t: Int, raise: Seq($event), cut: Bool};
        InState(acc, s) == FoldSeqLeftStrict(Try, acc, TransitionsOf(s))
    IN FoldSeqLeftStrict(InState, [t |-> 0, raise |-> <<>>, cut |-> FALSE], ss)

\* The states the targets ts stand for (§scxml-D-getEffectiveTargetStates): a
\* history by its value, or by its default transition's targets where it has
\* none; with what entering a history adds (§scxml-D-addDescendantStatesToEnter):
\* the states between each state it stands for and its parent, and the
\* content of a default transition, by the parent it runs at. Each pass
\* expands every history reached, so as many passes as histories follow any
\* chain of defaults.
\* @type: (Seq(Str), $machine) => $resolved;
Resolve(ts, m) ==
    LET \* @type: ({todo: Set(Str), states: Set(Str), path: Set(Str), content: Str -> Str}, Str) => {todo: Set(Str), states: Set(Str), path: Set(Str), content: Str -> Str};
        Unfold(acc, h) ==
            IF h \notin acc.todo THEN acc
            ELSE IF m.hist[h] # {}
            THEN [acc EXCEPT
                     !.todo = @ \ {h},
                     !.states = @ \cup m.hist[h],
                     !.path = @ \cup UNION {Range(ProperAncestors(v, Parent[h])) : v \in m.hist[h]}]
            ELSE LET d == Transitions[DefaultOf[h]]
                 IN [acc EXCEPT
                        !.todo = (@ \ {h}) \cup (Range(d.target) \cap Histories),
                        !.states = @ \cup (Range(d.target) \ Histories),
                        !.path = @ \cup UNION {Range(ProperAncestors(v, Parent[h])) : v \in Range(d.target)},
                        !.content[Parent[h]] = d.content]
        \* @type: ({todo: Set(Str), states: Set(Str), path: Set(Str), content: Str -> Str}, Str) => {todo: Set(Str), states: Set(Str), path: Set(Str), content: Str -> Str};
        Pass(acc, x) == FoldSeqLeftStrict(Unfold, acc, HistoryOrder)
        unresolved == [todo |-> Range(ts) \cap Histories, states |-> Range(ts) \ Histories,
                  path |-> {}, content |-> [s \in States |-> NoContent]]
        resolved == FoldSeqLeftStrict(Pass, unresolved, HistoryOrder)
    IN [states |-> resolved.states, path |-> resolved.path, content |-> resolved.content]

\* §scxml-D-getEffectiveTargetStates
\* @type: (Seq(Str), $machine) => Set(Str);
EffectiveTargets(targets, m) == Resolve(targets, m).states

\* §scxml-D-findLCCA
\* @type: (Str, Set(Str)) => Str;
FindLCCA(source, targets) ==
    LET \* @type: Str => Bool;
        Common(a) == IsCompoundOrScxml(a) /\ \A s \in targets : IsDescendant(s, a)
    IN Head(SelectSeq(ProperAncestors(source, None), Common))

\* §scxml-D-getTransitionDomain. The document's <initial> transition has the
\* scxml element as its only ancestor, which is so its domain.
\* @type: (Int, $machine) => Str;
TransitionDomain(t, m) ==
    LET row == Transitions[t]
        tstates == EffectiveTargets(row.target, m)
    IN IF tstates = {} THEN None
       ELSE IF row.source = Root THEN Root
       ELSE IF /\ row.type = "internal"
               /\ IsCompound(row.source)
               /\ \A s \in tstates : IsDescendant(s, row.source)
            THEN row.source
       ELSE FindLCCA(row.source, tstates)

\* §scxml-D-computeExitSet
\* @type: (Seq(Int), $machine) => Set(Str);
ComputeExitSet(ts, m) ==
    UNION {{s \in m.conf : IsDescendant(s, TransitionDomain(ts[i], m))} :
           i \in {j \in DOMAIN ts : Transitions[ts[j]].target # <<>>}}

\* @type: (Int, Int, $machine) => Bool;
Conflict(t1, t2, m) == ComputeExitSet(<<t1>>, m) \cap ComputeExitSet(<<t2>>, m) # {}

\* §scxml-D-removeConflictingTransitions: t1 is preempted by a conflicting
\* t2 whose source it does not descend from; else it preempts every
\* conflicting t2, which all are then its ancestors'.
\* @type: (Seq(Int), $machine) => Seq(Int);
RemoveConflictingTransitions(ts, m) ==
    LET \* @type: (Seq(Int), Int) => Seq(Int);
        Keep(kept, t1) ==
            LET \* @type: Int => Bool;
                Against(t2) == Conflict(t1, t2, m)
                \* @type: Int => Bool;
                Apart(t2) == ~Conflict(t1, t2, m)
                against == SelectSeq(kept, Against)
                preempted == \E i \in DOMAIN against :
                                 ~IsDescendant(Transitions[t1].source, Transitions[against[i]].source)
            IN IF preempted THEN kept ELSE Append(SelectSeq(kept, Apart), t1)
    IN IF RemoveConflicts THEN FoldSeqLeftStrict(Keep, <<>>, ts) ELSE ts

\* For each atomic state in document order, the first enabled transition of it
\* and then of its ancestors in ancestry order, each once, with the errors the
\* conditions tested raised.
\* @type: ($event, $machine) => $selection;
Select(e, m) ==
    LET atomic == InDocumentOrder({s \in m.conf : IsAtomic(s)})
        \* @type: ($selection, Str) => $selection;
        Pick(acc, a) ==
            LET found == FirstEnabled(<<a>> \o ProperAncestors(a, None), e, m)
            IN [ts |-> IF found.t # 0 /\ found.t \notin Range(acc.ts)
                       THEN Append(acc.ts, found.t) ELSE acc.ts,
                raise |-> acc.raise \o found.raise,
                cut |-> acc.cut \/ found.cut]
        picked == FoldSeqLeftStrict(Pick, [ts |-> <<>>, raise |-> <<>>, cut |-> FALSE], atomic)
    IN [picked EXCEPT !.ts = RemoveConflictingTransitions(@, m)]

\* §scxml-D-selectEventlessTransitions
\* @type: $machine => $selection;
SelectEventlessTransitions(m) == Select(NoEvent, m)

\* §scxml-D-selectTransitions
\* @type: ($event, $machine) => $selection;
SelectTransitions(e, m) == Select(e, m)

\* The history value of h when its parent is exited from configuration conf.
\* @type: (Str, Set(Str)) => Set(Str);
Recorded(h, conf) ==
    IF HistoryType[h] = "deep" /\ DeepHistory
    THEN {s \in conf : IsAtomic(s) /\ IsDescendant(s, Parent[h])}
    ELSE {s \in conf : Parent[s] = Parent[h]}

\* Each state of order in turn runs its <onexit> handlers and leaves the
\* configuration right after them (§scxml-D-exitStates,
\* §scxml-D-exitInterpreter), so a block of a parent's <onexit> reads In()
\* of a child that has left as false.
\* @type: (Seq(Str), $machine) => $machine;
ExitEach(order, m) ==
    LET \* @type: ($machine, Str) => $machine;
        Leave(acc, s) ==
            LET afterOnExit == RunBlocks(OnExit[s], acc)
            IN IF ExitOneByOne THEN [afterOnExit EXCEPT !.conf = @ \ {s}] ELSE afterOnExit
    IN FoldSeqLeftStrict(Leave, m, order)

\* §scxml-D-exitStates: the history of each exited state is recorded from the
\* configuration before any is exited; then each runs its <onexit> and leaves,
\* and is invoked no more.
\* @type: (Seq(Int), $machine) => {m: $machine, exited: Seq(Str)};
ExitStates(ts, m) ==
    LET toExit == ComputeExitSet(ts, m)
        exitSeq == ExitSequence(toExit)
        hist == [h \in Histories |->
                   IF RecordHistory /\ Parent[h] \in toExit THEN Recorded(h, m.conf) ELSE m.hist[h]]
        exitedAll == ExitEach(exitSeq, [m EXCEPT !.hist = hist])
    IN [m |-> [exitedAll EXCEPT !.conf = @ \ toExit, !.inv = @ \ toExit], exited |-> exitSeq]

\* The content written by the later of two, state by state.
\* @type: (Str -> Str, Str -> Str) => Str -> Str;
Overlay(old, new) == [s \in DOMAIN old |-> IF new[s] # NoContent THEN new[s] ELSE old[s]]

\* §scxml-D-computeEntrySet, with §scxml-D-addDescendantStatesToEnter and
\* §scxml-D-addAncestorStatesToEnter, in closed form. Each transition gives
\* the states its targets stand for (roots), and the states between them and
\* its domain where EnterAncestors (path): as docs/adr/0191 amends the
\* recommendation, an active state is no state to enter, so where
\* EntryUpToActive holds the ancestors of the roots that are not active, up
\* to the scxml element, which is up to the domain exitStates exited below,
\* and where HistoryEntryInactive holds the states between what a history
\* stands for and its parent that are not active; m is the machine with the
\* exit set gone, as enterStates reads it. The walk from a compound state's
\* initial targets meets only states below one being entered, none active,
\* so the guard is left out of it. Then one fold over the document
\* order decides each state, its parent decided before it. A state is
\* entered where it is a root or on a path; or where it is a child of an
\* entered parallel state and no root and no state on a path is it or below
\* it (FillParallel), when it is descended into as a root is. A compound
\* state descended into is entered by default: its initial transition's
\* targets become roots, and the states between them and it a path.
\* @type: (Seq(Int), $machine) => $entry;
ComputeEntrySet(ts, m) ==
    LET \* @type: ($entry, Int) => $entry;
        FromTransition(acc, t) ==
            LET targetsResolved == Resolve(Transitions[t].target, m)
                up == IF ~EnterAncestors THEN {}
                      ELSE IF EntryUpToActive
                      THEN UNION {{a \in Range(ProperAncestors(s, Root)) : a \notin m.conf} :
                                  s \in targetsResolved.states}
                      ELSE UNION {Range(ProperAncestors(s, TransitionDomain(t, m))) : s \in targetsResolved.states}
                historyPath == IF HistoryEntryInactive THEN targetsResolved.path \ m.conf
                               ELSE targetsResolved.path
            IN [acc EXCEPT !.roots = @ \cup targetsResolved.states,
                           !.path = (@ \cup historyPath) \cup up,
                           !.historyContent = Overlay(@, targetsResolved.content)]
        \* @type: ($entry, Str) => $entry;
        Visit(acc, x) ==
            IF IsHistory(x) THEN acc
            ELSE LET filled == /\ FillParallel
                               /\ Parent[x] # Root
                               /\ IsParallel(Parent[x])
                               /\ Parent[x] \in acc.enter
                               /\ ~\E f \in acc.roots \cup acc.path : f = x \/ IsDescendant(f, x)
                     descended == x \in acc.roots \/ filled
                 IN IF ~descended /\ x \notin acc.path THEN acc
                    ELSE IF descended /\ IsCompound(x)
                    THEN LET initial == Transitions[InitialOf[x]]
                             initialResolved == Resolve(initial.target, m)
                             between == UNION {Range(ProperAncestors(s, x)) : s \in Range(initial.target)}
                         IN [acc EXCEPT !.enter = @ \cup {x},
                                        !.defaultEntry = @ \cup {x},
                                        !.roots = @ \cup initialResolved.states,
                                        !.path = (@ \cup initialResolved.path) \cup between,
                                        !.historyContent = Overlay(@, initialResolved.content)]
                    ELSE [acc EXCEPT !.enter = @ \cup {x}]
        noEntry == [enter |-> {}, defaultEntry |-> {},
                  historyContent |-> [s \in States |-> NoContent], roots |-> {}, path |-> {}]
    IN FoldSeqLeftStrict(Visit, FoldSeqLeftStrict(FromTransition, noEntry, ts), DocumentOrder)

\* §scxml-D-isInFinalState, of every state at once in conf: one fold over
\* the reversed document order, which decides each child before its parent.
\* @type: Set(Str) => (Str -> Bool);
InFinal(conf) ==
    LET \* @type: (Str -> Bool, Str) => Str -> Bool;
        Decide(fin, x) ==
            [fin EXCEPT ![x] =
                IF IsCompound(x) THEN \E c \in ChildrenOf[x] : IsFinal(c) /\ c \in conf
                ELSE IF IsParallel(x) THEN \A c \in ChildrenOf[x] : fin[c]
                ELSE FALSE]
    IN FoldSeqLeftStrict(Decide, [x \in States |-> FALSE], Reverse(DocumentOrder))

\* §scxml-D-isInFinalState
\* @type: (Str, Set(Str)) => Bool;
InFinalState(s, conf) == InFinal(conf)[s]

\* The end of enterStates for a final state s: the top level stops running;
\* else done.state of its parent, and of the parallel state above it once
\* every region of that state is in a final state.
\* @type: (Str, $machine) => $machine;
EnteredFinal(s, m) ==
    IF Parent[s] = Root THEN [m EXCEPT !.phase = "exit"]
    ELSE LET p == Parent[s]
             gp == Parent[p]
             withDone == IF DoneCompound THEN [m EXCEPT !.intq = Append(@, Done[p])] ELSE m
         IN IF /\ gp # Root
               /\ DoneParallel
               /\ IsParallel(gp)
               /\ \A c \in ChildrenOf[gp] : InFinalState(c, withDone.conf)
            THEN [withDone EXCEPT !.intq = Append(@, Done[gp])]
            ELSE withDone

\* §scxml-D-enterStates: each state in entry order joins the configuration,
\* and the states to invoke where it invokes, then runs its <onentry>
\* handlers, its initial transition's content where it is entered by default,
\* and the content of a history's default transition run at it.
\* @type: (Seq(Int), $machine) => {m: $machine, entered: Seq(Str)};
EnterStates(ts, m) ==
    LET entry == ComputeEntrySet(ts, m)
        entrySeq == EntrySequence(entry.enter)
        \* @type: ($machine, Str) => $machine;
        EnterOne(acc, s) ==
            LET joined == [acc EXCEPT !.conf = @ \cup {s},
                                      !.inv = IF s \in Invokers THEN @ \cup {s} ELSE @]
                afterOnEntry == RunBlocks(OnEntry[s], joined)
                m2 == IF s \in entry.defaultEntry
                      THEN RunBlock(Transitions[InitialOf[s]].content, afterOnEntry)
                      ELSE afterOnEntry
                m3 == RunBlock(entry.historyContent[s], m2)
            IN IF IsFinal(s) THEN EnteredFinal(s, m3) ELSE m3
    IN [m |-> FoldSeqLeftStrict(EnterOne, m, entrySeq), entered |-> entrySeq]

\* §scxml-D-microstepProcedure: exit, §scxml-D-executeTransitionContent, enter.
\* The calls are those of the onexit blocks, the transitions' content and the
\* entry's blocks, in the order they ran.
\* @type: (Seq(Int), $machine) => $result;
Microstep(ts, m) ==
    LET exited == ExitStates(ts, m)
        \* @type: ($machine, Int) => $machine;
        Fire(acc, t) == RunBlock(Transitions[t].content, acc)
        afterContent == FoldSeqLeftStrict(Fire, exited.m, ts)
        enteredStep == EnterStates(ts, afterContent)
    IN [m |-> enteredStep.m,
        told |-> [exited |-> exited.exited, fired |-> ts, entered |-> enteredStep.entered,
                  called |-> enteredStep.m.calls]]

\* The event m.event, dequeued: the errors its selection raised queued, and
\* the microstep of what it enables, or none.
\* @type: $machine => $result;
TakeEvent(m) ==
    LET takenSel == SelectTransitions(m.event, m)
        takenRaised == [m EXCEPT !.intq = @ \o takenSel.raise, !.cut = @ \/ takenSel.cut]
    IN IF takenSel.ts = <<>> THEN [m |-> takenRaised, told |-> NoTold] ELSE Microstep(takenSel.ts, takenRaised)

\* §scxml-D-mainEventLoop, the macrostep: the errors the eventless selection
\* raised are queued; then an eventless microstep, else an internal event.
\* @type: $machine => $result;
NextInMacrostep(m) ==
    LET eventlessSel == SelectEventlessTransitions(m)
        eventlessRaised == [m EXCEPT !.intq = @ \o eventlessSel.raise, !.cut = @ \/ eventlessSel.cut]
    IN IF eventlessSel.ts # <<>> THEN Microstep(eventlessSel.ts, eventlessRaised)
       ELSE IF eventlessRaised.intq # <<>>
       THEN TakeEvent([eventlessRaised EXCEPT !.intq = Tail(@), !.event = Head(eventlessRaised.intq)])
       ELSE [m |-> eventlessRaised, told |-> NoTold]

\* The macrostep of m is done: no eventless transition is enabled and nothing
\* is on its internal queue, nor raised by testing for one.
\* @type: $machine => Bool;
MacrostepDone(m) ==
    LET doneSel == SelectEventlessTransitions(m)
    IN doneSel.ts = <<>> /\ m.intq \o doneSel.raise = <<>>

\* The machine is settled: running, its macrostep done, its calls made, and
\* nothing from outside waiting on its external queue. Where ArriveSettled
\* holds, the environment gives an event and a delayed send comes due only
\* then (docs/adr/0115, D15).
\* @type: Bool;
Settled == phase = "loop" /\ MacrostepDone(Machine) /\ invoking = {} /\ externalQueue = <<>>

\* The datamodels an event from outside or a delayed send coming due leaves:
\* to a Settled machine it opens a turn, and the environment gives the
\* inputs again (Sample); else it joins the turn under way (docs/adr/0172,
\* D6).
\* @type: Set($data);
TurnOpened == IF Settled THEN Sample(FALSE, datamodel) ELSE {datamodel}

\* The completions of aw whose call's state is not among the states exited:
\* the exit of a state cancels its invocations, and a completion that comes
\* after the cancel is dropped (docs/adr/0243, D1).
\* @type: (Seq($awaited), Seq(Str)) => Seq($awaited);
NotCancelled(aw, exited) ==
    LET \* @type: (Seq($awaited), $awaited) => Seq($awaited);
        KeepOne(acc, w) ==
            IF \E j \in DOMAIN exited : exited[j] = w.state THEN acc ELSE Append(acc, w)
    IN FoldSeqLeftStrict(KeepOne, <<>>, aw)

\* @type: $result => Bool;
Becomes(r) ==
    /\ configuration' = r.m.conf
    /\ historyValue' = r.m.hist
    /\ datamodel' = r.m.data
    /\ internalQueue' = r.m.intq
    /\ externalQueue' = r.m.extq
    /\ delayed' = r.m.delayed
    /\ currentEvent' = r.m.event
    /\ phase' = r.m.phase
    /\ told' = r.told
    /\ invoking' = r.m.inv
    /\ services' = services
    /\ awaited' = NotCancelled(awaited, r.told.exited)

\* §scxml-D-interpret, before the datamodel is bound.
\* @type: Bool;
Init ==
    /\ configuration = Unstarted.conf
    /\ historyValue = Unstarted.hist
    /\ datamodel \in Sample(TRUE, Unstarted.data)
    /\ internalQueue = Unstarted.intq
    /\ externalQueue = Unstarted.extq
    /\ delayed = Unstarted.delayed
    /\ currentEvent = Unstarted.event
    /\ phase = Unstarted.phase
    /\ told = NoTold
    /\ arrived = 0
    /\ outcome = None
    /\ invoking = Unstarted.inv
    /\ services \in ServicesStart
    /\ awaited = <<>>

\* Each kind of step the interpreter takes is a guard, a predicate of the
\* current state, and its result, a function of the current state; the
\* action is the one taking the other.

\* §scxml-D-interpret from m: every <data> bound, running, then enterStates on
\* the document's initial transition.
\* @type: $machine => $result;
StartFrom(m) ==
    LET bound == RunBlock(BindData, [m EXCEPT !.phase = "loop"])
        enteredStart == EnterStates(<<InitialOf[Root]>>, bound)
    IN [m |-> enteredStart.m,
        told |-> [NoTold EXCEPT !.fired = <<InitialOf[Root]>>, !.entered = enteredStart.entered,
                                !.called = enteredStart.m.calls]]

\* @type: Bool;
CanStart == phase = "start"
\* @type: $result;
StartResult == StartFrom(Machine)

\* @type: $selection;
EventlessSelection == SelectEventlessTransitions(Machine)

\* §scxml-D-mainEventLoop, the macrostep: an eventless microstep first.
\* @type: Bool;
CanEventless == phase = "loop" /\ EventlessSelection.ts # <<>>
\* @type: $result;
EventlessResult == NextInMacrostep(Machine)

\* §scxml-D-mainEventLoop, the macrostep: else an internal event, the errors
\* the eventless selection raised among them.
\* @type: Bool;
CanInternal ==
    /\ phase = "loop"
    /\ EventlessSelection.ts = <<>>
    /\ internalQueue \o EventlessSelection.raise # <<>>
\* @type: $result;
InternalResult == NextInMacrostep(Machine)

\* §scxml-D-mainEventLoop: an external event once the macrostep is done and
\* its calls are made.
\* @type: Bool;
CanExternal ==
    /\ phase = "loop"
    /\ externalQueue # <<>>
    /\ RunToCompletion => (MacrostepDone(Machine) /\ invoking = {})
\* @type: $result;
ExternalResult == TakeEvent([Machine EXCEPT !.extq = Tail(@), !.event = Head(externalQueue)])

\* §scxml-D-exitInterpreter: every state exited in exit order, each leaving
\* right after its own <onexit>; the top-level final state, then the only
\* one active, is the session's done event.
\* @type: Bool;
CanStop == phase = "exit"
\* @type: $result;
StopResult ==
    LET stopSeq == ExitSequence(configuration)
        stopped == ExitEach(stopSeq, Machine)
    IN [m |-> [stopped EXCEPT !.conf = {}, !.phase = "end", !.inv = {}],
        told |-> [NoTold EXCEPT !.exited = stopSeq, !.called = stopped.calls]]
\* @type: Str;
StopOutcome ==
    LET \* @type: (Str, Str) => Str;
        Top(found, s) ==
            IF found = None /\ s \in configuration /\ IsFinal(s) /\ Parent[s] = Root
            THEN s ELSE found
    IN FoldSeqLeftStrict(Top, None, DocumentOrder)

\* The answer of no call: nothing queued, no completion held, the seams as
\* they are, the precondition kept and nothing cut.
\* @type: $services => $answer;
NoAnswer(sv) ==
    [intq |-> <<>>, extq |-> <<>>, wait |-> <<>>, services |-> sv, kept |-> TRUE, cut |-> FALSE]

\* The answer b of a call made after the calls that answered a: its events
\* and the completions it holds after theirs, the seams as b leaves them.
\* @type: ($answer, $answer) => $answer;
AnswerAfter(a, b) ==
    [intq |-> a.intq \o b.intq, extq |-> a.extq \o b.extq, wait |-> a.wait \o b.wait,
     services |-> b.services, kept |-> a.kept /\ b.kept, cut |-> a.cut \/ b.cut]

\* §scxml-D-mainEventLoop, once the macrostep is done: every state of m.inv
\* in entry order invokes, each from the state the seams are in after the
\* calls before it; every answer the calls may give together.
\* @type: ($machine, $services) => Set($answer);
Invoked(m, sv) ==
    LET \* @type: (Set($answer), Str) => Set($answer);
        StartOne(acc, s) ==
            UNION {{AnswerAfter(a, b) : b \in Invoke(s, m.data, m.event, m.conf, a.services)} :
                   a \in acc}
    IN FoldSeqLeftStrict(StartOne, {NoAnswer(sv)}, InDocumentOrder(m.inv))

\* The macrostep is done and states are left to invoke: the calls are made
\* before an external event is taken.
\* @type: Bool;
CanInvoke == phase = "loop" /\ invoking # {} /\ MacrostepDone(Machine)
\* @type: Set($answer);
InvokeAnswers == Invoked(Machine, services)

\* The step Appendix D would take next computes Beyond (Checked.tla): what it
\* computes is past TLC's range, so no step of the interpreter is taken. Never
\* where CutToTLC is false.
\* @type: Bool;
CutHere ==
    \/ CanStart /\ StartResult.m.cut
    \/ phase = "loop" /\ EventlessSelection.cut
    \/ CanEventless /\ EventlessResult.m.cut
    \/ CanInternal /\ InternalResult.m.cut
    \/ CanExternal /\ ExternalResult.m.cut
    \/ CanStop /\ StopResult.m.cut
    \/ CanInvoke /\ \E a \in InvokeAnswers : a.cut

\* @type: Bool;
Start == CanStart /\ ~CutHere /\ Becomes(StartResult) /\ UNCHANGED <<arrived, outcome>>
\* @type: Bool;
Eventless == CanEventless /\ ~CutHere /\ Becomes(EventlessResult) /\ UNCHANGED <<arrived, outcome>>
\* @type: Bool;
Internal == CanInternal /\ ~CutHere /\ Becomes(InternalResult) /\ UNCHANGED <<arrived, outcome>>
\* @type: Bool;
External == CanExternal /\ ~CutHere /\ Becomes(ExternalResult) /\ UNCHANGED <<arrived, outcome>>
\* @type: Bool;
Stop ==
    CanStop /\ ~CutHere /\ Becomes(StopResult) /\ outcome' = StopOutcome /\ UNCHANGED arrived

\* The calls the macrostep left to make, made: one answer of them, its events
\* onto the queues, the completions of the calls that wait held, and the
\* seams in the state it leaves them in. What a seam answers is its
\* contract's to choose, so the step is the environment's choice of an
\* answer, taken where the interpreter makes the calls.
\* @type: Bool;
Call ==
    /\ CanInvoke
    /\ ~CutHere
    /\ \E a \in InvokeAnswers :
           /\ internalQueue' = internalQueue \o a.intq
           /\ externalQueue' = externalQueue \o a.extq
           /\ awaited' = awaited \o a.wait
           /\ services' = a.services
    /\ invoking' = {}
    /\ told' = NoTold
    /\ UNCHANGED <<configuration, historyValue, datamodel, delayed, currentEvent, phase,
                   arrived, outcome>>

\* The i-th delayed send may come due: the machine is running, settled where
\* ArriveSettled holds, and, for a send to the internal queue, between
\* macrosteps, where the processor takes it in before the next macrostep
\* begins, once the calls the last one left to make are made.
\* @type: Int => Bool;
DueReady(i) ==
    /\ phase = "loop"
    /\ ArriveSettled => Settled
    /\ delayed[i].internal => (MacrostepDone(Machine) /\ invoking = {})

\* The environment: the i-th delayed send comes due, its event onto the
\* internal queue where the send was made to it, onto the external queue
\* where it was made to the session itself, and to a settled machine it
\* opens a turn (TurnOpened); one made out of the session is told as the
\* output it is (docs/adr/0214, D2), and leaves the machine as it is.
\* @type: Int => Bool;
Due(i) ==
    /\ DueReady(i)
    /\ internalQueue' = IF delayed[i].internal THEN Append(internalQueue, delayed[i].event)
                        ELSE internalQueue
    /\ externalQueue' = IF delayed[i].internal \/ delayed[i].out # <<>> THEN externalQueue
                        ELSE Append(externalQueue, delayed[i].event)
    /\ delayed' = SubSeq(delayed, 1, i - 1) \o SubSeq(delayed, i + 1, Len(delayed))
    /\ datamodel' \in IF delayed[i].out = <<>> THEN TurnOpened ELSE {datamodel}
    /\ told' = [NoTold EXCEPT !.called = delayed[i].out]
    /\ UNCHANGED <<configuration, historyValue, currentEvent,
                   phase, arrived, outcome, invoking, services, awaited>>

\* Whether the event e from outside is handed to the machine now: an entry of
\* a journal a state takes waits unread, with every later entry of the
\* journal, while no state that takes it is active, and comes once one is
\* (docs/adr/0243, D5); every other event is handed whenever it comes.
\* @type: $event => Bool;
Handed(e) ==
    VariantTag(e) \in DOMAIN Takers => Takers[VariantTag(e)] \cap configuration # {}

\* The environment: the event e comes from outside, while fewer than
\* MaxOutside have, where it is handed (Handed); where ArriveSettled holds,
\* to a settled machine, and uncounted. To a settled machine it opens a turn
\* (TurnOpened).
\* @type: $event => Bool;
Arrive(e) ==
    /\ phase = "loop"
    /\ Handed(e)
    /\ IF ArriveSettled THEN Settled ELSE arrived < MaxOutside
    /\ externalQueue' = Append(externalQueue, e)
    /\ arrived' = IF ArriveSettled THEN arrived ELSE arrived + 1
    /\ datamodel' \in TurnOpened
    /\ told' = NoTold
    /\ UNCHANGED <<configuration, historyValue, internalQueue, delayed,
                   currentEvent, phase, outcome, invoking, services, awaited>>

\* A completion held may come: the machine is running, and settled where
\* ArriveSettled holds, as an event from outside comes.
\* @type: Bool;
CompleteReady == phase = "loop" /\ (ArriveSettled => Settled)

\* The environment: the completion of the i-th call that waits comes, its
\* events onto the external queue, and to a settled machine it opens a turn
\* (TurnOpened), as an event from outside does (docs/adr/0243, D1). Never
\* where CallsComplete is false.
\* @type: Int => Bool;
Complete(i) ==
    /\ CallsComplete
    /\ CompleteReady
    /\ externalQueue' = externalQueue \o awaited[i].events
    /\ awaited' = SubSeq(awaited, 1, i - 1) \o SubSeq(awaited, i + 1, Len(awaited))
    /\ datamodel' \in TurnOpened
    /\ told' = NoTold
    /\ UNCHANGED <<configuration, historyValue, internalQueue, delayed,
                   currentEvent, phase, arrived, outcome, invoking, services>>

\* Some completion held may come.
\* @type: Bool;
CanComplete == CallsComplete /\ CompleteReady /\ awaited # <<>>

\* @type: Bool;
Completes == \E i \in DOMAIN awaited : Complete(i)

\* What the interpreter does, as against its environment.
\* @type: Bool;
Step == Start \/ Eventless \/ Internal \/ External \/ Stop

\* @type: Bool;
Next ==
    \/ Step
    \/ Call
    \/ \E i \in DOMAIN delayed : Due(i)
    \/ \E e \in Outside : Arrive(e)
    \/ Completes

\* @type: Bool;
Spec == Init /\ [][Next]_vars

\* Whether the result r of a step moves the state; no step of the interpreter
\* moves arrived. The calls it made move told alone.
\* @type: $result => Bool;
Moves(r) == Kept(r.m) # Machine \/ r.told # told

\* ENABLED <<Step>>_vars, as a predicate of the current state: a guard holds and
\* its result moves the state. A step withheld by CutHere is enabled all the
\* same, so a behaviour that stops at a cut is unfair and drops out of
\* LiveSpec.
\* @type: Bool;
StepEnabled ==
    \/ CanStart /\ Moves(StartResult)
    \/ CanEventless /\ Moves(EventlessResult)
    \/ CanInternal /\ Moves(InternalResult)
    \/ CanExternal /\ Moves(ExternalResult)
    \/ CanStop /\ (Moves(StopResult) \/ StopOutcome # outcome)

\* The interpreter is not starved, a call it makes returns, and a call that
\* waits completes; the rest of the environment is owed nothing. The first is WF_vars(Step) by its
\* definition, []<>~ENABLED <<Step>>_vars \/ []<><<Step>>_vars (Lamport,
\* Specifying Systems, 8.4), with StepEnabled for the enabledness: TLC
\* evaluates ENABLED without the caching of its other evaluation, and through
\* the folds of the algorithm that does not end in time. The second is the
\* seams' own assumption, apart from the interpreter's (docs/adr/0169, D10):
\* WF_vars(Call) with CanInvoke for the enabledness, so a call withheld by
\* CutHere, or one no answer is allowed, is unfair, as a cut step is. The
\* third is the same assumption of the seams of the calls that wait
\* (docs/adr/0243, D1): WF_vars(Completes) with CanComplete for the
\* enabledness.
\* @type: Bool;
LiveSpec ==
    /\ Spec
    /\ []<>(~StepEnabled) \/ []<><<Step>>_vars
    /\ []<>(~CanInvoke) \/ []<><<Call>>_vars
    /\ []<>(~CanComplete) \/ []<><<Completes>>_vars

\* The chart keeps what each seam it calls assumes of it: wherever the calls
\* are made, every answer they may give kept every precondition. The
\* obligation of the assume-guarantee composition (Abadi and Lamport 1995,
\* "Conjoining specifications"), checked at each call.
\* @type: Bool;
CallsKeepPreconditions == CanInvoke => \A a \in InvokeAnswers : a.kept

\* A legal configuration: the scxml element and each active compound state
\* have exactly one active child, an active parallel state has every child
\* active, the parent of an active state is active, and no pseudo state is.
\* @type: Bool;
OneChildOfScxml == configuration # {} => Cardinality(ChildrenOf[Root] \cap configuration) = 1
\* @type: Bool;
OneChildOfCompound ==
    \A s \in configuration : IsCompound(s) => Cardinality(ChildrenOf[s] \cap configuration) = 1
\* @type: Bool;
EveryChildOfParallel == \A s \in configuration : IsParallel(s) => ChildrenOf[s] \subseteq configuration
\* @type: Bool;
AncestorsClosed == \A s \in configuration : Parent[s] = Root \/ Parent[s] \in configuration
\* @type: Bool;
NoPseudoState == \A s \in configuration : ~IsHistory(s)

\* @type: Bool;
LegalConfiguration ==
    /\ OneChildOfScxml
    /\ OneChildOfCompound
    /\ EveryChildOfParallel
    /\ AncestorsClosed
    /\ NoPseudoState

\* exitOrder and entryOrder as a trace shows them: no state is exited after
\* one of its ancestors, and none is entered before one of its ancestors.
\* @type: Bool;
ChildrenExitFirst ==
    \A i, j \in DOMAIN told.exited : i < j => ~IsDescendant(told.exited[j], told.exited[i])
\* @type: Bool;
ParentsEnterFirst ==
    \A i, j \in DOMAIN told.entered : i < j => ~IsDescendant(told.entered[i], told.entered[j])

\* A state a step enters was not active before the step, or the step exited
\* it first (docs/adr/0191): no state is entered again while it stays
\* active, its <onentry> run twice. A property of the steps, which
\* LegalConfiguration, of a configuration as a set, does not see.
\* @type: Bool;
EnterOnlyInactive ==
    [][\A i \in DOMAIN told'.entered :
           told'.entered[i] \in configuration =>
               \E j \in DOMAIN told'.exited : told'.exited[j] = told'.entered[i]]_vars
====
