------------------------------ MODULE Effects ------------------------------
(***************************************************************************)
(* A block of executable content as the composition of its statements'    *)
(* effects (docs/adr/0156, D17), and what a statement whose expression    *)
(* fails does (docs/SCE_ACCEPTED_SUBSET.md section 2.15, "Integer          *)
(* operations", "List variables"), written once for every document.        *)
(*                                                                         *)
(* An effect is the datamodel after the block, the events it raises and   *)
(* sends to the external queue, its timers (each a send with a delay, to   *)
(* the external queue, to the internal one or out of the session, with the *)
(* id it is made under or none and the delay as the text every lane reads, *)
(* or the cancel of every pending send of an id), and the calls of the     *)
(* host it makes and the sends out of the session, each in the order made, *)
(* whether a failure ended it, and whether it computed Beyond              *)
(* (Checked.tla), which withholds the step that runs it. An effect carries *)
(* the datamodel, never a list of writes, whose places would mix types.    *)
(*                                                                         *)
(* An <assign>, a <log>, an <sce:append> or a host action whose expression *)
(* fails does nothing; a condition that fails is false; error.execution is *)
(* raised on the internal queue where the document declares it; and the    *)
(* block ends at the element that raised. A condition of a transition that *)
(* fails is false, and raises as a statement does.                         *)
(*                                                                         *)
(* Its types are the document's: the aliases $data, $event and $call,      *)
(* which a module that extends or instantiates this one defines, as        *)
(* AppendixD reads them; and $timer and $pending, which this one defines   *)
(* over $event. Apalache inlines an operator by substituting its type      *)
(* variables, and operators that call one another with the same variables  *)
(* loop that substitution, so no operator of this module but Computed and  *)
(* ForEach takes one.                                                      *)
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

(*
  A timer of a block: a send with a delay to the session's own external
  queue (Delay), to its internal queue (DelayInternal) or out of the
  session (DelayOut, the output it tells when due, a call of the
  document's, beside the event it carries; docs/adr/0214, D2), its event,
  the id it is made under (sendid, or the one generated for it) or none,
  and its delay, the text of a CSS2 time every lane reads (Values.tla's
  IsDuration); or the cancel of every pending send of an id. A send
  pending: its event and id, with the mark that tells it apart from every
  other send pending (Timed), whether it comes due onto the internal queue,
  the output it tells when due (out: none for a send to a queue of the
  session's, the one output for a send out of it), and no value of its
  delay, which the untimed module of a document keeps none of
  (docs/adr/0156, "Amended for delayed sends and their cancellation"). One
  list holds every send pending, whatever it comes due to, so a cancel
  reaches each alike. A send a block made: its mark and its delay, which
  the timed module reads (docs/adr/0115, D15; TimedMade).

  @typeAlias: timer = Delay({event: $event, id: Absent(UNIT) | Present(Seq(Int)), delay: Seq(Int)})
                    | DelayInternal({event: $event, id: Absent(UNIT) | Present(Seq(Int)), delay: Seq(Int)})
                    | DelayOut({event: $event, call: $call, id: Absent(UNIT) | Present(Seq(Int)), delay: Seq(Int)})
                    | Cancel(Seq(Int));
  @typeAlias: pending = {event: $event, id: Absent(UNIT) | Present(Seq(Int)), mark: Int, internal: Bool, out: Seq($call)};
  @typeAlias: made = {mark: Int, delay: Seq(Int)};
*)
EffectsTypes == TRUE

\* The effect of a block: d the datamodel after it, then what it raised,
\* sent, set and cancelled as timers, and called, in the order made, neither
\* ended by a failure nor cut.
\* @type: ($data, Seq($event), Seq($event), Seq($timer), Seq($call)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
Effect(data, raised, sent, timers, calls) ==
    [data |-> data, raise |-> raised, send |-> sent, timers |-> timers, call |-> calls,
     ended |-> FALSE, cut |-> FALSE]

\* A block that does nothing.
\* @type: $data => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
Unchanged(data) == Effect(data, <<>>, <<>>, <<>>, <<>>)

\* A statement that failed: it does nothing but raise errors, the sequence
\* the document declares for it (error.execution, or none), and ends the
\* block.
\* @type: ($data, Seq($event)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
Failed(data, errors) == [Effect(data, errors, <<>>, <<>>, <<>>) EXCEPT !.ended = TRUE]

\* A statement that computed Beyond: the step that runs it is not taken.
\* @type: $data => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
Cut(data) == [Effect(data, <<>>, <<>>, <<>>, <<>>) EXCEPT !.cut = TRUE]

\* The effect f of a statement composed after the effect e of the statements
\* before it.
\* @type: ({data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}, {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
ComposedEffect(e, f) ==
    [data |-> f.data, raise |-> e.raise \o f.raise, send |-> e.send \o f.send,
     timers |-> e.timers \o f.timers, call |-> e.call \o f.call,
     ended |-> e.ended \/ f.ended, cut |-> f.cut]

\* Then, of the effect e of the statements before the statement S, given as
\* a value: S runs only where e neither ended nor was cut, and its effect is
\* given to ComposedEffect as a value too, read once by the EXCEPT of
\* thenRan whose @ it is, as Values.tla's strict folds read their
\* accumulator. The record is named for the reason Then gives.
\* @type: ({data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}, $data => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
ThenRead(e, S(_)) ==
    IF e.cut \/ (FailureEndsBlock /\ e.ended) THEN e
    ELSE LET thenRan == [value |-> S(e.data)]
         IN [thenRan EXCEPT !.value = ComposedEffect(e, @)].value

\* The effect f of a statement after the effect e of the statements before
\* it: f is S of the datamodel e leaves, and runs only where e neither ended
\* nor was cut. A block is a chain of these, one a statement, so e is read
\* once, by the record whose @ ThenRead is given: where TLC keeps no value
\* (under a prime) a chain of n statements whose step read e k times would
\* cost k^n (docs/adr/0115, D15, "Labelled by the alias"). The record is
\* thenHeld and not written where EXCEPT reads it, since the checkers read @
\* two ways: TLC binds it to the value, and Apalache writes it out as the
\* field of the record EXCEPT names, once for each @, and gives an operator
\* its argument as text, once for each read. Written there, e stands in the
\* formula once for each time ThenRead reads it, k^n of them in a chain; a
\* LET with no parameter is one value to Apalache, so e stands in it once.
\* @type: ({data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}, $data => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
Then(e, S(_)) ==
    LET thenHeld == [value |-> e]
    IN [thenHeld EXCEPT !.value = ThenRead(@, S)].value

\* A statement whose expression answered r: OnOk of its value, the failure
\* where it failed, the cut where it is Beyond.
\* @type: ($data, Ok(a) | Fail(Str) | Beyond(UNIT), a => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}, Seq($event)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
Computed(data, r, OnOk(_), errors) ==
    IF IsOk(r) THEN OnOk(ValueOf(r))
    ELSE IF IsFail(r) THEN Failed(data, errors)
    ELSE Cut(data)

\* <raise>, and a <send> to the internal queue with no delay.
\* @type: ($data, $event) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
Raised(data, event) == Effect(data, <<event>>, <<>>, <<>>, <<>>)

\* A <send> to the session's own external queue with no delay.
\* @type: ($data, $event) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
Sent(data, event) == Effect(data, <<>>, <<event>>, <<>>, <<>>)

\* A <send> to the session's own external queue with the delay delay, the
\* text of a time, made under the id id, or under none.
\* @type: ($data, $event, Absent(UNIT) | Present(Seq(Int)), Seq(Int)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
SentLater(data, event, id, delay) ==
    Effect(data, <<>>, <<>>, <<Variant("Delay", [event |-> event, id |-> id, delay |-> delay])>>, <<>>)

\* A <send> to the internal queue with the delay delay, the text of a time,
\* made under the id id, or under none: pending as one of SentLater is, and
\* due onto the internal queue.
\* @type: ($data, $event, Absent(UNIT) | Present(Seq(Int)), Seq(Int)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
RaisedLater(data, event, id, delay) ==
    Effect(data, <<>>, <<>>,
           <<Variant("DelayInternal", [event |-> event, id |-> id, delay |-> delay])>>, <<>>)

\* A <send> out of the session with the delay delay, the text of a time,
\* made under the id id, or under none: pending as one of SentLater is,
\* and when due the output call, which carries event (docs/adr/0214, D2).
\* @type: ($data, $event, $call, Absent(UNIT) | Present(Seq(Int)), Seq(Int)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
CalledLater(data, event, call, id, delay) ==
    Effect(data, <<>>, <<>>,
           <<Variant("DelayOut", [event |-> event, call |-> call, id |-> id, delay |-> delay])>>,
           <<>>)

\* A <cancel> of the id id.
\* @type: ($data, Seq(Int)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
Cancelled(data, id) == Effect(data, <<>>, <<>>, <<Variant("Cancel", id)>>, <<>>)

\* A call of the host, an output with no answer (docs/adr/0156, D17).
\* @type: ($data, $call) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
Called(data, call) == Effect(data, <<>>, <<>>, <<>>, <<call>>)

\* Whether the timer t is a send with a delay, to either queue or out of the
\* session.
\* @type: $timer => Bool;
IsDelay(t) == VariantTag(t) \in {"Delay", "DelayInternal", "DelayOut"}

\* The send of the timer t, a send with a delay: its event, its id and its
\* delay.
\* @type: $timer => {event: $event, id: Absent(UNIT) | Present(Seq(Int)), delay: Seq(Int)};
DelayOf(t) ==
    IF VariantTag(t) = "Delay" THEN VariantGetUnsafe("Delay", t)
    ELSE IF VariantTag(t) = "DelayInternal" THEN VariantGetUnsafe("DelayInternal", t)
    ELSE LET out == VariantGetUnsafe("DelayOut", t)
         IN [event |-> out.event, id |-> out.id, delay |-> out.delay]

\* The output the timer t, a send with a delay, tells when it comes due:
\* the one call of a send out of the session, none of a send to a queue.
\* @type: $timer => Seq($call);
DelayOutput(t) ==
    IF VariantTag(t) = "DelayOut" THEN <<VariantGetUnsafe("DelayOut", t).call>> ELSE <<>>

\* The least mark no send of armed, the sends pending when the step began,
\* and none of now, the sends pending at this point of it, holds, counting
\* from 1. Marks are told apart within the step and across it, so a mark a
\* send holds in two states in a row is that send's alone: a send cancelled
\* and made again in one step gets a mark of its own (docs/adr/0156, D17,
\* the fairness of each send pending). Each pass moves past one mark held,
\* so as many passes as sends reach the least one free.
\* @type: (Seq($pending), Seq($pending)) => Int;
FreeMark(armed, now) ==
    LET held == armed \o now
        \* @type: (Int, $pending) => Int;
        Past(n, p) == IF \E i \in DOMAIN held : held[i].mark = n THEN n + 1 ELSE n
    IN FoldSeqLeftStrict(Past, 1, held)

\* The sends pending after the timer t ran on the sends pending now: a
\* Delay, a DelayInternal or a DelayOut appends its send under FreeMark of
\* armed and of now, with the queue it comes due onto or the output it then
\* tells, and keeps no value of its delay; a Cancel removes every send
\* pending of its id, whatever it comes due to, and of an id no send holds
\* removes none.
\* @type: (Seq($pending), $timer, Seq($pending)) => Seq($pending);
TimerRan(now, t, armed) ==
    IF IsDelay(t)
    THEN LET made == DelayOf(t)
         IN Append(now, [event |-> made.event, id |-> made.id, mark |-> FreeMark(armed, now),
                         internal |-> VariantTag(t) = "DelayInternal", out |-> DelayOutput(t)])
    ELSE LET gone == Variant("Present", VariantGetUnsafe("Cancel", t))
             \* @type: (Seq($pending), $pending) => Seq($pending);
             Survivors(kept, p) == IF p.id = gone THEN kept ELSE Append(kept, p)
         IN FoldSeqLeftStrict(Survivors, <<>>, now)

\* The sends pending after the timers of a block ran, in the order set, on
\* the sends pending before it (TimerRan), armed the sends pending when the
\* step began.
\* @type: (Seq($pending), Seq($timer), Seq($pending)) => Seq($pending);
Timed(pending, timers, armed) ==
    LET \* @type: (Seq($pending), $timer) => Seq($pending);
        TimerOn(now, t) == TimerRan(now, t, armed)
    IN FoldSeqLeftStrict(TimerOn, pending, timers)

\* The most sends pending at any point while the timers ran on pending
\* (Timed): what a scheduler of fixed capacity must hold. A cancel that
\* frees a place before a send takes it leaves room a count of the sends
\* alone would not.
\* @type: (Seq($pending), Seq($timer), Seq($pending)) => Int;
TimedPeak(pending, timers, armed) ==
    LET \* @type: ({now: Seq($pending), peak: Int}, $timer) => {now: Seq($pending), peak: Int};
        PeakOn(acc, t) ==
            LET next == TimerRan(acc.now, t, armed)
            IN [now |-> next, peak |-> IF Len(next) > acc.peak THEN Len(next) ELSE acc.peak]
    IN FoldSeqLeftStrict(PeakOn, [now |-> pending, peak |-> Len(pending)], timers).peak

\* The sends the timers of a block made while they ran on pending (Timed),
\* in the order made, each by the mark it was made under and the delay it
\* was given: what a step tells a timed module of the sends it made, so a
\* send made and then cancelled in one step is among them, and a mark it
\* left may be taken again by a send made after it (docs/adr/0115, D15).
\* @type: (Seq($pending), Seq($timer), Seq($pending)) => Seq($made);
TimedMade(pending, timers, armed) ==
    LET \* @type: ({now: Seq($pending), made: Seq($made)}, $timer) => {now: Seq($pending), made: Seq($made)};
        MadeOn(acc, t) ==
            [now |-> TimerRan(acc.now, t, armed),
             made |-> IF IsDelay(t)
                      THEN Append(acc.made, [mark |-> FreeMark(armed, acc.now),
                                             delay |-> DelayOf(t).delay])
                      ELSE acc.made]
    IN FoldSeqLeftStrict(MadeOn, [now |-> pending, made |-> <<>>], timers).made

\* The marks of the sends pending.
\* @type: Seq($pending) => Set(Int);
PendingMarks(pending) == {pending[i].mark : i \in DOMAIN pending}

\* The delay of the last send made under the mark n among the sends made
\* (TimedMade): what a clock beside a step reads of a send the step left
\* pending under a mark no send held as it began.
\* @type: (Seq($made), Int) => Seq(Int);
MadeDelay(made, n) ==
    LET \* @type: (Seq(Int), $made) => Seq(Int);
        LaterMade(found, sent) == IF sent.mark = n THEN sent.delay ELSE found
    IN FoldSeqLeftStrict(LaterMade, <<>>, made)

\* The id the machine gives a send that names none of its own and has an
\* idlocation: prefix, which no text the document writes begins with,
\* followed by the digits of the least n from 1 that no send of pending
\* (pending when the block began), no send of timers (set by the block
\* before this send) and no text of places (each the document holds) is
\* the id of, or holds. Each pass moves past one id held, so as many passes
\* as there are sends, timers and places reach the least one free: an id
\* is unique among those that can be told apart, and taken again once
\* nothing holds it (docs/adr/0156, D17).
\* @type: (Seq(Int), Seq($pending), Seq($timer), Seq(Seq(Int))) => Seq(Int);
FreshId(prefix, pending, timers, places) ==
    LET \* @type: Int => Bool;
        Taken(n) ==
            LET id == prefix \o DecimalText(n)
                some == Variant("Present", id)
            IN \/ \E i \in DOMAIN pending : pending[i].id = some
               \/ \E i \in DOMAIN timers :
                      IsDelay(timers[i]) /\ DelayOf(timers[i]).id = some
               \/ \E i \in DOMAIN places : places[i] = id
        \* @type: (Int, $pending) => Int;
        PastPending(n, p) == IF Taken(n) THEN n + 1 ELSE n
        \* @type: (Int, $timer) => Int;
        PastTimer(n, t) == IF Taken(n) THEN n + 1 ELSE n
        \* @type: (Int, Seq(Int)) => Int;
        PastPlace(n, t) == IF Taken(n) THEN n + 1 ELSE n
        free == FoldSeqLeftStrict(PastPlace,
                                  FoldSeqLeftStrict(PastTimer, FoldSeqLeftStrict(PastPending, 1, pending), timers),
                                  places)
    IN prefix \o DecimalText(free)

\* <if>, <elseif> and <else> as one condition and its two branches: a
\* condition that fails ends the block at the element that raised.
\* @type: ($data, Ok(Bool) | Fail(Str) | Beyond(UNIT), $data => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}, $data => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}, Seq($event)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
Branched(data, cond, Yes(_), No(_), errors) ==
    LET \* @type: Bool => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
        Chosen(holds) == IF holds THEN Yes(data) ELSE No(data)
    IN Computed(data, cond, Chosen, errors)

\* <foreach> over the items of a list, a map's entries or a set's keys, as
\* the copy the loop began with holds them: a fold whose each pass is the
\* body of the datamodel the pass before left, the item and its index from
\* 0, composed onto the passes before it.
\* @type: ($data, Seq(i), ($data, i, Int) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
ForEach(data, items, Body(_, _, _)) ==
    LET \* @type: ({effect: {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}, index: Int}, i) => {effect: {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}, index: Int};
        PassItem(acc, item) ==
            LET \* @type: $data => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
                BodyOfItem(d0) == Body(d0, item, acc.index)
            IN [effect |-> Then(acc.effect, BodyOfItem), index |-> acc.index + 1]
    IN FoldSeqLeftStrict(PassItem, [effect |-> Unchanged(data), index |-> 0], items).effect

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
