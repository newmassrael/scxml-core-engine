--------------------------- MODULE IterationLaws ----------------------------
(***************************************************************************)
(* The laws of the folds of the semantics (docs/adr/0179, "Amended         *)
(* 2026-12-06: the proof side reads core TLA+"). The module Iteration the  *)
(* judge writes has two texts of one interface: the one TLC and Apalache   *)
(* read, whose folds are Apalache's own (ApaFoldSeqLeft and Repeat), and   *)
(* the one tlapm reads, whose folds are each the value at a count of a     *)
(* function defined by recursion over the naturals, which tlapm proves     *)
(* meet the equations Apalache's definitions state. The judge gives every  *)
(* run the definitions of the second as the module IterationDefined too,   *)
(* and here the two are one fold on every input of a bounded domain: every *)
(* sequence of at most three of three values, every count from -1 to 4 and *)
(* every start, under operators that tell one order of their arguments     *)
(* from another and keep each step. Their SeqOf, Apalache's FunAsSeq in    *)
(* the first and the function of the values in the second, is one sequence *)
(* of the values of every such sequence read as a function.                *)
(*                                                                         *)
(* The parts, constants that are TRUE in what the two texts say, and that  *)
(* a run of this module takes out:                                         *)
(*   InOrder   the defined fold and SeqOf are given the sequence as it     *)
(*             is, else backwards, as a fold from the right would read it  *)
(*   FromOne   the defined fold applies its operator at each count, else   *)
(*             at each count less one, as a count from zero would          *)
(***************************************************************************)
EXTENDS Integers, Sequences, Iteration

CONSTANTS
    \* @type: Bool;
    InOrder,
    \* @type: Bool;
    FromOne

\* The folds of the text tlapm reads.
Defined == INSTANCE IterationDefined

VARIABLES s,   \* a sequence of at most three values
          n,   \* a count
          v    \* a start

vars == <<s, n, v>>

Elements == {0, 1, 2}

\* Every sequence of at most three of Elements.
Short ==
    {<<>>}
    \cup {<<a>> : a \in Elements}
    \cup {<<a, b>> : a \in Elements, b \in Elements}
    \cup {<<a, b, c>> : a \in Elements, b \in Elements, c \in Elements}

Init == s \in Short /\ n \in -1..4 /\ v \in Elements

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* The number whose digits in base 3 are its arguments, the first first: it
\* tells every order of its arguments from another.
Digits(a, b) == 3 * a + b

\* Its arguments as a pair, which keeps each step of a fold.
Paired(a, b) == <<a, b>>

\* The number whose digits in base 5 are its arguments, the first first.
Counted(a, i) == 5 * a + i

\* The count appended to the sequence.
Listed(a, i) == Append(a, i)

\* The sequence t backwards.
Backwards(t) == [i \in 1..Len(t) |-> t[Len(t) - i + 1]]

\* The sequence the defined fold is given: t, or with InOrder taken out, t
\* backwards.
Given(t) == IF InOrder THEN t ELSE Backwards(t)

\* The count the defined fold applies its operator at: i, or with FromOne
\* taken out, i less one.
At(i) == IF FromOne THEN i ELSE i - 1

\* The two texts fold a sequence alike.
SeqFoldsAgree ==
    /\ FoldSeqLeft(Digits, v, s) = Defined!FoldSeqLeft(Digits, v, Given(s))
    /\ FoldSeqLeft(Paired, v, s) = Defined!FoldSeqLeft(Paired, v, Given(s))

\* The two texts read a function's values at 1..Len(s) as one sequence, the
\* sequence s itself.
SeqOfAgree ==
    LET valued == [i \in 1..Len(s) |-> s[i]]
    IN /\ SeqOf(valued, Len(s)) = s
       /\ Defined!SeqOf(Given(valued), Len(s)) = s

\* The two texts apply an operator up to a count alike.
UpToFoldsAgree ==
    /\ FoldUpTo(Counted, n, v) = Defined!FoldUpTo(LAMBDA a, i : Counted(a, At(i)), n, v)
    /\ FoldUpTo(Listed, n, s) = Defined!FoldUpTo(LAMBDA a, i : Listed(a, At(i)), n, s)

=============================================================================
