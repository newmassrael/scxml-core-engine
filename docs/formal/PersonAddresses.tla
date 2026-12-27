-------------------------- MODULE PersonAddresses --------------------------
(***************************************************************************)
(* An address a session kept, once another stands at the instance (ADR     *)
(* 0116, D1, its amendment of 2026-12-28): the address of an event says    *)
(* for whom it was given, a person by a tag or nobody, and a send to it    *)
(* reaches that one alone.                                                 *)
(*                                                                         *)
(* An instance's incarnation acts for a person or for nobody. A session is *)
(* sent an event, keeps its address and sends to it later, when another    *)
(* may stand there, whether the session was told of it or not. What it     *)
(* sends waits (a delay, a link, a checkpoint) and is then judged by the   *)
(* place that keeps it, the instance's outbox, against who stands: the     *)
(* incarnation it was written for, where the session knew one, and for     *)
(* whom its address was given. An outbox ends with its incarnation.        *)
(*                                                                         *)
(* An address of an earlier build says nothing of whom it was given for,   *)
(* and neither does one a document writes. An earlier build's outbox may   *)
(* hold what was sent to such a one. The write that keeps the secret the   *)
(* tags are made under, the first or a later one, ends every incarnation.  *)
(*                                                                         *)
(* Each constant that is a part of the protocol can be switched off, and   *)
(* TLC must then find a violation.                                         *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   Who stands is who a proof was judged good for (Principals has it),    *)
(*     and an outbox ends in the write that ends its incarnation.          *)
(*   A tag is of one person, one instance and one secret, and nobody who   *)
(*     lacks the secret makes one.                                         *)
(*   A session is told of incarnations in their order.                     *)
(*   What can be done is done (LiveSpec).                                  *)
(***************************************************************************)
EXTENDS Naturals

CONSTANTS Ks,                \* what the session sends
          People,            \* the persons who sign in
          MaxInc,            \* the incarnations confirmed
          MaxSecret,         \* the secrets kept: the first, and those it is turned to
          Tagged,            \* the address of an event says for whom it was given
          SaysWho,           \* it says who, and not which incarnation of theirs
          UnsaidIsRefused,   \* one that says nothing of it reaches nobody
          NobodyIsAnother,   \* one given for nobody is not of a person who signs in after
          JudgedAsKept,      \* the place that keeps the envelope judges it, and not the session alone
          SecretEnds,        \* the write that keeps a secret ends every incarnation
          EachTold           \* what is refused or ended is handed on to be told, and not forgotten

Nobody == "nobody"
NoOne  == "none"             \* who stands where no member does
Unsaid == "unsaid"           \* for whom an address was given that a document wrote itself
Who    == People \cup {Nobody}

\* An address: for whom it says it was given, the incarnation it says beside (none: SaysWho), and the
\* secret its tag was made under, none where it has no tag.
Plain == <<Unsaid, 0, 0>>

VARIABLES secret,            \* how many secrets were kept, the last the one in use
          inc, who,          \* the member: its incarnation, and whom it acts for
          drawn,             \* the incarnations confirmed
          heard,             \* the incarnation the session was last told of, 0 for none
          kept,              \* the address the session holds, for whom it was given, and whether by an
                             \* event of this build
          place,             \* each envelope: new, waiting, in the outbox, carried, undone, told, forgotten
          sent,              \* the address it was sent to, as kept
          to,                \* who it was carried to, and the secret in use then
          denied             \* those refused though who their address was given for stood, as the session knew

vars == <<secret, inc, who, drawn, heard, kept, place, sent, to, denied>>

AddressOf(w, n) ==
    IF ~Tagged THEN Plain ELSE <<w, IF SaysWho THEN 0 ELSE n, IF w = Nobody THEN 0 ELSE secret>>

\* An address of an earlier build, or one the document wrote.
Before == [at: {Plain}, for: Who \cup {Unsaid}, now: {FALSE}]

\* An earlier build's store may hold a member and, in its outbox, what was sent to an address kept too long.
Init ==
    /\ secret = 0 /\ drawn \in {0, 1} /\ inc = drawn
    /\ who \in (IF drawn = 0 THEN {NoOne} ELSE Who)
    /\ heard = 0 /\ kept \in Before
    /\ place \in [Ks -> IF drawn = 0 THEN {"new"} ELSE {"new", "outbox"}]
    /\ sent = [k \in Ks |-> kept]
    /\ to = [k \in Ks |-> <<NoOne, 0>>] /\ denied = {}

\* Where an envelope is that is carried no more.
Undone == IF EachTold THEN "undone" ELSE "forgotten"

EndOutbox == place' = [k \in Ks |-> IF place[k] = "outbox" THEN Undone ELSE place[k]]

\* A start that finds no secret keeps one, and a secret is turned by keeping another.
KeepSecret ==
    /\ secret < MaxSecret /\ secret' = secret + 1
    /\ IF SecretEnds THEN inc' = 0 /\ who' = NoOne /\ EndOutbox ELSE UNCHANGED <<inc, who, place>>
    /\ UNCHANGED <<drawn, heard, kept, sent, to, denied>>

Confirm(w) ==
    /\ secret > 0 /\ drawn < MaxInc
    /\ drawn' = drawn + 1 /\ inc' = drawn + 1 /\ who' = w /\ EndOutbox
    /\ UNCHANGED <<secret, heard, kept, sent, to, denied>>

\* The incarnation ends: signed out, revoked, or its time over and swept.
End ==
    /\ secret > 0 /\ inc # 0 /\ inc' = 0 /\ who' = NoOne /\ EndOutbox
    /\ UNCHANGED <<secret, drawn, heard, kept, sent, to, denied>>

\* An event of the instance: the session is told under whom, and keeps its address.
Event ==
    /\ secret > 0 /\ inc # 0 /\ heard' = inc
    /\ kept' = [at |-> AddressOf(who, inc), for |-> who, now |-> TRUE]
    /\ UNCHANGED <<secret, inc, who, drawn, place, sent, to, denied>>

\* The session is told who stands and keeps the address it has.
Hear ==
    /\ secret > 0 /\ inc # 0 /\ heard # inc /\ heard' = inc
    /\ UNCHANGED <<secret, inc, who, drawn, kept, place, sent, to, denied>>

\* The session is told that the incarnation it knew ended: it knows of none.
Unbind ==
    /\ secret > 0 /\ heard # 0 /\ heard # inc /\ heard' = 0
    /\ UNCHANGED <<secret, inc, who, drawn, kept, place, sent, to, denied>>

Send(k) ==
    /\ secret > 0 /\ place[k] = "new"
    /\ place' = [place EXCEPT ![k] = "waiting"] /\ sent' = [sent EXCEPT ![k] = kept]
    /\ UNCHANGED <<secret, inc, who, drawn, heard, kept, to, denied>>

\* Whether an address reaches who stands, as the place that keeps the envelope judges it. The session alone
\* judges by the member it was told of, and knows nothing where it was told of none.
Reaches(at) ==
    IF at = Plain THEN ~UnsaidIsRefused
    ELSE \/ inc # 0 /\ at = AddressOf(who, inc)
         \/ at[1] = Nobody /\ ~NobodyIsAnother
         \/ heard = 0 /\ ~JudgedAsKept

Keep(k) ==
    /\ secret > 0 /\ place[k] = "waiting"
    /\ LET takes == (heard = 0 \/ heard = inc) /\ Reaches(sent[k].at) IN
       /\ place' = [place EXCEPT ![k] = IF takes THEN "outbox" ELSE Undone]
       /\ denied' = IF ~takes /\ inc # 0 /\ heard = inc /\ sent[k].now /\ sent[k].for = who
                       /\ sent[k].at[3] \in {0, secret}
                    THEN denied \cup {k} ELSE denied
    /\ UNCHANGED <<secret, inc, who, drawn, heard, kept, sent, to>>

Carry(k) ==
    /\ secret > 0 /\ place[k] = "outbox" /\ inc # 0
    /\ place' = [place EXCEPT ![k] = "carried"] /\ to' = [to EXCEPT ![k] = <<who, secret>>]
    /\ UNCHANGED <<secret, inc, who, drawn, heard, kept, sent, denied>>

\* The session is told that an envelope of its own reached nobody.
Tell(k) ==
    /\ place[k] = "undone" /\ place' = [place EXCEPT ![k] = "told"]
    /\ UNCHANGED <<secret, inc, who, drawn, heard, kept, sent, to, denied>>

Next ==
    \/ KeepSecret \/ End \/ Event \/ Hear \/ Unbind
    \/ \E w \in Who : Confirm(w)
    \/ \E k \in Ks : Send(k) \/ Keep(k) \/ Carry(k) \/ Tell(k)

Spec == Init /\ [][Next]_vars

\* The server starts, what waits is handed on, whoever stands takes what is theirs, and what is undone is
\* told. Nothing says that a person signs in or leaves, nor that the session sends.
Fair ==
    /\ WF_vars(secret = 0 /\ KeepSecret)
    /\ \A k \in Ks : WF_vars(Keep(k)) /\ WF_vars(Carry(k)) /\ WF_vars(Tell(k))

LiveSpec == Spec /\ Fair

-----------------------------------------------------------------------------
\* What is carried reaches only whom its address was given for: no other person, nobody where it was a
\* person's, and nobody at all where the address does not say.
ReachesItsOwn == \A k \in Ks : place[k] = "carried" => to[k][1] = sent[k].for

\* An address an event of this build brought is good for whoever it was given for while they stand, the
\* same person signed in again among them, once the session was told that they do.
GoodForItsOwn == denied = {}

\* Nothing is carried to an address of a secret turned since.
OfTheSecretInUse ==
    \A k \in Ks : place[k] = "carried" => sent[k].at[3] \in {0, to[k][2]}

\* What the session sent is in the end carried, or the session is told it was not. It rests on EachTold and
\* on the fairness alone: without another part an envelope still ends carried, to the wrong one.
Ended == \A k \in Ks : (place[k] \in {"waiting", "outbox"}) ~> (place[k] \in {"carried", "told"})

=============================================================================
