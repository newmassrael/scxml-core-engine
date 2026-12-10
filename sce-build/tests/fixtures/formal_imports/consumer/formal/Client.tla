---- MODULE Client ----
(* The client of the imports fixture (docs/adr/0220): a model of a manifest   *)
(* that imports the module Service from another manifest, instantiates it and *)
(* refines it. Service is not beside this manifest; the judge brings it from  *)
(* the manifest that declares it, which judges it, and this judgement assumes *)
(* it as that one judges it.                                                  *)
(*                                                                            *)
(* Taken as given: the service, as its own manifest judges it.               *)
EXTENDS Naturals

CONSTANTS
    \* @type: Int;
    Limit,      \* the largest count the client may ask the service for
    \* @type: Bool;
    Guarded     \* the part: the client asks only below the limit

VARIABLES
    \* @type: Int;
    count,
    \* @type: Bool;
    busy

\* @type: <<Int, Bool>>;
vars == <<count, busy>>

Init == count = 0 /\ busy = FALSE

Ask == /\ ~busy
       /\ (Guarded => count < Limit)
       /\ busy' = TRUE
       /\ count' = (count + 1) % (Limit + 2)

Done == /\ busy
        /\ busy' = FALSE
        /\ UNCHANGED count

Next == Ask \/ Done

Spec == Init /\ [][Next]_vars

CountWithin == count <= Limit

\* The service the client drives, its counter the client's count, and its
\* bound kept, as the service's whole model has it.
Svc == INSTANCE Service WITH n <- count, Bounded <- TRUE

\* The promise: every step of the client is a step of the service or leaves
\* its counter as it is.
RefinesService == Svc!Spec
====
