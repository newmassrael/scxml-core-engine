----------------------------- MODULE CausalGroup -----------------------------
(***************************************************************************)
(* What a member of a causal broadcast group may rely on (docs/adr/0085,   *)
(* section 3; docs/adr/0214, D6). No vector, held change, repair or        *)
(* retention is in it.                                                     *)
(*                                                                         *)
(* A member makes a change, which counts as delivered where it is made at  *)
(* once. The past of a change is every change its maker had delivered when *)
(* it made it. A change comes to each other member once, and only after    *)
(* each change of its past, so a member delivers in causal order, and the  *)
(* changes of one maker in the order they were made. The log is the order  *)
(* the changes were made in, which no member observes: it names them.      *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   Nothing: it is what a member may rely on, and names no mechanism.     *)
(***************************************************************************)
EXTENDS Naturals, Sequences

CONSTANTS
    \* the members of the group's view
    \* @type: Set(Int);
    Members,
    \* the most changes the group's members make
    \* @type: Int;
    MaxChange

VARIABLES
    \* the changes, in the order made: each its maker and its past, by place in the log
    \* @type: Seq({author: Int, past: Set(Int)});
    log,
    \* delivered[m]: the changes member m has delivered, by place in the log
    \* @type: Int -> Set(Int);
    delivered

vars == <<log, delivered>>

Init ==
    /\ log = <<>>
    /\ delivered = [p_m \in Members |-> {}]

\* p_a makes p_count changes, one after another in one step. Each is delivered where it is
\* made at once, so the past of each is every change p_a had delivered and each it made before
\* it.
\* @type: (Int, Int) => Bool;
Make(p_a, p_count) ==
    /\ log' = log \o [p_k \in 1..p_count |->
                          [author |-> p_a,
                           past |-> delivered[p_a] \cup ((Len(log) + 1)..(Len(log) + p_k - 1))]]
    /\ delivered' = [delivered EXCEPT ![p_a] = @ \cup ((Len(log) + 1)..(Len(log) + p_count))]

\* Whether the change at p_i may come to p_m: it has not, and each change of its past has.
\* @type: (Int, Int) => Bool;
Deliverable(p_m, p_i) ==
    /\ p_i \in DOMAIN log
    /\ p_i \notin delivered[p_m]
    /\ log[p_i].past \subseteq delivered[p_m]

\* The change at p_i comes to p_m.
\* @type: (Int, Int) => Bool;
Deliver(p_m, p_i) ==
    /\ Deliverable(p_m, p_i)
    /\ delivered' = [delivered EXCEPT ![p_m] = @ \cup {p_i}]
    /\ log' = log

Next ==
    \/ \E p_a \in Members, p_n \in 1..MaxChange : Len(log) + p_n <= MaxChange /\ Make(p_a, p_n)
    \/ \E p_m \in Members, p_i \in 1..MaxChange : Deliver(p_m, p_i)

Spec == Init /\ [][Next]_vars

=============================================================================
