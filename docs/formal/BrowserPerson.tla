--------------------------- MODULE BrowserPerson ---------------------------
(***************************************************************************)
(* The person behind the client of ADR 0117 (its amendment of 2026-12-27): *)
(* the trip to an identity provider and back, whom a page shows what, and  *)
(* how a person's time ends. BrowserNode is the pages as one node, a       *)
(* request at a time; here a page is any page of the browser, and what     *)
(* must be one is in the store by that module.                             *)
(*                                                                         *)
(* The store keeps one trip: the incarnation offered, the state of the     *)
(* address given, and the code once the person is back. The person comes   *)
(* back into any page. The proof is sent again until the server says what  *)
(* became of it, and only then does the store take the incarnation. A page *)
(* shows a person's values once the server has answered for the person     *)
(* since that page started. A person signs out in the store first, and a   *)
(* leave, which may be lost or late, tells the server. The page's clock    *)
(* may say at any moment that the person's time is over.                   *)
(*                                                                         *)
(* Each constant that is a part of the protocol can be switched off, and   *)
(* TLC must then find a violation.                                         *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   A transaction of the store is one step, seen whole by every page.     *)
(*   A state is not guessed: a forged return carries another.              *)
(*   A page takes no answer to an exchange it made before it started.      *)
(*   A poll and its answer are one step: a late answer is taken only under *)
(*     the incarnation the store holds, which BrowserNode checks.          *)
(*   Another person sits down once nobody is shown anything, and either    *)
(*     the one before signed out or their time at the server is over. Who  *)
(*     sits down in the middle of another's time is them to the browser.   *)
(*   Another person than the provider last knew here asks for a fresh      *)
(*     authentication, or somebody signed out: nothing here can tell that  *)
(*     another person sat down.                                            *)
(*   The provider may answer for whom it knows without asking anybody,     *)
(*     also where the address asked it to ask.                             *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS Pages, Ks,
          MaxInc, MaxState,       \* incarnations offered, and addresses given
          MaxGo, MaxStop, MaxForge, MaxSwitch, MaxEnd, MaxCrash,
          TripInStore,            \* the trip is a row of the store, not the memory of the page that left
          StateCompared,          \* a return is taken only with the state of the trip
          MatchAtConfirmed,       \* a confirmation is taken only for the incarnation of the trip
          StoreBeforeProvider,    \* the server asks its store before it has a code redeemed
          FreshJudged,            \* the server refuses an old authentication where a new one was asked
          ShowAfterAnswer,        \* what a person's incarnation keeps is shown once the server answered
          DeleteOld,              \* what was kept for a person is deleted when their time ends
          LastAtClock,            \* an ending by the page's clock tells the last snapshot too
          CountInTransaction,     \* a sign-out finds what is not carried in its own transaction
          LeaveNames,             \* a leave ends the incarnation it names and no other
          TripLeaves,             \* a sign-out leaves under the trip's incarnation too, once its proof may be out
          LeaveEndsOffer          \* a leave ends the offer of the incarnation it names, where none confirmed it yet

People == 1..(MaxSwitch + 1)
Nobody == 0                       \* and who forges a return is nobody of this browser
NoCode == [who |-> 0, inc |-> 0, st |-> 0, new |-> FALSE]
Forged == [who |-> 0, inc |-> 0, st |-> MaxState + 1, new |-> TRUE]
NoTrip == [inc |-> 0, st |-> 0, code |-> NoCode, fresh |-> FALSE]

VARIABLES sinc, sfor, view, left, trip,           \* the store; trip[0] is its row
          status,                                 \* each event of a person's: new, waiting, carried, handed or lost
          alive, run, ans, show, cnt,             \* the pages
          at, known, gone, seen,                  \* who is there, whom the provider knows, who is on the trip
          member, mcode, offer, ofresh, drawn, spent, net,   \* the server, the provider's codes, the network
          open, nst,                              \* the state of the address that is good, and how many were given
          misled, unshown, cut,                   \* what must never be: see the promises
          nGo, nStop, nForge, nEnd, nCrash

store == <<sinc, sfor, view, left, trip, status>>
pages == <<alive, run, ans, show, cnt>>
who   == <<at, known, gone, seen>>
srv   == <<member, mcode, offer, ofresh, drawn, spent>>
told  == <<open, nst, misled, unshown, cut>>
cnts  == <<nGo, nStop, nForge, nEnd, nCrash>>
vars  == <<store, pages, who, srv, net, told, cnts>>

Init ==
    /\ sinc = 0 /\ sfor = Nobody /\ view = {} /\ left = FALSE /\ trip = [i \in {0} \cup Pages |-> NoTrip]
    /\ status = [k \in Ks |-> "new"]
    /\ alive = Pages /\ run = [p \in Pages |-> 0] /\ ans = [p \in Pages |-> 0]
    /\ show = [p \in Pages |-> 0] /\ cnt = [p \in Pages |-> 1]
    /\ at = 1 /\ known = Nobody /\ gone = {} /\ seen = {}
    /\ member = 0 /\ mcode = NoCode /\ offer = 0 /\ ofresh = FALSE /\ drawn = 0 /\ spent = {} /\ net = {}
    /\ open = 0 /\ nst = 0 /\ misled = FALSE /\ unshown = FALSE /\ cut = FALSE
    /\ nGo = 0 /\ nStop = 0 /\ nForge = 0 /\ nEnd = 0 /\ nCrash = 0

Row(p)  == IF TripInStore THEN 0 ELSE p
Waiting == {k \in Ks : status[k] = "waiting"}
Let(how) == [k \in Ks |-> IF status[k] = "waiting" THEN how ELSE status[k]]

\* Whether who is there asks for a fresh authentication: after a sign-out, and as somebody else.
AsksFresh == left \/ (known # Nobody /\ known # at)

\* The address a page may give who is there: the trip's, unless a fresh one is asked and it is of none.
Good(r) == ~(AsksFresh /\ ~r.fresh)

-----------------------------------------------------------------------------
\* The trip.

\* signIn(): a new offer where no trip stands, its time passed, or it is of no fresh authentication.
PAsk(p) ==
    LET r == trip[Row(p)] IN
    /\ p \in alive /\ r.code = NoCode /\ (r.inc = 0 \/ offer # r.inc \/ ~Good(r))
    /\ drawn < MaxInc /\ nst < MaxState
    /\ drawn' = drawn + 1 /\ offer' = drawn + 1 /\ ofresh' = AsksFresh
    /\ nst' = nst + 1 /\ open' = nst + 1
    /\ trip' = [trip EXCEPT ![Row(p)] = [inc |-> drawn + 1, st |-> nst + 1, code |-> NoCode, fresh |-> AsksFresh]]
    /\ UNCHANGED <<sinc, sfor, view, left, status, pages, who, member, mcode, spent, net, misled, unshown, cut, cnts>>

\* signIn() after a refusal: the offer stands, and the address has a state of its own.
PAgain(p) ==
    LET r == trip[Row(p)] IN
    /\ p \in alive /\ r.inc # 0 /\ r.st = 0 /\ r.code = NoCode /\ Good(r) /\ nst < MaxState
    /\ nst' = nst + 1 /\ open' = nst + 1
    /\ trip' = [trip EXCEPT ![Row(p)].st = nst + 1]
    /\ UNCHANGED <<sinc, sfor, view, left, status, pages, who, srv, net, misled, unshown, cut, cnts>>

\* What a page held in memory is lost when it ends or is left.
Ends(p) ==
    /\ run' = [run EXCEPT ![p] = @ + 1] /\ ans' = [ans EXCEPT ![p] = 0] /\ show' = [show EXCEPT ![p] = 0]
    /\ cnt' = [cnt EXCEPT ![p] = 1]
    /\ trip' = [trip EXCEPT ![p] = NoTrip]

\* The person leaves from the page p for the provider.
PGo(p) ==
    LET r == trip[Row(p)] IN
    /\ p \in alive /\ r.st # 0 /\ Good(r) /\ nGo < MaxGo /\ nGo' = nGo + 1
    /\ gone' = gone \cup {[from |-> p, st |-> r.st, inc |-> r.inc, who |-> at]}
    /\ Ends(p)
    /\ UNCHANGED <<sinc, sfor, view, left, status, alive, at, known, seen, srv, net, told, nStop, nForge, nEnd, nCrash>>

\* takeRedirect(): a return with the code c and the state st, into the page p.
Taken(p, c, st) ==
    LET r == trip[Row(p)] IN
    IF r.st # 0 /\ (StateCompared => r.st = st)
    THEN /\ trip' = [trip EXCEPT ![Row(p)] = [r EXCEPT !.code = c, !.st = 0]]
         /\ open' = 0 /\ UNCHANGED misled
    ELSE \* told stale, which misleads who brought the state of the address that is good
         /\ misled' = (misled \/ st = open)
         /\ UNCHANGED <<trip, open>>

\* The person comes back, authenticated now or known to the provider from before.
PBack(p, g, asked) ==
    /\ p \in alive /\ g \in gone /\ gone' = gone \ {g}
    /\ asked \/ known # Nobody
    /\ LET c == [who |-> IF asked THEN g.who ELSE known, inc |-> g.inc, st |-> g.st, new |-> asked]
       IN  Taken(p, c, g.st) /\ known' = c.who
    /\ UNCHANGED <<sinc, sfor, view, left, status, pages, at, seen, srv, net, nst, unshown, cut, cnts>>

\* A return somebody else made: its state is none that was given here.
PForged(p) ==
    /\ p \in alive /\ nForge < MaxForge /\ nForge' = nForge + 1
    /\ Taken(p, Forged, Forged.st)
    /\ UNCHANGED <<sinc, sfor, view, left, status, pages, who, srv, net, nst, unshown, cut, nGo, nStop, nEnd, nCrash>>

\* The proof is sent, and sent again.
PProof(p) ==
    LET r == trip[Row(p)] IN
    /\ p \in alive /\ r.code # NoCode
    /\ net' = net \cup {[kind |-> "proof", inc |-> r.inc, code |-> r.code, p |-> p, run |-> run[p]]}
    /\ UNCHANGED <<store, pages, who, srv, told, cnts>>

Mine(p, m) == p \in alive /\ m \in net /\ m.p = p /\ m.run = run[p]

\* The confirmation, in one transaction: the incarnation is the store's, for the person the trip came
\* back with, and the one before is over.
PConfirmed(p, m) ==
    /\ Mine(p, m) /\ m.kind = "ok" /\ sinc # m.inc
    /\ MatchAtConfirmed => trip[Row(p)].inc = m.inc
    /\ sinc' = m.inc /\ sfor' = trip[Row(p)].code.who /\ left' = FALSE
    /\ view' = (IF DeleteOld THEN {} ELSE view) \cup {m.code.who}
    /\ status' = Let("handed")
    /\ trip' = [trip EXCEPT ![Row(p)] = NoTrip] /\ open' = 0
    /\ ans' = [ans EXCEPT ![p] = m.inc]
    /\ UNCHANGED <<alive, run, show, cnt, who, srv, net, nst, misled, unshown, cut, cnts>>

PRefused(p, m) ==
    LET r == trip[Row(p)] IN
    /\ Mine(p, m) /\ m.kind = "refused" /\ r.code = m.code /\ r.inc = m.inc
    /\ trip' = [trip EXCEPT ![Row(p)] = [r EXCEPT !.code = NoCode]]
    /\ misled' = (misled \/ (member = m.inc /\ mcode = m.code))
    /\ UNCHANGED <<sinc, sfor, view, left, status, pages, who, srv, net, open, nst, unshown, cut, cnts>>

POfferEnded(p, m) ==
    /\ Mine(p, m) /\ m.kind = "over" /\ trip[Row(p)].inc = m.inc
    /\ trip' = [trip EXCEPT ![Row(p)] = NoTrip] /\ open' = 0
    /\ UNCHANGED <<sinc, sfor, view, left, status, pages, who, srv, net, nst, misled, unshown, cut, cnts>>

-----------------------------------------------------------------------------
\* What a page shows, and what it sends for the person.

PStop(p) ==
    /\ p \in alive /\ nStop < MaxStop /\ nStop' = nStop + 1 /\ alive' = alive \ {p}
    /\ Ends(p)
    /\ UNCHANGED <<sinc, sfor, view, left, status, who, srv, net, told, nGo, nForge, nEnd, nCrash>>

PStart(p) ==
    /\ p \notin alive /\ alive' = alive \cup {p}
    /\ UNCHANGED <<store, run, ans, show, cnt, who, srv, net, told, cnts>>

\* An exchange under the incarnation the store holds, and its answer: what waits is carried, or the
\* fence lets go of all that was kept.
PPoll(p) ==
    /\ p \in alive /\ sinc # 0
    /\ IF member = sinc
       THEN /\ status' = Let("carried") /\ ans' = [ans EXCEPT ![p] = sinc] /\ view' = view \cup {mcode.who}
            /\ UNCHANGED <<sinc, sfor>>
       ELSE /\ status' = Let("handed") /\ sinc' = 0 /\ sfor' = Nobody
            /\ view' = IF DeleteOld THEN {} ELSE view
            /\ UNCHANGED ans
    /\ UNCHANGED <<left, trip, alive, run, show, cnt, who, srv, net, told, cnts>>

PShow(p) ==
    /\ p \in alive /\ show[p] = 0 /\ sinc # 0 /\ (ShowAfterAnswer => ans[p] = sinc)
    /\ show' = [show EXCEPT ![p] = sinc]
    /\ seen' = seen \cup {<<at, w>> : w \in view \cup {sfor}}
    /\ UNCHANGED <<store, alive, run, ans, cnt, at, known, gone, srv, net, told, cnts>>

\* The page hears that what it shows is over: the machine takes the fence, its last snapshot is told,
\* then nothing is shown.
PLast(p) ==
    /\ p \in alive /\ show[p] # 0 /\ show[p] # sinc
    /\ show' = [show EXCEPT ![p] = 0] /\ ans' = [ans EXCEPT ![p] = IF @ = show[p] THEN 0 ELSE @]
    /\ UNCHANGED <<store, alive, run, cnt, who, srv, net, told, cnts>>

\* The page's clock says that the person's time is over: the same, and the store lets go of nothing.
PClock(p) ==
    /\ p \in alive /\ sinc # 0 /\ ans[p] = sinc /\ show[p] \in {0, sinc}
    /\ unshown' = (unshown \/ (show[p] # 0 /\ ~LastAtClock))
    /\ show' = [show EXCEPT ![p] = 0] /\ ans' = [ans EXCEPT ![p] = 0]
    /\ UNCHANGED <<store, alive, run, cnt, who, srv, net, open, nst, misled, cut, cnts>>

PAccept(p, k) ==
    /\ p \in alive /\ sinc # 0 /\ ans[p] = sinc /\ status[k] = "new"
    /\ status' = [status EXCEPT ![k] = "waiting"]
    /\ UNCHANGED <<sinc, sfor, view, left, trip, pages, who, srv, net, told, cnts>>

\* uncarried(): how many events wait. Read apart from the sign-out only where that part is taken out.
PCount(p) ==
    /\ ~CountInTransaction /\ p \in alive /\ cnt' = [cnt EXCEPT ![p] = IF Waiting = {} THEN 0 ELSE 1]
    /\ UNCHANGED <<store, alive, run, ans, show, who, srv, net, told, cnts>>

\* signOut(): the store lets go first, of what waits only where that is said; then a leave under each
\* incarnation let go of.
PSignOut(p, says) ==
    LET r == trip[Row(p)] IN
    /\ p \in alive /\ (sinc # 0 \/ r.inc # 0)
    /\ says \/ (IF CountInTransaction THEN Waiting = {} ELSE cnt[p] = 0)
    /\ status' = Let(IF says THEN "handed" ELSE "lost")
    /\ sinc' = 0 /\ sfor' = Nobody /\ left' = TRUE
    /\ view' = IF DeleteOld THEN {} ELSE view
    /\ trip' = [trip EXCEPT ![Row(p)] = NoTrip] /\ open' = 0
    /\ net' = net \cup {[kind |-> "leave", inc |-> i, code |-> NoCode, p |-> p, run |-> 0] :
                          i \in {sinc, IF TripLeaves /\ r.code # NoCode THEN r.inc ELSE 0} \ {0}}
    /\ cnt' = [cnt EXCEPT ![p] = 1]
    /\ UNCHANGED <<alive, run, ans, show, who, srv, nst, misled, unshown, cut, cnts>>

\* Another person sits down.
Switch ==
    /\ at <= MaxSwitch /\ gone = {}
    /\ \A p \in Pages : show[p] = 0 /\ (sinc = 0 \/ ans[p] # sinc)
    /\ \A i \in {0} \cup Pages : trip[i].code = NoCode
    /\ sinc = 0 \/ member # sinc
    /\ at' = at + 1
    /\ UNCHANGED <<store, pages, known, gone, seen, srv, net, told, cnts>>

-----------------------------------------------------------------------------
\* The server. A message taken stays in the network, which repeats it.

Answer(m, kind) == net' = net \cup {[m EXCEPT !.kind = kind]}

SProof(m) ==
    /\ m \in net /\ m.kind = "proof"
    /\ LET held     == member = m.inc
           redeemed == m.code \in spent
           bad      == m.code.inc # m.inc \/ (FreshJudged /\ ofresh /\ ~m.code.new)
       IN  CASE held /\ (StoreBeforeProvider \/ ~redeemed) ->
                  /\ Answer(m, "ok") /\ UNCHANGED <<member, mcode, offer>>
                  /\ spent' = IF StoreBeforeProvider THEN spent ELSE spent \cup {m.code}
             [] held /\ ~StoreBeforeProvider /\ redeemed ->
                  /\ Answer(m, "refused") /\ UNCHANGED <<member, mcode, offer, spent>>
             [] ~held /\ offer = m.inc /\ (redeemed \/ bad) ->
                  /\ Answer(m, "refused") /\ spent' = spent \cup {m.code}
                  /\ UNCHANGED <<member, mcode, offer>>
             [] ~held /\ offer = m.inc /\ ~redeemed /\ ~bad ->
                  /\ Answer(m, "ok") /\ spent' = spent \cup {m.code}
                  /\ member' = m.inc /\ mcode' = m.code /\ offer' = 0
             [] OTHER ->
                  /\ Answer(m, "over") /\ UNCHANGED <<member, mcode, offer, spent>>
    /\ UNCHANGED <<store, pages, who, ofresh, drawn, told, cnts>>

\* The server ends between the redemption and the write.
SCrash(m) ==
    /\ nCrash < MaxCrash /\ nCrash' = nCrash + 1
    /\ m \in net /\ m.kind = "proof" /\ member # m.inc /\ offer = m.inc /\ m.code \notin spent
    /\ spent' = spent \cup {m.code}
    /\ UNCHANGED <<store, pages, who, member, mcode, offer, ofresh, drawn, net, told, nGo, nStop, nForge, nEnd>>

\* A leave once taken is "left", which the network may repeat as well.
SLeave(m) ==
    LET ends == member # 0 /\ (LeaveNames => member = m.inc) IN
    /\ m \in net /\ m.kind \in {"leave", "left"}
    /\ net' = (net \ {m}) \cup {[m EXCEPT !.kind = "left"]}
    /\ member' = (IF ends THEN 0 ELSE member) /\ mcode' = (IF ends THEN NoCode ELSE mcode)
    /\ cut' = (cut \/ (ends /\ member # m.inc))
    /\ offer' = IF LeaveEndsOffer /\ offer = m.inc THEN 0 ELSE offer
    /\ UNCHANGED <<store, pages, who, ofresh, drawn, spent, open, nst, misled, unshown, cnts>>

\* A lease or a delegation runs out, or the directory took the person out; or an offer's time passes.
SEnd ==
    /\ nEnd < MaxEnd /\ nEnd' = nEnd + 1
    /\ \/ member # 0 /\ member' = 0 /\ mcode' = NoCode /\ UNCHANGED offer
       \/ offer # 0 /\ offer' = 0 /\ UNCHANGED <<member, mcode>>
    /\ UNCHANGED <<store, pages, who, ofresh, drawn, spent, net, told, nGo, nStop, nForge, nCrash>>

-----------------------------------------------------------------------------
Next ==
    \/ \E p \in Pages : PAsk(p) \/ PAgain(p) \/ PGo(p) \/ PForged(p) \/ PProof(p) \/ PStop(p) \/ PStart(p)
                         \/ PPoll(p) \/ PShow(p) \/ PLast(p) \/ PClock(p) \/ PCount(p)
    \/ \E p \in Pages, g \in gone, asked \in BOOLEAN : PBack(p, g, asked)
    \/ \E p \in Pages, m \in net : PConfirmed(p, m) \/ PRefused(p, m) \/ POfferEnded(p, m)
    \/ \E p \in Pages, k \in Ks : PAccept(p, k)
    \/ \E p \in Pages, says \in BOOLEAN : PSignOut(p, says)
    \/ \E m \in net : SProof(m) \/ SCrash(m) \/ SLeave(m)
    \/ Switch \/ SEnd

Spec == Init /\ [][Next]_vars

Fair ==
    /\ \A p \in Pages : /\ WF_vars(PStart(p)) /\ WF_vars(PProof(p))
                         /\ WF_vars(\E m \in net : PConfirmed(p, m) \/ PRefused(p, m) \/ POfferEnded(p, m))
    /\ \A p \in Pages : WF_vars(\E m \in net : m.p = p /\ m.run = run[p] /\ SProof(m))

LiveSpec == Spec /\ Fair

-----------------------------------------------------------------------------
\* What is shown was made for who is there.
RightReader == \A s \in seen : s[1] = s[2]

\* The incarnation the store holds acts, at the server, for who came back for it: whose code the trip held
\* when it was confirmed.
RightPerson == (sinc # 0 /\ member = sinc) => mcode.who = sfor

\* A code the store keeps, and so every person it stands for, came of a trip from this browser.
OwnReturn == /\ \A i \in {0} \cup Pages : trip[i].code # NoCode => trip[i].code.who \in People
             /\ sinc # 0 => sfor \in People

\* What a person is told of their return is so: none is stale that brought the good address's state, and
\* none is refused whom the server took.
ToldTrue == ~misled

\* Every ending of a person tells the last snapshot of what was shown, or nothing was shown.
LastTold == ~unshown

\* No event is let go of in silence.
NoneSilent == \A k \in Ks : status[k] # "lost"

\* A leave ends no incarnation but the one it names.
LeaveEndsItsOwn == ~cut

\* An incarnation the server holds is the store's or the trip's, or a leave under way names it: nobody who
\* signed out stands on, however late their proof came to the server.
NoneStands == member # 0 => \/ member \in {sinc, trip[0].inc}
                            \/ \E m \in net : m.kind = "leave" /\ m.inc = member

\* Who comes back with a code ends signed in, or is told what became of it.
Ended == \A i \in {0} \cup Pages : (trip[i].code # NoCode) ~> (trip[i].code = NoCode)

=============================================================================
