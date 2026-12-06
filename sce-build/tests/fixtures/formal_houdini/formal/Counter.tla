---- MODULE Counter ----
(* A model whose candidate invariants Houdini judges (docs/adr/0156, D9):     *)
(* the largest inductive subset of eight candidates, which the manifest       *)
(* records, and the run without Same, which takes YAtMostThree with it: y     *)
(* stays at most 3 because it stays equal to x, which the guard bounds.       *)
(*                                                                            *)
(* Taken as given: nothing; the counter is the whole system.                 *)
EXTENDS Integers, Apalache

CONSTANTS
    \* @type: Bool;
    Bounded     \* the part: the guard that stops x at 3

VARIABLES
    \* @type: Int;
    x,
    \* @type: Int;
    y

\* @type: <<Int, Int>>;
vars == <<x, y>>

Init == x = 0 /\ y = 0

Up ==
    /\ Bounded => x < 3
    /\ x' = x + 1
    /\ y' = y + 1

Reset == x' = 0 /\ y' = 0

Next == Up \/ Reset

Spec == Init /\ [][Next]_vars

\* Each variable any integer, for Apalache to start a step of Houdini from,
\* conjoined with the candidates assumed: it narrows nothing.
AnyState == x = Gen(1) /\ y = Gen(1)

\* The candidates, in the order the subset is written in. Typed gives each
\* variable its type: the type invariant of the theorem that rests on the
\* subset, which every cell of its proof expands.
Typed == x \in Int /\ y \in Int

Same == x = y

XAtLeastZero == x >= 0

XAtMostThree == x <= 3

YAtMostThree == y <= 3

\* Each of the last three holds of some states and is refused: NotTwo by a
\* step of Up in the first round, NotThree in the second, once NotTwo no
\* longer keeps x from 2, and YIsOne by the initial state.
NotTwo == x # 2

NotThree == y # 3

YIsOne == y = 1
====
