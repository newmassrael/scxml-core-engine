---------------------------- MODULE EffectsLaws ----------------------------
(***************************************************************************)
(* The laws of Effects.tla over a small domain (docs/adr/0156, D17): the   *)
(* blocks of two statements over a datamodel of one integer, each          *)
(* statement an assignment of what an expression answered, a raise or a   *)
(* call, and a loop over a list of them; and the timers of a block, sends *)
(* with a delay to either queue and cancels, run on the sends pending. Its *)
(* types are those Effects.tla reads of the module that extends it: a      *)
(* datamodel of one integer, and an event and a call each a string.        *)
(***************************************************************************)
EXTENDS Effects

(*
  @typeAlias: data = {x: Int};
  @typeAlias: event = Str;
  @typeAlias: call = Str;
*)
EffectsLawsTypes == TRUE

VARIABLES d,   \* the datamodel a block starts from
          r,   \* what the first statement's expression answers
          s    \* what the second statement's expression answers

vars == <<d, r, s>>

Answers == {Ok(0), Ok(1), Fail(Overflow), Beyond}

Init == d \in {[x |-> 0], [x |-> 1]} /\ r \in Answers /\ s \in Answers

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

Error == "error.execution"

\* x = what the answer holds, and then the event "set".
Assigned(data, answer) ==
    Computed(data, answer, LAMBDA value : Effect([data EXCEPT !.x = value], <<"set">>, <<>>, <<>>, <<>>),
             <<Error>>)

First(data) == Assigned(data, r)
Second(data) == Assigned(data, s)

\* A block is its statements' effects composed: each statement reads the
\* datamodel the one before left, what each makes is appended in order, and
\* a statement that failed or was cut ends the block where it stands.
BlockContract ==
    LET block == Then(First(d), Second)
    IN /\ IsOk(r) /\ IsOk(s) =>
              block = Effect([x |-> ValueOf(s)], <<"set", "set">>, <<>>, <<>>, <<>>)
       /\ IsOk(r) /\ IsFail(s) =>
              block = [Effect([x |-> ValueOf(r)], <<"set", Error>>, <<>>, <<>>, <<>>)
                       EXCEPT !.ended = TRUE]
       /\ IsFail(r) => block = Failed(d, <<Error>>)
       /\ IsBeyond(r) => block = Cut(d)
       /\ IsOk(r) /\ IsBeyond(s) => block.cut /\ block.data = [x |-> ValueOf(r)]
       /\ Then(Then(Unchanged(d), First), Second) = Then(Unchanged(d), LAMBDA e : Then(First(e), Second))
       /\ ForEach(d, <<r, s>>, LAMBDA data, answer, i : Assigned(data, answer)) = block
       /\ ForEach(d, <<>>, LAMBDA data, answer, i : Assigned(data, answer)) = Unchanged(d)
       /\ Then(Called(d, "ring"), LAMBDA e : Raised(e, "rung")).call = <<"ring">>
       /\ Tested(Ok(TRUE), <<Error>>) = Holds(TRUE)
       /\ Tested(Fail(Overflow), <<Error>>) = Condition(FALSE, <<Error>>, FALSE)
       /\ Tested(Beyond, <<Error>>) = Condition(FALSE, <<>>, TRUE)
       /\ Branched(d, Fail(Overflow), First, Second, <<Error>>) = Failed(d, <<Error>>)

\* The ids "a" and "b" of a send, as code points.
IdA == <<97>>
IdB == <<98>>

\* A send pending of the event ev, the id id and the mark n, due onto the
\* external queue.
PendingOf(ev, id, n) == [event |-> ev, id |-> Present(id), mark |-> n, internal |-> FALSE, out |-> <<>>]

\* A send pending of the event ev, the id id and the mark n, due onto the
\* internal queue.
InternalOf(ev, id, n) == [event |-> ev, id |-> Present(id), mark |-> n, internal |-> TRUE, out |-> <<>>]

\* A send pending of the event ev, the id id and the mark n, made out of the
\* session: when due it tells the output c.
PendingOut(ev, c, id, n) == [event |-> ev, id |-> Present(id), mark |-> n, internal |-> FALSE, out |-> <<c>>]

\* The delays "1s" and "3s", as code points.
OneSecond == <<49, 115>>
ThreeSeconds == <<51, 115>>

\* Nineteen nines, a count past every integer TLC reads, as code points.
Nines == <<57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57>>

\* A send made of the delay t under the mark n (TimedMade).
MadeOf(n, t) == [mark |-> n, delay |-> t]

