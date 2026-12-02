---------------------------- MODULE EffectsLaws ----------------------------
(***************************************************************************)
(* The laws of Effects.tla over a small domain (docs/adr/0156, D17): the   *)
(* blocks of two statements over a datamodel of one integer, each          *)
(* statement an assignment of what an expression answered, a raise or a   *)
(* call, and a loop over a list of them. Its types are those Effects.tla   *)
(* reads of the module that extends it: a datamodel of one integer, and    *)
(* an event and a call each a string.                                      *)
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

=============================================================================
