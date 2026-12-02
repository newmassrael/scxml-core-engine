------------------------------ MODULE Effects ------------------------------
(***************************************************************************)
(* A block of executable content as the composition of its statements'    *)
(* effects (docs/adr/0156, D17), and what a statement whose expression    *)
(* fails does (docs/SCE_ACCEPTED_SUBSET.md section 2.15, "Integer          *)
(* operations", "List variables"), written once for every document.        *)
(*                                                                         *)
(* An effect is the datamodel after the block, the events it raises, sends *)
(* to the external queue and sends with a delay, the calls of the host it  *)
(* makes, each in the order made, whether a failure ended it, and whether  *)
(* it computed Beyond (Checked.tla), which withholds the step that runs    *)
(* it. An effect carries the datamodel, never a list of writes, whose      *)
(* places would mix types.                                                 *)
(*                                                                         *)
(* An <assign>, a <log>, an <sce:append> or a host action whose expression *)
(* fails does nothing; a condition that fails is false; error.execution is *)
(* raised on the internal queue where the document declares it; and the    *)
(* block ends at the element that raised. A condition of a transition that *)
(* fails is false, and raises as a statement does.                         *)
(*                                                                         *)
(* Its types are the document's: the aliases $data, $event and $call,      *)
(* which a module that extends or instantiates this one defines, as        *)
(* AppendixD reads them. Apalache inlines an operator by substituting its  *)
(* type variables, and operators that call one another with the same       *)
(* variables loop that substitution, so no operator of this module but     *)
(* Computed and ForEach takes one.                                         *)
(*                                                                         *)
(* The part, a constant that is TRUE in what this module formalises, and   *)
(* that a run of EffectsLaws takes out:                                    *)
(*   FailureEndsBlock  a statement that fails ends its block, else the     *)
(*                     statements after it run                             *)
(***************************************************************************)
EXTENDS Map

CONSTANTS
    \* @type: Bool;
    FailureEndsBlock

\* The effect of a block: d the datamodel after it, then what it raised,
\* sent, sent with a delay and called, in the order made, neither ended by a
\* failure nor cut.
\* @type: ($data, Seq($event), Seq($event), Seq($event), Seq($call)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
Effect(data, raised, sent, later, calls) ==
    [data |-> data, raise |-> raised, send |-> sent, delay |-> later, call |-> calls,
     ended |-> FALSE, cut |-> FALSE]

\* A block that does nothing.
\* @type: $data => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
Unchanged(data) == Effect(data, <<>>, <<>>, <<>>, <<>>)

\* A statement that failed: it does nothing but raise errors, the sequence
\* the document declares for it (error.execution, or none), and ends the
\* block.
\* @type: ($data, Seq($event)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
Failed(data, errors) == [Effect(data, errors, <<>>, <<>>, <<>>) EXCEPT !.ended = TRUE]

\* A statement that computed Beyond: the step that runs it is not taken.
\* @type: $data => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
Cut(data) == [Effect(data, <<>>, <<>>, <<>>, <<>>) EXCEPT !.cut = TRUE]

\* The effect f of a statement after the effect e of the statements before
\* it: f is S of the datamodel e leaves, and runs only where e neither ended
\* nor was cut.
\* @type: ({data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool}, $data => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool}) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
Then(e, S(_)) ==
    IF e.cut \/ (FailureEndsBlock /\ e.ended) THEN e
    ELSE LET f == S(e.data)
         IN [data |-> f.data, raise |-> e.raise \o f.raise, send |-> e.send \o f.send,
             delay |-> e.delay \o f.delay, call |-> e.call \o f.call,
             ended |-> e.ended \/ f.ended, cut |-> f.cut]

\* A statement whose expression answered r: OnOk of its value, the failure
\* where it failed, the cut where it is Beyond.
\* @type: ($data, Ok(a) | Fail(Str) | Beyond(UNIT), a => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool}, Seq($event)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
Computed(data, r, OnOk(_), errors) ==
    IF IsOk(r) THEN OnOk(ValueOf(r))
    ELSE IF IsFail(r) THEN Failed(data, errors)
    ELSE Cut(data)

\* <raise>, and a <send> to the internal queue.
\* @type: ($data, $event) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
Raised(data, event) == Effect(data, <<event>>, <<>>, <<>>, <<>>)

\* A <send> to the session's own external queue, with no delay and with one.
\* @type: ($data, $event) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
Sent(data, event) == Effect(data, <<>>, <<event>>, <<>>, <<>>)

\* @type: ($data, $event) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
SentLater(data, event) == Effect(data, <<>>, <<>>, <<event>>, <<>>)

\* A call of the host, an output with no answer (docs/adr/0156, D17).
\* @type: ($data, $call) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
Called(data, call) == Effect(data, <<>>, <<>>, <<>>, <<call>>)

\* <if>, <elseif> and <else> as one condition and its two branches: a
\* condition that fails ends the block at the element that raised.
\* @type: ($data, Ok(Bool) | Fail(Str) | Beyond(UNIT), $data => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool}, $data => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool}, Seq($event)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
Branched(data, cond, Yes(_), No(_), errors) ==
    LET \* @type: Bool => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
        Chosen(holds) == IF holds THEN Yes(data) ELSE No(data)
    IN Computed(data, cond, Chosen, errors)

\* <foreach> over the items of a list, a map's entries or a set's keys, as
\* the copy the loop began with holds them: a fold whose each pass is the
\* body of the datamodel the pass before left, the item and its index from
\* 0, composed onto the passes before it.
\* @type: ($data, Seq(i), ($data, i, Int) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool}) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
ForEach(data, items, Body(_, _, _)) ==
    LET \* @type: ({effect: {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool}, index: Int}, i) => {effect: {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool}, index: Int};
        PassItem(acc, item) ==
            LET \* @type: $data => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
                BodyOfItem(d0) == Body(d0, item, acc.index)
            IN [effect |-> Then(acc.effect, BodyOfItem), index |-> acc.index + 1]
    IN ApaFoldSeqLeft(PassItem, [effect |-> Unchanged(data), index |-> 0], items).effect

\* What a condition answers the step that tests it: whether it holds, the
\* errors it raised, and whether it computed Beyond.
\* @type: (Bool, Seq($event), Bool) => {holds: Bool, raise: Seq($event), cut: Bool};
Condition(holds, raised, cut) == [holds |-> holds, raise |-> raised, cut |-> cut]

\* A condition that cannot fail.
\* @type: Bool => {holds: Bool, raise: Seq($event), cut: Bool};
Holds(b) == Condition(b, <<>>, FALSE)

\* A condition computed: false and raising where it failed, false and cut
\* where it is Beyond.
\* @type: (Ok(Bool) | Fail(Str) | Beyond(UNIT), Seq($event)) => {holds: Bool, raise: Seq($event), cut: Bool};
Tested(r, errors) ==
    IF IsOk(r) THEN Holds(ValueOf(r))
    ELSE IF IsFail(r) THEN Condition(FALSE, errors, FALSE)
    ELSE Condition(FALSE, <<>>, TRUE)

=============================================================================
