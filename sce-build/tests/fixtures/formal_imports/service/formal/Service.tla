---- MODULE Service ----
(* The service of the imports fixture (docs/adr/0220): a module one manifest  *)
(* declares and judges, which a model of another manifest instantiates and    *)
(* refines by importing it. Its judgement is its own manifest's; the one that *)
(* imports it assumes it, at the digest it records of it.                     *)
(*                                                                            *)
(* Taken as given: nothing; the counter is the whole service.                *)
EXTENDS Naturals

CONSTANTS
    \* @type: Int;
    Limit,      \* the largest value the service may hold
    \* @type: Bool;
    Bounded     \* the part: the guard that stops the service at its limit

VARIABLE
    \* @type: Int;
    n

\* @type: <<Int>>;
vars == <<n>>

Init == n = 0

Next == /\ (Bounded => n < Limit)
        /\ n' = (n + 1) % (Limit + 2)

Spec == Init /\ [][Next]_vars

WithinLimit == n <= Limit
====