\* The timers of a block run on the sends pending in its order: a send and a
\* cancel of its id in one block leave nothing pending; a cancel of an id no
\* send holds changes nothing; a cancel removes every send of its id and
\* keeps the others in their order; a send cancelled and made again in one
\* step takes a mark no send pending as the step began holds; the most
\* sends pending at once counts a place a cancel freed before a send took
\* it once; a generated id is the least one nothing holds; a count joined
\* to its unit is a time where it is not negative; a send after a
\* statement that failed is not made, the failure ending its block; the
\* sends a block made are listed by the mark each took and the delay it was
\* given, one cancelled in the same block among them; a send to the
\* internal queue is pending, cancelled, counted, made and given an id as
\* one to the external queue is, and is told apart by the queue it comes
\* due onto; a send out of the session is pending, cancelled, counted and
\* made as one to a queue is, in the one list of the sends pending, and is
\* told apart by the output it tells when due; and a delay is read
\* as a whole number of units no more than a horizon, of seconds and of
\* milliseconds, its case and its spaces as every lane reads them, to the
\* microsecond, so as none where it is no whole number of units, a part of
\* a millisecond included, and as none past the horizon; the
\* delay a clock reads of a mark is that of the last send made under it,
\* and none of a mark no send was made under; and a delay's whole
\* milliseconds drop the part of one, and are one past a cap beyond it.
TimerContract ==
    LET once == <<PendingOf("e", IdA, 1)>>
        three == <<PendingOf("e", IdA, 1), PendingOf("f", IdB, 2), PendingOf("g", IdA, 3)>>
        sentThenCancelled ==
            Then(SentLater(d, "e", Present(IdA), OneSecond), LAMBDA e : Cancelled(e, IdA))
        cancelledThenSent ==
            Then(Cancelled(d, IdA), LAMBDA e : SentLater(e, "e", Present(IdA), OneSecond))
    IN /\ Timed(<<>>, sentThenCancelled.timers, <<>>) = <<>>
       /\ Timed(once, <<Variant("Cancel", IdB)>>, once) = once
       /\ Timed(three, <<Variant("Cancel", IdA)>>, three) = <<PendingOf("f", IdB, 2)>>
       /\ Timed(once, cancelledThenSent.timers, once) = <<PendingOf("e", IdA, 2)>>
       /\ Timed(<<>>, SentLater(d, "e", Absent, OneSecond).timers, <<>>)
              = <<[event |-> "e", id |-> Absent, mark |-> 1, internal |-> FALSE, out |-> <<>>]>>
       /\ Timed(<<>>, RaisedLater(d, "e", Present(IdA), OneSecond).timers, <<>>)
              = <<InternalOf("e", IdA, 1)>>
       /\ Timed(once, RaisedLater(d, "f", Present(IdB), OneSecond).timers, once)
              = <<PendingOf("e", IdA, 1), InternalOf("f", IdB, 2)>>
       /\ Timed(<<InternalOf("e", IdA, 1), PendingOf("f", IdB, 2)>>, <<Variant("Cancel", IdA)>>,
                <<InternalOf("e", IdA, 1), PendingOf("f", IdB, 2)>>)
              = <<PendingOf("f", IdB, 2)>>
       /\ Timed(once, CalledLater(d, "f", "tell", Present(IdB), OneSecond).timers, once)
              = <<PendingOf("e", IdA, 1), PendingOut("f", "tell", IdB, 2)>>
       /\ Timed(<<PendingOut("e", "tell", IdA, 1), PendingOf("f", IdB, 2)>>, <<Variant("Cancel", IdA)>>,
                <<PendingOut("e", "tell", IdA, 1), PendingOf("f", IdB, 2)>>)
              = <<PendingOf("f", IdB, 2)>>
       /\ TimedMade(<<>>, CalledLater(d, "e", "tell", Absent, ThreeSeconds).timers, <<>>)
              = <<MadeOf(1, ThreeSeconds)>>
       /\ CalledLater(d, "e", "tell", Absent, OneSecond).call = <<>>
       /\ TimedPeak(<<>>, Then(SentLater(d, "e", Absent, OneSecond),
                                LAMBDA e : RaisedLater(e, "f", Absent, OneSecond)).timers,
                     <<>>) = 2
       /\ TimedMade(<<>>, RaisedLater(d, "e", Absent, ThreeSeconds).timers, <<>>)
              = <<MadeOf(1, ThreeSeconds)>>
       /\ FreshId(<<95>>, <<>>, RaisedLater(d, "e", Present(<<95, 49>>), OneSecond).timers, <<>>)
              = <<95, 50>>
       /\ FreeMark(<<>>, <<>>) = 1
       /\ FreeMark(<<PendingOf("e", IdA, 2)>>, <<PendingOf("f", IdB, 1)>>) = 3
       /\ FreeMark(<<PendingOf("e", IdA, 2)>>, <<>>) = 1
       /\ DecimalText(0) = <<48>>
       /\ DecimalText(305) = <<51, 48, 53>>
       /\ TimedPeak(once, <<Variant("Cancel", IdA),
                            Variant("Delay", [event |-> "e", id |-> Present(IdA),
                                              delay |-> OneSecond])>>, once) = 1
       /\ TimedPeak(<<>>, <<Variant("Delay", [event |-> "e", id |-> Absent, delay |-> OneSecond]),
                           Variant("Delay", [event |-> "f", id |-> Absent, delay |-> OneSecond])>>,
                     <<>>) = 2
       /\ FreshId(<<95>>, <<>>, <<>>, <<>>) = <<95, 49>>
       /\ FreshId(<<95>>, <<PendingOf("e", <<95, 49>>, 1)>>,
                  <<Variant("Delay", [event |-> "f", id |-> Present(<<95, 51>>),
                                      delay |-> OneSecond])>>,
                  <<<<95, 50>>>>)
              = <<95, 52>>
       /\ CountIsTime(5, <<109, 115>>)
       /\ CountIsTime(0, <<115>>)
       /\ ~CountIsTime(-1, <<109, 115>>)
       /\ ~CountIsTime(5, <<104>>)
       /\ Then(Failed(d, <<Error>>), LAMBDA e : SentLater(e, "e", Absent, OneSecond)).timers = <<>>
       /\ TimedMade(<<>>, SentLater(d, "e", Absent, OneSecond).timers, <<>>)
              = <<MadeOf(1, OneSecond)>>
       /\ TimedMade(<<>>, sentThenCancelled.timers, <<>>) = <<MadeOf(1, OneSecond)>>
       /\ TimedMade(once, cancelledThenSent.timers, once) = <<MadeOf(2, OneSecond)>>
       /\ TimedMade(<<>>, <<Variant("Delay", [event |-> "e", id |-> Absent, delay |-> OneSecond]),
                           Variant("Delay", [event |-> "f", id |-> Absent, delay |-> ThreeSeconds])>>,
                     <<>>)
              = <<MadeOf(1, OneSecond), MadeOf(2, ThreeSeconds)>>
       /\ TimedMade(once, <<Variant("Cancel", IdA)>>, once) = <<>>
       /\ DelayIn(OneSecond, 1000, 3) = 1
       /\ DelayIn(ThreeSeconds, 1000, 3) = 3
       /\ DelayIn(ThreeSeconds, 1000, 2) = -1
       /\ DelayIn(<<48, 115>>, 1000, 5) = 0
       /\ DelayIn(<<49, 53, 48, 48, 109, 115>>, 500, 5) = 3
       /\ DelayIn(<<49, 46, 53, 115>>, 1000, 5) = -1
       /\ DelayIn(<<49, 46, 53, 115>>, 500, 5) = 3
       /\ DelayIn(<<46, 53, 115>>, 500, 5) = 1
       /\ DelayIn(<<49, 46, 53, 109, 115>>, 1, 5) = -1
       /\ DelayIn(<<49, 46, 50, 51, 52, 53, 115>>, 1, 2000) = -1
       /\ DelayIn(<<49, 46, 50, 51, 52, 115>>, 1, 2000) = 1234
       /\ DelayIn(<<32, 50, 83, 32>>, 1000, 5) = 2
       /\ DelayIn(<<50, 77, 83>>, 1, 5) = 2
       /\ DelayIn(Nines \o <<115>>, 1000, 3) = -1
       /\ DelayIn(Nines \o <<109, 115>>, 1, 3) = -1
       /\ PendingMarks(three) = {1, 2, 3}
       /\ MadeDelay(<<MadeOf(1, OneSecond), MadeOf(2, ThreeSeconds)>>, 2) = ThreeSeconds
       /\ MadeDelay(<<MadeOf(1, OneSecond), MadeOf(1, ThreeSeconds)>>, 1) = ThreeSeconds
       /\ MadeDelay(<<MadeOf(1, OneSecond)>>, 2) = <<>>
       /\ MillisUpTo(OneSecond, 5000) = 1000
       /\ MillisUpTo(<<48, 109, 115>>, 5) = 0
       /\ MillisUpTo(<<49, 46, 53, 109, 115>>, 5) = 1
       /\ MillisUpTo(<<48, 46, 51, 109, 115>>, 5) = 0
       /\ MillisUpTo(<<49, 46, 50, 51, 52, 53, 115>>, 2000) = 1234
       /\ MillisUpTo(<<50, 77, 83>>, 5) = 2
       /\ MillisUpTo(ThreeSeconds, 3000) = 3000
       /\ MillisUpTo(ThreeSeconds, 2999) = 3000
       /\ MillisUpTo(ThreeSeconds, 2000) = 2001
       /\ MillisUpTo(Nines \o <<109, 115>>, 3) = 4

=============================================================================
