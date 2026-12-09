----------------------------- MODULE CausalLayer -----------------------------
(***************************************************************************)
(* The causal route's delivery layer, the mechanism (docs/adr/0085,        *)
(* sections 3, 3.2 and 4.2; backends/rust/mesh/src/causal.rs, its rules    *)
(* sce:std/mesh/causal_admit and causal_cut), refining CausalGroup. A      *)
(* member keeps a delivered vector, the highest number of each member's    *)
(* changes it has delivered. A change it makes takes the next number of    *)
(* its own and carries its vector as it was, the change's context, and is  *)
(* delivered where it is made. A change of another member is dropped where *)
(* its number is one the receiver has delivered; delivered where its       *)
(* number is the next of its maker's and its context names no change of    *)
(* another member the receiver lacks; and held otherwise, which here is    *)
(* left where it is, to be taken again. Every change made is kept, to      *)
(* answer the repair of a member that lacks it, until every member has     *)
(* delivered it (the stable cut), and is forgotten only then.              *)
(*                                                                         *)
(* The parts, each a constant that is TRUE in the protocol, and each taken *)
(* out by a run that must find what it breaks:                             *)
(*   DropDelivered      a change whose number the receiver has delivered   *)
(*                      is dropped                                         *)
(*   NextOfAuthor       a change is delivered only at the next number of   *)
(*                      its maker's                                        *)
(*   WaitForContext     a change is delivered only once each change its    *)
(*                      context names of another member is                 *)
(*   RetainUntilStable  a change is forgotten only once every member has   *)
(*                      delivered it                                       *)
(*                                                                         *)
(* made is a history variable: the changes in the order made, which no     *)
(* member keeps whole and the refinement names them by.                    *)
(*                                                                         *)
(* Taken as given: the group's view is one epoch's and every change is of  *)
(* it; a change is released to the other members only once its maker's     *)
(* journal holds it, so no number is used twice; the network loses,        *)
(* repeats, delays and reorders changes and alters none; a member's        *)
(* vector, sent on a period and when a link comes back, brings it every    *)
(* change it lacks that another member keeps (section 3.4), which here is  *)
(* every kept change being there to be taken. LiveSpec: a member that can  *)
(* deliver a kept change comes to.                                         *)
(***************************************************************************)
EXTENDS Naturals, Sequences

CONSTANTS
    \* the members of the group's view
    \* @type: Set(Int);
    Members,
    \* the most changes the group's members make
    \* @type: Int;
    MaxChange,
    \* the parts
    \* @type: Bool;
    DropDelivered,
    \* @type: Bool;
    NextOfAuthor,
    \* @type: Bool;
    WaitForContext,
    \* @type: Bool;
    RetainUntilStable

VARIABLES
    \* the changes, in the order made: each its maker, its number and its context
    \* @type: Seq({author: Int, seq: Int, context: Int -> Int});
    made,
    \* D[m][a]: the highest number of a's changes member m has delivered
    \* @type: Int -> (Int -> Int);
    D,
    \* the changes kept to answer a repair, by place in made
    \* @type: Set(Int);
    kept

vars == <<made, D, kept>>

Init ==
    /\ made = <<>>
    /\ D = [p_m \in Members |-> [p_a \in Members |-> 0]]
    /\ kept = {}

\* p_a makes a change: the next number of its own, its vector as it was for its context. It is
\* delivered where it is made, and kept.
Make(p_a) ==
    /\ Len(made) < MaxChange
    /\ made' = Append(made, [author |-> p_a, seq |-> D[p_a][p_a] + 1, context |-> D[p_a]])
    /\ D' = [D EXCEPT ![p_a][p_a] = @ + 1]
    /\ kept' = kept \cup {Len(made) + 1}

\* The kept change at p_i comes to p_r, which is not its maker, and is delivered there
\* (causal_admit): its number is above what p_r has delivered of its maker's, the next of them,
\* and each change its context names of another member p_r has delivered. A change that is not
\* yet deliverable is held, and one already delivered dropped, each a step of nothing here.
Deliver(p_r, p_i) ==
    /\ p_i \in kept
    /\ LET p_c == made[p_i] IN
       /\ p_r # p_c.author
       /\ DropDelivered => p_c.seq > D[p_r][p_c.author]
       /\ NextOfAuthor => p_c.seq <= D[p_r][p_c.author] + 1
       /\ WaitForContext => \A p_b \in Members \ {p_c.author} : p_c.context[p_b] <= D[p_r][p_b]
       /\ D' = [D EXCEPT ![p_r][p_c.author] = p_c.seq]
    /\ UNCHANGED <<made, kept>>

\* The change at p_i is forgotten: every member has delivered it, so no repair asks for it
\* (causal_cut).
Forget(p_i) ==
    /\ p_i \in kept
    /\ RetainUntilStable => \A p_r \in Members : made[p_i].seq <= D[p_r][made[p_i].author]
    /\ kept' = kept \ {p_i}
    /\ UNCHANGED <<made, D>>

Next ==
    \/ \E p_a \in Members : Make(p_a)
    \/ \E p_r \in Members, p_i \in 1..MaxChange : Deliver(p_r, p_i)
    \/ \E p_i \in 1..MaxChange : Forget(p_i)

Spec == Init /\ [][Next]_vars

\* A member that can deliver a kept change comes to: the repair brings it again and again.
LiveSpec == Spec /\ \A p_r \in Members, p_i \in 1..MaxChange : WF_vars(Deliver(p_r, p_i))

-----------------------------------------------------------------------------
\* Whether p_r has delivered the change at p_i.
Has(p_r, p_i) == p_i \in DOMAIN made /\ made[p_i].seq <= D[p_r][made[p_i].author]

\* Each change made comes to every member.
Delivered == \A p_r \in Members, p_i \in 1..MaxChange : p_i \in DOMAIN made ~> Has(p_r, p_i)

-----------------------------------------------------------------------------
\* What the protocol implements (docs/adr/0115, D2): the changes in the order made, the past of
\* each the changes its context says its maker had delivered, its own earlier ones among them,
\* and what a member delivered what its vector says it has.
\* @type: (Int) => Set(Int);
Past(p_i) == {p_j \in DOMAIN made : made[p_j].seq <= made[p_i].context[made[p_j].author]}

Promise == INSTANCE CausalGroup WITH
    log <- [p_i \in DOMAIN made |-> [author |-> made[p_i].author, past |-> Past(p_i)]],
    delivered <- [p_r \in Members |-> {p_i \in DOMAIN made : Has(p_r, p_i)}]

Refines == Promise!Spec
=============================================================================
